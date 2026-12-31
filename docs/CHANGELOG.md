# Changelog

## 0.2.0 - 2026-12-22

### Changed
- Unified Windows automation into pure-Rust modules (`crates/sane-core`, `crates/sane-cli`) and a Tauri v2 + React 19 Astryx desktop binary (`SaneWindows-Windows.exe`).
- Parallelized Win32 NTFS cleanup cache scanning across subdirectories while skipping reparse points and junctions.

### Added
- Full snapshot and revert support for telemetry scheduled tasks and Windows Defender exclusions.
- Standalone `--export-ps1` script export directly from the active configuration.
- Multi-viewport light/dark Playwright verification across `360x780`, `768x1024`, `1280x800`, and `1920x1080`.

## 0.1.3 - 2026-12-15

### Security
- Local HTTP mode enforces per-launch CSRF token verification on mutating endpoints.

### Changed
- `false` means leave the setting untouched instead of reverting it; rollback uses snapshots.
- The default `config.yaml` enables only tweaks restored automatically by Revert (`profiles/developer.yaml` holds the full developer preset).

## Related Documentation

- [Project Overview](../README.md)
- [User Guide](USER_GUIDE.md)
