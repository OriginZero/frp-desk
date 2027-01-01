use std::fmt::Write as _;

use crate::model::{AuthMethod, InstanceConfig, ProxyConfig, ProxyType, TransportProtocol};

/// Generate a standard `fatedier/frp` v0.6x+ compatible `frpc.toml`.
pub fn generate_frpc_toml(inst: &InstanceConfig) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# 由 FRPDesk 自动生成 — {}", inst.name);
    if !inst.user.trim().is_empty() {
        let _ = writeln!(out, "user = {}", quote(inst.user.trim()));
    }
    let _ = writeln!(out, "serverAddr = {}", quote(inst.server_addr.trim()));
    let _ = writeln!(out, "serverPort = {}", inst.server_port);

    if matches!(inst.auth_method, AuthMethod::Token) && !inst.auth_token.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(out, "[auth]");
        let _ = writeln!(out, "method = \"token\"");
        let _ = writeln!(out, "token = {}", quote(&inst.auth_token));
    }

    let _ = writeln!(out);
    let _ = writeln!(out, "[transport]");
    let _ = writeln!(
        out,
        "protocol = {}",
        quote(inst.transport.protocol.as_str())
    );
    let _ = writeln!(out, "tcpMux = {}", inst.transport.tcp_mux);
    let _ = writeln!(out, "tls.enable = {}", inst.transport.tls_enable);
    if inst.transport.heartbeat_interval > 0 {
        let _ = writeln!(
            out,
            "heartbeatInterval = {}",
            inst.transport.heartbeat_interval
        );
    }

    if inst.web_server.enabled {
        let _ = writeln!(out);
        let _ = writeln!(out, "[webServer]");
        let _ = writeln!(out, "addr = {}", quote(&inst.web_server.addr));
        let _ = writeln!(out, "port = {}", inst.web_server.port);
        if !inst.web_server.user.is_empty() {
            let _ = writeln!(out, "user = {}", quote(&inst.web_server.user));
        }
        if !inst.web_server.password.is_empty() {
            let _ = writeln!(out, "password = {}", quote(&inst.web_server.password));
        }
    }

    let _ = writeln!(out);
    let _ = writeln!(out, "[log]");
    let _ = writeln!(out, "level = {}", quote(&inst.log.level));
    let _ = writeln!(out, "maxDays = {}", inst.log.max_days);

    for p in inst.proxies.iter().filter(|p| p.enabled) {
        let _ = writeln!(out);
        let _ = writeln!(out, "[[proxies]]");
        let _ = writeln!(out, "name = {}", quote(p.name.trim()));
        let _ = writeln!(out, "type = {}", quote(p.proxy_type.as_str()));
        let _ = writeln!(out, "localIP = {}", quote(p.local_ip.trim()));
        let _ = writeln!(out, "localPort = {}", p.local_port);

        match p.proxy_type {
            ProxyType::Tcp | ProxyType::Udp => {
                if let Some(rp) = p.remote_port {
                    let _ = writeln!(out, "remotePort = {rp}");
                }
            }
            ProxyType::Http | ProxyType::Https => {
                if !p.custom_domains.is_empty() {
                    let domains: Vec<String> = p
                        .custom_domains
                        .iter()
                        .map(|d| d.trim())
                        .filter(|d| !d.is_empty())
                        .map(quote)
                        .collect();
                    if !domains.is_empty() {
                        let _ = writeln!(out, "customDomains = [{}]", domains.join(", "));
                    }
                }
                if !p.subdomain.trim().is_empty() {
                    let _ = writeln!(out, "subdomain = {}", quote(p.subdomain.trim()));
                }
            }
            ProxyType::Stcp | ProxyType::Xtcp | ProxyType::Sudp => {
                if !p.secret_key.is_empty() {
                    let _ = writeln!(out, "secretKey = {}", quote(&p.secret_key));
                }
            }
        }

        if p.use_encryption {
            let _ = writeln!(out, "transport.useEncryption = true");
        }
        if p.use_compression {
            let _ = writeln!(out, "transport.useCompression = true");
        }
    }

    out
}

