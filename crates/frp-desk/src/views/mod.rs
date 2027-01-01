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

pub fn page_title(page: crate::app::NavPage) -> (&'static str, &'static str) {
    match page {
        crate::app::NavPage::Dashboard => ("概览", "总览全部 FRPC 实例、隧道状态与运行指标"),
        crate::app::NavPage::Profiles => ("配置", "管理多个 FRPS 服务器配置，支持导入 frpc.toml"),
        crate::app::NavPage::Proxies => {
            ("隧道", "可视化管理 TCP / UDP / HTTP / HTTPS / STCP 等代理")
        }
        crate::app::NavPage::Logs => ("日志", "实时查看主程序及各实例连接日志与错误告警"),
        crate::app::NavPage::Settings => ("设置", "外观主题、系统托盘、FRPC 内核路径与数据目录"),
    }
}
