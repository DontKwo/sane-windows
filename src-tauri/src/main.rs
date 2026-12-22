#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod handlers;
mod server;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use adt_tauri_host::{
    HostCliOptions, acquire_single_instance, attach_parent_console_if_needed, bind_loopback_port,
};
use sane_core::{LiveWindowsBackend, compute_plan};

use handlers::AppState;

fn resolve_workspace_arg(raw_args: &[String]) -> PathBuf {
    for (idx, arg) in raw_args.iter().enumerate() {
        if let Some(rest) = arg.strip_prefix("--workspace=") {
            return PathBuf::from(rest);
        }
        if arg == "--workspace" {
            if let Some(next) = raw_args.get(idx + 1) {
                return PathBuf::from(next);
            }
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn take_screenshot(state: AppState, out_path: &Path) -> i32 {
    let Ok(listener) = bind_loopback_port(None) else {
        eprintln!("Failed to bind screenshot loopback server");
        return 1;
    };
    let Ok(addr) = listener.local_addr() else {
        return 1;
    };
    std::thread::spawn(move || server::run_accept_loop(listener, state, String::new()));

    let url = format!("http://{addr}/");
    let mut browsers = vec![PathBuf::from("msedge.exe"), PathBuf::from("chrome.exe")];
    if let Some(pf86) = std::env::var_os("ProgramFiles(x86)") {
        browsers.push(PathBuf::from(pf86).join("Microsoft").join("Edge").join("Application").join("msedge.exe"));
    }
    for browser in browsers {
        if let Some(parent) = out_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let res = Command::new(&browser)
            .args([
                "--headless=new",
                "--disable-gpu",
                "--window-size=1280,800",
                &format!("--screenshot={}", out_path.display()),
                &url,
            ])
            .status();
        if res.is_ok_and(|s| s.success()) && out_path.is_file() {
            println!("Screenshot captured: {}", out_path.display());
            return 0;
        }
    }
    eprintln!("Could not find headless Edge/Chrome for --screenshot");
    1
}

fn main() {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    let workspace = resolve_workspace_arg(&raw_args);
    let state = AppState::new(workspace);

    if raw_args.iter().any(|a| a == "--self-test") {
        attach_parent_console_if_needed(&HostCliOptions {
            self_test: true,
            ..Default::default()
        });
        let cfg = state.load_config(None);
        let backend = LiveWindowsBackend::new();
        let plan = compute_plan(&cfg, &backend);
        println!(
            "SELF_TEST_OK sane-windows {} changes={} admin={}",
            env!("CARGO_PKG_VERSION"),
            plan.changes.len(),
            plan.is_admin
        );
        let _ = std::io::stdout().flush();
        return;
    }

    if let Some(pos) = raw_args.iter().position(|a| a == "--headless" || a == "--headless-server") {
        attach_parent_console_if_needed(&HostCliOptions {
            headless: true,
            ..Default::default()
        });
        let port = raw_args.get(pos + 1).and_then(|s| s.parse::<u16>().ok());
        if let Err(err) = server::serve_headless(state, port) {
            eprintln!("Headless server error: {err}");
            std::process::exit(1);
        }
        return;
    }

    if let Some(pos) = raw_args.iter().position(|a| a == "--screenshot" || a.starts_with("--screenshot=")) {
        attach_parent_console_if_needed(&HostCliOptions {
            screenshot: Some(PathBuf::from("out.png")),
            ..Default::default()
        });
        let target = raw_args[pos]
            .strip_prefix("--screenshot=")
            .map(PathBuf::from)
            .or_else(|| raw_args.get(pos + 1).map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("assets/screenshots/01_main.png"));
        std::process::exit(take_screenshot(state, &target));
    }

    if let Ok(cli_args) = sane_cli::parse_cli_args(&raw_args) {
        if cli_args.wants_cli_mode() {
            attach_parent_console_if_needed(&HostCliOptions {
                show_help: true,
                ..Default::default()
            });
            match sane_cli::execute_cli(&cli_args) {
                Ok(code) => std::process::exit(code),
                Err(err) => {
                    eprintln!("Error: {err}");
                    std::process::exit(1);
                }
            }
        }
    } else if !raw_args.is_empty() {
        attach_parent_console_if_needed(&HostCliOptions {
            show_help: true,
            ..Default::default()
        });
        eprintln!("Unknown arguments. Use --help for usage.");
        std::process::exit(1);
    }

    let _guard = acquire_single_instance("sane-windows");
    let app = tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            handlers::get_health,
            handlers::set_theme,
            handlers::get_config,
            handlers::save_config,
            handlers::export_current_yaml,
            handlers::export_ps1,
            handlers::list_snapshots_cmd,
            handlers::preview_plan,
            handlers::apply_tweaks,
            handlers::revert_snapshot_cmd,
            handlers::scan_cleanup,
            handlers::clean_storage,
            handlers::tooling_status,
            handlers::tooling_action,
        ])
        .run(tauri::generate_context!());

    if let Err(err) = app {
        eprintln!("Desktop host error: {err}");
        std::process::exit(1);
    }
}
