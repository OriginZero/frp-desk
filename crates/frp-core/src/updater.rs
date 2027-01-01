//! Self-update checking and downloading for `OriginZero/frp-desk`, sharing the exact same
//! GitHub route / CDN acceleration proxy configuration as `frpc` downloads.

use std::cmp::Ordering;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Deserialize;

use crate::model::{PendingUpdateCleanup, UpdateChannel};
use crate::release::{
    DownloadOptions, Sha256, build_agent, build_candidate_urls, is_eof_close_error,
    normalize_version, parse_sha256_checksum,
};
use crate::storage::ConfigStore;

pub const APP_REPO_OWNER_NAME: &str = "OriginZero/frp-desk";
pub const APP_RELEASES_API: &str =
    "https://api.github.com/repos/OriginZero/frp-desk/releases?per_page=15";
pub const APP_RELEASES_PAGE: &str = "https://github.com/OriginZero/frp-desk/releases";
pub const APP_CHECKSUMS_FILE: &str = "SHA256SUMS.txt";

#[derive(Debug, Clone)]
pub struct AppUpdateRelease {
    pub tag_name: String,
    pub version: String,
    pub published_at: String,
    pub prerelease: bool,
    pub notes: String,
    pub html_url: String,
    pub asset_name: String,
    pub download_url: String,
    pub checksum_url: String,
    pub asset_size: u64,
}

#[derive(Debug, Clone)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest: Option<AppUpdateRelease>,
    pub source_label: String,
    pub checked_at_ts: u64,
}

#[derive(Debug, Clone)]
pub struct UpdateDownloadOutcome {
    pub path: PathBuf,
    pub source_label: String,
    pub sha256_verified: bool,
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
    body: String,
    #[serde(default)]
    html_url: String,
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

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedVersion {
    major: u64,
    minor: u64,
    patch: u64,
    /// Optional CalVer stamp normalized to `YYYYMMDDHHMM` (`YYYYMMDD` -> `YYYYMMDD0000`).
    date: Option<u64>,
    pre: Option<String>,
}

impl ParsedVersion {
    fn parse(raw: &str) -> Option<Self> {
        let ver = normalize_version(raw);
        let (core, pre) = match ver.split_once('-') {
            Some((c, p)) => (c, Some(p.to_string())),
            None => (ver.as_str(), None),
        };
        let parts: Vec<&str> = core.split('.').collect();
        if parts.len() < 3 || parts.len() > 4 {
            return None;
        }
        let major = parts[0].parse().ok()?;
        let minor = parts[1].parse().ok()?;
        let patch = parts[2].parse().ok()?;
        let date = if parts.len() == 4 {
            let stamp_str = parts[3];
            let stamp: u64 = stamp_str.parse().ok()?;
            Some(if stamp_str.len() == 8 {
                stamp.saturating_mul(10_000)
            } else {
                stamp
            })
        } else {
            None
        };
        Some(Self {
            major,
            minor,
            patch,
            date,
            pre,
        })
    }
}

impl Ord for ParsedVersion {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (&self.date, &other.date) {
                (Some(a), Some(b)) => a.cmp(b),
                (Some(_), None) => Ordering::Greater,
                (None, Some(_)) => Ordering::Less,
                (None, None) => Ordering::Equal,
            })
            .then_with(|| match (&self.pre, &other.pre) {
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => a.cmp(b),
                (None, None) => Ordering::Equal,
            })
    }
}

impl PartialOrd for ParsedVersion {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Returns true when `candidate` is strictly newer than `current`.
pub fn is_newer_version(candidate: &str, current: &str) -> bool {
    match (
        ParsedVersion::parse(candidate),
        ParsedVersion::parse(current),
    ) {
        (Some(cand), Some(cur)) => cand > cur,
        _ => normalize_version(candidate) != normalize_version(current),
    }
}

fn is_prerelease_tag(tag: &str, api_flag: bool) -> bool {
    if api_flag || tag.contains('-') || tag.starts_with("v0.0.") {
        return true;
    }
    let ver = normalize_version(tag);
    ver.split('.').count() == 4
}

fn preferred_asset_suffixes() -> Vec<String> {
    let os = std::env::consts::OS;
    let arch = match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        _ => return Vec::new(),
    };
    match os {
        "windows" => vec![
            format!("_windows_{arch}-setup.exe"),
            format!("_windows_{arch}.msi"),
            format!("_windows_{arch}.zip"),
        ],
        "macos" => vec![
            format!("_darwin_{arch}.dmg"),
            format!("_darwin_{arch}.tar.gz"),
        ],
        "linux" => vec![
            format!("_linux_{arch}.AppImage"),
            format!("_linux_{arch}.deb"),
            format!("_linux_{arch}.tar.gz"),
        ],
        _ => Vec::new(),
    }
}

