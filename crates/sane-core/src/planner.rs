//! Dry-run plan computation and current-machine configuration export.

use serde::{Deserialize, Serialize};

use crate::backend::{RegHive, RegValue, SystemBackend};
use crate::catalog::{SaneConfig, human_description, manual_undo_settings};

/// Operation executed when applying a planned change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlannedOp {
    SetRegistry {
        hive: RegHive,
        subkey: String,
        name: String,
        desired: RegValue,
    },
    SetRegistryDefault {
        hive: RegHive,
        subkey: String,
        value: String,
    },
    DisableTelemetryTasks {
        tasks: Vec<(String, String)>,
    },
    AddOpenWithCode {
        code_exe: String,
    },
    AddOpenInTerminal {
        wt_exe: String,
    },
    UnlockUltimatePerformance,
    SetStickyKeysPopupsDisabled,
    RemoveAppxPackage {
        package: String,
    },
    AddDefenderExclusion {
        process_name: String,
    },
    SetGitAutocrlf {
        enabled: bool,
    },
    InstallPowershellShortcuts {
        require_ctrl_shift_copy_paste: bool,
    },
    SetUnixCommands {
        enabled: bool,
    },
    SetTerminalDuplicateTab,
    SetTerminalTabTitleCwd {
        enabled: bool,
    },
    SetTerminalCopyPaste {
        enabled: bool,
    },
    AddSearchExclusions,
    SetSecureDns {
        provider: String,
    },
}

/// Planned registry or system change rendered in diff tables and JSON exports.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedChange {
    pub category: String,
    pub setting: String,
    pub description: String,
    pub target: String,
    pub current: String,
    pub desired: String,
    pub reversible: bool,
    #[serde(skip)]
    pub affects_explorer: bool,
    #[serde(skip)]
    pub op: Option<PlannedOp>,
}

/// Setting skipped due to unmet admin requirement or OS version guard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkippedChange {
    pub setting: String,
    pub reason: String,
}

/// Complete machine-readable preview plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanResult {
    pub is_admin: bool,
    pub windows_build: u32,
    pub changes: Vec<PlannedChange>,
    pub skipped: Vec<SkippedChange>,
}

/// Registry target tracked for snapshots and revert restoration.
#[derive(Debug, Clone, Copy)]
pub struct RegistryTarget {
    pub hive: RegHive,
    pub subkey: &'static str,
    pub name: &'static str,
    pub is_string: bool,
}

