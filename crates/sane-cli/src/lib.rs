//! Reusable CLI dispatcher for headless Sane Windows automation and desktop binary pass-through.

use std::fs;
use std::path::{Path, PathBuf};

use sane_core::{
    LiveWindowsBackend, SaneConfig, SaneError, SystemBackend, apply_plan, capture_snapshot,
    clean_targets, compute_plan, export_current_config, export_ps1_script, format_byte_size,
    list_snapshots, load_config_yaml, load_snapshot, probe_all_tools, revert_snapshot,
    run_tool_action, save_config_yaml, save_snapshot, scan_cleanup_targets, validate_config,
};

#[derive(Debug, Default)]
pub struct CliArgs {
    pub help: bool,
    pub version: bool,
    pub what_if: bool,
    pub apply: bool,
    pub revert: bool,
    pub cleanup_scan: bool,
    pub cleanup_run: bool,
    pub tooling: bool,
    pub install_tool: Option<String>,
    pub update_tool: Option<String>,
    pub export_yaml: Option<PathBuf>,
    pub export_ps1: Option<PathBuf>,
    pub plan_json: Option<PathBuf>,
    pub snapshot: Option<PathBuf>,
    pub config: Option<PathBuf>,
    pub profile: Option<String>,
    pub workspace: Option<PathBuf>,
    pub min_age_days: u32,
    pub target_ids: Vec<String>,
    pub no_explorer_restart: bool,
    pub create_restore_point: bool,
    pub json: bool,
}

impl CliArgs {
    pub fn wants_cli_mode(&self) -> bool {
        self.help
            || self.version
            || self.what_if
            || self.apply
            || self.revert
            || self.cleanup_scan
            || self.cleanup_run
            || self.tooling
            || self.install_tool.is_some()
            || self.update_tool.is_some()
            || self.export_yaml.is_some()
            || self.export_ps1.is_some()
            || self.plan_json.is_some()
    }
}

pub fn parse_cli_args(args: &[String]) -> Result<CliArgs, SaneError> {
    let mut out = CliArgs::default();
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "-h" | "--help" => out.help = true,
            "-V" | "--version" => out.version = true,
            "--what-if" | "-WhatIf" => out.what_if = true,
            "--apply" | "-Yes" => out.apply = true,
            "--revert" | "-Revert" => out.revert = true,
            "--cleanup-scan" => out.cleanup_scan = true,
            "--cleanup-run" => out.cleanup_run = true,
            "--tooling" => out.tooling = true,
            "--no-explorer-restart" | "-NoExplorerRestart" => out.no_explorer_restart = true,
            "--create-restore-point" | "-CreateRestorePoint" => out.create_restore_point = true,
            "--json" | "-ExportJson" => out.json = true,
            "--config" | "-ConfigPath" => {
                i += 1;
                let v = args.get(i).ok_or_else(|| SaneError::Validation("--config requires a path".into()))?;
                out.config = Some(PathBuf::from(v));
            }
            "--profile" => {
                i += 1;
                let v = args.get(i).ok_or_else(|| SaneError::Validation("--profile requires a name".into()))?;
                out.profile = Some(v.clone());
            }
            "--workspace" => {
                i += 1;
                let v = args.get(i).ok_or_else(|| SaneError::Validation("--workspace requires a path".into()))?;
                out.workspace = Some(PathBuf::from(v));
            }
            other if other.starts_with("--workspace=") => {
                out.workspace = Some(PathBuf::from(&other["--workspace=".len()..]));
            }
            "--plan-json" | "-PlanJson" => {
                i += 1;
                let v = args.get(i).ok_or_else(|| SaneError::Validation("--plan-json requires a path".into()))?;
                out.plan_json = Some(PathBuf::from(v));
            }
            "--snapshot" | "-SnapshotPath" => {
                i += 1;
                let v = args.get(i).ok_or_else(|| SaneError::Validation("--snapshot requires a path".into()))?;
                out.snapshot = Some(PathBuf::from(v));
            }
            "--export-yaml" | "-ExportConfig" => {
                let path = args.get(i + 1).filter(|s| !s.starts_with('-')).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("exported-config.yaml"));
                if args.get(i + 1).is_some_and(|s| !s.starts_with('-')) {
                    i += 1;
                }
                out.export_yaml = Some(path);
            }
            "--export-ps1" => {
                let path = args.get(i + 1).filter(|s| !s.starts_with('-')).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("sane-windows-export.ps1"));
                if args.get(i + 1).is_some_and(|s| !s.starts_with('-')) {
                    i += 1;
                }
                out.export_ps1 = Some(path);
            }
            "--min-age-days" => {
                i += 1;
                let v = args.get(i).ok_or_else(|| SaneError::Validation("--min-age-days requires integer".into()))?;
                out.min_age_days = v.parse().map_err(|_| SaneError::Validation(format!("Invalid min-age-days: {v}")))?;
            }
            "--target-ids" => {
                i += 1;
                let v = args.get(i).ok_or_else(|| SaneError::Validation("--target-ids requires list".into()))?;
                out.target_ids.extend(v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()));
            }
            "--install-tool" => {
                i += 1;
                let v = args.get(i).ok_or_else(|| SaneError::Validation("--install-tool requires name".into()))?;
                out.install_tool = Some(v.clone());
            }
            "--update-tool" => {
                i += 1;
                let v = args.get(i).ok_or_else(|| SaneError::Validation("--update-tool requires name".into()))?;
                out.update_tool = Some(v.clone());
            }
            unknown => {
                return Err(SaneError::Validation(format!("Unknown CLI argument: {unknown}")));
            }
        }
        i += 1;
    }
    Ok(out)
}

