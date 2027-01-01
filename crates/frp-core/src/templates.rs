//! Preset service templates for creating single proxies or multi-port bundles
//! (such as Sunshine game streaming, MSTSC/RDP, SSH, VNC, HTTP/HTTPS, SMB,
//! Minecraft Java, MySQL, and Redis).

use crate::model::{ProxyConfig, ProxyType, ResolvedLanguage};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateCategory {
    All,
    Remote,
    StreamGame,
    WebNas,
    DevDb,
}

impl TemplateCategory {
    pub const ALL: [Self; 5] = [
        Self::All,
        Self::Remote,
        Self::StreamGame,
        Self::WebNas,
        Self::DevDb,
    ];

    pub fn label(self, lang: ResolvedLanguage) -> &'static str {
        match (self, lang) {
            (Self::All, ResolvedLanguage::ZhCn) => "全部",
            (Self::Remote, ResolvedLanguage::ZhCn) => "远程",
            (Self::StreamGame, ResolvedLanguage::ZhCn) => "串流/游戏",
            (Self::WebNas, ResolvedLanguage::ZhCn) => "Web/NAS",
            (Self::DevDb, ResolvedLanguage::ZhCn) => "开发/数据库",
            (Self::All, ResolvedLanguage::EnUs) => "All",
            (Self::Remote, ResolvedLanguage::EnUs) => "Remote",
            (Self::StreamGame, ResolvedLanguage::EnUs) => "Stream/Game",
            (Self::WebNas, ResolvedLanguage::EnUs) => "Web/NAS",
            (Self::DevDb, ResolvedLanguage::EnUs) => "Dev/DB",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ProxyTemplateItem {
    pub suffix: &'static str,
    pub proxy_type: ProxyType,
    pub local_port: u16,
    pub remote_port: Option<u16>,
    pub note_zh: &'static str,
    pub note_en: &'static str,
    pub warn_zh: Option<&'static str>,
    pub warn_en: Option<&'static str>,
    pub default_enabled: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct ProxyTemplate {
    pub id: &'static str,
    pub category: TemplateCategory,
    pub name_zh: &'static str,
    pub name_en: &'static str,
    pub desc_zh: &'static str,
    pub desc_en: &'static str,
    pub badge_zh: &'static str,
    pub badge_en: &'static str,
    pub is_bundle: bool,
    pub default_prefix: &'static str,
    pub default_local_ip: &'static str,
    pub default_domains: &'static str,
    pub remark_zh: &'static str,
    pub remark_en: &'static str,
    pub use_encryption: bool,
    pub use_compression: bool,
    pub items: &'static [ProxyTemplateItem],
}

impl ProxyTemplate {
    pub fn name(&self, lang: ResolvedLanguage) -> &'static str {
        match lang {
            ResolvedLanguage::ZhCn => self.name_zh,
            ResolvedLanguage::EnUs => self.name_en,
        }
    }

    pub fn desc(&self, lang: ResolvedLanguage) -> &'static str {
        match lang {
            ResolvedLanguage::ZhCn => self.desc_zh,
            ResolvedLanguage::EnUs => self.desc_en,
        }
    }

    pub fn badge(&self, lang: ResolvedLanguage) -> &'static str {
        match lang {
            ResolvedLanguage::ZhCn => self.badge_zh,
            ResolvedLanguage::EnUs => self.badge_en,
        }
    }

    pub fn remark(&self, lang: ResolvedLanguage) -> &'static str {
        match lang {
            ResolvedLanguage::ZhCn => self.remark_zh,
            ResolvedLanguage::EnUs => self.remark_en,
        }
    }
}

/// Editable runtime row for a multi-port bundle template.
#[derive(Debug, Clone)]
pub struct BundleDraftItem {
    pub enabled: bool,
    pub suffix: String,
    pub proxy_type: ProxyType,
    pub local_port: u16,
    pub remote_port_text: String,
    pub note: String,
    pub warn: Option<String>,
}

