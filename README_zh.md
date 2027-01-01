<div align="center">

<img src="assets/icon.png" width="112" alt="FRPDesk logo" />

<h1>FRPDesk</h1>

<p>基于 Rust 与 CPUI 构建的轻量级跨平台 FRP 客户端。简单易用、开源、无广告。</p>

<p><a href="README.md">English</a> · <strong>简体中文</strong></p>

<p align="center"><a href="https://github.com/OriginZero/frp-desk/releases"><img src="https://img.shields.io/github/v/release/OriginZero/frp-desk?include_prereleases&style=flat-square&color=ea580c" alt="release" /></a>&nbsp;<a href="https://github.com/OriginZero/frp-desk/releases"><img src="https://img.shields.io/github/downloads/OriginZero/frp-desk/total?style=flat-square&color=16a34a" alt="downloads" /></a>&nbsp;<a href="#开源协议"><img src="https://img.shields.io/badge/license-GPL--3.0-f97316?style=flat-square" alt="license" /></a>&nbsp;<a href="https://github.com/OriginZero/frp-desk/actions"><img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-2563eb?style=flat-square" alt="platforms" /></a></p>

</div>

---

<p align="center">
  <img src="assets/preview.png" width="880" alt="FRPDesk 界面预览" />
</p>

## 功能特性（Features）

- **纯 CPU 原生渲染**：基于 [CPUI](https://github.com/DEEIX-AI/cpui)，无需 GPU 上下文或 WebView 运行时，低内存占用、启动迅速。
- **多实例管理**：同时配置并运行多个独立的 `frpc` 实例，分别连接不同 `frps` 服务器。
- **可视化隧道管理**：支持 `TCP`、`UDP`、`HTTP`、`HTTPS`、`STCP`、`XTCP`、`SUDP`，提供搜索筛选、一键复制公网地址、本地 TCP 端口延迟探测及热重载。
- **`frpc` 内核管理与国内 CDN 加速**：支持拉取官方 `fatedier/frp` Release、多版本切换与删除；提供「自动 / GitHub 直连 / 加速代理」线路及 `gh-proxy.com`、`gh-proxy.org`、`ghproxy.net`、`ghfast.top` 与自定义前缀回退，下载后校验官方 `frp_sha256_checksums.txt`。
- **实时日志与告警**：虚拟化自动滚底日志列表，支持按级别/关键词筛选、连接错误高亮、清空与导出。
- **多语言与桌面级集成**：默认根据系统区域自动检测语言（`简体中文` / `English`，设置页实时切换）、系统托盘与运行/异常状态角标、单实例锁、跨平台开机自启、浅色/深色/跟随系统主题与 5 套强调色；全平台统一配置目录 `~/.frpdesk/`。

## 下载安装（Download）

前往 [GitHub Releases](https://github.com/OriginZero/frp-desk/releases) 下载对应平台安装包：

- **Windows (x64)**：`.zip` 便携版、`-setup.exe`（NSIS 安装器）、`.msi`（WiX 安装包）
- **macOS (Apple Silicon & Intel)**：`.dmg`、`.tar.gz`
- **Linux (x64, glibc 2.28+)**：`.AppImage`、`.deb`、`.tar.gz`

所有发行包均附带 `SHA256SUMS.txt` 校验文件。

## 使用说明（Usage）

1. 启动 **FRPDesk**。
2. 在 **设置 → frpc 内核与版本管理** 中下载官方 `frpc`（国内环境可选择加速代理），或手动指定本地 `frpc` 路径。
3. 在 **配置** 页面新建服务器配置，或导入已有的 `frpc.toml`。
4. 在 **隧道** 页面新增并启用代理规则，在 **概览** 页面一键启动（运行中修改隧道会通过本地 `webServer` 自动热重载）。
5. 所有配置、运行时 TOML、日志和托管内核统一保存在 `~/.frpdesk/`（Windows 为 `%USERPROFILE%\.frpdesk`）。

## 从源码构建（Build from source）

需要 **Rust 1.89+**。

```bash
git clone https://github.com/OriginZero/frp-desk.git
cd frp-desk

# 运行核心单元测试
cargo test -p frp-core

# 开发运行
cargo run -p frp-desk

# 发布构建
cargo build --release -p frp-desk
```

> **Windows 提示**：使用 `x86_64-pc-windows-msvc` 需安装 Visual Studio C++ 生成工具（包含 `link.exe`）。

## 支持与反馈（Support）

- 问题反馈与建议：[GitHub Issues](https://github.com/OriginZero/frp-desk/issues)
- 版本更新与预发布记录：[GitHub Releases](https://github.com/OriginZero/frp-desk/releases)

## 参考项目

- [fatedier/frp](https://github.com/fatedier/frp)
- [DEEIX-AI/cpui](https://github.com/DEEIX-AI/cpui)
- [luckjiawei/frpc-desktop](https://github.com/luckjiawei/frpc-desktop)
- [concord-net/FlClash](https://github.com/concord-net/FlClash)

## 开源协议（License）

[GPL-3.0 license](https://www.gnu.org/licenses/gpl-3.0.html)
