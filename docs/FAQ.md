# Sane Windows - Frequently Asked Questions

## General Safety & Recovery

### How do I undo tweaks applied by Sane Windows?
Sane Windows automatically writes a snapshot file under `snapshots\` before changing any setting. Open **More options** -> **Snapshots & Rollback** and click **Revert Snapshot**, or run `.\SaneWindows-Windows.exe --revert` from a terminal.

### Does this break Windows Updates?
No. The `windows_update` options (`no_auto_restart_logged_on` and `exclude_drivers`) prevent sudden reboots while signed in and optional driver pushes, while leaving standard security updates enabled.

### Will this trigger anti-cheat software in games?
Sane Windows adjusts standard OS registry settings, Explorer preferences, and telemetry policies without kernel hooks or process injection.

## Troubleshooting

### Why did Windows SmartScreen warn when opening the `.exe`?
Independently published executables without commercial EV certificates trigger Microsoft Defender SmartScreen on first launch. Verify the download came from [DontKwo/sane-windows Releases](https://github.com/DontKwo/sane-windows/releases/latest), compare the SHA-256 hash against `SHA256SUMS.txt` (or verify GitHub build provenance via `gh attestation verify`), and follow [Windows Installation Guide](INSTALLATION.md). If an antivirus product flags a verified release, file an [Antivirus False-Positive Report](https://github.com/DontKwo/sane-windows/issues/new?template=av_detection.yml).

### Why didn't a specific tweak apply?
1. Confirm the toggle is `true` in `config.yaml` and saved before applying.
2. Some HKLM policies and Win32 long-path keys require Administrator privileges. Run `SaneWindows-Windows.exe` as Administrator.
3. Explorer and taskbar visual tweaks require File Explorer restart or sign-out/reboot.

## What does Revert undo?

| Change | Undone by Revert |
| :--- | :--- |
| Registry values set by a tweak | Yes. Machine-wide values need an administrator PowerShell; otherwise Revert exits with code 2 and lists them. |
| "Open with Code" and "Open in Windows Terminal" menu entries | Yes |
| git `core.autocrlf`, Windows Terminal settings, Unix command setup | Yes |
| Removed apps (`remove_bloatware_apps`) | No. Reinstall from Microsoft Store. |
| Disabled scheduled tasks (`disable_telemetry_tasks`) | Yes (re-enables tasks that were active in snapshot) |
| Defender exclusions (`defender_dev_exclusions`) | Yes (removes exclusions added by Sane Windows) |
| DNS servers (`secure_dns_provider`) | Yes (restores previous per-adapter static servers or DHCP) |
| Ultimate Performance plan, Search index exclusions, PowerShell profile shortcuts | Yes |

Everything in the "No" rows is off in the default configuration.

## Why does `false` not turn a feature back on?

`false` means "leave this setting alone". To undo a tweak, use Revert.

## Related Documentation

- [Project Overview](../README.md)
- [User Guide](USER_GUIDE.md)
- [Windows Installation Guide](INSTALLATION.md)
- [Customization Reference](CUSTOMIZATION.md)
- [Developer Guide](DEVELOPMENT.md)
- [Security Policy](../SECURITY.md)
