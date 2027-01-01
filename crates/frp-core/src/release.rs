//! `fatedier/frp` GitHub Release discovery, multi-route CDN download, SHA-256 verification,
//! extraction, and local version management.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use flate2::read::GzDecoder;
use serde::Deserialize;
use tar::Archive;
use ureq::config::Config;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use zip::ZipArchive;

use crate::model::{DownloadRoute, GhProxyPreset};
use crate::storage::ConfigStore;

pub const FRP_RELEASES_API: &str = "https://api.github.com/repos/fatedier/frp/releases?per_page=15";
pub const FRP_CHECKSUMS_FILE: &str = "frp_sha256_checksums.txt";

#[derive(Debug, Clone)]
pub struct DownloadOptions {
    pub route: DownloadRoute,
    pub proxy: GhProxyPreset,
    pub custom_proxy_url: String,
}

impl Default for DownloadOptions {
    fn default() -> Self {
        Self {
            route: DownloadRoute::Auto,
            proxy: GhProxyPreset::GhProxyCom,
            custom_proxy_url: String::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct DownloadCandidate {
    /// Short label displayed in logs/toasts (e.g. `GitHub 直连`, `gh-proxy.com`).
    pub source_label: String,
    pub url: String,
}

#[derive(Debug, Clone)]
pub struct FrpRelease {
    /// Tag name as published by GitHub (e.g. `v0.62.0`).
    pub tag_name: String,
    /// Display version without leading `v` (e.g. `0.62.0`).
    pub version: String,
    pub published_at: String,
    pub prerelease: bool,
    pub asset_name: String,
    pub download_url: String,
    pub checksum_url: String,
    pub asset_size: u64,
}

#[derive(Debug, Clone)]
pub struct InstallOutcome {
    pub path: PathBuf,
    pub source_label: String,
    pub sha256_verified: bool,
}

#[derive(Debug, Clone)]
pub struct InstalledFrpc {
    pub version: String,
    pub path: PathBuf,
    pub size_bytes: u64,
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    published_at: String,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

/// Normalize a GitHub release tag (strip leading `v` / `V`).
pub fn normalize_version(tag: &str) -> String {
    let trimmed = tag.trim();
    trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed)
        .to_string()
}

/// Normalize a custom proxy URL prefix (returns `None` when empty or invalid).
pub fn normalize_proxy_prefix(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let with_scheme = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };
    let normalized = if with_scheme.ends_with('/') {
        with_scheme
    } else {
        format!("{with_scheme}/")
    };
    Some(normalized)
}

/// Build an ordered, deduplicated list of candidate URLs according to the user's download route
/// and acceleration proxy settings.
pub fn build_candidate_urls(target_url: &str, opts: &DownloadOptions) -> Vec<DownloadCandidate> {
    let mut out = Vec::new();
    let push_unique = |list: &mut Vec<DownloadCandidate>, label: String, url: String| {
        if !list.iter().any(|c| c.url == url) {
            list.push(DownloadCandidate {
                source_label: label,
                url,
            });
        }
    };

    let push_direct = |list: &mut Vec<DownloadCandidate>| {
        push_unique(list, "GitHub 直连".to_string(), target_url.to_string());
    };

    let push_proxies = |list: &mut Vec<DownloadCandidate>| {
        match opts.proxy {
            GhProxyPreset::Custom => {
                if let Some(prefix) = normalize_proxy_prefix(&opts.custom_proxy_url) {
                    let label = prefix
                        .trim_start_matches("https://")
                        .trim_start_matches("http://")
                        .trim_end_matches('/')
                        .to_string();
                    push_unique(list, label, format!("{prefix}{target_url}"));
                }
            }
            preset => {
                if let Some(prefix) = preset.prefix() {
                    push_unique(
                        list,
                        preset.label().to_string(),
                        format!("{prefix}{target_url}"),
                    );
                }
            }
        }
        for preset in GhProxyPreset::BUILTIN {
            if let Some(prefix) = preset.prefix() {
                push_unique(
                    list,
                    preset.label().to_string(),
                    format!("{prefix}{target_url}"),
                );
            }
        }
    };

    match opts.route {
        DownloadRoute::Auto => {
            push_direct(&mut out);
            push_proxies(&mut out);
        }
        DownloadRoute::Github => {
            push_direct(&mut out);
        }
        DownloadRoute::Proxy => {
            push_proxies(&mut out);
        }
    }

    out
}

/// Return `(os, arch, ext)` matching `fatedier/frp` GitHub Release asset naming.
pub fn current_platform_target() -> Option<(&'static str, &'static str, &'static str)> {
    let os = match std::env::consts::OS {
        "windows" => "windows",
        "macos" => "darwin",
        "linux" => "linux",
        _ => return None,
    };
    let arch = match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        _ => return None,
    };
    let ext = if os == "windows" { "zip" } else { "tar.gz" };
    Some((os, arch, ext))
}

/// Expected asset filename for a given version and platform tuple.
pub fn expected_asset_name(version: &str, os: &str, arch: &str, ext: &str) -> String {
    let ver = normalize_version(version);
    format!("frp_{ver}_{os}_{arch}.{ext}")
}

/// Check if an archive entry path refers to the `frpc` / `frpc.exe` binary without traversal.
pub fn is_frpc_binary_entry(entry_path: &Path) -> bool {
    let file_name = entry_path.file_name().and_then(|n| n.to_str());
    matches!(file_name, Some("frpc") | Some("frpc.exe"))
        && !entry_path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
}

/// Parse an expected SHA-256 hex digest for `asset_name` from `frp_sha256_checksums.txt`.
pub fn parse_sha256_checksum(content: &str, asset_name: &str) -> Option<String> {
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(hash) = parts.next() else { continue };
        let Some(name) = parts.next() else { continue };
        let clean_name = name.trim_start_matches('*');
        if clean_name == asset_name
            && hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

pub(crate) fn build_agent(
    connect_secs: u64,
    recv_resp_secs: u64,
    per_read_secs: u64,
) -> ureq::Agent {
    // Keep `ring` to avoid requiring CMake/NASM (aws-lc-rs) for cross-platform builds.
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let tls = TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .root_certs(RootCerts::WebPki)
        .unversioned_rustls_crypto_provider(provider)
        .build();
    let cfg = Config::builder()
        .tls_config(tls)
        .timeout_connect(Some(Duration::from_secs(connect_secs)))
        .timeout_recv_response(Some(Duration::from_secs(recv_resp_secs)))
        .timeout_per_read(Some(Duration::from_secs(per_read_secs)))
        .build();
    cfg.new_agent()
}

/// Detect TLS `close_notify`-omission or abrupt peer close at EOF.
pub(crate) fn is_eof_close_error(err: &io::Error) -> bool {
    if err.kind() == io::ErrorKind::UnexpectedEof {
        return true;
    }
    let msg = err.to_string().to_ascii_lowercase();
    msg.contains("close_notify")
        || msg.contains("unexpected eof")
        || msg.contains("peer disconnected")
}

/// Fetch recent `fatedier/frp` releases using the default download options.
pub fn fetch_releases() -> Result<Vec<FrpRelease>, String> {
    fetch_releases_with(&DownloadOptions::default())
}

/// Fetch recent `fatedier/frp` releases compatible with the current desktop OS & architecture,
/// trying routes and acceleration proxies according to `opts`.
pub fn fetch_releases_with(opts: &DownloadOptions) -> Result<Vec<FrpRelease>, String> {
    let (os, arch, ext) =
        current_platform_target().ok_or_else(|| "当前平台暂不支持自动下载 frpc".to_string())?;
    let agent = build_agent(5, 12, 15);
    let candidates = build_candidate_urls(FRP_RELEASES_API, opts);
    let mut errors = Vec::new();

    for cand in candidates {
        let attempt = agent
            .get(&cand.url)
            .header("User-Agent", "FRPDesk/0.1")
            .header("Accept", "application/vnd.github+json")
            .call();

        let mut resp = match attempt {
            Ok(r) => r,
            Err(e) => {
                errors.push(format!("{}: {e}", cand.source_label));
                continue;
            }
        };

        let body = match resp.body_mut().read_to_string() {
            Ok(s) => s,
            Err(e) => {
                errors.push(format!("{}: {e}", cand.source_label));
                continue;
            }
        };

        let raw: Vec<GhRelease> = match serde_json::from_str(&body) {
            Ok(list) => list,
            Err(e) => {
                errors.push(format!("{}: 解析 JSON 失败 ({e})", cand.source_label));
                continue;
            }
        };

        let mut out = Vec::new();
        for rel in raw {
            if rel.draft {
                continue;
            }
            let ver = normalize_version(&rel.tag_name);
            let want = expected_asset_name(&ver, os, arch, ext);
            let checksum_url = rel
                .assets
                .iter()
                .find(|a| a.name == FRP_CHECKSUMS_FILE)
                .map(|a| a.browser_download_url.clone())
                .unwrap_or_else(|| {
                    format!(
                        "https://github.com/fatedier/frp/releases/download/{}/{FRP_CHECKSUMS_FILE}",
                        rel.tag_name
                    )
                });
            if let Some(asset) = rel.assets.into_iter().find(|a| a.name == want) {
                let date = rel.published_at.split('T').next().unwrap_or("").to_string();
                out.push(FrpRelease {
                    tag_name: rel.tag_name,
                    version: ver,
                    published_at: date,
                    prerelease: rel.prerelease,
                    asset_name: asset.name,
                    download_url: asset.browser_download_url,
                    checksum_url,
                    asset_size: asset.size,
                });
            }
        }
        return Ok(out);
    }

    Err(format!(
        "获取 frp 版本列表失败（已尝试 {} 条线路）：{}",
        errors.len(),
        errors.join("；")
    ))
}

/// List all locally managed `frpc` versions stored under `<config_dir>/bin/`.
pub fn list_installed(store: &ConfigStore) -> Vec<InstalledFrpc> {
    let mut list = Vec::new();
    let Ok(entries) = fs::read_dir(store.bins_dir()) else {
        return list;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(version) = path
            .file_name()
            .and_then(|s| s.to_str())
            .map(str::to_string)
        else {
            continue;
        };
        let bin = store.managed_binary_path(&version);
        if bin.is_file() {
            let size_bytes = fs::metadata(&bin).map(|m| m.len()).unwrap_or(0);
            list.push(InstalledFrpc {
                version,
                path: bin,
                size_bytes,
            });
        }
    }
    list.sort_by(|a, b| b.version.cmp(&a.version));
    list
}

/// Delete a locally managed `frpc` version directory.
pub fn remove_version(store: &ConfigStore, version: &str) -> Result<(), String> {
    let ver_dir = store.version_dir(version);
    if ver_dir.exists() {
        fs::remove_dir_all(&ver_dir).map_err(|e| format!("删除版本 {version} 失败: {e}"))?;
    }
    Ok(())
}

/// Download and install using the default options.
pub fn download_and_install(
    store: &ConfigStore,
    release: &FrpRelease,
    on_progress: impl FnMut(u64, u64),
) -> Result<PathBuf, String> {
    download_and_install_with(store, release, &DownloadOptions::default(), on_progress)
        .map(|o| o.path)
}

/// Download, verify SHA-256 against `frp_sha256_checksums.txt`, and extract `frpc`
/// into `<config_dir>/bin/<version>/`, automatically falling back across routes/CDN proxies.
pub fn download_and_install_with(
    store: &ConfigStore,
    release: &FrpRelease,
    opts: &DownloadOptions,
    mut on_progress: impl FnMut(u64, u64),
) -> Result<InstallOutcome, String> {
    store.ensure_dirs();
    let bins_dir = store.bins_dir();
    let tmp_archive = bins_dir.join(format!(".download-{}", release.asset_name));
    let dest_dir = store.version_dir(&release.version);
    let dest_bin = store.managed_binary_path(&release.version);

    let agent = build_agent(6, 20, 30);
    let candidates = build_candidate_urls(&release.download_url, opts);
    let expected_sha256 = fetch_expected_sha256(release, opts);

    let mut errors = Vec::new();
    let mut used_source = None;
    let mut sha256_verified = false;

    for cand in candidates {
        let mut resp = match agent
            .get(&cand.url)
            .header("User-Agent", "FRPDesk/0.1")
            .header("Accept-Encoding", "identity")
            .call()
        {
            Ok(r) => r,
            Err(e) => {
                errors.push(format!("{}: {e}", cand.source_label));
                continue;
            }
        };

        let content_length = resp
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok());
        let has_content_encoding = resp
            .headers()
            .get("content-encoding")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|s| !s.trim().is_empty() && !s.eq_ignore_ascii_case("identity"));
        let exact_raw_len = if has_content_encoding {
            None
        } else {
            content_length
        };
        let total = exact_raw_len.unwrap_or(release.asset_size);

        let mut reader = resp.body_mut().as_reader();
        let mut file = match File::create(&tmp_archive) {
            Ok(f) => f,
            Err(e) => return Err(format!("创建临时文件失败: {e}")),
        };
        let mut hasher = Sha256::new();
        let mut buf = [0u8; 32 * 1024];
        let mut downloaded = 0u64;
        let mut last_reported = 0u64;
        let mut stream_err = None;

        loop {
            // Stop once exact Content-Length bytes are received so a trailing read cannot
            // hit `UnexpectedEof` when a CDN/origin closes TLS without `close_notify`.
            if exact_raw_len.is_some_and(|len| len > 0 && downloaded >= len) {
                break;
            }
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if let Err(e) = file.write_all(&buf[..n]) {
                        let _ = fs::remove_file(&tmp_archive);
                        return Err(format!("写入临时文件失败: {e}"));
                    }
                    hasher.update(&buf[..n]);
                    downloaded += n as u64;
                    if downloaded - last_reported >= 64 * 1024 || downloaded == total {
                        on_progress(downloaded, total);
                        last_reported = downloaded;
                    }
                }
                Err(e) => {
                    let reached_len = exact_raw_len.is_some_and(|len| len > 0 && downloaded >= len)
                        || (release.asset_size > 0 && downloaded == release.asset_size);
                    // Some proxies/CDNs close TLS right after the final byte without sending
                    // `close_notify`. Treat that as clean EOF when length matches or SHA-256
                    // verification will validate the full payload below.
                    if is_eof_close_error(&e)
                        && downloaded > 0
                        && (reached_len || expected_sha256.is_some())
                    {
                        break;
                    }
                    stream_err = Some(e.to_string());
                    break;
                }
            }
        }
        if let Err(e) = file.flush() {
            let _ = fs::remove_file(&tmp_archive);
            return Err(format!("刷新临时文件失败: {e}"));
        }
        drop(file);

        if let Some(e) = stream_err {
            let _ = fs::remove_file(&tmp_archive);
            errors.push(format!("{}: 读取下载流失败 ({e})", cand.source_label));
            continue;
        }

        if downloaded == 0 {
            let _ = fs::remove_file(&tmp_archive);
            errors.push(format!("{}: 返回内容为空", cand.source_label));
            continue;
        }

        if let Some(ref want_hex) = expected_sha256 {
            let got_hex = hasher.finalize_hex();
            if &got_hex != want_hex {
                let _ = fs::remove_file(&tmp_archive);
                errors.push(format!(
                    "{}: SHA-256 校验不匹配（期望 {}…，实际 {}…）",
                    cand.source_label,
                    &want_hex[..12],
                    &got_hex[..12]
                ));
                continue;
            }
            sha256_verified = true;
        }

        on_progress(downloaded, total.max(downloaded));
        used_source = Some(cand.source_label);
        break;
    }

    let Some(source_label) = used_source else {
        let _ = fs::remove_file(&tmp_archive);
        return Err(format!(
            "下载 {} 失败（已尝试 {} 条线路）：{}",
            release.asset_name,
            errors.len(),
            errors.join("；")
        ));
    };

    fs::create_dir_all(&dest_dir).map_err(|e| format!("创建版本目录失败: {e}"))?;

    let extract_res = if release.asset_name.ends_with(".zip") {
        extract_frpc_from_zip(&tmp_archive, &dest_bin)
    } else if release.asset_name.ends_with(".tar.gz") {
        extract_frpc_from_tar_gz(&tmp_archive, &dest_bin)
    } else {
        Err(format!("不支持的压缩包格式: {}", release.asset_name))
    };

    let _ = fs::remove_file(&tmp_archive);
    extract_res?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&dest_bin)
            .map_err(|e| format!("读取文件权限失败: {e}"))?
            .permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&dest_bin, perms).map_err(|e| format!("设置执行权限失败: {e}"))?;
    }

    Ok(InstallOutcome {
        path: dest_bin,
        source_label,
        sha256_verified,
    })
}

