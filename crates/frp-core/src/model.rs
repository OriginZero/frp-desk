use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    Auto,
    ZhCn,
    EnUs,
}

impl Language {
    pub const ALL: [Language; 3] = [Self::Auto, Self::ZhCn, Self::EnUs];

    /// Resolve a user preference against OS preferred language tags (e.g. `["zh-CN", "en-US"]`).
    pub fn resolve<S: AsRef<str>>(self, preferred_tags: &[S]) -> ResolvedLanguage {
        match self {
            Self::ZhCn => ResolvedLanguage::ZhCn,
            Self::EnUs => ResolvedLanguage::EnUs,
            Self::Auto => detect_language_from_tags(preferred_tags),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ResolvedLanguage {
    #[default]
    ZhCn,
    EnUs,
}

impl ResolvedLanguage {
    pub fn bcp47(self) -> &'static str {
        match self {
            Self::ZhCn => "zh-CN",
            Self::EnUs => "en-US",
        }
    }

    pub fn native_name(self) -> &'static str {
        match self {
            Self::ZhCn => "简体中文",
            Self::EnUs => "English",
        }
    }
}

/// Detect the best supported language from an ordered list of BCP 47 / POSIX locale tags.
pub fn detect_language_from_tags<S: AsRef<str>>(tags: &[S]) -> ResolvedLanguage {
    for tag in tags {
        let norm = tag.as_ref().trim().to_ascii_lowercase().replace('_', "-");
        if norm.is_empty() || norm == "c" || norm == "posix" {
            continue;
        }
        if norm == "zh" || norm.starts_with("zh-") {
            return ResolvedLanguage::ZhCn;
        }
        if norm == "en" || norm.starts_with("en-") {
            return ResolvedLanguage::EnUs;
        }
    }
    ResolvedLanguage::EnUs
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "跟随系统",
            Self::Light => "浅色",
            Self::Dark => "深色",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AccentPreset {
    #[default]
    Indigo,
    Sky,
    Emerald,
    Violet,
    Coral,
}

impl AccentPreset {
    pub const ALL: [AccentPreset; 5] = [
        Self::Indigo,
        Self::Sky,
        Self::Emerald,
        Self::Violet,
        Self::Coral,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Indigo => "靛青",
            Self::Sky => "天空蓝",
            Self::Emerald => "翠绿",
            Self::Violet => "紫罗兰",
            Self::Coral => "珊瑚橙",
        }
    }

    pub fn rgb(self) -> (u8, u8, u8) {
        match self {
            Self::Indigo => (79, 70, 229),
            Self::Sky => (2, 132, 199),
            Self::Emerald => (5, 150, 105),
            Self::Violet => (124, 58, 237),
            Self::Coral => (234, 88, 12),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DownloadRoute {
    #[default]
    Auto,
    Github,
    Proxy,
}

impl DownloadRoute {
    pub const ALL: [DownloadRoute; 3] = [Self::Auto, Self::Github, Self::Proxy];

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "自动（GitHub、加速代理）",
            Self::Github => "GitHub 直连",
            Self::Proxy => "加速代理（国内推荐）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GhProxyPreset {
    #[default]
    GhProxyCom,
    GhProxyOrg,
    GhProxyNet,
    GhFastTop,
    Custom,
}

impl GhProxyPreset {
    pub const BUILTIN: [GhProxyPreset; 4] = [
        Self::GhProxyCom,
        Self::GhProxyOrg,
        Self::GhProxyNet,
        Self::GhFastTop,
    ];

    pub const ALL: [GhProxyPreset; 5] = [
        Self::GhProxyCom,
        Self::GhProxyOrg,
        Self::GhProxyNet,
        Self::GhFastTop,
        Self::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::GhProxyCom => "gh-proxy.com",
            Self::GhProxyOrg => "gh-proxy.org",
            Self::GhProxyNet => "ghproxy.net",
            Self::GhFastTop => "ghfast.top",
            Self::Custom => "自定义",
        }
    }

    pub fn prefix(self) -> Option<&'static str> {
        match self {
            Self::GhProxyCom => Some("https://gh-proxy.com/"),
            Self::GhProxyOrg => Some("https://gh-proxy.org/"),
            Self::GhProxyNet => Some("https://ghproxy.net/"),
            Self::GhFastTop => Some("https://ghfast.top/"),
            Self::Custom => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum UpdateChannel {
    #[default]
    Stable,
    Beta,
}

impl UpdateChannel {
    pub const ALL: [UpdateChannel; 2] = [Self::Stable, Self::Beta];

    pub fn label(self) -> &'static str {
        match self {
            Self::Stable => "稳定版",
            Self::Beta => "测试版",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AuthMethod {
    None,
    #[default]
    Token,
}

impl AuthMethod {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "无鉴权",
            Self::Token => "Token",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum TransportProtocol {
    #[default]
    Tcp,
    Kcp,
    Quic,
    Websocket,
    Wss,
}

impl TransportProtocol {
    pub const ALL: [TransportProtocol; 5] =
        [Self::Tcp, Self::Kcp, Self::Quic, Self::Websocket, Self::Wss];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tcp => "tcp",
            Self::Kcp => "kcp",
            Self::Quic => "quic",
            Self::Websocket => "websocket",
            Self::Wss => "wss",
        }
    }

    pub fn from_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "kcp" => Self::Kcp,
            "quic" => Self::Quic,
            "websocket" | "ws" => Self::Websocket,
            "wss" => Self::Wss,
            _ => Self::Tcp,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ProxyType {
    #[default]
    Tcp,
    Udp,
    Http,
    Https,
    Stcp,
    Xtcp,
    Sudp,
}

impl ProxyType {
    pub const ALL: [ProxyType; 7] = [
        Self::Tcp,
        Self::Udp,
        Self::Http,
        Self::Https,
        Self::Stcp,
        Self::Xtcp,
        Self::Sudp,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tcp => "tcp",
            Self::Udp => "udp",
            Self::Http => "http",
            Self::Https => "https",
            Self::Stcp => "stcp",
            Self::Xtcp => "xtcp",
            Self::Sudp => "sudp",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Tcp => "TCP",
            Self::Udp => "UDP",
            Self::Http => "HTTP",
            Self::Https => "HTTPS",
            Self::Stcp => "STCP",
            Self::Xtcp => "XTCP",
            Self::Sudp => "SUDP",
        }
    }

    pub fn from_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "udp" => Self::Udp,
            "http" => Self::Http,
            "https" => Self::Https,
            "stcp" => Self::Stcp,
            "xtcp" => Self::Xtcp,
            "sudp" => Self::Sudp,
            _ => Self::Tcp,
        }
    }

    pub fn uses_remote_port(self) -> bool {
        matches!(self, Self::Tcp | Self::Udp)
    }

    pub fn uses_domains(self) -> bool {
        matches!(self, Self::Http | Self::Https)
    }

    pub fn uses_secret_key(self) -> bool {
        matches!(self, Self::Stcp | Self::Xtcp | Self::Sudp)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransportConfig {
    pub protocol: TransportProtocol,
    pub tls_enable: bool,
    pub tcp_mux: bool,
    pub heartbeat_interval: u32,
}

impl Default for TransportConfig {
    fn default() -> Self {
        Self {
            protocol: TransportProtocol::Tcp,
            tls_enable: true,
            tcp_mux: true,
            heartbeat_interval: 30,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebServerConfig {
    pub enabled: bool,
    pub addr: String,
    pub port: u16,
    pub user: String,
    pub password: String,
}

impl WebServerConfig {
    pub fn with_port(port: u16) -> Self {
        let secret = Uuid::new_v4().simple().to_string();
        Self {
            enabled: true,
            addr: "127.0.0.1".to_string(),
            port,
            user: "frpdesk".to_string(),
            password: secret[..12].to_string(),
        }
    }
}

impl Default for WebServerConfig {
    fn default() -> Self {
        Self::with_port(7400)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogConfig {
    pub level: String,
    pub max_days: u32,
}

impl Default for LogConfig {
    fn default() -> Self {
        Self {
            level: "info".to_string(),
            max_days: 3,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyConfig {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub proxy_type: ProxyType,
    pub local_ip: String,
    pub local_port: u16,
    pub remote_port: Option<u16>,
    pub custom_domains: Vec<String>,
    pub subdomain: String,
    pub secret_key: String,
    pub use_encryption: bool,
    pub use_compression: bool,
    pub remark: String,
}

impl ProxyConfig {
    pub fn new(name: impl Into<String>, proxy_type: ProxyType, local_port: u16) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            name: name.into(),
            enabled: true,
            proxy_type,
            local_ip: "127.0.0.1".to_string(),
            local_port,
            remote_port: if proxy_type.uses_remote_port() {
                Some(local_port.saturating_add(10000))
            } else {
                None
            },
            custom_domains: Vec::new(),
            subdomain: String::new(),
            secret_key: String::new(),
            use_encryption: false,
            use_compression: false,
            remark: String::new(),
        }
    }

    /// Human-readable public endpoint for quick copy & display.
    pub fn public_endpoint(&self, server_addr: &str) -> String {
        match self.proxy_type {
            ProxyType::Tcp | ProxyType::Udp => match self.remote_port {
                Some(port) => format!("{server_addr}:{port}"),
                None => format!("{server_addr}:(自动)"),
            },
            ProxyType::Http => {
                if let Some(d) = self.custom_domains.first() {
                    format!("http://{d}")
                } else if !self.subdomain.is_empty() {
                    format!("http://{}.{}", self.subdomain, server_addr)
                } else {
                    format!("http://{server_addr}")
                }
            }
            ProxyType::Https => {
                if let Some(d) = self.custom_domains.first() {
                    format!("https://{d}")
                } else if !self.subdomain.is_empty() {
                    format!("https://{}.{}", self.subdomain, server_addr)
                } else {
                    format!("https://{server_addr}")
                }
            }
            ProxyType::Stcp | ProxyType::Xtcp | ProxyType::Sudp => {
                format!("{}://{}", self.proxy_type.as_str(), self.name)
            }
        }
    }

    pub fn local_endpoint(&self) -> String {
        format!("{}:{}", self.local_ip, self.local_port)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstanceConfig {
    pub id: String,
    pub name: String,
    pub remark: String,
    pub auto_start: bool,
    pub auto_reconnect: bool,
    pub server_addr: String,
    pub server_port: u16,
    pub auth_method: AuthMethod,
    pub auth_token: String,
    pub user: String,
    pub transport: TransportConfig,
    pub web_server: WebServerConfig,
    pub log: LogConfig,
    pub proxies: Vec<ProxyConfig>,
}

impl InstanceConfig {
    pub fn new(
        name: impl Into<String>,
        server_addr: impl Into<String>,
        port: u16,
        admin_port: u16,
    ) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            name: name.into(),
            remark: String::new(),
            auto_start: false,
            auto_reconnect: true,
            server_addr: server_addr.into(),
            server_port: port,
            auth_method: AuthMethod::Token,
            auth_token: String::new(),
            user: String::new(),
            transport: TransportConfig::default(),
            web_server: WebServerConfig::with_port(admin_port),
            log: LogConfig::default(),
            proxies: Vec::new(),
        }
    }

    pub fn enabled_proxy_count(&self) -> usize {
        self.proxies.iter().filter(|p| p.enabled).count()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingUpdateCleanup {
    pub file_name: String,
    pub prev_version: String,
    pub prev_exe_mtime_secs: u64,
    pub prev_exe_size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub version: u32,
    #[serde(default)]
    pub language: Language,
    pub theme_mode: ThemeMode,
    pub accent: AccentPreset,
    pub close_to_tray: bool,
    pub launch_at_login: bool,
    pub frpc_binary_path: String,
    #[serde(default)]
    pub managed_frpc_version: String,
    #[serde(default)]
    pub download_route: DownloadRoute,
    #[serde(default)]
    pub download_proxy: GhProxyPreset,
    #[serde(default)]
    pub custom_proxy_url: String,
    #[serde(default)]
    pub update_channel: UpdateChannel,
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    #[serde(default = "default_true")]
    pub notify_updates: bool,
    #[serde(default)]
    pub last_update_check_ts: u64,
    #[serde(default)]
    pub last_update_check_source: String,
    #[serde(default = "default_true")]
    pub restore_last_running: bool,
    #[serde(default)]
    pub last_running_instances: Vec<String>,
    #[serde(default)]
    pub pending_update_cleanup: Option<PendingUpdateCleanup>,
    pub instances: Vec<InstanceConfig>,
}

fn default_true() -> bool {
    true
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            version: 1,
            language: Language::Auto,
            theme_mode: ThemeMode::System,
            accent: AccentPreset::Indigo,
            close_to_tray: true,
            launch_at_login: false,
            frpc_binary_path: String::new(),
            managed_frpc_version: String::new(),
            download_route: DownloadRoute::Auto,
            download_proxy: GhProxyPreset::GhProxyCom,
            custom_proxy_url: String::new(),
            update_channel: UpdateChannel::Stable,
            auto_check_updates: true,
            notify_updates: true,
            last_update_check_ts: 0,
            last_update_check_source: String::new(),
            restore_last_running: true,
            last_running_instances: Vec::new(),
            pending_update_cleanup: None,
            instances: vec![sample_demo_instance()],
        }
    }
}

impl AppConfig {
    pub fn next_admin_port(&self) -> u16 {
        let mut port = 7400u16;
        while self.instances.iter().any(|i| i.web_server.port == port) {
            port = port.saturating_add(1);
        }
        port
    }

    pub fn total_proxies(&self) -> usize {
        self.instances.iter().map(|i| i.proxies.len()).sum()
    }

    pub fn total_enabled_proxies(&self) -> usize {
        self.instances
            .iter()
            .map(InstanceConfig::enabled_proxy_count)
            .sum()
    }

    pub fn mark_instance_running(&mut self, id: &str) {
        if !self.last_running_instances.iter().any(|x| x == id) {
            self.last_running_instances.push(id.to_string());
        }
    }

    pub fn unmark_instance_running(&mut self, id: &str) {
        self.last_running_instances.retain(|x| x != id);
    }

    pub fn prune_last_running(&mut self) -> bool {
        let before = self.last_running_instances.len();
        self.last_running_instances
            .retain(|id| self.instances.iter().any(|i| i.id == *id));
        self.last_running_instances.len() != before
    }
}

fn sample_demo_instance() -> InstanceConfig {
    let mut inst = InstanceConfig::new("家庭 NAS 节点", "frp.example.com", 7000, 7400);
    inst.remark = "示例配置：请填写你的 FRPS 地址与 Token".to_string();
    inst.auth_token = "change_me_token".to_string();

    let mut ssh = ProxyConfig::new("ssh-home", ProxyType::Tcp, 22);
    ssh.remote_port = Some(6022);
    ssh.remark = "SSH 远程终端".to_string();

    let mut web = ProxyConfig::new("nas-panel", ProxyType::Https, 5001);
    web.custom_domains = vec!["nas.example.com".to_string()];
    web.remark = "NAS 管理面板".to_string();

    let mut rd = ProxyConfig::new("rustdesk-hbbs", ProxyType::Tcp, 21116);
    rd.remote_port = Some(21116);
    rd.remark = "远程桌面中继".to_string();

    let mut private_db = ProxyConfig::new("postgres-private", ProxyType::Stcp, 5432);
    private_db.secret_key = "db_secret_key".to_string();
    private_db.enabled = false;
    private_db.remark = "安全隧道示例（STCP）".to_string();

    inst.proxies = vec![ssh, web, rd, private_db];
    inst
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_language_from_locale_tags() {
        assert_eq!(
            detect_language_from_tags(&["zh-CN"]),
            ResolvedLanguage::ZhCn
        );
        assert_eq!(
            detect_language_from_tags(&["zh_TW.UTF-8"]),
            ResolvedLanguage::ZhCn
        );
        assert_eq!(
            detect_language_from_tags(&["zh-Hans-SG", "en-US"]),
            ResolvedLanguage::ZhCn
        );
        assert_eq!(
            detect_language_from_tags(&["en-US"]),
            ResolvedLanguage::EnUs
        );
        assert_eq!(
            detect_language_from_tags(&["ja-JP", "zh-CN"]),
            ResolvedLanguage::ZhCn
        );
        assert_eq!(
            detect_language_from_tags(&["fr-FR"]),
            ResolvedLanguage::EnUs
        );
        assert_eq!(
            detect_language_from_tags::<&str>(&[]),
            ResolvedLanguage::EnUs
        );
        assert_eq!(Language::ZhCn.resolve(&["en-US"]), ResolvedLanguage::ZhCn);
        assert_eq!(Language::EnUs.resolve(&["zh-CN"]), ResolvedLanguage::EnUs);
    }

    #[test]
    fn formats_proxy_public_endpoints() {
        let mut tcp = ProxyConfig::new("ssh", ProxyType::Tcp, 22);
        tcp.remote_port = Some(6022);
        assert_eq!(
            tcp.public_endpoint("frp.example.com"),
            "frp.example.com:6022"
        );

        let mut http = ProxyConfig::new("web", ProxyType::Http, 8080);
        http.custom_domains = vec!["app.example.com".to_string()];
        assert_eq!(
            http.public_endpoint("frp.example.com"),
            "http://app.example.com"
        );

        let mut https = ProxyConfig::new("nas", ProxyType::Https, 5001);
        https.subdomain = "nas".to_string();
        assert_eq!(
            https.public_endpoint("example.com"),
            "https://nas.example.com"
        );

        let stcp = ProxyConfig::new("db", ProxyType::Stcp, 5432);
        assert_eq!(stcp.public_endpoint("frp.example.com"), "stcp://db");
    }

    #[test]
    fn restores_last_running_defaults_for_old_configs() {
        let mut val = serde_json::to_value(AppConfig::default()).expect("serialize default");
        let obj = val.as_object_mut().expect("object");
        obj.remove("restore_last_running");
        obj.remove("last_running_instances");
        let mut cfg: AppConfig = serde_json::from_value(val).expect("parse old config");
        assert!(cfg.restore_last_running);
        assert!(cfg.last_running_instances.is_empty());

        cfg.instances
            .push(InstanceConfig::new("a", "127.0.0.1", 7000, 7400));
        let id = cfg.instances[0].id.clone();
        cfg.mark_instance_running(&id);
        cfg.mark_instance_running(&id);
        assert_eq!(cfg.last_running_instances.len(), 1);
        cfg.mark_instance_running("stale-deleted-id");
        assert!(cfg.prune_last_running());
        assert_eq!(cfg.last_running_instances, vec![id.clone()]);
        cfg.unmark_instance_running(&id);
        assert!(cfg.last_running_instances.is_empty());
    }
}
