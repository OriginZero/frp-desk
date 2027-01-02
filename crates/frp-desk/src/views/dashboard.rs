use cpui::{IconName, Tone, Ui};
use frp_core::{ProcessState, ResolvedLanguage};

use crate::app::{FrpDeskApp, InstanceTab, NavPage};
use crate::i18n;
use crate::views::{state_color, state_tone};

pub fn render(ui: &mut Ui<'_>, app: &mut FrpDeskApp) {
    let t = ui.theme();
    let lang = app.lang();
    let s = app.s();
    let running = app.manager.running_count();
    let total_inst = app.config.instances.len();
    let enabled_proxies = app.config.total_enabled_proxies();
    let total_proxies = app.config.total_proxies();
    let errors = app.manager.error_count();

    let (latency_val, latency_hint, latency_tone) = {
        let mut sum = 0u64;
        let mut ok_cnt = 0u64;
        let mut total_probed = 0u64;
        for inst in &app.config.instances {
            if let Some(p) = app.server_probes.get(&inst.id) {
                total_probed += 1;
                if let Some(ms) = p.latency_ms {
                    sum += ms;
                    ok_cnt += 1;
                }
            }
        }
        if total_probed == 0 {
            let val = match lang {
                ResolvedLanguage::ZhCn => "未检测".to_string(),
                ResolvedLanguage::EnUs => "Pending".to_string(),
            };
            let hint = match lang {
                ResolvedLanguage::ZhCn => "点击测试服务器延迟".to_string(),
                ResolvedLanguage::EnUs => "Click to test server latency".to_string(),
            };
            (val, hint, Tone::Neutral)
        } else if ok_cnt == 0 {
            let val = match lang {
                ResolvedLanguage::ZhCn => "超时".to_string(),
                ResolvedLanguage::EnUs => "Timeout".to_string(),
            };
            let hint = match lang {
                ResolvedLanguage::ZhCn => format!("0/{total_probed} 服务器 · 点击重测"),
                ResolvedLanguage::EnUs => format!("0/{total_probed} servers · Click to retry"),
            };
            (val, hint, Tone::Danger)
        } else {
            let val = format!("{} ms", sum / ok_cnt);
            let hint = match lang {
                ResolvedLanguage::ZhCn => format!("{ok_cnt}/{total_probed} 服务器 · 点击重测"),
                ResolvedLanguage::EnUs => {
                    format!("{ok_cnt}/{total_probed} servers · Click to retry")
                }
            };
            let tone = if ok_cnt == total_probed {
                Tone::Success
            } else {
                Tone::Warning
            };
            (val, hint, tone)
        }
    };

    ui.scroll().fill().children(|ui| {
        ui.column().w_fill().p(22).gap(18).children(|ui| {
            // Master service control card
            ui.row()
                .w_fill()
                .p(20)
                .gap(16)
                .rounded_lg()
                .bg_surface()
                .border(
                    1,
                    if running > 0 {
                        t.accent.alpha(0.35)
                    } else {
                        t.border
                    },
                )
                .shadow_sm()
                .items_center()
                .justify_between()
                .children(|ui| {
                    ui.row().gap(14).items_center().children(|ui| {
                        let icon_bg = if errors > 0 {
                            t.danger.alpha(0.14)
                        } else if running > 0 {
                            t.success.alpha(0.14)
                        } else {
                            t.muted
                        };
                        let icon_fg = if errors > 0 {
                            t.danger
                        } else if running > 0 {
                            t.success
                        } else {
                            t.muted_foreground
                        };
                        ui.row()
                            .w(52)
                            .h(52)
                            .rounded(14)
                            .bg(icon_bg)
                            .items_center()
                            .justify_center()
                            .children(|ui| {
                                ui.icon(IconName::Power).size(24).text_color(icon_fg);
                            });

                        ui.column().gap(4).children(|ui| {
                            ui.row().gap(8).items_center().children(|ui| {
                                ui.heading(if running > 0 {
                                    s.svc_running
                                } else {
                                    s.svc_stopped
                                })
                                .text_size(18)
                                .font_semibold();
                                if errors > 0 {
                                    let lbl = match lang {
                                        ResolvedLanguage::ZhCn => format!("{errors} 个异常"),
                                        ResolvedLanguage::EnUs => format!("{errors} error(s)"),
                                    };
                                    ui.badge(lbl).danger();
                                } else if running > 0 {
                                    ui.badge(s.ok).success();
                                } else {
                                    ui.badge(s.standby);
                                }
                            });
                            let sub = match &app.binary_status {
                                Some(path) => match lang {
                                    ResolvedLanguage::ZhCn => format!("FRPC 内核：{path}"),
                                    ResolvedLanguage::EnUs => format!("FRPC binary: {path}"),
                                },
                                None => s.frpc_not_found_hint.to_string(),
                            };
                            ui.text(sub).text_size(12).muted().truncate();
                        });
                    });

                    ui.row().gap(8).items_center().children(|ui| {
                        let can_stop_all = running > 0 || app.has_pending_reconnects();
                        if can_stop_all {
                            if ui
                                .button(s.stop_all)
                                .danger()
                                .icon(IconName::Stop)
                                .clicked()
                            {
                                app.stop_all();
                            }
                        } else if ui
                            .button(s.start_now)
                            .primary()
                            .icon(IconName::Play)
                            .clicked()
                        {
                            app.start_all();
                        }
                    });
                });

            // 4-column responsive KPI grid
            ui.grid(190).w_fill().gap(14).children(|ui| {
                stat_card(
                    ui,
                    s.kpi_instances,
                    format!("{running} / {total_inst}"),
                    s.kpi_instances_hint,
                    if running > 0 {
                        Tone::Success
                    } else {
                        Tone::Neutral
                    },
                );
                stat_card(
                    ui,
                    s.kpi_proxies,
                    format!("{enabled_proxies} / {total_proxies}"),
                    s.kpi_proxies_hint,
                    Tone::Accent,
                );
                let err_hint = if errors > 0 {
                    match lang {
                        ResolvedLanguage::ZhCn => "点击查看错误详情",
                        ResolvedLanguage::EnUs => "Click to view details",
                    }
                } else {
                    s.kpi_errors_hint
                };
                if stat_card_interactive(
                    ui,
                    s.kpi_errors,
                    errors.to_string(),
                    err_hint,
                    if errors > 0 {
                        Tone::Danger
                    } else {
                        Tone::Neutral
                    },
                    errors > 0,
                ) {
                    app.open_error_details_sheet();
                }
                let server_probing = app.is_probing_any_server();
                let lat_clicked = if server_probing {
                    let (_, resp) = ui
                        .column()
                        .p(16)
                        .gap(6)
                        .rounded_lg()
                        .bg_surface()
                        .bordered()
                        .shadow_sm()
                        .children_with_response(|ui| {
                            ui.text(s.kpi_latency).text_size(12).muted().truncate();
                            ui.row().gap(8).items_center().children(|ui| {
                                ui.spinner().size(18);
                                ui.text(match lang {
                                    ResolvedLanguage::ZhCn => "测速中",
                                    ResolvedLanguage::EnUs => "Testing",
                                })
                                .text_size(18)
                                .font_semibold()
                                .muted();
                            });
                            ui.text(match lang {
                                ResolvedLanguage::ZhCn => "正在检测服务器延迟…",
                                ResolvedLanguage::EnUs => "Checking server latency…",
                            })
                            .text_size(11)
                            .muted()
                            .truncate();
                        });
                    let _ = resp;
                    false
                } else {
                    stat_card_interactive(
                        ui,
                        s.kpi_latency,
                        latency_val,
                        &latency_hint,
                        latency_tone,
                        !app.config.instances.is_empty(),
                    )
                };
                if lat_clicked {
                    app.probe_all_servers(Some(ui.waker()));
                }
            });

            // Instance overview section
            ui.row()
                .w_fill()
                .items_center()
                .justify_between()
                .children(|ui| {
                    ui.heading(s.instance_overview)
                        .text_size(15)
                        .font_semibold();
                    ui.row().gap(8).children(|ui| {
                        if ui
                            .button(s.manage_profiles)
                            .ghost()
                            .small()
                            .icon_end(IconName::ChevronRight)
                            .clicked()
                        {
                            app.page = NavPage::Profiles;
                        }
                    });
                });

            if app.config.instances.is_empty() {
                ui.column()
                    .w_fill()
                    .p(36)
                    .rounded_lg()
                    .bg_surface()
                    .bordered()
                    .items_center()
                    .gap(10)
                    .children(|ui| {
                        ui.empty(s.no_frpc_profiles)
                            .icon(IconName::Server)
                            .description(s.no_frpc_profiles_desc);
                        if ui
                            .button(s.new_profile)
                            .primary()
                            .icon(IconName::Plus)
                            .clicked()
                        {
                            app.open_new_instance_sheet();
                        }
                    });
            } else {
                let instances = app.config.instances.clone();
                ui.grid(300).w_fill().gap(14).children(|ui| {
                    for inst in instances {
                        ui.key(&inst.id, |ui| {
                            let rt = app.manager.runtime(&inst.id);
                            let is_running =
                                matches!(rt.state, ProcessState::Running | ProcessState::Starting);
                            let dot = state_color(ui, rt.state);

                            ui.column()
                                .p(16)
                                .gap(12)
                                .rounded_lg()
                                .bg_surface()
                                .bordered()
                                .shadow_sm()
                                .children(|ui| {
                                    ui.row().w_fill().items_center().justify_between().children(
                                        |ui| {
                                            ui.row().gap(8).items_center().children(|ui| {
                                                ui.row().w(9).h(9).rounded_full().bg(dot);
                                                ui.heading(&inst.name)
                                                    .text_size(15)
                                                    .font_semibold()
                                                    .truncate();
                                            });
                                            ui.row().gap(6).items_center().children(|ui| {
                                                if rt.has_connection_error
                                                    && rt.state == ProcessState::Running
                                                {
                                                    let warn_lbl = match lang {
                                                        ResolvedLanguage::ZhCn => "有告警",
                                                        ResolvedLanguage::EnUs => "Alerts",
                                                    };
                                                    let tip = match lang {
                                                        ResolvedLanguage::ZhCn => {
                                                            "详情已记录在日志中，点击下方「日志」查看"
                                                        }
                                                        ResolvedLanguage::EnUs => {
                                                            "See Logs below for error details"
                                                        }
                                                    };
                                                    ui.badge(warn_lbl).warning().tooltip(tip);
                                                }
                                                ui.badge(i18n::process_state_label(rt.state, lang))
                                                    .tone(state_tone(rt.state));
                                            });
                                        },
                                    );

                                    ui.column().gap(3).children(|ui| {
                                        ui.text(format!(
                                            "{}:{} · {}",
                                            inst.server_addr,
                                            inst.server_port,
                                            inst.transport.protocol.as_str().to_uppercase()
                                        ))
                                        .text_size(12)
                                        .mono()
                                        .muted()
                                        .truncate();
                                        let pid_str = rt
                                            .pid
                                            .map(|p| format!(" · PID {p}"))
                                            .unwrap_or_default();
                                        let summary = match lang {
                                            ResolvedLanguage::ZhCn => format!(
                                                "隧道 {} 条启用 / {} 条总计{pid_str}",
                                                inst.enabled_proxy_count(),
                                                inst.proxies.len()
                                            ),
                                            ResolvedLanguage::EnUs => format!(
                                                "{} / {} proxies enabled{pid_str}",
                                                inst.enabled_proxy_count(),
                                                inst.proxies.len()
                                            ),
                                        };
                                        ui.text(summary).text_size(12).muted();
                                    });

                                    ui.row().w_fill().gap(6).items_center().children(|ui| {
                                        if is_running {
                                            if ui
                                                .button(s.stop)
                                                .outline()
                                                .small()
                                                .icon(IconName::Stop)
                                                .clicked()
                                            {
                                                app.stop_instance_by_id(&inst.id);
                                            }
                                            if ui
                                                .button(s.reload)
                                                .ghost()
                                                .small()
                                                .icon(IconName::Refresh)
                                                .clicked()
                                            {
                                                app.reload_instance_by_id(&inst.id);
                                            }
                                        } else if ui
                                            .button(s.start)
                                            .primary()
                                            .small()
                                            .icon(IconName::Play)
                                            .clicked()
                                        {
                                            app.start_instance_by_id(&inst.id);
                                        }
                                        ui.spacer();
                                        if ui
                                            .button(s.logs)
                                            .ghost()
                                            .small()
                                            .icon(IconName::Terminal)
                                            .clicked()
                                        {
                                            app.open_instance_logs_sheet(&inst.id);
                                        }
                                        if ui
                                            .button(s.config)
                                            .ghost()
                                            .small()
                                            .icon(IconName::Edit)
                                            .clicked()
                                        {
                                            app.open_edit_instance_sheet(
                                                &inst.id,
                                                InstanceTab::Server,
                                            );
                                        }
                                    });
                                });
                        });
                    }
                });
            }
        });
    });
}