fn fetch_expected_sha256(release: &FrpRelease, opts: &DownloadOptions) -> Option<String> {
    if release.checksum_url.is_empty() {
        return None;
    }
    let chk_agent = build_agent(5, 10, 10);
    for cand in build_candidate_urls(&release.checksum_url, opts) {
        let Ok(mut resp) = chk_agent
            .get(&cand.url)
            .header("User-Agent", "FRPDesk/0.1")
            .call()
        else {
            continue;
        };
        if let Ok(text) = resp.body_mut().read_to_string()
            && let Some(hash) = parse_sha256_checksum(&text, &release.asset_name)
        {
            return Some(hash);
        }
    }
    None
}

fn extract_frpc_from_tar_gz(archive_path: &Path, dest_bin: &Path) -> Result<(), String> {
    let file = File::open(archive_path).map_err(|e| format!("打开 tar.gz 失败: {e}"))?;
    let gz = GzDecoder::new(file);
    let mut archive = Archive::new(gz);
    let entries = archive
        .entries()
        .map_err(|e| format!("读取 tar 条目失败: {e}"))?;

    for entry in entries {
        let mut entry = entry.map_err(|e| format!("解析 tar 条目失败: {e}"))?;
        let path = entry.path().map_err(|e| format!("读取条目路径失败: {e}"))?;
        if is_frpc_binary_entry(&path) {
            let mut out = File::create(dest_bin).map_err(|e| format!("创建 frpc 文件失败: {e}"))?;
            io::copy(&mut entry, &mut out).map_err(|e| format!("解压 frpc 失败: {e}"))?;
            return Ok(());
        }
    }
    Err("压缩包内未找到 frpc 可执行文件".to_string())
}

