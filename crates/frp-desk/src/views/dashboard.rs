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

    let avg_latency = {
        let mut sum = 0u64;
        let mut cnt = 0u64;
        for p in app.probes.values() {
            if let Some(ms) = p.latency_ms {
                sum += ms;
                cnt += 1;
            }
        }
        if cnt > 0 {
            format!("{} ms", sum / cnt)
        } else {
            "—".to_string()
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
                        if running > 0 {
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
                stat_card(
                    ui,
                    s.kpi_errors,
                    errors.to_string(),
                    s.kpi_errors_hint,
                    if errors > 0 {
                        Tone::Danger
                    } else {
                        Tone::Neutral
                    },
                );
                stat_card(
                    ui,
                    s.kpi_latency,
                    avg_latency,
                    s.kpi_latency_hint,
                    Tone::Neutral,
                );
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
                            let is_running = rt.state == ProcessState::Running;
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
                                            ui.badge(i18n::process_state_label(rt.state, lang))
                                                .tone(state_tone(rt.state));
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

                                    if let Some(err) = &rt.last_error {
                                        ui.alert(err).danger();
                                    }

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
    ui.column()
        .p(16)
        .gap(6)
        .rounded_lg()
        .bg_surface()
        .bordered()
        .shadow_sm()
        .children(|ui| {
            ui.statistic(label, value).change(hint, tone);
        });
}
