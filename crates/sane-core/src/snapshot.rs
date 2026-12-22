//! Atomic snapshot capture, diff comparison, plan application, and full system rollback.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::Local;
use serde::{Deserialize, Serialize};

use crate::backend::{AdapterDns, RegHive, RegValue, SystemBackend, TaskState};
use crate::error::SaneError;
use crate::planner::{
    PlanResult, PlannedOp, SNAPSHOT_REGISTRY_TARGETS, TELEMETRY_TASKS, ps_profile_paths,
    strip_json_comments, wt_settings_paths,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegistrySnapshotEntry {
    #[serde(rename = "Path")]
    pub path: String,
    #[serde(rename = "Name")]
    pub name: String,
    #[serde(rename = "Type")]
    pub val_type: String,
    #[serde(rename = "Value")]
    pub value: Option<RegValue>,
    #[serde(rename = "Existed")]
    pub existed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextMenuSnapshot {
    #[serde(default)]
    pub vscode_directory_background: bool,
    #[serde(default)]
    pub vscode_directory: bool,
    #[serde(default)]
    pub vscode_file: bool,
    #[serde(default)]
    pub terminal_directory_background: bool,
    #[serde(default)]
    pub terminal_directory: bool,
    #[serde(default)]
    pub vscode_drive: bool,
    #[serde(default)]
    pub terminal_drive: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalSnapshot {
    #[serde(default)]
    pub duplicate_tab_bound: bool,
    #[serde(default)]
    pub show_cwd_in_tab_title: bool,
    #[serde(default)]
    pub ctrl_shift_copy_paste: bool,
    #[serde(default)]
    pub unix_commands_configured: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PowerSnapshot {
    #[serde(default)]
    pub ultimate_performance_unlocked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchIndexerSnapshot {
    #[serde(default)]
    pub excluded_folders: Vec<String>,
}

/// Serialized rollback snapshot capturing machine state before tweaks are applied.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemSnapshot {
    #[serde(default)]
    pub timestamp: String,
    #[serde(default)]
    pub is_admin: bool,
    #[serde(default)]
    pub registry: BTreeMap<String, RegistrySnapshotEntry>,
    #[serde(default)]
    pub git: BTreeMap<String, Option<String>>,
    #[serde(default)]
    pub terminal: TerminalSnapshot,
    #[serde(default)]
    pub context_menu: ContextMenuSnapshot,
    #[serde(default)]
    pub power: PowerSnapshot,
    #[serde(default)]
    pub scheduled_tasks: Vec<TaskState>,
    #[serde(default)]
    pub defender_exclusions: Vec<String>,
    #[serde(default)]
    pub defender_target_exclusions: Vec<String>,
    #[serde(default)]
    pub dns_adapters: Vec<AdapterDns>,
    #[serde(default)]
    pub search_indexer: SearchIndexerSnapshot,
    #[serde(default)]
    pub dev_shortcut_profiles: BTreeMap<String, bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotFile {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotCompareEntry {
    pub key: String,
    pub kind: String,
    pub before: String,
    pub after: String,
}

/// Capture all system states touched by Sane Windows before making changes.
pub fn capture_snapshot(backend: &dyn SystemBackend, target_defender: &[String]) -> SystemSnapshot {
    let mut registry = BTreeMap::new();
    for target in SNAPSHOT_REGISTRY_TARGETS {
        let key_id = target.hive.format_snapshot_key(target.subkey, target.name);
        let value = backend.reg_get(target.hive, target.subkey, target.name);
        let existed = value.is_some()
            || (target.name.is_empty() && backend.reg_key_exists(target.hive, target.subkey));
        registry.insert(
            key_id,
            RegistrySnapshotEntry {
                path: target.hive.format_path(target.subkey),
                name: if target.name.is_empty() {
                    "(Default)".to_string()
                } else {
                    target.name.to_string()
                },
                val_type: if target.is_string { "String" } else { "DWord" }.to_string(),
                value,
                existed,
            },
        );
    }

    let mut git = BTreeMap::new();
    git.insert("core.autocrlf".to_string(), backend.git_autocrlf());

    let context_menu = ContextMenuSnapshot {
        vscode_directory_background: backend.reg_key_exists(RegHive::Hkcu, r"Software\Classes\Directory\Background\shell\VSCode"),
        vscode_directory: backend.reg_key_exists(RegHive::Hkcu, r"Software\Classes\Directory\shell\VSCode"),
        vscode_file: backend.reg_key_exists(RegHive::Hkcu, r"Software\Classes\*\shell\VSCode"),
        terminal_directory_background: backend.reg_key_exists(RegHive::Hkcu, r"Software\Classes\Directory\Background\shell\wt"),
        terminal_directory: backend.reg_key_exists(RegHive::Hkcu, r"Software\Classes\Directory\shell\wt"),
        vscode_drive: backend.reg_key_exists(RegHive::Hkcu, r"Software\Classes\Drive\shell\VSCode"),
        terminal_drive: backend.reg_key_exists(RegHive::Hkcu, r"Software\Classes\Drive\shell\wt"),
    };

    let scheduled_tasks = TELEMETRY_TASKS
        .iter()
        .map(|(path, name)| TaskState {
            path: (*path).to_string(),
            name: (*name).to_string(),
            state: backend.scheduled_task_state(path, name),
        })
        .collect();

    let mut dev_shortcut_profiles = BTreeMap::new();
    for p in ps_profile_paths(backend) {
        let has = backend
            .read_file(&p)
            .is_some_and(|raw| raw.contains("# >>> Sane Windows Developer Ergonomics >>>"));
        dev_shortcut_profiles.insert(p, has);
    }

    SystemSnapshot {
        timestamp: Local::now().to_rfc3339(),
        is_admin: backend.is_admin(),
        registry,
        git,
        terminal: TerminalSnapshot {
            duplicate_tab_bound: wt_settings_paths(backend).iter().any(|p| {
                backend
                    .read_file(p)
                    .is_some_and(|raw| strip_json_comments(&raw).contains("duplicateTab"))
            }),
            show_cwd_in_tab_title: ps_profile_paths(backend).iter().all(|p| {
                backend
                    .read_file(p)
                    .is_some_and(|raw| raw.contains("# >>> Sane Windows Tab Title CWD >>>"))
            }),
            ctrl_shift_copy_paste: false,
            unix_commands_configured: ps_profile_paths(backend).iter().all(|p| {
                backend
                    .read_file(p)
                    .is_some_and(|raw| raw.contains("# >>> Sane Windows Unix Commands >>>"))
            }),
        },
        context_menu,
        power: PowerSnapshot {
            ultimate_performance_unlocked: backend.ultimate_performance_unlocked(),
        },
        scheduled_tasks,
        defender_exclusions: backend.defender_exclusions(),
        defender_target_exclusions: target_defender.to_vec(),
        dns_adapters: backend.adapter_dns_list(),
        search_indexer: SearchIndexerSnapshot {
            excluded_folders: backend.search_excluded_folders(),
        },
        dev_shortcut_profiles,
    }
}

/// Atomically save `snapshot` to both a timestamped file and `latest.json`.
pub fn save_snapshot(snapshots_dir: &Path, snap: &SystemSnapshot) -> Result<PathBuf, SaneError> {
    fs::create_dir_all(snapshots_dir)?;
    let ts = Local::now().format("%Y%m%d_%H%M%S");
    let snap_path = snapshots_dir.join(format!("snapshot_{ts}.json"));
    let latest_path = snapshots_dir.join("latest.json");
    let json = serde_json::to_string_pretty(snap).map_err(|e| SaneError::Json(e.to_string()))?;

    let tmp_snap = snapshots_dir.join(format!(".snapshot_{ts}.tmp"));
    fs::write(&tmp_snap, &json)?;
    fs::rename(&tmp_snap, &snap_path)?;

    let tmp_latest = snapshots_dir.join(".latest.tmp");
    fs::write(&tmp_latest, &json)?;
    fs::rename(&tmp_latest, &latest_path)?;

    Ok(snap_path)
}

pub fn load_snapshot(path: &Path) -> Result<SystemSnapshot, SaneError> {
    let raw = fs::read_to_string(path)?;
    let clean = raw.trim_start_matches('\u{feff}');
    serde_json::from_str::<SystemSnapshot>(clean).map_err(|e| SaneError::Json(e.to_string()))
}

pub fn list_snapshots(snapshots_dir: &Path) -> Vec<SnapshotFile> {
    let Ok(entries) = fs::read_dir(snapshots_dir) else {
        return Vec::new();
    };
    let mut list: Vec<SnapshotFile> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            if name == "latest.json" || (name.starts_with("snapshot_") && name.ends_with(".json")) {
                Some(SnapshotFile {
                    name,
                    path: e.path().to_string_lossy().to_string(),
                })
            } else {
                None
            }
        })
        .collect();
    list.sort_by(|a, b| b.name.cmp(&a.name));
    list
}

pub fn compare_snapshots(a: &SystemSnapshot, b: &SystemSnapshot) -> Vec<SnapshotCompareEntry> {
    let mut diffs = Vec::new();
    let mut keys: Vec<&String> = a.registry.keys().chain(b.registry.keys()).collect();
    keys.sort();
    keys.dedup();
    for key in keys {
        let va = a.registry.get(key);
        let vb = b.registry.get(key);
        match (va.filter(|x| x.existed), vb.filter(|x| x.existed)) {
            (Some(ea), None) => diffs.push(SnapshotCompareEntry {
                key: key.clone(),
                kind: "REMOVED".into(),
                before: ea.value.as_ref().map_or_else(String::new, RegValue::display),
                after: "<none>".into(),
            }),
            (None, Some(eb)) => diffs.push(SnapshotCompareEntry {
                key: key.clone(),
                kind: "ADDED".into(),
                before: "<none>".into(),
                after: eb.value.as_ref().map_or_else(String::new, RegValue::display),
            }),
            (Some(ea), Some(eb)) if ea.value != eb.value => diffs.push(SnapshotCompareEntry {
                key: key.clone(),
                kind: "CHANGED".into(),
                before: ea.value.as_ref().map_or_else(String::new, RegValue::display),
                after: eb.value.as_ref().map_or_else(String::new, RegValue::display),
            }),
            _ => {}
        }
    }
    diffs
}

fn set_context_menu_entry(
    backend: &mut dyn SystemBackend,
    subkey: &str,
    label: &str,
    icon: &str,
    command: &str,
) -> Result<(), SaneError> {
    backend.reg_set_subkey_default(RegHive::Hkcu, subkey, label)?;
    backend.reg_set(RegHive::Hkcu, subkey, "Icon", RegValue::String(icon.to_string()))?;
    backend.reg_set_subkey_default(RegHive::Hkcu, &format!(r"{subkey}\command"), command)?;
    Ok(())
}

fn upsert_profile_block(existing: &str, marker_start: &str, marker_end: &str, snippet: &str) -> String {
    if let (Some(s), Some(e_start)) = (existing.find(marker_start), existing.find(marker_end)) {
        if e_start >= s {
            let e_end = e_start + marker_end.len();
            return format!("{}{snippet}{}", &existing[..s], &existing[e_end..]);
        }
    }
    let trimmed = existing.trim_end();
    if trimmed.is_empty() {
        format!("{snippet}\r\n")
    } else {
        format!("{trimmed}\r\n\r\n{snippet}\r\n")
    }
}

fn remove_profile_block(existing: &str, marker_start: &str, marker_end: &str) -> Option<String> {
    let s = existing.find(marker_start)?;
    let e_rel = existing[s..].find(marker_end)?;
    let e = s + e_rel + marker_end.len();
    let combined = format!("{}{}", existing[..s].trim_end(), existing[e..].trim_start_matches(['\r', '\n']));
    let trimmed = combined.trim();
    Some(if trimmed.is_empty() {
        String::new()
    } else {
        format!("{trimmed}\r\n")
    })
}

fn update_wt_json(backend: &mut dyn SystemBackend, mut mutator: impl FnMut(&mut serde_json::Value)) -> Result<(), SaneError> {
    for wt_path in wt_settings_paths(backend) {
        let Some(raw) = backend.read_file(&wt_path) else {
            continue;
        };
        let Ok(mut doc) = serde_json::from_str::<serde_json::Value>(&strip_json_comments(&raw)) else {
            continue;
        };
        mutator(&mut doc);
        let serialized = serde_json::to_string_pretty(&doc).map_err(|e| SaneError::Json(e.to_string()))?;
        backend.write_file(&wt_path, &serialized)?;
    }
    Ok(())
}

/// Apply all operations in `plan` after capturing a safety snapshot.
pub fn apply_plan(
    plan: &PlanResult,
    backend: &mut dyn SystemBackend,
    no_explorer_restart: bool,
) -> Result<usize, SaneError> {
    let mut applied = 0usize;
    let mut needs_explorer_restart = false;

    for change in &plan.changes {
        let Some(ref op) = change.op else { continue };
        match op {
            PlannedOp::SetRegistry { hive, subkey, name, desired } => {
                backend.reg_set(*hive, subkey, name, desired.clone())?;
            }
            PlannedOp::SetRegistryDefault { hive, subkey, value } => {
                backend.reg_set_subkey_default(*hive, subkey, value)?;
            }
            PlannedOp::DisableTelemetryTasks { tasks } => {
                for (path, name) in tasks {
                    backend.set_scheduled_task_enabled(path, name, false)?;
                }
            }
            PlannedOp::AddOpenWithCode { code_exe } => {
                let cmd_v = format!("\"{code_exe}\" \"%V\"");
                let cmd_1 = format!("\"{code_exe}\" \"%1\"");
                set_context_menu_entry(backend, r"Software\Classes\Directory\Background\shell\VSCode", "Open with Code", code_exe, &cmd_v)?;
                set_context_menu_entry(backend, r"Software\Classes\Directory\shell\VSCode", "Open with Code", code_exe, &cmd_1)?;
                set_context_menu_entry(backend, r"Software\Classes\*\shell\VSCode", "Open with Code", code_exe, &cmd_1)?;
                set_context_menu_entry(backend, r"Software\Classes\Drive\shell\VSCode", "Open with Code", code_exe, &cmd_1)?;
            }
            PlannedOp::AddOpenInTerminal { wt_exe } => {
                let cmd_v = format!("\"{wt_exe}\" -d \"%V\"");
                let cmd_1 = format!("\"{wt_exe}\" -d \"%1\"");
                set_context_menu_entry(backend, r"Software\Classes\Directory\Background\shell\wt", "Open in Windows Terminal", wt_exe, &cmd_v)?;
                set_context_menu_entry(backend, r"Software\Classes\Directory\shell\wt", "Open in Windows Terminal", wt_exe, &cmd_1)?;
                set_context_menu_entry(backend, r"Software\Classes\Drive\shell\wt", "Open in Windows Terminal", wt_exe, &cmd_1)?;
            }
            PlannedOp::UnlockUltimatePerformance => {
                backend.unlock_ultimate_performance()?;
            }
            PlannedOp::SetStickyKeysPopupsDisabled => {
                backend.reg_set(RegHive::Hkcu, r"Control Panel\Accessibility\StickyKeys", "Flags", RegValue::String("506".into()))?;
                backend.reg_set(RegHive::Hkcu, r"Control Panel\Accessibility\ToggleKeys", "Flags", RegValue::String("58".into()))?;
                backend.reg_set(RegHive::Hkcu, r"Control Panel\Accessibility\Keyboard Response", "Flags", RegValue::String("122".into()))?;
            }
            PlannedOp::RemoveAppxPackage { package } => {
                backend.remove_appx_package(package)?;
            }
            PlannedOp::AddDefenderExclusion { process_name } => {
                backend.add_defender_exclusion(process_name)?;
            }
            PlannedOp::SetGitAutocrlf { enabled } => {
                backend.set_git_autocrlf(*enabled)?;
            }
            PlannedOp::InstallPowershellShortcuts { require_ctrl_shift_copy_paste } => {
                let start = "# >>> Sane Windows Developer Ergonomics >>>";
                let end = "# <<< Sane Windows Developer Ergonomics <<<";
                let cp_block = if *require_ctrl_shift_copy_paste {
                    "\r\nSet-PSReadLineKeyHandler -Chord 'Ctrl+Shift+c', 'Ctrl+Shift+C' -Function Copy -ErrorAction SilentlyContinue\r\nSet-PSReadLineKeyHandler -Chord 'Ctrl+Shift+v', 'Ctrl+Shift+V' -Function Paste -ErrorAction SilentlyContinue\r\nSet-PSReadLineKeyHandler -Chord 'Ctrl+v' -ScriptBlock { } -ErrorAction SilentlyContinue\r\nSet-PSReadLineKeyHandler -Chord 'Ctrl+c' -Function CancelLine -ErrorAction SilentlyContinue"
                } else {
                    ""
                };
                let snippet = format!(
                    "{start}\r\nif (-not (Get-Command which -ErrorAction SilentlyContinue)) {{ Set-Alias -Name which -Value Get-Command -Scope Global }}\r\nif (-not (Get-Command ll -ErrorAction SilentlyContinue)) {{ function global:ll {{ Get-ChildItem -Path $args }} }}\r\nif (Get-Module -ListAvailable -Name PSReadLine) {{ Set-PSReadLineOption -PredictionSource History -ErrorAction SilentlyContinue{cp_block} }}\r\n{end}"
                );
                for prof in ps_profile_paths(backend) {
                    let existing = backend.read_file(&prof).unwrap_or_default();
                    let next = upsert_profile_block(&existing, start, end, &snippet);
                    backend.write_file(&prof, &next)?;
                }
            }
            PlannedOp::SetUnixCommands { enabled: _ } => {
                let start = "# >>> Sane Windows Unix Commands >>>";
                let end = "# <<< Sane Windows Unix Commands <<<";
                let snippet = format!(
                    "{start}\r\nforeach ($__sanePin in @('rm','grep','nano','ls','cat','cp','mv','find','sed','awk','touch','head','tail','wc','which')) {{ Remove-Item \"Alias:$__sanePin\" -Force -ErrorAction SilentlyContinue; Set-Alias -Name $__sanePin -Value \"$__sanePin.exe\" -Scope Global -ErrorAction SilentlyContinue }}\r\n{end}"
                );
                for prof in ps_profile_paths(backend) {
                    let existing = backend.read_file(&prof).unwrap_or_default();
                    let next = upsert_profile_block(&existing, start, end, &snippet);
                    backend.write_file(&prof, &next)?;
                }
            }
            PlannedOp::SetTerminalDuplicateTab => {
                let osc_start = "# >>> Windows Terminal CWD Tracker (Duplicate Tab Support) >>>";
                let osc_end = "# <<< Windows Terminal CWD Tracker (Duplicate Tab Support) <<<";
                let osc_snippet = format!(
                    "{osc_start}\r\nif (-not $global:__WT_CWD_TRACKER_LOADED) {{ $global:__WT_CWD_TRACKER_LOADED = $true; function global:prompt {{ [Console]::Write(\"$([char]27)]9;9;`\"$($PWD.Path)`\"$([char]27)\\\"); \"PS $($PWD.Path)> \" }} }}\r\n{osc_end}"
                );
                for prof in ps_profile_paths(backend) {
                    let existing = backend.read_file(&prof).unwrap_or_default();
                    let next = upsert_profile_block(&existing, osc_start, osc_end, &osc_snippet);
                    backend.write_file(&prof, &next)?;
                }
                update_wt_json(backend, |doc| {
                    let obj = doc.as_object_mut();
                    if let Some(root) = obj {
                        let kbs = root
                            .entry("keybindings")
                            .or_insert_with(|| serde_json::json!([]))
                            .as_array_mut();
                        if let Some(arr) = kbs {
                            if !arr.iter().any(|k| k["keys"].as_str() == Some("ctrl+shift+d")) {
                                arr.push(serde_json::json!({ "command": "duplicateTab", "keys": "ctrl+shift+d" }));
                            }
                        }
                    }
                })?;
            }
            PlannedOp::SetTerminalTabTitleCwd { enabled: _ } => {
                let start = "# >>> Sane Windows Tab Title CWD >>>";
                let end = "# <<< Sane Windows Tab Title CWD <<<";
                let snippet = format!(
                    "{start}\r\n$maxLen = 17\r\n{end}"
                );
                for prof in ps_profile_paths(backend) {
                    let existing = backend.read_file(&prof).unwrap_or_default();
                    let next = upsert_profile_block(&existing, start, end, &snippet);
                    backend.write_file(&prof, &next)?;
                }
            }
            PlannedOp::SetTerminalCopyPaste { enabled: _ } => {
                update_wt_json(backend, |doc| {
                    if let Some(root) = doc.as_object_mut() {
                        let kbs = root
                            .entry("keybindings")
                            .or_insert_with(|| serde_json::json!([]))
                            .as_array_mut();
                        if let Some(arr) = kbs {
                            arr.retain(|k| {
                                !matches!(
                                    k.get("keys").and_then(|v| v.as_str()),
                                    Some("ctrl+c" | "ctrl+v" | "ctrl+shift+c" | "ctrl+shift+v")
                                )
                            });
                            arr.push(serde_json::json!({ "command": { "action": "copy", "singleLine": false }, "keys": "ctrl+shift+c" }));
                            arr.push(serde_json::json!({ "command": "paste", "keys": "ctrl+shift+v" }));
                            arr.push(serde_json::json!({ "command": "unbound", "keys": "ctrl+v" }));
                            arr.push(serde_json::json!({ "command": "unbound", "keys": "ctrl+c" }));
                        }
                    }
                })?;
            }
            PlannedOp::AddSearchExclusions => {
                backend.add_search_exclusions(&["node_modules", ".venv", "target", ".cargo"])?;
            }
            PlannedOp::SetSecureDns { provider } => {
                backend.set_adapter_dns(provider)?;
            }
        }
        applied += 1;
        if change.affects_explorer {
            needs_explorer_restart = true;
        }
    }

    if needs_explorer_restart && !no_explorer_restart {
        let _ = backend.restart_explorer();
    }
    Ok(applied)
}

/// Summary counts returned after reverting a snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct RevertSummary {
    pub reverted: usize,
    pub skipped_admin: usize,
}

/// Restore machine state back to `snap`, honoring admin permissions and closing scheduled-task / Defender gaps.
pub fn revert_snapshot(
    snap: &SystemSnapshot,
    backend: &mut dyn SystemBackend,
    no_explorer_restart: bool,
) -> Result<RevertSummary, SaneError> {
    let mut summary = RevertSummary::default();

    // 1. Registry entries
    for entry in snap.registry.values() {
        let Some((hive, subkey)) = RegHive::parse_ps_path(&entry.path) else {
            continue;
        };
        let requires_admin = hive == RegHive::Hklm || subkey.contains("\\Policies\\");
        let val_name = if entry.name == "(Default)" { "" } else { entry.name.as_str() };
        let curr = backend.reg_get(hive, subkey, val_name);
        let curr_exists = curr.is_some() || (val_name.is_empty() && backend.reg_key_exists(hive, subkey));

        if !entry.existed {
            if curr_exists {
                if requires_admin && !backend.is_admin() {
                    summary.skipped_admin += 1;
                    continue;
                }
                if val_name.is_empty() {
                    backend.reg_delete_tree(hive, subkey)?;
                } else {
                    backend.reg_delete_value(hive, subkey, val_name)?;
                }
                summary.reverted += 1;
            }
        } else if curr != entry.value {
            if requires_admin && !backend.is_admin() {
                summary.skipped_admin += 1;
                continue;
            }
            if let Some(ref orig) = entry.value {
                backend.reg_set(hive, subkey, val_name, orig.clone())?;
                summary.reverted += 1;
            }
        }
    }

    // 2. Context menu keys absent in snapshot
    let menu_checks = [
        (snap.context_menu.vscode_directory_background, r"Software\Classes\Directory\Background\shell\VSCode"),
        (snap.context_menu.vscode_directory, r"Software\Classes\Directory\shell\VSCode"),
        (snap.context_menu.vscode_file, r"Software\Classes\*\shell\VSCode"),
        (snap.context_menu.vscode_drive, r"Software\Classes\Drive\shell\VSCode"),
        (snap.context_menu.terminal_directory_background, r"Software\Classes\Directory\Background\shell\wt"),
        (snap.context_menu.terminal_directory, r"Software\Classes\Directory\shell\wt"),
        (snap.context_menu.terminal_drive, r"Software\Classes\Drive\shell\wt"),
    ];
    for (existed, subkey) in menu_checks {
        if !existed && backend.reg_key_exists(RegHive::Hkcu, subkey) {
            backend.reg_delete_tree(RegHive::Hkcu, subkey)?;
            summary.reverted += 1;
        }
    }

    // 3. Scheduled tasks (closes open issue #4)
    for task in &snap.scheduled_tasks {
        let Some(ref orig_state) = task.state else { continue };
        if orig_state.eq_ignore_ascii_case("Disabled") {
            continue;
        }
        if backend
            .scheduled_task_state(&task.path, &task.name)
            .is_some_and(|s| s.eq_ignore_ascii_case("Disabled"))
        {
            if !backend.is_admin() {
                summary.skipped_admin += 1;
                continue;
            }
            backend.set_scheduled_task_enabled(&task.path, &task.name, true)?;
            summary.reverted += 1;
        }
    }

    // 4. Defender exclusions (closes open issue #4)
    let has_target_filter = !snap.defender_target_exclusions.is_empty();
    for proc_name in backend.defender_exclusions() {
        let was_orig = snap
            .defender_exclusions
            .iter()
            .any(|p| p.eq_ignore_ascii_case(&proc_name));
        let in_targets = !has_target_filter
            || snap
                .defender_target_exclusions
                .iter()
                .any(|p| p.eq_ignore_ascii_case(&proc_name));
        if !was_orig && in_targets {
            if !backend.is_admin() {
                summary.skipped_admin += 1;
                continue;
            }
            backend.remove_defender_exclusion(&proc_name)?;
            summary.reverted += 1;
        }
    }

    // 5. Adapter DNS
    if !snap.dns_adapters.is_empty() {
        if backend.is_admin() {
            summary.reverted += backend.restore_adapter_dns(&snap.dns_adapters)?;
        } else {
            summary.skipped_admin += 1;
        }
    }

    // 6. Git autocrlf
    if let Some(Some(orig_crlf)) = snap.git.get("core.autocrlf") {
        if backend.git_autocrlf().as_deref() != Some(orig_crlf.as_str()) {
            backend.set_git_autocrlf(orig_crlf.eq_ignore_ascii_case("true"))?;
            summary.reverted += 1;
        }
    }

    // 7. Search indexer exclusions added after snapshot
    let added_exclusions: Vec<&str> = ["node_modules", ".venv", "target", ".cargo"]
        .into_iter()
        .filter(|f| {
            !snap.search_indexer.excluded_folders.iter().any(|s| s == f)
                && backend.search_excluded_folders().iter().any(|c| c == f)
        })
        .collect();
    if !added_exclusions.is_empty() {
        if backend.is_admin() {
            backend.remove_search_exclusions(&added_exclusions)?;
            summary.reverted += added_exclusions.len();
        } else {
            summary.skipped_admin += 1;
        }
    }

    // 8. PowerShell profile markers added after snapshot
    let marker_pairs = [
        ("# >>> Sane Windows Developer Ergonomics >>>", "# <<< Sane Windows Developer Ergonomics <<<"),
        ("# >>> Sane Windows Tab Title CWD >>>", "# <<< Sane Windows Tab Title CWD <<<"),
        ("# >>> Sane Windows Unix Commands >>>", "# <<< Sane Windows Unix Commands <<<"),
        ("# >>> Windows Terminal CWD Tracker (Duplicate Tab Support) >>>", "# <<< Windows Terminal CWD Tracker (Duplicate Tab Support) <<<"),
    ];
    for prof in ps_profile_paths(backend) {
        let had_before = snap.dev_shortcut_profiles.get(&prof).copied().unwrap_or(false);
        if had_before {
            continue;
        }
        if let Some(mut content) = backend.read_file(&prof) {
            let mut changed = false;
            for (ms, me) in marker_pairs {
                if let Some(updated) = remove_profile_block(&content, ms, me) {
                    content = updated;
                    changed = true;
                }
            }
            if changed {
                backend.write_file(&prof, &content)?;
                summary.reverted += 1;
            }
        }
    }

    if summary.reverted > 0 && !no_explorer_restart {
        let _ = backend.restart_explorer();
    }
    Ok(summary)
}
