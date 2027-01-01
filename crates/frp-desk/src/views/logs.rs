use cpui::{IconName, Sizing, Tone, Ui};
use frp_core::{LogLevel, ResolvedLanguage};

use crate::app::{FrpDeskApp, LogFilter};
use crate::views::log_level_color;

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

        // Virtualized auto-scroll list (CPU-friendly for thousands of log lines)
        ui.column().w_fill().h(Sizing::FILL).p(16).children(|ui| {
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
                ui.list(entries.len())
                    .row_height(26)
                    .stick_to_end()
                    .fill()
                    .bordered()
                    .rounded_md()
                    .show(|ui, idx| {
                        let e = &entries[idx];
                        let level_color = log_level_color(ui, e.level);
                        let line_text = format!(
                            "[{}] [{}] [{}] {}",
                            e.timestamp,
                            e.level.label(),
                            e.instance_name,
                            e.message
                        );
                        ui.row()
                            .w_fill()
                            .h(26)
                            .px(10)
                            .gap(10)
                            .items_center()
                            .bg(if e.level == LogLevel::Error {
                                t.danger.alpha(0.08)
                            } else if idx % 2 == 1 {
                                t.muted.alpha(0.45)
                            } else {
                                t.surface
                            })
                            .children(|ui| {
                                ui.text(&e.timestamp).text_size(11).mono().muted().w(66);
                                ui.text(e.level.label())
                                    .text_size(11)
                                    .mono()
                                    .font_semibold()
                                    .text_color(level_color)
                                    .w(46);
                                ui.text(format!("[{}]", e.instance_name))
                                    .text_size(11)
                                    .muted()
                                    .truncate()
                                    .w(110);
                                ui.text(&e.message)
                                    .text_size(12)
                                    .mono()
                                    .selectable()
                                    .truncate()
                                    .w(Sizing::FILL);
                                ui.copy_button(&line_text).small();
                            });
                    });
            }
        });
    });
}
