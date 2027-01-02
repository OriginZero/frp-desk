use cpui::{IconName, Tone, Ui};
use frp_core::{ProcessState, ProxyType, ResolvedLanguage};

use crate::app::FrpDeskApp;

pub fn render(ui: &mut Ui<'_>, app: &mut FrpDeskApp) {
    let t = ui.theme();
    let lang = app.lang();
    let s = app.s();

    ui.column().fill().children(|ui| {
        // Search and filter toolbar
        ui.column()
            .w_fill()
            .px(22)
            .py(14)
            .gap(10)
            .bg(t.surface)
            .border_b(1, t.border)
            .children(|ui| {
                ui.row().w_fill().gap(10).items_center().children(|ui| {
                    ui.text_input(&mut app.proxy_search)
                        .placeholder(s.proxy_search_placeholder)
                        .w(280);

                    let mut inst_options: Vec<(String, String)> =
                        vec![(String::new(), s.all_instances.to_string())];
                    for inst in &app.config.instances {
                        inst_options.push((inst.id.clone(), inst.name.clone()));
                    }
                    ui.select(&mut app.proxy_instance_filter, &inst_options)
                        .w(180);

                    ui.spacer();

                    let any_probing = app.is_probing_any_proxy();
                    if ui
                        .button(if any_probing {
                            match lang {
                                ResolvedLanguage::ZhCn => "测速中",
                                ResolvedLanguage::EnUs => "Testing",
                            }
                        } else {
                            s.probe_all
                        })
                        .outline()
                        .small()
                        .icon(IconName::Wifi)
                        .disabled(any_probing)
                        .clicked()
                    {
                        let targets: Vec<_> = app
                            .config
                            .instances
                            .iter()
                            .filter(|inst| {
                                app.proxy_instance_filter.is_empty()
                                    || app.proxy_instance_filter == inst.id
                            })
                            .flat_map(|inst| {
                                inst.proxies
                                    .iter()
                                    .map(move |p| (inst.server_addr.clone(), p.clone(), true))
                            })
                            .collect();
                        let count = targets.len();
                        let waker = ui.waker();
                        for (server_addr, p, probe_public) in targets {
                            app.probe_proxy(&server_addr, &p, probe_public, Some(waker.clone()));
                        }
                        let msg = match lang {
                            ResolvedLanguage::ZhCn => format!("正在检测 {count} 条隧道延迟…"),
                            ResolvedLanguage::EnUs => {
                                format!("Checking latency for {count} proxy rule(s)…")
                            }
                        };
                        app.notify(Tone::Neutral, msg);
                    }

                    if !app.config.instances.is_empty()
                        && ui
                            .button(s.new_tunnel)
                            .primary()
                            .small()
                            .icon(IconName::Plus)
                            .clicked()
                    {
                        let target_id = if !app.proxy_instance_filter.is_empty() {
                            app.proxy_instance_filter.clone()
                        } else {
                            app.config.instances[0].id.clone()
                        };
                        app.open_new_proxy_sheet(target_id);
                    }
                });

                // Type filter pills
                ui.flow().w_fill().gap(6).children(|ui| {
                    let all_active = app.proxy_type_filter.is_none();
                    let btn = ui.button(s.all).small();
                    if (if all_active {
                        btn.primary()
                    } else {
                        btn.ghost()
                    })
                    .clicked()
                    {
                        app.proxy_type_filter = None;
                    }
                    for ptype in ProxyType::ALL {
                        let active = app.proxy_type_filter == Some(ptype);
                        let btn = ui.button(ptype.label()).small();
                        if (if active { btn.primary() } else { btn.ghost() }).clicked() {
                            app.proxy_type_filter = Some(ptype);
                        }
                    }
                });
            });

        // Filtered proxy list
        let query = app.proxy_search.trim().to_ascii_lowercase();
        let mut items = Vec::new();
        for inst in &app.config.instances {
            if !app.proxy_instance_filter.is_empty() && app.proxy_instance_filter != inst.id {
                continue;
            }
            for p in &inst.proxies {
                if let Some(tf) = app.proxy_type_filter
                    && p.proxy_type != tf
                {
                    continue;
                }
                if !query.is_empty() {
                    let hay = format!(
                        "{} {} {} {} {}",
                        p.name,
                        p.local_endpoint(),
                        p.public_endpoint(&inst.server_addr),
                        p.remark,
                        inst.name
                    )
                    .to_ascii_lowercase();
                    if !hay.contains(&query) {
                        continue;
                    }
                }
                items.push((
                    inst.id.clone(),
                    inst.name.clone(),
                    inst.server_addr.clone(),
                    p.clone(),
                ));
            }
        }

        ui.scroll().w_fill().h(cpui::Sizing::FILL).children(|ui| {
            ui.column().w_fill().p(22).gap(12).children(|ui| {
                if items.is_empty() {
                    ui.column()
                        .w_fill()
                        .p(40)
                        .rounded_lg()
                        .bg_surface()
                        .bordered()
                        .items_center()
                        .gap(10)
                        .children(|ui| {
                            ui.empty(s.no_matching_tunnels)
                                .icon(IconName::Globe)
                                .description(s.no_matching_tunnels_desc);
                        });
                    return;
                }

                let mut toggle_change: Option<(String, String, bool)> = None;

                ui.grid(320).w_fill().gap(12).children(|ui| {
                    for (inst_id, inst_name, server_addr, proxy) in items {
                        ui.key(&proxy.id, |ui| {
                            let public_addr = proxy.public_endpoint(&server_addr);
                            let local_addr = proxy.local_endpoint();
                            let probe = app.probes.get(&proxy.id).cloned();
                            let pub_probe = app.public_probes.get(&proxy.id).cloned();
                            let probing_local = app.is_probing_local(&proxy.id);
                            let probing_pub = app.is_probing_public(&proxy.id);
                            let probing_this = probing_local || probing_pub;
                            let rt = app.manager.runtime(&inst_id);
                            let inst_running = rt.state == ProcessState::Running;
                            let proxy_rt = rt.proxy_status(&proxy.name).cloned();
                            let mut enabled = proxy.enabled;

                            ui.column()
                                .p(15)
                                .gap(10)
                                .rounded_lg()
                                .bg_surface()
                                .border(
                                    1,
                                    if enabled {
                                        t.border
                                    } else {
                                        t.border.alpha(0.6)
                                    },
                                )
                                .shadow_sm()
                                .children(|ui| {
                                    ui.row()
                                        .w_fill()
                                        .items_center()
                                        .justify_between()
                                        .gap(8)
                                        .children(|ui| {
                                            ui.row().gap(8).items_center().children(|ui| {
                                                ui.badge(proxy.proxy_type.label()).primary();
                                                ui.heading(&proxy.name)
                                                    .text_size(14)
                                                    .font_semibold()
                                                    .truncate();
                                            });
                                            if ui.switch(&mut enabled, "").small().changed() {
                                                toggle_change = Some((
                                                    inst_id.clone(),
                                                    proxy.id.clone(),
                                                    enabled,
                                                ));
                                            }
                                        });

                                    ui.column()
                                        .w_fill()
                                        .p(10)
                                        .gap(6)
                                        .rounded_md()
                                        .bg(t.muted.alpha(0.5))
                                        .children(|ui| {
                                            // Public endpoint row: fixed label + left-aligned addr + single right-aligned badge
                                            ui.row()
                                                .w_fill()
                                                .gap(8)
                                                .items_center()
                                                .children(|ui| {
                                                    ui.text(s.public_addr)
                                                        .text_size(12)
                                                        .muted()
                                                        .w(52);
                                                    ui.text(&public_addr)
                                                        .text_size(12)
                                                        .mono()
                                                        .truncate()
                                                        .w(cpui::Sizing::FILL);

                                                    let proxy_err =
                                                        if inst_running && enabled {
                                                            proxy_rt.as_ref().and_then(|ps| {
                                                                let st = ps
                                                                    .status
                                                                    .to_ascii_lowercase();
                                                                if !ps.err.is_empty()
                                                                    || st.contains("err")
                                                                    || st.contains("fail")
                                                                {
                                                                    Some(ps.err.clone())
                                                                } else {
                                                                    None
                                                                }
                                                            })
                                                        } else {
                                                            None
                                                        };

                                                    if probing_pub {
                                                        ui.spinner().size(13);
                                                    } else if let Some(err_msg) = proxy_err {
                                                        let tip = if err_msg.is_empty() {
                                                            match lang {
                                                                ResolvedLanguage::ZhCn => {
                                                                    "代理状态异常，请在日志中查看详情"
                                                                        .to_string()
                                                                }
                                                                ResolvedLanguage::EnUs => {
                                                                    "Proxy error; check Logs for details"
                                                                        .to_string()
                                                                }
                                                            }
                                                        } else {
                                                            err_msg
                                                        };
                                                        ui.badge(s.error_badge)
                                                            .danger()
                                                            .tooltip(tip);
                                                    } else if let Some(res) = &pub_probe {
                                                        if res.ok {
                                                            let ms = res.latency_ms.unwrap_or(1);
                                                            let tip = match lang {
                                                                ResolvedLanguage::ZhCn => format!(
                                                                    "公网端点 {public_addr} TCP 可达（{ms} ms）"
                                                                ),
                                                                ResolvedLanguage::EnUs => format!(
                                                                    "Public endpoint {public_addr} reachable via TCP ({ms} ms)"
                                                                ),
                                                            };
                                                            ui.badge(format!("{ms} ms"))
                                                                .success()
                                                                .tooltip(tip);
                                                        } else {
                                                            let tip = match lang {
                                                                ResolvedLanguage::ZhCn => {
                                                                    if inst_running {
                                                                        format!(
                                                                            "连不上公网端点 {public_addr}（{}）",
                                                                            res.detail
                                                                        )
                                                                    } else {
                                                                        format!(
                                                                            "连不上公网端点 {public_addr}（实例未运行；{}）",
                                                                            res.detail
                                                                        )
                                                                    }
                                                                }
                                                                ResolvedLanguage::EnUs => {
                                                                    if inst_running {
                                                                        format!(
                                                                            "Cannot connect to {public_addr} ({})",
                                                                            res.detail
                                                                        )
                                                                    } else {
                                                                        format!(
                                                                            "Cannot connect to {public_addr} (stopped; {})",
                                                                            res.detail
                                                                        )
                                                                    }
                                                                }
                                                            };
                                                            ui.badge(s.unreachable_badge)
                                                                .danger()
                                                                .tooltip(tip);
                                                        }
                                                    } else if !inst_running {
                                                        let lbl = match lang {
                                                            ResolvedLanguage::ZhCn => "未启动",
                                                            ResolvedLanguage::EnUs => "Stopped",
                                                        };
                                                        let tip = match lang {
                                                            ResolvedLanguage::ZhCn => {
                                                                "实例未运行，未自动探测公网；点击右下角测延迟可手动检测"
                                                            }
                                                            ResolvedLanguage::EnUs => {
                                                                "Instance not running; click Ping to test public endpoint manually"
                                                            }
                                                        };
                                                        ui.badge(lbl).tooltip(tip);
                                                    } else if enabled
                                                        && let Some(ps) = &proxy_rt
                                                        && !ps
                                                            .status
                                                            .eq_ignore_ascii_case("running")
                                                    {
                                                        ui.badge(s.syncing_badge).warning();
                                                    }
                                                });

                                            // Local endpoint row: fixed label + left-aligned addr + single right-aligned badge
                                            ui.row()
                                                .w_fill()
                                                .gap(8)
                                                .items_center()
                                                .children(|ui| {
                                                    ui.text(s.local_addr)
                                                        .text_size(12)
                                                        .muted()
                                                        .w(52);
                                                    ui.text(&local_addr)
                                                        .text_size(12)
                                                        .mono()
                                                        .truncate()
                                                        .w(cpui::Sizing::FILL);

                                                    if probing_local {
                                                        ui.spinner().size(13);
                                                    } else {
                                                        match &probe {
                                                            Some(res) if res.ok => {
                                                                let ms =
                                                                    res.latency_ms.unwrap_or(1);
                                                                let tip = match lang {
                                                                    ResolvedLanguage::ZhCn => {
                                                                        format!(
                                                                            "本地端口 {local_addr} TCP 可达（{ms} ms）"
                                                                        )
                                                                    }
                                                                    ResolvedLanguage::EnUs => {
                                                                        format!(
                                                                            "Local port {local_addr} reachable via TCP ({ms} ms)"
                                                                        )
                                                                    }
                                                                };
                                                                ui.badge(format!("{ms} ms"))
                                                                    .success()
                                                                    .tooltip(tip);
                                                            }
                                                            Some(res) => {
                                                                let tip = match lang {
                                                                    ResolvedLanguage::ZhCn => {
                                                                        if proxy.proxy_type
                                                                            == ProxyType::Udp
                                                                        {
                                                                            format!(
                                                                                "无法探测本地端口 {local_addr}：UDP 隧道不支持 TCP 探测"
                                                                            )
                                                                        } else {
                                                                            format!(
                                                                                "连不上本地端口 {local_addr}（{}）",
                                                                                res.detail
                                                                            )
                                                                        }
                                                                    }
                                                                    ResolvedLanguage::EnUs => {
                                                                        if proxy.proxy_type
                                                                            == ProxyType::Udp
                                                                        {
                                                                            format!(
                                                                                "Cannot probe {local_addr}: UDP proxies are not TCP-probeable"
                                                                            )
                                                                        } else {
                                                                            format!(
                                                                                "Cannot connect to {local_addr} ({})",
                                                                                res.detail
                                                                            )
                                                                        }
                                                                    }
                                                                };
                                                                ui.badge(s.unreachable_badge)
                                                                    .danger()
                                                                    .tooltip(tip);
                                                            }
                                                            None => {}
                                                        }
                                                    }
                                                });

                                            // Instance row: fixed label + left-aligned instance name
                                            ui.row()
                                                .w_fill()
                                                .gap(8)
                                                .items_center()
                                                .children(|ui| {
                                                    ui.text(s.belongs_to)
                                                        .text_size(12)
                                                        .muted()
                                                        .w(52);
                                                    ui.text(&inst_name)
                                                        .text_size(12)
                                                        .muted()
                                                        .truncate()
                                                        .w(cpui::Sizing::FILL);
                                                });
                                        });

                                    ui.row().w_fill().gap(6).items_center().children(|ui| {
                                        if !proxy.remark.is_empty() {
                                            ui.text(&proxy.remark).text_size(11).muted().truncate();
                                        }

                                        ui.spacer();

                                        ui.copy_button(&public_addr).small();
                                        if probing_this {
                                            ui.row()
                                                .w(28)
                                                .h(26)
                                                .items_center()
                                                .justify_center()
                                                .children(|ui| {
                                                    ui.spinner().size(13);
                                                });
                                        } else if ui
                                            .button(s.probe)
                                            .ghost()
                                            .small()
                                            .icon(IconName::Wifi)
                                            .icon_only()
                                            .tooltip(s.probe)
                                            .clicked()
                                        {
                                            let waker = ui.waker();
                                            app.probe_proxy(
                                                &server_addr,
                                                &proxy,
                                                true,
                                                Some(waker),
                                            );
                                        }
                                        if ui
                                            .button(s.edit)
                                            .ghost()
                                            .small()
                                            .icon(IconName::Edit)
                                            .icon_only()
                                            .tooltip(s.edit)
                                            .clicked()
                                        {
                                            app.open_edit_proxy_sheet(&inst_id, &proxy.id);
                                        }
                                        if ui
                                            .button(s.delete)
                                            .ghost()
                                            .small()
                                            .icon(IconName::Trash)
                                            .icon_only()
                                            .tooltip(s.delete)
                                            .clicked()
                                        {
                                            app.pending_delete_proxy = Some((
                                                inst_id.clone(),
                                                proxy.id.clone(),
                                                proxy.name.clone(),
                                            ));
                                        }
                                    });
                                });
                        });
                    }
                });

                if let Some((inst_id, proxy_id, enabled)) = toggle_change {
                    if let Some(inst) = app.config.instances.iter_mut().find(|i| i.id == inst_id)
                        && let Some(p) = inst.proxies.iter_mut().find(|p| p.id == proxy_id)
                    {
                        p.enabled = enabled;
                    }
                    app.save_config();
                    if app.manager.runtime(&inst_id).state == ProcessState::Running {
                        app.reload_instance_by_id(&inst_id);
                    }
                }
            });
        });
    });
}
