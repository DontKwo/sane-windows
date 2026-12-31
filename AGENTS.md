# Sane Windows - AI Agent Operational Reference

## Technical Architecture

Sane Windows is built as a unified Rust workspace (`crates/sane-core`, `crates/sane-cli`, `src-tauri`) hosting an embedded React 19 + StyleX (`@dontkwo/astryx-ui`) webview UI (`ui/`):

- **`crates/sane-core`**: `SystemBackend` trait with `LiveWindowsBackend` (Win32 Registry APIs + `CREATE_NO_WINDOW` subcommands) and deterministic `MockBackend` for unit and round-trip tests. Handles YAML config parsing/validation, diff planner, JSON snapshots (Registry, context menus, telemetry tasks, Defender exclusions, per-adapter DNS), parallel NTFS cache scanning, CLI tooling diagnostics, and `.ps1` script generation.
- **`crates/sane-cli`**: CLI runner exposing `--what-if`, `--plan-json`, `--apply`, `--revert`, `--cleanup-scan`, `--cleanup-run`, `--tooling`, `--export-yaml`, and `--export-ps1`.
- **`src-tauri/` + `ui/`**: Tauri v2 desktop executable (`SaneWindows-Windows.exe`) exposing Tauri IPC commands plus loopback HTTP `--headless-server`, `--screenshot`, and `--self-test`.

## Rules & Constraints

- **No Console Flash**: Windows child processes run with `CREATE_NO_WINDOW`, and `src-tauri/src/main.rs` sets `windows_subsystem = "windows"` while attaching parent console only for CLI flags.
- **Safety Gate**: Destructive or system-mutating calls from the UI always trigger an explicit `MaskRevealDialog` confirmation before invoking apply, revert, clean, or tooling actions.
- **No Secrets**: Never commit tokens, credentials, snapshots, or personal paths.
- **Tests**: Run `cargo test --workspace`, Playwright UI checks (`tests/ui/test_gui.py`), `SaneWindows-Windows.exe --self-test`, and `adt lint` before committing.

## Related Documentation

- [Project Overview](README.md)
- [User Guide](docs/USER_GUIDE.md)
- [Customization Reference](docs/CUSTOMIZATION.md)
- [Developer Guide](docs/DEVELOPMENT.md)
- [Security Policy](SECURITY.md)