pub fn print_help() {
    println!(
        "sane-windows 0.2.0\n\
         Native Windows quality-of-life tweaks, cache cleanup, and tooling diagnostics.\n\n\
         USAGE:\n\
         \x20 sane-windows [OPTIONS]\n\n\
         OPTIONS:\n\
         \x20 --config <PATH>         YAML config path (default: config.yaml)\n\
         \x20 --profile <NAME>        Named profile (e.g. developer)\n\
         \x20 --what-if               Preview planned registry & system changes without mutating\n\
         \x20 --plan-json <PATH>      Write machine-readable plan JSON to PATH\n\
         \x20 --apply                 Capture snapshot and apply planned changes\n\
         \x20 --revert                Restore machine state from latest or --snapshot JSON\n\
         \x20 --snapshot <PATH>       Explicit snapshot JSON file for --revert\n\
         \x20 --cleanup-scan          Scan temp & developer caches (non-destructive)\n\
         \x20 --cleanup-run           Clean low-risk or --target-ids targets\n\
         \x20 --min-age-days <N>      Skip files modified within last N days\n\
         \x20 --target-ids <LIST>     Comma-separated cleanup target IDs\n\
         \x20 --tooling               Check installed status of 10 developer CLIs\n\
         \x20 --install-tool <NAME>   Install specified tool (or 'all')\n\
         \x20 --update-tool <NAME>    Update specified tool (or 'all')\n\
         \x20 --export-yaml [PATH]    Export current system state to YAML\n\
         \x20 --export-ps1 [PATH]     Export standalone PowerShell script\n\
         \x20 --no-explorer-restart   Skip Explorer restart after applying/reverting\n\
         \x20 --create-restore-point  Create Windows System Restore Point before apply\n\
         \x20 --json                  Emit JSON output on CLI subcommands\n\
         \x20 --self-test             Run host/engine verification cleanly and exit\n\
         \x20 --headless              Serve local API/UI on loopback without opening window\n\
         \x20 --screenshot <PATH>     Capture headless screenshot cleanly\n\
         \x20 -h, --help              Show help\n\
         \x20 -V, --version           Show version"
    );
}