const SUNSHINE_ITEMS: &[ProxyTemplateItem] = &[
    ProxyTemplateItem {
        suffix: "https",
        proxy_type: ProxyType::Tcp,
        local_port: 47984,
        remote_port: Some(47984),
        note_zh: "HTTPS 通信",
        note_en: "HTTPS",
        warn_zh: None,
        warn_en: None,
        default_enabled: true,
    },
    ProxyTemplateItem {
        suffix: "http",
        proxy_type: ProxyType::Tcp,
        local_port: 47989,
        remote_port: Some(47989),
        note_zh: "HTTP 通信",
        note_en: "HTTP",
        warn_zh: None,
        warn_en: None,
        default_enabled: true,
    },
    ProxyTemplateItem {
        suffix: "rtsp",
        proxy_type: ProxyType::Tcp,
        local_port: 48010,
        remote_port: Some(48010),
        note_zh: "RTSP 控制",
        note_en: "RTSP",
        warn_zh: None,
        warn_en: None,
        default_enabled: true,
    },
    ProxyTemplateItem {
        suffix: "video",
        proxy_type: ProxyType::Udp,
        local_port: 47998,
        remote_port: Some(47998),
        note_zh: "视频流",
        note_en: "Video",
        warn_zh: None,
        warn_en: None,
        default_enabled: true,
    },
    ProxyTemplateItem {
        suffix: "control",
        proxy_type: ProxyType::Udp,
        local_port: 47999,
        remote_port: Some(47999),
        note_zh: "键鼠手柄输入",
        note_en: "Control",
        warn_zh: None,
        warn_en: None,
        default_enabled: true,
    },
    ProxyTemplateItem {
        suffix: "audio",
        proxy_type: ProxyType::Udp,
        local_port: 48000,
        remote_port: Some(48000),
        note_zh: "音频流",
        note_en: "Audio",
        warn_zh: None,
        warn_en: None,
        default_enabled: true,
    },
    ProxyTemplateItem {
        suffix: "mic",
        proxy_type: ProxyType::Udp,
        local_port: 48002,
        remote_port: Some(48002),
        note_zh: "麦克风（可选）",
        note_en: "Mic (optional)",
        warn_zh: None,
        warn_en: None,
        default_enabled: true,
    },
    ProxyTemplateItem {
        suffix: "webui",
        proxy_type: ProxyType::Tcp,
        local_port: 47990,
        remote_port: Some(47990),
        note_zh: "管理后台",
        note_en: "Web UI",
        warn_zh: Some("不建议公网暴露"),
        warn_en: Some("Keep private"),
        default_enabled: false,
    },
];

const MSTSC_ITEMS: &[ProxyTemplateItem] = &[ProxyTemplateItem {
    suffix: "desktop",
    proxy_type: ProxyType::Tcp,
    local_port: 3389,
    remote_port: Some(3389),
    note_zh: "Windows 远程桌面",
    note_en: "Windows Remote Desktop",
    warn_zh: None,
    warn_en: None,
    default_enabled: true,
}];

const SSH_ITEMS: &[ProxyTemplateItem] = &[ProxyTemplateItem {
    suffix: "home",
    proxy_type: ProxyType::Tcp,
    local_port: 22,
    remote_port: Some(6022),
    note_zh: "SSH 远程终端",
    note_en: "SSH shell",
    warn_zh: None,
    warn_en: None,
    default_enabled: true,
}];

const VNC_ITEMS: &[ProxyTemplateItem] = &[ProxyTemplateItem {
    suffix: "desktop",
    proxy_type: ProxyType::Tcp,
    local_port: 5900,
    remote_port: Some(5900),
    note_zh: "VNC 远程桌面",
    note_en: "VNC desktop",
    warn_zh: None,
    warn_en: None,
    default_enabled: true,
}];

const HTTP_ITEMS: &[ProxyTemplateItem] = &[ProxyTemplateItem {
    suffix: "http",
    proxy_type: ProxyType::Http,
    local_port: 8080,
    remote_port: None,
    note_zh: "内网 Web 服务",
    note_en: "Local web service",
    warn_zh: None,
    warn_en: None,
    default_enabled: true,
}];

