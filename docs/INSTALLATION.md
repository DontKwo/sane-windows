# Installation Guide

Run Sane Windows natively on Windows 10/11 or manage `config.yaml` tweak profiles from Linux, macOS, Android, or Chrome/Edge via the cross-platform companion app.

---

## Platform Installation Instructions

### Windows

1. Download `SaneWindows-Windows.exe` from [Latest Releases](https://github.com/DontKwo/sane-windows/releases/latest).
2. Double-click `SaneWindows-Windows.exe` to open the desktop window. No other file is needed.
3. If **Microsoft Defender SmartScreen** displays *"Windows protected your PC"*:
   - Click **More info**.
   - Confirm the download source is `DontKwo/sane-windows`, then click **Run anyway** at your own discretion.
4. Alternative unblock method: Right-click `SaneWindows-Windows.exe` -> **Properties** -> check **Unblock** near the bottom under Security -> click **Apply** and **OK** -> open the file normally.

The app keeps its scripts, your `config.yaml` and snapshots in `%LOCALAPPDATA%\SaneWindows\workspace`. Deleting that folder resets the app.

### macOS

1. Open the [Sane Windows Live Web Companion](https://dontkwo.github.io/sane-windows/) directly in Safari, Chrome, or Edge to customize tweaks and export `config.yaml` for Windows machines.

### Linux

1. Download **`SaneWindows-Linux.tar.gz`** from [Latest Releases](https://github.com/DontKwo/sane-windows/releases/latest).
2. Extract (`tar -xzf SaneWindows-Linux.tar.gz && chmod +x SaneWindows-Linux`) and run `./SaneWindows-Linux` to launch the local Profile Companion Studio for editing and validating `config.yaml` files.

### Android & Web

- **Live Web App**: Open [Sane Windows Live Web Companion](https://dontkwo.github.io/sane-windows/) in any browser.
- **Android APK**: Review the [Android APK Installation Guide](APK_INSTALLATION.md) for installing `SaneWindows-Android.apk`.

---

## Safety & Authenticity Warning

- **Official `main` Releases Only**: Download Sane Windows exclusively from [DontKwo/sane-windows Releases](https://github.com/DontKwo/sane-windows/releases/latest).
- **Fork Warning**: Never download builds from forked repositories unless you have verified the source code yourself and know they do not contain malware. Only official `main` releases are maintained by the author, and I make no promises.
- **Bypassing Security Prompts**: Because independent open-source executables do not carry paid commercial signing certificates, Windows will warn that the app is unrecognized or potentially unsafe. Bypassing these warnings is strictly at your own discretion, and the software is provided "AS IS" with zero liability.
- **System Modifications**: Applying registry tweaks or clearing system caches modifies Windows configuration on your device. Preview changes first and use at your own risk.

---

## Verifying a download

Builds are not code signed yet. Each release includes a `SHA256SUMS.txt` file.

### Windows
Run `Get-FileHash .\SaneWindows-Windows.exe -Algorithm SHA256` in PowerShell and compare the result with the matching line in `SHA256SUMS.txt`.

---

## Related Documentation

- [Project Overview](../README.md)
- [Android APK Installation Guide](APK_INSTALLATION.md)
- [User Guide](USER_GUIDE.md)
- [Customization Reference](CUSTOMIZATION.md)
- [Frequently Asked Questions](FAQ.md)
- [Developer Guide](DEVELOPMENT.md)
- [Security Policy](../SECURITY.md)
- [MIT License](../LICENSE)
