use std::fs;
use std::path::{Path, PathBuf};

use directories::BaseDirs;

use crate::model::{AppConfig, InstanceConfig};
use crate::toml_gen::generate_frpc_toml;

/// Unified cross-platform directory name placed directly under the user's home directory (`~/.frpdesk`).
pub const CONFIG_DIR_NAME: &str = ".frpdesk";

#[derive(Debug, Clone)]
pub struct ConfigStore {
    root: PathBuf,
}

impl ConfigStore {
    /// Store configuration, runtime TOMLs, logs, and managed `frpc` binaries under `~/.frpdesk`
    /// across Windows (`%USERPROFILE%\.frpdesk`), macOS (`~/.frpdesk`), and Linux (`~/.frpdesk`).
    pub fn system() -> Self {
        Self {
            root: default_config_root(),
        }
    }

    pub fn from_root(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn config_file(&self) -> PathBuf {
        self.root.join("config.json")
    }

    pub fn runtime_dir(&self) -> PathBuf {
        self.root.join("runtime")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.root.join("logs")
    }

    pub fn bins_dir(&self) -> PathBuf {
        self.root.join("bin")
    }

    pub fn updates_dir(&self) -> PathBuf {
        self.root.join("updates")
    }

    pub fn version_dir(&self, version: &str) -> PathBuf {
        self.bins_dir().join(version)
    }

    pub fn managed_binary_path(&self, version: &str) -> PathBuf {
        #[cfg(target_os = "windows")]
        let name = "frpc.exe";
        #[cfg(not(target_os = "windows"))]
        let name = "frpc";
        self.version_dir(version).join(name)
    }

    pub fn instance_toml_path(&self, instance_id: &str) -> PathBuf {
        self.runtime_dir().join(format!("{instance_id}.toml"))
    }

    pub fn load(&self) -> AppConfig {
        let path = self.config_file();
        match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str::<AppConfig>(&text).unwrap_or_default(),
            Err(_) => AppConfig::default(),
        }
    }

    pub fn save(&self, cfg: &AppConfig) -> Result<(), String> {
        fs::create_dir_all(&self.root).map_err(|e| format!("无法创建配置目录: {e}"))?;
        let text = serde_json::to_string_pretty(cfg).map_err(|e| format!("序列化配置失败: {e}"))?;
        fs::write(self.config_file(), text).map_err(|e| format!("写入配置文件失败: {e}"))
    }

    pub fn write_instance_toml(&self, inst: &InstanceConfig) -> Result<PathBuf, String> {
        fs::create_dir_all(self.runtime_dir()).map_err(|e| format!("无法创建运行时目录: {e}"))?;
        let path = self.instance_toml_path(&inst.id);
        let content = generate_frpc_toml(inst);
        fs::write(&path, content).map_err(|e| format!("写入 frpc.toml 失败: {e}"))?;
        Ok(path)
    }

    pub fn ensure_dirs(&self) {
        let _ = fs::create_dir_all(&self.root);
        let _ = fs::create_dir_all(self.runtime_dir());
        let _ = fs::create_dir_all(self.logs_dir());
        let _ = fs::create_dir_all(self.bins_dir());
        let _ = fs::create_dir_all(self.updates_dir());
    }
}

fn default_config_root() -> PathBuf {
    if let Some(base) = BaseDirs::new() {
        return base.home_dir().join(CONFIG_DIR_NAME);
    }
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))
        && !home.is_empty()
    {
        return PathBuf::from(home).join(CONFIG_DIR_NAME);
    }
    PathBuf::from(CONFIG_DIR_NAME)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_store_uses_home_dot_frpdesk() {
        let store = ConfigStore::system();
        assert_eq!(
            store.root().file_name().and_then(|s| s.to_str()),
            Some(CONFIG_DIR_NAME)
        );
        if let Some(base) = BaseDirs::new() {
            assert_eq!(store.root(), base.home_dir().join(CONFIG_DIR_NAME));
        }
        assert_eq!(store.config_file(), store.root().join("config.json"));
        assert_eq!(store.runtime_dir(), store.root().join("runtime"));
        assert_eq!(store.logs_dir(), store.root().join("logs"));
        assert_eq!(store.bins_dir(), store.root().join("bin"));
    }
}