const HTTPS_ITEMS: &[ProxyTemplateItem] = &[ProxyTemplateItem {
    suffix: "https",
    proxy_type: ProxyType::Https,
    local_port: 8443,
    remote_port: None,
    note_zh: "HTTPS 加密 Web",
    note_en: "TLS web service",
    warn_zh: None,
    warn_en: None,
    default_enabled: true,
}];

const SMB_ITEMS: &[ProxyTemplateItem] = &[ProxyTemplateItem {
    suffix: "nas",
    proxy_type: ProxyType::Tcp,
    local_port: 445,
    remote_port: Some(4445),
    note_zh: "SMB 文件共享",
    note_en: "SMB share",
    warn_zh: None,
    warn_en: None,
    default_enabled: true,
}];

const MINECRAFT_ITEMS: &[ProxyTemplateItem] = &[ProxyTemplateItem {
    suffix: "java",
    proxy_type: ProxyType::Tcp,
    local_port: 25565,
    remote_port: Some(25565),
    note_zh: "Minecraft Java 联机",
    note_en: "Minecraft Java server",
    warn_zh: None,
    warn_en: None,
    default_enabled: true,
}];

const MYSQL_ITEMS: &[ProxyTemplateItem] = &[ProxyTemplateItem {
    suffix: "dev",
    proxy_type: ProxyType::Tcp,
    local_port: 3306,
    remote_port: Some(13306),
    note_zh: "MySQL 数据库",
    note_en: "MySQL database",
    warn_zh: None,
    warn_en: None,
    default_enabled: true,
}];

const REDIS_ITEMS: &[ProxyTemplateItem] = &[ProxyTemplateItem {
    suffix: "dev",
    proxy_type: ProxyType::Tcp,
    local_port: 6379,
    remote_port: Some(16379),
    note_zh: "Redis 缓存",
    note_en: "Redis cache",
    warn_zh: None,
    warn_en: None,
    default_enabled: true,
}];

