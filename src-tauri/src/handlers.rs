//! Shared workspace state, Tauri IPC commands, and JSON API dispatcher.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sane_core::{
    LiveWindowsBackend, SaneConfig, SystemBackend, apply_plan, capture_snapshot,
    clean_targets, compute_plan, export_current_config, export_ps1_script, format_byte_size,
    list_snapshots, load_config_yaml, load_snapshot, probe_all_tools, revert_snapshot,
    run_tool_action, save_config_yaml, save_snapshot, scan_cleanup_targets,
};
use sane_core::catalog::all_category_specs;

#[derive(Clone)]
pub struct AppState {
    pub workspace: PathBuf,
}

impl AppState {
    pub fn new(workspace: PathBuf) -> Self {
        Self { workspace }
    }

    pub fn display_workspace(&self) -> String {
        let raw = self.workspace.to_string_lossy().to_string();
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            if raw.to_ascii_lowercase().starts_with(&local.to_ascii_lowercase()) {
                return format!("%LOCALAPPDATA%{}", &raw[local.len()..]);
            }
        }
        if let Ok(profile) = std::env::var("USERPROFILE") {
            if raw.to_ascii_lowercase().starts_with(&profile.to_ascii_lowercase()) {
                return format!("%USERPROFILE%{}", &raw[profile.len()..]);
            }
        }
        raw
    }

    fn prefs_path(&self) -> PathBuf {
        self.workspace.join("ui-prefs.json")
    }

    pub fn read_theme(&self) -> String {
        fs::read_to_string(self.prefs_path())
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .and_then(|v| v["theme"].as_str().map(str::to_string))
            .filter(|t| t == "light" || t == "dark")
            .unwrap_or_default()
    }

    pub fn write_theme(&self, theme: &str) {
        let clean = if theme == "light" || theme == "dark" { theme } else { "" };
        let body = serde_json::json!({ "theme": clean });
        let _ = fs::write(self.prefs_path(), body.to_string());
    }

    fn config_path(&self, profile: Option<&str>) -> PathBuf {
        match profile {
            Some(p) if !p.is_empty() => self.workspace.join("profiles").join(format!("{p}.yaml")),
            _ => self.workspace.join("config.yaml"),
        }
    }

    pub fn load_config(&self, profile: Option<&str>) -> SaneConfig {
        let path = self.config_path(profile);
        fs::read_to_string(path)
            .ok()
            .and_then(|raw| load_config_yaml(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save_config(&self, cfg: &SaneConfig) -> Result<(), String> {
        let yaml = save_config_yaml(cfg, "# Sane Windows Configuration\n");
        fs::write(self.config_path(None), yaml).map_err(|e| e.to_string())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthPayload {
    pub ok: bool,
    pub workspace: String,
    pub workspace_display: String,
    pub version: &'static str,
    pub is_admin: bool,
    pub theme: String,
}

pub fn build_health(state: &AppState) -> HealthPayload {
    let backend = LiveWindowsBackend::new();
    HealthPayload {
        ok: true,
        workspace: state.workspace.to_string_lossy().to_string(),
        workspace_display: state.display_workspace(),
        version: env!("CARGO_PKG_VERSION"),
        is_admin: backend.is_admin(),
        theme: state.read_theme(),
    }
}

#[derive(Deserialize)]
pub struct ApplyReq {
    pub config: SaneConfig,
    #[serde(rename = "createRestorePoint", default)]
    pub create_restore_point: bool,
}

pub fn handle_api_json(state: &AppState, method: &str, req_path: &str, body: &str) -> String {
    let path_only = req_path.split('?').next().unwrap_or(req_path);
    match (method, path_only) {
        ("GET", "/api/health") => serde_json::to_string(&build_health(state)).unwrap_or_default(),
        ("POST", "/api/prefs") => {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(body) {
                state.write_theme(v["theme"].as_str().unwrap_or(""));
            }
            r#"{"ok":true}"#.to_string()
        }
        ("GET", "/api/config") => {
            let profile = req_path
                .split("profile=")
                .nth(1)
                .map(|s| s.split('&').next().unwrap_or(""));
            let cfg = state.load_config(profile);
            serde_json::json!({
                "ok": true,
                "config": cfg,
                "catalog": all_category_specs(),
            })
            .to_string()
        }
        ("POST", "/api/config") => {
            let Ok(v) = serde_json::from_str::<serde_json::Value>(body) else {
                return r#"{"ok":false,"output":"Invalid config JSON"}"#.to_string();
            };
            let Ok(cfg) = serde_json::from_value::<SaneConfig>(v["config"].clone()) else {
                return r#"{"ok":false,"output":"Invalid config schema"}"#.to_string();
            };
            match state.save_config(&cfg) {
                Ok(()) => r#"{"ok":true,"output":"Updated config.yaml"}"#.to_string(),
                Err(e) => serde_json::json!({ "ok": false, "output": e }).to_string(),
            }
        }
        ("POST", "/api/config/export") => {
            let backend = LiveWindowsBackend::new();
            let cfg = export_current_config(&backend);
            let yaml = save_config_yaml(&cfg, "# Exported by Sane Windows\n");
            let out_path = state.workspace.join("config.exported.yaml");
            let _ = fs::write(&out_path, &yaml);
            serde_json::json!({
                "ok": true,
                "output": format!("Exported current configuration to {}", out_path.display()),
                "yaml": yaml,
            })
            .to_string()
        }
        ("POST", "/api/config/export-ps1") => {
            let cfg = serde_json::from_str::<serde_json::Value>(body)
                .ok()
                .and_then(|v| serde_json::from_value::<SaneConfig>(v["config"].clone()).ok())
                .unwrap_or_else(|| state.load_config(None));
            let ps1 = export_ps1_script(&cfg);
            serde_json::json!({
                "ok": true,
                "output": "Generated standalone PowerShell script preview.",
                "ps1": ps1,
            })
            .to_string()
        }
        ("GET", "/api/snapshots") => {
            let snaps = list_snapshots(&state.workspace.join("snapshots"));
            serde_json::json!({ "ok": true, "snapshots": snaps }).to_string()
        }
        ("POST", "/api/setup/preview") => {
            let cfg = serde_json::from_str::<serde_json::Value>(body)
                .ok()
                .and_then(|v| serde_json::from_value::<SaneConfig>(v["config"].clone()).ok())
                .unwrap_or_else(|| state.load_config(None));
            let backend = LiveWindowsBackend::new();
            let plan = compute_plan(&cfg, &backend);
            serde_json::json!({
                "ok": true,
                "output": format!("Planned {} change(s).", plan.changes.len()),
                "plan": plan,
            })
            .to_string()
        }
        ("POST", "/api/setup/apply") => {
            let req = serde_json::from_str::<ApplyReq>(body);
            let (cfg, restore) = match req {
                Ok(r) => (r.config, r.create_restore_point),
                Err(_) => (state.load_config(None), false),
            };
            let mut backend = LiveWindowsBackend::new();
            let plan = compute_plan(&cfg, &backend);
            let snap = capture_snapshot(&backend, &cfg.developer.defender_dev_exclusions);
            if let Err(e) = save_snapshot(&state.workspace.join("snapshots"), &snap) {
                return serde_json::json!({ "ok": false, "output": e.to_string() }).to_string();
            }
            if restore {
                let _ = backend.create_restore_point("SaneWindows Pre-Setup");
            }
            match apply_plan(&plan, &mut backend, true) {
                Ok(n) => serde_json::json!({ "ok": true, "output": format!("Applied {n} change(s).") }).to_string(),
                Err(e) => serde_json::json!({ "ok": false, "output": e.to_string() }).to_string(),
            }
        }
        ("POST", "/api/setup/revert") => {
            let name = serde_json::from_str::<serde_json::Value>(body)
                .ok()
                .and_then(|v| v["snapshot"].as_str().map(str::to_string))
                .unwrap_or_default();
            let file_name = Path::new(&name).file_name().and_then(|s| s.to_str()).unwrap_or("");
            let snap_path = state.workspace.join("snapshots").join(file_name);
            if file_name.is_empty() || !snap_path.is_file() {
                return r#"{"ok":false,"output":"Snapshot not found."}"#.to_string();
            }
            let Ok(snap) = load_snapshot(&snap_path) else {
                return r#"{"ok":false,"output":"Failed to read snapshot JSON."}"#.to_string();
            };
            let mut backend = LiveWindowsBackend::new();
            match revert_snapshot(&snap, &mut backend, true) {
                Ok(res) => serde_json::json!({
                    "ok": true,
                    "output": format!("Reverted {} setting(s) (skipped admin: {}).", res.reverted, res.skipped_admin),
                })
                .to_string(),
                Err(e) => serde_json::json!({ "ok": false, "output": e.to_string() }).to_string(),
            }
        }
        ("POST", "/api/cleanup/scan") => {
            let days = serde_json::from_str::<serde_json::Value>(body)
                .ok()
                .and_then(|v| v["minAgeDays"].as_u64())
                .unwrap_or(0) as u32;
            let backend = LiveWindowsBackend::new();
            serde_json::to_string(&scan_cleanup_targets(&backend, days)).unwrap_or_default()
        }
        ("POST", "/api/cleanup/run") => {
            let parsed = serde_json::from_str::<serde_json::Value>(body).unwrap_or_default();
            let days = parsed["minAgeDays"].as_u64().unwrap_or(0) as u32;
            let ids: Vec<String> = parsed["targetIds"]
                .as_array()
                .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
                .unwrap_or_default();
            if ids.is_empty() {
                return r#"{"ok":false,"output":"Scan first, then select at least one target."}"#.to_string();
            }
            let mut backend = LiveWindowsBackend::new();
            match clean_targets(&mut backend, &ids, days) {
                Ok((bytes, names)) => serde_json::json!({
                    "ok": true,
                    "output": format!("Cleaned {} target(s), reclaimed {}.", names.len(), format_byte_size(bytes)),
                })
                .to_string(),
                Err(e) => serde_json::json!({ "ok": false, "output": e.to_string() }).to_string(),
            }
        }
        ("POST" | "GET", "/api/tooling/status") => {
            let backend = LiveWindowsBackend::new();
            let tools = probe_all_tools(&backend);
            serde_json::json!({ "ok": true, "output": "", "tools": tools }).to_string()
        }
        ("POST", "/api/tooling/action") => {
            let parsed = serde_json::from_str::<serde_json::Value>(body).unwrap_or_default();
            let mode = parsed["mode"].as_str().unwrap_or("status");
            let tool = parsed["tool"].as_str().filter(|s| !s.is_empty());
            let mut backend = LiveWindowsBackend::new();
            let res = if matches!(mode, "install" | "update") {
                run_tool_action(&mut backend, mode, tool)
            } else {
                Ok(String::new())
            };
            let tools = probe_all_tools(&backend);
            match res {
                Ok(msg) => serde_json::json!({ "ok": true, "output": msg, "tools": tools }).to_string(),
                Err(e) => serde_json::json!({ "ok": false, "output": e.to_string(), "tools": tools }).to_string(),
            }
        }
        _ => r#"{"ok":false,"error":"Unknown endpoint"}"#.to_string(),
    }
}

#[tauri::command]
pub fn get_health(state: tauri::State<'_, AppState>) -> serde_json::Value {
    serde_json::to_value(build_health(&state)).unwrap_or_default()
}

#[tauri::command]
pub fn set_theme(state: tauri::State<'_, AppState>, theme: String) -> serde_json::Value {
    state.write_theme(&theme);
    serde_json::json!({ "ok": true, "output": "" })
}

#[tauri::command]
pub fn get_config(state: tauri::State<'_, AppState>, profile: Option<String>) -> serde_json::Value {
    serde_json::json!({
        "ok": true,
        "config": state.load_config(profile.as_deref()),
        "catalog": all_category_specs(),
    })
}

#[tauri::command]
pub fn save_config(state: tauri::State<'_, AppState>, config: SaneConfig) -> serde_json::Value {
    match state.save_config(&config) {
        Ok(()) => serde_json::json!({ "ok": true, "output": "Updated config.yaml" }),
        Err(e) => serde_json::json!({ "ok": false, "output": e }),
    }
}

#[tauri::command]
pub fn export_current_yaml(state: tauri::State<'_, AppState>) -> serde_json::Value {
    serde_json::from_str(&handle_api_json(&state, "POST", "/api/config/export", "{}")).unwrap_or_default()
}

#[tauri::command]
pub fn export_ps1(state: tauri::State<'_, AppState>, config: SaneConfig) -> serde_json::Value {
    let body = serde_json::json!({ "config": config }).to_string();
    serde_json::from_str(&handle_api_json(&state, "POST", "/api/config/export-ps1", &body)).unwrap_or_default()
}

#[tauri::command]
pub fn list_snapshots_cmd(state: tauri::State<'_, AppState>) -> serde_json::Value {
    serde_json::from_str(&handle_api_json(&state, "GET", "/api/snapshots", "")).unwrap_or_default()
}

#[tauri::command]
pub fn preview_plan(state: tauri::State<'_, AppState>, config: SaneConfig) -> serde_json::Value {
    let body = serde_json::json!({ "config": config }).to_string();
    serde_json::from_str(&handle_api_json(&state, "POST", "/api/setup/preview", &body)).unwrap_or_default()
}

#[tauri::command]
pub fn apply_tweaks(state: tauri::State<'_, AppState>, config: SaneConfig, create_restore_point: bool) -> serde_json::Value {
    let body = serde_json::json!({ "config": config, "createRestorePoint": create_restore_point }).to_string();
    serde_json::from_str(&handle_api_json(&state, "POST", "/api/setup/apply", &body)).unwrap_or_default()
}

#[tauri::command]
pub fn revert_snapshot_cmd(state: tauri::State<'_, AppState>, snapshot: String) -> serde_json::Value {
    let body = serde_json::json!({ "snapshot": snapshot }).to_string();
    serde_json::from_str(&handle_api_json(&state, "POST", "/api/setup/revert", &body)).unwrap_or_default()
}

#[tauri::command]
pub fn scan_cleanup(state: tauri::State<'_, AppState>, min_age_days: u32) -> serde_json::Value {
    let body = serde_json::json!({ "minAgeDays": min_age_days }).to_string();
    serde_json::from_str(&handle_api_json(&state, "POST", "/api/cleanup/scan", &body)).unwrap_or_default()
}

#[tauri::command]
pub fn clean_storage(state: tauri::State<'_, AppState>, target_ids: Vec<String>, min_age_days: u32) -> serde_json::Value {
    let body = serde_json::json!({ "targetIds": target_ids, "minAgeDays": min_age_days }).to_string();
    serde_json::from_str(&handle_api_json(&state, "POST", "/api/cleanup/run", &body)).unwrap_or_default()
}

#[tauri::command]
pub fn tooling_status(state: tauri::State<'_, AppState>) -> serde_json::Value {
    serde_json::from_str(&handle_api_json(&state, "POST", "/api/tooling/status", "{}")).unwrap_or_default()
}

#[tauri::command]
pub fn tooling_action(state: tauri::State<'_, AppState>, mode: String, tool: Option<String>) -> serde_json::Value {
    let body = serde_json::json!({ "mode": mode, "tool": tool.unwrap_or_default() }).to_string();
    serde_json::from_str(&handle_api_json(&state, "POST", "/api/tooling/action", &body)).unwrap_or_default()
}
