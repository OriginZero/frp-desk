use cpui::{IconName, Tone, Ui};
use frp_core::{AccentPreset, DownloadRoute, GhProxyPreset, ThemeMode, UpdateChannel, updater};

use crate::app::FrpDeskApp;
use crate::theme::rgb_to_color;

pub fn render(ui: &mut Ui<'_>, app: &mut FrpDeskApp) {
    let t = ui.theme();

    ui.scroll().fill().children(|ui| {
        ui.column()
            .w_fill()
            .max_w(780)
            .p(22)
            .gap(18)
            .children(|ui| {
                // Appearance card
                settings_card(
                    ui,
                    "外观与主题",
                    "参考 FlClash Material 3 视觉风格，由 CPUI 纯 CPU 实时渲染",
                    |ui| {
                        ui.row()
                            .w_fill()
                            .items_center()
                            .justify_between()
                            .children(|ui| {
                                ui.text("主题模式").font_medium();
                                let before = app.config.theme_mode;
                                ui.segmented(&mut app.config.theme_mode).children(|ui| {
                                    ui.item(ThemeMode::System, "跟随系统");
                                    ui.item(ThemeMode::Light, "浅色");
                                    ui.item(ThemeMode::Dark, "深色");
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
                                ui.text("强调色").font_medium();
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
                                                let btn = ui.button(preset.label()).small().ghost();
                                                if btn.clicked() {
                                                    app.config.accent = preset;
                                                    app.mark_theme_dirty();
                                                }
                                            });
                                    }
                                });
                            });
                    },
                );

                // App update & shared GitHub acceleration card (matches user screenshots)
                settings_card(
                    ui,
                    "应用更新与 GitHub 加速",
                    "应用更新与 frpc 内核下载共用同一套下载线路与加速代理",
                    |ui| {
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
                                    ui.icon(IconName::Download)
                                        .size(18)
                                        .text_color(if app.available_update.is_some() {
                                            t.accent
                                        } else {
                                            t.muted_foreground
                                        });
                                    ui.column().gap(2).children(|ui| {
                                        let headline = if app.checking_update {
                                            "正在检查更新…".to_string()
                                        } else if let Some(ref upd) = app.available_update {
                                            format!("发现新版本 v{}", upd.version)
                                        } else {
                                            "已是最新版本".to_string()
                                        };
                                        ui.row().gap(8).items_center().children(|ui| {
                                            ui.text(headline).font_medium();
                                            if let Some(ref upd) = app.available_update {
                                                if upd.prerelease {
                                                    ui.badge("测试版").warning();
                                                } else {
                                                    ui.badge("稳定版").success();
                                                }
                                            }
                                        });
                                        ui.text(format!(
                                            "当前版本 {} · {}",
                                            env!("CARGO_PKG_VERSION"),
                                            app.config.update_channel.label()
                                        ))
                                        .text_size(12)
                                        .muted();
                                        if app.config.last_update_check_ts > 0 {
                                            let source =
                                                if app.config.last_update_check_source.is_empty() {
                                                    "GitHub".to_string()
                                                } else {
                                                    app.config.last_update_check_source.clone()
                                                };
                                            ui.text(format!(
                                                "上次检查：{}，来自 {source}。",
                                                updater::format_check_time(
                                                    app.config.last_update_check_ts
                                                )
                                            ))
                                            .text_size(11)
                                            .muted();
                                        }
                                    });
                                });

                                ui.row().gap(8).items_center().children(|ui| {
                                    if app.downloaded_update_path.is_some() {
                                        if ui
                                            .button("打开安装包")
                                            .primary()
                                            .small()
                                            .icon(IconName::Package)
                                            .clicked()
                                        {
                                            trigger_open_installer = true;
                                        }
                                        if ui
                                            .button("目录")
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
                                            .button("下载更新")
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
                                            .button("查看")
                                            .ghost()
                                            .small()
                                            .icon(IconName::ExternalLink)
                                            .clicked()
                                        {
                                            trigger_open_release = Some(upd.html_url.clone());
                                        }
                                    }

                                    if ui
                                        .button("检查更新")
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
                                    ui.text(format!("正在下载更新包 v{ver}…"))
                                        .text_size(12)
                                        .muted();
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
                                    ui.icon(IconName::Timer).size(18).text_color(t.muted_foreground);
                                    ui.column().gap(2).children(|ui| {
                                        ui.text("自动检查更新").font_medium();
                                        ui.text("每天检查一次，有新版本时提示，安装前需手动确认。")
                                            .text_size(12)
                                            .muted();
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
                                    ui.icon(IconName::Bell).size(18).text_color(t.muted_foreground);
                                    ui.column().gap(2).children(|ui| {
                                        ui.text("有新版本时发送通知").font_medium();
                                        ui.text(
                                            "自动检测到新版本时弹出提醒；关闭后仅在设置页内显示。",
                                        )
                                        .text_size(12)
                                        .muted();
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
                                        ui.text("更新通道").font_medium();
                                        ui.text("测试版提前提供新功能，稳定性可能不及稳定版。由测试版切换到稳定版后，需等到稳定版的版本号高于当前版本时才会更新。")
                                            .text_size(12)
                                            .muted();
                                    });
                                });
                                let ch_opts: Vec<(UpdateChannel, &'static str)> =
                                    UpdateChannel::ALL
                                        .into_iter()
                                        .map(|c| (c, c.label()))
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
                                    ui.icon(IconName::Globe).size(18).text_color(t.muted_foreground);
                                    ui.column().gap(2).children(|ui| {
                                        ui.text("下载线路").font_medium();
                                        ui.text(
                                            "加速代理由第三方提供，可获知本机 IP 及所下载文件；安装包须通过 SHA-256 校验。",
                                        )
                                        .text_size(12)
                                        .muted();
                                    });
                                });
                                let route_opts: Vec<(DownloadRoute, &'static str)> =
                                    DownloadRoute::ALL
                                        .into_iter()
                                        .map(|r| (r, r.label()))
                                        .collect();
                                let prev_route = app.config.download_route;
                                ui.select(&mut app.config.download_route, &route_opts).w(230);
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
                                            ui.text("加速代理").font_medium();
                                            let desc = match app.config.download_route {
                                                DownloadRoute::Proxy => {
                                                    "优先使用此代理，失败时依次尝试其他内置代理。"
                                                }
                                                _ => {
                                                    "GitHub 连接失败时，依次尝试此代理和其他内置代理。"
                                                }
                                            };
                                            ui.text(desc).text_size(12).muted();
                                        });
                                    });
                                    let proxy_opts: Vec<(GhProxyPreset, &'static str)> =
                                        GhProxyPreset::ALL
                                            .into_iter()
                                            .map(|p| (p, p.label()))
                                            .collect();
                                    let prev_proxy = app.config.download_proxy;
                                    ui.select(&mut app.config.download_proxy, &proxy_opts).w(170);
                                    if app.config.download_proxy != prev_proxy {
                                        app.save_config();
                                    }
                                });

                            if app.config.download_proxy == GhProxyPreset::Custom {
                                ui.row().w_fill().gap(8).items_center().children(|ui| {
                                    ui.text("自定义前缀").text_size(12).muted().w(84);
                                    if ui
                                        .text_input(&mut app.config.custom_proxy_url)
                                        .placeholder("例如 https://your-proxy.example.com/")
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
                        if trigger_open_installer {
                            app.open_downloaded_update();
                        }
                        if trigger_open_dir {
                            app.open_updates_dir();
                        }
                        if let Some(url) = trigger_open_release {
                            app.open_release_page(&url);
                        }
                    },
                );

                // frpc kernel & GitHub Release version manager card
                settings_card(
                    ui,
                    "frpc 内核与版本管理",
                    "共用上方「下载线路」与「加速代理」配置，支持多版本下载与切换",
                    |ui| {
                        ui.row()
                            .w_fill()
                            .items_center()
                            .justify_between()
                            .children(|ui| {
                                ui.text("当前生效").font_medium();
                                match &app.binary_status {
                                    Some(path) => {
                                        ui.row().gap(8).items_center().children(|ui| {
                                            ui.badge("已就绪").success().icon(IconName::Check);
                                            ui.text(path).text_size(12).mono().muted().truncate();
                                        });
                                    }
                                    None => {
                                        ui.badge("未找到 frpc").warning().icon(IconName::Alert);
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
                                            format!("{} (预发布 · {})", r.tag_name, r.published_at)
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
                                        .button("下载并启用")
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
                                    "获取官方版本"
                                } else {
                                    "刷新列表"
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
                                    ui.text(format!("正在下载 frpc v{ver}…"))
                                        .text_size(12)
                                        .muted();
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
                                    ui.text("已下载的托管版本")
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
                                                        ui.badge("使用中").success();
                                                    }
                                                });
                                                ui.row().gap(6).children(|ui| {
                                                    if !active
                                                        && ui
                                                            .button("启用")
                                                            .small()
                                                            .outline()
                                                            .clicked()
                                                    {
                                                        activate_ver = Some(item.version.clone());
                                                    }
                                                    if ui
                                                        .button("删除")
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

                        ui.text("手动指定路径（优先级高于托管版本）")
                            .text_size(12)
                            .muted();
                        ui.row().w_fill().gap(8).items_center().children(|ui| {
                            let changed = ui
                                .text_input(&mut app.config.frpc_binary_path)
                                .placeholder("留空则优先使用托管版本，其次系统 PATH")
                                .w_fill()
                                .changed();
                            if changed {
                                app.refresh_binary_status();
                                app.save_config();
                            }
                            if ui
                                .button("浏览…")
                                .outline()
                                .icon(IconName::FolderOpen)
                                .clicked()
                            {
                                let dlg =
                                    cpui::FileDialog::open_file().title("选择 frpc 可执行文件");
                                ui.show_file_dialog("pick-frpc-bin", dlg);
                            }
                            if ui.button("重检").ghost().icon(IconName::Refresh).clicked() {
                                app.refresh_binary_status();
                                if app.binary_status.is_some() {
                                    app.notify(Tone::Success, "已检测到 frpc 可执行文件");
                                } else {
                                    app.notify(Tone::Warning, "仍未找到 frpc，请下载或指定路径");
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
                    },
                );

                // System & tray card
                settings_card(
                    ui,
                    "系统集成",
                    "托盘常驻、关闭行为与配置持久化",
                    |ui| {
                        ui.row()
                            .w_fill()
                            .items_center()
                            .justify_between()
                            .children(|ui| {
                                ui.column().gap(2).children(|ui| {
                                    ui.text("关闭主窗口时最小化到托盘").font_medium();
                                    ui.text(
                                        "关闭窗口后保持 frpc 实例后台运行，右键托盘菜单可彻底退出",
                                    )
                                    .text_size(12)
                                    .muted();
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
                                    ui.text("开机自启").font_medium();
                                    #[cfg(target_os = "windows")]
                                    let desc = "写入 HKCU\\...\\Run 注册表，登录桌面后自动启动";
                                    #[cfg(target_os = "macos")]
                                    let desc = "写入 ~/Library/LaunchAgents/io.frpdesk.app.plist";
                                    #[cfg(all(unix, not(target_os = "macos")))]
                                    let desc = "写入 ~/.config/autostart/io.frpdesk.app.desktop";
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
                                    ui.text("配置目录").font_medium();
                                    ui.text(app.store.root().display().to_string())
                                        .text_size(12)
                                        .mono()
                                        .muted();
                                });
                                ui.copy_button(app.store.root().display().to_string())
                                    .small();
                            });
                    },
                );

                // About card
                settings_card(
                    ui,
                    "关于 FRPDesk",
                    "功能参考 frpc-desktop · 交互参考 FlClash · UI 基于 CPUI",
                    |ui| {
                        ui.row().w_fill().gap(10).items_center().children(|ui| {
                            ui.badge(format!("v{}", env!("CARGO_PKG_VERSION")))
                                .primary();
                            ui.badge("纯 CPU 渲染 · 无 GPU/WebView 依赖");
                        });
                        ui.text(
                            "支持的桌面平台：Windows 10+ / macOS 13+ / Linux (X11 & Wayland)。",
                        )
                        .text_size(12)
                        .text_color(t.muted_foreground);
                    },
                );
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
