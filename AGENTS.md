# AGENTS.md

This file is the entry point for AI coding agents working in this repository. Keep it small and actionable: every rule below is concise and reflects the actual layout and constraints of FRPDesk.

## Start Here

Read only the part your change touches. Before modifying an area, inspect its row:

| Change | Read |
| --- | --- |
| Workspace versions, deps, profiles | [Cargo.toml](Cargo.toml) |
| Config models, serialization, defaults | [crates/frp-core/src/model.rs](crates/frp-core/src/model.rs) |
| `frpc.toml` generation and import | [crates/frp-core/src/toml_gen.rs](crates/frp-core/src/toml_gen.rs) |
| Config directory & persistence (`~/.frpdesk/`) | [crates/frp-core/src/storage.rs](crates/frp-core/src/storage.rs) |
| `frpc` subprocess lifecycle, logs, admin API, TCP probes | [crates/frp-core/src/manager.rs](crates/frp-core/src/manager.rs) |
| Official `frp` release downloads, CDN proxies, SHA-256 verification | [crates/frp-core/src/release.rs](crates/frp-core/src/release.rs) |
| App update checker & version comparison | [crates/frp-core/src/updater.rs](crates/frp-core/src/updater.rs) |
| OS launch-at-login integration | [crates/frp-core/src/autostart.rs](crates/frp-core/src/autostart.rs) |
| App state, tray, single-instance, background events | [crates/frp-desk/src/app.rs](crates/frp-desk/src/app.rs), [crates/frp-desk/src/main.rs](crates/frp-desk/src/main.rs) |
| Themes, accent colors, window & tray icon | [crates/frp-desk/src/theme.rs](crates/frp-desk/src/theme.rs), [crates/frp-desk/src/icon.rs](crates/frp-desk/src/icon.rs), [assets/icon.svg](assets/icon.svg) |
| UI pages, navigation shell, slide-out sheets | [crates/frp-desk/src/views/](crates/frp-desk/src/views/) |
| Multi-language i18n (`zh-CN` / `en-US`, auto-detect) | [crates/frp-desk/src/i18n.rs](crates/frp-desk/src/i18n.rs) |
| CI, packaging, release tagging | [.github/workflows/release.yml](.github/workflows/release.yml), [packaging/windows/](packaging/windows/) |
| Bilingual docs | [README.md](README.md), [README_zh.md](README_zh.md) |

## Highest Priority Rules

- Implement explicitly requested, scoped, low-risk changes directly. Ask only when ambiguity, destructive impact, extra authority, or scope expansion could change the outcome.
- The request sets the scope: keep edits surgical, keep scratch files out of the repository, and report unrequested follow-ups in your summary instead of making unrelated refactors.
- Keep `crates/frp-core` completely free of UI dependencies. All UI rendering belongs in `crates/frp-desk` using CPUI (`0.5.0`, pure CPU rendering, no GPU/WebView dependency).
- Keep background I/O (network requests, `frpc` subprocess management, TCP probes, file dialogs) off the UI thread. Always wake the CPUI host via `Waker` after sending background events so the idle window updates promptly.
- Keep `[profile.dev.package."*"] opt-level = 2` in [Cargo.toml](Cargo.toml) so CPU rendering stays smooth in debug builds.
- Keep `rustls` on `ring` (do not switch to `aws-lc-rs`) to avoid introducing CMake/NASM build requirements across platforms.
- Never hardcode `timeout_global` on streaming downloads in [release.rs](crates/frp-core/src/release.rs); use staged timeouts (`timeout_connect`, `timeout_recv_response`, `timeout_per_read`) and `Accept-Encoding: identity` so large downloads do not fail mid-stream.
- Terminate and reap every spawned `frpc` child process on stop and application exit (`Drop` and quit handlers).
- A comment should explain only what the code cannot say; never narrate diffs or leave commented-out code.
- Commits follow Conventional Commits (`feat`, `fix`, `style`, `docs`, `chore`, etc.) in small, logical steps, with no `Co-authored-by` trailer for coding agents.
- Never commit machine-local identifiers: user names, absolute checkout paths, host names, server IPs, credentials, or personal emails. Use `$HOME`, repository-relative paths, or placeholders.
- Keep [README.md](README.md) and [README_zh.md](README_zh.md) in sync when user-facing features, badges, or build steps change.

## Storage & Platform Rules

- Store all application data under `$HOME/.frpdesk/` (`%USERPROFILE%\.frpdesk` on Windows, `~/.frpdesk` on macOS and Linux):
  - `config.json` — application preferences and instance/proxy profiles
  - `runtime/` — generated per-instance `frpc.toml` files
  - `logs/` — persistent log directory
  - `bin/` — locally managed `frpc` binaries by version
- OS autostart entries are the sole exception and must stay in their OS-defined locations (Windows `HKCU\...\Run`, macOS `~/Library/LaunchAgents/`, Linux `~/.config/autostart/`).
- New `AppConfig` fields must carry `#[serde(default)]` to preserve compatibility with existing `config.json` files.
- Keep `assets/icon.svg`, `assets/icon.png`, `assets/icon.ico`, and the procedural SDF renderer in [crates/frp-desk/src/icon.rs](crates/frp-desk/src/icon.rs) visually consistent.

## Versioning & Release Rules

- **Stable release**: Git tag `vMAJOR.MINOR.PATCH` (e.g., `v0.1.0`). Update `[workspace.package].version` in [Cargo.toml](Cargo.toml) using 3-segment SemVer only (never put a timestamp in `Cargo.toml`).
- **Pre-release**: Preferred tag format `vMAJOR.MINOR.PATCH.YYYYMMDDHHMM` (e.g., `v0.0.4.202701011713`) so multiple builds can ship on the same day. Also accepts `vMAJOR.MINOR.PATCH.YYYYMMDD` and SemVer `vMAJOR.MINOR.PATCH-<label>`.
- **Pre-release bump policy**: When publishing a pre-release, judge whether `MAJOR.MINOR.PATCH` needs to bump (e.g., bump `PATCH` for a new user-facing feature or noticeable behavior change; keep `MAJOR.MINOR.PATCH` for follow-up fixes/tweaks on the same pre-release), and always refresh the `YYYYMMDDHHMM` timestamp suffix using the current local time. Keep `[workspace.package].version` in [Cargo.toml](Cargo.toml) aligned with the chosen `MAJOR.MINOR.PATCH`.
- [.github/workflows/release.yml](.github/workflows/release.yml) validates tag format and automatically marks `v0.0.*`, `-<label>`, and `.YYYYMMDD[HHMM]` tags as GitHub **Pre-release**.
- Release tags and artifact filenames keep the full version string (e.g., `frp-desk_0.0.3.202701011700_windows_amd64.msi`). For **Windows WiX MSI**, the pipeline strips `-<label>` and the 4th timestamp segment to 3-segment `MAJOR.MINOR.PATCH` because MSI version fields must be `<= 65535`.

## Verification

Run the checks matching what you changed before committing or tagging a release:

```bash
cargo fmt --all -- --check
cargo test -p frp-core
cargo check --workspace
```

- When a required local linker or toolchain (such as MSVC `link.exe` on Windows) is unavailable, state clearly which check was skipped or where it was executed instead.
- Do not fabricate test results or release artifacts; CI in [.github/workflows/release.yml](.github/workflows/release.yml) runs the full check and multi-platform build matrix.