pub const SNAPSHOT_REGISTRY_TARGETS: &[RegistryTarget] = &[
    RegistryTarget { hive: RegHive::Hklm, subkey: r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", name: "AllowTelemetry", is_string: false },
    RegistryTarget { hive: RegHive::Hklm, subkey: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection", name: "AllowTelemetry", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo", name: "Enabled", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\Privacy", name: "TailoredExperiencesWithDiagnosticDataEnabled", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Policies\Microsoft\Windows\Explorer", name: "DisableSearchBoxSuggestions", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\Search", name: "BingSearchEnabled", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\Search", name: "CortanaConsent", is_string: false },
    RegistryTarget { hive: RegHive::Hklm, subkey: r"SOFTWARE\Policies\Microsoft\Windows\System", name: "EnableActivityFeed", is_string: false },
    RegistryTarget { hive: RegHive::Hklm, subkey: r"SOFTWARE\Policies\Microsoft\Windows\System", name: "PublishUserActivities", is_string: false },
    RegistryTarget { hive: RegHive::Hklm, subkey: r"SOFTWARE\Policies\Microsoft\Windows\System", name: "UploadUserActivities", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Siuf\Rules", name: "NumberOfSIUFInPeriod", is_string: false },
    RegistryTarget { hive: RegHive::Hklm, subkey: r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", name: "DoNotShowFeedbackNotifications", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\SmartActionPlatform\SmartClipboard", name: "Disabled", is_string: false },
    RegistryTarget { hive: RegHive::Hklm, subkey: r"SYSTEM\CurrentControlSet\Services\DiagTrack", name: "Start", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", name: "HideFileExt", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", name: "Hidden", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", name: "LaunchTo", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\CabinetState", name: "FullPath", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Serialize", name: "StartupDelayInMSec", is_string: false },
    RegistryTarget { hive: RegHive::Hklm, subkey: r"SOFTWARE\Policies\Microsoft\Edge", name: "StartupBoostEnabled", is_string: false },
    RegistryTarget { hive: RegHive::Hklm, subkey: r"SOFTWARE\Policies\Microsoft\Edge", name: "BackgroundModeEnabled", is_string: false },
    RegistryTarget { hive: RegHive::Hklm, subkey: r"SYSTEM\CurrentControlSet\Control\Session Manager\Power", name: "HiberbootEnabled", is_string: false },
    RegistryTarget { hive: RegHive::Hklm, subkey: r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers", name: "HwSchMode", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize", name: "AppsUseLightTheme", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize", name: "SystemUsesLightTheme", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", name: "TaskbarAl", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", name: "DisallowShaking", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", name: "ShowCopilotButton", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", name: "ShowTaskViewButton", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", name: "TaskbarDa", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", name: "Start_IrisRecommendations", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", name: "SubscribedContent-338388Enabled", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", name: "SubscribedContent-338389Enabled", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", name: "SubscribedContent-353694Enabled", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", name: "SubscribedContent-353696Enabled", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", name: "SoftLandingEnabled", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", name: "SystemPaneSuggestionsEnabled", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", name: "ShowSecondsInSystemClock", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarDeveloperSettings", name: "TaskbarEndTask", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\SearchSettings", name: "IsDynamicSearchBoxEnabled", is_string: false },
    RegistryTarget { hive: RegHive::Hklm, subkey: r"SOFTWARE\Policies\Microsoft\Windows\Explorer", name: "NoUseStoreOpenWith", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", name: "RotatingLockScreenOverlayEnabled", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", name: "SubscribedContent-338387Enabled", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", name: "SnapAssist", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", name: "EnableSnapAssistFlyout", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", name: "EnableSnapBar", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Control Panel\Desktop", name: "MouseCornerClipLength", is_string: false },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32", name: "", is_string: true },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Control Panel\Accessibility\StickyKeys", name: "Flags", is_string: true },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Control Panel\Accessibility\ToggleKeys", name: "Flags", is_string: true },
    RegistryTarget { hive: RegHive::Hkcu, subkey: r"Control Panel\Accessibility\Keyboard Response", name: "Flags", is_string: true },
    RegistryTarget { hive: RegHive::Hklm, subkey: r"SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock", name: "AllowDevelopmentWithoutDevLicense", is_string: false },
    RegistryTarget { hive: RegHive::Hklm, subkey: r"SYSTEM\CurrentControlSet\Control\FileSystem", name: "LongPathsEnabled", is_string: false },
    RegistryTarget { hive: RegHive::Hklm, subkey: r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU", name: "NoAutoRebootWithLoggedOnUsers", is_string: false },
    RegistryTarget { hive: RegHive::Hklm, subkey: r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate", name: "ExcludeWUDriversInQualityUpdate", is_string: false },
];

pub const TELEMETRY_TASKS: &[(&str, &str)] = &[
    (r"\Microsoft\Windows\Application Experience\", "Microsoft Compatibility Appraiser"),
    (r"\Microsoft\Windows\Application Experience\", "Microsoft Compatibility Appraiser Exp"),
    (r"\Microsoft\Windows\Application Experience\", "ProgramDataUpdater"),
    (r"\Microsoft\Windows\Customer Experience Improvement Program\", "Consolidator"),
    (r"\Microsoft\Windows\Customer Experience Improvement Program\", "UsbCeip"),
    (r"\Microsoft\Windows\DiskDiagnostic\", "Microsoft-Windows-DiskDiagnosticDataCollector"),
];

pub const ALLOWED_BLOATWARE: &[&str] = &[
    "Microsoft.BingNews",
    "Microsoft.BingWeather",
    "Microsoft.GetHelp",
    "Microsoft.Getstarted",
    "Microsoft.MicrosoftSolitaireCollection",
    "Microsoft.SkypeApp",
    "Microsoft.Todos",
    "Microsoft.ZuneVideo",
    "Clipchamp.Clipchamp",
    "ByteDancePte.Ltd.TikTok",
    "Disney.37853FC2267DE",
    "SpotifyAB.SpotifyMusic",
];

fn is_reversible(category: &str, setting: &str) -> bool {
    let key = format!("{category}.{setting}");
    !manual_undo_settings().contains(&key.as_str()) && setting != "remove_app"
}

fn push_change(
    plan: &mut PlanResult,
    category: &str,
    setting: &str,
    target: String,
    current: String,
    desired: String,
    affects_explorer: bool,
    op: PlannedOp,
) {
    plan.changes.push(PlannedChange {
        category: category.to_string(),
        setting: setting.to_string(),
        description: human_description(category, setting),
        target,
        current,
        desired,
        reversible: is_reversible(category, setting),
        affects_explorer,
        op: Some(op),
    });
}

fn check_reg_dword(
    plan: &mut PlanResult,
    backend: &dyn SystemBackend,
    category: &str,
    setting: &str,
    hive: RegHive,
    subkey: &str,
    name: &str,
    desired: u32,
) {
    let requires_admin = hive == RegHive::Hklm || subkey.contains("\\Policies\\");
    if requires_admin && !backend.is_admin() {
        plan.skipped.push(SkippedChange {
            setting: format!("{category}.{setting}"),
            reason: "Requires Administrator elevation".to_string(),
        });
        return;
    }
    let current = backend.reg_get(hive, subkey, name);
    let already_matches = current
        .as_ref()
        .and_then(RegValue::as_dword)
        .is_some_and(|v| v == desired);
    if !already_matches {
        let display_cur = current.map_or_else(|| "<none>".to_string(), |v| v.display());
        let sub_lc = subkey.to_ascii_lowercase();
        let affects_explorer = sub_lc.contains("explorer") || sub_lc.contains("search");
        push_change(
            plan,
            category,
            setting,
            format!("{}\\{name}", hive.format_path(subkey)),
            display_cur,
            desired.to_string(),
            affects_explorer,
            PlannedOp::SetRegistry {
                hive,
                subkey: subkey.to_string(),
                name: name.to_string(),
                desired: RegValue::DWord(desired),
            },
        );
    }
}

pub fn ps_profile_paths(backend: &dyn SystemBackend) -> Vec<String> {
    let docs = backend.documents_dir();
    let docs_clean = docs.trim_end_matches(['\\', '/']);
    vec![
        format!(r"{docs_clean}\WindowsPowerShell\Microsoft.PowerShell_profile.ps1"),
        format!(r"{docs_clean}\PowerShell\Microsoft.PowerShell_profile.ps1"),
    ]
}

pub fn wt_settings_paths(backend: &dyn SystemBackend) -> Vec<String> {
    let local = backend.local_app_data_dir();
    let local_clean = local.trim_end_matches(['\\', '/']);
    vec![
        format!(r"{local_clean}\Packages\Microsoft.WindowsTerminal_8wekyb3d8bbwe\LocalState\settings.json"),
        format!(r"{local_clean}\Packages\Microsoft.WindowsTerminalPreview_8wekyb3d8bbwe\LocalState\settings.json"),
        format!(r"{local_clean}\Microsoft\Windows Terminal\settings.json"),
    ]
}

pub fn find_vscode_exe(backend: &dyn SystemBackend) -> Option<String> {
    if let Some(cmd_path) = backend.find_command("code") {
        let norm = cmd_path.replace('/', "\\");
        if norm.to_ascii_lowercase().ends_with("code.exe") {
            return Some(norm);
        }
        let parent = norm.rsplit_once('\\').map(|(p, _)| p).unwrap_or("");
        let grand = parent.rsplit_once('\\').map(|(p, _)| p).unwrap_or("");
        if !grand.is_empty() {
            let candidate = format!(r"{grand}\Code.exe");
            if backend.path_exists(&candidate) {
                return Some(candidate);
            }
        }
    }
    let local = backend.local_app_data_dir();
    let pf = backend.program_files_dir();
    for cand in [
        format!(r"{local}\Programs\Microsoft VS Code\Code.exe"),
        format!(r"{pf}\Microsoft VS Code\Code.exe"),
    ] {
        if backend.path_exists(&cand) {
            return Some(cand);
        }
    }
    None
}

pub fn find_wt_exe(backend: &dyn SystemBackend) -> Option<String> {
    if let Some(p) = backend.find_command("wt") {
        return Some(p);
    }
    let candidate = format!(r"{}\Microsoft\WindowsApps\wt.exe", backend.local_app_data_dir());
    if backend.path_exists(&candidate) {
        return Some(candidate);
    }
    None
}

fn strip_trailing_commas(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;
    let mut in_string = false;
    let mut escaped = false;
    while i < chars.len() {
        let c = chars[i];
        if in_string {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        if c == '"' {
            in_string = true;
            out.push(c);
            i += 1;
            continue;
        }
        if c == ',' {
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if j < chars.len() && matches!(chars[j], '}' | ']') {
                i += 1;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

pub fn strip_json_comments(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;
    let mut in_string = false;
    let mut escaped = false;
    while i < chars.len() {
        let c = chars[i];
        if in_string {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        if c == '"' {
            in_string = true;
            out.push(c);
            i += 1;
            continue;
        }
        if c == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '/' && i + 1 < chars.len() && chars[i + 1] == '*' {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(chars.len());
            continue;
        }
        out.push(c);
        i += 1;
    }
    strip_trailing_commas(&out)
}

fn find_git_usr_bin(backend: &dyn SystemBackend) -> Option<String> {
    if let Some(git_exe) = backend.find_command("git") {
        let mut dir = git_exe.replace('/', "\\");
        for _ in 0..3 {
            if let Some((parent, _)) = dir.rsplit_once('\\') {
                dir = parent.to_string();
                let cand = format!(r"{dir}\usr\bin");
                if backend.path_exists(&format!(r"{cand}\rm.exe"))
                    && backend.path_exists(&format!(r"{cand}\grep.exe"))
                {
                    return Some(cand);
                }
            }
        }
    }
    for base in [
        format!(r"{}\Git\usr\bin", backend.program_files_dir()),
        format!(r"{}\Programs\Git\usr\bin", backend.local_app_data_dir()),
        format!(r"{}\scoop\apps\git\current\usr\bin", backend.user_profile_dir()),
        format!(r"{}\scoop\apps\git\current\usr\bin", backend.program_data_dir()),
    ] {
        if backend.path_exists(&format!(r"{base}\rm.exe"))
            && backend.path_exists(&format!(r"{base}\grep.exe"))
        {
            return Some(base);
        }
    }
    None
}

fn path_contains_entry(path_str: &str, entry: &str) -> bool {
    let target = entry.trim().trim_end_matches(['\\', '/']);
    path_str
        .split(';')
        .any(|p| p.trim().trim_end_matches(['\\', '/']).eq_ignore_ascii_case(target))
}

fn is_ps_shortcuts_configured(backend: &dyn SystemBackend, require_cp: bool) -> bool {
    let marker = "# >>> Sane Windows Developer Ergonomics >>>";
    let profiles = ps_profile_paths(backend);
    profiles.iter().all(|p| {
        let Some(raw) = backend.read_file(p) else {
            return false;
        };
        if !raw.contains(marker) {
            return false;
        }
        if require_cp && !raw.contains("Set-PSReadLineKeyHandler -Chord 'Ctrl+Shift+c'") {
            return false;
        }
        true
    })
}

fn is_unix_commands_configured(backend: &dyn SystemBackend) -> bool {
    let Some(usr_bin) = find_git_usr_bin(backend) else {
        return false;
    };
    if !path_contains_entry(&backend.user_env_path(), &usr_bin) {
        return false;
    }
    let marker = "# >>> Sane Windows Unix Commands >>>";
    ps_profile_paths(backend).iter().all(|p| {
        backend
            .read_file(p)
            .is_some_and(|raw| raw.contains(marker) && raw.contains("Set-Alias -Name $__sanePin"))
    })
}

fn is_terminal_tab_title_configured(backend: &dyn SystemBackend) -> bool {
    let marker = "# >>> Sane Windows Tab Title CWD >>>";
    let profiles_ok = ps_profile_paths(backend).iter().all(|p| {
        backend
            .read_file(p)
            .is_some_and(|raw| raw.contains(marker) && raw.contains("$maxLen = 17"))
    });
    if !profiles_ok {
        return false;
    }
    for wt_path in wt_settings_paths(backend) {
        if let Some(raw) = backend.read_file(&wt_path) {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&strip_json_comments(&raw)) {
                if val["profiles"]["defaults"]["suppressApplicationTitle"].as_bool() == Some(true) {
                    return false;
                }
            }
        }
    }
    true
}

fn kb_has_key(kb: &serde_json::Value, target: &str) -> bool {
    match kb.get("keys") {
        Some(serde_json::Value::String(s)) => s.eq_ignore_ascii_case(target),
        Some(serde_json::Value::Array(arr)) => arr.iter().any(|v| v.as_str().is_some_and(|s| s.eq_ignore_ascii_case(target))),
        _ => false,
    }
}

fn kb_is_unbound(kb: &serde_json::Value) -> bool {
    if kb.get("command").and_then(|c| c.as_str()) == Some("unbound")
        || kb.get("action").and_then(|a| a.as_str()) == Some("unbound")
    {
        return true;
    }
    matches!(kb.get("id"), None | Some(serde_json::Value::Null))
        || kb.get("id").and_then(|v| v.as_str()) == Some("")
}

fn is_terminal_copy_paste_configured(backend: &dyn SystemBackend) -> bool {
    for wt_path in wt_settings_paths(backend) {
        let Some(raw) = backend.read_file(&wt_path) else {
            continue;
        };
        let Ok(val) = serde_json::from_str::<serde_json::Value>(&strip_json_comments(&raw)) else {
            continue;
        };
        let Some(kbs) = val.get("keybindings").and_then(|v| v.as_array()) else {
            continue;
        };
        let has_shift_c = kbs.iter().any(|kb| kb_has_key(kb, "ctrl+shift+c"));
        let has_shift_v = kbs.iter().any(|kb| kb_has_key(kb, "ctrl+shift+v"));
        let has_unbound_c = kbs.iter().any(|kb| kb_has_key(kb, "ctrl+c") && kb_is_unbound(kb));
        let has_unbound_v = kbs.iter().any(|kb| kb_has_key(kb, "ctrl+v") && kb_is_unbound(kb));
        if has_shift_c && has_shift_v && has_unbound_c && has_unbound_v {
            return true;
        }
    }
    false
}

/// Evaluate `cfg` against `backend` without mutating any system state.
pub fn compute_plan(cfg: &SaneConfig, backend: &dyn SystemBackend) -> PlanResult {
    let build = backend.windows_build();
    let is_win11 = build >= 22000;
    let is_win11_23h2 = build >= 22631;
    let mut plan = PlanResult {
        is_admin: backend.is_admin(),
        windows_build: build,
        changes: Vec::new(),
        skipped: Vec::new(),
    };

    // 1. Privacy
    if cfg.privacy.disable_telemetry {
        check_reg_dword(&mut plan, backend, "privacy", "disable_telemetry_policies", RegHive::Hklm, r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", "AllowTelemetry", 0);
        check_reg_dword(&mut plan, backend, "privacy", "disable_telemetry_system", RegHive::Hklm, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection", "AllowTelemetry", 0);
    }
    if cfg.privacy.disable_advertising_id {
        check_reg_dword(&mut plan, backend, "privacy", "advertising_id", RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled", 0);
        check_reg_dword(&mut plan, backend, "privacy", "tailored_experiences", RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Privacy", "TailoredExperiencesWithDiagnosticDataEnabled", 0);
    }
    if cfg.privacy.disable_bing_search {
        check_reg_dword(&mut plan, backend, "privacy", "disable_search_box_suggestions", RegHive::Hkcu, r"Software\Policies\Microsoft\Windows\Explorer", "DisableSearchBoxSuggestions", 1);
        check_reg_dword(&mut plan, backend, "privacy", "bing_search_enabled", RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Search", "BingSearchEnabled", 0);
        check_reg_dword(&mut plan, backend, "privacy", "cortana_consent", RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Search", "CortanaConsent", 0);
    }
    if cfg.privacy.disable_activity_history {
        check_reg_dword(&mut plan, backend, "privacy", "activity_feed", RegHive::Hklm, r"SOFTWARE\Policies\Microsoft\Windows\System", "EnableActivityFeed", 0);
        check_reg_dword(&mut plan, backend, "privacy", "publish_user_activities", RegHive::Hklm, r"SOFTWARE\Policies\Microsoft\Windows\System", "PublishUserActivities", 0);
        check_reg_dword(&mut plan, backend, "privacy", "upload_user_activities", RegHive::Hklm, r"SOFTWARE\Policies\Microsoft\Windows\System", "UploadUserActivities", 0);
    }
    if cfg.privacy.disable_feedback_prompts {
        check_reg_dword(&mut plan, backend, "privacy", "siuf_period", RegHive::Hkcu, r"Software\Microsoft\Siuf\Rules", "NumberOfSIUFInPeriod", 0);
        check_reg_dword(&mut plan, backend, "privacy", "feedback_notifications", RegHive::Hklm, r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", "DoNotShowFeedbackNotifications", 1);
    }
    if cfg.privacy.disable_suggested_actions {
        check_reg_dword(&mut plan, backend, "privacy", "disable_suggested_actions", RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\SmartActionPlatform\SmartClipboard", "Disabled", 1);
    }
    if cfg.privacy.disable_diagtrack_service {
        check_reg_dword(&mut plan, backend, "privacy", "disable_diagtrack_service", RegHive::Hklm, r"SYSTEM\CurrentControlSet\Services\DiagTrack", "Start", 4);
    }
    if cfg.privacy.disable_telemetry_tasks {
        if !backend.is_admin() {
            plan.skipped.push(SkippedChange {
                setting: "privacy.disable_telemetry_tasks".to_string(),
                reason: "Requires Administrator elevation".to_string(),
            });
        } else {
            let active: Vec<(String, String)> = TELEMETRY_TASKS
                .iter()
                .filter_map(|(path, name)| {
                    backend
                        .scheduled_task_state(path, name)
                        .filter(|s| !s.eq_ignore_ascii_case("Disabled"))
                        .map(|_| ((*path).to_string(), (*name).to_string()))
                })
                .collect();
            if !active.is_empty() {
                let cnt = active.len();
                push_change(
                    &mut plan,
                    "privacy",
                    "disable_telemetry_tasks",
                    "ScheduledTasks".to_string(),
                    format!("{cnt} tasks active"),
                    format!("Disable {cnt} tasks"),
                    false,
                    PlannedOp::DisableTelemetryTasks { tasks: active },
                );
            }
        }
    }

    // 2. Explorer
    if cfg.explorer.show_file_extensions {
        check_reg_dword(&mut plan, backend, "explorer", "show_file_extensions", RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "HideFileExt", 0);
    }
    if cfg.explorer.show_hidden_files {
        check_reg_dword(&mut plan, backend, "explorer", "show_hidden_files", RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Hidden", 1);
    }
    if cfg.explorer.launch_to_this_pc {
        check_reg_dword(&mut plan, backend, "explorer", "launch_to_this_pc", RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "LaunchTo", 1);
    }
    if cfg.explorer.show_full_path_in_title {
        check_reg_dword(&mut plan, backend, "explorer", "show_full_path_in_title", RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\CabinetState", "FullPath", 1);
    }
    if cfg.explorer.show_seconds_in_clock {
        check_reg_dword(&mut plan, backend, "explorer", "show_seconds_in_clock", RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "ShowSecondsInSystemClock", 1);
    }
    if cfg.explorer.add_open_with_code {
        if let Some(code_exe) = find_vscode_exe(backend) {
            if !backend.reg_key_exists(RegHive::Hkcu, r"Software\Classes\Directory\Background\shell\VSCode") {
                push_change(
                    &mut plan,
                    "explorer",
                    "add_open_with_code",
                    RegHive::Hkcu.format_path(r"Software\Classes\Directory\Background\shell\VSCode"),
                    "<none>".to_string(),
                    "Add Open with Code to context menu".to_string(),
                    false,
                    PlannedOp::AddOpenWithCode { code_exe },
                );
            }
        } else {
            plan.skipped.push(SkippedChange {
                setting: "explorer.add_open_with_code".to_string(),
                reason: "VS Code executable not found on system".to_string(),
            });
        }
    }
    if cfg.explorer.add_open_in_terminal {
        if !backend.reg_key_exists(RegHive::Hkcu, r"Software\Classes\Directory\Background\shell\wt") {
            let wt_exe = find_wt_exe(backend).unwrap_or_else(|| "wt.exe".to_string());
            push_change(
                &mut plan,
                "explorer",
                "add_open_in_terminal",
                RegHive::Hkcu.format_path(r"Software\Classes\Directory\Background\shell\wt"),
                "<none>".to_string(),
                "Add Open in Windows Terminal to context menu".to_string(),
                false,
                PlannedOp::AddOpenInTerminal { wt_exe },
            );
        }
    }
    if cfg.explorer.enable_taskbar_end_task {
        if !is_win11_23h2 {
            plan.skipped.push(SkippedChange {
                setting: "explorer.enable_taskbar_end_task".to_string(),
                reason: "Requires Windows 11 23H2 (Build 22631+) or newer".to_string(),
            });
        } else {
            check_reg_dword(&mut plan, backend, "explorer", "enable_taskbar_end_task", RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarDeveloperSettings", "TaskbarEndTask", 1);
        }
    }
    if cfg.explorer.disable_search_highlights {
        check_reg_dword(&mut plan, backend, "explorer", "disable_search_highlights", RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\SearchSettings", "IsDynamicSearchBoxEnabled", 0);
    }
    if cfg.explorer.disable_store_app_prompt {
        check_reg_dword(&mut plan, backend, "explorer", "disable_store_app_prompt", RegHive::Hklm, r"SOFTWARE\Policies\Microsoft\Windows\Explorer", "NoUseStoreOpenWith", 1);
    }
    if cfg.explorer.disable_lock_screen_ads {
        check_reg_dword(&mut plan, backend, "explorer", "lock_screen_overlay", RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "RotatingLockScreenOverlayEnabled", 0);
        check_reg_dword(&mut plan, backend, "explorer", "lock_screen_sub", RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-338387Enabled", 0);
    }
    if cfg.explorer.disable_snap_assist_popups {
        check_reg_dword(&mut plan, backend, "explorer", "snap_assist", RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "SnapAssist", 0);
        check_reg_dword(&mut plan, backend, "explorer", "snap_assist_flyout", RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "EnableSnapAssistFlyout", 0);
        check_reg_dword(&mut plan, backend, "explorer", "snap_bar", RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "EnableSnapBar", 0);
    }
    if cfg.explorer.disable_mouse_sticky_corners {
        check_reg_dword(&mut plan, backend, "explorer", "mouse_sticky_corners", RegHive::Hkcu, r"Control Panel\Desktop", "MouseCornerClipLength", 0);
    }

    // 3. Performance
    if cfg.performance.disable_startup_delay {
        check_reg_dword(&mut plan, backend, "performance", "startup_delay", RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Serialize", "StartupDelayInMSec", 0);
    }
    if cfg.performance.disable_edge_background_tasks {
        check_reg_dword(&mut plan, backend, "performance", "edge_startup_boost", RegHive::Hklm, r"SOFTWARE\Policies\Microsoft\Edge", "StartupBoostEnabled", 0);
        check_reg_dword(&mut plan, backend, "performance", "edge_background_mode", RegHive::Hklm, r"SOFTWARE\Policies\Microsoft\Edge", "BackgroundModeEnabled", 0);
    }
    if cfg.performance.disable_fast_startup {
        check_reg_dword(&mut plan, backend, "performance", "disable_fast_startup", RegHive::Hklm, r"SYSTEM\CurrentControlSet\Control\Session Manager\Power", "HiberbootEnabled", 0);
    }
    if cfg.performance.unlock_ultimate_performance && !backend.ultimate_performance_unlocked() {
        push_change(
            &mut plan,
            "performance",
            "unlock_ultimate_performance",
            "powercfg".to_string(),
            "Hidden".to_string(),
            "Unlocked".to_string(),
            false,
            PlannedOp::UnlockUltimatePerformance,
        );
    }
    if cfg.performance.enable_hardware_gpu_scheduling {
        check_reg_dword(&mut plan, backend, "performance", "enable_hardware_gpu_scheduling", RegHive::Hklm, r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers", "HwSchMode", 2);
    }

    // 4. UI Debloat
    if cfg.ui_debloat.enable_dark_mode {
        check_reg_dword(&mut plan, backend, "ui_debloat", "dark_mode_apps", RegHive::Hkcu, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme", 0);
        check_reg_dword(&mut plan, backend, "ui_debloat", "dark_mode_system", RegHive::Hkcu, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize", "SystemUsesLightTheme", 0);
    }
    if cfg.ui_debloat.classic_context_menu {
        if !is_win11 {
            plan.skipped.push(SkippedChange {
                setting: "ui_debloat.classic_context_menu".to_string(),
                reason: "Native to Windows 10 (Windows 11 only)".to_string(),
            });
        } else {
            let subkey = r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32";
            if !backend.reg_key_exists(RegHive::Hkcu, subkey) {
                push_change(
                    &mut plan,
                    "ui_debloat",
                    "classic_context_menu",
                    RegHive::Hkcu.format_path(subkey),
                    "Windows 11 Modern".to_string(),
                    "Windows 10 Classic Style".to_string(),
                    true,
                    PlannedOp::SetRegistryDefault {
                        hive: RegHive::Hkcu,
                        subkey: subkey.to_string(),
                        value: String::new(),
                    },
                );
            }
        }
    }
    if cfg.ui_debloat.left_align_taskbar {
        if !is_win11 {
            plan.skipped.push(SkippedChange {
                setting: "ui_debloat.left_align_taskbar".to_string(),
                reason: "Windows 11 taskbar feature".to_string(),
            });
        } else {
            check_reg_dword(&mut plan, backend, "ui_debloat", "left_align_taskbar", RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "TaskbarAl", 0);
        }
    }
    if cfg.ui_debloat.disable_aero_shake {
        check_reg_dword(&mut plan, backend, "ui_debloat", "disable_aero_shake", RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "DisallowShaking", 1);
    }
    if cfg.ui_debloat.hide_taskbar_copilot_button {
        if !is_win11 {
            plan.skipped.push(SkippedChange {
                setting: "ui_debloat.hide_copilot".to_string(),
                reason: "Windows 11 taskbar feature".to_string(),
            });
        } else {
            check_reg_dword(&mut plan, backend, "ui_debloat", "hide_copilot", RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "ShowCopilotButton", 0);
        }
    }
    if cfg.ui_debloat.hide_taskbar_task_view {
        check_reg_dword(&mut plan, backend, "ui_debloat", "hide_task_view", RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "ShowTaskViewButton", 0);
    }
    if cfg.ui_debloat.hide_taskbar_widgets {
        if !is_win11 {
            plan.skipped.push(SkippedChange {
                setting: "ui_debloat.hide_widgets".to_string(),
                reason: "Windows 11 taskbar feature".to_string(),
            });
        } else {
            check_reg_dword(&mut plan, backend, "ui_debloat", "hide_widgets", RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "TaskbarDa", 0);
        }
    }
    if cfg.ui_debloat.disable_widgets_hover {
        if !is_win11 {
            plan.skipped.push(SkippedChange {
                setting: "ui_debloat.disable_widgets_hover".to_string(),
                reason: "Windows 11 widgets feature".to_string(),
            });
        } else {
            check_reg_dword(&mut plan, backend, "ui_debloat", "disable_widgets_hover", RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "TaskbarDa", 0);
        }
    }
    if cfg.ui_debloat.disable_start_recommendations {
        if !is_win11 {
            plan.skipped.push(SkippedChange {
                setting: "ui_debloat.disable_start_recommendations".to_string(),
                reason: "Windows 11 Start Menu feature".to_string(),
            });
        } else {
            check_reg_dword(&mut plan, backend, "ui_debloat", "disable_start_recommendations", RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Start_IrisRecommendations", 0);
        }
    }
    if cfg.ui_debloat.silence_tips_and_suggestions {
        let cdm = r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";
        check_reg_dword(&mut plan, backend, "ui_debloat", "silence_suggestions_338388", RegHive::Hkcu, cdm, "SubscribedContent-338388Enabled", 0);
        check_reg_dword(&mut plan, backend, "ui_debloat", "silence_suggestions_338389", RegHive::Hkcu, cdm, "SubscribedContent-338389Enabled", 0);
        check_reg_dword(&mut plan, backend, "ui_debloat", "silence_suggestions_353694", RegHive::Hkcu, cdm, "SubscribedContent-353694Enabled", 0);
        check_reg_dword(&mut plan, backend, "ui_debloat", "silence_suggestions_353696", RegHive::Hkcu, cdm, "SubscribedContent-353696Enabled", 0);
        check_reg_dword(&mut plan, backend, "ui_debloat", "soft_landing", RegHive::Hkcu, cdm, "SoftLandingEnabled", 0);
        check_reg_dword(&mut plan, backend, "ui_debloat", "system_pane_suggestions", RegHive::Hkcu, cdm, "SystemPaneSuggestionsEnabled", 0);
    }
    if cfg.ui_debloat.remove_bloatware_apps && !cfg.ui_debloat.bloatware_list.is_empty() {
        let installed = backend.installed_appx_packages();
        for pkg in &cfg.ui_debloat.bloatware_list {
            if !ALLOWED_BLOATWARE.contains(&pkg.as_str()) {
                plan.skipped.push(SkippedChange {
                    setting: "ui_debloat.remove_app".to_string(),
                    reason: format!("{pkg} (not in allowlist)"),
                });
                continue;
            }
            if installed.iter().any(|p| p == pkg) {
                push_change(
                    &mut plan,
                    "ui_debloat",
                    "remove_app",
                    pkg.clone(),
                    format!("{pkg} (installed)"),
                    "Uninstall".to_string(),
                    false,
                    PlannedOp::RemoveAppxPackage { package: pkg.clone() },
                );
            }
        }
    }
    if cfg.ui_debloat.disable_sticky_keys_popup {
        let sk_val = backend.reg_get(RegHive::Hkcu, r"Control Panel\Accessibility\StickyKeys", "Flags");
        let disabled = sk_val
            .as_ref()
            .and_then(|v| v.display().parse::<u32>().ok())
            .is_some_and(|n| (n & 4) == 0);
        if !disabled {
            let disp = sk_val
                .map(|v| format!("Enabled (Flags={})", v.display()))
                .unwrap_or_else(|| "Enabled (Default)".to_string());
            push_change(
                &mut plan,
                "ui_debloat",
                "disable_sticky_keys_popup",
                RegHive::Hkcu.format_path(r"Control Panel\Accessibility\StickyKeys\Flags"),
                disp,
                "Disabled (No Popups)".to_string(),
                false,
                PlannedOp::SetStickyKeysPopupsDisabled,
            );
        }
    }

    // 5. Developer
    if !cfg.developer.defender_dev_exclusions.is_empty() {
        if !backend.is_admin() {
            plan.skipped.push(SkippedChange {
                setting: "developer.defender_dev_exclusions".to_string(),
                reason: "Requires Administrator elevation".to_string(),
            });
        } else {
            let current_excl = backend.defender_exclusions();
            for proc_name in &cfg.developer.defender_dev_exclusions {
                if !current_excl.iter().any(|p| p.eq_ignore_ascii_case(proc_name)) {
                    push_change(
                        &mut plan,
                        "developer",
                        "defender_dev_exclusions",
                        proc_name.clone(),
                        "Not excluded".to_string(),
                        format!("Exclude {proc_name}"),
                        false,
                        PlannedOp::AddDefenderExclusion {
                            process_name: proc_name.clone(),
                        },
                    );
                }
            }
        }
    }
    if cfg.developer.enable_developer_mode {
        check_reg_dword(&mut plan, backend, "developer", "enable_developer_mode", RegHive::Hklm, r"SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock", "AllowDevelopmentWithoutDevLicense", 1);
    }
    if cfg.developer.enable_long_paths {
        check_reg_dword(&mut plan, backend, "developer", "enable_long_paths", RegHive::Hklm, r"SYSTEM\CurrentControlSet\Control\FileSystem", "LongPathsEnabled", 1);
    }
    if cfg.developer.configure_git_autocrlf && backend.find_command("git").is_some() {
        let curr = backend.git_autocrlf();
        if curr.as_deref() != Some("true") {
            push_change(
                &mut plan,
                "developer",
                "git_autocrlf",
                "git config --global core.autocrlf".to_string(),
                curr.unwrap_or_else(|| "<none>".to_string()),
                "true".to_string(),
                false,
                PlannedOp::SetGitAutocrlf { enabled: true },
            );
        }
    }
    if cfg.developer.enable_powershell_shortcuts
        && !is_ps_shortcuts_configured(backend, cfg.developer.require_ctrl_shift_copy_paste)
    {
        push_change(
            &mut plan,
            "developer",
            "powershell_shortcuts",
            "Microsoft.PowerShell_profile.ps1".to_string(),
            "<needs update>".to_string(),
            "Inject shortcuts into Microsoft.PowerShell_profile.ps1".to_string(),
            false,
            PlannedOp::InstallPowershellShortcuts {
                require_ctrl_shift_copy_paste: cfg.developer.require_ctrl_shift_copy_paste,
            },
        );
    }
    if cfg.developer.enable_unix_commands && !is_unix_commands_configured(backend) {
        let has_git_bin = find_git_usr_bin(backend).is_some();
        let (cur_d, des_d) = if has_git_bin {
            ("false", "true")
        } else {
            ("Git GNU tools not installed", "Install Git & enable Unix commands")
        };
        push_change(
            &mut plan,
            "developer",
            "enable_unix_commands",
            r"Git\usr\bin + Profile".to_string(),
            cur_d.to_string(),
            des_d.to_string(),
            false,
            PlannedOp::SetUnixCommands { enabled: true },
        );
    }
    if cfg.developer.enable_terminal_duplicate_tab {
        let dup_bound = wt_settings_paths(backend).iter().any(|p| {
            backend
                .read_file(p)
                .is_some_and(|raw| strip_json_comments(&raw).contains("duplicateTab"))
        });
        if !dup_bound {
            push_change(
                &mut plan,
                "developer",
                "terminal_duplicate_tab",
                "Windows Terminal settings.json".to_string(),
                "Default".to_string(),
                "Ctrl+Shift+D in same CWD".to_string(),
                false,
                PlannedOp::SetTerminalDuplicateTab,
            );
        }
    }
    if cfg.developer.show_cwd_in_tab_title && !is_terminal_tab_title_configured(backend) {
        push_change(
            &mut plan,
            "developer",
            "show_cwd_in_tab_title",
            "PowerShell prompt + WT settings.json".to_string(),
            "false".to_string(),
            "true".to_string(),
            false,
            PlannedOp::SetTerminalTabTitleCwd { enabled: true },
        );
    }
    if cfg.developer.exclude_dev_folders_from_search {
        if !backend.is_admin() {
            plan.skipped.push(SkippedChange {
                setting: "developer.exclude_dev_folders_from_search".to_string(),
                reason: "Requires Administrator elevation".to_string(),
            });
        } else if backend.search_excluded_folders().len() < 4 {
            push_change(
                &mut plan,
                "developer",
                "exclude_dev_folders_from_search",
                "Windows Search SystemIndex".to_string(),
                "<needs update>".to_string(),
                "Exclude dev folders".to_string(),
                false,
                PlannedOp::AddSearchExclusions,
            );
        }
    }
    if cfg.developer.require_ctrl_shift_copy_paste && !is_terminal_copy_paste_configured(backend) {
        push_change(
            &mut plan,
            "developer",
            "terminal_ctrl_shift_copy_paste",
            "Windows Terminal keybindings".to_string(),
            "Default (Ctrl+C/V)".to_string(),
            "Require Ctrl+Shift+C/V".to_string(),
            false,
            PlannedOp::SetTerminalCopyPaste { enabled: true },
        );
    }

    // 6. Windows Update
    if cfg.windows_update.no_auto_restart_logged_on {
        check_reg_dword(&mut plan, backend, "windows_update", "no_auto_restart_logged_on", RegHive::Hklm, r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU", "NoAutoRebootWithLoggedOnUsers", 1);
    }
    if cfg.windows_update.exclude_drivers {
        check_reg_dword(&mut plan, backend, "windows_update", "exclude_drivers", RegHive::Hklm, r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate", "ExcludeWUDriversInQualityUpdate", 1);
    }

    // 7. Network
    if let Some(ref raw_prov) = cfg.network.secure_dns_provider {
        let desired = raw_prov.trim().to_ascii_lowercase();
        if matches!(desired.as_str(), "cloudflare" | "quad9" | "off") {
            let adapters = backend.adapter_dns_list();
            let v4: Vec<&str> = adapters.iter().flat_map(|a| a.ipv4_servers.iter().map(String::as_str)).collect();
            let current = if v4.contains(&"1.1.1.1") || v4.contains(&"1.0.0.1") {
                "cloudflare"
            } else if v4.contains(&"9.9.9.9") || v4.contains(&"149.112.112.112") {
                "quad9"
            } else {
                "off"
            };
            if current != desired {
                if !backend.is_admin() {
                    plan.skipped.push(SkippedChange {
                        setting: "network.secure_dns_provider".to_string(),
                        reason: "Requires Administrator elevation".to_string(),
                    });
                } else {
                    push_change(
                        &mut plan,
                        "network",
                        "secure_dns_provider",
                        "Active Network Adapters".to_string(),
                        current.to_string(),
                        desired.clone(),
                        false,
                        PlannedOp::SetSecureDns { provider: desired },
                    );
                }
            }
        }
    }

    plan
}

fn reg_dword_eq(backend: &dyn SystemBackend, hive: RegHive, subkey: &str, name: &str, want: u32) -> bool {
    backend.reg_get(hive, subkey, name).and_then(|v| v.as_dword()) == Some(want)
}

/// Inspect current machine configuration and return a matching `SaneConfig`.
pub fn export_current_config(backend: &dyn SystemBackend) -> SaneConfig {
    let mut cfg = SaneConfig::default();

    cfg.privacy.disable_telemetry =
        reg_dword_eq(backend, RegHive::Hklm, r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", "AllowTelemetry", 0)
            || reg_dword_eq(backend, RegHive::Hklm, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection", "AllowTelemetry", 0);
    cfg.privacy.disable_advertising_id = reg_dword_eq(backend, RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled", 0);
    cfg.privacy.disable_bing_search =
        reg_dword_eq(backend, RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Search", "BingSearchEnabled", 0)
            || reg_dword_eq(backend, RegHive::Hkcu, r"Software\Policies\Microsoft\Windows\Explorer", "DisableSearchBoxSuggestions", 1);
    cfg.privacy.disable_activity_history = reg_dword_eq(backend, RegHive::Hklm, r"SOFTWARE\Policies\Microsoft\Windows\System", "EnableActivityFeed", 0);
    cfg.privacy.disable_feedback_prompts = reg_dword_eq(backend, RegHive::Hkcu, r"Software\Microsoft\Siuf\Rules", "NumberOfSIUFInPeriod", 0);
    cfg.privacy.disable_telemetry_tasks = backend
        .scheduled_task_state(r"\Microsoft\Windows\Application Experience\", "Microsoft Compatibility Appraiser")
        .or_else(|| backend.scheduled_task_state(r"\Microsoft\Windows\Application Experience\", "Microsoft Compatibility Appraiser Exp"))
        .is_some_and(|s| s.eq_ignore_ascii_case("Disabled"));
    cfg.privacy.disable_suggested_actions = reg_dword_eq(backend, RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\SmartActionPlatform\SmartClipboard", "Disabled", 1);
    cfg.privacy.disable_diagtrack_service = reg_dword_eq(backend, RegHive::Hklm, r"SYSTEM\CurrentControlSet\Services\DiagTrack", "Start", 4);

    cfg.explorer.show_file_extensions = reg_dword_eq(backend, RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "HideFileExt", 0);
    cfg.explorer.show_hidden_files = reg_dword_eq(backend, RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Hidden", 1);
    cfg.explorer.launch_to_this_pc = reg_dword_eq(backend, RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "LaunchTo", 1);
    cfg.explorer.show_full_path_in_title = reg_dword_eq(backend, RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\CabinetState", "FullPath", 1);
    cfg.explorer.show_seconds_in_clock = reg_dword_eq(backend, RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "ShowSecondsInSystemClock", 1);
    cfg.explorer.add_open_with_code = backend.reg_key_exists(RegHive::Hkcu, r"Software\Classes\Directory\Background\shell\VSCode");
    cfg.explorer.add_open_in_terminal = backend.reg_key_exists(RegHive::Hkcu, r"Software\Classes\Directory\Background\shell\wt");
    cfg.explorer.enable_taskbar_end_task = reg_dword_eq(backend, RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarDeveloperSettings", "TaskbarEndTask", 1);
    cfg.explorer.disable_search_highlights = reg_dword_eq(backend, RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\SearchSettings", "IsDynamicSearchBoxEnabled", 0);
    cfg.explorer.disable_store_app_prompt = reg_dword_eq(backend, RegHive::Hklm, r"SOFTWARE\Policies\Microsoft\Windows\Explorer", "NoUseStoreOpenWith", 1);
    cfg.explorer.disable_lock_screen_ads =
        reg_dword_eq(backend, RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "RotatingLockScreenOverlayEnabled", 0)
            && reg_dword_eq(backend, RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-338387Enabled", 0);
    cfg.explorer.disable_snap_assist_popups = reg_dword_eq(backend, RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "SnapAssist", 0);
    cfg.explorer.disable_mouse_sticky_corners = reg_dword_eq(backend, RegHive::Hkcu, r"Control Panel\Desktop", "MouseCornerClipLength", 0);

    cfg.performance.disable_startup_delay = reg_dword_eq(backend, RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Serialize", "StartupDelayInMSec", 0);
    cfg.performance.disable_edge_background_tasks = reg_dword_eq(backend, RegHive::Hklm, r"SOFTWARE\Policies\Microsoft\Edge", "StartupBoostEnabled", 0);
    cfg.performance.disable_fast_startup = reg_dword_eq(backend, RegHive::Hklm, r"SYSTEM\CurrentControlSet\Control\Session Manager\Power", "HiberbootEnabled", 0);
    cfg.performance.unlock_ultimate_performance = backend.ultimate_performance_unlocked();
    cfg.performance.enable_hardware_gpu_scheduling = reg_dword_eq(backend, RegHive::Hklm, r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers", "HwSchMode", 2);

    cfg.ui_debloat.enable_dark_mode =
        reg_dword_eq(backend, RegHive::Hkcu, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme", 0)
            && reg_dword_eq(backend, RegHive::Hkcu, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize", "SystemUsesLightTheme", 0);
    cfg.ui_debloat.classic_context_menu = backend.reg_key_exists(RegHive::Hkcu, r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32");
    cfg.ui_debloat.left_align_taskbar = reg_dword_eq(backend, RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "TaskbarAl", 0);
    cfg.ui_debloat.disable_aero_shake = reg_dword_eq(backend, RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "DisallowShaking", 1);
    cfg.ui_debloat.hide_taskbar_copilot_button = reg_dword_eq(backend, RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "ShowCopilotButton", 0);
    cfg.ui_debloat.hide_taskbar_task_view = reg_dword_eq(backend, RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "ShowTaskViewButton", 0);
    cfg.ui_debloat.hide_taskbar_widgets = reg_dword_eq(backend, RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "TaskbarDa", 0);
    cfg.ui_debloat.disable_widgets_hover = cfg.ui_debloat.hide_taskbar_widgets;
    cfg.ui_debloat.disable_start_recommendations = reg_dword_eq(backend, RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Start_IrisRecommendations", 0);
    cfg.ui_debloat.silence_tips_and_suggestions = reg_dword_eq(backend, RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-338388Enabled", 0);
    cfg.ui_debloat.disable_sticky_keys_popup = backend
        .reg_get(RegHive::Hkcu, r"Control Panel\Accessibility\StickyKeys", "Flags")
        .and_then(|v| v.display().parse::<u32>().ok())
        .is_some_and(|n| (n & 4) == 0);

    cfg.developer.enable_developer_mode = reg_dword_eq(backend, RegHive::Hklm, r"SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock", "AllowDevelopmentWithoutDevLicense", 1);
    cfg.developer.enable_long_paths = reg_dword_eq(backend, RegHive::Hklm, r"SYSTEM\CurrentControlSet\Control\FileSystem", "LongPathsEnabled", 1);
    cfg.developer.configure_git_autocrlf = backend.git_autocrlf().is_some_and(|v| v.eq_ignore_ascii_case("true"));
    cfg.developer.require_ctrl_shift_copy_paste = is_terminal_copy_paste_configured(backend);
    cfg.developer.enable_powershell_shortcuts = is_ps_shortcuts_configured(backend, cfg.developer.require_ctrl_shift_copy_paste);
    cfg.developer.enable_unix_commands = is_unix_commands_configured(backend);
    cfg.developer.enable_terminal_duplicate_tab = wt_settings_paths(backend).iter().any(|p| {
        backend.read_file(p).is_some_and(|raw| strip_json_comments(&raw).contains("duplicateTab"))
    });
    cfg.developer.show_cwd_in_tab_title = is_terminal_tab_title_configured(backend);
    cfg.developer.exclude_dev_folders_from_search = backend.search_excluded_folders().len() >= 4;

    cfg.windows_update.no_auto_restart_logged_on = reg_dword_eq(backend, RegHive::Hklm, r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU", "NoAutoRebootWithLoggedOnUsers", 1);
    cfg.windows_update.exclude_drivers = reg_dword_eq(backend, RegHive::Hklm, r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate", "ExcludeWUDriversInQualityUpdate", 1);

    let v4: Vec<String> = backend.adapter_dns_list().into_iter().flat_map(|a| a.ipv4_servers).collect();
    let provider = if v4.iter().any(|ip| ip == "1.1.1.1" || ip == "1.0.0.1") {
        "cloudflare"
    } else if v4.iter().any(|ip| ip == "9.9.9.9" || ip == "149.112.112.112") {
        "quad9"
    } else {
        "off"
    };
    cfg.network.secure_dns_provider = Some(provider.to_string());

    cfg
}
