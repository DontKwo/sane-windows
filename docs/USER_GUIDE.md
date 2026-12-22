# Sane Windows - User Guide

Sane Windows configures Windows 10 and Windows 11 privacy, File Explorer, taskbar behavior, developer settings, disk cleanup, and CLI tooling from one standalone executable (`SaneWindows-Windows.exe`).

## Desktop Application Workflow

1. Launch `SaneWindows-Windows.exe` (see [Windows Installation Guide](INSTALLATION.md) if Microsoft Defender SmartScreen prompts).
2. **Tweaks tab**: Toggle desired switches backed by `config.yaml`, click **Preview** to inspect the change plan and Undo badges (`Revert` / `Manual`), then click **Snapshot & Apply** to save an automatic snapshot and apply changes.
3. **More options menu**: Open **More options** in the top bar to load `profiles/developer.yaml`, export your machine's live state to `config.yaml`, export a standalone `.ps1` script, or open **Snapshots & Rollback**.
4. **Cleanup tab**: Click **Scan Caches** to measure reclaimable space across browser/dev caches, adjust **Min Age (days)** if needed, and confirm before cleaning selected targets.
5. **Tooling tab**: Check installed versions and paths for `git`, `uv`, `python`, `pnpm`, `npm`, `cargo`, `docker`, `wsl`, `grep`, and `nano`, or run single-click installs and updates.

## CLI Automation

`SaneWindows-Windows.exe` passes CLI automation flags directly to the `sane-cli` engine:

| Mode | Command |
| :--- | :--- |
| Dry-run preview | `.\SaneWindows-Windows.exe --what-if` |
| Machine-readable plan | `.\SaneWindows-Windows.exe --plan-json plan.json` |
| Developer profile | `.\SaneWindows-Windows.exe --profile developer --what-if` |
| Snapshot and apply | `.\SaneWindows-Windows.exe --apply` |
| Rollback | `.\SaneWindows-Windows.exe --revert` |
| Standalone PowerShell export | `.\SaneWindows-Windows.exe --export-ps1 out.ps1` |
| Storage audit / clean | `.\SaneWindows-Windows.exe --cleanup-scan` / `--cleanup-run` |
| Tooling diagnostics | `.\SaneWindows-Windows.exe --tooling` |

## Related Documentation

- [Project Overview](../README.md)
- [Windows Installation Guide](INSTALLATION.md)
- [Customization Reference](CUSTOMIZATION.md)
- [Frequently Asked Questions](FAQ.md)
- [Developer Guide](DEVELOPMENT.md)
- [Changelog](CHANGELOG.md)
- [Security Policy](../SECURITY.md)
