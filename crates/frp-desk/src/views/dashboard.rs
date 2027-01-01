use cpui::{IconName, Tone, Ui};
use frp_core::ProcessState;

use crate::app::{FrpDeskApp, InstanceTab, NavPage};
use crate::views::{state_color, state_tone};

pub fn render(ui: &mut Ui<'_>, app: &mut FrpDeskApp) {
    let t = ui.theme();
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
            // Hero master control card (FlClash signature dashboard style)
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
                                    "隧道服务运行中"
                                } else {
                                    "隧道服务未启动"
                                })
                                .text_size(18)
                                .font_semibold();
                                if errors > 0 {
                                    ui.badge(format!("{errors} 个异常")).danger();
                                } else if running > 0 {
                                    ui.badge("正常").success();
                                } else {
                                    ui.badge("待机");
                                }
                            });
                            let sub = match &app.binary_status {
                                Some(path) => format!("frpc 内核：{path}"),
                                None => "未检测到 frpc 可执行文件，请在「设置」中指定或加入 PATH"
                                    .to_string(),
                            };
                            ui.text(sub).text_size(12).muted().truncate();
                        });
                    });

                    ui.row().gap(8).items_center().children(|ui| {
                        if running > 0 {
                            if ui
                                .button("全部停止")
                                .danger()
                                .icon(IconName::Stop)
                                .clicked()
                            {
                                app.stop_all();
                            }
                        } else if ui
                            .button("一键启动")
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
                    "运行实例",
                    format!("{running} / {total_inst}"),
                    "frps 服务器节点",
                    if running > 0 {
                        Tone::Success
                    } else {
                        Tone::Neutral
                    },
                );
                stat_card(
                    ui,
                    "启用隧道",
                    format!("{enabled_proxies} / {total_proxies}"),
                    "已勾选激活规则",
                    Tone::Accent,
                );
                stat_card(
                    ui,
                    "异常告警",
                    errors.to_string(),
                    "连接失败或进程错误",
                    if errors > 0 {
                        Tone::Danger
                    } else {
                        Tone::Neutral
                    },
                );
                stat_card(
                    ui,
                    "平均探测",
                    avg_latency,
                    "本地端口 TCP 延迟",
                    Tone::Neutral,
                );
            });

            // Instance overview section
            ui.row()
                .w_fill()
                .items_center()
                .justify_between()
                .children(|ui| {
                    ui.heading("实例总览").text_size(15).font_semibold();
                    ui.row().gap(8).children(|ui| {
                        if ui
                            .button("管理配置")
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
                        ui.empty("还没有 frpc 配置")
                            .icon(IconName::Server)
                            .description("创建一个服务器配置，或直接导入现有的 frpc.toml。");
                        if ui
                            .button("新建配置")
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
                                            ui.badge(rt.state.label()).tone(state_tone(rt.state));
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
                                        ui.text(format!(
                                            "隧道 {} 条启用 / {} 条总计{}",
                                            inst.enabled_proxy_count(),
                                            inst.proxies.len(),
                                            rt.pid
                                                .map(|p| format!(" · PID {p}"))
                                                .unwrap_or_default()
                                        ))
                                        .text_size(12)
                                        .muted();
                                    });

                                    if let Some(err) = &rt.last_error {
                                        ui.alert(err).danger();
                                    }

                                    ui.row().w_fill().gap(6).items_center().children(|ui| {
                                        if is_running {
                                            if ui
                                                .button("停止")
                                                .outline()
                                                .small()
                                                .icon(IconName::Stop)
                                                .clicked()
                                            {
                                                app.stop_instance_by_id(&inst.id);
                                            }
                                            if ui
                                                .button("重载")
                                                .ghost()
                                                .small()
                                                .icon(IconName::Refresh)
                                                .clicked()
                                            {
                                                app.reload_instance_by_id(&inst.id);
                                            }
                                        } else if ui
                                            .button("启动")
                                            .primary()
                                            .small()
                                            .icon(IconName::Play)
                                            .clicked()
                                        {
                                            app.start_instance_by_id(&inst.id);
                                        }
                                        ui.spacer();
                                        if ui
                                            .button("日志")
                                            .ghost()
                                            .small()
                                            .icon(IconName::Terminal)
                                            .clicked()
                                        {
                                            app.open_instance_logs_sheet(&inst.id);
                                        }
                                        if ui
                                            .button("配置")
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
