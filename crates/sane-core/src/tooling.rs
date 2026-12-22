//! Developer CLI toolchain diagnostics and package manager install/update runner.

use serde::{Deserialize, Serialize};

use crate::backend::SystemBackend;
use crate::error::SaneError;

pub const TRACKED_TOOLS: &[&str] = &[
    "git", "uv", "python", "pnpm", "npm", "cargo", "docker", "wsl", "grep", "nano",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolStatus {
    pub tool: String,
    pub status: String,
    pub version: String,
    pub path: String,
}

fn package_ids(tool: &str) -> Option<(&'static str, &'static str, &'static str)> {
    match tool {
        "git" | "grep" | "nano" => Some(("Git.Git", "git", "git")),
        "uv" => Some(("astral-sh.uv", "uv", "uv")),
        "python" => Some(("Python.Python.3.12", "python", "python")),
        "pnpm" => Some(("pnpm.pnpm", "pnpm", "pnpm")),
        "npm" => Some(("OpenJS.NodeJS", "nodejs", "nodejs")),
        "cargo" => Some(("Rustlang.Rustup", "rustup", "rustup.install")),
        "docker" => Some(("Docker.DockerDesktop", "docker", "docker-desktop")),
        "wsl" => Some(("Microsoft.WSL", "", "")),
        _ => None,
    }
}

/// Probe all 10 developer CLIs via PATH and well-known Windows install directories.
pub fn probe_all_tools(backend: &dyn SystemBackend) -> Vec<ToolStatus> {
    let mut results = Vec::with_capacity(TRACKED_TOOLS.len());
    for &tool in TRACKED_TOOLS {
        let mut found = backend.find_command(tool);
        if found.is_none() && matches!(tool, "grep" | "nano") {
            let pf = backend.program_files_dir();
            let candidate = format!(r"{pf}\Git\usr\bin\{tool}.exe");
            if backend.path_exists(&candidate) {
                found = Some(candidate);
            }
        }
        let (status, path) = match found {
            Some(p) => ("Installed".to_string(), p),
            None => ("Missing".to_string(), String::new()),
        };
        results.push(ToolStatus {
            tool: tool.to_string(),
            status,
            version: if path.is_empty() { "-".to_string() } else { "Available".to_string() },
            path,
        });
    }
    results
}

fn detect_package_manager(backend: &dyn SystemBackend) -> Option<&'static str> {
    for pm in ["winget", "scoop", "choco"] {
        if backend.find_command(pm).is_some() {
            return Some(pm);
        }
    }
    None
}

/// Install or update one tool (or all missing/installed tracked tools when `tool` is `None`).
pub fn run_tool_action(
    backend: &mut dyn SystemBackend,
    mode: &str,
    tool: Option<&str>,
) -> Result<String, SaneError> {
    let pm = detect_package_manager(backend);
    let targets: Vec<&str> = match tool {
        Some(t) if TRACKED_TOOLS.contains(&t) => vec![t],
        Some(unknown) => return Err(SaneError::Validation(format!("Unknown tool: {unknown}"))),
        None => TRACKED_TOOLS.to_vec(),
    };
    let mut logs = Vec::new();
    for t in targets {
        let Some((winget_id, scoop_app, choco_pkg)) = package_ids(t) else {
            continue;
        };
        let installed = backend.find_command(t).is_some();
        if mode == "install" && installed {
            logs.push(format!("[OK] {t} is already installed."));
            continue;
        }
        if mode == "update" && !installed {
            continue;
        }
        if mode == "update" && t == "uv" {
            logs.push(backend.run_command("uv", &["self", "update"])?);
            continue;
        }
        if mode == "update" && t == "cargo" {
            logs.push(backend.run_command("rustup", &["update"])?);
            continue;
        }
        if mode == "update" && t == "wsl" {
            logs.push(backend.run_command("wsl", &["--update"])?);
            continue;
        }
        match pm {
            Some("winget") => {
                let verb = if mode == "update" { "upgrade" } else { "install" };
                let out = backend.run_command(
                    "winget",
                    &[verb, "--id", winget_id, "-e", "--accept-source-agreements", "--accept-package-agreements"],
                )?;
                logs.push(out);
            }
            Some("scoop") if !scoop_app.is_empty() => {
                let verb = if mode == "update" { "update" } else { "install" };
                logs.push(backend.run_command("scoop", &[verb, scoop_app])?);
            }
            Some("choco") if !choco_pkg.is_empty() => {
                let verb = if mode == "update" { "upgrade" } else { "install" };
                logs.push(backend.run_command("choco", &[verb, choco_pkg, "-y"])?);
            }
            _ => {
                if t == "wsl" && mode == "install" {
                    logs.push(backend.run_command("wsl", &["--install", "--no-distribution"])?);
                } else {
                    logs.push(format!("No supported package manager (winget, scoop, choco) for {t}."));
                }
            }
        }
    }
    Ok(if logs.is_empty() {
        "No tooling changes required.".to_string()
    } else {
        logs.join("\n")
    })
}
