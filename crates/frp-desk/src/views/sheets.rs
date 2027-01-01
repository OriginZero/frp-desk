use cpui::{IconName, Side, Sizing, Tone, Ui};
use frp_core::{
    AuthMethod, ProcessState, ProxyType, ResolvedLanguage, TransportProtocol, generate_frpc_toml,
    requires_restart, validate_instance, validate_proxy,
};

use crate::app::{ActiveSheet, FrpDeskApp, InstanceTab};
use crate::i18n;
use crate::views::log_level_color;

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
    let mut clear_log_id: Option<String> = None;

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
            s.sheet_proxy_desc.to_string(),
            460,
        ),
        ActiveSheet::InstanceLogs { instance_name, .. } => (
            format!("{} · {instance_name}", s.logs),
            s.sheet_logs_desc.to_string(),
            560,
        ),
        ActiveSheet::None => return,
    };

    let logs_snapshot = match &app.sheet {
        ActiveSheet::InstanceLogs { instance_id, .. } => app.manager.logs_for(Some(instance_id)),
        _ => Vec::new(),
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
                draft,
                local_port_text,
                remote_port_text,
                domains_text,
            } => {
                ui.column().fill().gap(14).children(|ui| {
                    if let Some(err) = &sheet_error {
                        ui.alert(err).danger();
                    }
                    ui.scroll().w_fill().h(Sizing::FILL).children(|ui| {
                        ui.column().w_fill().gap(12).py(4).children(|ui| {
                            ui.field(s.field_proxy_name).children(|ui| {
                                ui.text_input(&mut draft.name)
                                    .placeholder(s.field_proxy_name_placeholder)
                                    .w_fill();
                            });
                            ui.field(s.field_proxy_type).children(|ui| {
                                let types: Vec<_> =
                                    ProxyType::ALL.into_iter().map(|p| (p, p.label())).collect();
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
                        });
                    });

                    ui.separator();

                    ui.row().w_fill().gap(8).justify_end().children(|ui| {
                        if ui.button(s.cancel).ghost().clicked() {
                            close_sheet = true;
                        }
                        if ui.button(s.save).primary().icon(IconName::Check).clicked() {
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
                        ui.list(logs_snapshot.len())
                            .row_height(24)
                            .stick_to_end()
                            .fill()
                            .bordered()
                            .rounded_md()
                            .show(|ui, idx| {
                                let e = &logs_snapshot[idx];
                                let col = log_level_color(ui, e.level);
                                ui.row()
                                    .w_fill()
                                    .h(24)
                                    .px(8)
                                    .gap(8)
                                    .items_center()
                                    .children(|ui| {
                                        ui.text(&e.timestamp).text_size(11).mono().muted().w(62);
                                        ui.text(e.level.label())
                                            .text_size(11)
                                            .mono()
                                            .text_color(col)
                                            .w(42);
                                        ui.text(&e.message).text_size(11).mono().truncate();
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