pub const PROXY_TEMPLATES: &[ProxyTemplate] = &[
    ProxyTemplate {
        id: "sunshine",
        category: TemplateCategory::StreamGame,
        name_zh: "Sunshine 串流",
        name_en: "Sunshine Stream",
        desc_zh: "Moonlight 套件（默认跳过 47990）",
        desc_en: "Moonlight suite (skips 47990)",
        badge_zh: "多端口 · 8 条",
        badge_en: "Bundle · 8",
        is_bundle: true,
        default_prefix: "sunshine",
        default_local_ip: "127.0.0.1",
        default_domains: "",
        remark_zh: "Sunshine 游戏串流",
        remark_en: "Sunshine game streaming",
        use_encryption: false,
        use_compression: false,
        items: SUNSHINE_ITEMS,
    },
    ProxyTemplate {
        id: "mstsc",
        category: TemplateCategory::Remote,
        name_zh: "MSTSC / RDP",
        name_en: "MSTSC / RDP",
        desc_zh: "Windows 远程桌面",
        desc_en: "Windows Remote Desktop",
        badge_zh: "TCP · 3389",
        badge_en: "TCP · 3389",
        is_bundle: false,
        default_prefix: "rdp-desktop",
        default_local_ip: "127.0.0.1",
        default_domains: "",
        remark_zh: "Windows 远程桌面 (MSTSC)",
        remark_en: "Windows Remote Desktop (MSTSC)",
        use_encryption: true,
        use_compression: false,
        items: MSTSC_ITEMS,
    },
    ProxyTemplate {
        id: "ssh",
        category: TemplateCategory::Remote,
        name_zh: "SSH 终端",
        name_en: "SSH",
        desc_zh: "Linux / macOS / WSL 登录",
        desc_en: "Linux / macOS / WSL shell",
        badge_zh: "TCP · 22",
        badge_en: "TCP · 22",
        is_bundle: false,
        default_prefix: "ssh-home",
        default_local_ip: "127.0.0.1",
        default_domains: "",
        remark_zh: "SSH 远程终端",
        remark_en: "SSH remote shell",
        use_encryption: true,
        use_compression: true,
        items: SSH_ITEMS,
    },
    ProxyTemplate {
        id: "vnc",
        category: TemplateCategory::Remote,
        name_zh: "VNC 桌面",
        name_en: "VNC",
        desc_zh: "跨平台图形远程控制",
        desc_en: "Cross-platform remote desktop",
        badge_zh: "TCP · 5900",
        badge_en: "TCP · 5900",
        is_bundle: false,
        default_prefix: "vnc-desktop",
        default_local_ip: "127.0.0.1",
        default_domains: "",
        remark_zh: "VNC 远程桌面",
        remark_en: "VNC remote desktop",
        use_encryption: true,
        use_compression: false,
        items: VNC_ITEMS,
    },
    ProxyTemplate {
        id: "http",
        category: TemplateCategory::WebNas,
        name_zh: "HTTP Web",
        name_en: "HTTP Web",
        desc_zh: "内网网站 / 反代服务",
        desc_en: "Local web / reverse proxy",
        badge_zh: "HTTP · 8080",
        badge_en: "HTTP · 8080",
        is_bundle: false,
        default_prefix: "web-http",
        default_local_ip: "127.0.0.1",
        default_domains: "app.example.com",
        remark_zh: "内网 Web 服务",
        remark_en: "Local web service",
        use_encryption: false,
        use_compression: true,
        items: HTTP_ITEMS,
    },
    ProxyTemplate {
        id: "https",
        category: TemplateCategory::WebNas,
        name_zh: "HTTPS Web",
        name_en: "HTTPS Web",
        desc_zh: "加密 Web / 面板服务",
        desc_en: "TLS web / admin panel",
        badge_zh: "HTTPS · 8443",
        badge_en: "HTTPS · 8443",
        is_bundle: false,
        default_prefix: "web-https",
        default_local_ip: "127.0.0.1",
        default_domains: "secure.example.com",
        remark_zh: "HTTPS 加密 Web",
        remark_en: "TLS web service",
        use_encryption: false,
        use_compression: false,
        items: HTTPS_ITEMS,
    },
    ProxyTemplate {
        id: "smb",
        category: TemplateCategory::WebNas,
        name_zh: "SMB 文件共享",
        name_en: "SMB Share",
        desc_zh: "Windows / NAS 目录挂载",
        desc_en: "Windows / NAS mount",
        badge_zh: "TCP · 445",
        badge_en: "TCP · 445",
        is_bundle: false,
        default_prefix: "smb-nas",
        default_local_ip: "127.0.0.1",
        default_domains: "",
        remark_zh: "SMB 共享（建议改用 STCP）",
        remark_en: "SMB share (STCP recommended)",
        use_encryption: true,
        use_compression: false,
        items: SMB_ITEMS,
    },
    ProxyTemplate {
        id: "minecraft",
        category: TemplateCategory::StreamGame,
        name_zh: "Minecraft Java",
        name_en: "Minecraft Java",
        desc_zh: "MC Java 版联机服",
        desc_en: "MC Java server",
        badge_zh: "TCP · 25565",
        badge_en: "TCP · 25565",
        is_bundle: false,
        default_prefix: "mc-java",
        default_local_ip: "127.0.0.1",
        default_domains: "",
        remark_zh: "Minecraft Java 联机",
        remark_en: "Minecraft Java server",
        use_encryption: false,
        use_compression: true,
        items: MINECRAFT_ITEMS,
    },
    ProxyTemplate {
        id: "mysql",
        category: TemplateCategory::DevDb,
        name_zh: "MySQL",
        name_en: "MySQL",
        desc_zh: "数据库远程调试",
        desc_en: "Database forwarding",
        badge_zh: "TCP · 3306",
        badge_en: "TCP · 3306",
        is_bundle: false,
        default_prefix: "mysql-dev",
        default_local_ip: "127.0.0.1",
        default_domains: "",
        remark_zh: "MySQL 数据库",
        remark_en: "MySQL database",
        use_encryption: true,
        use_compression: false,
        items: MYSQL_ITEMS,
    },
    ProxyTemplate {
        id: "redis",
        category: TemplateCategory::DevDb,
        name_zh: "Redis",
        name_en: "Redis",
        desc_zh: "缓存服务端口转发",
        desc_en: "Cache port forwarding",
        badge_zh: "TCP · 6379",
        badge_en: "TCP · 6379",
        is_bundle: false,
        default_prefix: "redis-dev",
        default_local_ip: "127.0.0.1",
        default_domains: "",
        remark_zh: "Redis 缓存",
        remark_en: "Redis cache",
        use_encryption: true,
        use_compression: false,
        items: REDIS_ITEMS,
    },
];