fn pick_best_asset<'a>(assets: &'a [GhAsset], suffixes: &[String]) -> Option<&'a GhAsset> {
    for suffix in suffixes {
        if let Some(asset) = assets.iter().find(|a| a.name.ends_with(suffix)) {
            return Some(asset);
        }
    }
    None
}

/// Check GitHub Releases for a newer FRPDesk version using the shared `DownloadOptions`.
pub fn check_for_update(
    current_version: &str,
    channel: UpdateChannel,
    opts: &DownloadOptions,
) -> Result<UpdateCheckResult, String> {
    let agent = build_agent(5, 12, 15);
    let candidates = build_candidate_urls(APP_RELEASES_API, opts);
    let suffixes = preferred_asset_suffixes();
    let mut errors = Vec::new();

    for cand in candidates {
        let mut resp = match agent
            .get(&cand.url)
            .header("User-Agent", "FRPDesk/0.1")
            .header("Accept", "application/vnd.github+json")
            .call()
        {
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

        let mut best: Option<AppUpdateRelease> = None;
        for rel in raw {
            if rel.draft {
                continue;
            }
            let prerelease = is_prerelease_tag(&rel.tag_name, rel.prerelease);
            if channel == UpdateChannel::Stable && prerelease {
                continue;
            }
            let ver = normalize_version(&rel.tag_name);
            if !is_newer_version(&ver, current_version) {
                continue;
            }
            if let Some(ref existing) = best
                && !is_newer_version(&ver, &existing.version)
            {
                continue;
            }

            let checksum_url = rel
                .assets
                .iter()
                .find(|a| a.name == APP_CHECKSUMS_FILE)
                .map(|a| a.browser_download_url.clone())
                .unwrap_or_else(|| {
                    format!(
                        "https://github.com/{APP_REPO_OWNER_NAME}/releases/download/{}/{APP_CHECKSUMS_FILE}",
                        rel.tag_name
                    )
                });
            let html_url = if rel.html_url.is_empty() {
                format!(
                    "https://github.com/{APP_REPO_OWNER_NAME}/releases/tag/{}",
                    rel.tag_name
                )
            } else {
                rel.html_url.clone()
            };
            let date = rel.published_at.split('T').next().unwrap_or("").to_string();

            let (asset_name, download_url, asset_size) =
                match pick_best_asset(&rel.assets, &suffixes) {
                    Some(a) => (a.name.clone(), a.browser_download_url.clone(), a.size),
                    None => (String::new(), String::new(), 0),
                };

            best = Some(AppUpdateRelease {
                tag_name: rel.tag_name,
                version: ver,
                published_at: date,
                prerelease,
                notes: rel.body,
                html_url,
                asset_name,
                download_url,
                checksum_url,
                asset_size,
            });
        }

        return Ok(UpdateCheckResult {
            current_version: normalize_version(current_version),
            latest: best,
            source_label: cand.source_label,
            checked_at_ts: now_unix_secs(),
        });
    }

    Err(format!(
        "检查更新失败（已尝试 {} 条线路）：{}",
        errors.len(),
        errors.join("；")
    ))
}

/// Download the platform installer into `~/.frpdesk/updates/` and verify SHA-256 against
/// `SHA256SUMS.txt` using the shared `DownloadOptions`.
pub fn download_update(
    store: &ConfigStore,
    release: &AppUpdateRelease,
    opts: &DownloadOptions,
    mut on_progress: impl FnMut(u64, u64),
) -> Result<UpdateDownloadOutcome, String> {
    if release.download_url.is_empty() || release.asset_name.is_empty() {
        return Err("当前平台暂无可下载的安装包，请前往 Release 页面手动下载".to_string());
    }
    store.ensure_dirs();
    let dest_path = store.updates_dir().join(&release.asset_name);
    let tmp_path = store
        .updates_dir()
        .join(format!(".download-{}", release.asset_name));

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
        let mut file = match File::create(&tmp_path) {
            Ok(f) => f,
            Err(e) => return Err(format!("创建更新文件失败: {e}")),
        };
        let mut hasher = Sha256::new();
        let mut buf = [0u8; 32 * 1024];
        let mut downloaded = 0u64;
        let mut last_reported = 0u64;
        let mut stream_err = None;

        loop {
            if exact_raw_len.is_some_and(|len| len > 0 && downloaded >= len) {
                break;
            }
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if let Err(e) = file.write_all(&buf[..n]) {
                        let _ = fs::remove_file(&tmp_path);
                        return Err(format!("写入更新文件失败: {e}"));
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
            let _ = fs::remove_file(&tmp_path);
            return Err(format!("刷新更新文件失败: {e}"));
        }
        drop(file);

        if let Some(e) = stream_err {
            let _ = fs::remove_file(&tmp_path);
            errors.push(format!("{}: 读取下载流失败 ({e})", cand.source_label));
            continue;
        }
        if downloaded == 0 {
            let _ = fs::remove_file(&tmp_path);
            errors.push(format!("{}: 返回内容为空", cand.source_label));
            continue;
        }

        if let Some(ref want_hex) = expected_sha256 {
            let got_hex = hasher.finalize_hex();
            if &got_hex != want_hex {
                let _ = fs::remove_file(&tmp_path);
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
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "下载更新包失败（已尝试 {} 条线路）：{}",
            errors.len(),
            errors.join("；")
        ));
    };

    if dest_path.exists() {
        let _ = fs::remove_file(&dest_path);
    }
    fs::rename(&tmp_path, &dest_path).map_err(|e| format!("保存更新包失败: {e}"))?;

    #[cfg(unix)]
    if dest_path.extension().and_then(|s| s.to_str()) == Some("AppImage") {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = fs::metadata(&dest_path) {
            let mut perms = meta.permissions();
            perms.set_mode(0o755);
            let _ = fs::set_permissions(&dest_path, perms);
        }
    }

    Ok(UpdateDownloadOutcome {
        path: dest_path,
        source_label,
        sha256_verified,
    })
}

fn fetch_expected_sha256(release: &AppUpdateRelease, opts: &DownloadOptions) -> Option<String> {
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

/// Return `(mtime_secs, size_bytes)` of the currently running executable.
pub fn current_exe_fingerprint() -> (u64, u64) {
    let Ok(exe) = std::env::current_exe() else {
        return (0, 0);
    };
    let Ok(meta) = fs::metadata(exe) else {
        return (0, 0);
    };
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    (mtime, meta.len())
}

/// Build a cleanup marker for a downloaded installer stored under `updates/`.
pub fn record_pending_cleanup(path: &Path, current_version: &str) -> Option<PendingUpdateCleanup> {
    let file_name = path.file_name()?.to_str()?.to_string();
    let (prev_exe_mtime_secs, prev_exe_size) = current_exe_fingerprint();
    Some(PendingUpdateCleanup {
        file_name,
        prev_version: current_version.to_string(),
        prev_exe_mtime_secs,
        prev_exe_size,
    })
}

fn is_safe_single_filename(name: &str) -> bool {
    !name.is_empty() && !name.contains('/') && !name.contains('\\') && !name.contains("..")
}

fn extract_installer_version(file_name: &str) -> Option<ParsedVersion> {
    let rest = file_name.strip_prefix("frp-desk_")?;
    let ver_str = rest.split('_').next()?;
    ParsedVersion::parse(ver_str)
}

/// Remove completed update installers, stale `.download-*` files, and older cached installers
/// inside `store.updates_dir()`. Returns `(should_clear_pending, removed_filenames)`.
pub fn cleanup_updates_on_startup(
    store: &ConfigStore,
    pending: Option<&PendingUpdateCleanup>,
    current_version: &str,
) -> (bool, Vec<String>) {
    let exe_fp = current_exe_fingerprint();
    cleanup_updates_with_fp(store, pending, current_version, exe_fp)
}

fn cleanup_updates_with_fp(
    store: &ConfigStore,
    pending: Option<&PendingUpdateCleanup>,
    current_version: &str,
    exe_fp: (u64, u64),
) -> (bool, Vec<String>) {
    let mut removed = Vec::new();
    let mut clear_pending = false;
    let updates_dir = store.updates_dir();

    if let Some(p) = pending {
        let exe_changed =
            exe_fp.0 != 0 && (exe_fp.0 != p.prev_exe_mtime_secs || exe_fp.1 != p.prev_exe_size);
        let ver_changed = !p.prev_version.is_empty() && p.prev_version != current_version;
        let target = if is_safe_single_filename(&p.file_name) {
            Some(updates_dir.join(&p.file_name))
        } else {
            None
        };
        if !is_safe_single_filename(&p.file_name) {
            clear_pending = true;
        } else if exe_changed || ver_changed {
            if let Some(path) = target
                && path.is_file()
                && fs::remove_file(&path).is_ok()
            {
                removed.push(p.file_name.clone());
            }
            clear_pending = true;
        } else if target.is_some_and(|path| !path.exists()) {
            clear_pending = true;
        }
    }

    let current_parsed = ParsedVersion::parse(current_version);
    if let Ok(entries) = fs::read_dir(&updates_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name.starts_with(".download-") {
                if fs::remove_file(&path).is_ok() {
                    removed.push(name.to_string());
                }
                continue;
            }
            if let (Some(cur), Some(inst_ver)) = (&current_parsed, extract_installer_version(name))
            {
                // Clean any installer strictly older than the running base version.
                let cur_base = ParsedVersion {
                    major: cur.major,
                    minor: cur.minor,
                    patch: cur.patch,
                    date: None,
                    pre: None,
                };
                let inst_base = ParsedVersion {
                    major: inst_ver.major,
                    minor: inst_ver.minor,
                    patch: inst_ver.patch,
                    date: None,
                    pre: None,
                };
                if inst_base < cur_base && fs::remove_file(&path).is_ok() {
                    removed.push(name.to_string());
                }
            }
        }
    }

    (clear_pending, removed)
}

/// Open a downloaded installer, directory, or URL with the system default handler.
pub fn open_with_system(target: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let status = {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        Command::new("cmd")
            .args(["/C", "start", "", target])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
    };
    #[cfg(target_os = "macos")]
    let status = Command::new("open").arg(target).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let status = Command::new("xdg-open").arg(target).spawn();

    status
        .map(|_| ())
        .map_err(|e| format!("无法打开 {target}: {e}"))
}

pub fn open_path(path: &Path) -> Result<(), String> {
    open_with_system(&path.display().to_string())
}

/// Returns true for Windows installer packages that require exiting the running binary first.
pub fn is_windows_installer(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref(),
        Some("exe") | Some("msi")
    )
}

