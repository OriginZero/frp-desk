use cpui::{IconName, Tone, Ui};
use frp_core::{ProcessState, ResolvedLanguage, generate_frpc_toml};

use crate::app::{FrpDeskApp, InstanceTab};
use crate::i18n;
use crate::views::{state_color, state_tone};

pub fn render(ui: &mut Ui<'_>, app: &mut FrpDeskApp) {
    let t = ui.theme();
    let lang = app.lang();
    let s = app.s();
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
                let summary = match lang {
                    ResolvedLanguage::ZhCn => format!("共 {total} 个节点 · {running} 个运行中"),
                    ResolvedLanguage::EnUs => format!("{total} profile(s) · {running} running"),
                };
                ui.text(summary).text_size(12).muted();
                ui.row().gap(10).items_center().children(|ui| {
                    let restore_lbl = match lang {
                        ResolvedLanguage::ZhCn => "记住上次运行",
                        ResolvedLanguage::EnUs => "Restore last run",
                    };
                    if ui
                        .switch(&mut app.config.restore_last_running, restore_lbl)
                        .small()
                        .changed()
                    {
                        app.save_config();
                    }
                    if ui
                        .button(s.import_toml)
                        .outline()
                        .icon(IconName::Upload)
                        .small()
                        .clicked()
                    {
                        let dlg = cpui::FileDialog::open_file()
                            .title(s.import_toml_title)
                            .filter(s.toml_filter, &["toml"]);
                        ui.show_file_dialog("import-toml", dlg);
                    }
                    if ui
                        .button(s.new_profile)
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
                            ui.empty(s.no_profiles)
                                .icon(IconName::Server)
                                .description(s.no_profiles_desc);
                            ui.row().gap(8).children(|ui| {
                                if ui
                                    .button(s.import_toml)
                                    .outline()
                                    .icon(IconName::Upload)
                                    .clicked()
                                {
                                    let dlg = cpui::FileDialog::open_file()
                                        .title(s.import_toml_title)
                                        .filter(s.toml_filter, &["toml"]);
                                    ui.show_file_dialog("import-toml", dlg);
                                }
                                if ui
                                    .button(s.new_profile)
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
                let mut auto_start_toggle: Option<(String, bool)> = None;
                ui.grid(360).w_fill().gap(14).children(|ui| {
                    for inst in instances {
                        ui.key(&inst.id, |ui| {
                            let rt = app.manager.runtime(&inst.id);
                            let is_running =
                                matches!(rt.state, ProcessState::Running | ProcessState::Starting);
                            let dot = state_color(ui, rt.state);

                            ui.column()
                                .p(18)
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
                                                    .text_size(16)
                                                    .font_semibold()
                                                    .truncate();
                                            });
                                            ui.row().gap(6).items_center().children(|ui| {
                                                if inst.auto_start {
                                                    ui.badge(s.auto_start_badge).primary();
                                                }
                                                ui.badge(i18n::process_state_label(rt.state, lang))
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
                                                    ui.text(s.server_label).text_size(12).muted();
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
                                                ui.text(s.proto_auth_label).text_size(12).muted();
                                                ui.text(format!(
                                                    "{} · {}",
                                                    inst.transport.protocol.as_str().to_uppercase(),
                                                    i18n::auth_method_label(inst.auth_method, lang)
                                                ))
                                                .text_size(12);
                                            });
                                            ui.row().w_fill().justify_between().children(|ui| {
                                                ui.text(s.admin_tunnel_label).text_size(12).muted();
                                                ui.text(format!(
                                                    ":{} · {}/{} {}",
                                                    inst.web_server.port,
                                                    inst.enabled_proxy_count(),
                                                    inst.proxies.len(),
                                                    s.active
                                                ))
                                                .text_size(12);
                                            });
                                            ui.row()
                                                .w_fill()
                                                .items_center()
                                                .justify_between()
                                                .children(|ui| {
                                                    let auto_lbl = match lang {
                                                        ResolvedLanguage::ZhCn => "自动启用",
                                                        ResolvedLanguage::EnUs => "Auto start",
                                                    };
                                                    ui.text(auto_lbl).text_size(12).muted();
                                                    let mut auto_on = inst.auto_start;
                                                    if ui.switch(&mut auto_on, "").small().changed()
                                                    {
                                                        auto_start_toggle =
                                                            Some((inst.id.clone(), auto_on));
                                                    }
                                                });
                                        });

                                    ui.row().w_fill().gap(4).items_center().children(|ui| {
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
                                            .button("TOML")
                                            .ghost()
                                            .small()
                                            .icon(IconName::Code)
                                            .icon_only()
                                            .tooltip(s.tip_view_toml)
                                            .clicked()
                                        {
                                            app.open_edit_instance_sheet(
                                                &inst.id,
                                                InstanceTab::Toml,
                                            );
                                        }
                                        if ui
                                            .button(s.logs)
                                            .ghost()
                                            .small()
                                            .icon(IconName::Terminal)
                                            .icon_only()
                                            .tooltip(s.tip_view_logs)
                                            .clicked()
                                        {
                                            app.open_instance_logs_sheet(&inst.id);
                                        }
                                        if ui
                                            .button(s.edit)
                                            .ghost()
                                            .small()
                                            .icon(IconName::Edit)
                                            .icon_only()
                                            .tooltip(s.tip_edit_instance)
                                            .clicked()
                                        {
                                            app.open_edit_instance_sheet(
                                                &inst.id,
                                                InstanceTab::Server,
                                            );
                                        }
                                        if ui
                                            .button(s.copy_config)
                                            .ghost()
                                            .small()
                                            .icon(IconName::Copy)
                                            .icon_only()
                                            .tooltip(s.tip_copy_toml)
                                            .clicked()
                                        {
                                            let toml = generate_frpc_toml(&inst);
                                            ui.copy_text(toml);
                                            app.notify(Tone::Success, s.toast_toml_copied);
                                        }
                                        if ui
                                            .button(s.delete)
                                            .ghost()
                                            .small()
                                            .icon(IconName::Trash)
                                            .icon_only()
                                            .tooltip(s.tip_delete_instance)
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

                if let Some((inst_id, auto_on)) = auto_start_toggle {
                    if let Some(inst) = app.config.instances.iter_mut().find(|i| i.id == inst_id) {
                        inst.auto_start = auto_on;
                    }
                    app.save_config();
                }
            });
        });
    });
}
