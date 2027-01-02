use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::model::{InstanceConfig, WebServerConfig};
use crate::release::{self, FrpRelease};
use crate::storage::ConfigStore;

const MAX_LOG_LINES: usize = 2000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessState {
    Stopped,
    Starting,
    Running,
    Error,
}

impl ProcessState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Stopped => "已停止",
            Self::Starting => "启动中",
            Self::Running => "运行中",
            Self::Error => "异常",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Warn,
    Error,
}

impl LogLevel {
    pub fn label(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
        }
    }

    pub fn parse_line(line: &str) -> Self {
        let lower = line.to_ascii_lowercase();
        if lower.contains("[e]")
            || lower.contains("error")
            || lower.contains("failed")
            || lower.contains("refused")
            || lower.contains("timeout")
            || lower.contains("login to server failed")
            || lower.contains("异常")
            || lower.contains("失败")
        {
            Self::Error
        } else if lower.contains("[w]") || lower.contains("warn") || lower.contains("警告") {
            Self::Warn
        } else {
            Self::Info
        }
    }
}

#[derive(Debug, Clone)]
pub struct LogEntry {
    pub timestamp: String,
    pub level: LogLevel,
    pub instance_id: String,
    pub instance_name: String,
    pub message: String,
}

#[derive(Debug, Clone, Default)]
pub struct ProxyRuntimeStatus {
    pub name: String,
    pub status: String,
    pub remote_addr: String,
    pub err: String,
}

#[derive(Debug, Clone)]
pub struct InstanceRuntime {
    pub state: ProcessState,
    pub pid: Option<u32>,
    pub has_connection_error: bool,
    pub last_error: Option<String>,
    pub started_at: Option<u64>,
    pub proxies: Vec<ProxyRuntimeStatus>,
}

impl InstanceRuntime {
    pub fn proxy_status(&self, proxy_name: &str) -> Option<&ProxyRuntimeStatus> {
        self.proxies.iter().find(|p| p.name == proxy_name)
    }
}

