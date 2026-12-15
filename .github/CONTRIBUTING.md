# Contributing to Sane Windows

Thanks for taking the time. Bug reports, fixes, docs and translations are all welcome.

## Ground rules

- Open an issue before a large change so we can agree on the approach.
- One logical change per pull request.
- Add or update tests for behavior you change. Do not delete or weaken existing tests.
- Keep the style of the surrounding code. Functions carry type annotations.
- A new tweak needs four things: a `config.yaml` comment that says what it does, a registry target in `Get-RegistryTargets` so the snapshot records it (or an entry in `Get-ManualUndoSettings` and the [FAQ table](../docs/FAQ.md#what-does-revert-undo)), a description in `Get-HumanReadableSettingDescription`, and `false` as its default if Revert cannot undo it.

## Set up, test and run

The [Developer Guide](../docs/DEVELOPMENT.md) has the exact commands for setting up, running the tests (`.\scripts\run_tests.ps1`, browser tests with `uv run --no-project --with pytest --with playwright python -m pytest tests/ui -q`, `powershell -File scripts\build_desktop_exe.ps1`), and starting the app from source. Never run `setup.ps1` without `-WhatIf` or `-PlanJson` on a machine you care about. Apply and revert are tested by the round trip job in CI.

## Pull requests

1. Fork, then branch from `main` (`fix/short-name` or `feat/short-name`).
2. Make the change and run the tests and the linter described in the Developer Guide.
3. Open a PR and fill in the template. CI must pass.

## Reporting security issues

Do not open a public issue. See the [Security Policy](../SECURITY.md).

## Code of conduct

This project follows the [Contributor Covenant](CODE_OF_CONDUCT.md).

## Related Documentation

- [Project Overview](../README.md)
- [Developer Guide](../docs/DEVELOPMENT.md)
