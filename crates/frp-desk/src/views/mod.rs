pub mod dashboard;
pub mod logs;
pub mod profiles;
pub mod proxies;
pub mod settings;
pub mod sheets;
pub mod shell;

use cpui::{Color, Tone, Ui};
use frp_core::{LogLevel, ProcessState};

pub fn state_tone(state: ProcessState) -> Tone {
    match state {
        ProcessState::Running => Tone::Success,
        ProcessState::Starting => Tone::Warning,
        ProcessState::Error => Tone::Danger,
        ProcessState::Stopped => Tone::Neutral,
    }
}

pub fn state_color(ui: &Ui<'_>, state: ProcessState) -> Color {
    let t = ui.theme();
    match state {
        ProcessState::Running => t.success,
        ProcessState::Starting => t.warning,
        ProcessState::Error => t.danger,
        ProcessState::Stopped => t.muted_foreground,
    }
}

pub fn log_level_color(ui: &Ui<'_>, level: LogLevel) -> Color {
    let t = ui.theme();
    match level {
        LogLevel::Info => t.accent,
        LogLevel::Warn => t.warning,
        LogLevel::Error => t.danger,
    }
}

pub fn page_title(
    page: crate::app::NavPage,
    lang: frp_core::ResolvedLanguage,
) -> (&'static str, &'static str) {
    let s = crate::i18n::tr(lang);
    match page {
        crate::app::NavPage::Dashboard => (s.title_dashboard, s.sub_dashboard),
        crate::app::NavPage::Profiles => (s.title_profiles, s.sub_profiles),
        crate::app::NavPage::Proxies => (s.title_proxies, s.sub_proxies),
        crate::app::NavPage::Logs => (s.title_logs, s.sub_logs),
        crate::app::NavPage::Settings => (s.title_settings, s.sub_settings),
    }
}
