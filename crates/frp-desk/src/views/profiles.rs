use cpui::{IconName, Tone, Ui};
use frp_core::{ProcessState, generate_frpc_toml};

use crate::app::{FrpDeskApp, InstanceTab};
use crate::views::{state_color, state_tone};

pub fn render(ui: &mut Ui<'_>, app: &mut FrpDeskApp) {
    let t = ui.theme();
    let total = app.config.instances.len();
    let running = app.manager.running_count();

    ui.column().fill().children(|ui| {
        // Content action toolbar (kept out of the window title bar)
        ui.row()
            .w_fill()
            .px(22)
            .py(12)
            .gap(10)
            .bg(t.surface)
            .border_b(1, t.border)
            .items_center()
            .justify_between()
            .children(|ui| {
                ui.text(format!("共 {total} 个节点 · {running} 个运行中"))
                    .text_size(12)
                    .muted();
                ui.row().gap(8).items_center().children(|ui| {
                    if ui
                        .button("导入 TOML")
                        .outline()
                        .icon(IconName::Upload)
                        .small()
                        .clicked()
                    {
                        let dlg = cpui::FileDialog::open_file()
                            .title("导入 frpc.toml")
                            .filter("TOML 配置", &["toml"]);
                        ui.show_file_dialog("import-toml", dlg);
                    }
                    if ui
                        .button("新建配置")
                        .primary()
                        .icon(IconName::Plus)
                        .small()
                        .clicked()
                    {
                        app.open_new_instance_sheet();
                    }
                });
            });

        ui.scroll().w_fill().h(cpui::Sizing::FILL).children(|ui| {
            ui.column().w_fill().p(22).gap(16).children(|ui| {
                if app.config.instances.is_empty() {
                    ui.column()
                        .w_fill()
                        .p(40)
                        .rounded_lg()
                        .bg_surface()
                        .bordered()
                        .items_center()
                        .gap(12)
                        .children(|ui| {
                            ui.empty("暂无服务器配置")
                                .icon(IconName::Server)
                                .description(
                                    "点击上方「新建配置」或「导入 TOML」添加第一个 FRPS 节点。",
                                );
                            ui.row().gap(8).children(|ui| {
                                if ui
                                    .button("导入 TOML")
                                    .outline()
                                    .icon(IconName::Upload)
                                    .clicked()
                                {
                                    let dlg = cpui::FileDialog::open_file()
                                        .title("导入 frpc.toml")
                                        .filter("TOML 配置", &["toml"]);
                                    ui.show_file_dialog("import-toml", dlg);
                                }
                                if ui
                                    .button("新建配置")
                                    .primary()
                                    .icon(IconName::Plus)
                                    .clicked()
                                {
                                    app.open_new_instance_sheet();
                                }
                            });
                        });
                    return;
                }

                let instances = app.config.instances.clone();
                ui.grid(360).w_fill().gap(14).children(|ui| {
                    for inst in instances {
                        ui.key(&inst.id, |ui| {
                            let rt = app.manager.runtime(&inst.id);
                            let is_running = rt.state == ProcessState::Running;
                            let dot = state_color(ui, rt.state);

                            ui.column()
                                .p(18)
                                .gap(12)
                                .rounded_lg()
                                .bg_surface()
                                .bordered()
                                .shadow_sm()
                                .overflow_hidden()
                                .children(|ui| {
                                    ui.row().w_fill().items_center().justify_between().children(
                                        |ui| {
                                            ui.row().gap(8).items_center().children(|ui| {
                                                ui.row().w(9).h(9).rounded_full().bg(dot);
                                                ui.heading(&inst.name)
                                                    .text_size(16)
                                                    .font_semibold()
                                                    .truncate();
                                            });
                                            ui.row().gap(6).items_center().children(|ui| {
                                                if inst.auto_start {
                                                    ui.badge("自启").primary();
                                                }
                                                ui.badge(rt.state.label())
                                                    .tone(state_tone(rt.state));
                                            });
                                        },
                                    );

                                    if !inst.remark.is_empty() {
                                        ui.text(&inst.remark).text_size(12).muted().truncate();
                                    }

                                    ui.column()
                                        .w_fill()
                                        .p(10)
                                        .gap(4)
                                        .rounded_md()
                                        .bg_muted()
                                        .children(|ui| {
                                            ui.row().w_fill().justify_between().gap(8).children(
                                                |ui| {
                                                    ui.text("服务器").text_size(12).muted();
                                                    ui.text(format!(
                                                        "{}:{}",
                                                        inst.server_addr, inst.server_port
                                                    ))
                                                    .text_size(12)
                                                    .mono()
                                                    .truncate();
                                                },
                                            );
                                            ui.row().w_fill().justify_between().children(|ui| {
                                                ui.text("协议 / 鉴权").text_size(12).muted();
                                                ui.text(format!(
                                                    "{} · {}",
                                                    inst.transport.protocol.as_str().to_uppercase(),
                                                    inst.auth_method.label()
                                                ))
                                                .text_size(12);
                                            });
                                            ui.row().w_fill().justify_between().children(|ui| {
                                                ui.text("管理端口 / 隧道").text_size(12).muted();
                                                ui.text(format!(
                                                    ":{} · {}/{} 启用",
                                                    inst.web_server.port,
                                                    inst.enabled_proxy_count(),
                                                    inst.proxies.len()
                                                ))
                                                .text_size(12);
                                            });
                                        });

                                    ui.row().w_fill().gap(4).items_center().children(|ui| {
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
                                            .button("TOML")
                                            .ghost()
                                            .small()
                                            .icon(IconName::Code)
                                            .icon_only()
                                            .tooltip("查看 TOML 配置")
                                            .clicked()
                                        {
                                            app.open_edit_instance_sheet(
                                                &inst.id,
                                                InstanceTab::Toml,
                                            );
                                        }
                                        if ui
                                            .button("日志")
                                            .ghost()
                                            .small()
                                            .icon(IconName::Terminal)
                                            .icon_only()
                                            .tooltip("查看实时日志")
                                            .clicked()
                                        {
                                            app.open_instance_logs_sheet(&inst.id);
                                        }
                                        if ui
                                            .button("编辑")
                                            .ghost()
                                            .small()
                                            .icon(IconName::Edit)
                                            .icon_only()
                                            .tooltip("编辑实例配置")
                                            .clicked()
                                        {
                                            app.open_edit_instance_sheet(
                                                &inst.id,
                                                InstanceTab::Server,
                                            );
                                        }
                                        if ui
                                            .button("复制配置")
                                            .ghost()
                                            .small()
                                            .icon(IconName::Copy)
                                            .icon_only()
                                            .tooltip("复制 frpc.toml")
                                            .clicked()
                                        {
                                            let toml = generate_frpc_toml(&inst);
                                            ui.copy_text(toml);
                                            app.notify(Tone::Success, "已复制 frpc.toml 内容");
                                        }
                                        if ui
                                            .button("删除")
                                            .ghost()
                                            .small()
                                            .icon(IconName::Trash)
                                            .icon_only()
                                            .tooltip("删除实例")
                                            .clicked()
                                        {
                                            app.pending_delete_instance =
                                                Some((inst.id.clone(), inst.name.clone()));
                                        }
                                    });
                                });
                        });
                    }
                });
            });
        });
    });
}