impl Default for InstanceRuntime {
    fn default() -> Self {
        Self {
            state: ProcessState::Stopped,
            pid: None,
            has_connection_error: false,
            last_error: None,
            started_at: None,
            proxies: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ProbeResult {
    pub proxy_id: String,
    pub ok: bool,
    pub latency_ms: Option<u64>,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub enum FrpEvent {
    StateChanged {
        instance_id: String,
        state: ProcessState,
        pid: Option<u32>,
        error: Option<String>,
    },
    Log(LogEntry),
    StatusUpdated {
        instance_id: String,
        proxies: Vec<ProxyRuntimeStatus>,
    },
    ReloadFinished {
        instance_id: String,
        ok: bool,
        message: String,
    },
    ProbeFinished(ProbeResult),
    ReleasesFetched(Result<Vec<FrpRelease>, String>),
    DownloadProgress {
        version: String,
        downloaded: u64,
        total: u64,
    },
    DownloadFinished {
        version: String,
        result: Result<PathBuf, String>,
    },
}

struct SequencedEvent {
    generation: Option<u64>,
    event: FrpEvent,
}

struct ManagedChild {
    generation: u64,
    child: Child,
}

pub struct FrpManager {
    store: ConfigStore,
    tx: Sender<SequencedEvent>,
    rx: Receiver<SequencedEvent>,
    children: Arc<Mutex<HashMap<String, ManagedChild>>>,
    generations: HashMap<String, u64>,
    runtimes: HashMap<String, InstanceRuntime>,
    logs: HashMap<String, VecDeque<LogEntry>>,
    global_logs: VecDeque<LogEntry>,
}

impl FrpManager {
    pub fn new(store: ConfigStore) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            store,
            tx,
            rx,
            children: Arc::new(Mutex::new(HashMap::new())),
            generations: HashMap::new(),
            runtimes: HashMap::new(),
            logs: HashMap::new(),
            global_logs: VecDeque::new(),
        }
    }

    fn bump_generation(&mut self, instance_id: &str) -> u64 {
        let entry = self.generations.entry(instance_id.to_string()).or_insert(0);
        *entry = entry.wrapping_add(1);
        *entry
    }

    fn current_generation(&self, instance_id: &str) -> u64 {
        self.generations.get(instance_id).copied().unwrap_or(0)
    }

    fn send_global_event(&self, event: FrpEvent) {
        let _ = self.tx.send(SequencedEvent {
            generation: None,
            event,
        });
    }

    pub fn runtime(&self, instance_id: &str) -> InstanceRuntime {
        self.runtimes.get(instance_id).cloned().unwrap_or_default()
    }

    pub fn running_count(&self) -> usize {
        self.runtimes
            .values()
            .filter(|r| matches!(r.state, ProcessState::Running | ProcessState::Starting))
            .count()
    }

    pub fn running_pids(&self) -> Vec<u32> {
        self.runtimes
            .values()
            .filter(|r| matches!(r.state, ProcessState::Running | ProcessState::Starting))
            .filter_map(|r| r.pid)
            .collect()
    }

    pub fn error_count(&self) -> usize {
        self.runtimes
            .values()
            .filter(|r| r.state == ProcessState::Error || r.has_connection_error)
            .count()
    }

    pub fn logs_for(&self, instance_id: Option<&str>) -> Vec<LogEntry> {
        match instance_id {
            Some(id) => self
                .logs
                .get(id)
                .map(|q| q.iter().cloned().collect())
                .unwrap_or_default(),
            None => self.global_logs.iter().cloned().collect(),
        }
    }

    pub fn clear_logs(&mut self, instance_id: Option<&str>) {
        match instance_id {
            Some(id) => {
                if let Some(q) = self.logs.get_mut(id) {
                    q.clear();
                }
            }
            None => self.global_logs.clear(),
        }
    }

    pub fn push_global(&mut self, level: LogLevel, message: impl Into<String>) {
        let entry = LogEntry {
            timestamp: now_hms(),
            level,
            instance_id: String::new(),
            instance_name: "主程序".to_string(),
            message: message.into(),
        };
        push_ring(&mut self.global_logs, entry);
    }

    /// Resolve the `frpc` binary with priority:
    /// 1. User-specified custom path (`configured`)
    /// 2. Active managed version (`managed_version`) under `<config_dir>/bin/`
    /// 3. Latest installed managed version under `<config_dir>/bin/`
    /// 4. System `PATH` or current executable directory
    pub fn resolve_binary_with_store(
        configured: &str,
        managed_version: &str,
        store: &ConfigStore,
    ) -> Option<PathBuf> {
        let trimmed = configured.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            return if p.is_file() { Some(p) } else { None };
        }

        let mv = managed_version.trim();
        if !mv.is_empty() {
            let candidate = store.managed_binary_path(mv);
            if candidate.is_file() {
                return Some(candidate);
            }
        }

        if let Some(first) = release::list_installed(store).into_iter().next() {
            return Some(first.path);
        }

        Self::resolve_binary("")
    }

    /// Resolve the `frpc` binary path from user override or system `PATH`.
    pub fn resolve_binary(configured: &str) -> Option<PathBuf> {
        let trimmed = configured.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if p.is_file() {
                return Some(p);
            }
            return None;
        }

        #[cfg(target_os = "windows")]
        let names = ["frpc.exe", "frpc"];
        #[cfg(not(target_os = "windows"))]
        let names = ["frpc"];

        if let Some(path_var) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&path_var) {
                for name in names {
                    let candidate = dir.join(name);
                    if candidate.is_file() {
                        return Some(candidate);
                    }
                }
            }
        }

        if let Ok(exe) = std::env::current_exe()
            && let Some(dir) = exe.parent()
        {
            for name in names {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }

        None
    }

    /// Fetch recent `fatedier/frp` GitHub Releases on a background thread.
    pub fn fetch_frpc_releases(&self) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = release::fetch_releases();
            let _ = tx.send(SequencedEvent {
                generation: None,
                event: FrpEvent::ReleasesFetched(res),
            });
        });
    }

    /// Download and install a `fatedier/frp` release binary on a background thread.
    pub fn download_frpc_release(&self, rel: FrpRelease) {
        let tx = self.tx.clone();
        let store = self.store.clone();
        let version = rel.version.clone();
        thread::spawn(move || {
            let tx_prog = tx.clone();
            let ver_prog = version.clone();
            let result = release::download_and_install(&store, &rel, move |downloaded, total| {
                let _ = tx_prog.send(SequencedEvent {
                    generation: None,
                    event: FrpEvent::DownloadProgress {
                        version: ver_prog.clone(),
                        downloaded,
                        total,
                    },
                });
            });
            let _ = tx.send(SequencedEvent {
                generation: None,
                event: FrpEvent::DownloadFinished { version, result },
            });
        });
    }

    pub fn start_instance(
        &mut self,
        inst: &InstanceConfig,
        configured_bin: &str,
        managed_version: &str,
    ) -> Result<(), String> {
        self.start_instance_with_notify(inst, configured_bin, managed_version, || {})
    }

    pub fn start_instance_with_notify(
        &mut self,
        inst: &InstanceConfig,
        configured_bin: &str,
        managed_version: &str,
        on_change: impl Fn() + Send + Sync + 'static,
    ) -> Result<(), String> {
        if matches!(
            self.runtime(&inst.id).state,
            ProcessState::Running | ProcessState::Starting
        ) {
            return Ok(());
        }

        let Some(binary) =
            Self::resolve_binary_with_store(configured_bin, managed_version, &self.store)
        else {
            let msg = "未找到 FRPC 可执行文件，请在「设置」中自动下载或指定路径".to_string();
            let rt = self.runtimes.entry(inst.id.clone()).or_default();
            rt.state = ProcessState::Error;
            rt.last_error = Some(msg.clone());
            rt.has_connection_error = true;
            self.push_global(LogLevel::Error, format!("[{}] {}", inst.name, msg));
            return Err(msg);
        };

        let toml_path = self.store.write_instance_toml(inst)?;
        let mut cmd = build_frpc_command(&binary, &toml_path);

        let mut child = cmd.spawn().map_err(|e| {
            let msg = format!("启动 FRPC 失败: {e}");
            let rt = self.runtimes.entry(inst.id.clone()).or_default();
            rt.state = ProcessState::Error;
            rt.last_error = Some(msg.clone());
            rt.has_connection_error = true;
            self.push_global(LogLevel::Error, format!("[{}] {}", inst.name, msg));
            msg
        })?;

        let generation = self.bump_generation(&inst.id);
        let pid = child.id();
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        {
            let mut guard = self.children.lock().unwrap();
            guard.insert(inst.id.clone(), ManagedChild { generation, child });
        }

        let rt = self.runtimes.entry(inst.id.clone()).or_default();
        rt.state = ProcessState::Starting;
        rt.pid = Some(pid);
        rt.has_connection_error = false;
        rt.last_error = None;
        rt.started_at = Some(now_unix_secs());
        rt.proxies.clear();

        self.push_global(
            LogLevel::Info,
            format!(
                "[{}] 已启动 (PID {pid}) -> {}:{}",
                inst.name, inst.server_addr, inst.server_port
            ),
        );

        let id = inst.id.clone();
        let name = inst.name.clone();
        let notifier: Arc<dyn Fn() + Send + Sync> = Arc::new(on_change);
        if let Some(out) = stdout {
            spawn_log_reader(
                out,
                id.clone(),
                name.clone(),
                generation,
                self.tx.clone(),
                false,
                Arc::clone(&notifier),
            );
        }
        if let Some(err) = stderr {
            spawn_log_reader(
                err,
                id.clone(),
                name.clone(),
                generation,
                self.tx.clone(),
                true,
                Arc::clone(&notifier),
            );
        }

        // Background waiter detects unexpected process exits for this exact generation.
        let children = Arc::clone(&self.children);
        let tx = self.tx.clone();
        thread::spawn(move || {
            loop {
                thread::sleep(Duration::from_millis(300));
                let exited = {
                    let mut guard = children.lock().unwrap();
                    match guard.get_mut(&id) {
                        Some(entry) if entry.generation == generation => {
                            match entry.child.try_wait() {
                                Ok(Some(status)) => {
                                    guard.remove(&id);
                                    Some(status)
                                }
                                Ok(None) => None,
                                Err(_) => {
                                    guard.remove(&id);
                                    None
                                }
                            }
                        }
                        _ => break,
                    }
                };
                if let Some(status) = exited {
                    let (state, error) = if status.success() {
                        (ProcessState::Stopped, None)
                    } else {
                        (
                            ProcessState::Error,
                            Some(format!("进程异常退出 ({status})")),
                        )
                    };
                    let _ = tx.send(SequencedEvent {
                        generation: Some(generation),
                        event: FrpEvent::StateChanged {
                            instance_id: id,
                            state,
                            pid: None,
                            error,
                        },
                    });
                    notifier();
                    break;
                }
            }
        });

        Ok(())
    }

    pub fn stop_instance(&mut self, instance_id: &str, instance_name: &str) {
        self.bump_generation(instance_id);
        let managed = {
            let mut guard = self.children.lock().unwrap();
            guard.remove(instance_id)
        };
        if let Some(mut entry) = managed {
            let _ = entry.child.kill();
            let _ = entry.child.wait();
            self.push_global(LogLevel::Info, format!("[{instance_name}] 已停止"));
        }
        self.runtimes
            .insert(instance_id.to_string(), InstanceRuntime::default());
    }

    pub fn stop_all(&mut self) {
        // Bump generations for every known instance so in-flight waiter/log threads
        // cannot overwrite Stopped state or trigger auto-reconnect after Stop All.
        let ids: Vec<String> = self
            .runtimes
            .keys()
            .cloned()
            .chain(self.generations.keys().cloned())
            .collect();
        for id in ids {
            self.bump_generation(&id);
        }
        let children: Vec<(String, ManagedChild)> = {
            let mut guard = self.children.lock().unwrap();
            guard.drain().collect()
        };
        for (id, mut entry) in children {
            self.bump_generation(&id);
            let _ = entry.child.kill();
            let _ = entry.child.wait();
        }
        // Reset every runtime (including instances already stuck in Error state).
        for rt in self.runtimes.values_mut() {
            *rt = InstanceRuntime::default();
        }
    }

    /// Write latest `frpc.toml` and trigger `PUT /api/reload` asynchronously.
    pub fn reload_instance(&mut self, inst: &InstanceConfig) {
        if let Err(e) = self.store.write_instance_toml(inst) {
            self.send_global_event(FrpEvent::ReloadFinished {
                instance_id: inst.id.clone(),
                ok: false,
                message: e,
            });
            return;
        }
        if !inst.web_server.enabled {
            self.send_global_event(FrpEvent::ReloadFinished {
                instance_id: inst.id.clone(),
                ok: false,
                message: "未启用 webServer 管理接口，请重启实例生效".to_string(),
            });
            return;
        }

        let id = inst.id.clone();
        let ws = inst.web_server.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = local_http_request(&ws, "GET", "/api/reload");
            let (ok, message) = match res {
                Ok((code, _)) if (200..300).contains(&code) => (true, "配置热重载成功".to_string()),
                Ok((code, body)) => (false, format!("热重载失败 (HTTP {code}): {}", body.trim())),
                Err(_) => match local_http_request(&ws, "PUT", "/api/reload") {
                    Ok((code, _)) if (200..300).contains(&code) => {
                        (true, "配置热重载成功".to_string())
                    }
                    Ok((code, body)) => {
                        (false, format!("热重载失败 (HTTP {code}): {}", body.trim()))
                    }
                    Err(e) => (false, format!("连接管理接口失败: {e}")),
                },
            };
            let _ = tx.send(SequencedEvent {
                generation: None,
                event: FrpEvent::ReloadFinished {
                    instance_id: id,
                    ok,
                    message,
                },
            });
        });
    }

    /// Poll `GET /api/status` on a running instance without blocking the UI.
    pub fn refresh_status(&self, inst: &InstanceConfig) {
        self.refresh_status_with_notify(inst, || {});
    }

    /// Poll `GET /api/status` and call `on_done` so the UI host refreshes immediately.
    pub fn refresh_status_with_notify(
        &self,
        inst: &InstanceConfig,
        on_done: impl FnOnce() + Send + 'static,
    ) {
        if !inst.web_server.enabled
            || !matches!(
                self.runtime(&inst.id).state,
                ProcessState::Running | ProcessState::Starting
            )
        {
            return;
        }
        let id = inst.id.clone();
        let generation = self.current_generation(&inst.id);
        let ws = inst.web_server.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            if let Ok((code, body)) = local_http_request(&ws, "GET", "/api/status")
                && (200..300).contains(&code)
            {
                let proxies = parse_status_json(&body);
                let _ = tx.send(SequencedEvent {
                    generation: Some(generation),
                    event: FrpEvent::StatusUpdated {
                        instance_id: id,
                        proxies,
                    },
                });
                on_done();
            }
        });
    }

    /// Probe a local TCP service endpoint for connectivity and latency.
    pub fn probe_local(&self, proxy_id: String, host: String, port: u16) {
        self.probe_local_with_notify(proxy_id, host, port, || {});
    }

    /// Probe a local TCP service endpoint and invoke `on_done` after sending the result event
    /// so UI hosts can wake immediately.
    pub fn probe_local_with_notify(
        &self,
        proxy_id: String,
        host: String,
        port: u16,
        on_done: impl FnOnce() + Send + 'static,
    ) {
        self.probe_endpoint_with_notify(proxy_id, host, port, 800, on_done);
    }

    /// Probe any TCP endpoint (local or public) with a configurable timeout in milliseconds.
    pub fn probe_endpoint_with_notify(
        &self,
        key: String,
        host: String,
        port: u16,
        timeout_ms: u64,
        on_done: impl FnOnce() + Send + 'static,
    ) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let start = Instant::now();
            let addr_str = format_host_port(&host, port);
            let result = match addr_str.to_socket_addrs() {
                Ok(addrs) => {
                    let mut last_err = None;
                    let mut connected = None;
                    for addr in addrs {
                        match TcpStream::connect_timeout(&addr, Duration::from_millis(timeout_ms)) {
                            Ok(stream) => {
                                connected = Some(stream);
                                break;
                            }
                            Err(e) => last_err = Some(e),
                        }
                    }
                    match connected {
                        Some(stream) => Ok(stream),
                        None => Err(last_err.unwrap_or_else(|| {
                            std::io::Error::new(std::io::ErrorKind::InvalidInput, "无法解析地址")
                        })),
                    }
                }
                Err(e) => Err(e),
            };
            let elapsed = start.elapsed().as_millis() as u64;
            let event = match result {
                Ok(_) => FrpEvent::ProbeFinished(ProbeResult {
                    proxy_id: key,
                    ok: true,
                    latency_ms: Some(elapsed.max(1)),
                    detail: "端口可达".to_string(),
                }),
                Err(e) => FrpEvent::ProbeFinished(ProbeResult {
                    proxy_id: key,
                    ok: false,
                    latency_ms: None,
                    detail: format!("超时: {e}"),
                }),
            };
            let _ = tx.send(SequencedEvent {
                generation: None,
                event,
            });
            on_done();
        });
    }

    /// Drain background events; drops stale instance events from superseded runs.
    pub fn drain_events(&mut self) -> Vec<FrpEvent> {
        let mut out = Vec::new();
        while let Ok(seq) = self.rx.try_recv() {
            if let Some(ev_gen) = seq.generation {
                let target_id = match &seq.event {
                    FrpEvent::StateChanged { instance_id, .. }
                    | FrpEvent::StatusUpdated { instance_id, .. } => Some(instance_id.as_str()),
                    FrpEvent::Log(entry) => Some(entry.instance_id.as_str()),
                    _ => None,
                };
                if let Some(id) = target_id
                    && self.current_generation(id) != ev_gen
                {
                    continue;
                }
            }
            let ev = seq.event;
            match &ev {
                FrpEvent::StateChanged {
                    instance_id,
                    state,
                    pid,
                    error,
                } => {
                    let rt = self.runtimes.entry(instance_id.clone()).or_default();
                    rt.state = *state;
                    rt.pid = *pid;
                    if let Some(err) = error {
                        rt.last_error = Some(err.clone());
                        rt.has_connection_error = true;
                    }
                    if *state == ProcessState::Stopped {
                        rt.proxies.clear();
                        rt.has_connection_error = false;
                        rt.last_error = None;
                        rt.started_at = None;
                    }
                }
                FrpEvent::Log(entry) => {
                    let buf = self.logs.entry(entry.instance_id.clone()).or_default();
                    push_ring(buf, entry.clone());
                    push_ring(&mut self.global_logs, entry.clone());
                    let lower = entry.message.to_ascii_lowercase();
                    let rt = self.runtimes.entry(entry.instance_id.clone()).or_default();
                    if lower.contains("login to server success")
                        || lower.contains("start proxy success")
                    {
                        if rt.state == ProcessState::Starting {
                            rt.state = ProcessState::Running;
                        }
                        if lower.contains("login to server success") {
                            rt.has_connection_error = false;
                            rt.last_error = None;
                        }
                    } else if entry.level == LogLevel::Error {
                        rt.has_connection_error = true;
                        rt.last_error = Some(entry.message.clone());
                    }
                }
                FrpEvent::StatusUpdated {
                    instance_id,
                    proxies,
                } => {
                    let rt = self.runtimes.entry(instance_id.clone()).or_default();
                    if rt.state == ProcessState::Starting {
                        rt.state = ProcessState::Running;
                    }
                    rt.has_connection_error = proxies.iter().any(|p| !p.err.is_empty());
                    rt.proxies = proxies.clone();
                }
                FrpEvent::ReloadFinished { ok, message, .. } => {
                    self.push_global(
                        if *ok { LogLevel::Info } else { LogLevel::Warn },
                        message.clone(),
                    );
                }
                FrpEvent::ProbeFinished(_)
                | FrpEvent::ReleasesFetched(_)
                | FrpEvent::DownloadProgress { .. }
                | FrpEvent::DownloadFinished { .. } => {}
            }
            out.push(ev);
        }
        out
    }
}

