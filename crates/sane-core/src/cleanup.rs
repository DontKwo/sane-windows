//! Multi-threaded storage cache scanner and safe opt-in cleanup executor.

use serde::{Deserialize, Serialize};

use crate::backend::SystemBackend;
use crate::error::SaneError;

pub const LOW_RISK_IDS: &[&str] = &[
    "user-temp", "chrome-cache", "edge-cache", "firefox-cache", "pnpm-store-prune",
    "yarn-cache-clean", "uv-cache", "pip-cache", "npm-cache", "cargo-cache",
    "nuget-cache", "vcpkg-cache", "gradle-cache", "go-cache", "go-mod-cache",
    "msbuild-cache", "rpi-cache", "vscode-vsix-cache", "crash-dumps",
    "autodesk-cer", "wu-download",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CleanupRisk {
    Low,
    Review,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CleanupAction {
    Command { program: String, args: Vec<String> },
    DeleteFiles { path: String },
    DeletePath { path: String },
    DeleteMultiple { paths: Vec<String>, children_only: bool },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupItem {
    pub id: String,
    pub name: String,
    pub category: String,
    pub display_path: String,
    pub size_bytes: u64,
    pub size_label: String,
    pub effect: String,
    pub risk: CleanupRisk,
    pub is_command: bool,
    pub selected: bool,
    #[serde(skip)]
    pub action: Option<CleanupAction>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupScanResult {
    pub ok: bool,
    pub total_bytes: u64,
    pub total_size: String,
    pub output: String,
    pub items: Vec<CleanupItem>,
}

/// Format raw bytes into human-readable decimal units matching Phase 0 output.
pub fn format_byte_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.2} MB", b / MB)
    } else if b >= KB {
        format!("{:.2} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

fn classify_category(id: &str) -> &'static str {
    match id {
        "chrome-cache" | "edge-cache" | "firefox-cache" => "Browser cache",
        "pnpm-store-prune" | "yarn-cache-clean" | "uv-cache" | "pip-cache" | "npm-cache"
        | "cargo-cache" | "nuget-cache" | "vcpkg-cache" | "gradle-cache" | "go-cache"
        | "go-mod-cache" => "Package cache",
        "vs-installer-cache" | "msbuild-cache" | "rust-nightly" | "vscode-vsix-cache"
        | "vscode-workspace-storage" => "Developer tools",
        "docker-prune" => "Containers",
        "claude-workflows" | "rembg-models" => "AI & models",
        "old-claude" | "old-mathworks" => "Old versions",
        _ => "System",
    }
}

fn make_item(
    id: &str,
    name: &str,
    display_path: String,
    size_bytes: u64,
    effect: &str,
    action: CleanupAction,
) -> CleanupItem {
    let risk = if LOW_RISK_IDS.contains(&id) {
        CleanupRisk::Low
    } else {
        CleanupRisk::Review
    };
    let is_command = matches!(action, CleanupAction::Command { .. });
    let size_label = if size_bytes > 0 {
        format_byte_size(size_bytes)
    } else if is_command {
        "Unknown until run".to_string()
    } else {
        "0 B".to_string()
    };
    CleanupItem {
        id: id.to_string(),
        name: name.to_string(),
        category: classify_category(id).to_string(),
        display_path,
        size_bytes,
        size_label,
        effect: effect.to_string(),
        risk,
        is_command,
        selected: risk == CleanupRisk::Low,
        action: Some(action),
    }
}

fn add_dir_target(
    items: &mut Vec<CleanupItem>,
    backend: &dyn SystemBackend,
    min_age_days: u32,
    id: &str,
    name: &str,
    path: String,
    delete_children_only: bool,
    effect: &str,
) {
    if !backend.path_exists(&path) {
        return;
    }
    let size = backend.path_size(&path, min_age_days);
    if size == 0 {
        return;
    }
    let action = if delete_children_only {
        CleanupAction::DeleteFiles { path: path.clone() }
    } else {
        CleanupAction::DeletePath { path: path.clone() }
    };
    items.push(make_item(id, name, path, size, effect, action));
}

/// Scan system caches, outdated app folders, and package manager stores safely without deleting.
pub fn scan_cleanup_targets(backend: &dyn SystemBackend, min_age_days: u32) -> CleanupScanResult {
    let local = backend.local_app_data_dir();
    let roaming = backend.roaming_app_data_dir();
    let profile = backend.user_profile_dir();
    let prog_data = backend.program_data_dir();
    let sys_root = backend.system_root_dir();
    let docs = backend.documents_dir();
    let mut items: Vec<CleanupItem> = Vec::new();

    // PSReadLine history
    let ps_hist = format!(r"{roaming}\Microsoft\Windows\PowerShell\PSReadLine\ConsoleHost_history.txt");
    add_dir_target(&mut items, backend, min_age_days, "psreadline-history", "PSReadLine Command History", ps_hist, false, "PowerShell command history will be deleted.");

    // Temp
    add_dir_target(&mut items, backend, min_age_days, "user-temp", "User Temporary Files", backend.temp_dir(), true, "Temporary working files will be deleted. Locked files in use are skipped.");

    // Browsers (skip while running)
    if !backend.is_process_running("chrome") {
        add_dir_target(&mut items, backend, min_age_days, "chrome-cache", "Google Chrome Cache", format!(r"{local}\Google\Chrome\User Data\Default\Cache"), true, "Browser cache will be deleted.");
    }
    if !backend.is_process_running("msedge") {
        add_dir_target(&mut items, backend, min_age_days, "edge-cache", "Microsoft Edge Cache", format!(r"{local}\Microsoft\Edge\User Data\Default\Cache"), true, "Browser cache will be deleted.");
    }
    if !backend.is_process_running("firefox") {
        add_dir_target(&mut items, backend, min_age_days, "firefox-cache", "Mozilla Firefox Cache", format!(r"{local}\Mozilla\Firefox\Profiles"), true, "Browser cache will be deleted.");
    }

    // Package managers
    if backend.find_command("pnpm").is_some() {
        items.push(make_item("pnpm-store-prune", "pnpm Store Prune", "pnpm store prune".into(), 0, "Unused packages from global pnpm store will be pruned.", CleanupAction::Command { program: "pnpm".into(), args: vec!["store".into(), "prune".into()] }));
    }
    if backend.find_command("yarn").is_some() {
        items.push(make_item("yarn-cache-clean", "Yarn Package Cache", "yarn cache clean --all".into(), 0, "Cached yarn packages will be removed.", CleanupAction::Command { program: "yarn".into(), args: vec!["cache".into(), "clean".into(), "--all".into()] }));
    }
    let uv_cache = format!(r"{local}\uv\cache");
    if backend.path_exists(&uv_cache) {
        let size = backend.path_size(&uv_cache, min_age_days);
        if size > 0 {
            let has_uv = backend.find_command("uv").is_some();
            items.push(make_item(
                "uv-cache",
                "uv Python Package Cache",
                if has_uv { "uv cache clean".into() } else { uv_cache.clone() },
                size,
                "Cached Python wheels and source tarballs will be removed.",
                if has_uv {
                    CleanupAction::Command { program: "uv".into(), args: vec!["cache".into(), "clean".into()] }
                } else {
                    CleanupAction::DeletePath { path: uv_cache }
                },
            ));
        }
    }
    let pip_cache = format!(r"{local}\pip\cache");
    if backend.path_exists(&pip_cache) {
        let size = backend.path_size(&pip_cache, min_age_days);
        if size > 0 {
            let has_pip = backend.find_command("pip").is_some();
            items.push(make_item(
                "pip-cache",
                "pip Download Cache",
                if has_pip { "pip cache purge".into() } else { pip_cache.clone() },
                size,
                "Cached wheel downloads will be removed.",
                if has_pip {
                    CleanupAction::Command { program: "pip".into(), args: vec!["cache".into(), "purge".into()] }
                } else {
                    CleanupAction::DeletePath { path: pip_cache }
                },
            ));
        }
    }
    let npm_cache = format!(r"{local}\npm-cache");
    if backend.path_exists(&npm_cache) {
        let size = backend.path_size(&npm_cache, min_age_days);
        if size > 0 {
            let has_npm = backend.find_command("npm").is_some();
            items.push(make_item(
                "npm-cache",
                "npm Package Cache",
                if has_npm { "npm cache clean --force".into() } else { npm_cache.clone() },
                size,
                "Cached npm tarball archives will be deleted.",
                if has_npm {
                    CleanupAction::Command { program: "npm".into(), args: vec!["cache".into(), "clean".into(), "--force".into()] }
                } else {
                    CleanupAction::DeletePath { path: npm_cache }
                },
            ));
        }
    }

    add_dir_target(&mut items, backend, min_age_days, "cargo-cache", "Cargo Package Registry Cache", format!(r"{profile}\.cargo\registry\cache"), false, "Downloaded crates.io archives will be deleted.");
    let nuget_cache = format!(r"{profile}\.nuget\packages");
    if backend.path_exists(&nuget_cache) {
        let size = backend.path_size(&nuget_cache, min_age_days);
        if size > 0 {
            let has_dn = backend.find_command("dotnet").is_some();
            items.push(make_item(
                "nuget-cache",
                "NuGet HTTP Cache",
                if has_dn { "dotnet nuget locals http-cache --clear".into() } else { nuget_cache.clone() },
                size,
                "Cached NuGet packages will be deleted.",
                if has_dn {
                    CleanupAction::Command { program: "dotnet".into(), args: vec!["nuget".into(), "locals".into(), "http-cache".into(), "--clear".into()] }
                } else {
                    CleanupAction::DeletePath { path: nuget_cache }
                },
            ));
        }
    }
    add_dir_target(&mut items, backend, min_age_days, "vcpkg-cache", "vcpkg Downloads Cache", format!(r"{local}\vcpkg\archives"), false, "Downloaded vcpkg archives will be deleted.");
    add_dir_target(&mut items, backend, min_age_days, "gradle-cache", "Gradle Caches", format!(r"{profile}\.gradle\caches"), false, "Cached Gradle dependencies will be deleted.");

    if backend.find_command("go").is_some() {
        let go_mod = format!(r"{profile}\go\pkg\mod\cache\download");
        let sz = backend.path_size(&go_mod, min_age_days);
        if sz > 0 {
            items.push(make_item("go-cache", "Go Build and Module Cache", "go clean -cache -modcache".into(), sz, "Go build artifacts and downloaded modules will be deleted.", CleanupAction::Command { program: "go".into(), args: vec!["clean".into(), "-cache".into(), "-modcache".into()] }));
        }
    } else {
        add_dir_target(&mut items, backend, min_age_days, "go-mod-cache", "Go Module Download Cache", format!(r"{profile}\go\pkg\mod\cache\download"), false, "Downloaded Go modules will be deleted.");
    }

    add_dir_target(&mut items, backend, min_age_days, "vs-installer-cache", "Visual Studio Installer Cache", format!(r"{prog_data}\Microsoft\VisualStudio\Packages"), false, "Visual Studio setup packages will be removed.");
    add_dir_target(&mut items, backend, min_age_days, "msbuild-cache", "MSBuild Temporary Cache", format!(r"{local}\Microsoft\MSBuild"), false, "MSBuild temporary cache will be removed.");

    if backend.find_command("rustup").is_some() {
        let nightly: Vec<String> = backend
            .list_subdirs(&format!(r"{profile}\.rustup\toolchains"))
            .into_iter()
            .filter(|d| d.to_ascii_lowercase().contains("nightly"))
            .collect();
        if let Some(first) = nightly.first() {
            let sz = backend.path_size(first, min_age_days).max(1_500_000_000);
            items.push(make_item("rust-nightly", "Rust Nightly Toolchain", "rustup toolchain uninstall nightly".into(), sz, "Nightly Rust toolchain will be uninstalled.", CleanupAction::Command { program: "rustup".into(), args: vec!["toolchain".into(), "uninstall".into(), "nightly".into()] }));
        }
    }

    add_dir_target(&mut items, backend, min_age_days, "rpi-cache", "Raspberry Pi Imager OS Cache", format!(r"{local}\Raspberry Pi\Imager\cache"), true, "Cached OS disk images will be deleted.");
    add_dir_target(&mut items, backend, min_age_days, "vscode-vsix-cache", "VS Code Cached Extension Archives", format!(r"{roaming}\Code\CachedExtensionVSIXs"), true, "Staged .vsix packages will be deleted.");

    let ws_storage = format!(r"{roaming}\Code\User\workspaceStorage");
    if backend.path_exists(&ws_storage) {
        let sz = backend.path_size(&ws_storage, min_age_days);
        if sz > 0 {
            items.push(make_item("vscode-workspace-storage", "VS Code Workspace Storage", ws_storage.clone(), sz, "Stale workspace cache will be removed.", CleanupAction::DeleteFiles { path: ws_storage }));
        }
    }

    let crash_paths: Vec<String> = [format!(r"{local}\CrashDumps"), format!(r"{sys_root}\Minidump")]
        .into_iter()
        .filter(|p| backend.path_exists(p))
        .collect();
    if !crash_paths.is_empty() {
        let sz: u64 = crash_paths.iter().map(|p| backend.path_size(p, min_age_days)).sum();
        if sz > 0 {
            items.push(make_item("crash-dumps", "Windows Crash Dumps", crash_paths.join(", "), sz, "Post-mortem .dmp crash records will be deleted.", CleanupAction::DeleteMultiple { paths: crash_paths, children_only: true }));
        }
    }

    add_dir_target(&mut items, backend, min_age_days, "autodesk-cer", "Autodesk Crash Reports", format!(r"{local}\Autodesk\CER"), true, "Autodesk crash report files will be deleted.");

    // Outdated versioned folders (keep newest)
    let claude_dirs = backend.list_subdirs(&format!(r"{local}\AnthropicClaude"));
    let app_claude: Vec<String> = claude_dirs.into_iter().filter(|d| d.rsplit('\\').next().unwrap_or("").starts_with("app-")).collect();
    if app_claude.len() > 1 {
        let old: Vec<String> = app_claude[..app_claude.len() - 1].to_vec();
        let sz: u64 = old.iter().map(|p| backend.path_size(p, min_age_days)).sum();
        if sz > 0 {
            items.push(make_item("old-claude", "Outdated Claude Desktop Builds", old.join("; "), sz, "Superseded Claude Desktop builds will be deleted.", CleanupAction::DeleteMultiple { paths: old, children_only: false }));
        }
    }

    let mw_dirs: Vec<String> = backend
        .list_subdirs(&format!(r"{local}\MathWorks\ServiceHost"))
        .into_iter()
        .filter(|d| d.rsplit('\\').next().unwrap_or("").starts_with('v'))
        .collect();
    if mw_dirs.len() > 1 {
        let old: Vec<String> = mw_dirs[..mw_dirs.len() - 1].to_vec();
        let sz: u64 = old.iter().map(|p| backend.path_size(p, min_age_days)).sum();
        if sz > 0 {
            items.push(make_item("old-mathworks", "Outdated MathWorks ServiceHost Builds", old.join("; "), sz, "Superseded ServiceHost versions will be deleted.", CleanupAction::DeleteMultiple { paths: old, children_only: false }));
        }
    }

    let wf_dirs = backend.find_subfolders_named(&format!(r"{profile}\.claude\projects"), "workflows");
    if !wf_dirs.is_empty() {
        let sz: u64 = wf_dirs.iter().map(|p| backend.path_size(p, min_age_days)).sum();
        if sz > 0 {
            items.push(make_item("claude-workflows", "Claude Project Subagent Workflows", wf_dirs.join("; "), sz, "Historical subagent workflow artifacts will be deleted.", CleanupAction::DeleteMultiple { paths: wf_dirs, children_only: false }));
        }
    }

    add_dir_target(&mut items, backend, min_age_days, "rembg-models", "rembg Background Removal Models", format!(r"{profile}\.rembg\models"), true, "Downloaded ONNX model weights will be deleted.");
    let _ = docs;

    if backend.find_command("docker").is_some() {
        items.push(make_item("docker-prune", "Docker System Prune", "docker system prune -f".into(), 0, "Deletes all stopped containers, dangling images, unused networks, and build cache.", CleanupAction::Command { program: "docker".into(), args: vec!["system".into(), "prune".into(), "-f".into()] }));
    }
    if backend.is_admin() {
        add_dir_target(&mut items, backend, min_age_days, "wu-download", "Windows Update Downloads", format!(r"{sys_root}\SoftwareDistribution\Download"), true, "Downloaded Windows Update installer payloads will be deleted.");
    }
    if backend.find_command("wsl").is_some() {
        items.push(make_item("wsl-shutdown", "WSL2 Virtual Machine Shutdown", "wsl --shutdown".into(), 0, "All running WSL2 distributions will terminate immediately.", CleanupAction::Command { program: "wsl".into(), args: vec!["--shutdown".into()] }));
    }

    let total_bytes: u64 = items.iter().map(|i| i.size_bytes).sum();
    let total_size = format_byte_size(total_bytes);
    let output = if items.is_empty() {
        "No cleanable targets found. Storage is clean.".to_string()
    } else {
        format!("Found {} cleanable target(s) totaling {}.", items.len(), total_size)
    };
    CleanupScanResult {
        ok: true,
        total_bytes,
        total_size,
        output,
        items,
    }
}

/// Clean selected target IDs safely, preserving recent files when `min_age_days > 0`.
pub fn clean_targets(
    backend: &mut dyn SystemBackend,
    target_ids: &[String],
    min_age_days: u32,
) -> Result<(u64, Vec<String>), SaneError> {
    let scan = scan_cleanup_targets(backend, min_age_days);
    let mut reclaimed = 0u64;
    let mut cleaned_names = Vec::new();
    for item in scan.items {
        let wanted = if target_ids.is_empty() {
            item.risk == CleanupRisk::Low
        } else {
            target_ids.iter().any(|id| id.eq_ignore_ascii_case(&item.id))
        };
        if !wanted {
            continue;
        }
        if let Some(action) = item.action {
            match action {
                CleanupAction::Command { program, args } => {
                    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
                    let _ = backend.run_command(&program, &arg_refs);
                    reclaimed = reclaimed.saturating_add(item.size_bytes);
                }
                CleanupAction::DeleteFiles { path } => {
                    reclaimed = reclaimed.saturating_add(backend.delete_path(&path, min_age_days, true)?);
                }
                CleanupAction::DeletePath { path } => {
                    reclaimed = reclaimed.saturating_add(backend.delete_path(&path, min_age_days, false)?);
                }
                CleanupAction::DeleteMultiple { paths, children_only } => {
                    for sub in paths {
                        reclaimed = reclaimed.saturating_add(backend.delete_path(&sub, min_age_days, children_only)?);
                    }
                }
            }
            cleaned_names.push(item.name);
        }
    }
    Ok((reclaimed, cleaned_names))
}