fn resolve_workspace(args: &CliArgs) -> PathBuf {
    if let Some(ref ws) = args.workspace {
        return ws.clone();
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn load_selected_config(workspace: &Path, args: &CliArgs) -> Result<SaneConfig, SaneError> {
    let path = if let Some(ref p) = args.config {
        p.clone()
    } else if let Some(ref prof) = args.profile {
        workspace.join("profiles").join(format!("{prof}.yaml"))
    } else {
        workspace.join("config.yaml")
    };
    if !path.is_file() {
        return Ok(SaneConfig::default());
    }
    let raw = fs::read_to_string(&path)?;
    let cfg = load_config_yaml(&raw)?;
    for warn in validate_config(&raw, &cfg) {
        eprintln!("[WARN] {warn}");
    }
    Ok(cfg)
}

#[cfg(windows)]
pub fn execute_cli(args: &CliArgs) -> Result<i32, SaneError> {
    let mut backend = LiveWindowsBackend::new();
    execute_cli_with_backend(args, &mut backend)
}

#[cfg(not(windows))]
pub fn execute_cli(args: &CliArgs) -> Result<i32, SaneError> {
    let mut backend = sane_core::MockBackend::default();
    execute_cli_with_backend(args, &mut backend)
}

pub fn execute_cli_with_backend(args: &CliArgs, backend: &mut dyn SystemBackend) -> Result<i32, SaneError> {
    if args.help {
        print_help();
        return Ok(0);
    }
    if args.version {
        println!("sane-windows 0.2.0");
        return Ok(0);
    }
    let workspace = resolve_workspace(args);
    let snapshots_dir = workspace.join("snapshots");

    if let Some(ref out_path) = args.export_yaml {
        let cfg = export_current_config(backend);
        let yaml = save_config_yaml(&cfg, "# Exported by Sane Windows\n");
        if let Some(parent) = out_path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        fs::write(out_path, yaml)?;
        println!("[OK] Exported configuration YAML to {}", out_path.display());
        return Ok(0);
    }

    if let Some(ref out_path) = args.export_ps1 {
        let cfg = load_selected_config(&workspace, args)?;
        let script = export_ps1_script(&cfg);
        if let Some(parent) = out_path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        fs::write(out_path, script)?;
        println!("[OK] Exported standalone PowerShell script to {}", out_path.display());
        return Ok(0);
    }

    if args.tooling {
        let tools = probe_all_tools(backend);
        if args.json {
            println!("{}", serde_json::to_string_pretty(&tools).unwrap_or_default());
        } else {
            for t in tools {
                println!("{:<8} {:<10} {}", t.tool, t.status, t.path);
            }
        }
        return Ok(0);
    }

    if let Some(ref tool) = args.install_tool {
        let target = (tool != "all").then_some(tool.as_str());
        println!("{}", run_tool_action(backend, "install", target)?);
        return Ok(0);
    }
    if let Some(ref tool) = args.update_tool {
        let target = (tool != "all").then_some(tool.as_str());
        println!("{}", run_tool_action(backend, "update", target)?);
        return Ok(0);
    }

    if args.cleanup_scan {
        let scan = scan_cleanup_targets(backend, args.min_age_days);
        if args.json {
            println!("{}", serde_json::to_string_pretty(&scan).unwrap_or_default());
        } else {
            println!("{}", scan.output);
            for item in &scan.items {
                println!("  [{}] {} ({}) - {}", item.id, item.name, item.size_label, item.display_path);
            }
        }
        return Ok(0);
    }

    if args.cleanup_run {
        let (reclaimed, cleaned) = clean_targets(backend, &args.target_ids, args.min_age_days)?;
        println!("Cleaned {} target(s), reclaimed {}.", cleaned.len(), format_byte_size(reclaimed));
        return Ok(0);
    }

    if args.revert {
        let snap_path = if let Some(ref s) = args.snapshot {
            s.clone()
        } else {
            let latest = snapshots_dir.join("latest.json");
            if latest.is_file() {
                latest
            } else if let Some(first) = list_snapshots(&snapshots_dir).into_iter().next() {
                PathBuf::from(first.path)
            } else {
                return Err(SaneError::NotFound("No saved snapshots found to revert.".into()));
            }
        };
        let snap = load_snapshot(&snap_path)?;
        let res = revert_snapshot(&snap, backend, args.no_explorer_restart)?;
        println!(
            "Reverted {} setting(s) cleanly (skipped admin: {}).",
            res.reverted, res.skipped_admin
        );
        return Ok(0);
    }

    let cfg = load_selected_config(&workspace, args)?;
    let plan = compute_plan(&cfg, backend);

    if let Some(ref json_path) = args.plan_json {
        let body = serde_json::to_string_pretty(&plan).map_err(|e| SaneError::Json(e.to_string()))?;
        if let Some(parent) = json_path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        fs::write(json_path, body)?;
        println!("Plan written to {}. No changes were applied.", json_path.display());
        return Ok(0);
    }

    if args.what_if {
        if args.json {
            println!("{}", serde_json::to_string_pretty(&plan).unwrap_or_default());
        } else if plan.changes.is_empty() {
            println!("All settings already match configuration. 0 changes needed.");
        } else {
            println!("Planned changes ({}):", plan.changes.len());
            for c in &plan.changes {
                println!(
                    "  [{}] {}.{} ({} -> {}) [{}]",
                    c.category,
                    c.description,
                    if c.reversible { "Revert" } else { "Manual" },
                    c.current,
                    c.desired,
                    c.target
                );
            }
        }
        return Ok(0);
    }

    if args.apply {
        if plan.changes.is_empty() {
            println!("All settings already match configuration. 0 changes needed.");
            return Ok(0);
        }
        let snap = capture_snapshot(backend, &cfg.developer.defender_dev_exclusions);
        let snap_file = save_snapshot(&snapshots_dir, &snap)?;
        if args.create_restore_point {
            let _ = backend.create_restore_point("SaneWindows Pre-Setup");
        }
        let count = apply_plan(&plan, backend, args.no_explorer_restart)?;
        println!("Applied {count} change(s). Snapshot saved: {}", snap_file.display());
        return Ok(0);
    }

    print_help();
    Ok(0)
}