impl Drop for FrpManager {
    fn drop(&mut self) {
        self.stop_all();
    }
}

fn build_frpc_command(binary: &Path, config_path: &Path) -> Command {
    let mut cmd = Command::new(binary);
    cmd.arg("-c")
        .arg(config_path)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(Stdio::null());

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    cmd
}

fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\u{1b}' && chars.peek() == Some(&'[') {
            chars.next();
            for next in chars.by_ref() {
                if ('@'..='~').contains(&next) {
                    break;
                }
            }
            continue;
        }
        out.push(ch);
    }
    out.trim().to_string()
}

fn spawn_log_reader<R: Read + Send + 'static>(
    reader: R,
    instance_id: String,
    instance_name: String,
    generation: u64,
    tx: Sender<SequencedEvent>,
    is_stderr: bool,
    on_change: Arc<dyn Fn() + Send + Sync>,
) {
    thread::spawn(move || {
        let buf = BufReader::new(reader);
        for line in buf.lines().map_while(Result::ok) {
            let cleaned = strip_ansi(&line);
            let trimmed = cleaned.as_str();
            if trimmed.is_empty() {
                continue;
            }
            let level = if is_stderr && LogLevel::parse_line(trimmed) == LogLevel::Info {
                LogLevel::Warn
            } else {
                LogLevel::parse_line(trimmed)
            };
            let _ = tx.send(SequencedEvent {
                generation: Some(generation),
                event: FrpEvent::Log(LogEntry {
                    timestamp: now_hms(),
                    level,
                    instance_id: instance_id.clone(),
                    instance_name: instance_name.clone(),
                    message: trimmed.to_string(),
                }),
            });
            let lower = trimmed.to_ascii_lowercase();
            if level == LogLevel::Error
                || lower.contains("login to server success")
                || lower.contains("start proxy success")
            {
                on_change();
            }
        }
    });
}

