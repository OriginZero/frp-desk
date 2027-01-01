//! Configuration validation, restart-vs-reload detection, and auto-reconnect backoff policy.

use crate::model::{InstanceConfig, ProxyConfig, ResolvedLanguage};

pub const MAX_RECONNECT_ATTEMPTS: u32 = 5;

/// Exponential backoff delay (seconds) for retry `attempt` (1-indexed), capped at 30s.
pub fn reconnect_delay_secs(attempt: u32) -> u64 {
    match attempt {
        0 | 1 => 3,
        2 => 6,
        3 => 12,
        4 => 24,
        _ => 30,
    }
}

/// Structured validation errors so the UI can present clear localized messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationError {
    InstanceNameEmpty,
    ServerAddrInvalid,
    ServerPortInvalid,
    AdminAddrEmpty,
    AdminPortInvalid,
    AdminPortConflict(u16),
    HeartbeatInvalid,
    LogDaysInvalid,
    ProxyNameEmpty,
    ProxyNameDuplicate(String),
    LocalIpEmpty,
    LocalPortInvalid,
    RemotePortInvalid,
    RemotePortConflict(u16),
    HttpDomainOrSubdomainRequired,
}

impl ValidationError {
    pub fn message(&self, lang: ResolvedLanguage) -> String {
        match (self, lang) {
            (Self::InstanceNameEmpty, ResolvedLanguage::ZhCn) => "实例名称不能为空".to_string(),
            (Self::InstanceNameEmpty, ResolvedLanguage::EnUs) => {
                "Instance name cannot be empty".to_string()
            }
            (Self::ServerAddrInvalid, ResolvedLanguage::ZhCn) => {
                "服务器地址不能为空且不能包含空格".to_string()
            }
            (Self::ServerAddrInvalid, ResolvedLanguage::EnUs) => {
                "Server address must be non-empty without spaces".to_string()
            }
            (Self::ServerPortInvalid, ResolvedLanguage::ZhCn) => {
                "服务端口必须是 1–65535 之间的整数".to_string()
            }
            (Self::ServerPortInvalid, ResolvedLanguage::EnUs) => {
                "Server port must be an integer between 1 and 65535".to_string()
            }
            (Self::AdminAddrEmpty, ResolvedLanguage::ZhCn) => "管理监听地址不能为空".to_string(),
            (Self::AdminAddrEmpty, ResolvedLanguage::EnUs) => {
                "Admin listen address cannot be empty".to_string()
            }
            (Self::AdminPortInvalid, ResolvedLanguage::ZhCn) => {
                "管理端口必须是 1–65535 之间的整数".to_string()
            }
            (Self::AdminPortInvalid, ResolvedLanguage::EnUs) => {
                "Admin port must be an integer between 1 and 65535".to_string()
            }
            (Self::AdminPortConflict(p), ResolvedLanguage::ZhCn) => {
                format!("管理端口 {p} 已被其他实例占用")
            }
            (Self::AdminPortConflict(p), ResolvedLanguage::EnUs) => {
                format!("Admin port {p} is already used by another instance")
            }
            (Self::HeartbeatInvalid, ResolvedLanguage::ZhCn) => {
                "心跳间隔必须是非负整数".to_string()
            }
            (Self::HeartbeatInvalid, ResolvedLanguage::EnUs) => {
                "Heartbeat interval must be a non-negative integer".to_string()
            }
            (Self::LogDaysInvalid, ResolvedLanguage::ZhCn) => {
                "日志保留天数必须是非负整数".to_string()
            }
            (Self::LogDaysInvalid, ResolvedLanguage::EnUs) => {
                "Log retention days must be a non-negative integer".to_string()
            }
            (Self::ProxyNameEmpty, ResolvedLanguage::ZhCn) => "隧道名称不能为空".to_string(),
            (Self::ProxyNameEmpty, ResolvedLanguage::EnUs) => {
                "Proxy name cannot be empty".to_string()
            }
            (Self::ProxyNameDuplicate(n), ResolvedLanguage::ZhCn) => {
                format!("同一实例下已存在名为「{n}」的隧道")
            }
            (Self::ProxyNameDuplicate(n), ResolvedLanguage::EnUs) => {
                format!("A proxy named \"{n}\" already exists in this instance")
            }
            (Self::LocalIpEmpty, ResolvedLanguage::ZhCn) => "本地 IP 不能为空".to_string(),
            (Self::LocalIpEmpty, ResolvedLanguage::EnUs) => "Local IP cannot be empty".to_string(),
            (Self::LocalPortInvalid, ResolvedLanguage::ZhCn) => {
                "本地端口必须是 1–65535 之间的整数".to_string()
            }
            (Self::LocalPortInvalid, ResolvedLanguage::EnUs) => {
                "Local port must be an integer between 1 and 65535".to_string()
            }
            (Self::RemotePortInvalid, ResolvedLanguage::ZhCn) => {
                "远程端口必须是 1–65535 之间的整数（或留空自动分配）".to_string()
            }
            (Self::RemotePortInvalid, ResolvedLanguage::EnUs) => {
                "Remote port must be 1–65535 (or blank for auto)".to_string()
            }
            (Self::RemotePortConflict(p), ResolvedLanguage::ZhCn) => {
                format!("远程端口 {p} 与同类型其他已启用隧道冲突")
            }
            (Self::RemotePortConflict(p), ResolvedLanguage::EnUs) => {
                format!("Remote port {p} conflicts with another enabled proxy of the same type")
            }
            (Self::HttpDomainOrSubdomainRequired, ResolvedLanguage::ZhCn) => {
                "HTTP / HTTPS 隧道至少需要填写自定义域名或子域名之一".to_string()
            }
            (Self::HttpDomainOrSubdomainRequired, ResolvedLanguage::EnUs) => {
                "HTTP / HTTPS proxies require a custom domain or subdomain".to_string()
            }
        }
    }
}

