use std::fs;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;

use crate::model::{AppConfig, InstanceConfig};
use crate::toml_gen::generate_frpc_toml;

#[derive(Debug, Clone)]
pub struct ConfigStore {
    root: PathBuf,
}

impl ConfigStore {
    pub fn system() -> Self {
        let root = ProjectDirs::from("io", "frpdesk", "FRPDesk")
            .map(|d| d.config_dir().to_path_buf())
            .unwrap_or_else(|| PathBuf::from(".frpdesk"));
        Self { root }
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
    }
}
