<div align="center">

<img src="assets/icon.png" width="112" alt="FRPDesk logo" />

<h1>FRPDesk</h1>

<p>A lightweight cross-platform FRP client powered by Rust and CPUI. Simple to use, open source and ad-free.</p>

<p><strong>English</strong> · <a href="README_zh.md">简体中文</a></p>

<p align="center"><a href="https://github.com/OriginZero/frp-desk/releases"><img src="https://img.shields.io/github/v/release/OriginZero/frp-desk?include_prereleases&style=flat-square&color=ea580c" alt="release" /></a>&nbsp;<a href="https://github.com/OriginZero/frp-desk/releases"><img src="https://img.shields.io/github/downloads/OriginZero/frp-desk/total?style=flat-square&color=16a34a" alt="downloads" /></a>&nbsp;<a href="#license"><img src="https://img.shields.io/badge/license-GPL--3.0-f97316?style=flat-square" alt="license" /></a>&nbsp;<a href="https://github.com/OriginZero/frp-desk/actions"><img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-2563eb?style=flat-square" alt="platforms" /></a></p>

</div>

---

<p align="center">
  <img src="assets/preview_en.png" width="880" alt="FRPDesk screenshot" />
</p>

## Features

- **Pure CPU Native UI**: Built with [CPUI](https://github.com/DEEIX-AI/cpui) — no GPU context or WebView runtime required, low memory footprint, fast startup.
- **Multi-Instance Management**: Configure and run multiple independent `frpc` instances against different `frps` servers simultaneously.
- **Visual Tunnel Editor**: Supports `TCP`, `UDP`, `HTTP`, `HTTPS`, `STCP`, `XTCP`, and `SUDP` with search, filtering, one-click endpoint copy, local TCP port latency probe, and hot reload.
- **Managed `frpc` Kernel & CDN Acceleration**: Fetch official `fatedier/frp` releases, switch/remove versions, configure download routes (`Auto` / `GitHub` / `Proxy`) with China CDN proxies (`gh-proxy.com`, `gh-proxy.org`, `ghproxy.net`, `ghfast.top`, or custom prefix), and verify `frp_sha256_checksums.txt`.
- **Live Logs & Diagnostics**: Virtualized auto-scrolling log viewer with level/keyword filtering, error highlighting, clear, and export.
- **Multi-language & Desktop Integration**: Auto-detects OS locale (`Simplified Chinese` / `English`, switchable live in Settings), system tray with live status badge, single-instance lock, cross-platform launch at login, light/dark/system themes with 5 accent presets, and unified `~/.frpdesk/` config directory.

## Download

Download pre-built binaries and installers from [GitHub Releases](https://github.com/OriginZero/frp-desk/releases):

- **Windows (x64)**: `.zip` portable, `-setup.exe` (NSIS), `.msi` (WiX)
- **macOS (Apple Silicon & Intel)**: `.dmg`, `.tar.gz`
- **Linux (x64, glibc 2.28+)**: `.AppImage`, `.deb`, `.tar.gz`

All release assets include `SHA256SUMS.txt` for verification.

## Usage

1. Launch **FRPDesk**.
2. Open **Settings → frpc Kernel & Versions** to download an official `frpc` release (choose a CDN proxy in mainland China if needed) or select a local `frpc` binary.
3. Open **Profiles** to create a server profile or import an existing `frpc.toml`.
4. Add or enable tunnels under **Proxies**, then click **Start** on the **Dashboard** (changes hot-reload automatically via `frpc`'s local `webServer`).
5. All configs, runtime TOMLs, logs, and managed `frpc` binaries are stored in `~/.frpdesk/` (`%USERPROFILE%\.frpdesk` on Windows).

## Build from source

Requires **Rust 1.89+**.

```bash
git clone https://github.com/OriginZero/frp-desk.git
cd frp-desk

# Run core unit tests
cargo test -p frp-core

# Development run
cargo run -p frp-desk

# Release build
cargo build --release -p frp-desk
```

> **Windows note**: `x86_64-pc-windows-msvc` requires Visual Studio C++ Build Tools (`link.exe`).

## Support

- Bug reports & feature requests: [GitHub Issues](https://github.com/OriginZero/frp-desk/issues)
- Pre-release & release notes: [GitHub Releases](https://github.com/OriginZero/frp-desk/releases)

## References

- [fatedier/frp](https://github.com/fatedier/frp)
- [DEEIX-AI/cpui](https://github.com/DEEIX-AI/cpui)
- [luckjiawei/frpc-desktop](https://github.com/luckjiawei/frpc-desktop)
- [concord-net/FlClash](https://github.com/concord-net/FlClash)

## License

[GPL-3.0 license](https://www.gnu.org/licenses/gpl-3.0.html)