fn stat_card(ui: &mut Ui<'_>, label: &str, value: String, hint: &str, tone: Tone) {
    let _ = stat_card_interactive(ui, label, value, hint, tone, false);
}

fn stat_card_interactive(
    ui: &mut Ui<'_>,
    label: &str,
    value: String,
    hint: &str,
    tone: Tone,
    clickable: bool,
) -> bool {
    let t = ui.theme();
    let value_color = match tone {
        Tone::Success => t.success,
        Tone::Danger => t.danger,
        Tone::Warning => t.warning,
        Tone::Accent => t.accent,
        Tone::Neutral => t.foreground,
    };
    let hover_border = if tone == Tone::Danger {
        t.danger
    } else {
        t.accent
    };
    let col = ui
        .column()
        .p(16)
        .gap(6)
        .rounded_lg()
        .bg_surface()
        .bordered()
        .shadow_sm();
    let col = if clickable {
        col.border(1, hover_border.alpha(0.45))
            .hover(|st| st.border(1, hover_border))
    } else {
        col
    };
    let (_, resp) = col.children_with_response(|ui| {
        ui.text(label).text_size(12).muted().truncate();
        ui.text(value)
            .text_size(22)
            .font_semibold()
            .text_color(value_color)
            .truncate();
        ui.text(hint).text_size(11).muted().truncate();
    });
    clickable && resp.clicked()
}