pub fn find_template(id: &str) -> Option<&'static ProxyTemplate> {
    PROXY_TEMPLATES.iter().find(|t| t.id == id)
}

pub fn templates_in_category(cat: TemplateCategory) -> Vec<&'static ProxyTemplate> {
    PROXY_TEMPLATES
        .iter()
        .filter(|t| cat == TemplateCategory::All || t.category == cat)
        .collect()
}

pub fn build_proxy_from_single_template(
    tmpl: &ProxyTemplate,
    lang: ResolvedLanguage,
) -> ProxyConfig {
    let item = tmpl.items.first().copied().unwrap_or(ProxyTemplateItem {
        suffix: "proxy",
        proxy_type: ProxyType::Tcp,
        local_port: 8080,
        remote_port: None,
        note_zh: "",
        note_en: "",
        warn_zh: None,
        warn_en: None,
        default_enabled: true,
    });
    let mut cfg = ProxyConfig::new(tmpl.default_prefix, item.proxy_type, item.local_port);
    cfg.local_ip = tmpl.default_local_ip.to_string();
    cfg.remote_port = item.remote_port;
    cfg.custom_domains = if tmpl.default_domains.is_empty() {
        Vec::new()
    } else {
        vec![tmpl.default_domains.to_string()]
    };
    cfg.remark = tmpl.remark(lang).to_string();
    cfg.use_encryption = tmpl.use_encryption;
    cfg.use_compression = tmpl.use_compression;
    cfg
}

pub fn build_bundle_draft_items(
    tmpl: &ProxyTemplate,
    lang: ResolvedLanguage,
) -> Vec<BundleDraftItem> {
    tmpl.items
        .iter()
        .map(|item| {
            let (note, warn) = match lang {
                ResolvedLanguage::ZhCn => (item.note_zh, item.warn_zh),
                ResolvedLanguage::EnUs => (item.note_en, item.warn_en),
            };
            BundleDraftItem {
                enabled: item.default_enabled,
                suffix: item.suffix.to_string(),
                proxy_type: item.proxy_type,
                local_port: item.local_port,
                remote_port_text: item.remote_port.map(|p| p.to_string()).unwrap_or_default(),
                note: note.to_string(),
                warn: warn.map(str::to_string),
            }
        })
        .collect()
}

