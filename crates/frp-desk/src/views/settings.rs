use cpui::{IconName, Tone, Ui};
use frp_core::{
    AccentPreset, DownloadRoute, GhProxyPreset, Language, ResolvedLanguage, ThemeMode,
    UpdateChannel, updater,
};

use crate::app::FrpDeskApp;
use crate::i18n;
use crate::theme::rgb_to_color;

pub fn render(ui: &mut Ui<'_>, app: &mut FrpDeskApp) {
    let t = ui.theme();
    let lang = app.lang();
    let s = app.s();
    let logo = app.logo.clone();

    ui.scroll().fill().children(|ui| {
        ui.column()
            .w_fill()
            .max_w(780)
            .p(22)
            .gap(18)
            .children(|ui| {
                // Appearance & Language card
                settings_card(ui, s.card_appearance, s.card_appearance_desc, |ui| {
                    ui.row()
                        .w_fill()
                        .p(12)
                        .gap(12)
                        .rounded_md()
                        .bg_muted()
                        .items_center()
                        .justify_between()
                        .children(|ui| {
                            ui.row().gap(12).items_center().children(|ui| {
                                ui.icon(IconName::Globe)
                                    .size(18)
                                    .text_color(t.muted_foreground);
                                ui.column().gap(2).children(|ui| {
                                    ui.text(s.language_label).font_medium();
                                    ui.text(s.language_desc).text_size(12).muted();
                                });
                            });
                            let lang_opts: Vec<(Language, String)> = Language::ALL
                                .into_iter()
                                .map(|opt| (opt, i18n::language_label(opt, lang)))
                                .collect();
                            let prev_lang = app.config.language;
                            ui.select(&mut app.config.language, &lang_opts).w(220);
                            if app.config.language != prev_lang {
                                app.mark_language_dirty();
                            }
                        });

                    ui.separator();

                    ui.row()
                        .w_fill()
                        .items_center()
                        .justify_between()
                        .children(|ui| {
                            ui.text(s.theme_mode_label).font_medium();
                            let before = app.config.theme_mode;
                            ui.segmented(&mut app.config.theme_mode).children(|ui| {
                                ui.item(
                                    ThemeMode::System,
                                    i18n::theme_mode_label(ThemeMode::System, lang),
                                );
                                ui.item(
                                    ThemeMode::Light,
                                    i18n::theme_mode_label(ThemeMode::Light, lang),
                                );
                                ui.item(
                                    ThemeMode::Dark,
                                    i18n::theme_mode_label(ThemeMode::Dark, lang),
                                );
                            });
                            if app.config.theme_mode != before {
                                app.mark_theme_dirty();
                            }
                        });

                    ui.separator();

                    ui.row()
                        .w_fill()
                        .items_center()
                        .justify_between()
                        .children(|ui| {
                            ui.text(s.accent_label).font_medium();
                            ui.row().gap(8).items_center().children(|ui| {
                                for preset in AccentPreset::ALL {
                                    let active = app.config.accent == preset;
                                    let color = rgb_to_color(preset.rgb());
                                    ui.row()
                                        .gap(4)
                                        .pl(6)
                                        .items_center()
                                        .rounded_full()
                                        .bg(if active { color.alpha(0.14) } else { t.muted })
                                        .children(|ui| {
                                            ui.row().w(9).h(9).rounded_full().bg(color);
                                            let btn = ui
                                                .button(i18n::accent_label(preset, lang))
                                                .small()
                                                .ghost();
                                            if btn.clicked() {
                                                app.config.accent = preset;
                                                app.mark_theme_dirty();
                                            }
                                        });
                                }
                            });
                        });
                });

                // App update & shared GitHub acceleration card
                settings_card(ui, s.card_updates, s.card_updates_desc, |ui| {
                    let mut trigger_check = false;
                    let mut trigger_download = None;
                    let mut trigger_open_installer = false;
                    let mut trigger_open_dir = false;
                    let mut trigger_open_release = None;

                    // Row 1: Update status & action button
                    ui.row()
                        .w_fill()
                        .p(12)
                        .gap(12)
                        .rounded_md()
                        .bg_muted()
                        .items_center()
                        .justify_between()
                        .children(|ui| {
                            ui.row().gap(12).items_center().children(|ui| {
                                ui.icon(IconName::Download).size(18).text_color(
                                    if app.available_update.is_some() {
                                        t.accent
                                    } else {
                                        t.muted_foreground
                                    },
                                );
                                ui.column().gap(2).children(|ui| {
                                    let headline = if app.checking_update {
                                        s.checking_update.to_string()
                                    } else if let Some(ref upd) = app.available_update {
                                        match lang {
                                            ResolvedLanguage::ZhCn => {
                                                format!("发现新版本 v{}", upd.version)
                                            }
                                            ResolvedLanguage::EnUs => {
                                                format!("Update available: v{}", upd.version)
                                            }
                                        }
                                    } else {
                                        s.up_to_date.to_string()
                                    };
                                    ui.row().gap(8).items_center().children(|ui| {
                                        ui.text(headline).font_medium();
                                        if let Some(ref upd) = app.available_update {
                                            if upd.prerelease {
                                                ui.badge(s.beta_badge).warning();
                                            } else {
                                                ui.badge(s.stable_badge).success();
                                            }
                                        }
                                    });
                                    let current_info = match lang {
                                        ResolvedLanguage::ZhCn => format!(
                                            "当前版本 {} · {}",
                                            env!("CARGO_PKG_VERSION"),
                                            i18n::update_channel_label(
                                                app.config.update_channel,
                                                lang
                                            )
                                        ),
                                        ResolvedLanguage::EnUs => format!(
                                            "Current {} · {}",
                                            env!("CARGO_PKG_VERSION"),
                                            i18n::update_channel_label(
                                                app.config.update_channel,
                                                lang
                                            )
                                        ),
                                    };
                                    ui.text(current_info).text_size(12).muted();
                                    if app.config.last_update_check_ts > 0 {
                                        let source =
                                            if app.config.last_update_check_source.is_empty() {
                                                "GitHub".to_string()
                                            } else {
                                                app.config.last_update_check_source.clone()
                                            };
                                        let checked_txt = match lang {
                                            ResolvedLanguage::ZhCn => format!(
                                                "上次检查：{}，来自 {source}。",
                                                updater::format_check_time(
                                                    app.config.last_update_check_ts
                                                )
                                            ),
                                            ResolvedLanguage::EnUs => format!(
                                                "Last checked: {} via {source}.",
                                                updater::format_check_time(
                                                    app.config.last_update_check_ts
                                                )
                                            ),
                                        };
                                        ui.text(checked_txt).text_size(11).muted();
                                    }
                                });
                            });

                            ui.row().gap(8).items_center().children(|ui| {
                                if app.downloaded_update_path.is_some() {
                                    if ui
                                        .button(s.open_installer)
                                        .primary()
                                        .small()
                                        .icon(IconName::Package)
                                        .clicked()
                                    {
                                        trigger_open_installer = true;
                                    }
                                    if ui
                                        .button(s.open_dir)
                                        .ghost()
                                        .small()
                                        .icon(IconName::FolderOpen)
                                        .clicked()
                                    {
                                        trigger_open_dir = true;
                                    }
                                } else if let Some(ref upd) = app.available_update {
                                    let busy = app.update_download_status.is_some();
                                    if ui
                                        .button(s.download_update)
                                        .primary()
                                        .small()
                                        .icon(IconName::Download)
                                        .loading(busy)
                                        .clicked()
                                        && !busy
                                    {
                                        trigger_download = Some(upd.clone());
                                    }
                                    if ui
                                        .button(s.view)
                                        .ghost()
                                        .small()
                                        .icon(IconName::ExternalLink)
                                        .clicked()
                                    {
                                        trigger_open_release = Some(upd.html_url.clone());
                                    }
                                }

                                if ui
                                    .button(s.check_update)
                                    .outline()
                                    .small()
                                    .loading(app.checking_update)
                                    .clicked()
                                    && !app.checking_update
                                    && app.update_download_status.is_none()
                                {
                                    trigger_check = true;
                                }
                            });
                        });

                    if let Some((ver, downloaded, total)) = &app.update_download_status {
                        let frac = if *total > 0 {
                            Some((*downloaded as f64 / *total as f64).clamp(0.0, 1.0))
                        } else {
                            None
                        };
                        ui.column().w_fill().gap(4).children(|ui| {
                            ui.row().w_fill().justify_between().children(|ui| {
                                let dl_label = match lang {
                                    ResolvedLanguage::ZhCn => {
                                        format!("正在下载更新包 v{ver}…")
                                    }
                                    ResolvedLanguage::EnUs => {
                                        format!("Downloading update v{ver}…")
                                    }
                                };
                                ui.text(dl_label).text_size(12).muted();
                                let dl_mb = *downloaded as f64 / (1024.0 * 1024.0);
                                let total_mb = *total as f64 / (1024.0 * 1024.0);
                                let txt = if *total > 0 {
                                    format!("{dl_mb:.1} / {total_mb:.1} MB")
                                } else {
                                    format!("{dl_mb:.1} MB")
                                };
                                ui.text(txt).text_size(12).mono().muted();
                            });
                            ui.progress(frac);
                        });
                    }

                    if let Some(err) = &app.update_error {
                        ui.alert(err).danger();
                    }

                    // Row 2: Auto check updates
                    ui.row()
                        .w_fill()
                        .p(12)
                        .gap(12)
                        .rounded_md()
                        .bg_muted()
                        .items_center()
                        .justify_between()
                        .children(|ui| {
                            ui.row().gap(12).items_center().children(|ui| {
                                ui.icon(IconName::Timer)
                                    .size(18)
                                    .text_color(t.muted_foreground);
                                ui.column().gap(2).children(|ui| {
                                    ui.text(s.auto_check_updates).font_medium();
                                    ui.text(s.auto_check_updates_desc).text_size(12).muted();
                                });
                            });
                            if ui.switch(&mut app.config.auto_check_updates, "").changed() {
                                app.save_config();
                            }
                        });

                    // Row 3: Notify on new version
                    ui.row()
                        .w_fill()
                        .p(12)
                        .gap(12)
                        .rounded_md()
                        .bg_muted()
                        .items_center()
                        .justify_between()
                        .children(|ui| {
                            ui.row().gap(12).items_center().children(|ui| {
                                ui.icon(IconName::Bell)
                                    .size(18)
                                    .text_color(t.muted_foreground);
                                ui.column().gap(2).children(|ui| {
                                    ui.text(s.notify_updates).font_medium();
                                    ui.text(s.notify_updates_desc).text_size(12).muted();
                                });
                            });
                            if ui.switch(&mut app.config.notify_updates, "").changed() {
                                app.save_config();
                            }
                        });

                    // Row 4: Update channel
                    ui.row()
                        .w_fill()
                        .p(12)
                        .gap(12)
                        .rounded_md()
                        .bg_muted()
                        .items_center()
                        .justify_between()
                        .children(|ui| {
                            ui.row().gap(12).items_center().children(|ui| {
                                ui.icon(IconName::Sparkle)
                                    .size(18)
                                    .text_color(t.muted_foreground);
                                ui.column().gap(2).children(|ui| {
                                    ui.text(s.update_channel).font_medium();
                                    ui.text(s.update_channel_desc).text_size(12).muted();
                                });
                            });
                            let ch_opts: Vec<(UpdateChannel, &'static str)> = UpdateChannel::ALL
                                .into_iter()
                                .map(|c| (c, i18n::update_channel_label(c, lang)))
                                .collect();
                            let prev_ch = app.config.update_channel;
                            ui.select(&mut app.config.update_channel, &ch_opts).w(120);
                            if app.config.update_channel != prev_ch {
                                app.save_config();
                                app.available_update = None;
                            }
                        });

                    // Row 5 & 6: Shared download route & CDN acceleration proxy
                    ui.row()
                        .w_fill()
                        .p(12)
                        .gap(12)
                        .rounded_md()
                        .bg_muted()
                        .items_center()
                        .justify_between()
                        .children(|ui| {
                            ui.row().gap(12).items_center().children(|ui| {
                                ui.icon(IconName::Globe)
                                    .size(18)
                                    .text_color(t.muted_foreground);
                                ui.column().gap(2).children(|ui| {
                                    ui.text(s.download_route).font_medium();
                                    ui.text(s.download_route_desc).text_size(12).muted();
                                });
                            });
                            let route_opts: Vec<(DownloadRoute, &'static str)> = DownloadRoute::ALL
                                .into_iter()
                                .map(|r| (r, i18n::download_route_label(r, lang)))
                                .collect();
                            let prev_route = app.config.download_route;
                            ui.select(&mut app.config.download_route, &route_opts)
                                .w(230);
                            if app.config.download_route != prev_route {
                                app.save_config();
                            }
                        });

                    if app.config.download_route != DownloadRoute::Github {
                        ui.row()
                            .w_fill()
                            .p(12)
                            .gap(12)
                            .rounded_md()
                            .bg_muted()
                            .items_center()
                            .justify_between()
                            .children(|ui| {
                                ui.row().gap(12).items_center().children(|ui| {
                                    ui.icon(IconName::ArrowLeftRight)
                                        .size(18)
                                        .text_color(t.muted_foreground);
                                    ui.column().gap(2).children(|ui| {
                                        ui.text(s.accel_proxy).font_medium();
                                        let desc = match app.config.download_route {
                                            DownloadRoute::Proxy => s.accel_proxy_desc_proxy,
                                            _ => s.accel_proxy_desc_auto,
                                        };
                                        ui.text(desc).text_size(12).muted();
                                    });
                                });
                                let proxy_opts: Vec<(GhProxyPreset, &'static str)> =
                                    GhProxyPreset::ALL
                                        .into_iter()
                                        .map(|p| (p, i18n::proxy_preset_label(p, lang)))
                                        .collect();
                                let prev_proxy = app.config.download_proxy;
                                ui.select(&mut app.config.download_proxy, &proxy_opts)
                                    .w(170);
                                if app.config.download_proxy != prev_proxy {
                                    app.save_config();
                                }
                            });

                        if app.config.download_proxy == GhProxyPreset::Custom {
                            ui.row().w_fill().gap(8).items_center().children(|ui| {
                                ui.text(s.custom_prefix).text_size(12).muted().w(96);
                                if ui
                                    .text_input(&mut app.config.custom_proxy_url)
                                    .placeholder(s.custom_prefix_placeholder)
                                    .w_fill()
                                    .changed()
                                {
                                    app.save_config();
                                }
                            });
                        }
                    }

                    if trigger_check {
                        app.check_for_update(ui.waker(), false);
                    }
                    if let Some(upd) = trigger_download {
                        app.download_app_update(upd, ui.waker());
                    }
                    if trigger_open_installer && app.open_downloaded_update() {
                        ui.quit();
                    }
                    if trigger_open_dir {
                        app.open_updates_dir();
                    }
                    if let Some(url) = trigger_open_release {
                        app.open_release_page(&url);
                    }
                });

                // frpc kernel & GitHub Release version manager card
                settings_card(ui, s.card_kernel, s.card_kernel_desc, |ui| {
                    ui.row()
                        .w_fill()
                        .items_center()
                        .justify_between()
                        .children(|ui| {
                            ui.text(s.current_active).font_medium();
                            match &app.binary_status {
                                Some(path) => {
                                    ui.row().gap(8).items_center().children(|ui| {
                                        ui.badge(s.ready_badge).success().icon(IconName::Check);
                                        ui.text(path).text_size(12).mono().muted().truncate();
                                    });
                                }
                                None => {
                                    ui.badge(s.frpc_not_found).warning().icon(IconName::Alert);
                                }
                            }
                        });

                    // GitHub Release fetch & download row
                    let mut fetch_clicked = false;
                    let mut download_target = None;
                    let mut activate_ver = None;
                    let mut remove_ver = None;

                    ui.row().w_fill().gap(8).items_center().children(|ui| {
                        if !app.available_releases.is_empty() {
                            let opts: Vec<(String, String)> = app
                                .available_releases
                                .iter()
                                .map(|r| {
                                    let label = if r.prerelease {
                                        format!(
                                            "{} ({} · {})",
                                            r.tag_name, s.prerelease_label, r.published_at
                                        )
                                    } else {
                                        format!("{} ({})", r.tag_name, r.published_at)
                                    };
                                    (r.tag_name.clone(), label)
                                })
                                .collect();
                            ui.select(&mut app.selected_release_tag, &opts).w(240);

                            if let Some(rel) = app
                                .available_releases
                                .iter()
                                .find(|r| r.tag_name == app.selected_release_tag)
                            {
                                let busy = app.download_status.is_some();
                                if ui
                                    .button(s.download_and_enable)
                                    .primary()
                                    .icon(IconName::Download)
                                    .loading(busy)
                                    .clicked()
                                    && !busy
                                {
                                    download_target = Some(rel.clone());
                                }
                            }
                        }

                        if ui
                            .button(if app.available_releases.is_empty() {
                                s.fetch_official_versions
                            } else {
                                s.refresh_list
                            })
                            .outline()
                            .icon(IconName::Refresh)
                            .loading(app.fetching_releases)
                            .clicked()
                            && !app.fetching_releases
                        {
                            fetch_clicked = true;
                        }
                    });

                    if let Some((ver, downloaded, total)) = &app.download_status {
                        let frac = if *total > 0 {
                            Some((*downloaded as f64 / *total as f64).clamp(0.0, 1.0))
                        } else {
                            None
                        };
                        ui.column().w_fill().gap(4).children(|ui| {
                            ui.row().w_fill().justify_between().children(|ui| {
                                let dl_txt = match lang {
                                    ResolvedLanguage::ZhCn => format!("正在下载 FRPC v{ver}…"),
                                    ResolvedLanguage::EnUs => format!("Downloading FRPC v{ver}…"),
                                };
                                ui.text(dl_txt).text_size(12).muted();
                                let dl_mb = *downloaded as f64 / (1024.0 * 1024.0);
                                let total_mb = *total as f64 / (1024.0 * 1024.0);
                                let txt = if *total > 0 {
                                    format!("{dl_mb:.1} / {total_mb:.1} MB")
                                } else {
                                    format!("{dl_mb:.1} MB")
                                };
                                ui.text(txt).text_size(12).mono().muted();
                            });
                            ui.progress(frac);
                        });
                    }

                    if let Some(err) = &app.release_error {
                        ui.alert(err).danger();
                    }

                    // Installed managed versions
                    if !app.installed_frpcs.is_empty() {
                        ui.column()
                            .w_fill()
                            .p(10)
                            .gap(6)
                            .rounded_md()
                            .bg_muted()
                            .children(|ui| {
                                ui.text(s.installed_versions)
                                    .text_size(12)
                                    .font_medium()
                                    .muted();
                                for item in &app.installed_frpcs {
                                    let active = app.config.frpc_binary_path.trim().is_empty()
                                        && app.config.managed_frpc_version == item.version;
                                    let mb = item.size_bytes as f64 / (1024.0 * 1024.0);
                                    ui.row()
                                        .w_fill()
                                        .items_center()
                                        .justify_between()
                                        .gap(8)
                                        .children(|ui| {
                                            ui.row().gap(8).items_center().children(|ui| {
                                                ui.text(format!("v{}", item.version))
                                                    .text_size(13)
                                                    .mono()
                                                    .font_medium();
                                                ui.text(format!("{mb:.1} MB"))
                                                    .text_size(11)
                                                    .muted();
                                                if active {
                                                    ui.badge(s.in_use_badge).success();
                                                }
                                            });
                                            ui.row().gap(6).children(|ui| {
                                                if !active
                                                    && ui
                                                        .button(s.enable)
                                                        .small()
                                                        .outline()
                                                        .clicked()
                                                {
                                                    activate_ver = Some(item.version.clone());
                                                }
                                                if ui
                                                    .button(s.delete)
                                                    .small()
                                                    .ghost()
                                                    .icon(IconName::Trash)
                                                    .icon_only()
                                                    .clicked()
                                                {
                                                    remove_ver = Some(item.version.clone());
                                                }
                                            });
                                        });
                                }
                            });
                    }

                    ui.separator();

                    ui.text(s.manual_path_hint).text_size(12).muted();
                    ui.row().w_fill().gap(8).items_center().children(|ui| {
                        let changed = ui
                            .text_input(&mut app.config.frpc_binary_path)
                            .placeholder(s.manual_path_placeholder)
                            .w_fill()
                            .changed();
                        if changed {
                            app.refresh_binary_status();
                            app.save_config();
                        }
                        if ui
                            .button(s.browse)
                            .outline()
                            .icon(IconName::FolderOpen)
                            .clicked()
                        {
                            let dlg = cpui::FileDialog::open_file().title(s.pick_frpc_title);
                            ui.show_file_dialog("pick-frpc-bin", dlg);
                        }
                        if ui
                            .button(s.recheck)
                            .ghost()
                            .icon(IconName::Refresh)
                            .clicked()
                        {
                            app.refresh_binary_status();
                            if app.binary_status.is_some() {
                                app.notify(Tone::Success, s.toast_frpc_found);
                            } else {
                                app.notify(Tone::Warning, s.toast_frpc_missing);
                            }
                        }
                    });

                    if fetch_clicked {
                        app.fetch_releases(ui.waker());
                    }
                    if let Some(rel) = download_target {
                        app.download_release(rel, ui.waker());
                    }
                    if let Some(ver) = activate_ver {
                        app.activate_managed_version(&ver);
                    }
                    if let Some(ver) = remove_ver {
                        app.remove_managed_version(&ver);
                    }
                });

                // System & tray card
                settings_card(ui, s.card_system, s.card_system_desc, |ui| {
                    ui.row()
                        .w_fill()
                        .items_center()
                        .justify_between()
                        .children(|ui| {
                            ui.column().gap(2).children(|ui| {
                                ui.text(s.close_to_tray).font_medium();
                                ui.text(s.close_to_tray_desc).text_size(12).muted();
                            });
                            if ui.switch(&mut app.config.close_to_tray, "").changed() {
                                app.save_config();
                            }
                        });

                    ui.separator();

                    ui.row()
                        .w_fill()
                        .items_center()
                        .justify_between()
                        .children(|ui| {
                            ui.column().gap(2).children(|ui| {
                                ui.text(match lang {
                                    ResolvedLanguage::ZhCn => "记住上次运行状态",
                                    ResolvedLanguage::EnUs => "Restore running instances",
                                })
                                .font_medium();
                                ui.text(match lang {
                                    ResolvedLanguage::ZhCn => {
                                        "重新打开 FRPDesk 时，自动启动上次退出前仍在运行的实例。"
                                    }
                                    ResolvedLanguage::EnUs => {
                                        "Automatically restart instances that were running when FRPDesk closed."
                                    }
                                })
                                .text_size(12)
                                .muted();
                            });
                            if ui.switch(&mut app.config.restore_last_running, "").changed() {
                                app.save_config();
                            }
                        });

                    ui.separator();

                    ui.row()
                        .w_fill()
                        .items_center()
                        .justify_between()
                        .children(|ui| {
                            ui.column().gap(2).children(|ui| {
                                ui.text(s.launch_at_login).font_medium();
                                #[cfg(target_os = "windows")]
                                let desc = match lang {
                                    ResolvedLanguage::ZhCn => {
                                        "写入 HKCU\\...\\Run 注册表，登录桌面后自动启动"
                                    }
                                    ResolvedLanguage::EnUs => {
                                        "Adds HKCU\\...\\Run entry to start at login"
                                    }
                                };
                                #[cfg(target_os = "macos")]
                                let desc = match lang {
                                    ResolvedLanguage::ZhCn => {
                                        "写入 ~/Library/LaunchAgents/io.frpdesk.app.plist"
                                    }
                                    ResolvedLanguage::EnUs => {
                                        "Writes ~/Library/LaunchAgents/io.frpdesk.app.plist"
                                    }
                                };
                                #[cfg(all(unix, not(target_os = "macos")))]
                                let desc = match lang {
                                    ResolvedLanguage::ZhCn => {
                                        "写入 ~/.config/autostart/io.frpdesk.app.desktop"
                                    }
                                    ResolvedLanguage::EnUs => {
                                        "Writes ~/.config/autostart/io.frpdesk.app.desktop"
                                    }
                                };
                                ui.text(desc).text_size(12).muted();
                            });
                            let mut enabled = app.autostart_enabled;
                            if ui.switch(&mut enabled, "").changed() {
                                app.set_autostart(enabled);
                            }
                        });

                    ui.separator();

                    ui.row()
                        .w_fill()
                        .items_center()
                        .justify_between()
                        .children(|ui| {
                            ui.column().gap(2).children(|ui| {
                                ui.text(s.config_dir).font_medium();
                                ui.text(app.store.root().display().to_string())
                                    .text_size(12)
                                    .mono()
                                    .muted();
                            });
                            ui.copy_button(app.store.root().display().to_string())
                                .small();
                        });
                });

                // About card
                settings_card(ui, s.card_about, s.card_about_desc, |ui| {
                    ui.row().w_fill().gap(14).items_center().children(|ui| {
                        ui.image(&logo).size(48, 48).alt("FRPDesk");
                        ui.column().gap(6).children(|ui| {
                            ui.row().gap(8).items_center().children(|ui| {
                                ui.heading("FRPDesk").text_size(16).font_semibold();
                                ui.badge(format!("v{}", env!("CARGO_PKG_VERSION")))
                                    .primary();
                                ui.badge(s.about_badge);
                            });
                            ui.text(s.about_platforms)
                                .text_size(12)
                                .text_color(t.muted_foreground);
                        });
                    });
                });
            });
    });
}

fn settings_card(ui: &mut Ui<'_>, title: &str, desc: &str, content: impl FnOnce(&mut Ui<'_>)) {
    ui.column()
        .w_fill()
        .p(20)
        .gap(14)
        .rounded_lg()
        .bg_surface()
        .bordered()
        .shadow_sm()
        .children(|ui| {
            ui.column().gap(2).children(|ui| {
                ui.heading(title).text_size(15).font_semibold();
                ui.text(desc).text_size(12).muted();
            });
            content(ui);
        });
}
