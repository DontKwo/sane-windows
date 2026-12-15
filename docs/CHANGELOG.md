# Changelog

## 0.1.3 - 2026-12-15

### Security
- The local API now requires a per-launch token, a matching Host header and POST for anything that changes the PC.

### Fixed
- The downloaded exe works on its own. Scripts and the default config are embedded.
- Failed previews and applies are reported as failures.
- Clean Selected requires a scan and a selection instead of running all targets.
- Revert restores context menu entries and exits with code 2 when machine-wide values could not be restored.

### Changed
- `false` now means "leave this setting alone" instead of enforcing the opposite.
- The default config enables only tweaks that Revert restores. The previous full set is `profiles/developer.yaml`.
- Docker cleanup prunes dangling images without removing volumes or tagged images.
- "Encrypted DNS (DoH)" is renamed: the feature sets plain DNS servers. It is off by default.

### Added
- `setup.ps1 -PlanJson <path>` and a plan table with registry targets and undo badges.
- Setting descriptions, keyboard support, theme that follows Windows.

## 0.1.2 - 2026-11-24

Last release before the changelog started.

## Related Documentation

- [Project Overview](../README.md)
- [User Guide](USER_GUIDE.md)
