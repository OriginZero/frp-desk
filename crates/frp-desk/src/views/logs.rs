use cpui::{IconName, Sizing, Tone, Ui};
use frp_core::{LogLevel, ResolvedLanguage};

use crate::app::{FrpDeskApp, LogFilter};

pub fn render(ui: &mut Ui<'_>, app: &mut FrpDeskApp) {
    let t = ui.theme();
    let lang = app.lang();
    let s = app.s();

    ui.column().fill().children(|ui| {
        // Build filtered snapshot from current filters (one frame lag only when filter just changed).
        let inst_filter = if app.log_instance_filter.is_empty() {
            None
        } else {
            Some(app.log_instance_filter.as_str())
        };
        let query = app.log_search.trim().to_ascii_lowercase();
        let entries: Vec<_> = app
            .manager
            .logs_for(inst_filter)
            .into_iter()
            .filter(|e| match app.log_level_filter {
                LogFilter::All => true,
                LogFilter::Info => e.level == LogLevel::Info,
                LogFilter::Warn => e.level == LogLevel::Warn,
                LogFilter::Error => e.level == LogLevel::Error,
            })
            .filter(|e| {
                if query.is_empty() {
                    true
                } else {
                    e.message.to_ascii_lowercase().contains(&query)
                        || e.instance_name.to_ascii_lowercase().contains(&query)
                }
            })
            .collect();

        // Toolbar
        ui.row()
            .w_fill()
            .px(22)
            .py(12)
            .gap(10)
            .bg(t.surface)
            .border_b(1, t.border)
            .items_center()
            .children(|ui| {
                let mut options: Vec<(String, String)> =
                    vec![(String::new(), s.global_logs.to_string())];
                for inst in &app.config.instances {
                    options.push((inst.id.clone(), inst.name.clone()));
                }
                ui.select(&mut app.log_instance_filter, &options).w(190);

                ui.segmented(&mut app.log_level_filter)
                    .small()
                    .children(|ui| {
                        ui.item(LogFilter::All, s.all);
                        ui.item(LogFilter::Info, "INFO");
                        ui.item(LogFilter::Warn, "WARN");
                        ui.item(LogFilter::Error, "ERROR");
                    });

                ui.text_input(&mut app.log_search)
                    .placeholder(s.log_search_placeholder)
                    .w(Sizing::FILL);

                let copy_label = match lang {
                    ResolvedLanguage::ZhCn => "复制",
                    ResolvedLanguage::EnUs => "Copy",
                };
                if ui
                    .button(copy_label)
                    .outline()
                    .small()
                    .icon(IconName::Copy)
                    .disabled(entries.is_empty())
                    .clicked()
                {
                    let mut all_text = String::new();
                    for e in &entries {
                        all_text.push_str(&format!(
                            "[{}] [{}] [{}] {}\n",
                            e.timestamp,
                            e.level.label(),
                            e.instance_name,
                            e.message
                        ));
                    }
                    ui.copy_text(&all_text);
                    let msg = match lang {
                        ResolvedLanguage::ZhCn => format!("已复制 {} 条日志", entries.len()),
                        ResolvedLanguage::EnUs => format!("Copied {} log line(s)", entries.len()),
                    };
                    app.notify(Tone::Success, msg);
                }

                if ui
                    .button(s.export)
                    .outline()
                    .small()
                    .icon(IconName::Download)
                    .clicked()
                {
                    let dlg = cpui::FileDialog::save_file()
                        .title(s.export_logs_title)
                        .file_name("frpdesk.log")
                        .filter(s.log_filter_name, &["log", "txt"]);
                    ui.show_file_dialog("export-logs", dlg);
                }

                if ui
                    .button(s.clear)
                    .ghost()
                    .small()
                    .icon(IconName::Trash)
                    .clicked()
                {
                    let filter = if app.log_instance_filter.is_empty() {
                        None
                    } else {
                        Some(app.log_instance_filter.as_str())
                    };
                    app.manager.clear_logs(filter);
                    app.notify(Tone::Neutral, s.toast_logs_cleared);
                }
            });

        // Selectable, multi-line copyable rich-text log viewer (shows latest 500 lines for smooth CPU rendering).
        const MAX_DISPLAY_LINES: usize = 500;
        ui.column().w_fill().h(Sizing::FILL).p(16).gap(6).children(|ui| {
            if entries.is_empty() {
                ui.column()
                    .fill()
                    .rounded_lg()
                    .bg_surface()
                    .bordered()
                    .items_center()
                    .justify_center()
                    .children(|ui| {
                        ui.empty(s.no_logs)
                            .icon(IconName::Terminal)
                            .description(s.no_logs_desc);
                    });
            } else {
                let total = entries.len();
                let start = total.saturating_sub(MAX_DISPLAY_LINES);
                let visible = &entries[start..];
                if start > 0 {
                    let note = match lang {
                        ResolvedLanguage::ZhCn => {
                            format!("仅显示最近 {MAX_DISPLAY_LINES} 条（共 {total} 条，点「复制」或「导出」获取全部）")
                        }
                        ResolvedLanguage::EnUs => {
                            format!("Showing latest {MAX_DISPLAY_LINES} of {total} lines (use Copy or Export for all)")
                        }
                    };
                    ui.text(note).text_size(11).muted();
                }

                ui.scroll()
                    .fill()
                    .stick_to_end()
                    .bg_surface()
                    .bordered()
                    .rounded_md()
                    .children(|ui| {
                        ui.column().w_fill().p(12).children(|ui| {
                            ui.rich_text::<()>(|rt| {
                                for (i, e) in visible.iter().enumerate() {
                                    let level_color = match e.level {
                                        LogLevel::Info => t.accent,
                                        LogLevel::Warn => t.warning,
                                        LogLevel::Error => t.danger,
                                    };
                                    rt.text(format!("{} ", e.timestamp)).mono().muted();
                                    rt.text(format!("{:<5} ", e.level.label()))
                                        .mono()
                                        .font_bold()
                                        .text_color(level_color);
                                    rt.text(format!("[{}] ", e.instance_name)).mono().muted();
                                    let msg_run = rt.text(&e.message).mono();
                                    if e.level == LogLevel::Error {
                                        let _ = msg_run.text_color(t.danger);
                                    } else if e.level == LogLevel::Warn {
                                        let _ = msg_run.text_color(t.warning);
                                    }
                                    if i + 1 < visible.len() {
                                        rt.text("\n");
                                    }
                                }
                            })
                            .text_size(12)
                            .line_height(1.55)
                            .selectable()
                            .w_fill();
                        });
                    });
            }
        });
    });
}
