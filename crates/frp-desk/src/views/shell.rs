use cpui::{IconName, Sizing, Ui};
use frp_core::ThemeMode;

use crate::app::{FrpDeskApp, NavPage};
use crate::views::{self, page_title};

const SIDEBAR_BREAKPOINT: f32 = 780.0;

pub fn render(ui: &mut Ui<'_>, app: &mut FrpDeskApp) {
    let (win_w, _) = ui.window_size();
    let compact = win_w < SIDEBAR_BREAKPOINT;
    let theme = ui.theme();

    if compact {
        ui.column().fill().bg(theme.background).children(|ui| {
            render_topbar(ui, app, true);
            ui.column()
                .w_fill()
                .h(Sizing::FILL)
                .overflow_hidden()
                .children(|ui| render_active_page(ui, app));
            render_bottom_nav(ui, app);
        });
    } else {
        ui.row().fill().bg(theme.background).children(|ui| {
            render_sidebar(ui, app);
            ui.column()
                .w(Sizing::FILL)
                .h_fill()
                .overflow_hidden()
                .children(|ui| {
                    render_topbar(ui, app, false);
                    ui.column()
                        .w_fill()
                        .h(Sizing::FILL)
                        .overflow_hidden()
                        .children(|ui| render_active_page(ui, app));
                });
        });
    }
}

fn render_sidebar(ui: &mut Ui<'_>, app: &mut FrpDeskApp) {
    let t = ui.theme();
    let bar = ui.title_bar_insets();
    let running = app.manager.running_count();
    let total_instances = app.config.instances.len();
    let error_count = app.manager.error_count();

    ui.column()
        .w(218)
        .h_fill()
        .p(14)
        .pt(if bar.left > 0.0 {
            bar.height.max(14.0)
        } else {
            14.0
        })
        .gap(6)
        .bg(t.surface)
        .border_r(1, t.border)
        .children(|ui| {
            // Brand header (FlClash-like clean logo row, draggable for integrated title bar)
            ui.row()
                .w_fill()
                .px(8)
                .py(10)
                .gap(10)
                .items_center()
                .drag_window()
                .children(|ui| {
                    ui.row()
                        .w(34)
                        .h(34)
                        .rounded(10)
                        .bg(t.accent)
                        .items_center()
                        .justify_center()
                        .children(|ui| {
                            ui.icon(IconName::Zap)
                                .size(18)
                                .text_color(t.accent_foreground);
                        });
                    ui.column().gap(1).children(|ui| {
                        ui.heading("FRPDesk").text_size(16).font_bold();
                        ui.text("frpc 跨平台客户端").text_size(11).muted();
                    });
                });

            ui.separator();

            // Navigation items
            ui.sidebar_label("导航");
            ui.sidebar_item(&mut app.page, NavPage::Dashboard, "概览")
                .icon(IconName::Home);
            ui.sidebar_item(&mut app.page, NavPage::Profiles, "配置")
                .icon(IconName::Server)
                .badge(total_instances);
            ui.sidebar_item(&mut app.page, NavPage::Proxies, "隧道")
                .icon(IconName::Globe)
                .badge(app.config.total_enabled_proxies());
            if error_count > 0 {
                ui.sidebar_item(&mut app.page, NavPage::Logs, "日志")
                    .icon(IconName::Terminal)
                    .badge(format!("{error_count} 告警"));
            } else {
                ui.sidebar_item(&mut app.page, NavPage::Logs, "日志")
                    .icon(IconName::Terminal);
            }
            if app.available_update.is_some() {
                ui.sidebar_item(&mut app.page, NavPage::Settings, "设置")
                    .icon(IconName::Settings)
                    .badge("新版本");
            } else {
                ui.sidebar_item(&mut app.page, NavPage::Settings, "设置")
                    .icon(IconName::Settings);
            }

            ui.spacer();

            // Bottom live status card + theme toggle
            ui.column()
                .w_fill()
                .p(12)
                .gap(8)
                .rounded(12)
                .bg(t.muted)
                .children(|ui| {
                    ui.row()
                        .w_fill()
                        .items_center()
                        .justify_between()
                        .children(|ui| {
                            ui.text("内核状态").text_size(12).muted();
                            let dot_color = if error_count > 0 {
                                t.danger
                            } else if running > 0 {
                                t.success
                            } else {
                                t.muted_foreground
                            };
                            ui.row().gap(6).items_center().children(|ui| {
                                ui.row().w(8).h(8).rounded_full().bg(dot_color);
                                ui.text(if running > 0 {
                                    format!("{running} 运行中")
                                } else {
                                    "待机".to_string()
                                })
                                .text_size(12)
                                .font_medium();
                            });
                        });

                    ui.row().w_fill().gap(6).children(|ui| {
                        let is_dark = t.is_dark();
                        if ui
                            .button(if is_dark { "浅色" } else { "深色" })
                            .icon(if is_dark {
                                IconName::Sun
                            } else {
                                IconName::Moon
                            })
                            .small()
                            .ghost()
                            .w_fill()
                            .clicked()
                        {
                            app.config.theme_mode = if is_dark {
                                ThemeMode::Light
                            } else {
                                ThemeMode::Dark
                            };
                            app.mark_theme_dirty();
                        }
                    });
                });
        });
}

