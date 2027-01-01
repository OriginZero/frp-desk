pub mod autostart;
pub mod manager;
pub mod model;
pub mod release;
pub mod storage;
pub mod templates;
pub mod toml_gen;
pub mod traffic;
pub mod updater;
pub mod validate;

pub use manager::{
    FrpEvent, FrpManager, InstanceRuntime, LogEntry, LogLevel, ProbeResult, ProcessState,
    ProxyRuntimeStatus,
};
pub use model::{
    AccentPreset, AppConfig, AuthMethod, DownloadRoute, GhProxyPreset, InstanceConfig, Language,
    LogConfig, PendingUpdateCleanup, ProxyConfig, ProxyType, ResolvedLanguage, ThemeMode,
    TransportConfig, TransportProtocol, UpdateChannel, WebServerConfig, detect_language_from_tags,
};
pub use release::{DownloadOptions, FrpRelease, InstallOutcome, InstalledFrpc};
pub use storage::ConfigStore;
pub use templates::{
    BundleDraftItem, PROXY_TEMPLATES, ProxyTemplate, ProxyTemplateItem, TemplateCategory,
    build_bundle_draft_items, build_proxies_from_bundle, build_proxy_from_single_template,
    find_template, templates_in_category,
};
pub use toml_gen::{generate_frpc_toml, import_frpc_toml};
pub use traffic::{
    TrafficCounters, TrafficRate, TrafficTracker, format_rate, parse_linux_proc_io,
    read_process_io, traffic_supported,
};
pub use updater::{AppUpdateRelease, UpdateCheckResult, UpdateDownloadOutcome};
pub use validate::{
    MAX_RECONNECT_ATTEMPTS, ValidationError, reconnect_delay_secs, requires_restart,
    validate_instance, validate_proxy,
};