pub fn build_proxies_from_bundle(
    prefix: &str,
    local_ip: &str,
    items: &[BundleDraftItem],
    enabled: bool,
    use_encryption: bool,
    use_compression: bool,
    lang: ResolvedLanguage,
) -> Result<Vec<ProxyConfig>, String> {
    let prefix = prefix.trim();
    if prefix.is_empty() {
        return Err(match lang {
            ResolvedLanguage::ZhCn => "请填写名称前缀".to_string(),
            ResolvedLanguage::EnUs => "Please enter a name prefix".to_string(),
        });
    }
    let local_ip = if local_ip.trim().is_empty() {
        "127.0.0.1"
    } else {
        local_ip.trim()
    };

    let mut out = Vec::new();
    for item in items.iter().filter(|i| i.enabled) {
        let name = format!("{prefix}-{}", item.suffix);
        let remote_port = if item.remote_port_text.trim().is_empty() {
            None
        } else {
            let parsed = item
                .remote_port_text
                .trim()
                .parse::<u16>()
                .map_err(|_| match lang {
                    ResolvedLanguage::ZhCn => {
                        format!("「{name}」的远程端口无效：{}", item.remote_port_text.trim())
                    }
                    ResolvedLanguage::EnUs => {
                        format!(
                            "Invalid remote port for \"{name}\": {}",
                            item.remote_port_text.trim()
                        )
                    }
                })?;
            if parsed == 0 {
                return Err(match lang {
                    ResolvedLanguage::ZhCn => format!("「{name}」的远程端口必须在 1-65535 之间"),
                    ResolvedLanguage::EnUs => {
                        format!("Remote port for \"{name}\" must be 1-65535")
                    }
                });
            }
            Some(parsed)
        };
        let mut cfg = ProxyConfig::new(name, item.proxy_type, item.local_port);
        cfg.local_ip = local_ip.to_string();
        cfg.remote_port = remote_port;
        cfg.remark = item.note.clone();
        cfg.enabled = enabled;
        cfg.use_encryption = use_encryption;
        cfg.use_compression = use_compression;
        out.push(cfg);
    }

    if out.is_empty() {
        return Err(match lang {
            ResolvedLanguage::ZhCn => "请至少勾选一条端口规则".to_string(),
            ResolvedLanguage::EnUs => "Select at least one port rule".to_string(),
        });
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sunshine_bundle_has_official_ports_and_skips_webui_by_default() {
        let tmpl = find_template("sunshine").expect("sunshine template");
        assert!(tmpl.is_bundle);
        assert_eq!(tmpl.items.len(), 8);
        let webui = tmpl
            .items
            .iter()
            .find(|i| i.local_port == 47990)
            .expect("webui item");
        assert!(!webui.default_enabled);
        assert!(webui.warn_zh.is_some());
        let draft = build_bundle_draft_items(tmpl, ResolvedLanguage::ZhCn);
        assert_eq!(draft.iter().filter(|i| i.enabled).count(), 7);
    }

    #[test]
    fn single_templates_build_valid_proxies() {
        let mstsc = find_template("mstsc").expect("mstsc");
        let p = build_proxy_from_single_template(mstsc, ResolvedLanguage::ZhCn);
        assert_eq!(p.proxy_type, ProxyType::Tcp);
        assert_eq!(p.local_port, 3389);
        assert_eq!(p.remote_port, Some(3389));
        assert!(p.use_encryption);

        let http = find_template("http").expect("http");
        let hp = build_proxy_from_single_template(http, ResolvedLanguage::EnUs);
        assert_eq!(hp.proxy_type, ProxyType::Http);
        assert_eq!(hp.local_port, 8080);
        assert_eq!(hp.custom_domains, vec!["app.example.com".to_string()]);
    }

    #[test]
    fn bundle_builder_applies_prefix_ip_and_skips_unchecked() {
        let tmpl = find_template("sunshine").expect("sunshine");
        let items = build_bundle_draft_items(tmpl, ResolvedLanguage::ZhCn);
        let created = build_proxies_from_bundle(
            "gaming",
            "192.168.1.50",
            &items,
            true,
            false,
            false,
            ResolvedLanguage::ZhCn,
        )
        .expect("valid bundle");
        assert_eq!(created.len(), 7);
        assert_eq!(created[0].name, "gaming-https");
        assert_eq!(created[0].local_ip, "192.168.1.50");
        assert!(created.iter().all(|p| p.local_port != 47990));
    }

    #[test]
    fn bundle_builder_rejects_empty_prefix_invalid_port_and_empty_selection() {
        let tmpl = find_template("sunshine").expect("sunshine");
        let mut items = build_bundle_draft_items(tmpl, ResolvedLanguage::ZhCn);
        assert!(
            build_proxies_from_bundle(
                "   ",
                "127.0.0.1",
                &items,
                true,
                false,
                false,
                ResolvedLanguage::ZhCn
            )
            .is_err()
        );
        items[0].remote_port_text = "99999".to_string();
        assert!(
            build_proxies_from_bundle(
                "ss",
                "127.0.0.1",
                &items,
                true,
                false,
                false,
                ResolvedLanguage::ZhCn
            )
            .is_err()
        );
        for i in &mut items {
            i.enabled = false;
        }
        assert!(
            build_proxies_from_bundle(
                "ss",
                "127.0.0.1",
                &items,
                true,
                false,
                false,
                ResolvedLanguage::ZhCn
            )
            .is_err()
        );
    }
}