/// Import an existing `frpc.toml` file into an `InstanceConfig`.
pub fn import_frpc_toml(
    name: impl Into<String>,
    content: &str,
    admin_port: u16,
) -> Result<InstanceConfig, String> {
    let value: toml::Value = toml::from_str(content).map_err(|e| format!("TOML 解析失败: {e}"))?;
    let table = value
        .as_table()
        .ok_or_else(|| "TOML 根节点必须是表结构".to_string())?;

    let server_addr = table
        .get("serverAddr")
        .and_then(|v| v.as_str())
        .unwrap_or("127.0.0.1")
        .to_string();
    let server_port = table
        .get("serverPort")
        .and_then(|v| v.as_integer())
        .and_then(|p| u16::try_from(p).ok())
        .unwrap_or(7000);

    let mut inst = InstanceConfig::new(name, server_addr, server_port, admin_port);

    if let Some(user) = table.get("user").and_then(|v| v.as_str()) {
        inst.user = user.to_string();
    }

    if let Some(auth) = table.get("auth").and_then(|v| v.as_table()) {
        let method = auth
            .get("method")
            .and_then(|v| v.as_str())
            .unwrap_or("token");
        inst.auth_method = if method.eq_ignore_ascii_case("none") {
            AuthMethod::None
        } else {
            AuthMethod::Token
        };
        if let Some(token) = auth.get("token").and_then(|v| v.as_str()) {
            inst.auth_token = token.to_string();
        }
    }

    if let Some(tr) = table.get("transport").and_then(|v| v.as_table()) {
        if let Some(proto) = tr.get("protocol").and_then(|v| v.as_str()) {
            inst.transport.protocol = TransportProtocol::from_lossy(proto);
        }
        if let Some(mux) = tr.get("tcpMux").and_then(|v| v.as_bool()) {
            inst.transport.tcp_mux = mux;
        }
        if let Some(tls) = tr.get("tls").and_then(|v| v.as_table())
            && let Some(enable) = tls.get("enable").and_then(|v| v.as_bool())
        {
            inst.transport.tls_enable = enable;
        }
        if let Some(hb) = tr.get("heartbeatInterval").and_then(|v| v.as_integer()) {
            inst.transport.heartbeat_interval = u32::try_from(hb.max(0)).unwrap_or(30);
        }
    }

    if let Some(ws) = table.get("webServer").and_then(|v| v.as_table()) {
        if let Some(addr) = ws.get("addr").and_then(|v| v.as_str()) {
            inst.web_server.addr = addr.to_string();
        }
        if let Some(port) = ws.get("port").and_then(|v| v.as_integer())
            && let Ok(p) = u16::try_from(port)
        {
            inst.web_server.port = p;
        }
        if let Some(user) = ws.get("user").and_then(|v| v.as_str()) {
            inst.web_server.user = user.to_string();
        }
        if let Some(pass) = ws.get("password").and_then(|v| v.as_str()) {
            inst.web_server.password = pass.to_string();
        }
    }

    if let Some(proxies) = table.get("proxies").and_then(|v| v.as_array()) {
        for item in proxies {
            let Some(pt) = item.as_table() else { continue };
            let pname = pt.get("name").and_then(|v| v.as_str()).unwrap_or("proxy");
            let ptype = pt
                .get("type")
                .and_then(|v| v.as_str())
                .map(ProxyType::from_lossy)
                .unwrap_or(ProxyType::Tcp);
            let local_port = pt
                .get("localPort")
                .and_then(|v| v.as_integer())
                .and_then(|p| u16::try_from(p).ok())
                .unwrap_or(80);
            let mut proxy = ProxyConfig::new(pname, ptype, local_port);
            if let Some(ip) = pt.get("localIP").and_then(|v| v.as_str()) {
                proxy.local_ip = ip.to_string();
            }
            if let Some(rp) = pt.get("remotePort").and_then(|v| v.as_integer()) {
                proxy.remote_port = u16::try_from(rp).ok();
            }
            if let Some(domains) = pt.get("customDomains").and_then(|v| v.as_array()) {
                proxy.custom_domains = domains
                    .iter()
                    .filter_map(|d| d.as_str().map(str::to_string))
                    .collect();
            }
            if let Some(sub) = pt.get("subdomain").and_then(|v| v.as_str()) {
                proxy.subdomain = sub.to_string();
            }
            if let Some(sk) = pt.get("secretKey").and_then(|v| v.as_str()) {
                proxy.secret_key = sk.to_string();
            }
            if let Some(tr) = pt.get("transport").and_then(|v| v.as_table()) {
                proxy.use_encryption = tr
                    .get("useEncryption")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                proxy.use_compression = tr
                    .get("useCompression")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
            }
            inst.proxies.push(proxy);
        }
    }

    Ok(inst)
}

fn quote(s: &str) -> String {
    let escaped = s.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_frpc_toml() {
        let mut inst = InstanceConfig::new("测试节点", "frps.test.local", 7000, 7410);
        inst.auth_token = "s3cr3t".to_string();
        inst.transport.protocol = TransportProtocol::Quic;
        let mut p = ProxyConfig::new("ssh", ProxyType::Tcp, 22);
        p.remote_port = Some(6022);
        p.use_compression = true;
        inst.proxies.push(p);

        let text = generate_frpc_toml(&inst);
        let parsed = import_frpc_toml("导入", &text, 7420).expect("parse should succeed");
        assert_eq!(parsed.server_addr, "frps.test.local");
        assert_eq!(parsed.server_port, 7000);
        assert_eq!(parsed.auth_token, "s3cr3t");
        assert_eq!(parsed.transport.protocol, TransportProtocol::Quic);
        assert_eq!(parsed.proxies.len(), 1);
        assert_eq!(parsed.proxies[0].name, "ssh");
        assert_eq!(parsed.proxies[0].remote_port, Some(6022));
        assert!(parsed.proxies[0].use_compression);
    }
}
