<p align="center">
  <img src="assets/logo.png" alt="Sane Windows Logo" width="220" />
</p>

# Sane Windows

**Preview Windows 10/11 tweaks before applying them, capture automatic rollback snapshots, clean gigabytes of developer caches safely, and audit CLI tooling from one native binary.**

<p align="center">
  <a href="https://github.com/DontKwo/sane-windows/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/DontKwo/sane-windows?style=flat-square"></a>
  <a href="https://github.com/DontKwo/sane-windows/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/DontKwo/sane-windows/ci.yml?branch=main&style=flat-square"></a>
  <a href="LICENSE"><img alt="License" src="https://img.shields.io/github/license/DontKwo/sane-windows?style=flat-square"></a>
  <img alt="Platforms" src="https://img.shields.io/badge/platforms-Windows-informational?style=flat-square">
  <a href="https://github.com/DontKwo/sane-windows/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/DontKwo/sane-windows/total?style=flat-square"></a>
</p>

Sane Windows pairs a pure-Rust Windows automation engine (`sane-core`, `sane-cli`) with a Tauri v2 + React 19 Astryx desktop host (`SaneWindows-Windows.exe`). Preview exact Registry, Scheduled Task, Defender, and DNS changes before mutating anything, save timestamped JSON snapshots automatically, and restore previous machine state in one click.

---

## Download

| Platform | Download | How to Install |
| :--- | :--- | :--- |
| **Windows 10 / 11** | [SaneWindows-Windows.exe](https://github.com/DontKwo/sane-windows/releases/latest/download/SaneWindows-Windows.exe) | [Windows Install Steps](docs/INSTALLATION.md#windows) |

---

## Screenshots

<p align="center">
  <img src="assets/screenshots/01_main_dark.png" alt="Sane Windows System Tweaks dark theme" width="760" />
  <img src="assets/screenshots/02_main_light.png" alt="Sane Windows System Tweaks light theme" width="760" />
  <img src="assets/screenshots/07_plan_drawer.png" alt="Planned registry changes drawer" width="760" />
  <img src="assets/screenshots/08_cleanup.png" alt="Disk cleanup target scanner" width="760" />
</p>

---

## Key Features

- Shows exact Registry target, current value, desired value, and `Revert`/`Manual` status for every toggle before applying.
- Captures Registry keys, context menus, telemetry scheduled tasks, Windows Defender exclusions, and DNS adapter state into JSON snapshots for rollback.
- Scans `%TEMP%`, browser caches, `uv`, `pip`, `npm`, `pnpm`, Cargo, Gradle, Go, NuGet, Docker, and WSL in parallel with confirmation gates.
- Probes and updates/installs `git`, `uv`, `python`, `pnpm`, `npm`, `cargo`, `docker`, `wsl`, `grep`, and `nano`.
- Exports your active `config.yaml` selection to a standalone auditable `.ps1` PowerShell script.

---

## Documentation

### User Documentation
- [User Guide](docs/USER_GUIDE.md) · [Windows Installation Guide](docs/INSTALLATION.md) · [Customization Reference](docs/CUSTOMIZATION.md) · [Frequently Asked Questions](docs/FAQ.md)

### Developer Documentation
- [Developer Guide](docs/DEVELOPMENT.md) · [Changelog](docs/CHANGELOG.md) · [AI Agent Rules](AGENTS.md)

### Legal & Security Policies
- [Security Policy](SECURITY.md) · [MIT License](LICENSE)

---

## Safety & Disclaimers

Sane Windows modifies Windows Registry keys, scheduled tasks, Defender exclusions, and cache directories only when explicitly confirmed. Always inspect planned diffs first and run **Snapshot & Apply** so rollback data is recorded. Software is provided "AS IS" under the [MIT License](LICENSE).
