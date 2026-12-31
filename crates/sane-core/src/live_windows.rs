//! Native Windows Win32 implementation of `SystemBackend` with zero console window flashes.

use std::env;
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use windows_sys::Win32::UI::Shell::IsUserAnAdmin;
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE};

use crate::backend::{AdapterDns, RegHive, RegValue, SystemBackend};
use crate::error::SaneError;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Live Windows OS backend using native Win32 Registry APIs and silent child processes.
#[derive(Debug, Default)]
pub struct LiveWindowsBackend;

impl LiveWindowsBackend {
    pub fn new() -> Self {
        Self
    }

    fn root_key(hive: RegHive) -> RegKey {
        match hive {
            RegHive::Hkcu => RegKey::predef(HKEY_CURRENT_USER),
            RegHive::Hklm => RegKey::predef(HKEY_LOCAL_MACHINE),
        }
    }

    fn run_hidden(program: &str, args: &[&str]) -> Result<String, SaneError> {
        let output = Command::new(program)
            .args(args)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(SaneError::Io)?;
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if !output.status.success() {
            return Err(SaneError::CommandFailed(if stderr.is_empty() { stdout } else { stderr }));
        }
        Ok(stdout)
    }

    fn ps_silent(script: &str) -> Result<String, SaneError> {
        Self::run_hidden(
            "powershell.exe",
            &["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script],
        )
    }
}

fn dir_size_seq(root: &Path, cutoff: Option<SystemTime>) -> u64 {
    let mut stack = vec![root.to_path_buf()];
    let mut total = 0u64;
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(ft) = entry.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                if entry.metadata().is_ok_and(|m| (m.file_attributes() & 0x0400) != 0) {
                    continue;
                }
                stack.push(entry.path());
            } else if ft.is_file() {
                if let Ok(meta) = entry.metadata() {
                    if let Some(c) = cutoff {
                        if meta.modified().is_ok_and(|m| m > c) {
                            continue;
                        }
                    }
                    total = total.saturating_add(meta.len());
                }
            }
        }
    }
    total
}

fn dir_size_inner(path: &Path, cutoff: Option<SystemTime>) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.file_type().is_symlink() || (meta.file_attributes() & 0x0400) != 0 {
        return 0;
    }
    if meta.is_file() {
        if let Some(c) = cutoff {
            if meta.modified().is_ok_and(|m| m > c) {
                return 0;
            }
        }
        return meta.len();
    }
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    let mut subdirs = Vec::new();
    let mut total = 0u64;
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            if entry.metadata().is_ok_and(|m| (m.file_attributes() & 0x0400) == 0) {
                subdirs.push(entry.path());
            }
        } else if ft.is_file() {
            if let Ok(m) = entry.metadata() {
                if cutoff.is_some_and(|c| m.modified().is_ok_and(|mod_t| mod_t > c)) {
                    continue;
                }
                total = total.saturating_add(m.len());
            }
        }
    }
    if subdirs.len() < 4 {
        for sub in subdirs {
            total = total.saturating_add(dir_size_seq(&sub, cutoff));
        }
        return total;
    }
    let idx = AtomicUsize::new(0);
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
    let sub_sum: u64 = std::thread::scope(|s| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                s.spawn(|| {
                    let mut sum = 0u64;
                    loop {
                        let i = idx.fetch_add(1, Ordering::Relaxed);
                        if i >= subdirs.len() {
                            break;
                        }
                        sum = sum.saturating_add(dir_size_seq(&subdirs[i], cutoff));
                    }
                    sum
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap_or(0)).sum()
    });
    total.saturating_add(sub_sum)
}

fn remove_tree_inner(path: &Path, cutoff: Option<SystemTime>, children_only: bool) -> u64 {
    if !path.exists() {
        return 0;
    }
    let mut reclaimed = 0u64;
    if children_only && path.is_dir() {
        if let Ok(entries) = fs::read_dir(path) {
            for entry in entries.flatten() {
                reclaimed = reclaimed.saturating_add(remove_tree_inner(&entry.path(), cutoff, false));
            }
        }
        return reclaimed;
    }
    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.file_type().is_symlink() {
        return 0;
    }
    if let Some(c) = cutoff {
        if meta.modified().is_ok_and(|m| m > c) {
            return 0;
        }
    }
    let size = dir_size_inner(path, None);
    let ok = if meta.is_dir() {
        fs::remove_dir_all(path).is_ok()
    } else {
        fs::remove_file(path).is_ok()
    };
    if ok { size } else { 0 }
}

