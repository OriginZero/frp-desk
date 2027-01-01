use cpui::{IconName, Sizing, Ui};
use frp_core::{Language, ResolvedLanguage, ThemeMode};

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
            // Brand header (icon + title only, draggable for integrated title bar)
            ui.row()
                .w_fill()
                .px(8)
                .py(10)
                .gap(10)
                .items_center()
                .drag_window()
                .children(|ui| {
                    ui.image(&app.logo).size(32, 32).alt("FRPDesk");
                    ui.heading("FRPDesk").text_size(17).font_bold();
                });

            ui.separator();

            // Navigation items
            let s = app.s();
            ui.sidebar_label(s.nav_label);
            ui.sidebar_item(&mut app.page, NavPage::Dashboard, s.nav_dashboard)
                .icon(IconName::Home);
            ui.sidebar_item(&mut app.page, NavPage::Profiles, s.nav_profiles)
                .icon(IconName::Server)
                .badge(total_instances);
            ui.sidebar_item(&mut app.page, NavPage::Proxies, s.nav_proxies)
                .icon(IconName::Globe)
                .badge(app.config.total_enabled_proxies());
            if error_count > 0 {
                ui.sidebar_item(&mut app.page, NavPage::Logs, s.nav_logs)
                    .icon(IconName::Terminal)
                    .badge(format!("{error_count} {}", s.alerts_suffix));
            } else {
                ui.sidebar_item(&mut app.page, NavPage::Logs, s.nav_logs)
                    .icon(IconName::Terminal);
            }
            if app.available_update.is_some() {
                ui.sidebar_item(&mut app.page, NavPage::Settings, s.nav_settings)
                    .icon(IconName::Settings)
                    .badge(s.new_version_badge);
            } else {
                ui.sidebar_item(&mut app.page, NavPage::Settings, s.nav_settings)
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
                            ui.text(s.core_status).text_size(12).muted();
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
                                    format!("{running} {}", s.running_suffix)
                                } else {
                                    s.standby.to_string()
                                })
                                .text_size(12)
                                .font_medium();
                            });
                        });

                    ui.row().w_fill().gap(6).children(|ui| {
                        let is_dark = t.is_dark();
                        if ui
                            .button(if is_dark {
                                s.theme_light_short
                            } else {
                                s.theme_dark_short
                            })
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
                        let lang_btn = match app.lang() {
                            ResolvedLanguage::ZhCn => "EN",
                            ResolvedLanguage::EnUs => "中文",
                        };
                        if ui.button(lang_btn).small().ghost().clicked() {
                            app.config.language = match app.lang() {
                                ResolvedLanguage::ZhCn => Language::EnUs,
                                ResolvedLanguage::EnUs => Language::ZhCn,
                            };
                            app.mark_language_dirty();
                        }
                    });
                });
        });
}

fn render_topbar(ui: &mut Ui<'_>, app: &mut FrpDeskApp, compact: bool) {
    let t = ui.theme();
    let bar = ui.title_bar_insets();
    let (title, subtitle) = page_title(app.page, app.lang());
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

            if app.binary_status.is_none() {
                ui.badge(app.s().frpc_missing_badge)
                    .warning()
                    .icon(IconName::Alert);
            }
        });
}

fn render_bottom_nav(ui: &mut Ui<'_>, app: &mut FrpDeskApp) {
    let t = ui.theme();
    let s = app.s();
    let items = [
        (NavPage::Dashboard, s.nav_dashboard, IconName::Home),
        (NavPage::Profiles, s.nav_profiles, IconName::Server),
        (NavPage::Proxies, s.nav_proxies, IconName::Globe),
        (NavPage::Logs, s.nav_logs, IconName::Terminal),
        (NavPage::Settings, s.nav_settings, IconName::Settings),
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