fn parse_valid_port(text: &str) -> Option<u16> {
    let trimmed = text.trim();
    let p = trimmed.parse::<u16>().ok()?;
    (p >= 1).then_some(p)
}

/// Validate an instance editor draft before saving.
pub fn validate_instance(
    draft: &InstanceConfig,
    all_instances: &[InstanceConfig],
    port_text: &str,
    admin_port_text: &str,
    hb_text: &str,
    max_days_text: &str,
) -> Result<(), ValidationError> {
    if draft.name.trim().is_empty() {
        return Err(ValidationError::InstanceNameEmpty);
    }
    let addr = draft.server_addr.trim();
    if addr.is_empty() || addr.chars().any(char::is_whitespace) {
        return Err(ValidationError::ServerAddrInvalid);
    }
    if parse_valid_port(port_text).is_none() {
        return Err(ValidationError::ServerPortInvalid);
    }
    if hb_text.trim().parse::<u32>().is_err() {
        return Err(ValidationError::HeartbeatInvalid);
    }
    if max_days_text.trim().parse::<u32>().is_err() {
        return Err(ValidationError::LogDaysInvalid);
    }
    if draft.web_server.enabled {
        if draft.web_server.addr.trim().is_empty() {
            return Err(ValidationError::AdminAddrEmpty);
        }
        let Some(admin_port) = parse_valid_port(admin_port_text) else {
            return Err(ValidationError::AdminPortInvalid);
        };
        let conflict = all_instances
            .iter()
            .any(|i| i.id != draft.id && i.web_server.enabled && i.web_server.port == admin_port);
        if conflict {
            return Err(ValidationError::AdminPortConflict(admin_port));
        }
    }
    Ok(())
}