impl SystemBackend for LiveWindowsBackend {
    fn is_admin(&self) -> bool {
        unsafe { IsUserAnAdmin() != 0 }
    }

    fn windows_build(&self) -> u32 {
        self.reg_get(RegHive::Hklm, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber")
            .and_then(|v| v.display().parse::<u32>().ok())
            .unwrap_or(0)
    }

    fn machine_name(&self) -> String {
        env::var("COMPUTERNAME").unwrap_or_else(|_| "WINDOWS-PC".to_string())
    }

    fn user_profile_dir(&self) -> String {
        env::var("USERPROFILE").unwrap_or_default()
    }

    fn local_app_data_dir(&self) -> String {
        env::var("LOCALAPPDATA").unwrap_or_else(|_| self.user_profile_dir())
    }

    fn roaming_app_data_dir(&self) -> String {
        env::var("APPDATA").unwrap_or_else(|_| self.user_profile_dir())  // noqa: 91
    }

    fn temp_dir(&self) -> String {
        env::var("TEMP").unwrap_or_else(|_| env::temp_dir().to_string_lossy().to_string())
    }

    fn system_root_dir(&self) -> String {
        env::var("SystemRoot").unwrap_or_default()
    }

    fn program_data_dir(&self) -> String {
        env::var("ProgramData").unwrap_or_default()
    }

    fn program_files_dir(&self) -> String {
        env::var("ProgramFiles").unwrap_or_default()
    }

    fn documents_dir(&self) -> String {
        self.reg_get(RegHive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders", "Personal")
            .map(|v| v.display().replace("%USERPROFILE%", &self.user_profile_dir()))
            .unwrap_or_else(|| format!(r"{}\Documents", self.user_profile_dir()))
    }

    fn reg_get(&self, hive: RegHive, subkey: &str, name: &str) -> Option<RegValue> {
        let root = Self::root_key(hive);
        let key = root.open_subkey_with_flags(subkey, KEY_READ).ok()?;
        if let Ok(dw) = key.get_value::<u32, _>(name) {
            return Some(RegValue::DWord(dw));
        }
        key.get_value::<String, _>(name).ok().map(RegValue::String)
    }

    fn reg_set(&mut self, hive: RegHive, subkey: &str, name: &str, val: RegValue) -> Result<(), SaneError> {
        let root = Self::root_key(hive);
        let (key, _) = root.create_subkey_with_flags(subkey, KEY_WRITE).map_err(SaneError::Io)?;
        match val {
            RegValue::DWord(d) => key.set_value(name, &d).map_err(SaneError::Io),
            RegValue::String(s) => key.set_value(name, &s).map_err(SaneError::Io),
        }
    }

    fn reg_delete_value(&mut self, hive: RegHive, subkey: &str, name: &str) -> Result<(), SaneError> {
        let root = Self::root_key(hive);
        if let Ok(key) = root.open_subkey_with_flags(subkey, KEY_WRITE) {
            let _ = key.delete_value(name);
        }
        Ok(())
    }

    fn reg_key_exists(&self, hive: RegHive, subkey: &str) -> bool {
        Self::root_key(hive)
            .open_subkey_with_flags(subkey, KEY_READ)
            .is_ok()
    }

    fn reg_set_subkey_default(&mut self, hive: RegHive, subkey: &str, val: &str) -> Result<(), SaneError> {
        let root = Self::root_key(hive);
        let (key, _) = root.create_subkey_with_flags(subkey, KEY_WRITE).map_err(SaneError::Io)?;
        key.set_value("", &val).map_err(SaneError::Io)
    }

    fn reg_delete_tree(&mut self, hive: RegHive, subkey: &str) -> Result<(), SaneError> {
        let root = Self::root_key(hive);
        let _ = root.delete_subkey_all(subkey);
        Ok(())
    }

    fn scheduled_task_state(&self, path: &str, name: &str) -> Option<String> {
        let full = format!("{path}{name}");
        let out = Self::run_hidden("schtasks.exe", &["/Query", "/TN", &full, "/FO", "LIST"]).ok()?;
        for line in out.lines() {
            if let Some(rest) = line.strip_prefix("Status:") {
                return Some(rest.trim().to_string());
            }
        }
        None
    }

    fn set_scheduled_task_enabled(&mut self, path: &str, name: &str, enabled: bool) -> Result<(), SaneError> {
        let full = format!("{path}{name}");
        let flag = if enabled { "/ENABLE" } else { "/DISABLE" };
        Self::run_hidden("schtasks.exe", &["/Change", "/TN", &full, flag])?;
        Ok(())
    }

    fn defender_exclusions(&self) -> Vec<String> {
        let Ok(out) = Self::ps_silent("(Get-MpPreference -ErrorAction SilentlyContinue).ExclusionProcess | ConvertTo-Json -Compress") else {
            return Vec::new();
        };
        if out.is_empty() || out == "null" {
            return Vec::new();
        }
        if let Ok(arr) = serde_json::from_str::<Vec<String>>(&out) {
            return arr;
        }
        serde_json::from_str::<String>(&out).map(|s| vec![s]).unwrap_or_default()
    }

    fn add_defender_exclusion(&mut self, proc_name: &str) -> Result<(), SaneError> {
        let escaped = proc_name.replace('\'', "''");
        Self::ps_silent(&format!("Add-MpPreference -ExclusionProcess '{escaped}'"))?;
        Ok(())
    }

    fn remove_defender_exclusion(&mut self, proc_name: &str) -> Result<(), SaneError> {
        let escaped = proc_name.replace('\'', "''");
        Self::ps_silent(&format!("Remove-MpPreference -ExclusionProcess '{escaped}'"))?;
        Ok(())
    }

    fn installed_appx_packages(&self) -> Vec<String> {
        let Ok(out) = Self::ps_silent("(Get-AppxPackage -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Name) | ConvertTo-Json -Compress") else {
            return Vec::new();
        };
        serde_json::from_str::<Vec<String>>(&out).unwrap_or_default()
    }

    fn remove_appx_package(&mut self, pkg_name: &str) -> Result<(), SaneError> {
        let escaped = pkg_name.replace('\'', "''");
        Self::ps_silent(&format!("Get-AppxPackage -Name '{escaped}' | Remove-AppxPackage"))?;
        Ok(())
    }

    fn adapter_dns_list(&self) -> Vec<AdapterDns> {
        let script = "Get-NetAdapter | Where-Object {$_.Status -eq 'Up' -and !$_.Virtual} | ForEach-Object { $g=$_.InterfaceGuid.ToString(); $v4=@((Get-DnsClientServerAddress -InterfaceAlias $_.Name -AddressFamily IPv4 -ErrorAction SilentlyContinue).ServerAddresses); $v6=@((Get-DnsClientServerAddress -InterfaceAlias $_.Name -AddressFamily IPv6 -ErrorAction SilentlyContinue).ServerAddresses); [ordered]@{alias=$_.Name;guid=$g;dhcpV4=($v4.Count -eq 0);dhcpV6=($v6.Count -eq 0);ipv4Servers=$v4;ipv6Servers=$v6} } | ConvertTo-Json -Compress";
        let Ok(out) = Self::ps_silent(script) else {
            return Vec::new();
        };
        if out.is_empty() || out == "null" {
            return Vec::new();
        }
        if let Ok(arr) = serde_json::from_str::<Vec<AdapterDns>>(&out) {
            return arr;
        }
        serde_json::from_str::<AdapterDns>(&out).map(|a| vec![a]).unwrap_or_default()
    }

    fn set_adapter_dns(&mut self, provider: &str) -> Result<(), SaneError> {
        let servers = match provider.to_ascii_lowercase().as_str() {
            "cloudflare" => "('1.1.1.1','1.0.0.1','2606:4700:4700::1111','2606:4700:4700::1001')",
            "quad9" => "('9.9.9.9','149.112.112.112','2620:fe::fe','2620:fe::9')",
            _ => "",
        };
        let cmd = if servers.is_empty() {
            "Get-NetAdapter | Where-Object {$_.Status -eq 'Up' -and !$_.Virtual} | ForEach-Object { Set-DnsClientServerAddress -InterfaceAlias $_.Name -ResetServerAddresses }".to_string()
        } else {
            format!("Get-NetAdapter | Where-Object {{$_.Status -eq 'Up' -and !$_.Virtual}} | ForEach-Object {{ Set-DnsClientServerAddress -InterfaceAlias $_.Name -ServerAddresses {servers} }}")
        };
        Self::ps_silent(&cmd)?;
        Ok(())
    }

    fn restore_adapter_dns(&mut self, saved: &[AdapterDns]) -> Result<usize, SaneError> {
        let mut count = 0;
        for adapter in saved {
            let alias = adapter.alias.replace('\'', "''");
            if (adapter.dhcp_v4 && adapter.dhcp_v6)
                || (adapter.ipv4_servers.is_empty() && adapter.ipv6_servers.is_empty())
            {
                Self::ps_silent(&format!("Set-DnsClientServerAddress -InterfaceAlias '{alias}' -ResetServerAddresses"))?;
            } else {
                let mut all = adapter.ipv4_servers.clone();
                all.extend(adapter.ipv6_servers.clone());
                let joined: Vec<String> = all.into_iter().map(|s| format!("'{}'", s.replace('\'', "''"))).collect();
                Self::ps_silent(&format!("Set-DnsClientServerAddress -InterfaceAlias '{alias}' -ServerAddresses ({})", joined.join(",")))?;
            }
            count += 1;
        }
        Ok(count)
    }

    fn power_scheme_guids(&self) -> Vec<String> {
        let Ok(out) = Self::run_hidden("powercfg.exe", &["/LIST"]) else {
            return Vec::new();
        };
        out.lines()
            .filter_map(|line| {
                let idx = line.find("GUID:")?;
                let rest = line[idx + 5..].trim_start();
                rest.split_whitespace().next().map(str::to_string)
            })
            .collect()
    }

    fn ultimate_performance_unlocked(&self) -> bool {
        let Ok(out) = Self::run_hidden("powercfg.exe", &["/LIST"]) else {
            return false;
        };
        out.to_ascii_lowercase().contains("ultimate performance")
    }

    fn unlock_ultimate_performance(&mut self) -> Result<(), SaneError> {
        Self::run_hidden("powercfg.exe", &["-duplicatescheme", "e9a42b02-d5df-448d-aa00-03f14749eb61"])?;
        Ok(())
    }

    fn git_autocrlf(&self) -> Option<String> {
        Self::run_hidden("git", &["config", "--global", "core.autocrlf"]).ok()
    }

    fn set_git_autocrlf(&mut self, enabled: bool) -> Result<(), SaneError> {
        Self::run_hidden("git", &["config", "--global", "core.autocrlf", if enabled { "true" } else { "false" }])?;
        Ok(())
    }

    fn search_excluded_folders(&self) -> Vec<String> {
        let script = "$sm=New-Object -ComObject Search.SearchManager;$r=$sm.GetCatalog('SystemIndex').GetCrawlScopeManager().EnumerateScopeRules();$out=@();foreach($f in @('node_modules','.venv','target','.cargo')){foreach($x in $r){if($x.Pattern -eq \"file:///*/$f/*\" -and -not $x.FollowFlags){$out+=$f;break}}};$out|ConvertTo-Json -Compress";
        let Ok(out) = Self::ps_silent(script) else {
            return Vec::new();
        };
        serde_json::from_str::<Vec<String>>(&out).unwrap_or_default()
    }

    fn add_search_exclusions(&mut self, folders: &[&str]) -> Result<(), SaneError> {
        let quoted: Vec<String> = folders.iter().map(|f| format!("'{}'", f.replace('\'', "''"))).collect();
        let script = format!("$sm=New-Object -ComObject Search.SearchManager;$c=$sm.GetCatalog('SystemIndex').GetCrawlScopeManager();foreach($f in @({})){{$c.AddUserScopeRule(\"file:///*/$f/*\",$false,$false,$null)}};$c.SaveAll()", quoted.join(","));
        Self::ps_silent(&script)?;
        Ok(())
    }

    fn remove_search_exclusions(&mut self, folders: &[&str]) -> Result<(), SaneError> {
        let quoted: Vec<String> = folders.iter().map(|f| format!("'{}'", f.replace('\'', "''"))).collect();
        let script = format!("$sm=New-Object -ComObject Search.SearchManager;$c=$sm.GetCatalog('SystemIndex').GetCrawlScopeManager();foreach($f in @({})){{$c.RemoveScopeRule(\"file:///*/$f/*\")}};$c.SaveAll()", quoted.join(","));
        Self::ps_silent(&script)?;
        Ok(())
    }

    fn path_exists(&self, path: &str) -> bool {
        Path::new(path).exists()
    }

    fn is_process_running(&self, name: &str) -> bool {
        Self::run_hidden("tasklist.exe", &["/FI", &format!("IMAGENAME eq {name}.exe"), "/NH"])
            .is_ok_and(|out| out.to_ascii_lowercase().contains(&format!("{name}.exe").to_ascii_lowercase()))
    }

    fn read_file(&self, path: &str) -> Option<String> {
        fs::read_to_string(path).ok()
    }

    fn write_file(&mut self, path: &str, content: &str) -> Result<(), SaneError> {
        if let Some(parent) = Path::new(path).parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, content).map_err(SaneError::Io)
    }

    fn list_subdirs(&self, parent: &str) -> Vec<String> {
        let Ok(entries) = fs::read_dir(parent) else {
            return Vec::new();
        };
        let mut out: Vec<String> = entries
            .flatten()
            .filter(|e| e.path().is_dir())
            .map(|e| e.path().to_string_lossy().to_string())
            .collect();
        out.sort();
        out
    }

    fn find_subfolders_named(&self, root: &str, folder_name: &str) -> Vec<String> {
        let mut out = Vec::new();
        let Ok(entries) = fs::read_dir(root) else {
            return out;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                let candidate = p.join(folder_name);
                if candidate.is_dir() {
                    out.push(candidate.to_string_lossy().to_string());
                }
            }
        }
        out
    }

