//! `fatedier/frp` GitHub Release discovery, download, extraction, and local version management.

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

use crate::storage::ConfigStore;

pub const FRP_RELEASES_API: &str = "https://api.github.com/repos/fatedier/frp/releases?per_page=15";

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
    pub asset_size: u64,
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

fn build_agent() -> ureq::Agent {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let tls = TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .root_certs(RootCerts::WebPki)
        .unversioned_rustls_crypto_provider(provider)
        .build();
    let cfg = Config::builder()
        .tls_config(tls)
        .timeout_global(Some(Duration::from_secs(120)))
        .timeout_connect(Some(Duration::from_secs(15)))
        .build();
    cfg.new_agent()
}

/// Fetch recent `fatedier/frp` releases compatible with the current desktop OS & architecture.
pub fn fetch_releases() -> Result<Vec<FrpRelease>, String> {
    let (os, arch, ext) =
        current_platform_target().ok_or_else(|| "当前平台暂不支持自动下载 frpc".to_string())?;
    let agent = build_agent();
    let mut resp = agent
        .get(FRP_RELEASES_API)
        .header("User-Agent", "FRPDesk/0.1")
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("请求 GitHub Release API 失败: {e}"))?;

    let body = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("读取 Release 列表失败: {e}"))?;
    let raw: Vec<GhRelease> =
        serde_json::from_str(&body).map_err(|e| format!("解析 Release JSON 失败: {e}"))?;

    let mut out = Vec::new();
    for rel in raw {
        if rel.draft {
            continue;
        }
        let ver = normalize_version(&rel.tag_name);
        let want = expected_asset_name(&ver, os, arch, ext);
        if let Some(asset) = rel.assets.into_iter().find(|a| a.name == want) {
            let date = rel.published_at.split('T').next().unwrap_or("").to_string();
            out.push(FrpRelease {
                tag_name: rel.tag_name,
                version: ver,
                published_at: date,
                prerelease: rel.prerelease,
                asset_name: asset.name,
                download_url: asset.browser_download_url,
                asset_size: asset.size,
            });
        }
    }
    Ok(out)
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

/// Download and extract the `frpc` executable for `release` into `<config_dir>/bin/<version>/`.
/// `on_progress` receives `(downloaded_bytes, total_bytes)`.
pub fn download_and_install(
    store: &ConfigStore,
    release: &FrpRelease,
    mut on_progress: impl FnMut(u64, u64),
) -> Result<PathBuf, String> {
    store.ensure_dirs();
    let bins_dir = store.bins_dir();
    let tmp_archive = bins_dir.join(format!(".download-{}", release.asset_name));
    let dest_dir = store.version_dir(&release.version);
    let dest_bin = store.managed_binary_path(&release.version);

    let agent = build_agent();
    let mut resp = agent
        .get(&release.download_url)
        .header("User-Agent", "FRPDesk/0.1")
        .call()
        .map_err(|e| format!("下载 {} 失败: {e}", release.asset_name))?;

    let total = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(release.asset_size);

    let mut reader = resp.body_mut().as_reader();
    let mut file = File::create(&tmp_archive).map_err(|e| format!("创建临时文件失败: {e}"))?;
    let mut buf = [0u8; 32 * 1024];
    let mut downloaded = 0u64;
    let mut last_reported = 0u64;

    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("读取下载流失败: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("写入临时文件失败: {e}"))?;
        downloaded += n as u64;
        if downloaded - last_reported >= 64 * 1024 || downloaded == total {
            on_progress(downloaded, total);
            last_reported = downloaded;
        }
    }
    drop(file);
    on_progress(downloaded, total.max(downloaded));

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

    Ok(dest_bin)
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
}