/// Validate a proxy editor draft before saving.
pub fn validate_proxy(
    draft: &ProxyConfig,
    siblings: &[ProxyConfig],
    local_port_text: &str,
    remote_port_text: &str,
    domains_text: &str,
) -> Result<(), ValidationError> {
    let name = draft.name.trim();
    if name.is_empty() {
        return Err(ValidationError::ProxyNameEmpty);
    }
    if siblings
        .iter()
        .any(|p| p.id != draft.id && p.name.trim().eq_ignore_ascii_case(name))
    {
        return Err(ValidationError::ProxyNameDuplicate(name.to_string()));
    }
    if draft.local_ip.trim().is_empty() {
        return Err(ValidationError::LocalIpEmpty);
    }
    if parse_valid_port(local_port_text).is_none() {
        return Err(ValidationError::LocalPortInvalid);
    }
    if draft.proxy_type.uses_remote_port() {
        let rt = remote_port_text.trim();
        if !rt.is_empty() {
            let Some(rp) = parse_valid_port(rt) else {
                return Err(ValidationError::RemotePortInvalid);
            };
            if draft.enabled
                && siblings.iter().any(|p| {
                    p.id != draft.id
                        && p.enabled
                        && p.proxy_type == draft.proxy_type
                        && p.remote_port == Some(rp)
                })
            {
                return Err(ValidationError::RemotePortConflict(rp));
            }
        }
    }
    if draft.proxy_type.uses_domains() {
        let has_domain = domains_text.split(',').any(|d| !d.trim().is_empty());
        let has_subdomain = !draft.subdomain.trim().is_empty();
        if !has_domain && !has_subdomain {
            return Err(ValidationError::HttpDomainOrSubdomainRequired);
        }
    }
    Ok(())
}

