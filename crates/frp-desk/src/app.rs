use std::collections::{HashMap, HashSet};
use std::fs;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use cpui::{App, AppControl, Bitmap, Options, Tone, Ui, Waker, Window};
use cpui_desktop::{SingleInstance, Tray, TrayEvent, TrayItem, TrayMenu};
use frp_core::{
    AppConfig, AppUpdateRelease, BundleDraftItem, ConfigStore, DownloadOptions, FrpEvent,
    FrpManager, FrpRelease, InstallOutcome, InstalledFrpc, InstanceConfig, LogLevel,
    MAX_RECONNECT_ATTEMPTS, ProbeResult, ProcessState, ProxyConfig, ProxyType, ResolvedLanguage,
    TemplateCategory, TrafficRate, TrafficTracker, UpdateCheckResult, UpdateDownloadOutcome,
    autostart, build_bundle_draft_items, find_template, import_frpc_toml, reconnect_delay_secs,
    release, updater,
};

use crate::APP_ID;
use crate::i18n;
use crate::icon::{IconBadge, app_icon, logo_bitmap};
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProxyEditorTab {
    Templates,
    Custom,
}

#[derive(Debug, Clone)]
pub struct ProxyBundleState {
    pub template_id: String,
    pub prefix: String,
    pub local_ip: String,
    pub enabled: bool,
    pub use_encryption: bool,
    pub use_compression: bool,
    pub items: Vec<BundleDraftItem>,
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
        tab: ProxyEditorTab,
        template_cat: TemplateCategory,
        selected_template_id: String,
        bundle: Option<ProxyBundleState>,
        draft: ProxyConfig,
        local_port_text: String,
        remote_port_text: String,
        domains_text: String,
    },
    InstanceLogs {
        instance_id: String,
        instance_name: String,
    },
    ErrorDetails,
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
    pub sheet_error: Option<String>,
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
    pub active_lang: ResolvedLanguage,
    lang_dirty: bool,
    pub probes: HashMap<String, ProbeResult>,
    pub public_probes: HashMap<String, ProbeResult>,
    pub server_probes: HashMap<String, ProbeResult>,
    pub probing_keys: HashSet<String>,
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
    auto_start_triggered: bool,
    reconnect_due: HashMap<String, (Instant, u32)>,
    reconnect_attempts: HashMap<String, u32>,
    pub autostart_enabled: bool,
    pub toasts: Vec<ToastMsg>,
    next_toast_id: u64,
    theme_dirty: bool,
    last_poll: Instant,
    pub traffic: TrafficRate,
    traffic_tracker: TrafficTracker,
    last_traffic_poll: Instant,
    traffic_ticker_active: Arc<AtomicBool>,
    last_icon_badge: IconBadge,
    last_running_count: usize,
    ui_waker: Option<Waker>,

    // Desktop integration
    pub logo: Bitmap,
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
        let active_lang = i18n::resolve(config.language);
        let mut manager = FrpManager::new(store.clone());
        manager.push_global(LogLevel::Info, i18n::tr(active_lang).app_ready_log);

        // Automatically remove completed update installers & stale temp downloads.
        let (clear_pending, removed_files) = updater::cleanup_updates_on_startup(
            &store,
            config.pending_update_cleanup.as_ref(),
            env!("CARGO_PKG_VERSION"),
        );
        if clear_pending {
            config.pending_update_cleanup = None;
            let _ = store.save(&config);
        }
        for name in removed_files {
            let msg = match active_lang {
                ResolvedLanguage::ZhCn => format!("已自动清理更新安装包：{name}"),
                ResolvedLanguage::EnUs => format!("Cleaned up update installer: {name}"),
            };
            manager.push_global(LogLevel::Info, msg);
        }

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
            sheet_error: None,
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
            active_lang,
            lang_dirty: false,
            probes: HashMap::new(),
            public_probes: HashMap::new(),
            server_probes: HashMap::new(),
            probing_keys: HashSet::new(),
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
            auto_start_triggered: false,
            reconnect_due: HashMap::new(),
            reconnect_attempts: HashMap::new(),
            autostart_enabled,
            toasts: Vec::new(),
            next_toast_id: 1,
            theme_dirty: false,
            last_poll: Instant::now(),
            traffic: TrafficRate::default(),
            traffic_tracker: TrafficTracker::new(),
            last_traffic_poll: Instant::now(),
            traffic_ticker_active: Arc::new(AtomicBool::new(false)),
            last_icon_badge: IconBadge::Idle,
            last_running_count: 0,
            ui_waker: None,
            logo: logo_bitmap(96),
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

    pub fn lang(&self) -> ResolvedLanguage {
        self.active_lang
    }

    pub fn s(&self) -> &'static i18n::Strings {
        i18n::tr(self.active_lang)
    }

    pub fn mark_language_dirty(&mut self) {
        self.active_lang = i18n::resolve(self.config.language);
        self.lang_dirty = true;
        self.save_config();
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
                        self.s().toast_autostart_on
                    } else {
                        self.s().toast_autostart_off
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
        let msg = match self.active_lang {
            ResolvedLanguage::ZhCn => format!("已切换 FRPC 内核至 v{version}"),
            ResolvedLanguage::EnUs => format!("Switched FRPC kernel to v{version}"),
        };
        self.notify(Tone::Success, msg);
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

    pub fn open_downloaded_update(&mut self) -> bool {
        let Some(path) = self.downloaded_update_path.clone() else {
            return false;
        };
        let exit_for_install = cfg!(target_os = "windows") && updater::is_windows_installer(&path);
        // Record pending cleanup marker before launching so the new version deletes
        // the installer automatically on its first startup (even for same-base pre-releases).
        let prev_marker = self.config.pending_update_cleanup.clone();
        self.config.pending_update_cleanup =
            updater::record_pending_cleanup(&path, env!("CARGO_PKG_VERSION"));
        self.save_config();

        match updater::launch_installer(&path) {
            Ok(()) => {
                if exit_for_install {
                    // Stop child processes and release tray/single-instance lock immediately
                    // after launching so the installer can overwrite the running executable.
                    self.manager.stop_all();
                    self.tray = None;
                    self.single = None;
                    self.quitting = true;
                    if let Some(waker) = &self.ui_waker {
                        waker.wake();
                    }
                    return true;
                }
                false
            }
            Err(e) => {
                self.config.pending_update_cleanup = prev_marker;
                self.save_config();
                self.notify(Tone::Danger, e);
                false
            }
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
                let msg = match self.active_lang {
                    ResolvedLanguage::ZhCn => format!("已移除 FRPC v{version}"),
                    ResolvedLanguage::EnUs => format!("Removed FRPC v{version}"),
                };
                self.notify(Tone::Neutral, msg);
            }
            Err(e) => self.notify(Tone::Danger, e),
        }
    }

    pub fn is_probing_local(&self, proxy_id: &str) -> bool {
        self.probing_keys.contains(proxy_id)
    }

    pub fn is_probing_public(&self, proxy_id: &str) -> bool {
        self.probing_keys.contains(&format!("pub:{proxy_id}"))
    }

    pub fn is_probing_any_server(&self) -> bool {
        self.probing_keys.iter().any(|k| k.starts_with("srv:"))
    }

    pub fn is_probing_any_proxy(&self) -> bool {
        self.probing_keys.iter().any(|k| !k.starts_with("srv:"))
    }

    pub fn clear_public_probes_for(&mut self, instance_id: &str) {
        if let Some(inst) = self.config.instances.iter().find(|i| i.id == instance_id) {
            for p in &inst.proxies {
                self.public_probes.remove(&p.id);
                self.probing_keys.remove(&format!("pub:{}", p.id));
            }
        }
    }

    pub fn probe_proxy(
        &mut self,
        server_addr: &str,
        proxy: &ProxyConfig,
        probe_public: bool,
        waker: Option<Waker>,
    ) {
        if self.probing_keys.insert(proxy.id.clone()) {
            let wake_local = waker.clone();
            self.manager.probe_endpoint_with_notify(
                proxy.id.clone(),
                proxy.local_ip.clone(),
                proxy.local_port,
                800,
                move || {
                    if let Some(w) = wake_local {
                        w.wake();
                    }
                },
            );
        }
        if !probe_public {
            self.public_probes.remove(&proxy.id);
            self.probing_keys.remove(&format!("pub:{}", proxy.id));
            return;
        }
        if let Some((pub_host, pub_port)) = public_probe_target(proxy, server_addr) {
            let pub_key = format!("pub:{}", proxy.id);
            if self.probing_keys.insert(pub_key.clone()) {
                let wake_pub = waker;
                self.manager.probe_endpoint_with_notify(
                    pub_key,
                    pub_host,
                    pub_port,
                    1500,
                    move || {
                        if let Some(w) = wake_pub {
                            w.wake();
                        }
                    },
                );
            }
        }
    }

    pub fn probe_server(&mut self, inst: &InstanceConfig, waker: Option<Waker>) {
        let key = format!("srv:{}", inst.id);
        if !self.probing_keys.insert(key.clone()) {
            return;
        }
        self.manager.probe_endpoint_with_notify(
            key,
            inst.server_addr.clone(),
            inst.server_port,
            1500,
            move || {
                if let Some(w) = waker {
                    w.wake();
                }
            },
        );
    }

    pub fn probe_all_servers(&mut self, waker: Option<Waker>) {
        let instances = self.config.instances.clone();
        for inst in &instances {
            self.probe_server(inst, waker.clone());
        }
    }

    pub fn probe_public_for_instance(&mut self, inst: &InstanceConfig) {
        let waker = self.ui_waker.clone();
        for p in inst.proxies.iter().filter(|p| p.enabled) {
            if let Some((pub_host, pub_port)) = public_probe_target(p, &inst.server_addr) {
                let pub_key = format!("pub:{}", p.id);
                if self.probing_keys.insert(pub_key.clone()) {
                    let wake_pub = waker.clone();
                    self.manager.probe_endpoint_with_notify(
                        pub_key,
                        pub_host,
                        pub_port,
                        1500,
                        move || {
                            if let Some(w) = wake_pub {
                                w.wake();
                            }
                        },
                    );
                }
            }
        }
    }

    fn probe_instance_once(&mut self, inst: &InstanceConfig) {
        let is_running = self.manager.runtime(&inst.id).state == ProcessState::Running;
        let waker = self.ui_waker.clone();
        self.probe_server(inst, waker.clone());
        for p in inst.proxies.iter().filter(|p| p.enabled) {
            self.probe_proxy(&inst.server_addr, p, is_running, waker.clone());
        }
    }

    pub fn start_instance_by_id(&mut self, id: &str) {
        self.reconnect_due.remove(id);
        self.reconnect_attempts.remove(id);
        let Some(inst) = self.config.instances.iter().find(|i| i.id == id).cloned() else {
            return;
        };
        let wake = self.ui_waker.clone();
        match self.manager.start_instance_with_notify(
            &inst,
            &self.config.frpc_binary_path,
            &self.config.managed_frpc_version,
            move || {
                if let Some(w) = &wake {
                    w.wake();
                }
            },
        ) {
            Ok(()) => {
                self.config.mark_instance_running(id);
                self.save_config();
                self.probe_instance_once(&inst);
                let msg = match self.active_lang {
                    ResolvedLanguage::ZhCn => format!("正在启动「{}」", inst.name),
                    ResolvedLanguage::EnUs => format!("Starting \"{}\"", inst.name),
                };
                self.notify(Tone::Success, msg);
            }
            Err(e) => self.notify(Tone::Danger, e),
        }
    }

    pub fn stop_instance_by_id(&mut self, id: &str) {
        self.reconnect_due.remove(id);
        self.reconnect_attempts.remove(id);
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
        self.clear_public_probes_for(id);
        self.config.unmark_instance_running(id);
        self.save_config();
        let msg = match self.active_lang {
            ResolvedLanguage::ZhCn => format!("已停止「{name}」"),
            ResolvedLanguage::EnUs => format!("Stopped \"{name}\""),
        };
        self.notify(Tone::Neutral, msg);
    }

    pub fn restart_instance_by_id(&mut self, id: &str) {
        self.reconnect_due.remove(id);
        self.reconnect_attempts.remove(id);
        let Some(inst) = self.config.instances.iter().find(|i| i.id == id).cloned() else {
            return;
        };
        self.manager.stop_instance(&inst.id, &inst.name);
        self.clear_public_probes_for(&inst.id);
        let wake = self.ui_waker.clone();
        match self.manager.start_instance_with_notify(
            &inst,
            &self.config.frpc_binary_path,
            &self.config.managed_frpc_version,
            move || {
                if let Some(w) = &wake {
                    w.wake();
                }
            },
        ) {
            Ok(()) => {
                self.probe_instance_once(&inst);
                let msg = match self.active_lang {
                    ResolvedLanguage::ZhCn => format!("已重启「{}」使新配置生效", inst.name),
                    ResolvedLanguage::EnUs => {
                        format!("Restarted \"{}\" to apply settings", inst.name)
                    }
                };
                self.notify(Tone::Success, msg);
            }
            Err(e) => self.notify(Tone::Danger, e),
        }
    }

    pub fn start_all(&mut self) {
        self.reconnect_due.clear();
        self.reconnect_attempts.clear();
        let instances = self.config.instances.clone();
        let mut started = 0usize;
        let mut last_err = None;
        for inst in &instances {
            if !matches!(
                self.manager.runtime(&inst.id).state,
                ProcessState::Running | ProcessState::Starting
            ) {
                let wake = self.ui_waker.clone();
                match self.manager.start_instance_with_notify(
                    inst,
                    &self.config.frpc_binary_path,
                    &self.config.managed_frpc_version,
                    move || {
                        if let Some(w) = &wake {
                            w.wake();
                        }
                    },
                ) {
                    Ok(()) => {
                        self.config.mark_instance_running(&inst.id);
                        self.probe_instance_once(inst);
                        started += 1;
                    }
                    Err(e) => last_err = Some(e),
                }
            } else {
                self.config.mark_instance_running(&inst.id);
            }
        }
        if started > 0 {
            self.save_config();
            let msg = match self.active_lang {
                ResolvedLanguage::ZhCn => format!("已启动 {started} 个实例"),
                ResolvedLanguage::EnUs => format!("Started {started} instance(s)"),
            };
            self.notify(Tone::Success, msg);
        } else if let Some(err) = last_err {
            self.notify(Tone::Danger, err);
        }
    }

    pub fn has_pending_reconnects(&self) -> bool {
        !self.reconnect_due.is_empty()
    }

    pub fn stop_all(&mut self) {
        self.reconnect_due.clear();
        self.reconnect_attempts.clear();
        self.public_probes.clear();
        self.probing_keys.retain(|k| !k.starts_with("pub:"));
        self.config.last_running_instances.clear();
        self.save_config();
        self.manager.stop_all();
        self.notify(Tone::Neutral, self.s().toast_all_stopped);
    }

    pub fn reload_instance_by_id(&mut self, id: &str) {
        let Some(inst) = self.config.instances.iter().find(|i| i.id == id).cloned() else {
            return;
        };
        self.manager.reload_instance(&inst);
    }

    pub fn open_new_instance_sheet(&mut self) {
        self.sheet_error = None;
        let admin_port = self.config.next_admin_port();
        let draft = InstanceConfig::new(self.s().new_server_default, "127.0.0.1", 7000, admin_port);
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
        self.sheet_error = None;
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
        self.sheet_error = None;
        let draft = ProxyConfig::new("new-proxy", ProxyType::Tcp, 8080);
        let local_port_text = draft.local_port.to_string();
        let remote_port_text = draft.remote_port.map(|p| p.to_string()).unwrap_or_default();
        let bundle = find_template("sunshine").map(|tmpl| ProxyBundleState {
            template_id: tmpl.id.to_string(),
            prefix: tmpl.default_prefix.to_string(),
            local_ip: tmpl.default_local_ip.to_string(),
            enabled: true,
            use_encryption: tmpl.use_encryption,
            use_compression: tmpl.use_compression,
            items: build_bundle_draft_items(tmpl, self.active_lang),
        });
        self.sheet = ActiveSheet::ProxyEditor {
            instance_id,
            is_new: true,
            tab: ProxyEditorTab::Templates,
            template_cat: TemplateCategory::All,
            selected_template_id: "sunshine".to_string(),
            bundle,
            draft,
            local_port_text,
            remote_port_text,
            domains_text: String::new(),
        };
        self.sheet_open_pending = true;
    }

    pub fn open_edit_proxy_sheet(&mut self, instance_id: &str, proxy_id: &str) {
        self.sheet_error = None;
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
            tab: ProxyEditorTab::Custom,
            template_cat: TemplateCategory::All,
            selected_template_id: String::new(),
            bundle: None,
            draft,
            local_port_text,
            remote_port_text,
            domains_text,
        };
        self.sheet_open_pending = true;
    }

    pub fn open_instance_logs_sheet(&mut self, id: &str) {
        self.sheet_error = None;
        let Some(inst) = self.config.instances.iter().find(|i| i.id == id) else {
            return;
        };
        self.sheet = ActiveSheet::InstanceLogs {
            instance_id: inst.id.clone(),
            instance_name: inst.name.clone(),
        };
        self.sheet_open_pending = true;
    }

    pub fn open_error_details_sheet(&mut self) {
        self.sheet_error = None;
        self.sheet = ActiveSheet::ErrorDetails;
        self.sheet_open_pending = true;
    }

    pub fn import_toml_file(&mut self, path: &std::path::Path) {
        let content = match fs::read_to_string(path) {
            Ok(c) => c,
            Err(e) => {
                let msg = match self.active_lang {
                    ResolvedLanguage::ZhCn => format!("读取文件失败: {e}"),
                    ResolvedLanguage::EnUs => format!("Failed to read file: {e}"),
                };
                self.notify(Tone::Danger, msg);
                return;
            }
        };
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(self.s().imported_profile_default)
            .to_string();
        match import_frpc_toml(stem, &content, self.config.next_admin_port()) {
            Ok(inst) => {
                let count = inst.proxies.len();
                let name = inst.name.clone();
                self.config.instances.push(inst);
                self.save_config();
                let msg = match self.active_lang {
                    ResolvedLanguage::ZhCn => format!("已导入「{name}」({count} 条代理)"),
                    ResolvedLanguage::EnUs => format!("Imported \"{name}\" ({count} proxies)"),
                };
                self.notify(Tone::Success, msg);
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
            Ok(()) => self.notify(Tone::Success, self.s().toast_logs_exported),
            Err(e) => {
                let msg = match self.active_lang {
                    ResolvedLanguage::ZhCn => format!("导出日志失败: {e}"),
                    ResolvedLanguage::EnUs => format!("Failed to export logs: {e}"),
                };
                self.notify(Tone::Danger, msg);
            }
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
                tray.set_tooltip(&format!("FRPDesk — {}", self.s().tray_idle));
                tray.set_menu(&build_tray_menu(0, self.active_lang));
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
            && (badge != self.last_icon_badge
                || running != self.last_running_count
                || self.lang_dirty)
        {
            tray.set_icon(&app_icon(badge));
            let tip = match self.active_lang {
                ResolvedLanguage::ZhCn if running > 0 => {
                    format!("FRPDesk — {running} 个实例运行中")
                }
                ResolvedLanguage::ZhCn => format!("FRPDesk — {}", self.s().tray_idle),
                ResolvedLanguage::EnUs if running > 0 => {
                    format!("FRPDesk — {running} running")
                }
                ResolvedLanguage::EnUs => format!("FRPDesk — {}", self.s().tray_idle),
            };
            tray.set_tooltip(&tip);
            tray.set_menu(&build_tray_menu(running, self.active_lang));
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
                            let msg = match self.active_lang {
                                ResolvedLanguage::ZhCn => {
                                    format!("已获取 {count} 个可用 FRPC 版本")
                                }
                                ResolvedLanguage::EnUs => format!("Loaded {count} FRPC release(s)"),
                            };
                            self.notify(Tone::Success, msg);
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
                            let msg = match self.active_lang {
                                ResolvedLanguage::ZhCn => {
                                    let verify = if outcome.sha256_verified {
                                        "（SHA-256 已校验）"
                                    } else {
                                        "（无官方校验文件）"
                                    };
                                    format!(
                                        "已通过 {} 下载并启用 FRPC v{version}{verify}",
                                        outcome.source_label
                                    )
                                }
                                ResolvedLanguage::EnUs => {
                                    let verify = if outcome.sha256_verified {
                                        " (SHA-256 verified)"
                                    } else {
                                        " (no checksum file)"
                                    };
                                    format!(
                                        "Downloaded & activated FRPC v{version} via {}{verify}",
                                        outcome.source_label
                                    )
                                }
                            };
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
                                let msg = match self.active_lang {
                                    ResolvedLanguage::ZhCn => format!(
                                        "发现新版本 FRPDesk v{ver}（来源：{}）",
                                        res.source_label
                                    ),
                                    ResolvedLanguage::EnUs => format!(
                                        "New version FRPDesk v{ver} available via {}",
                                        res.source_label
                                    ),
                                };
                                if !silent || self.config.notify_updates {
                                    self.notify(Tone::Accent, msg.clone());
                                }
                                self.manager.push_global(LogLevel::Info, msg);
                            } else {
                                self.available_update = None;
                                if !silent {
                                    let msg = match self.active_lang {
                                        ResolvedLanguage::ZhCn => {
                                            format!("已是最新版本 v{}", res.current_version)
                                        }
                                        ResolvedLanguage::EnUs => {
                                            format!("Up to date (v{})", res.current_version)
                                        }
                                    };
                                    self.notify(Tone::Success, msg);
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
                            let msg = match self.active_lang {
                                ResolvedLanguage::ZhCn => {
                                    let verify = if outcome.sha256_verified {
                                        "（SHA-256 已校验）"
                                    } else {
                                        "（无校验文件）"
                                    };
                                    format!(
                                        "已通过 {} 下载更新包 v{version}{verify}，请点击「打开安装包」安装",
                                        outcome.source_label
                                    )
                                }
                                ResolvedLanguage::EnUs => {
                                    let verify = if outcome.sha256_verified {
                                        " (SHA-256 verified)"
                                    } else {
                                        " (no checksum file)"
                                    };
                                    format!(
                                        "Downloaded update v{version} via {}{verify}. Click Open Installer to install.",
                                        outcome.source_label
                                    )
                                }
                            };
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

        let was_running: HashSet<String> = self
            .config
            .instances
            .iter()
            .filter(|inst| self.manager.runtime(&inst.id).state == ProcessState::Running)
            .map(|inst| inst.id.clone())
            .collect();
        let events = self.manager.drain_events();
        let mut just_registered: Vec<(String, String)> = Vec::new();
        for ev in events {
            match ev {
                FrpEvent::Log(entry) => {
                    if entry
                        .message
                        .to_ascii_lowercase()
                        .contains("start proxy success")
                    {
                        just_registered.push((entry.instance_id, entry.message));
                    }
                }
                FrpEvent::ReloadFinished { ok, message, .. } => {
                    self.notify(if ok { Tone::Success } else { Tone::Warning }, message);
                }
                FrpEvent::ProbeFinished(res) => {
                    self.probing_keys.remove(&res.proxy_id);
                    if let Some(id) = res.proxy_id.strip_prefix("srv:") {
                        self.server_probes.insert(id.to_string(), res);
                    } else if let Some(id) = res.proxy_id.strip_prefix("pub:") {
                        self.public_probes.insert(id.to_string(), res);
                    } else {
                        self.probes.insert(res.proxy_id.clone(), res);
                    }
                }
                FrpEvent::StateChanged {
                    instance_id,
                    state: ProcessState::Error,
                    error,
                    ..
                } => {
                    self.clear_public_probes_for(&instance_id);
                    if let Some(err) = error {
                        self.notify(Tone::Danger, err);
                    }
                    self.schedule_reconnect(&instance_id);
                }
                FrpEvent::StateChanged {
                    instance_id,
                    state: ProcessState::Stopped,
                    ..
                } => {
                    self.clear_public_probes_for(&instance_id);
                    self.reconnect_due.remove(&instance_id);
                }
                _ => {}
            }
        }

        // Automatically probe public endpoints once an instance connects (Starting -> Running)
        // or when a proxy logs `start proxy success`.
        let newly_running: Vec<InstanceConfig> = self
            .config
            .instances
            .iter()
            .filter(|inst| {
                self.manager.runtime(&inst.id).state == ProcessState::Running
                    && !was_running.contains(&inst.id)
            })
            .cloned()
            .collect();
        for inst in newly_running {
            self.probe_public_for_instance(&inst);
        }
        for (inst_id, msg) in just_registered {
            let Some(inst) = self
                .config
                .instances
                .iter()
                .find(|i| i.id == inst_id)
                .cloned()
            else {
                continue;
            };
            if self.manager.runtime(&inst_id).state != ProcessState::Running {
                continue;
            }
            for p in inst.proxies.iter().filter(|p| p.enabled) {
                let marker = format!("[{}]", p.name);
                if msg.contains(&marker)
                    && let Some((pub_host, pub_port)) = public_probe_target(p, &inst.server_addr)
                {
                    let pub_key = format!("pub:{}", p.id);
                    if self.probing_keys.insert(pub_key.clone()) {
                        let wake_pub = self.ui_waker.clone();
                        self.manager.probe_endpoint_with_notify(
                            pub_key,
                            pub_host,
                            pub_port,
                            1500,
                            move || {
                                if let Some(w) = wake_pub {
                                    w.wake();
                                }
                            },
                        );
                    }
                }
            }
        }

        // Execute due auto-reconnects.
        let now = Instant::now();
        let due_ids: Vec<(String, u32)> = self
            .reconnect_due
            .iter()
            .filter(|(_, (when, _))| now >= *when)
            .map(|(id, (_, attempt))| (id.clone(), *attempt))
            .collect();
        for (id, attempt) in due_ids {
            self.reconnect_due.remove(&id);
            let Some(inst) = self.config.instances.iter().find(|i| i.id == id).cloned() else {
                continue;
            };
            if !inst.auto_reconnect
                || matches!(
                    self.manager.runtime(&id).state,
                    ProcessState::Running | ProcessState::Starting
                )
            {
                continue;
            }
            let log_msg = match self.active_lang {
                ResolvedLanguage::ZhCn => {
                    format!(
                        "[{}] 自动重连（第 {attempt}/{MAX_RECONNECT_ATTEMPTS} 次）…",
                        inst.name
                    )
                }
                ResolvedLanguage::EnUs => {
                    format!(
                        "[{}] Auto-reconnecting (attempt {attempt}/{MAX_RECONNECT_ATTEMPTS})…",
                        inst.name
                    )
                }
            };
            self.manager.push_global(LogLevel::Warn, log_msg);
            let wake = self.ui_waker.clone();
            if let Err(err) = self.manager.start_instance_with_notify(
                &inst,
                &self.config.frpc_binary_path,
                &self.config.managed_frpc_version,
                move || {
                    if let Some(w) = &wake {
                        w.wake();
                    }
                },
            ) {
                self.notify(Tone::Danger, err);
                self.schedule_reconnect(&id);
            } else {
                self.probe_instance_once(&inst);
            }
        }

        // Reset retry counters once an instance stays running for 30+ seconds.
        let now_secs = updater::now_unix_secs();
        for inst in &self.config.instances {
            let rt = self.manager.runtime(&inst.id);
            if rt.state == ProcessState::Running
                && let Some(started) = rt.started_at
                && now_secs.saturating_sub(started) >= 30
            {
                self.reconnect_attempts.remove(&inst.id);
            }
        }

        // Poll /api/status every 3 seconds for running/starting instances and wake UI on update.
        if self.last_poll.elapsed() >= Duration::from_secs(3) {
            self.last_poll = Instant::now();
            for inst in &self.config.instances {
                if matches!(
                    self.manager.runtime(&inst.id).state,
                    ProcessState::Running | ProcessState::Starting
                ) {
                    let wake = self.ui_waker.clone();
                    self.manager.refresh_status_with_notify(inst, move || {
                        if let Some(w) = wake {
                            w.wake();
                        }
                    });
                }
            }
        }

        // Sample per-process I/O traffic rates every 1s while any instance is running.
        let pids = self.manager.running_pids();
        if pids.is_empty() {
            if self.traffic_ticker_active.swap(false, Ordering::Relaxed) {
                self.traffic_tracker.reset();
                self.traffic = TrafficRate::default();
            }
        } else {
            if !self.traffic_ticker_active.swap(true, Ordering::Relaxed) {
                self.traffic_tracker.reset();
                self.last_traffic_poll = Instant::now();
                self.traffic = self.traffic_tracker.sample_pids(&pids, Instant::now());
                if let Some(waker) = self.ui_waker.clone() {
                    let active = Arc::clone(&self.traffic_ticker_active);
                    thread::spawn(move || {
                        while active.load(Ordering::Relaxed) {
                            thread::sleep(Duration::from_secs(1));
                            if !active.load(Ordering::Relaxed) {
                                break;
                            }
                            waker.wake();
                        }
                    });
                }
            } else if self.last_traffic_poll.elapsed() >= Duration::from_secs(1) {
                let now = Instant::now();
                self.last_traffic_poll = now;
                self.traffic = self.traffic_tracker.sample_pids(&pids, now);
            }
        }
    }

    fn schedule_reconnect(&mut self, instance_id: &str) {
        let Some(inst) = self.config.instances.iter().find(|i| i.id == instance_id) else {
            return;
        };
        if !inst.auto_reconnect {
            return;
        }
        let next_attempt = self
            .reconnect_attempts
            .get(instance_id)
            .copied()
            .unwrap_or(0)
            + 1;
        if next_attempt > MAX_RECONNECT_ATTEMPTS {
            let msg = match self.active_lang {
                ResolvedLanguage::ZhCn => {
                    format!(
                        "[{}] 自动重连已达上限（{MAX_RECONNECT_ATTEMPTS} 次），请检查配置或日志",
                        inst.name
                    )
                }
                ResolvedLanguage::EnUs => {
                    format!(
                        "[{}] Auto-reconnect limit reached ({MAX_RECONNECT_ATTEMPTS}); check config or logs",
                        inst.name
                    )
                }
            };
            self.manager.push_global(LogLevel::Error, msg.clone());
            self.notify(Tone::Danger, msg);
            return;
        }
        let delay = reconnect_delay_secs(next_attempt);
        self.reconnect_attempts
            .insert(instance_id.to_string(), next_attempt);
        self.reconnect_due.insert(
            instance_id.to_string(),
            (Instant::now() + Duration::from_secs(delay), next_attempt),
        );
        let msg = match self.active_lang {
            ResolvedLanguage::ZhCn => {
                format!(
                    "[{}] 将在 {delay}s 后自动重连（第 {next_attempt}/{MAX_RECONNECT_ATTEMPTS} 次）",
                    inst.name
                )
            }
            ResolvedLanguage::EnUs => {
                format!(
                    "[{}] Reconnecting in {delay}s (attempt {next_attempt}/{MAX_RECONNECT_ATTEMPTS})",
                    inst.name
                )
            }
        };
        self.manager.push_global(LogLevel::Warn, msg);
        if let Some(waker) = self.ui_waker.clone() {
            thread::spawn(move || {
                thread::sleep(Duration::from_secs(delay));
                waker.wake();
            });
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
        // Apply theme & locale updates cleanly when changed in Settings.
        if self.theme_dirty {
            self.theme_dirty = false;
            let (light, dark) = build_themes(self.config.accent);
            ui.set_themes(light, dark);
            ui.set_appearance(appearance_from_mode(self.config.theme_mode));
        }
        if self.lang_dirty {
            self.lang_dirty = false;
            ui.set_locale(i18n::cpui_locale(self.active_lang));
            if let Some(tray) = &self.tray {
                let running = self.manager.running_count();
                let tip = match self.active_lang {
                    ResolvedLanguage::ZhCn if running > 0 => {
                        format!("FRPDesk — {running} 个实例运行中")
                    }
                    ResolvedLanguage::ZhCn => format!("FRPDesk — {}", self.s().tray_idle),
                    ResolvedLanguage::EnUs if running > 0 => {
                        format!("FRPDesk — {running} running")
                    }
                    ResolvedLanguage::EnUs => format!("FRPDesk — {}", self.s().tray_idle),
                };
                tray.set_tooltip(&tip);
                tray.set_menu(&build_tray_menu(running, self.active_lang));
            }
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
            self.notify(Tone::Success, self.s().toast_frpc_path_updated);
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
            let s = self.s();
            let title = match self.active_lang {
                ResolvedLanguage::ZhCn => format!("删除实例「{name}」？"),
                ResolvedLanguage::EnUs => format!("Delete instance \"{name}\"?"),
            };
            let dlg = ui
                .alert_dialog("confirm-del-instance", title)
                .description(s.del_instance_desc)
                .confirm(s.delete)
                .danger();
            if dlg.confirmed() {
                self.reconnect_due.remove(&id);
                self.reconnect_attempts.remove(&id);
                self.manager.stop_instance(&id, &name);
                self.config.unmark_instance_running(&id);
                self.config.instances.retain(|i| i.id != id);
                self.save_config();
                self.pending_delete_instance = None;
                let msg = match self.active_lang {
                    ResolvedLanguage::ZhCn => format!("已删除实例「{name}」"),
                    ResolvedLanguage::EnUs => format!("Deleted instance \"{name}\""),
                };
                self.notify(Tone::Neutral, msg);
            } else if ui.dialog_dismissed("confirm-del-instance") {
                self.pending_delete_instance = None;
            }
        }

        if self.pending_delete_proxy.is_some() {
            ui.open_dialog("confirm-del-proxy");
        }
        if let Some((inst_id, proxy_id, proxy_name)) = self.pending_delete_proxy.clone() {
            let s = self.s();
            let title = match self.active_lang {
                ResolvedLanguage::ZhCn => format!("删除隧道「{proxy_name}」？"),
                ResolvedLanguage::EnUs => format!("Delete proxy \"{proxy_name}\"?"),
            };
            let dlg = ui
                .alert_dialog("confirm-del-proxy", title)
                .description(s.del_proxy_desc)
                .confirm(s.delete)
                .danger();
            if dlg.confirmed() {
                if let Some(inst) = self.config.instances.iter_mut().find(|i| i.id == inst_id) {
                    inst.proxies.retain(|p| p.id != proxy_id);
                }
                self.save_config();
                self.pending_delete_proxy = None;
                let msg = match self.active_lang {
                    ResolvedLanguage::ZhCn => format!("已删除隧道「{proxy_name}」"),
                    ResolvedLanguage::EnUs => format!("Deleted proxy \"{proxy_name}\""),
                };
                self.notify(Tone::Neutral, msg);
            } else if ui.dialog_dismissed("confirm-del-proxy") {
                self.pending_delete_proxy = None;
            }
        }
    }

    fn update(&mut self, app: &mut AppControl<'_>) {
        if self.quitting {
            self.traffic_ticker_active.store(false, Ordering::Relaxed);
            self.manager.stop_all();
            app.quit();
            return;
        }

        if self.ui_waker.is_none() {
            self.ui_waker = Some(app.waker());
        }
        self.process_events();
        self.sync_tray(app.waker());

        // Auto-start instances flagged with `auto_start = true` or running on last exit.
        if !self.auto_start_triggered {
            self.auto_start_triggered = true;
            if self.config.prune_last_running() {
                self.save_config();
            }
            self.probe_all_servers(Some(app.waker()));
            let restore = self.config.restore_last_running;
            let to_start: Vec<InstanceConfig> = self
                .config
                .instances
                .iter()
                .filter(|i| {
                    i.auto_start || (restore && self.config.last_running_instances.contains(&i.id))
                })
                .cloned()
                .collect();
            if self.binary_status.is_some() {
                for inst in to_start {
                    let wake = Some(app.waker());
                    if let Err(err) = self.manager.start_instance_with_notify(
                        &inst,
                        &self.config.frpc_binary_path,
                        &self.config.managed_frpc_version,
                        move || {
                            if let Some(w) = &wake {
                                w.wake();
                            }
                        },
                    ) {
                        self.notify(Tone::Danger, err);
                    } else {
                        self.probe_instance_once(&inst);
                    }
                }
            } else if !to_start.is_empty() {
                let msg = match self.active_lang {
                    ResolvedLanguage::ZhCn => {
                        "存在需要自动恢复/连接的实例，但未检测到 FRPC 可执行文件"
                    }
                    ResolvedLanguage::EnUs => {
                        "Auto-start/restored instances configured, but FRPC binary was not found"
                    }
                };
                self.manager.push_global(LogLevel::Warn, msg);
            }
        }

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

fn public_probe_target(proxy: &ProxyConfig, server_addr: &str) -> Option<(String, u16)> {
    match proxy.proxy_type {
        ProxyType::Tcp => {
            let host = server_addr.trim();
            let port = proxy.remote_port?;
            if host.is_empty() || port == 0 {
                None
            } else {
                Some((host.to_string(), port))
            }
        }
        ProxyType::Http => proxy
            .custom_domains
            .iter()
            .map(|d| d.trim())
            .find(|d| !d.is_empty())
            .map(|d| (d.to_string(), 80)),
        ProxyType::Https => proxy
            .custom_domains
            .iter()
            .map(|d| d.trim())
            .find(|d| !d.is_empty())
            .map(|d| (d.to_string(), 443)),
        ProxyType::Udp | ProxyType::Stcp | ProxyType::Xtcp | ProxyType::Sudp => None,
    }
}

fn build_tray_menu(running: usize, lang: ResolvedLanguage) -> TrayMenu {
    let s = i18n::tr(lang);
    let open_label = match lang {
        ResolvedLanguage::ZhCn if running > 0 => {
            format!("打开 FRPDesk（运行中：{running} 个实例）")
        }
        ResolvedLanguage::ZhCn => "打开 FRPDesk（未运行）".to_string(),
        ResolvedLanguage::EnUs if running > 0 => format!("Open FRPDesk ({running} running)"),
        ResolvedLanguage::EnUs => "Open FRPDesk (Stopped)".to_string(),
    };
    TrayMenu::new()
        .item(TrayItem::new("open", open_label))
        .separator()
        .item(TrayItem::new("start_all", s.start_all))
        .item(TrayItem::new("stop_all", s.stop_all))
        .separator()
        .item(TrayItem::new("quit", s.quit))
}
