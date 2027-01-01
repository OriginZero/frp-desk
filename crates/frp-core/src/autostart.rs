//! Cross-platform launch-at-login integration for desktop OSes:
//! - Windows: `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`
//! - macOS:   `~/Library/LaunchAgents/<app_id>.plist`
//! - Linux:   `$XDG_CONFIG_HOME/autostart/<app_id>.desktop` (fallback `~/.config/autostart`)

use std::path::Path;

pub const DEFAULT_APP_NAME: &str = "FRPDesk";
pub const DEFAULT_APP_ID: &str = "io.frpdesk.app";

/// Check whether launch-at-login is currently registered for the current user.
pub fn is_enabled(app_name: &str, app_id: &str) -> bool {
    platform::is_enabled(app_name, app_id)
}

/// Enable or disable launch-at-login using the current executable path.
pub fn set_enabled(enable: bool, app_name: &str, app_id: &str) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("获取当前程序路径失败: {e}"))?;
    if enable {
        platform::enable(&exe, app_name, app_id)
    } else {
        platform::disable(app_name, app_id)
    }
}

/// Generate a macOS LaunchAgent property list (`.plist`).
pub fn render_launch_agent_plist(exe: &Path, app_id: &str) -> String {
    let escaped_exe = xml_escape(&exe.to_string_lossy());
    let escaped_id = xml_escape(app_id);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{escaped_id}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{escaped_exe}</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <false/>
    <key>ProcessType</key>
    <string>Interactive</string>
</dict>
</plist>
"#
    )
}

/// Generate a Linux XDG autostart `.desktop` entry.
pub fn render_desktop_entry(exe: &Path, app_name: &str) -> String {
    let path = exe.to_string_lossy();
    let exec_line = if path.contains(' ') {
        format!("\"{}\"", path.replace('"', "\\\""))
    } else {
        path.into_owned()
    };
    format!(
        "[Desktop Entry]\nType=Application\nVersion=1.0\nName={app_name}\nComment=Cross-platform FRP client\nExec={exec_line}\nTerminal=false\nCategories=Network;\nX-GNOME-Autostart-enabled=true\n"
    )
}

fn xml_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(target_os = "windows")]
mod platform {
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    use std::process::Command;

    const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    pub fn is_enabled(app_name: &str, _app_id: &str) -> bool {
        Command::new("reg")
            .args(["query", RUN_KEY, "/v", app_name])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    pub fn enable(exe: &Path, app_name: &str, _app_id: &str) -> Result<(), String> {
        let value = format!("\"{}\"", exe.to_string_lossy());
        let output = Command::new("reg")
            .args([
                "add", RUN_KEY, "/v", app_name, "/t", "REG_SZ", "/d", &value, "/f",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("调用 reg.exe 失败: {e}"))?;
        if output.status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(format!("写入开机自启注册表失败: {}", stderr.trim()))
        }
    }

    pub fn disable(app_name: &str, _app_id: &str) -> Result<(), String> {
        if !is_enabled(app_name, "") {
            return Ok(());
        }
        let output = Command::new("reg")
            .args(["delete", RUN_KEY, "/v", app_name, "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("调用 reg.exe 失败: {e}"))?;
        if output.status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(format!("移除开机自启注册表失败: {}", stderr.trim()))
        }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::fs;
    use std::path::{Path, PathBuf};

    fn plist_path(app_id: &str) -> Result<PathBuf, String> {
        let home = std::env::var_os("HOME").ok_or_else(|| "无法获取 HOME 环境变量".to_string())?;
        Ok(PathBuf::from(home)
            .join("Library")
            .join("LaunchAgents")
            .join(format!("{app_id}.plist")))
    }

    pub fn is_enabled(_app_name: &str, app_id: &str) -> bool {
        plist_path(app_id).map(|p| p.is_file()).unwrap_or(false)
    }

    pub fn enable(exe: &Path, _app_name: &str, app_id: &str) -> Result<(), String> {
        let path = plist_path(app_id)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("创建 LaunchAgents 目录失败: {e}"))?;
        }
        let content = super::render_launch_agent_plist(exe, app_id);
        fs::write(&path, content).map_err(|e| format!("写入 LaunchAgent 配置失败: {e}"))
    }

    pub fn disable(_app_name: &str, app_id: &str) -> Result<(), String> {
        let path = plist_path(app_id)?;
        if path.exists() {
            fs::remove_file(&path).map_err(|e| format!("删除 LaunchAgent 配置失败: {e}"))?;
        }
        Ok(())
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod platform {
    use std::fs;
    use std::path::{Path, PathBuf};

    fn desktop_path(app_id: &str) -> Result<PathBuf, String> {
        let base = if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME")
            && !xdg.is_empty()
        {
            PathBuf::from(xdg)
        } else {
            let home =
                std::env::var_os("HOME").ok_or_else(|| "无法获取 HOME 环境变量".to_string())?;
            PathBuf::from(home).join(".config")
        };
        Ok(base.join("autostart").join(format!("{app_id}.desktop")))
    }

    pub fn is_enabled(_app_name: &str, app_id: &str) -> bool {
        desktop_path(app_id).map(|p| p.is_file()).unwrap_or(false)
    }

    pub fn enable(exe: &Path, app_name: &str, app_id: &str) -> Result<(), String> {
        let path = desktop_path(app_id)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("创建 autostart 目录失败: {e}"))?;
        }
        let content = super::render_desktop_entry(exe, app_name);
        fs::write(&path, content).map_err(|e| format!("写入 .desktop 自启文件失败: {e}"))
    }

    pub fn disable(_app_name: &str, app_id: &str) -> Result<(), String> {
        let path = desktop_path(app_id)?;
        if path.exists() {
            fs::remove_file(&path).map_err(|e| format!("删除 .desktop 自启文件失败: {e}"))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_valid_plist() {
        let xml = render_launch_agent_plist(
            Path::new("/Applications/FRP Desk & Co.app/Contents/MacOS/frp-desk"),
            "io.frpdesk.app",
        );
        assert!(xml.contains("<string>io.frpdesk.app</string>"));
        assert!(xml.contains("FRP Desk &amp; Co.app"));
        assert!(xml.contains("<key>RunAtLoad</key>"));
    }

    #[test]
    fn renders_valid_desktop_entry() {
        let entry = render_desktop_entry(Path::new("/opt/frp desk/frp-desk"), "FRPDesk");
        assert!(entry.contains("Name=FRPDesk"));
        assert!(entry.contains("Exec=\"/opt/frp desk/frp-desk\""));
        assert!(entry.contains("X-GNOME-Autostart-enabled=true"));
    }
}