fn push_ring(buf: &mut VecDeque<LogEntry>, entry: LogEntry) {
    if buf.len() >= MAX_LOG_LINES {
        buf.pop_front();
    }
    buf.push_back(entry);
}

fn format_host_port(host: &str, port: u16) -> String {
    let trimmed = host.trim();
    let effective = if trimmed.is_empty() {
        "127.0.0.1"
    } else {
        trimmed
    };
    if effective.starts_with('[') && effective.ends_with(']') {
        format!("{effective}:{port}")
    } else if effective.contains(':') {
        format!("[{effective}]:{port}")
    } else {
        format!("{effective}:{port}")
    }
}

fn local_http_request(
    ws: &WebServerConfig,
    method: &str,
    path: &str,
) -> Result<(u16, String), String> {
    let addr = format_host_port(&ws.addr, ws.port);
    let sock_addr = addr
        .to_socket_addrs()
        .map_err(|e| e.to_string())?
        .next()
        .ok_or_else(|| "无效的管理地址".to_string())?;
    let mut stream = TcpStream::connect_timeout(&sock_addr, Duration::from_secs(2))
        .map_err(|e| e.to_string())?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));

    let auth_header = if !ws.user.is_empty() {
        let encoded = base64_encode(format!("{}:{}", ws.user, ws.password).as_bytes());
        format!("Authorization: Basic {encoded}\r\n")
    } else {
        String::new()
    };

    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\n{auth_header}Connection: close\r\nContent-Length: 0\r\n\r\n"
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| e.to_string())?;

    let mut resp = String::new();
    stream
        .read_to_string(&mut resp)
        .map_err(|e| e.to_string())?;

    let (head, body) = resp.split_once("\r\n\r\n").unwrap_or((resp.as_str(), ""));
    let code = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|c| c.parse::<u16>().ok())
        .unwrap_or(500);
    Ok((code, body.to_string()))
}