/// Return `true` if changing from `old` to `new` modifies top-level `frpc` settings
/// that require restarting the subprocess (hot reload only updates `proxies` / `visitors`).
pub fn requires_restart(old: &InstanceConfig, new: &InstanceConfig) -> bool {
    old.server_addr.trim() != new.server_addr.trim()
        || old.server_port != new.server_port
        || old.auth_method != new.auth_method
        || old.auth_token != new.auth_token
        || old.user.trim() != new.user.trim()
        || old.transport != new.transport
        || old.web_server != new.web_server
        || old.log != new.log
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ProxyType, TransportProtocol};

    #[test]
    fn reconnect_backoff_grows_and_caps_at_30s() {
        assert_eq!(reconnect_delay_secs(0), 3);
        assert_eq!(reconnect_delay_secs(1), 3);
        assert_eq!(reconnect_delay_secs(2), 6);
        assert_eq!(reconnect_delay_secs(3), 12);
        assert_eq!(reconnect_delay_secs(4), 24);
        assert_eq!(reconnect_delay_secs(5), 30);
        assert_eq!(reconnect_delay_secs(99), 30);
    }

    #[test]
    fn validates_instance_fields_and_admin_port_conflicts() {
        let inst1 = InstanceConfig::new("Node A", "frp.example.com", 7000, 7400);
        let mut inst2 = InstanceConfig::new("Node B", "frp2.example.com", 7000, 7401);
        let all = vec![inst1.clone(), inst2.clone()];

        assert!(validate_instance(&inst1, &all, "7000", "7400", "30", "3").is_ok());

        let mut bad = inst1.clone();
        bad.name = "   ".to_string();
        assert_eq!(
            validate_instance(&bad, &all, "7000", "7400", "30", "3"),
            Err(ValidationError::InstanceNameEmpty)
        );

        bad = inst1.clone();
        bad.server_addr = "bad host".to_string();
        assert_eq!(
            validate_instance(&bad, &all, "7000", "7400", "30", "3"),
            Err(ValidationError::ServerAddrInvalid)
        );

        assert_eq!(
            validate_instance(&inst1, &all, "0", "7400", "30", "3"),
            Err(ValidationError::ServerPortInvalid)
        );
        assert_eq!(
            validate_instance(&inst1, &all, "7000", "abc", "30", "3"),
            Err(ValidationError::AdminPortInvalid)
        );
        assert_eq!(
            validate_instance(&inst1, &all, "7000", "7401", "30", "3"),
            Err(ValidationError::AdminPortConflict(7401))
        );
        assert_eq!(
            validate_instance(&inst1, &all, "7000", "7400", "-1", "3"),
            Err(ValidationError::HeartbeatInvalid)
        );
        assert_eq!(
            validate_instance(&inst1, &all, "7000", "7400", "30", "x"),
            Err(ValidationError::LogDaysInvalid)
        );

        // Disabled web server skips admin port conflict check.
        inst2.web_server.enabled = false;
        assert!(validate_instance(&inst2, &all, "7000", "7400", "30", "3").is_ok());
    }

    #[test]
    fn validates_proxy_rules_and_conflicts() {
        let mut ssh = ProxyConfig::new("ssh-home", ProxyType::Tcp, 22);
        ssh.remote_port = Some(6022);
        let siblings = vec![ssh.clone()];

        let draft = ProxyConfig::new("web-ssh", ProxyType::Tcp, 2222);
        assert!(validate_proxy(&draft, &siblings, "2222", "6023", "").is_ok());
        assert_eq!(
            validate_proxy(&draft, &siblings, "2222", "6022", ""),
            Err(ValidationError::RemotePortConflict(6022))
        );

        // Different protocol (UDP) can reuse the same remote port.
        let udp = ProxyConfig::new("dns", ProxyType::Udp, 53);
        assert!(validate_proxy(&udp, &siblings, "53", "6022", "").is_ok());

        // Duplicate name in same instance is rejected case-insensitively.
        let dup = ProxyConfig::new("SSH-HOME", ProxyType::Tcp, 22);
        assert_eq!(
            validate_proxy(&dup, &siblings, "22", "6025", ""),
            Err(ValidationError::ProxyNameDuplicate("SSH-HOME".to_string()))
        );

        // Invalid local/remote ports.
        assert_eq!(
            validate_proxy(&draft, &siblings, "0", "6023", ""),
            Err(ValidationError::LocalPortInvalid)
        );
        assert_eq!(
            validate_proxy(&draft, &siblings, "2222", "70000", ""),
            Err(ValidationError::RemotePortInvalid)
        );

        // HTTP requires domain or subdomain.
        let mut http = ProxyConfig::new("site", ProxyType::Http, 8080);
        assert_eq!(
            validate_proxy(&http, &siblings, "8080", "", ""),
            Err(ValidationError::HttpDomainOrSubdomainRequired)
        );
        assert!(validate_proxy(&http, &siblings, "8080", "", "app.example.com").is_ok());
        http.subdomain = "app".to_string();
        assert!(validate_proxy(&http, &siblings, "8080", "", "").is_ok());
    }

    #[test]
    fn detects_when_restart_is_required() {
        let base = InstanceConfig::new("Node", "frp.example.com", 7000, 7400);

        let mut meta_only = base.clone();
        meta_only.name = "Renamed".to_string();
        meta_only.remark = "note".to_string();
        meta_only.auto_start = true;
        meta_only.auto_reconnect = false;
        assert!(!requires_restart(&base, &meta_only));

        let mut proxy_only = base.clone();
        proxy_only
            .proxies
            .push(ProxyConfig::new("ssh", ProxyType::Tcp, 22));
        assert!(!requires_restart(&base, &proxy_only));

        let mut server_changed = base.clone();
        server_changed.server_addr = "frp2.example.com".to_string();
        assert!(requires_restart(&base, &server_changed));

        let mut token_changed = base.clone();
        token_changed.auth_token = "new_token".to_string();
        assert!(requires_restart(&base, &token_changed));

        let mut proto_changed = base.clone();
        proto_changed.transport.protocol = TransportProtocol::Quic;
        assert!(requires_restart(&base, &proto_changed));
    }
}
