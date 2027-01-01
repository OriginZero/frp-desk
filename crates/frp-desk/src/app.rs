use std::collections::HashMap;
use std::fs;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use cpui::{App, AppControl, Options, Tone, Ui, Waker, Window};
use cpui_desktop::{SingleInstance, Tray, TrayEvent, TrayItem, TrayMenu};
use frp_core::{
    AppConfig, AppUpdateRelease, ConfigStore, DownloadOptions, FrpEvent, FrpManager, FrpRelease,
    InstallOutcome, InstalledFrpc, InstanceConfig, LogLevel, ProbeResult, ProcessState,
    ProxyConfig, ProxyType, UpdateCheckResult, UpdateDownloadOutcome, autostart, import_frpc_toml,
    release, updater,
};

use crate::APP_ID;
use crate::icon::{IconBadge, app_icon};
use crate::theme::{appearance_from_mode, build_themes};
use crate::views;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavPage {
    Dashboard,
    Profiles,
    Proxies,
    Logs,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstanceTab {
    Basic,
    Server,
    Transport,
    WebServer,
    Toml,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFilter {
    All,
    Info,
    Warn,
    Error,
}

#[derive(Debug, Clone)]
pub enum ActiveSheet {
    None,
    InstanceEditor {
        is_new: bool,
        tab: InstanceTab,
        draft: InstanceConfig,
        port_text: String,
        admin_port_text: String,
        hb_text: String,
        max_days_text: String,
    },
    ProxyEditor {
        instance_id: String,
        is_new: bool,
        draft: ProxyConfig,
        local_port_text: String,
        remote_port_text: String,
        domains_text: String,
    },
    InstanceLogs {
        instance_id: String,
        instance_name: String,
    },
}

#[derive(Debug, Clone)]
pub struct ToastMsg {
    pub id: u64,
    pub text: String,
    pub tone: Tone,
}

pub struct FrpDeskApp {
    pub store: ConfigStore,
    pub config: AppConfig,
    pub manager: FrpManager,

    pub page: NavPage,
    pub sheet: ActiveSheet,
    pub sheet_open_pending: bool,
    pub sheet_close_pending: bool,

    // Confirm delete dialog state
    pub pending_delete_instance: Option<(String, String)>,
    pub pending_delete_proxy: Option<(String, String, String)>,

    // Filters
    pub proxy_search: String,
    pub proxy_type_filter: Option<ProxyType>,
    pub proxy_instance_filter: String,
    pub log_instance_filter: String,
    pub log_level_filter: LogFilter,
    pub log_search: String,

    // Runtime UI state
    pub probes: HashMap<String, ProbeResult>,
    pub binary_status: Option<String>,
    pub installed_frpcs: Vec<InstalledFrpc>,
    pub available_releases: Vec<FrpRelease>,
    pub selected_release_tag: String,
    pub fetching_releases: bool,
    pub download_status: Option<(String, u64, u64)>,
    pub release_error: Option<String>,
    release_rx: Option<Receiver<ReleaseBgMsg>>,
    pub checking_update: bool,
    pub available_update: Option<AppUpdateRelease>,
    pub update_download_status: Option<(String, u64, u64)>,
    pub downloaded_update_path: Option<std::path::PathBuf>,
    pub update_error: Option<String>,
    update_rx: Option<Receiver<UpdateBgMsg>>,
    auto_update_triggered: bool,
    pub autostart_enabled: bool,
    pub toasts: Vec<ToastMsg>,
    next_toast_id: u64,
    theme_dirty: bool,
    last_poll: Instant,
    last_icon_badge: IconBadge,
    last_running_count: usize,
    ui_waker: Option<Waker>,

    // Desktop integration
    single: Option<SingleInstance>,
    tray: Option<Tray>,
    tray_tried: bool,
    quitting: bool,
}

enum ReleaseBgMsg {
    Fetched(Result<Vec<FrpRelease>, String>),
    Progress {
        version: String,
        downloaded: u64,
        total: u64,
    },
    Finished {
        version: String,
        result: Result<InstallOutcome, String>,
    },
}

enum UpdateBgMsg {
    Checked {
        silent: bool,
        result: Result<UpdateCheckResult, String>,
    },
    Progress {
        version: String,
        downloaded: u64,
        total: u64,
    },
    Finished {
        version: String,
        result: Result<UpdateDownloadOutcome, String>,
    },
}

impl FrpDeskApp {
    pub fn new(single: Option<SingleInstance>) -> Self {
        let store = ConfigStore::system();
        store.ensure_dirs();
        let mut config = store.load();
        let autostart_enabled =
            autostart::is_enabled(autostart::DEFAULT_APP_NAME, autostart::DEFAULT_APP_ID);
        config.launch_at_login = autostart_enabled;
        let mut manager = FrpManager::new(store.clone());
        manager.push_global(LogLevel::Info, "FRPDesk 已启动，就绪");

        let installed_frpcs = release::list_installed(&store);
        let binary_status = FrpManager::resolve_binary_with_store(
            &config.frpc_binary_path,
            &config.managed_frpc_version,
            &store,
        )
        .map(|p| p.display().to_string());

        Self {
            store,
            config,
            manager,
            page: NavPage::Dashboard,
            sheet: ActiveSheet::None,
            sheet_open_pending: false,
            sheet_close_pending: false,
            pending_delete_instance: None,
            pending_delete_proxy: None,
            proxy_search: String::new(),
            proxy_type_filter: None,
            proxy_instance_filter: String::new(),
            log_instance_filter: String::new(),
            log_level_filter: LogFilter::All,
            log_search: String::new(),
            probes: HashMap::new(),
            binary_status,
            installed_frpcs,
            available_releases: Vec::new(),
            selected_release_tag: String::new(),
            fetching_releases: false,
            download_status: None,
            release_error: None,
            release_rx: None,
            checking_update: false,
            available_update: None,
            update_download_status: None,
            downloaded_update_path: None,
            update_error: None,
            update_rx: None,
            auto_update_triggered: false,
            autostart_enabled,
            toasts: Vec::new(),
            next_toast_id: 1,
            theme_dirty: false,
            last_poll: Instant::now(),
            last_icon_badge: IconBadge::Idle,
            last_running_count: 0,
            ui_waker: None,
            single,
            tray: None,
            tray_tried: false,
            quitting: false,
        }
    }

    pub fn notify(&mut self, tone: Tone, text: impl Into<String>) {
        let id = self.next_toast_id;
        self.next_toast_id += 1;
        self.toasts.push(ToastMsg {
            id,
            text: text.into(),
            tone,
        });
    }

    pub fn mark_theme_dirty(&mut self) {
        self.theme_dirty = true;
        self.save_config();
    }

    pub fn save_config(&mut self) {
        if let Err(e) = self.store.save(&self.config) {
            self.notify(Tone::Danger, e);
        }
    }

    pub fn refresh_binary_status(&mut self) {
        self.installed_frpcs = release::list_installed(&self.store);
        self.binary_status = FrpManager::resolve_binary_with_store(
            &self.config.frpc_binary_path,
            &self.config.managed_frpc_version,
            &self.store,
        )
        .map(|p| p.display().to_string());
    }

    pub fn set_autostart(&mut self, enable: bool) {
        match autostart::set_enabled(
            enable,
            autostart::DEFAULT_APP_NAME,
            autostart::DEFAULT_APP_ID,
        ) {
            Ok(()) => {
                self.autostart_enabled = enable;
                self.config.launch_at_login = enable;
                self.save_config();
                self.notify(
                    Tone::Success,
                    if enable {
                        "已开启开机自启"
                    } else {
                        "已关闭开机自启"
                    },
                );
            }
            Err(e) => {
                self.autostart_enabled =
                    autostart::is_enabled(autostart::DEFAULT_APP_NAME, autostart::DEFAULT_APP_ID);
                self.config.launch_at_login = self.autostart_enabled;
                self.notify(Tone::Danger, e);
            }
        }
    }

    pub fn download_options(&self) -> DownloadOptions {
        DownloadOptions {
            route: self.config.download_route,
            proxy: self.config.download_proxy,
            custom_proxy_url: self.config.custom_proxy_url.clone(),
        }
    }

    pub fn fetch_releases(&mut self, waker: Waker) {
        if self.fetching_releases {
            return;
        }
        self.fetching_releases = true;
        self.release_error = None;
        let opts = self.download_options();
        let (tx, rx) = mpsc::channel();
        self.release_rx = Some(rx);
        thread::spawn(move || {
            let res = release::fetch_releases_with(&opts);
            let _ = tx.send(ReleaseBgMsg::Fetched(res));
            waker.wake();
        });
    }

    pub fn download_release(&mut self, rel: FrpRelease, waker: Waker) {
        if self.download_status.is_some() {
            return;
        }
        let version = rel.version.clone();
        self.release_error = None;
        self.download_status = Some((version.clone(), 0, rel.asset_size));
        let store = self.store.clone();
        let opts = self.download_options();
        let (tx, rx) = mpsc::channel();
        self.release_rx = Some(rx);
        thread::spawn(move || {
            let tx_p = tx.clone();
            let ver_p = version.clone();
            let wake_p = waker.clone();
            let result = release::download_and_install_with(
                &store,
                &rel,
                &opts,
                move |downloaded, total| {
                    let _ = tx_p.send(ReleaseBgMsg::Progress {
                        version: ver_p.clone(),
                        downloaded,
                        total,
                    });
                    wake_p.wake();
                },
            );
            let _ = tx.send(ReleaseBgMsg::Finished { version, result });
            waker.wake();
        });
    }

    pub fn activate_managed_version(&mut self, version: &str) {
        self.config.frpc_binary_path.clear();
        self.config.managed_frpc_version = version.to_string();
        self.save_config();
        self.refresh_binary_status();
        self.notify(Tone::Success, format!("已切换 FRPC 内核至 v{version}"));
    }

    pub fn check_for_update(&mut self, waker: Waker, silent: bool) {
        if self.checking_update {
            return;
        }
        self.checking_update = true;
        if !silent {
            self.update_error = None;
        }
        let channel = self.config.update_channel;
        let opts = self.download_options();
        let current = env!("CARGO_PKG_VERSION").to_string();
        let (tx, rx) = mpsc::channel();
        self.update_rx = Some(rx);
        thread::spawn(move || {
            let result = updater::check_for_update(&current, channel, &opts);
            let _ = tx.send(UpdateBgMsg::Checked { silent, result });
            waker.wake();
        });
    }

    pub fn download_app_update(&mut self, rel: AppUpdateRelease, waker: Waker) {
        if self.update_download_status.is_some() {
            return;
        }
        let version = rel.version.clone();
        self.update_error = None;
        self.downloaded_update_path = None;
        self.update_download_status = Some((version.clone(), 0, rel.asset_size));
        let store = self.store.clone();
        let opts = self.download_options();
        let (tx, rx) = mpsc::channel();
        self.update_rx = Some(rx);
        thread::spawn(move || {
            let tx_p = tx.clone();
            let ver_p = version.clone();
            let wake_p = waker.clone();
            let result = updater::download_update(&store, &rel, &opts, move |downloaded, total| {
                let _ = tx_p.send(UpdateBgMsg::Progress {
                    version: ver_p.clone(),
                    downloaded,
                    total,
                });
                wake_p.wake();
            });
            let _ = tx.send(UpdateBgMsg::Finished { version, result });
            waker.wake();
        });
    }

    pub fn open_downloaded_update(&mut self) {
        if let Some(path) = self.downloaded_update_path.clone()
            && let Err(e) = updater::open_path(&path)
        {
            self.notify(Tone::Danger, e);
        }
    }

    pub fn open_updates_dir(&mut self) {
        self.store.ensure_dirs();
        if let Err(e) = updater::open_path(&self.store.updates_dir()) {
            self.notify(Tone::Danger, e);
        }
    }

    pub fn open_release_page(&mut self, url: &str) {
        if let Err(e) = updater::open_with_system(url) {
            self.notify(Tone::Danger, e);
        }
    }

    pub fn remove_managed_version(&mut self, version: &str) {
        match release::remove_version(&self.store, version) {
            Ok(()) => {
                if self.config.managed_frpc_version == version {
                    self.config.managed_frpc_version.clear();
                    self.save_config();
                }
                self.refresh_binary_status();
                self.notify(Tone::Neutral, format!("已移除 FRPC v{version}"));
            }
            Err(e) => self.notify(Tone::Danger, e),
        }
    }

    fn probe_instance_once(&self, inst: &InstanceConfig) {
        let waker = self.ui_waker.clone();
        for p in inst.proxies.iter().filter(|p| p.enabled) {
            let wake = waker.clone();
            self.manager.probe_local_with_notify(
                p.id.clone(),
                p.local_ip.clone(),
                p.local_port,
                move || {
                    if let Some(w) = wake {
                        w.wake();
                    }
                },
            );
        }
    }

    pub fn start_instance_by_id(&mut self, id: &str) {
        let Some(inst) = self.config.instances.iter().find(|i| i.id == id).cloned() else {
            return;
        };
        match self.manager.start_instance(
            &inst,
            &self.config.frpc_binary_path,
            &self.config.managed_frpc_version,
        ) {
            Ok(()) => {
                self.probe_instance_once(&inst);
                self.notify(Tone::Success, format!("已启动「{}」", inst.name));
            }
            Err(e) => self.notify(Tone::Danger, e),
        }
    }

    pub fn stop_instance_by_id(&mut self, id: &str) {
        let Some(name) = self
            .config
            .instances
            .iter()
            .find(|i| i.id == id)
            .map(|i| i.name.clone())
        else {
            return;
        };
        self.manager.stop_instance(id, &name);
        self.notify(Tone::Neutral, format!("已停止「{name}」"));
    }

    pub fn start_all(&mut self) {
        let instances = self.config.instances.clone();
        let mut started = 0usize;
        let mut last_err = None;
        for inst in &instances {
            if self.manager.runtime(&inst.id).state != ProcessState::Running {
                match self.manager.start_instance(
                    inst,
                    &self.config.frpc_binary_path,
                    &self.config.managed_frpc_version,
                ) {
                    Ok(()) => {
                        self.probe_instance_once(inst);
                        started += 1;
                    }
                    Err(e) => last_err = Some(e),
                }
            }
        }
        if started > 0 {
            self.notify(Tone::Success, format!("已启动 {started} 个实例"));
        } else if let Some(err) = last_err {
            self.notify(Tone::Danger, err);
        }
    }

    pub fn stop_all(&mut self) {
        self.manager.stop_all();
        self.notify(Tone::Neutral, "已停止全部实例");
    }

    pub fn reload_instance_by_id(&mut self, id: &str) {
        let Some(inst) = self.config.instances.iter().find(|i| i.id == id).cloned() else {
            return;
        };
        self.manager.reload_instance(&inst);
    }

    pub fn open_new_instance_sheet(&mut self) {
        let admin_port = self.config.next_admin_port();
        let draft = InstanceConfig::new("新建服务器", "127.0.0.1", 7000, admin_port);
        let port_text = draft.server_port.to_string();
        let admin_port_text = draft.web_server.port.to_string();
        let hb_text = draft.transport.heartbeat_interval.to_string();
        let max_days_text = draft.log.max_days.to_string();
        self.sheet = ActiveSheet::InstanceEditor {
            is_new: true,
            tab: InstanceTab::Server,
            draft,
            port_text,
            admin_port_text,
            hb_text,
            max_days_text,
        };
        self.sheet_open_pending = true;
    }

    pub fn open_edit_instance_sheet(&mut self, id: &str, tab: InstanceTab) {
        let Some(draft) = self.config.instances.iter().find(|i| i.id == id).cloned() else {
            return;
        };
        let port_text = draft.server_port.to_string();
        let admin_port_text = draft.web_server.port.to_string();
        let hb_text = draft.transport.heartbeat_interval.to_string();
        let max_days_text = draft.log.max_days.to_string();
        self.sheet = ActiveSheet::InstanceEditor {
            is_new: false,
            tab,
            draft,
            port_text,
            admin_port_text,
            hb_text,
            max_days_text,
        };
        self.sheet_open_pending = true;
    }

    pub fn open_new_proxy_sheet(&mut self, instance_id: String) {
        let draft = ProxyConfig::new("new-proxy", ProxyType::Tcp, 8080);
        let local_port_text = draft.local_port.to_string();
        let remote_port_text = draft.remote_port.map(|p| p.to_string()).unwrap_or_default();
        self.sheet = ActiveSheet::ProxyEditor {
            instance_id,
            is_new: true,
            draft,
            local_port_text,
            remote_port_text,
            domains_text: String::new(),
        };
        self.sheet_open_pending = true;
    }

    pub fn open_edit_proxy_sheet(&mut self, instance_id: &str, proxy_id: &str) {
        let Some(inst) = self.config.instances.iter().find(|i| i.id == instance_id) else {
            return;
        };
        let Some(draft) = inst.proxies.iter().find(|p| p.id == proxy_id).cloned() else {
            return;
        };
        let local_port_text = draft.local_port.to_string();
        let remote_port_text = draft.remote_port.map(|p| p.to_string()).unwrap_or_default();
        let domains_text = draft.custom_domains.join(", ");
        self.sheet = ActiveSheet::ProxyEditor {
            instance_id: instance_id.to_string(),
            is_new: false,
            draft,
            local_port_text,
            remote_port_text,
            domains_text,
        };
        self.sheet_open_pending = true;
    }

    pub fn open_instance_logs_sheet(&mut self, id: &str) {
        let Some(inst) = self.config.instances.iter().find(|i| i.id == id) else {
            return;
        };
        self.sheet = ActiveSheet::InstanceLogs {
            instance_id: inst.id.clone(),
            instance_name: inst.name.clone(),
        };
        self.sheet_open_pending = true;
    }

    pub fn import_toml_file(&mut self, path: &std::path::Path) {
        let content = match fs::read_to_string(path) {
            Ok(c) => c,
            Err(e) => {
                self.notify(Tone::Danger, format!("读取文件失败: {e}"));
                return;
            }
        };
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("导入配置")
            .to_string();
        match import_frpc_toml(stem, &content, self.config.next_admin_port()) {
            Ok(inst) => {
                let count = inst.proxies.len();
                let name = inst.name.clone();
                self.config.instances.push(inst);
                self.save_config();
                self.notify(Tone::Success, format!("已导入「{name}」({count} 条代理)"));
            }
            Err(e) => self.notify(Tone::Danger, e),
        }
    }

    pub fn export_logs_to_file(&mut self, path: &std::path::Path) {
        let inst_filter = if self.log_instance_filter.is_empty() {
            None
        } else {
            Some(self.log_instance_filter.as_str())
        };
        let mut out = String::new();
        for e in self.manager.logs_for(inst_filter) {
            out.push_str(&format!(
                "[{}] [{}] [{}] {}\n",
                e.timestamp,
                e.level.label(),
                e.instance_name,
                e.message
            ));
        }
        match fs::write(path, out) {
            Ok(()) => self.notify(Tone::Success, "日志已导出"),
            Err(e) => self.notify(Tone::Danger, format!("导出日志失败: {e}")),
        }
    }

    fn sync_tray(&mut self, waker: Waker) {
        if !self.tray_tried {
            self.tray_tried = true;
            if let Some(single) = &self.single {
                single.wake_with(waker.clone());
            }
            if let Ok(tray) = Tray::new(APP_ID, &app_icon(IconBadge::Idle)) {
                tray.wake_with(waker);
                tray.set_tooltip("FRPDesk — 未运行");
                tray.set_menu(&build_tray_menu(0));
                self.tray = Some(tray);
            }
        }

        let running = self.manager.running_count();
        let errors = self.manager.error_count();
        let badge = if errors > 0 {
            IconBadge::Error
        } else if running > 0 {
            IconBadge::Running
        } else {
            IconBadge::Idle
        };

        if let Some(tray) = &self.tray
            && (badge != self.last_icon_badge || running != self.last_running_count)
        {
            tray.set_icon(&app_icon(badge));
            tray.set_tooltip(&format!("FRPDesk — {running} 个实例运行中"));
            tray.set_menu(&build_tray_menu(running));
            self.last_icon_badge = badge;
            self.last_running_count = running;
        }
    }

    fn process_events(&mut self) {
        let mut release_msgs = Vec::new();
        if let Some(rx) = &self.release_rx {
            while let Ok(msg) = rx.try_recv() {
                release_msgs.push(msg);
            }
        }
        for msg in release_msgs {
            match msg {
                ReleaseBgMsg::Fetched(res) => {
                    self.fetching_releases = false;
                    self.release_rx = None;
                    match res {
                        Ok(list) => {
                            if self.selected_release_tag.is_empty()
                                && let Some(first) =
                                    list.iter().find(|r| !r.prerelease).or(list.first())
                            {
                                self.selected_release_tag = first.tag_name.clone();
                            }
                            let count = list.len();
                            self.available_releases = list;
                            self.notify(Tone::Success, format!("已获取 {count} 个可用 FRPC 版本"));
                        }
                        Err(err) => {
                            self.release_error = Some(err.clone());
                            self.notify(Tone::Danger, err);
                        }
                    }
                }
                ReleaseBgMsg::Progress {
                    version,
                    downloaded,
                    total,
                } => {
                    self.download_status = Some((version, downloaded, total));
                }
                ReleaseBgMsg::Finished { version, result } => {
                    self.download_status = None;
                    self.release_rx = None;
                    match result {
                        Ok(outcome) => {
                            self.config.frpc_binary_path.clear();
                            self.config.managed_frpc_version = version.clone();
                            self.save_config();
                            self.refresh_binary_status();
                            let verify_note = if outcome.sha256_verified {
                                "（SHA-256 已校验）"
                            } else {
                                "（无官方校验文件）"
                            };
                            let msg = format!(
                                "已通过 {} 下载并启用 FRPC v{version}{verify_note}",
                                outcome.source_label
                            );
                            self.manager.push_global(LogLevel::Info, msg.clone());
                            self.notify(Tone::Success, msg);
                        }
                        Err(err) => {
                            self.release_error = Some(err.clone());
                            self.notify(Tone::Danger, err);
                        }
                    }
                }
            }
        }

        let mut update_msgs = Vec::new();
        if let Some(rx) = &self.update_rx {
            while let Ok(msg) = rx.try_recv() {
                update_msgs.push(msg);
            }
        }
        for msg in update_msgs {
            match msg {
                UpdateBgMsg::Checked { silent, result } => {
                    self.checking_update = false;
                    self.update_rx = None;
                    match result {
                        Ok(res) => {
                            self.config.last_update_check_ts = res.checked_at_ts;
                            self.config.last_update_check_source = res.source_label.clone();
                            self.save_config();
                            self.update_error = None;
                            if let Some(latest) = res.latest {
                                let ver = latest.version.clone();
                                self.available_update = Some(latest);
                                if !silent || self.config.notify_updates {
                                    self.notify(
                                        Tone::Accent,
                                        format!(
                                            "发现新版本 FRPDesk v{ver}（来源：{}）",
                                            res.source_label
                                        ),
                                    );
                                }
                                self.manager.push_global(
                                    LogLevel::Info,
                                    format!(
                                        "发现新版本 FRPDesk v{ver}（来源：{}）",
                                        res.source_label
                                    ),
                                );
                            } else {
                                self.available_update = None;
                                if !silent {
                                    self.notify(
                                        Tone::Success,
                                        format!("已是最新版本 v{}", res.current_version),
                                    );
                                }
                            }
                        }
                        Err(err) => {
                            if !silent {
                                self.update_error = Some(err.clone());
                                self.notify(Tone::Danger, err);
                            } else {
                                self.manager.push_global(LogLevel::Warn, err);
                            }
                        }
                    }
                }
                UpdateBgMsg::Progress {
                    version,
                    downloaded,
                    total,
                } => {
                    self.update_download_status = Some((version, downloaded, total));
                }
                UpdateBgMsg::Finished { version, result } => {
                    self.update_download_status = None;
                    self.update_rx = None;
                    match result {
                        Ok(outcome) => {
                            let verify_note = if outcome.sha256_verified {
                                "（SHA-256 已校验）"
                            } else {
                                "（无校验文件）"
                            };
                            let msg = format!(
                                "已通过 {} 下载更新包 v{version}{verify_note}，请点击「打开安装包」安装",
                                outcome.source_label
                            );
                            self.downloaded_update_path = Some(outcome.path);
                            self.manager.push_global(LogLevel::Info, msg.clone());
                            self.notify(Tone::Success, msg);
                        }
                        Err(err) => {
                            self.update_error = Some(err.clone());
                            self.notify(Tone::Danger, err);
                        }
                    }
                }
            }
        }

        let events = self.manager.drain_events();
        for ev in events {
            match ev {
                FrpEvent::ReloadFinished { ok, message, .. } => {
                    self.notify(if ok { Tone::Success } else { Tone::Warning }, message);
                }
                FrpEvent::ProbeFinished(res) => {
                    self.probes.insert(res.proxy_id.clone(), res);
                }
                FrpEvent::StateChanged {
                    error: Some(err), ..
                } => {
                    self.notify(Tone::Danger, err);
                }
                _ => {}
            }
        }

        // Poll /api/status every 3 seconds for running instances.
        if self.last_poll.elapsed() >= Duration::from_secs(3) {
            self.last_poll = Instant::now();
            for inst in &self.config.instances {
                if self.manager.runtime(&inst.id).state == ProcessState::Running {
                    self.manager.refresh_status(inst);
                }
            }
        }
    }

    fn main_window_options(&self) -> Options {
        let (light, dark) = build_themes(self.config.accent);
        Options::new("FRPDesk")
            .app_id(APP_ID)
            .size(1120, 740)
            .min_size(640, 500)
            .centered()
            .integrated_title_bar(true)
            .icon(app_icon(self.last_icon_badge))
            .appearance(appearance_from_mode(self.config.theme_mode))
            .themes(light, dark)
    }
}

impl App for FrpDeskApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        // Apply theme updates cleanly when user switches mode or accent.
        if self.theme_dirty {
            self.theme_dirty = false;
            let (light, dark) = build_themes(self.config.accent);
            ui.set_themes(light, dark);
            ui.set_appearance(appearance_from_mode(self.config.theme_mode));
        }

        // Handle pending sheet open / close requests.
        if std::mem::take(&mut self.sheet_open_pending) {
            ui.open_dialog("main-sheet");
        }
        if std::mem::take(&mut self.sheet_close_pending) {
            ui.close_dialog("main-sheet");
        }

        // Handle file dialog completions.
        if let Some(paths) = ui
            .file_dialog_result("import-toml")
            .map(<[std::path::PathBuf]>::to_vec)
            && let Some(path) = paths.first()
        {
            self.import_toml_file(path);
        }
        if let Some(paths) = ui
            .file_dialog_result("pick-frpc-bin")
            .map(<[std::path::PathBuf]>::to_vec)
            && let Some(path) = paths.first()
        {
            self.config.frpc_binary_path = path.display().to_string();
            self.save_config();
            self.refresh_binary_status();
            self.notify(Tone::Success, "已更新 FRPC 路径");
        }
        if let Some(paths) = ui
            .file_dialog_result("export-logs")
            .map(<[std::path::PathBuf]>::to_vec)
            && let Some(path) = paths.first()
        {
            self.export_logs_to_file(path);
        }

        // Render queued toasts.
        let toasts = std::mem::take(&mut self.toasts);
        for t in toasts {
            ui.toast(t.text).key(t.id).tone(t.tone);
        }

        // Main responsive shell + active page.
        views::shell::render(ui, self);

        // Slide-out right sheets for editors and per-instance logs.
        views::sheets::render(ui, self);

        // Confirm delete dialogs.
        if self.pending_delete_instance.is_some() {
            ui.open_dialog("confirm-del-instance");
        }
        if let Some((id, name)) = self.pending_delete_instance.clone() {
            let dlg = ui
                .alert_dialog("confirm-del-instance", format!("删除实例「{name}」？"))
                .description("该实例下的所有隧道配置也会一并移除，此操作无法撤销。")
                .confirm("删除")
                .danger();
            if dlg.confirmed() {
                self.manager.stop_instance(&id, &name);
                self.config.instances.retain(|i| i.id != id);
                self.save_config();
                self.pending_delete_instance = None;
                self.notify(Tone::Neutral, format!("已删除实例「{name}」"));
            } else if ui.dialog_dismissed("confirm-del-instance") {
                self.pending_delete_instance = None;
            }
        }

        if self.pending_delete_proxy.is_some() {
            ui.open_dialog("confirm-del-proxy");
        }
        if let Some((inst_id, proxy_id, proxy_name)) = self.pending_delete_proxy.clone() {
            let dlg = ui
                .alert_dialog("confirm-del-proxy", format!("删除隧道「{proxy_name}」？"))
                .description("删除后如实例正在运行，需要热重载或重启实例生效。")
                .confirm("删除")
                .danger();
            if dlg.confirmed() {
                if let Some(inst) = self.config.instances.iter_mut().find(|i| i.id == inst_id) {
                    inst.proxies.retain(|p| p.id != proxy_id);
                }
                self.save_config();
                self.pending_delete_proxy = None;
                self.notify(Tone::Neutral, format!("已删除隧道「{proxy_name}」"));
            } else if ui.dialog_dismissed("confirm-del-proxy") {
                self.pending_delete_proxy = None;
            }
        }
    }

    fn update(&mut self, app: &mut AppControl<'_>) {
        if self.quitting {
            self.manager.stop_all();
            app.quit();
            return;
        }

        if self.ui_waker.is_none() {
            self.ui_waker = Some(app.waker());
        }
        self.process_events();
        self.sync_tray(app.waker());

        // Auto-check updates once every 24h when enabled.
        if !self.auto_update_triggered {
            self.auto_update_triggered = true;
            if self.config.auto_check_updates
                && updater::now_unix_secs().saturating_sub(self.config.last_update_check_ts)
                    >= 86_400
            {
                self.check_for_update(app.waker(), true);
            }
        }

        // Handle second launch activations -> focus main window.
        if let Some(single) = &self.single {
            let activated = single.activations().count() > 0;
            if activated {
                if !app.windows().contains(&Window::MAIN) {
                    app.open_window(Window::MAIN, self.main_window_options());
                } else {
                    app.focus_window(Window::MAIN);
                }
            }
        }

        // Handle tray icon clicks & menu items.
        let events: Vec<TrayEvent> = self.tray.iter().flat_map(Tray::events).collect();
        for ev in events {
            match ev {
                TrayEvent::Clicked => {
                    if app.is_window_visible(Window::MAIN) {
                        app.hide_window(Window::MAIN);
                    } else if app.windows().contains(&Window::MAIN) {
                        app.focus_window(Window::MAIN);
                    } else {
                        app.open_window(Window::MAIN, self.main_window_options());
                    }
                }
                TrayEvent::Menu(id) => match id.as_str() {
                    "open" => {
                        if app.windows().contains(&Window::MAIN) {
                            app.focus_window(Window::MAIN);
                        } else {
                            app.open_window(Window::MAIN, self.main_window_options());
                        }
                    }
                    "start_all" => self.start_all(),
                    "stop_all" => self.stop_all(),
                    "quit" => {
                        self.quitting = true;
                        self.manager.stop_all();
                        app.quit();
                        return;
                    }
                    _ => {}
                },
                _ => {}
            }
        }

        // If user closed the window and close_to_tray is off (or no tray available), exit cleanly.
        if app.windows().is_empty() && (!self.config.close_to_tray || self.tray.is_none()) {
            self.manager.stop_all();
            app.quit();
        }
    }

    fn close_requested(&mut self, _window: Window) -> bool {
        if !self.config.close_to_tray || self.tray.is_none() {
            self.quitting = true;
            self.manager.stop_all();
        }
        true
    }
}

fn build_tray_menu(running: usize) -> TrayMenu {
    let status = if running > 0 {
        format!("运行中：{running} 个实例")
    } else {
        "未运行".to_string()
    };
    TrayMenu::new()
        .item(TrayItem::new("open", format!("打开 FRPDesk（{status}）")))
        .separator()
        .item(TrayItem::new("start_all", "全部启动"))
        .item(TrayItem::new("stop_all", "全部停止"))
        .separator()
        .item(TrayItem::new("quit", "退出"))
}