fn parse_status_json(body: &str) -> Vec<ProxyRuntimeStatus> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(body) else {
        return Vec::new();
    };
    let Some(map) = val.as_object() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (_group, items) in map {
        if let Some(arr) = items.as_array() {
            for item in arr {
                let name = item
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let status = item
                    .get("status")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let remote_addr = item
                    .get("remote_addr")
                    .or_else(|| item.get("remoteAddr"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let err = item
                    .get("err")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                if !name.is_empty() {
                    out.push(ProxyRuntimeStatus {
                        name,
                        status,
                        remote_addr,
                        err,
                    });
                }
            }
        }
    }
    out
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn now_hms() -> String {
    let secs = now_unix_secs() % 86_400;
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    format!("{h:02}:{m:02}:{s:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn strips_ansi_escape_sequences() {
        let raw = "\u{1b}[0m  \u{1b}[1;33m2027-01-01 20:49:37 [W] dial tcp refused\u{1b}[0m";
        assert_eq!(strip_ansi(raw), "2027-01-01 20:49:37 [W] dial tcp refused");
        assert_eq!(strip_ansi("plain message"), "plain message");
    }

    #[test]
    fn parses_log_levels_correctly() {
        assert_eq!(LogLevel::parse_line("[I] proxy started"), LogLevel::Info);
        assert_eq!(LogLevel::parse_line("[W] retry soon"), LogLevel::Warn);
        assert_eq!(LogLevel::parse_line("警告: 延迟偏高"), LogLevel::Warn);
        assert_eq!(
            LogLevel::parse_line("[E] login to server failed: timeout"),
            LogLevel::Error
        );
        assert_eq!(LogLevel::parse_line("连接失败"), LogLevel::Error);
    }

    #[test]
    fn formats_ipv4_ipv6_and_empty_host_port() {
        assert_eq!(format_host_port("127.0.0.1", 8080), "127.0.0.1:8080");
        assert_eq!(format_host_port("", 8080), "127.0.0.1:8080");
        assert_eq!(format_host_port("   ", 22), "127.0.0.1:22");
        assert_eq!(format_host_port("::1", 7400), "[::1]:7400");
        assert_eq!(format_host_port("[::1]", 7400), "[::1]:7400");
        assert_eq!(format_host_port("localhost", 3000), "localhost:3000");
    }

    #[test]
    fn encodes_base64_rfc4648_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"frpdesk:secret"), "ZnJwZGVzazpzZWNyZXQ=");
    }

    #[test]
    fn parses_frpc_status_json_and_lookup() {
        let json = r#"{
            "tcp": [
                {"name": "ssh-home", "status": "running", "remote_addr": "1.2.3.4:6022", "err": ""},
                {"name": "rdp", "status": "start error", "remoteAddr": "1.2.3.4:3389", "err": "port already used"}
            ],
            "https": [
                {"name": "nas", "status": "running", "remote_addr": "nas.example.com", "err": ""}
            ]
        }"#;
        let parsed = parse_status_json(json);
        assert_eq!(parsed.len(), 3);

        let rt = InstanceRuntime {
            state: ProcessState::Running,
            proxies: parsed,
            ..Default::default()
        };
        assert_eq!(rt.proxy_status("ssh-home").unwrap().status, "running");
        assert_eq!(rt.proxy_status("rdp").unwrap().err, "port already used");
        assert_eq!(rt.proxy_status("rdp").unwrap().remote_addr, "1.2.3.4:3389");
        assert!(rt.proxy_status("missing").is_none());
        assert!(parse_status_json("not-json").is_empty());
    }

    #[test]
    fn local_http_request_sends_basic_auth_and_reads_status() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let port = listener.local_addr().unwrap().port();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut req_buf = [0u8; 1024];
            let n = stream.read(&mut req_buf).unwrap();
            let req = String::from_utf8_lossy(&req_buf[..n]).to_string();
            let body =
                r#"{"tcp":[{"name":"ssh","status":"running","remote_addr":":6022","err":""}]}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(resp.as_bytes()).unwrap();
            req
        });

        let ws = WebServerConfig {
            enabled: true,
            addr: "127.0.0.1".to_string(),
            port,
            user: "admin".to_string(),
            password: "pw".to_string(),
        };
        let (code, body) = local_http_request(&ws, "GET", "/api/status").expect("http ok");
        let req = handle.join().unwrap();
        assert_eq!(code, 200);
        assert!(req.contains("GET /api/status HTTP/1.1"));
        assert!(req.contains("Authorization: Basic YWRtaW46cHc="));
        assert_eq!(parse_status_json(&body)[0].name, "ssh");
    }

    #[test]
    fn stop_all_resets_error_runtimes_and_invalidates_stale_events() {
        let store = ConfigStore::from_root(std::env::temp_dir().join("frp-desk-mgr-test-stop"));
        let mut mgr = FrpManager::new(store);
        let gen1 = mgr.bump_generation("inst-a");
        mgr.runtimes.insert(
            "inst-a".to_string(),
            InstanceRuntime {
                state: ProcessState::Error,
                has_connection_error: true,
                last_error: Some("exit code: 1".to_string()),
                ..Default::default()
            },
        );
        // Simulate a delayed exit event emitted before Stop All.
        let _ = mgr.tx.send(SequencedEvent {
            generation: Some(gen1),
            event: FrpEvent::StateChanged {
                instance_id: "inst-a".to_string(),
                state: ProcessState::Error,
                pid: None,
                error: Some("stale crash".to_string()),
            },
        });

        mgr.stop_all();
        let events = mgr.drain_events();
        assert!(events.is_empty(), "stale event must be dropped");
        let rt = mgr.runtime("inst-a");
        assert_eq!(rt.state, ProcessState::Stopped);
        assert!(!rt.has_connection_error);
        assert!(rt.last_error.is_none());
    }

    #[test]
    fn login_success_promotes_starting_to_running_and_clears_error() {
        let store = ConfigStore::from_root(std::env::temp_dir().join("frp-desk-mgr-test-login"));
        let mut mgr = FrpManager::new(store);
        let gen1 = mgr.bump_generation("inst-b");
        mgr.runtimes.insert(
            "inst-b".to_string(),
            InstanceRuntime {
                state: ProcessState::Starting,
                has_connection_error: true,
                last_error: Some("transient warning".to_string()),
                ..Default::default()
            },
        );
        let _ = mgr.tx.send(SequencedEvent {
            generation: Some(gen1),
            event: FrpEvent::Log(LogEntry {
                timestamp: "12:00:00".to_string(),
                level: LogLevel::Info,
                instance_id: "inst-b".to_string(),
                instance_name: "b".to_string(),
                message: "[I] login to server success".to_string(),
            }),
        });
        let _ = mgr.drain_events();
        let rt = mgr.runtime("inst-b");
        assert_eq!(rt.state, ProcessState::Running);
        assert!(!rt.has_connection_error);
        assert!(rt.last_error.is_none());
    }
}