fn extract_frpc_from_zip(archive_path: &Path, dest_bin: &Path) -> Result<(), String> {
    let file = File::open(archive_path).map_err(|e| format!("打开 zip 失败: {e}"))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("解析 zip 失败: {e}"))?;

    for idx in 0..archive.len() {
        let mut entry = archive
            .by_index(idx)
            .map_err(|e| format!("读取 zip 条目失败: {e}"))?;
        let Some(path) = entry.enclosed_name() else {
            continue;
        };
        if is_frpc_binary_entry(&path) {
            let mut out = File::create(dest_bin).map_err(|e| format!("创建 frpc.exe 失败: {e}"))?;
            io::copy(&mut entry, &mut out).map_err(|e| format!("解压 frpc.exe 失败: {e}"))?;
            return Ok(());
        }
    }
    Err("zip 压缩包内未找到 frpc.exe".to_string())
}

/// Minimal zero-dependency FIPS 180-4 SHA-256 hasher for verifying release archives.
pub(crate) struct Sha256 {
    state: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_len: u64,
}

impl Sha256 {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    pub(crate) fn new() -> Self {
        Self {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buf: [0u8; 64],
            buf_len: 0,
            total_len: 0,
        }
    }

    pub(crate) fn update(&mut self, mut data: &[u8]) {
        self.total_len = self.total_len.wrapping_add(data.len() as u64);
        while !data.is_empty() {
            let take = (64 - self.buf_len).min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let block = self.buf;
                self.compress(&block);
                self.buf_len = 0;
            }
        }
    }

    pub(crate) fn finalize_hex(mut self) -> String {
        let bit_len = self.total_len.wrapping_mul(8);
        self.buf[self.buf_len] = 0x80;
        self.buf_len += 1;
        if self.buf_len > 56 {
            for b in &mut self.buf[self.buf_len..64] {
                *b = 0;
            }
            let block = self.buf;
            self.compress(&block);
            self.buf_len = 0;
        }
        for b in &mut self.buf[self.buf_len..56] {
            *b = 0;
        }
        self.buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
        let block = self.buf;
        self.compress(&block);

        let mut hex = String::with_capacity(64);
        for word in self.state {
            use std::fmt::Write as _;
            let _ = write!(hex, "{word:08x}");
        }
        hex
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            let j = i * 4;
            w[i] = u32::from_be_bytes([block[j], block[j + 1], block[j + 2], block[j + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(Self::K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        self.state[0] = self.state[0].wrapping_add(a);
        self.state[1] = self.state[1].wrapping_add(b);
        self.state[2] = self.state[2].wrapping_add(c);
        self.state[3] = self.state[3].wrapping_add(d);
        self.state[4] = self.state[4].wrapping_add(e);
        self.state[5] = self.state[5].wrapping_add(f);
        self.state[6] = self.state[6].wrapping_add(g);
        self.state[7] = self.state[7].wrapping_add(h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_version_tags() {
        assert_eq!(normalize_version("v0.62.0"), "0.62.0");
        assert_eq!(normalize_version("V1.2.3"), "1.2.3");
        assert_eq!(normalize_version("0.62.0"), "0.62.0");
    }

    #[test]
    fn builds_expected_frp_asset_names() {
        assert_eq!(
            expected_asset_name("v0.62.0", "linux", "amd64", "tar.gz"),
            "frp_0.62.0_linux_amd64.tar.gz"
        );
        assert_eq!(
            expected_asset_name("0.62.0", "darwin", "arm64", "tar.gz"),
            "frp_0.62.0_darwin_arm64.tar.gz"
        );
        assert_eq!(
            expected_asset_name("v0.62.0", "windows", "amd64", "zip"),
            "frp_0.62.0_windows_amd64.zip"
        );
    }

    #[test]
    fn rejects_parent_dir_traversal() {
        assert!(is_frpc_binary_entry(Path::new(
            "frp_0.62.0_linux_amd64/frpc"
        )));
        assert!(is_frpc_binary_entry(Path::new(
            "frp_0.62.0_windows_amd64/frpc.exe"
        )));
        assert!(!is_frpc_binary_entry(Path::new("../evil/frpc")));
        assert!(!is_frpc_binary_entry(Path::new(
            "frp_0.62.0_linux_amd64/frps"
        )));
    }

    #[test]
    fn builds_candidate_urls_for_all_routes() {
        let target = "https://github.com/fatedier/frp/releases/download/v0.62.0/frp_0.62.0_linux_amd64.tar.gz";

        let auto = build_candidate_urls(
            target,
            &DownloadOptions {
                route: DownloadRoute::Auto,
                proxy: GhProxyPreset::GhProxyOrg,
                custom_proxy_url: String::new(),
            },
        );
        assert_eq!(auto[0].source_label, "GitHub 直连");
        assert_eq!(auto[1].source_label, "gh-proxy.org");
        assert_eq!(auto[1].url, format!("https://gh-proxy.org/{target}"));
        assert!(auto.len() >= 5);

        let github_only = build_candidate_urls(
            target,
            &DownloadOptions {
                route: DownloadRoute::Github,
                proxy: GhProxyPreset::GhProxyCom,
                custom_proxy_url: String::new(),
            },
        );
        assert_eq!(github_only.len(), 1);
        assert_eq!(github_only[0].url, target);

        let proxy_custom = build_candidate_urls(
            target,
            &DownloadOptions {
                route: DownloadRoute::Proxy,
                proxy: GhProxyPreset::Custom,
                custom_proxy_url: "cdn.example.com/gh".to_string(),
            },
        );
        assert_eq!(
            proxy_custom[0].url,
            format!("https://cdn.example.com/gh/{target}")
        );
        assert_eq!(proxy_custom[1].source_label, "gh-proxy.com");
        assert!(!proxy_custom.iter().any(|c| c.url == target));
    }

    #[test]
    fn parses_frp_sha256_checksums() {
        let txt = "\
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  frp_0.62.0_linux_amd64.tar.gz
ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad *frp_0.62.0_windows_amd64.zip
";
        assert_eq!(
            parse_sha256_checksum(txt, "frp_0.62.0_linux_amd64.tar.gz").as_deref(),
            Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
        );
        assert_eq!(
            parse_sha256_checksum(txt, "frp_0.62.0_windows_amd64.zip").as_deref(),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
        assert_eq!(parse_sha256_checksum(txt, "missing.tar.gz"), None);
    }

    #[test]
    fn sha256_matches_nist_vectors() {
        let empty = Sha256::new();
        assert_eq!(
            empty.finalize_hex(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        let mut abc = Sha256::new();
        abc.update(b"abc");
        assert_eq!(
            abc.finalize_hex(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn recognizes_benign_tls_close_errors() {
        assert!(is_eof_close_error(&io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "Peer disconnected"
        )));
        assert!(is_eof_close_error(&io::Error::other(
            "peer closed connection without sending TLS close_notify"
        )));
        assert!(!is_eof_close_error(&io::Error::new(
            io::ErrorKind::ConnectionReset,
            "connection reset by peer"
        )));
    }
}