fn render_topbar(ui: &mut Ui<'_>, app: &mut FrpDeskApp, compact: bool) {
    let t = ui.theme();
    let bar = ui.title_bar_insets();
    let (title, subtitle) = page_title(app.page);
    let running = app.manager.running_count();
    let pad_x = if compact { 14.0 } else { 24.0 };
    let pad_l = if compact { pad_x + bar.left } else { pad_x };
    let pad_r = pad_x + bar.right;

    ui.row()
        .w_fill()
        .min_h(bar.height.max(54.0))
        .pl(pad_l)
        .pr(pad_r)
        .py(12)
        .bg(t.surface)
        .border_b(1, t.border)
        .items_center()
        .justify_between()
        .gap(12)
        .drag_window()
        .children(|ui| {
            ui.column().gap(2).children(|ui| {
                ui.heading(title)
                    .text_size(if compact { 16 } else { 19 })
                    .font_semibold();
                if !compact {
                    ui.text(subtitle).text_size(12).muted();
                }
            });

            ui.row().gap(8).items_center().children(|ui| {
                if app.binary_status.is_none() {
                    ui.badge("未检测到 frpc").warning().icon(IconName::Alert);
                }
                match app.page {
                    NavPage::Profiles => {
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
                    }
                    NavPage::Proxies => {
                        if !app.config.instances.is_empty()
                            && ui
                                .button("新建隧道")
                                .primary()
                                .icon(IconName::Plus)
                                .small()
                                .clicked()
                        {
                            let target_id = if !app.proxy_instance_filter.is_empty() {
                                app.proxy_instance_filter.clone()
                            } else {
                                app.config.instances[0].id.clone()
                            };
                            app.open_new_proxy_sheet(target_id);
                        }
                    }
                    NavPage::Dashboard => {
                        if running > 0 {
                            if ui
                                .button("全部停止")
                                .outline()
                                .icon(IconName::Stop)
                                .small()
                                .clicked()
                            {
                                app.stop_all();
                            }
                        } else if ui
                            .button("全部启动")
                            .primary()
                            .icon(IconName::Play)
                            .small()
                            .clicked()
                        {
                            app.start_all();
                        }
                    }
                    _ => {}
                }
            });
        });
}

fn render_bottom_nav(ui: &mut Ui<'_>, app: &mut FrpDeskApp) {
    let t = ui.theme();
    let items = [
        (NavPage::Dashboard, "概览", IconName::Home),
        (NavPage::Profiles, "配置", IconName::Server),
        (NavPage::Proxies, "隧道", IconName::Globe),
        (NavPage::Logs, "日志", IconName::Terminal),
        (NavPage::Settings, "设置", IconName::Settings),
    ];

    ui.row()
        .w_fill()
        .px(8)
        .py(6)
        .bg(t.surface)
        .border_t(1, t.border)
        .justify_around()
        .items_center()
        .children(|ui| {
            for (page, label, icon) in items {
                let active = app.page == page;
                let btn = ui.button(label).icon(icon).small();
                let resp = if active { btn.primary() } else { btn.ghost() };
                if resp.clicked() {
                    app.page = page;
                }
            }
        });
}

fn render_active_page(ui: &mut Ui<'_>, app: &mut FrpDeskApp) {
    match app.page {
        NavPage::Dashboard => views::dashboard::render(ui, app),
        NavPage::Profiles => views::profiles::render(ui, app),
        NavPage::Proxies => views::proxies::render(ui, app),
        NavPage::Logs => views::logs::render(ui, app),
        NavPage::Settings => views::settings::render(ui, app),
    }
}