    fn path_size(&self, path: &str, min_age_days: u32) -> u64 {
        let cutoff = if min_age_days > 0 {
            SystemTime::now().checked_sub(Duration::from_secs(u64::from(min_age_days) * 86_400))
        } else {
            None
        };
        dir_size_inner(Path::new(path), cutoff)
    }

    fn delete_path(&mut self, path: &str, min_age_days: u32, children_only: bool) -> Result<u64, SaneError> {
        let cutoff = if min_age_days > 0 {
            SystemTime::now().checked_sub(Duration::from_secs(u64::from(min_age_days) * 86_400))
        } else {
            None
        };
        Ok(remove_tree_inner(Path::new(path), cutoff, children_only))
    }

    fn free_space_c(&self) -> u64 {
        0
    }

    fn find_command(&self, cmd: &str) -> Option<String> {
        let path_var = env::var_os("PATH")?;
        let exts = [".exe", ".cmd", ".bat", ""];
        for dir in env::split_paths(&path_var) {
            for ext in exts {
                let cand: PathBuf = dir.join(format!("{cmd}{ext}"));
                if cand.is_file() {
                    return Some(cand.to_string_lossy().to_string());
                }
            }
        }
        None
    }

    fn run_command(&mut self, program: &str, args: &[&str]) -> Result<String, SaneError> {
        Self::run_hidden(program, args)
    }

    fn user_env_path(&self) -> String {
        self.reg_get(RegHive::Hkcu, "Environment", "Path")
            .map(|v| v.display())
            .unwrap_or_default()
    }

    fn set_user_env_path(&mut self, new_path: &str) -> Result<(), SaneError> {
        self.reg_set(RegHive::Hkcu, "Environment", "Path", RegValue::String(new_path.to_string()))
    }

    fn create_restore_point(&mut self, description: &str) -> Result<(), SaneError> {
        let escaped = description.replace('\'', "''");
        Self::ps_silent(&format!("Checkpoint-Computer -Description '{escaped}' -RestorePointType 'MODIFY_SETTINGS'"))?;
        Ok(())
    }

    fn restart_explorer(&mut self) -> Result<(), SaneError> {
        let _ = Self::run_hidden("taskkill.exe", &["/F", "/IM", "explorer.exe"]);
        let _ = Command::new("explorer.exe").creation_flags(CREATE_NO_WINDOW).spawn();
        Ok(())
    }
}