/// Launch a downloaded installer directly (`.exe` / `.msi` on Windows) or via system handler.
pub fn launch_installer(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase());
        let spawned = match ext.as_deref() {
            Some("msi") => Command::new("msiexec").arg("/i").arg(path).spawn(),
            Some("exe") => Command::new(path).spawn(),
            _ => return open_path(path),
        };
        return spawned
            .map(|_| ())
            .map_err(|e| format!("无法启动安装程序 {}: {e}", path.display()));
    }
    #[cfg(not(target_os = "windows"))]
    {
        open_path(path)
    }
}

pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Format a unix timestamp as `MM-DD HH:MM` in UTC+8 (matching Chinese desktop convention).
pub fn format_check_time(unix_secs: u64) -> String {
    if unix_secs == 0 {
        return String::new();
    }
    let local = unix_secs.saturating_add(8 * 3600);
    let days = (local / 86_400) as i64;
    let secs_of_day = local % 86_400;
    let hour = secs_of_day / 3600;
    let min = (secs_of_day % 3600) / 60;
    let (_, month, day) = civil_from_days(days);
    format!("{month:02}-{day:02} {hour:02}:{min:02}")
}

/// Howard Hinnant's civil-from-days algorithm (UTC epoch 1970-01-01).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);
    (year, m as u32, d as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_calver_and_semver_versions() {
        assert!(is_newer_version("v0.0.2.20270101", "0.0.2"));
        assert!(is_newer_version("v0.0.2.202701011604", "v0.0.2.20270101"));
        assert!(is_newer_version(
            "v0.0.2.202701011830",
            "v0.0.2.202701011604"
        ));
        assert!(is_newer_version("v0.0.2.20270102", "v0.0.2.202701011604"));
        assert!(is_newer_version("v0.1.0", "v0.0.2.202701011604"));
        assert!(is_newer_version("v0.1.0", "v0.1.0-rc.1"));
        assert!(!is_newer_version("v0.0.2", "0.0.2"));
        assert!(!is_newer_version("v0.0.1.202701011604", "0.0.2"));
    }

    #[test]
    fn identifies_prerelease_tags() {
        assert!(is_prerelease_tag("v0.0.2.202701011604", false));
        assert!(is_prerelease_tag("v0.0.2.20270101", false));
        assert!(is_prerelease_tag("v0.1.0.202702011030", false));
        assert!(is_prerelease_tag("v0.1.0.20270201", false));
        assert!(is_prerelease_tag("v0.1.0-rc.1", false));
        assert!(is_prerelease_tag("v0.0.2", false));
        assert!(!is_prerelease_tag("v0.1.0", false));
    }

    #[test]
    fn formats_unix_timestamp() {
        // 2027-01-01 07:37:00 UTC == 01-01 15:37 in UTC+8
        assert_eq!(format_check_time(1_798_789_020), "01-01 15:37");
    }

    #[test]
    fn detects_windows_installer_extensions() {
        assert!(is_windows_installer(Path::new(
            "frp-desk_0.0.4_windows_amd64-setup.exe"
        )));
        assert!(is_windows_installer(Path::new(
            "frp-desk_0.0.4_windows_amd64.MSI"
        )));
        assert!(!is_windows_installer(Path::new(
            "frp-desk_0.0.4_darwin_arm64.dmg"
        )));
        assert!(!is_windows_installer(Path::new(
            "frp-desk_0.0.4_linux_amd64.AppImage"
        )));
    }

    #[test]
    fn cleans_pending_installer_only_after_update_completes() {
        let dir =
            std::env::temp_dir().join(format!("frpdesk-cleanup-pending-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = ConfigStore::from_root(dir.clone());
        store.ensure_dirs();
        let file = store
            .updates_dir()
            .join("frp-desk_0.0.5.202701011800_windows_amd64-setup.exe");
        fs::write(&file, b"installer").unwrap();

        let pending = PendingUpdateCleanup {
            file_name: "frp-desk_0.0.5.202701011800_windows_amd64-setup.exe".to_string(),
            prev_version: "0.0.5".to_string(),
            prev_exe_mtime_secs: 1000,
            prev_exe_size: 2048,
        };

        // Unchanged exe + same version => keep installer (e.g. user cancelled setup).
        let (clear, removed) =
            cleanup_updates_with_fp(&store, Some(&pending), "0.0.5", (1000, 2048));
        assert!(!clear);
        assert!(removed.is_empty());
        assert!(file.exists());

        // Exe fingerprint changed (same-base pre-release updated) => delete & clear marker.
        let (clear, removed) =
            cleanup_updates_with_fp(&store, Some(&pending), "0.0.5", (1200, 2048));
        assert!(clear);
        assert_eq!(removed, vec![pending.file_name]);
        assert!(!file.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cleans_temp_and_older_installers_and_rejects_traversal() {
        let dir =
            std::env::temp_dir().join(format!("frpdesk-cleanup-stale-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = ConfigStore::from_root(dir.clone());
        store.ensure_dirs();

        let tmp = store.updates_dir().join(".download-partial.exe");
        let old = store
            .updates_dir()
            .join("frp-desk_0.0.4.202701011713_windows_amd64-setup.exe");
        let newer = store
            .updates_dir()
            .join("frp-desk_0.0.6.202701020000_windows_amd64-setup.exe");
        let outside = dir.join("keep.txt");
        fs::write(&tmp, b"tmp").unwrap();
        fs::write(&old, b"old").unwrap();
        fs::write(&newer, b"new").unwrap();
        fs::write(&outside, b"safe").unwrap();

        let bad_pending = PendingUpdateCleanup {
            file_name: "../keep.txt".to_string(),
            prev_version: "0.0.4".to_string(),
            prev_exe_mtime_secs: 1,
            prev_exe_size: 1,
        };
        let (clear, mut removed) =
            cleanup_updates_with_fp(&store, Some(&bad_pending), "0.0.5", (2, 2));
        removed.sort();
        assert!(clear);
        assert!(!tmp.exists());
        assert!(!old.exists());
        assert!(newer.exists());
        assert!(outside.exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
