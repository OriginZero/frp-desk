# FRPDesk

基于 **Rust + CPUI** 的跨平台 `frpc` 桌面客户端骨架。

- **功能参考**：[luckjiawei/frpc-desktop](https://github.com/luckjiawei/frpc-desktop)（多实例管理、分页配置抽屉、隧道管理、连接错误高亮、实时日志、TOML 导入/导出）
- **UI 与交互参考**：[concord-net/FlClash](https://github.com/concord-net/FlClash)（响应式侧边栏/底栏、仪表盘总控卡片、指标卡片、端口延迟探测、浅色/深色与多套强调色主题）
- **UI 实现**：[CPUI](https://cpui.io/zh-cn/) `0.5.0`（纯 CPU 软件渲染，无 GPU/WebView 依赖，支持系统托盘与单实例）
- **核心兼容**：[fatedier/frp](https://github.com/fatedier/frp)（生成与导入标准 `frpc.toml`，对接 `webServer` `/api/status` 与 `/api/reload`）

## 目录结构

```text
frp-desk/
├── Cargo.toml                  # Workspace 与 dev 依赖优化（opt-level = 2）
├── crates/
│   ├── frp-core/               # 无 UI 依赖核心层
│   │   └── src/
│   │       ├── model.rs        # 实例/隧道/传输/主题数据模型
│   │       ├── toml_gen.rs     # frpc.toml 生成与导入（含单元测试）
│   │       ├── storage.rs      # 跨平台配置目录、托管内核目录与 JSON 持久化
│   │       ├── autostart.rs    # 跨平台开机自启（Windows 注册表 / macOS LaunchAgent / Linux .desktop）
│   │       ├── release.rs      # fatedier/frp GitHub Release 自动发现、流式下载与多版本管理
│   │       └── manager.rs      # frpc 子进程守护、日志环形缓冲、Admin API、TCP 探测
│   └── frp-desk/               # CPUI 桌面客户端
│       └── src/
│           ├── main.rs         # SingleInstance + run_in_background 入口
│           ├── icon.rs         # 32x32 程序/托盘图标（运行/待机/异常状态点）
│           ├── theme.rs        # FlClash 风格明暗主题与 5 套强调色
│           ├── app.rs          # FrpDeskApp 状态机、托盘、弹窗、文件对话框
│           └── views/          # shell / dashboard / profiles / proxies / logs / settings / sheets
```

## 已实现功能

- **概览（Dashboard）**：一键全部启动/停止、运行状态卡片、4 格统计指标（运行实例、启用隧道、异常告警、平均本地探测延迟）、实例快捷卡片。
- **配置（Profiles）**：多 `frps` 实例管理、导入 `.toml`、复制配置内容、启停/重载、删除确认弹窗、右侧分页抽屉编辑（基础 / 服务器 / 传输 / 管理接口 / TOML 预览）。
- **隧道（Proxies）**：支持 `TCP` / `UDP` / `HTTP` / `HTTPS` / `STCP` / `XTCP` / `SUDP`、搜索与类型/实例筛选、启用开关（运行中自动热重载）、一键复制公网地址、本地 TCP 端口连通性探测。
- **日志（Logs）**：虚拟化自动滚底列表（最多保留 2,000 行/实例）、全局/单实例切换、级别筛选（INFO/WARN/ERROR）、关键词过滤、清空与导出日志。
- **设置（Settings）**：跟随系统/浅色/深色主题、5 套强调色（靛青/天空蓝/翠绿/紫罗兰/珊瑚橙）、`frpc` **下载线路与国内 CDN 加速代理**（自动 / GitHub 直连 / 加速代理，`gh-proxy.com`、`gh-proxy.org`、`ghproxy.net`、`ghfast.top` 与自定义前缀，自动回退并校验 `frp_sha256_checksums.txt`）、GitHub Release 自动下载与多版本切换/删除、手动路径浏览与检测、关闭到托盘、真实跨平台开机自启、配置目录展示与复制。
- **桌面集成**：单实例锁（`cpui_desktop::SingleInstance`）、系统托盘（`cpui_desktop::Tray`）、跨平台开机自启（Windows `HKCU\...\Run` / macOS `LaunchAgent` / Linux XDG `.desktop`）、Windows 发布版隐藏控制台（`windows_subsystem = "windows"`）、退出时自动终止并回收全部 `frpc` 子进程。
- **CI/CD 打包**：内置 [`.github/workflows/release.yml`](.github/workflows/release.yml)（参考 `frpc-desktop` 三段式 `check` / `build` / `release`、CPUI 桌面分发规范及 `frp` 命名格式），推送符合规则的 `v*` 标签自动构建 Windows / macOS（arm64 & amd64 + `.dmg`）/ Linux 发行包并附带 `SHA256SUMS.txt`。

## 版本规则

详见 [AGENTS.md](AGENTS.md)：
- **正式版**：`vMAJOR.MINOR.PATCH`（如 `v0.1.0`）
- **预发布版**：`vMAJOR.MINOR.PATCH.YYYYMMDDHHMM`（如 `v0.0.2.202701011604`，支持同日多次测试发包），也兼容 `.YYYYMMDD` 与 `-<label>`，CI 自动校验格式并标记为 GitHub **Pre-release**。
- WiX MSI 内部 `Version` 会自动剥离第 4 段时间戳（因为 MSI 数字段上限为 `65535`），产物文件名仍保留完整版本。

## 构建与运行

需要 **Rust 1.89+**。

### Windows
`stable-x86_64-pc-windows-msvc` 需要安装 Visual Studio C++ 生成工具（包含 `link.exe`），或在 PowerShell 中安装 GNU 工具链 + MinGW。

```powershell
# 运行核心单元测试
cargo test -p frp-core

# 开发运行（已配置 dev 依赖 opt-level = 2 以保证 CPU 渲染流畅）
cargo run -p frp-desk

# 发布构建
cargo build --release -p frp-desk
```

### macOS / Linux

```bash
cargo test -p frp-core
cargo run --release -p frp-desk
```

> 说明：
> - **统一配置目录**：Windows（`%USERPROFILE%\.frpdesk`）、macOS（`~/.frpdesk`）、Linux（`~/.frpdesk`）统一存放在用户目录下，内部结构为 `config.json`、`runtime/`、`logs/`、`bin/`。（系统开机自启入口仍遵循各平台规范位置。）
> - 客户端运行时会从「设置」中指定的路径、托管内核目录 `~/.frpdesk/bin/`、系统 `PATH` 或可执行文件同级目录查找 `frpc`（Windows 下优先 `frpc.exe`）。

## 后续可扩展方向

- 如需使用国内镜像下载 `frpc` Release，可在「设置」中增加代理前缀配置
- 支持通过 `cargo-packager` 生成 Windows `.msi`/`.exe` 安装器与 Linux `.deb`/`AppImage`
- 抽象 `TunnelEngine` trait，按需扩展纯 Rust 内核（如 `rfrp-client` 兼容模式）
- 暂不考虑移动端，后续如需扩展可直接复用 `frp-core`
