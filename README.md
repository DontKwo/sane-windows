<p align="center">
  <img src="assets/logo.png" alt="Sane Windows Logo" width="240" />
</p>

# Sane Windows

**Preview Windows tweaks before applying them, and restore a snapshot afterwards.**

<p align="center">
  <a href="https://github.com/DontKwo/sane-windows/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/DontKwo/sane-windows?style=flat-square"></a>
  <a href="https://github.com/DontKwo/sane-windows/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/DontKwo/sane-windows/ci.yml?branch=main&style=flat-square"></a>
  <a href="LICENSE"><img alt="License" src="https://img.shields.io/github/license/DontKwo/sane-windows?style=flat-square"></a>
  <img alt="Platforms" src="https://img.shields.io/badge/platforms-Windows%2010%20%7C%2011-informational?style=flat-square">
  <a href="https://github.com/DontKwo/sane-windows/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/DontKwo/sane-windows/total?style=flat-square"></a>
</p>

Sane Windows switches on a reviewed list of Windows 10 and 11 tweaks from one window. It shows each value it will change, saves a snapshot first, and can restore that snapshot later. It also measures developer caches and checks which command-line tools are installed. Everything runs on your PC, with no account and no telemetry.

---

## Download

| Platform | Download | How to Install |
| :--- | :--- | :--- |
| **Windows** | [SaneWindows-Windows.exe](https://github.com/DontKwo/sane-windows/releases/latest/download/SaneWindows-Windows.exe) | [Windows Install Steps](docs/INSTALLATION.md#windows) |

Browse release notes on [All Releases](https://github.com/DontKwo/sane-windows/releases/latest).

---

## Screenshots

<p align="center">
  <img src="assets/screenshots/01_main.png" alt="Sane Windows System Tweaks tab" width="760" />
  <img src="assets/screenshots/02_plan.png" alt="Planned changes with registry targets and undo badges" width="760" />
</p>

---

## How to Use

1. Download the file from the table above and open it. No other file is needed.
2. Tick the tweaks you want. Unticked means "leave this setting alone".
3. Click **Preview Changes** to see each value that would change. Nothing is applied yet.
4. Click **Snapshot & Apply**, read the list, then confirm.
5. To go back, pick a snapshot and click **Revert Selected Snapshot**.

Machine-wide tweaks need the app started with **Run as administrator**. Without it they are skipped and listed.

---

## Key Features

- A plan before any change: target, current value, new value, and whether Revert undoes it.
- Defaults you can undo. The larger developer set is a separate file, [profiles/developer.yaml](profiles/developer.yaml).
- Cache cleanup that asks first. Docker, WSL and shell history targets start unselected.
- A check of installed developer tools such as git, node, python and uv.
- The same engine from a terminal, described in the [User Guide](docs/USER_GUIDE.md).

Limits today: Revert does not reinstall removed apps or undo a few other changes listed in the [FAQ](docs/FAQ.md#what-does-revert-undo). Tested on Windows 11 and Windows Server, not yet on Windows 10. The download is not code signed.

---

## How It Compares

| | Sane Windows | Win11Debloat | WinUtil | privacy.sexy |
| :--- | :--- | :--- | :--- | :--- |
| Interface | GUI and PowerShell | PowerShell menu | GUI | Script generator |
| Current and new value shown first | Yes | Not checked | Not checked | Not applicable |
| Undo | Snapshot of changed values | Registry backup and undo list | Not checked | Revert scripts |
| Start | One downloaded file | Web one-liner or download | Web one-liner | Website or app |
| Maturity | New, small | Established, large | Established, large | Established |
| License | MIT | MIT | MIT | AGPL-3.0 |

Checked against each project's own pages on 2026-12-03. "Not checked" means not verified.

---

## Roadmap

- [Snapshot and revert for scheduled tasks and Defender exclusions](https://github.com/DontKwo/sane-windows/issues/4)
- [Windows 10 22H2 test pass](https://github.com/DontKwo/sane-windows/issues/7)
- [Code signing](https://github.com/DontKwo/sane-windows/issues/8)

---

## Documentation

### User Documentation
- [User Guide](docs/USER_GUIDE.md)
- [Windows Installation Guide](docs/INSTALLATION.md)
- [Customization Reference](docs/CUSTOMIZATION.md)
- [Frequently Asked Questions](docs/FAQ.md)

### Developer Documentation
- [Developer Guide](docs/DEVELOPMENT.md)
- [Developer uv Installation](docs/UV_INSTALLATION.md)
- [Contributing](.github/CONTRIBUTING.md)

### AI & Technical Documentation
- [AI Agent Rules](AGENTS.md)

### Legal & Security Policies
- [Security Policy](SECURITY.md)
- [Third-Party Notices](THIRD_PARTY_NOTICES.md)
- [MIT License](LICENSE)

---

## Acknowledgement

Free and open source. If you use this code in a project, or build on a modified version, a credit to [DontKwo on GitHub](https://github.com/DontKwo) is much appreciated. Everything I build here is vibe-coded with AI coding agents, and I test that it all works.

---

## Safety & Disclaimers

- **Official `main` Releases Only**: Download only from [DontKwo/sane-windows](https://github.com/DontKwo/sane-windows/releases/latest). Do not run builds from forks unless you have read their source.
- **Windows Security Warnings**: The file is not code signed, so SmartScreen will warn about it. See the [Windows Installation Guide](docs/INSTALLATION.md#windows).
- **AS-IS Disclaimer**: Provided "AS IS" under the [MIT License](LICENSE) with no warranty. This tool edits Windows settings. Read the plan before applying and keep backups.
