# Developer Guide

Develop, test, lint, and package Sane Windows on Windows 10 / 11.

## Prerequisites

- **Rust (stable)** with Cargo (`crates/sane-core`, `crates/sane-cli`, `src-tauri`)
- **Node.js 22+** for the React 19 + StyleX frontend (`ui/`)
- **Python 3.12+** and [`uv`](UV_INSTALLATION.md) for strict repository linting, link audits, and Playwright E2E UI verification

---

### Local Build & Verification

```powershell
Set-Location ui
npm install
npm run build
Set-Location ..

cargo test --workspace
cargo build --workspace --release
.\target\release\SaneWindows-Windows.exe --self-test
.\target\release\SaneWindows-Windows.exe --what-if
uv run --no-project --with pytest --with playwright pytest tests/ui/test_gui.py -v
```

Never run `--apply` or `--cleanup-run` without `-WhatIf` / `--what-if` on a machine you care about. Apply and revert flows are verified deterministically via `MockBackend` in `cargo test --workspace`.

---

## Verification & Linting

```powershell
uv run --no-project python ../ai-dev-tools/scripts/ai_linter.py . --level strict --full
uv run --no-project python -m adt.tools.link_checker .
```

---

## Related Documentation

- [Project Overview](../README.md)
- [User Guide](USER_GUIDE.md)
- [Customization Reference](CUSTOMIZATION.md)
- [Windows Installation Guide](INSTALLATION.md)
- [Developer uv Installation](UV_INSTALLATION.md)
- [AI Agent Rules](../AGENTS.md)
- [Security Policy](../SECURITY.md)
