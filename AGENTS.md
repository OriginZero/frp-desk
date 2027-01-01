# 项目约束与规范（FRPDesk）

## 版本与发布规则

1. **正式版本（Release）**
   - Git 标签格式：`vMAJOR.MINOR.PATCH`（例如 `v0.1.0`）
   - 同步更新根 `Cargo.toml` 的 `[workspace.package].version`（遵守 SemVer 3 段格式，不把日期段写进 `Cargo.toml`）。
2. **预发布版本（Pre-release）**
   - 推荐格式：`vMAJOR.MINOR.PATCH.YYYYMMDD`（例如 `v0.0.1.20270101`）
   - 也兼容标准 SemVer 预发布格式：`vMAJOR.MINOR.PATCH-<label>`（例如 `v0.1.0-rc.1`）
   - `v0.0.*`、带 `-<label>` 后缀、以及带 4 段 8 位日期 `.YYYYMMDD` 的标签都会被 [`.github/workflows/release.yml`](.github/workflows/release.yml) 自动标记为 GitHub **Pre-release**。
3. **打包兼容性约束**
   - GitHub Tag 与发布包文件名保留完整版本号（例如 `frp-desk_0.0.1.20270101_windows_amd64.msi`）。
   - **Windows WiX MSI** 的 `Version` 字段只接受 `<= 65535` 的数字段，流水线会自动剥离 `-<label>` 和第 4 段 `.YYYYMMDD`，仅传入 3 段 `MAJOR.MINOR.PATCH`（如 `0.0.1`）。
   - 发布前需通过 `cargo fmt --all -- --check`、`cargo test -p frp-core` 和 `cargo check --workspace`。

## 配置目录约定

- 所有平台（Windows / macOS / Linux）统一使用用户主目录下的 `~/.frpdesk/`：
  - `config.json`（应用配置）
  - `runtime/`（各实例生成的 `frpc.toml`）
  - `logs/`（日志目录）
  - `bin/`（托管下载的 `frpc` 多版本内核）
- 系统开机自启注册项除外，必须遵循各操作系统规范位置（Windows `HKCU\...\Run`、macOS `~/Library/LaunchAgents/`、Linux `~/.config/autostart/`）。
