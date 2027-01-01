use cpui::{IconName, Tone, Ui};
use frp_core::{ProcessState, generate_frpc_toml};

use crate::app::{FrpDeskApp, InstanceTab};
use crate::views::{state_color, state_tone};

pub fn render(ui: &mut Ui<'_>, app: &mut FrpDeskApp) {
    ui.scroll().fill().children(|ui| {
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
                                "点击右上角「新建配置」或「导入 TOML」添加第一个 frps 节点。",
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
            ui.grid(320).w_fill().gap(14).children(|ui| {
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
                            .children(|ui| {
                                ui.row()
                                    .w_fill()
                                    .items_center()
                                    .justify_between()
                                    .children(|ui| {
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
                                            ui.badge(rt.state.label()).tone(state_tone(rt.state));
                                        });
                                    });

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
                                        ui.row().w_fill().justify_between().children(|ui| {
                                            ui.text("服务器").text_size(12).muted();
                                            ui.text(format!(
                                                "{}:{}",
                                                inst.server_addr, inst.server_port
                                            ))
                                            .text_size(12)
                                            .mono();
                                        });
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
                                        .button("TOML")
                                        .ghost()
                                        .small()
                                        .icon(IconName::Code)
                                        .clicked()
                                    {
                                        app.open_edit_instance_sheet(&inst.id, InstanceTab::Toml);
                                    }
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
                                        .button("编辑")
                                        .ghost()
                                        .small()
                                        .icon(IconName::Edit)
                                        .clicked()
                                    {
                                        app.open_edit_instance_sheet(&inst.id, InstanceTab::Server);
                                    }
                                    if ui
                                        .button("复制配置")
                                        .ghost()
                                        .small()
                                        .icon(IconName::Copy)
                                        .icon_only()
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
}
