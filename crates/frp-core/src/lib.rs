pub mod autostart;
pub mod manager;
pub mod model;
pub mod release;
pub mod storage;
pub mod toml_gen;
pub mod updater;

pub use manager::{
    FrpEvent, FrpManager, InstanceRuntime, LogEntry, LogLevel, ProbeResult, ProcessState,
    ProxyRuntimeStatus,
};
pub use model::{
    AccentPreset, AppConfig, AuthMethod, DownloadRoute, GhProxyPreset, InstanceConfig, Language,
    LogConfig, ProxyConfig, ProxyType, ResolvedLanguage, ThemeMode, TransportConfig,
    TransportProtocol, UpdateChannel, WebServerConfig, detect_language_from_tags,
};
pub use release::{DownloadOptions, FrpRelease, InstallOutcome, InstalledFrpc};
pub use storage::ConfigStore;
pub use toml_gen::{generate_frpc_toml, import_frpc_toml};
pub use updater::{AppUpdateRelease, UpdateCheckResult, UpdateDownloadOutcome};
