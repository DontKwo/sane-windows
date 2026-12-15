# Developer Guide

Develop, test, lint, and package Sane Windows on Windows 10 / 11.

## Prerequisites

- **Windows PowerShell 5.1 or PowerShell 7+ (`pwsh`)** and **Pester 5+** (`.\scripts\run_tests.ps1` works in both and installs Pester 5+ for the current user if missing)
- **.NET Framework 4.x (`csc.exe`)** included on Windows for compiling `SaneWindows-Windows.exe`
- **Python 3.12+** and [`uv`](UV_INSTALLATION.md) for strict repository linting and link checks

---

### Windows

```powershell
.\scripts\run_tests.ps1
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\setup.ps1 -WhatIf
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\setup.ps1 -PlanJson plan.json
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\clean-storage.ps1 -WhatIf
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\build_desktop_exe.ps1
.\build\SaneWindows-Windows.exe --self-test
uv run --no-project --with pytest --with playwright python -m pytest tests/ui -q
```

Never run `setup.ps1` without `-WhatIf` or `-PlanJson` on a machine you care about. Apply and revert are tested by the round trip job in CI.

---

## Verification & Linting

Run Pester tests, desktop host verification, strict linter, and markdown link checks before opening a pull request:

```powershell
uv run --no-project python ../ai-dev-tools/scripts/ai_linter.py . --level strict --full
uv run --no-project python ../ai-dev-tools/scripts/link_checker.py .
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
