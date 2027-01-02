use cpui::{IconName, Side, Sizing, Tone, Ui};
use frp_core::{
    AuthMethod, ProcessState, ProxyType, ResolvedLanguage, TemplateCategory, TransportProtocol,
    build_bundle_draft_items, build_proxies_from_bundle, build_proxy_from_single_template,
    find_template, generate_frpc_toml, requires_restart, templates_in_category, validate_instance,
    validate_proxy,
};

use crate::app::{
    ActiveSheet, FrpDeskApp, InstanceTab, LogFilter, NavPage, ProxyBundleState, ProxyEditorTab,
};
use crate::i18n;
use crate::views::state_tone;

pub fn render(ui: &mut Ui<'_>, app: &mut FrpDeskApp) {
    if matches!(app.sheet, ActiveSheet::None) {
        return;
    }

    let lang = app.lang();
    let s = app.s();
    let instance_tabs = [
        (InstanceTab::Basic, s.tab_basic),
        (InstanceTab::Server, s.tab_server),
        (InstanceTab::Transport, s.tab_transport),
        (InstanceTab::WebServer, s.tab_webserver),
        (InstanceTab::Toml, s.tab_toml),
    ];

    let mut close_sheet = false;
    let mut save_instance: Option<(
        bool,
        frp_core::InstanceConfig,
        bool,
        String,
        String,
        String,
        String,
    )> = None;
    let mut save_proxy: Option<(String, bool, frp_core::ProxyConfig, String, String, String)> =
        None;
    let mut save_bundle: Option<(String, ProxyBundleState)> = None;
    let mut clear_log_id: Option<String> = None;
    let mut open_inst_logs: Option<String> = None;
    let mut open_inst_edit: Option<String> = None;
    let mut goto_error_logs = false;

    let (title, desc, width) = match &app.sheet {
        ActiveSheet::InstanceEditor { is_new, draft, .. } => (
            if *is_new {
                s.sheet_new_instance.to_string()
            } else {
                format!("{} · {}", s.config, draft.name)
            },
            s.sheet_instance_desc.to_string(),
            520,
        ),
        ActiveSheet::ProxyEditor { is_new, draft, .. } => (
            if *is_new {
                s.sheet_new_proxy.to_string()
            } else {
                format!("{} · {}", s.edit, draft.name)
            },
            if *is_new {
                match lang {
                    ResolvedLanguage::ZhCn => "选择常用服务模板一键填入，或切换到自定义手动填写",
                    ResolvedLanguage::EnUs => {
                        "Pick a service preset to pre-fill, or switch to Custom"
                    }
                }
                .to_string()
            } else {
                s.sheet_proxy_desc.to_string()
            },
            if *is_new { 520 } else { 460 },
        ),
        ActiveSheet::InstanceLogs { instance_name, .. } => (
            format!("{} · {instance_name}", s.logs),
            s.sheet_logs_desc.to_string(),
            560,
        ),
        ActiveSheet::ErrorDetails => (
            s.kpi_errors.to_string(),
            match lang {
                ResolvedLanguage::ZhCn => "汇总当前连接失败、异常退出或代理报错的实例",
                ResolvedLanguage::EnUs => "Instances with connection, exit, or proxy errors",
            }
            .to_string(),
            520,
        ),
        ActiveSheet::None => return,
    };

    let logs_snapshot = match &app.sheet {
        ActiveSheet::InstanceLogs { instance_id, .. } => app.manager.logs_for(Some(instance_id)),
        _ => Vec::new(),
    };
    let error_items: Vec<(
        frp_core::InstanceConfig,
        frp_core::InstanceRuntime,
        Vec<(String, String)>,
    )> = if matches!(app.sheet, ActiveSheet::ErrorDetails) {
        app.config
            .instances
            .iter()
            .filter_map(|inst| {
                let rt = app.manager.runtime(&inst.id);
                let proxy_errs: Vec<(String, String)> = rt
                    .proxies
                    .iter()
                    .filter(|p| !p.err.is_empty())
                    .map(|p| (p.name.clone(), p.err.clone()))
                    .collect();
                if rt.state == ProcessState::Error
                    || rt.has_connection_error
                    || !proxy_errs.is_empty()
                {
                    Some((inst.clone(), rt, proxy_errs))
                } else {
                    None
                }
            })
            .collect()
    } else {
        Vec::new()
    };
    let sheet_error = app.sheet_error.clone();

    ui.sheet("main-sheet")
        .side(Side::Right)
        .size(width)
        .title(title)
        .description(desc)
        .children(|ui| match &mut app.sheet {
            ActiveSheet::InstanceEditor {
                is_new,
                tab,
                draft,
                port_text,
                admin_port_text,
                hb_text,
                max_days_text,
            } => {
                ui.column().fill().gap(14).children(|ui| {
                    ui.tabs(tab, &instance_tabs).line();
                    if let Some(err) = &sheet_error {
                        ui.alert(err).danger();
                    }

                    ui.scroll().w_fill().h(Sizing::FILL).children(|ui| {
                        ui.column().w_fill().gap(12).py(4).children(|ui| match tab {
                            InstanceTab::Basic => {
                                ui.field(s.field_instance_name).children(|ui| {
                                    ui.text_input(&mut draft.name).w_fill();
                                });
                                ui.field(s.field_remark).children(|ui| {
                                    ui.text_input(&mut draft.remark)
                                        .placeholder(s.optional)
                                        .w_fill();
                                });
                                ui.field(s.field_user_prefix).children(|ui| {
                                    ui.text_input(&mut draft.user)
                                        .placeholder(s.field_user_prefix_placeholder)
                                        .w_fill();
                                });
                                ui.switch(&mut draft.auto_start, s.field_auto_start);
                                ui.switch(&mut draft.auto_reconnect, s.field_auto_reconnect);
                            }
                            InstanceTab::Server => {
                                ui.field(s.field_server_addr).children(|ui| {
                                    ui.text_input(&mut draft.server_addr)
                                        .placeholder("frp.example.com")
                                        .w_fill();
                                });
                                ui.field(s.field_server_port).children(|ui| {
                                    ui.text_input(port_text).placeholder("7000").w_fill();
                                });
                                ui.field(s.field_auth_method).children(|ui| {
                                    let auths = [
                                        (
                                            AuthMethod::Token,
                                            i18n::auth_method_label(AuthMethod::Token, lang),
                                        ),
                                        (
                                            AuthMethod::None,
                                            i18n::auth_method_label(AuthMethod::None, lang),
                                        ),
                                    ];
                                    ui.select(&mut draft.auth_method, &auths).w_fill();
                                });
                                if draft.auth_method == AuthMethod::Token {
                                    ui.field(s.field_auth_token).children(|ui| {
                                        ui.text_input(&mut draft.auth_token)
                                            .placeholder(s.field_auth_token_placeholder)
                                            .w_fill();
                                    });
                                }
                            }
                            InstanceTab::Transport => {
                                ui.field(s.field_protocol).children(|ui| {
                                    let protos: Vec<_> = TransportProtocol::ALL
                                        .into_iter()
                                        .map(|p| (p, p.as_str().to_uppercase()))
                                        .collect();
                                    ui.select(&mut draft.transport.protocol, &protos).w_fill();
                                });
                                ui.field(s.field_heartbeat).children(|ui| {
                                    ui.text_input(hb_text).placeholder("30").w_fill();
                                });
                                ui.switch(&mut draft.transport.tls_enable, s.field_tls);
                                ui.switch(&mut draft.transport.tcp_mux, s.field_tcp_mux);
                            }
                            InstanceTab::WebServer => {
                                ui.switch(&mut draft.web_server.enabled, s.field_ws_enabled);
                                ui.field(s.field_ws_addr).children(|ui| {
                                    ui.text_input(&mut draft.web_server.addr).w_fill();
                                });
                                ui.field(s.field_ws_port).children(|ui| {
                                    ui.text_input(admin_port_text).placeholder("7400").w_fill();
                                });
                                ui.field(s.field_ws_user).children(|ui| {
                                    ui.text_input(&mut draft.web_server.user).w_fill();
                                });
                                ui.field(s.field_ws_password).children(|ui| {
                                    ui.text_input(&mut draft.web_server.password).w_fill();
                                });
                                ui.field(s.field_log_level).children(|ui| {
                                    let levels = [
                                        ("trace".to_string(), "trace"),
                                        ("debug".to_string(), "debug"),
                                        ("info".to_string(), "info"),
                                        ("warn".to_string(), "warn"),
                                        ("error".to_string(), "error"),
                                    ];
                                    ui.select(&mut draft.log.level, &levels).w_fill();
                                });
                                ui.field(s.field_log_days).children(|ui| {
                                    ui.text_input(max_days_text).placeholder("3").w_fill();
                                });
                            }
                            InstanceTab::Toml => {
                                let preview = generate_frpc_toml(draft);
                                ui.row()
                                    .w_fill()
                                    .justify_between()
                                    .items_center()
                                    .children(|ui| {
                                        ui.text(s.toml_compat_note).text_size(12).muted();
                                        ui.copy_button(&preview).small();
                                    });
                                ui.column()
                                    .w_fill()
                                    .p(12)
                                    .rounded_md()
                                    .bg_muted()
                                    .bordered()
                                    .children(|ui| {
                                        ui.text(&preview).text_size(12).mono().selectable();
                                    });
                            }
                        });
                    });

                    ui.separator();

                    ui.row().w_fill().gap(8).justify_end().children(|ui| {
                        if ui.button(s.cancel).ghost().clicked() {
                            close_sheet = true;
                        }
                        if !*is_new
                            && ui
                                .button(s.save_and_reload)
                                .outline()
                                .icon(IconName::Refresh)
                                .clicked()
                        {
                            save_instance = Some((
                                *is_new,
                                draft.clone(),
                                true,
                                port_text.clone(),
                                admin_port_text.clone(),
                                hb_text.clone(),
                                max_days_text.clone(),
                            ));
                        }
                        if ui.button(s.save).primary().icon(IconName::Check).clicked() {
                            save_instance = Some((
                                *is_new,
                                draft.clone(),
                                false,
                                port_text.clone(),
                                admin_port_text.clone(),
                                hb_text.clone(),
                                max_days_text.clone(),
                            ));
                        }
                    });
                });
            }
            ActiveSheet::ProxyEditor {
                instance_id,
                is_new,
                tab,
                template_cat,
                selected_template_id,
                bundle,
                draft,
                local_port_text,
                remote_port_text,
                domains_text,
            } => {
                let t = ui.theme();
                let proxy_tabs = [
                    (
                        ProxyEditorTab::Templates,
                        match lang {
                            ResolvedLanguage::ZhCn => "常用模板",
                            ResolvedLanguage::EnUs => "Presets",
                        },
                    ),
                    (
                        ProxyEditorTab::Custom,
                        match lang {
                            ResolvedLanguage::ZhCn => "自定义",
                            ResolvedLanguage::EnUs => "Custom",
                        },
                    ),
                ];

                ui.column().fill().gap(12).children(|ui| {
                    if *is_new {
                        let prev_tab = *tab;
                        ui.tabs(tab, &proxy_tabs).line();
                        if prev_tab != *tab {
                            if *tab == ProxyEditorTab::Custom {
                                *bundle = None;
                            } else if let Some(tmpl) = find_template(selected_template_id)
                                && tmpl.is_bundle
                            {
                                *bundle = Some(ProxyBundleState {
                                    template_id: tmpl.id.to_string(),
                                    prefix: tmpl.default_prefix.to_string(),
                                    local_ip: tmpl.default_local_ip.to_string(),
                                    enabled: true,
                                    use_encryption: tmpl.use_encryption,
                                    use_compression: tmpl.use_compression,
                                    items: build_bundle_draft_items(tmpl, lang),
                                });
                            }
                        }
                    }

                    if let Some(err) = &sheet_error {
                        ui.alert(err).danger();
                    }

                    let show_templates = *is_new && *tab == ProxyEditorTab::Templates;
                    let mut picked_template_id: Option<String> = None;

                    ui.scroll().w_fill().h(Sizing::FILL).children(|ui| {
                        ui.column().w_fill().gap(12).py(4).children(|ui| {
                            if show_templates {
                                // Category pills
                                ui.flow().w_fill().gap(6).children(|ui| {
                                    for cat in TemplateCategory::ALL {
                                        let active = *template_cat == cat;
                                        let btn = ui.button(cat.label(lang)).small();
                                        if (if active { btn.primary() } else { btn.ghost() })
                                            .clicked()
                                        {
                                            *template_cat = cat;
                                        }
                                    }
                                });

                                // Template card grid (no overflow_hidden on auto-height cards)
                                let cards = templates_in_category(*template_cat);
                                ui.grid(210).w_fill().gap(8).children(|ui| {
                                    for tmpl in cards {
                                        let selected = selected_template_id == tmpl.id;
                                        let (_, resp) = ui
                                            .column()
                                            .p(10)
                                            .gap(4)
                                            .rounded_md()
                                            .bg(if selected {
                                                t.accent.alpha(0.12)
                                            } else {
                                                t.muted
                                            })
                                            .border(1, if selected { t.accent } else { t.border })
                                            .hover(|st| st.border(1, t.accent))
                                            .children_with_response(|ui| {
                                                ui.row()
                                                    .w_fill()
                                                    .items_center()
                                                    .justify_between()
                                                    .gap(6)
                                                    .children(|ui| {
                                                        ui.text(tmpl.name(lang))
                                                            .text_size(12)
                                                            .font_semibold()
                                                            .truncate();
                                                        let b = ui.badge(tmpl.badge(lang));
                                                        if tmpl.is_bundle {
                                                            let _ = b.tone(Tone::Accent);
                                                        }
                                                    });
                                                ui.text(tmpl.desc(lang))
                                                    .text_size(11)
                                                    .muted()
                                                    .truncate();
                                            });
                                        if resp.clicked() {
                                            picked_template_id = Some(tmpl.id.to_string());
                                        }
                                    }
                                });

                                ui.separator();
                            }

                            if let Some(pid) = picked_template_id
                                && let Some(tmpl) = find_template(&pid)
                            {
                                *selected_template_id = pid;
                                if tmpl.is_bundle {
                                    *bundle = Some(ProxyBundleState {
                                        template_id: tmpl.id.to_string(),
                                        prefix: tmpl.default_prefix.to_string(),
                                        local_ip: tmpl.default_local_ip.to_string(),
                                        enabled: true,
                                        use_encryption: tmpl.use_encryption,
                                        use_compression: tmpl.use_compression,
                                        items: build_bundle_draft_items(tmpl, lang),
                                    });
                                } else {
                                    *bundle = None;
                                    let p = build_proxy_from_single_template(tmpl, lang);
                                    *local_port_text = p.local_port.to_string();
                                    *remote_port_text =
                                        p.remote_port.map(|v| v.to_string()).unwrap_or_default();
                                    *domains_text = p.custom_domains.join(", ");
                                    *draft = p;
                                }
                            }

                            if show_templates && let Some(b) = bundle.as_mut() {
                                let tmpl_name = find_template(&b.template_id)
                                    .map(|tm| tm.name(lang))
                                    .unwrap_or("Bundle");
                                let checked_cnt = b.items.iter().filter(|i| i.enabled).count();
                                let total_cnt = b.items.len();

                                ui.row()
                                    .w_fill()
                                    .items_center()
                                    .justify_between()
                                    .children(|ui| {
                                        let hdr = match lang {
                                            ResolvedLanguage::ZhCn => {
                                                format!("批量创建预览（{tmpl_name}）")
                                            }
                                            ResolvedLanguage::EnUs => {
                                                format!("Batch Preview ({tmpl_name})")
                                            }
                                        };
                                        ui.text(hdr).text_size(12).font_semibold();
                                        let toggle_lbl = if checked_cnt == total_cnt {
                                            match lang {
                                                ResolvedLanguage::ZhCn => "取消全选",
                                                ResolvedLanguage::EnUs => "Unselect all",
                                            }
                                        } else {
                                            match lang {
                                                ResolvedLanguage::ZhCn => "全选",
                                                ResolvedLanguage::EnUs => "Select all",
                                            }
                                        };
                                        if ui.button(toggle_lbl).ghost().small().clicked() {
                                            let next = checked_cnt != total_cnt;
                                            for item in &mut b.items {
                                                item.enabled = next;
                                            }
                                        }
                                    });

                                ui.grid(190).w_fill().gap(10).children(|ui| {
                                    ui.field(match lang {
                                        ResolvedLanguage::ZhCn => "名称前缀",
                                        ResolvedLanguage::EnUs => "Name prefix",
                                    })
                                    .children(|ui| {
                                        ui.text_input(&mut b.prefix)
                                            .placeholder("sunshine")
                                            .w_fill();
                                    });
                                    ui.field(match lang {
                                        ResolvedLanguage::ZhCn => "统一本地 IP",
                                        ResolvedLanguage::EnUs => "Local IP",
                                    })
                                    .children(|ui| {
                                        ui.text_input(&mut b.local_ip)
                                            .placeholder("127.0.0.1")
                                            .w_fill();
                                    });
                                });

                                let preview_prefix = if b.prefix.trim().is_empty() {
                                    "proxy"
                                } else {
                                    b.prefix.trim()
                                };
                                ui.column()
                                    .w_fill()
                                    .rounded_md()
                                    .bg(t.muted)
                                    .border(1, t.border)
                                    .p(6)
                                    .gap(6)
                                    .children(|ui| {
                                        for item in &mut b.items {
                                            ui.row()
                                                .w_fill()
                                                .px(6)
                                                .py(4)
                                                .gap(8)
                                                .items_center()
                                                .justify_between()
                                                .children(|ui| {
                                                    ui.row().gap(8).items_center().children(|ui| {
                                                        ui.checkbox(&mut item.enabled, "");
                                                        ui.column().gap(2).children(|ui| {
                                                            ui.row()
                                                                .gap(6)
                                                                .items_center()
                                                                .children(|ui| {
                                                                    let b_el = ui.badge(
                                                                        item.proxy_type.label(),
                                                                    );
                                                                    if item.proxy_type
                                                                        == ProxyType::Udp
                                                                    {
                                                                        let _ = b_el.warning();
                                                                    } else {
                                                                        let _ = b_el.primary();
                                                                    }
                                                                    ui.text(format!(
                                                                        "{preview_prefix}-{}",
                                                                        item.suffix
                                                                    ))
                                                                    .text_size(12)
                                                                    .mono()
                                                                    .font_medium()
                                                                    .truncate();
                                                                    if let Some(w) = &item.warn {
                                                                        ui.badge(w).warning();
                                                                    }
                                                                });
                                                            let meta = match lang {
                                                                ResolvedLanguage::ZhCn => {
                                                                    format!(
                                                                        "本地 {} · {}",
                                                                        item.local_port, item.note
                                                                    )
                                                                }
                                                                ResolvedLanguage::EnUs => {
                                                                    format!(
                                                                        "Local {} · {}",
                                                                        item.local_port, item.note
                                                                    )
                                                                }
                                                            };
                                                            ui.text(meta)
                                                                .text_size(11)
                                                                .muted()
                                                                .truncate();
                                                        });
                                                    });
                                                    ui.row().gap(4).items_center().children(|ui| {
                                                        ui.text(s.public_addr)
                                                            .text_size(11)
                                                            .muted();
                                                        ui.text_input(&mut item.remote_port_text)
                                                            .w(74);
                                                    });
                                                });
                                        }
                                    });

                                ui.flow().w_fill().gap(16).children(|ui| {
                                    ui.switch(
                                        &mut b.enabled,
                                        match lang {
                                            ResolvedLanguage::ZhCn => "启用全部",
                                            ResolvedLanguage::EnUs => "Enable all",
                                        },
                                    );
                                    ui.switch(&mut b.use_encryption, s.field_use_encryption);
                                    ui.switch(&mut b.use_compression, s.field_use_compression);
                                });
                            } else {
                                if show_templates && *tab == ProxyEditorTab::Templates {
                                    if let Some(tmpl) = find_template(selected_template_id) {
                                        let note = match lang {
                                            ResolvedLanguage::ZhCn => {
                                                format!(
                                                    "已填入「{}」模板，所有字段可自由修改",
                                                    tmpl.name(lang)
                                                )
                                            }
                                            ResolvedLanguage::EnUs => {
                                                format!(
                                                    "Applied \"{}\" preset — edit any field below",
                                                    tmpl.name(lang)
                                                )
                                            }
                                        };
                                        ui.text(note).text_size(11).muted();
                                    }
                                }

                                ui.field(s.field_proxy_name).children(|ui| {
                                    ui.text_input(&mut draft.name)
                                        .placeholder(s.field_proxy_name_placeholder)
                                        .w_fill();
                                });
                                ui.field(s.field_proxy_type).children(|ui| {
                                    let types: Vec<_> = ProxyType::ALL
                                        .into_iter()
                                        .map(|p| (p, p.label()))
                                        .collect();
                                    ui.select(&mut draft.proxy_type, &types).w_fill();
                                });
                                ui.field(s.field_local_ip).children(|ui| {
                                    ui.text_input(&mut draft.local_ip)
                                        .placeholder("127.0.0.1")
                                        .w_fill();
                                });
                                ui.field(s.field_local_port).children(|ui| {
                                    ui.text_input(local_port_text).placeholder("8080").w_fill();
                                });

                                if draft.proxy_type.uses_remote_port() {
                                    ui.field(s.field_remote_port).children(|ui| {
                                        ui.text_input(remote_port_text)
                                            .placeholder(s.field_remote_port_placeholder)
                                            .w_fill();
                                    });
                                }
                                if draft.proxy_type.uses_domains() {
                                    ui.field(s.field_custom_domains).children(|ui| {
                                        ui.text_input(domains_text)
                                            .placeholder("app.example.com, alt.example.com")
                                            .w_fill();
                                    });
                                    ui.field(s.field_subdomain).children(|ui| {
                                        ui.text_input(&mut draft.subdomain)
                                            .placeholder(s.optional)
                                            .w_fill();
                                    });
                                }
                                if draft.proxy_type.uses_secret_key() {
                                    ui.field(s.field_secret_key).children(|ui| {
                                        ui.text_input(&mut draft.secret_key)
                                            .placeholder(s.field_secret_key_placeholder)
                                            .w_fill();
                                    });
                                }

                                ui.field(s.field_remark).children(|ui| {
                                    ui.text_input(&mut draft.remark)
                                        .placeholder(s.optional)
                                        .w_fill();
                                });
                                ui.switch(&mut draft.enabled, s.field_proxy_enabled);
                                ui.switch(&mut draft.use_encryption, s.field_use_encryption);
                                ui.switch(&mut draft.use_compression, s.field_use_compression);
                            }
                        });
                    });

                    ui.separator();

                    ui.row()
                        .w_fill()
                        .gap(8)
                        .items_center()
                        .justify_between()
                        .children(|ui| {
                            let hint = if show_templates && let Some(b) = bundle.as_ref() {
                                let checked = b.items.iter().filter(|i| i.enabled).count();
                                match lang {
                                    ResolvedLanguage::ZhCn => {
                                        format!("已勾选 {checked} / {} 条", b.items.len())
                                    }
                                    ResolvedLanguage::EnUs => {
                                        format!("{checked} / {} selected", b.items.len())
                                    }
                                }
                            } else {
                                String::new()
                            };
                            if !hint.is_empty() {
                                ui.text(hint).text_size(11).muted();
                            } else {
                                ui.spacer();
                            }
                            ui.row().gap(8).children(|ui| {
                                if ui.button(s.cancel).ghost().clicked() {
                                    close_sheet = true;
                                }
                                if show_templates && let Some(b) = bundle.as_ref() {
                                    let checked = b.items.iter().filter(|i| i.enabled).count();
                                    let btn_lbl = match lang {
                                        ResolvedLanguage::ZhCn => {
                                            format!("一键创建 {checked} 条隧道")
                                        }
                                        ResolvedLanguage::EnUs => {
                                            format!("Create {checked} proxies")
                                        }
                                    };
                                    if ui
                                        .button(btn_lbl)
                                        .primary()
                                        .icon(IconName::Check)
                                        .disabled(checked == 0)
                                        .clicked()
                                    {
                                        save_bundle = Some((instance_id.clone(), b.clone()));
                                    }
                                } else if ui
                                    .button(s.save)
                                    .primary()
                                    .icon(IconName::Check)
                                    .clicked()
                                {
                                    save_proxy = Some((
                                        instance_id.clone(),
                                        *is_new,
                                        draft.clone(),
                                        local_port_text.clone(),
                                        remote_port_text.clone(),
                                        domains_text.clone(),
                                    ));
                                }
                            });
                        });
                });
            }
            ActiveSheet::InstanceLogs { instance_id, .. } => {
                ui.column().fill().gap(10).children(|ui| {
                    ui.row()
                        .w_fill()
                        .justify_between()
                        .items_center()
                        .children(|ui| {
                            let cnt_txt = match lang {
                                ResolvedLanguage::ZhCn => format!("共 {} 条", logs_snapshot.len()),
                                ResolvedLanguage::EnUs => {
                                    format!("{} line(s)", logs_snapshot.len())
                                }
                            };
                            ui.text(cnt_txt).text_size(12).muted();
                            ui.row().gap(6).items_center().children(|ui| {
                                let copy_all_label = match lang {
                                    ResolvedLanguage::ZhCn => "复制全部",
                                    ResolvedLanguage::EnUs => "Copy all",
                                };
                                if ui
                                    .button(copy_all_label)
                                    .outline()
                                    .small()
                                    .icon(IconName::Copy)
                                    .disabled(logs_snapshot.is_empty())
                                    .clicked()
                                {
                                    let mut all_text = String::new();
                                    for e in &logs_snapshot {
                                        all_text.push_str(&format!(
                                            "[{}] [{}] {}\n",
                                            e.timestamp,
                                            e.level.label(),
                                            e.message
                                        ));
                                    }
                                    ui.copy_text(&all_text);
                                }
                                if ui
                                    .button(s.clear)
                                    .ghost()
                                    .small()
                                    .icon(IconName::Trash)
                                    .clicked()
                                {
                                    clear_log_id = Some(instance_id.clone());
                                }
                            });
                        });
                    if logs_snapshot.is_empty() {
                        ui.column()
                            .w_fill()
                            .h(Sizing::FILL)
                            .items_center()
                            .justify_center()
                            .children(|ui| {
                                ui.empty(s.no_instance_logs).icon(IconName::Terminal);
                            });
                    } else {
                        const MAX_DISPLAY_LINES: usize = 500;
                        let total = logs_snapshot.len();
                        let start = total.saturating_sub(MAX_DISPLAY_LINES);
                        let visible = &logs_snapshot[start..];
                        let t = ui.theme();
                        ui.scroll()
                            .fill()
                            .stick_to_end()
                            .bg_surface()
                            .bordered()
                            .rounded_md()
                            .children(|ui| {
                                ui.column().w_fill().p(10).children(|ui| {
                                    ui.rich_text::<()>(|rt| {
                                        for (i, e) in visible.iter().enumerate() {
                                            let col = match e.level {
                                                frp_core::LogLevel::Info => t.accent,
                                                frp_core::LogLevel::Warn => t.warning,
                                                frp_core::LogLevel::Error => t.danger,
                                            };
                                            rt.text(format!("{} ", e.timestamp)).mono().muted();
                                            rt.text(format!("{:<5} ", e.level.label()))
                                                .mono()
                                                .font_bold()
                                                .text_color(col);
                                            let msg_run = rt.text(&e.message).mono();
                                            if e.level == frp_core::LogLevel::Error {
                                                let _ = msg_run.text_color(t.danger);
                                            } else if e.level == frp_core::LogLevel::Warn {
                                                let _ = msg_run.text_color(t.warning);
                                            }
                                            if i + 1 < visible.len() {
                                                rt.text("\n");
                                            }
                                        }
                                    })
                                    .text_size(11)
                                    .line_height(1.5)
                                    .selectable()
                                    .w_fill();
                                });
                            });
                    }
                });
            }
            ActiveSheet::ErrorDetails => {
                let t = ui.theme();
                ui.column().fill().gap(12).children(|ui| {
                    ui.row()
                        .w_fill()
                        .items_center()
                        .justify_between()
                        .children(|ui| {
                            let summary = match lang {
                                ResolvedLanguage::ZhCn => {
                                    format!("共 {} 个异常实例", error_items.len())
                                }
                                ResolvedLanguage::EnUs => {
                                    format!("{} instance(s) with errors", error_items.len())
                                }
                            };
                            ui.text(summary).text_size(12).muted();
                            ui.row().gap(6).items_center().children(|ui| {
                                let copy_all = match lang {
                                    ResolvedLanguage::ZhCn => "复制全部",
                                    ResolvedLanguage::EnUs => "Copy all",
                                };
                                if ui
                                    .button(copy_all)
                                    .outline()
                                    .small()
                                    .icon(IconName::Copy)
                                    .disabled(error_items.is_empty())
                                    .clicked()
                                {
                                    let mut buf = String::new();
                                    for (inst, rt, proxy_errs) in &error_items {
                                        buf.push_str(&format!(
                                            "[{}] ({}:{})\n",
                                            inst.name, inst.server_addr, inst.server_port
                                        ));
                                        if let Some(err) = &rt.last_error {
                                            buf.push_str(&format!("  {err}\n"));
                                        }
                                        for (pn, pe) in proxy_errs {
                                            buf.push_str(&format!("  proxy {pn}: {pe}\n"));
                                        }
                                    }
                                    ui.copy_text(&buf);
                                }
                                let view_all_logs = match lang {
                                    ResolvedLanguage::ZhCn => "错误日志",
                                    ResolvedLanguage::EnUs => "Error logs",
                                };
                                if ui
                                    .button(view_all_logs)
                                    .ghost()
                                    .small()
                                    .icon(IconName::Terminal)
                                    .clicked()
                                {
                                    goto_error_logs = true;
                                }
                            });
                        });

                    if error_items.is_empty() {
                        ui.column()
                            .w_fill()
                            .h(Sizing::FILL)
                            .items_center()
                            .justify_center()
                            .children(|ui| {
                                let empty_lbl = match lang {
                                    ResolvedLanguage::ZhCn => "当前没有异常告警",
                                    ResolvedLanguage::EnUs => "No active error alerts",
                                };
                                ui.empty(empty_lbl).icon(IconName::Check);
                            });
                    } else {
                        ui.scroll().w_fill().h(Sizing::FILL).children(|ui| {
                            ui.column().w_fill().gap(10).py(2).children(|ui| {
                                for (inst, rt, proxy_errs) in &error_items {
                                    ui.column()
                                        .w_fill()
                                        .p(12)
                                        .gap(8)
                                        .rounded_md()
                                        .bg(t.muted)
                                        .border(1, t.danger.alpha(0.35))
                                        .children(|ui| {
                                            ui.row()
                                                .w_fill()
                                                .items_center()
                                                .justify_between()
                                                .gap(8)
                                                .children(|ui| {
                                                    ui.column().gap(2).children(|ui| {
                                                        ui.text(&inst.name)
                                                            .text_size(13)
                                                            .font_semibold()
                                                            .truncate();
                                                        ui.text(format!(
                                                            "{}:{}",
                                                            inst.server_addr, inst.server_port
                                                        ))
                                                        .text_size(11)
                                                        .mono()
                                                        .muted()
                                                        .truncate();
                                                    });
                                                    ui.badge(i18n::process_state_label(
                                                        rt.state, lang,
                                                    ))
                                                    .tone(state_tone(rt.state));
                                                });

                                            if let Some(err) = &rt.last_error {
                                                ui.row()
                                                    .w_fill()
                                                    .p(8)
                                                    .gap(8)
                                                    .rounded_md()
                                                    .bg(t.danger.alpha(0.1))
                                                    .items_center()
                                                    .justify_between()
                                                    .children(|ui| {
                                                        ui.text(err)
                                                            .text_size(12)
                                                            .mono()
                                                            .selectable()
                                                            .w(Sizing::FILL);
                                                        ui.copy_button(err).small();
                                                    });
                                            }

                                            for (pname, perr) in proxy_errs {
                                                let line = format!("{pname}: {perr}");
                                                ui.row()
                                                    .w_fill()
                                                    .p(8)
                                                    .gap(8)
                                                    .rounded_md()
                                                    .bg(t.danger.alpha(0.08))
                                                    .items_center()
                                                    .justify_between()
                                                    .children(|ui| {
                                                        ui.text(&line)
                                                            .text_size(11)
                                                            .mono()
                                                            .selectable()
                                                            .w(Sizing::FILL);
                                                        ui.copy_button(&line).small();
                                                    });
                                            }

                                            ui.row().w_fill().gap(6).justify_end().children(|ui| {
                                                if ui
                                                    .button(s.logs)
                                                    .ghost()
                                                    .small()
                                                    .icon(IconName::Terminal)
                                                    .clicked()
                                                {
                                                    open_inst_logs = Some(inst.id.clone());
                                                }
                                                if ui
                                                    .button(s.config)
                                                    .outline()
                                                    .small()
                                                    .icon(IconName::Edit)
                                                    .clicked()
                                                {
                                                    open_inst_edit = Some(inst.id.clone());
                                                }
                                            });
                                        });
                                }
                            });
                        });
                    }
                });
            }
            ActiveSheet::None => {}
        });

    if ui.dialog_dismissed("main-sheet") {
        app.sheet = ActiveSheet::None;
        app.sheet_error = None;
    }

    if let Some((is_new, mut inst, should_reload, port_str, admin_str, hb_str, days_str)) =
        save_instance
    {
        if let Err(err) = validate_instance(
            &inst,
            &app.config.instances,
            &port_str,
            &admin_str,
            &hb_str,
            &days_str,
        ) {
            app.sheet_error = Some(err.message(lang));
            return;
        }
        apply_instance_numbers(&mut inst, &port_str, &admin_str, &hb_str, &days_str);
        let id = inst.id.clone();
        let name = inst.name.clone();
        let needs_restart = if is_new {
            false
        } else {
            app.config
                .instances
                .iter()
                .find(|i| i.id == id)
                .is_some_and(|old| requires_restart(old, &inst))
        };
        if is_new {
            app.config.instances.push(inst);
        } else if let Some(slot) = app.config.instances.iter_mut().find(|i| i.id == id) {
            *slot = inst;
        }
        app.save_config();
        app.sheet_error = None;
        app.sheet_close_pending = true;
        app.sheet = ActiveSheet::None;
        let is_running = app.manager.runtime(&id).state == ProcessState::Running;
        if should_reload && is_running {
            if needs_restart {
                app.restart_instance_by_id(&id);
            } else {
                app.reload_instance_by_id(&id);
                let msg = match lang {
                    ResolvedLanguage::ZhCn => format!("已保存实例「{name}」"),
                    ResolvedLanguage::EnUs => format!("Saved instance \"{name}\""),
                };
                app.notify(Tone::Success, msg);
            }
        } else if needs_restart && is_running {
            let msg = match lang {
                ResolvedLanguage::ZhCn => {
                    format!("已保存「{name}」，连接参数变更需重启实例生效")
                }
                ResolvedLanguage::EnUs => {
                    format!("Saved \"{name}\". Restart instance to apply server changes.")
                }
            };
            app.notify(Tone::Warning, msg);
        } else {
            let msg = match lang {
                ResolvedLanguage::ZhCn => format!("已保存实例「{name}」"),
                ResolvedLanguage::EnUs => format!("Saved instance \"{name}\""),
            };
            app.notify(Tone::Success, msg);
        }
    }

    if let Some((inst_id, bundle)) = save_bundle {
        let created = match build_proxies_from_bundle(
            &bundle.prefix,
            &bundle.local_ip,
            &bundle.items,
            bundle.enabled,
            bundle.use_encryption,
            bundle.use_compression,
            lang,
        ) {
            Ok(list) => list,
            Err(err) => {
                app.sheet_error = Some(err);
                return;
            }
        };
        let mut combined = app
            .config
            .instances
            .iter()
            .find(|i| i.id == inst_id)
            .map(|i| i.proxies.clone())
            .unwrap_or_default();
        for p in &created {
            let lp = p.local_port.to_string();
            let rp = p.remote_port.map(|v| v.to_string()).unwrap_or_default();
            let dom = p.custom_domains.join(", ");
            if let Err(err) = validate_proxy(p, &combined, &lp, &rp, &dom) {
                app.sheet_error = Some(err.message(lang));
                return;
            }
            combined.push(p.clone());
        }
        let count = created.len();
        if let Some(inst) = app.config.instances.iter_mut().find(|i| i.id == inst_id) {
            inst.proxies.extend(created);
        }
        app.save_config();
        app.sheet_error = None;
        app.sheet_close_pending = true;
        app.sheet = ActiveSheet::None;
        let msg = match lang {
            ResolvedLanguage::ZhCn => format!("已批量创建 {count} 条隧道"),
            ResolvedLanguage::EnUs => format!("Created {count} proxies"),
        };
        app.notify(Tone::Success, msg);
        if app.manager.runtime(&inst_id).state == ProcessState::Running {
            app.reload_instance_by_id(&inst_id);
        }
    }

    if let Some((inst_id, is_new, mut proxy, local_str, remote_str, domains_str)) = save_proxy {
        let siblings = app
            .config
            .instances
            .iter()
            .find(|i| i.id == inst_id)
            .map(|i| i.proxies.as_slice())
            .unwrap_or(&[]);
        if let Err(err) = validate_proxy(&proxy, siblings, &local_str, &remote_str, &domains_str) {
            app.sheet_error = Some(err.message(lang));
            return;
        }
        proxy.name = proxy.name.trim().to_string();
        proxy.local_ip = proxy.local_ip.trim().to_string();
        proxy.local_port = local_str.trim().parse().unwrap_or(proxy.local_port);
        proxy.remote_port = if remote_str.trim().is_empty() {
            None
        } else {
            remote_str.trim().parse().ok()
        };
        proxy.custom_domains = domains_str
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let pname = proxy.name.clone();
        if let Some(inst) = app.config.instances.iter_mut().find(|i| i.id == inst_id) {
            if is_new {
                inst.proxies.push(proxy);
            } else if let Some(slot) = inst.proxies.iter_mut().find(|p| p.id == proxy.id) {
                *slot = proxy;
            }
        }
        app.save_config();
        app.sheet_error = None;
        app.sheet_close_pending = true;
        app.sheet = ActiveSheet::None;
        let msg = match lang {
            ResolvedLanguage::ZhCn => format!("已保存隧道「{pname}」"),
            ResolvedLanguage::EnUs => format!("Saved proxy \"{pname}\""),
        };
        app.notify(Tone::Success, msg);
        if app.manager.runtime(&inst_id).state == ProcessState::Running {
            app.reload_instance_by_id(&inst_id);
        }
    }

    if let Some(id) = clear_log_id {
        app.manager.clear_logs(Some(&id));
    }

    if let Some(id) = open_inst_logs {
        app.open_instance_logs_sheet(&id);
    }

    if let Some(id) = open_inst_edit {
        app.open_edit_instance_sheet(&id, InstanceTab::Server);
    }

    if goto_error_logs {
        app.sheet_close_pending = true;
        app.sheet = ActiveSheet::None;
        app.sheet_error = None;
        app.log_instance_filter.clear();
        app.log_level_filter = LogFilter::Error;
        app.page = NavPage::Logs;
    }

    if close_sheet {
        app.sheet_close_pending = true;
        app.sheet = ActiveSheet::None;
        app.sheet_error = None;
    }
}

fn apply_instance_numbers(
    inst: &mut frp_core::InstanceConfig,
    port_text: &str,
    admin_port_text: &str,
    hb_text: &str,
    max_days_text: &str,
) {
    if let Ok(p) = port_text.trim().parse::<u16>() {
        inst.server_port = p;
    }
    if let Ok(ap) = admin_port_text.trim().parse::<u16>() {
        inst.web_server.port = ap;
    }
    if let Ok(hb) = hb_text.trim().parse::<u32>() {
        inst.transport.heartbeat_interval = hb;
    }
    if let Ok(md) = max_days_text.trim().parse::<u32>() {
        inst.log.max_days = md;
    }
}
