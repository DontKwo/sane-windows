//! System abstraction trait (`SystemBackend`) and deterministic `MockBackend` for safe testing.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::error::SaneError;

/// Windows registry hive selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum RegHive {
    Hkcu,
    Hklm,
}

impl RegHive {
    /// Return canonical PowerShell-style hive prefix (`HKCU:` or `HKLM:`).
    pub fn ps_prefix(self) -> &'static str {
        match self {
            Self::Hkcu => "HKCU:",
            Self::Hklm => "HKLM:",
        }
    }

    /// Format a full Windows Registry path using hive prefix.
    pub fn format_path(self, subkey: &str) -> String {
        let trimmed = subkey.trim_start_matches(['\\', '/']);
        format!("{}\\{trimmed}", self.ps_prefix())
    }

    /// Format a snapshot registry lookup key `<HIVE>:\<subkey>::<name>`.
    pub fn format_snapshot_key(self, subkey: &str, name: &str) -> String {
        let display_name = if name.is_empty() { "(Default)" } else { name };
        format!("{}::{display_name}", self.format_path(subkey))
    }

    /// Parse hive and subkey from either `HKCU:\Software\...` or `HKLM:\...`.
    pub fn parse_ps_path(raw: &str) -> Option<(Self, &str)> {
        if let Some(rest) = raw.strip_prefix("HKCU:").and_then(|s| s.strip_prefix('\\').or_else(|| s.strip_prefix('/'))) {
            return Some((Self::Hkcu, rest));
        }
        if let Some(rest) = raw.strip_prefix("HKLM:").and_then(|s| s.strip_prefix('\\').or_else(|| s.strip_prefix('/'))) {
            return Some((Self::Hklm, rest));
        }
        None
    }
}

/// Supported Windows registry value types.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RegValue {
    DWord(u32),
    String(String),
}

impl RegValue {
    pub fn type_label(&self) -> &'static str {
        match self {
            Self::DWord(_) => "DWord",
            Self::String(_) => "String",
        }
    }

    pub fn display(&self) -> String {
        match self {
            Self::DWord(v) => v.to_string(),
            Self::String(s) => s.clone(),
        }
    }

    pub fn as_dword(&self) -> Option<u32> {
        match self {
            Self::DWord(v) => Some(*v),
            Self::String(s) => s.parse::<u32>().ok(),
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            Self::DWord(_) => None,
        }
    }
}

/// Recorded state of a Windows scheduled task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskState {
    #[serde(rename = "Path")]
    pub path: String,
    #[serde(rename = "Name")]
    pub name: String,
    #[serde(rename = "State")]
    pub state: Option<String>,
}

/// Recorded DNS state for one active physical network adapter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdapterDns {
    pub alias: String,
    pub guid: String,
    pub dhcp_v4: bool,
    pub dhcp_v6: bool,
    #[serde(default)]
    pub ipv4_servers: Vec<String>,
    #[serde(default)]
    pub ipv6_servers: Vec<String>,
}

/// OS and system capability interface implemented for real Win32 and in-memory mocks.
pub trait SystemBackend {
    fn is_admin(&self) -> bool;
    fn windows_build(&self) -> u32;
    fn machine_name(&self) -> String;
    fn user_profile_dir(&self) -> String;
    fn local_app_data_dir(&self) -> String;
    fn roaming_app_data_dir(&self) -> String;
    fn temp_dir(&self) -> String;
    fn system_root_dir(&self) -> String;
    fn program_data_dir(&self) -> String;
    fn program_files_dir(&self) -> String;
    fn documents_dir(&self) -> String;

    fn reg_get(&self, hive: RegHive, subkey: &str, name: &str) -> Option<RegValue>;
    fn reg_set(&mut self, hive: RegHive, subkey: &str, name: &str, val: RegValue) -> Result<(), SaneError>;
    fn reg_delete_value(&mut self, hive: RegHive, subkey: &str, name: &str) -> Result<(), SaneError>;
    fn reg_key_exists(&self, hive: RegHive, subkey: &str) -> bool;
    fn reg_set_subkey_default(&mut self, hive: RegHive, subkey: &str, val: &str) -> Result<(), SaneError>;
    fn reg_delete_tree(&mut self, hive: RegHive, subkey: &str) -> Result<(), SaneError>;

    fn scheduled_task_state(&self, path: &str, name: &str) -> Option<String>;
    fn set_scheduled_task_enabled(&mut self, path: &str, name: &str, enabled: bool) -> Result<(), SaneError>;

    fn defender_exclusions(&self) -> Vec<String>;
    fn add_defender_exclusion(&mut self, proc_name: &str) -> Result<(), SaneError>;
    fn remove_defender_exclusion(&mut self, proc_name: &str) -> Result<(), SaneError>;

    fn installed_appx_packages(&self) -> Vec<String>;
    fn remove_appx_package(&mut self, pkg_name: &str) -> Result<(), SaneError>;

    fn adapter_dns_list(&self) -> Vec<AdapterDns>;
    fn set_adapter_dns(&mut self, provider: &str) -> Result<(), SaneError>;
    fn restore_adapter_dns(&mut self, saved: &[AdapterDns]) -> Result<usize, SaneError>;

    fn power_scheme_guids(&self) -> Vec<String>;
    fn ultimate_performance_unlocked(&self) -> bool;
    fn unlock_ultimate_performance(&mut self) -> Result<(), SaneError>;

    fn git_autocrlf(&self) -> Option<String>;
    fn set_git_autocrlf(&mut self, enabled: bool) -> Result<(), SaneError>;

    fn search_excluded_folders(&self) -> Vec<String>;
    fn add_search_exclusions(&mut self, folders: &[&str]) -> Result<(), SaneError>;
    fn remove_search_exclusions(&mut self, folders: &[&str]) -> Result<(), SaneError>;

    fn path_exists(&self, path: &str) -> bool;
    fn is_process_running(&self, name: &str) -> bool;
    fn read_file(&self, path: &str) -> Option<String>;
    fn write_file(&mut self, path: &str, content: &str) -> Result<(), SaneError>;
    fn list_subdirs(&self, parent: &str) -> Vec<String>;
    fn find_subfolders_named(&self, root: &str, folder_name: &str) -> Vec<String>;
    fn path_size(&self, path: &str, min_age_days: u32) -> u64;
    fn delete_path(&mut self, path: &str, min_age_days: u32, children_only: bool) -> Result<u64, SaneError>;
    fn free_space_c(&self) -> u64;

    fn find_command(&self, cmd: &str) -> Option<String>;
    fn run_command(&mut self, program: &str, args: &[&str]) -> Result<String, SaneError>;
    fn user_env_path(&self) -> String;
    fn set_user_env_path(&mut self, new_path: &str) -> Result<(), SaneError>;

    fn create_restore_point(&mut self, description: &str) -> Result<(), SaneError>;
    fn restart_explorer(&mut self) -> Result<(), SaneError>;
}

fn norm_reg_key(hive: RegHive, subkey: &str, name: &str) -> (RegHive, String, String) {
    (
        hive,
        subkey.trim_matches(['\\', '/']).to_ascii_lowercase(),
        name.to_ascii_lowercase(),
    )
}

/// Deterministic in-memory backend for host-independent unit and round-trip tests.
#[derive(Debug, Clone)]
pub struct MockBackend {
    pub admin: bool,
    pub build_number: u32,
    pub machine: String,
    pub reg_values: BTreeMap<(RegHive, String, String), RegValue>,
    pub reg_keys: BTreeSet<(RegHive, String)>,
    pub tasks: BTreeMap<(String, String), String>,
    pub defender_procs: Vec<String>,
    pub appx_packages: Vec<String>,
    pub adapters: Vec<AdapterDns>,
    pub power_guids: Vec<String>,
    pub ultimate_unlocked: bool,
    pub git_autocrlf_val: Option<String>,
    pub search_exclusions: Vec<String>,
    pub files: BTreeMap<String, String>,
    pub dirs: BTreeSet<String>,
    pub dir_sizes: BTreeMap<String, u64>,
    pub running_procs: BTreeSet<String>,
    pub commands: BTreeMap<String, String>,
    pub env_user_path: String,
    pub free_c_bytes: u64,
    pub command_log: Vec<String>,
    pub explorer_restarted: usize,
    pub restore_points: Vec<String>,
}

impl Default for MockBackend {
    fn default() -> Self {
        Self {
            admin: false,
            build_number: 26100,
            machine: "MOCK-WORKSTATION".to_string(),
            reg_values: BTreeMap::new(),
            reg_keys: BTreeSet::new(),
            tasks: BTreeMap::new(),
            defender_procs: Vec::new(),
            appx_packages: Vec::new(),
            adapters: Vec::new(),
            power_guids: Vec::new(),
            ultimate_unlocked: false,
            git_autocrlf_val: None,
            search_exclusions: Vec::new(),
            files: BTreeMap::new(),
            dirs: BTreeSet::new(),
            dir_sizes: BTreeMap::new(),
            running_procs: BTreeSet::new(),
            commands: BTreeMap::new(),
            env_user_path: String::new(),
            free_c_bytes: 100 * 1024 * 1024 * 1024,
            command_log: Vec::new(),
            explorer_restarted: 0,
            restore_points: Vec::new(),
        }
    }
}

impl MockBackend {
    pub fn seed_reg(&mut self, hive: RegHive, subkey: &str, name: &str, val: RegValue) {
        let key_lc = subkey.trim_matches(['\\', '/']).to_ascii_lowercase();
        self.reg_keys.insert((hive, key_lc.clone()));
        self.reg_values
            .insert((hive, key_lc, name.to_ascii_lowercase()), val);
    }

    pub fn seed_task(&mut self, path: &str, name: &str, state: &str) {
        self.tasks.insert((path.to_string(), name.to_string()), state.to_string());
    }
}

impl SystemBackend for MockBackend {
    fn is_admin(&self) -> bool {
        self.admin
    }

    fn windows_build(&self) -> u32 {
        self.build_number
    }

    fn machine_name(&self) -> String {
        self.machine.clone()
    }

    fn user_profile_dir(&self) -> String {
        r"mock\user".to_string()
    }

    fn local_app_data_dir(&self) -> String {
        r"mock\user\local".to_string()
    }

    fn roaming_app_data_dir(&self) -> String {
        r"mock\user\roaming".to_string()
    }

    fn temp_dir(&self) -> String {
        r"mock\user\temp".to_string()
    }

    fn system_root_dir(&self) -> String {
        r"mock\windows".to_string()
    }

    fn program_data_dir(&self) -> String {
        r"mock\programdata".to_string()
    }

    fn program_files_dir(&self) -> String {
        r"mock\programfiles".to_string()
    }

    fn documents_dir(&self) -> String {
        r"mock\user\documents".to_string()
    }

    fn reg_get(&self, hive: RegHive, subkey: &str, name: &str) -> Option<RegValue> {
        self.reg_values.get(&norm_reg_key(hive, subkey, name)).cloned()
    }

    fn reg_set(&mut self, hive: RegHive, subkey: &str, name: &str, val: RegValue) -> Result<(), SaneError> {
        if hive == RegHive::Hklm && !self.admin {
            return Err(SaneError::PermissionDenied(subkey.to_string()));
        }
        let key_lc = subkey.trim_matches(['\\', '/']).to_ascii_lowercase();
        self.reg_keys.insert((hive, key_lc.clone()));
        self.reg_values.insert((hive, key_lc, name.to_ascii_lowercase()), val);
        Ok(())
    }

    fn reg_delete_value(&mut self, hive: RegHive, subkey: &str, name: &str) -> Result<(), SaneError> {
        if hive == RegHive::Hklm && !self.admin {
            return Err(SaneError::PermissionDenied(subkey.to_string()));
        }
        self.reg_values.remove(&norm_reg_key(hive, subkey, name));
        Ok(())
    }

    fn reg_key_exists(&self, hive: RegHive, subkey: &str) -> bool {
        let key_lc = subkey.trim_matches(['\\', '/']).to_ascii_lowercase();
        self.reg_keys.contains(&(hive, key_lc))
    }

    fn reg_set_subkey_default(&mut self, hive: RegHive, subkey: &str, val: &str) -> Result<(), SaneError> {
        self.reg_set(hive, subkey, "", RegValue::String(val.to_string()))
    }

    fn reg_delete_tree(&mut self, hive: RegHive, subkey: &str) -> Result<(), SaneError> {
        if hive == RegHive::Hklm && !self.admin {
            return Err(SaneError::PermissionDenied(subkey.to_string()));
        }
        let prefix = subkey.trim_matches(['\\', '/']).to_ascii_lowercase();
        self.reg_keys
            .retain(|(h, k)| *h != hive || (*k != prefix && !k.starts_with(&format!("{prefix}\\"))));
        self.reg_values
            .retain(|(h, k, _), _| *h != hive || (*k != prefix && !k.starts_with(&format!("{prefix}\\"))));
        Ok(())
    }

    fn scheduled_task_state(&self, path: &str, name: &str) -> Option<String> {
        self.tasks.get(&(path.to_string(), name.to_string())).cloned()
    }

    fn set_scheduled_task_enabled(&mut self, path: &str, name: &str, enabled: bool) -> Result<(), SaneError> {
        if !self.admin {
            return Err(SaneError::PermissionDenied(format!("{path}{name}")));
        }
        let key = (path.to_string(), name.to_string());
        if self.tasks.contains_key(&key) {
            self.tasks.insert(key, if enabled { "Ready" } else { "Disabled" }.to_string());
        }
        Ok(())
    }

    fn defender_exclusions(&self) -> Vec<String> {
        self.defender_procs.clone()
    }

    fn add_defender_exclusion(&mut self, proc_name: &str) -> Result<(), SaneError> {
        if !self.admin {
            return Err(SaneError::PermissionDenied(proc_name.to_string()));
        }
        if !self.defender_procs.iter().any(|p| p.eq_ignore_ascii_case(proc_name)) {
            self.defender_procs.push(proc_name.to_string());
        }
        Ok(())
    }

    fn remove_defender_exclusion(&mut self, proc_name: &str) -> Result<(), SaneError> {
        if !self.admin {
            return Err(SaneError::PermissionDenied(proc_name.to_string()));
        }
        self.defender_procs.retain(|p| !p.eq_ignore_ascii_case(proc_name));
        Ok(())
    }

    fn installed_appx_packages(&self) -> Vec<String> {
        self.appx_packages.clone()
    }

    fn remove_appx_package(&mut self, pkg_name: &str) -> Result<(), SaneError> {
        self.appx_packages.retain(|p| p != pkg_name);
        Ok(())
    }

    fn adapter_dns_list(&self) -> Vec<AdapterDns> {
        self.adapters.clone()
    }

    fn set_adapter_dns(&mut self, provider: &str) -> Result<(), SaneError> {
        if !self.admin {
            return Err(SaneError::PermissionDenied("DNS configuration".into()));
        }
        let (v4, v6, dhcp) = match provider.to_ascii_lowercase().as_str() {
            "cloudflare" => (
                vec!["1.1.1.1".to_string(), "1.0.0.1".to_string()],
                vec!["2606:4700:4700::1111".to_string(), "2606:4700:4700::1001".to_string()],
                false,
            ),
            "quad9" => (
                vec!["9.9.9.9".to_string(), "149.112.112.112".to_string()],
                vec!["2620:fe::fe".to_string(), "2620:fe::9".to_string()],
                false,
            ),
            _ => (Vec::new(), Vec::new(), true),
        };
        for adapter in &mut self.adapters {
            adapter.dhcp_v4 = dhcp;
            adapter.dhcp_v6 = dhcp;
            adapter.ipv4_servers = v4.clone();
            adapter.ipv6_servers = v6.clone();
        }
        Ok(())
    }

    fn restore_adapter_dns(&mut self, saved: &[AdapterDns]) -> Result<usize, SaneError> {
        let mut restored = 0;
        for s in saved {
            if let Some(curr) = self.adapters.iter_mut().find(|a| a.alias == s.alias) {
                let same = curr.dhcp_v4 == s.dhcp_v4
                    && curr.dhcp_v6 == s.dhcp_v6
                    && curr.ipv4_servers == s.ipv4_servers
                    && curr.ipv6_servers == s.ipv6_servers;
                if !same {
                    if !self.admin {
                        return Err(SaneError::PermissionDenied(s.alias.clone()));
                    }
                    *curr = s.clone();
                    restored += 1;
                }
            }
        }
        Ok(restored)
    }

    fn power_scheme_guids(&self) -> Vec<String> {
        self.power_guids.clone()
    }

    fn ultimate_performance_unlocked(&self) -> bool {
        self.ultimate_unlocked
    }

    fn unlock_ultimate_performance(&mut self) -> Result<(), SaneError> {
        self.ultimate_unlocked = true;
        Ok(())
    }

    fn git_autocrlf(&self) -> Option<String> {
        self.git_autocrlf_val.clone()
    }

    fn set_git_autocrlf(&mut self, enabled: bool) -> Result<(), SaneError> {
        self.git_autocrlf_val = Some(if enabled { "true" } else { "false" }.to_string());
        Ok(())
    }

    fn search_excluded_folders(&self) -> Vec<String> {
        self.search_exclusions.clone()
    }

    fn add_search_exclusions(&mut self, folders: &[&str]) -> Result<(), SaneError> {
        if !self.admin {
            return Err(SaneError::PermissionDenied("Search Indexer".into()));
        }
        for folder in folders {
            if !self.search_exclusions.iter().any(|f| f == folder) {
                self.search_exclusions.push((*folder).to_string());
            }
        }
        Ok(())
    }

    fn remove_search_exclusions(&mut self, folders: &[&str]) -> Result<(), SaneError> {
        if !self.admin {
            return Err(SaneError::PermissionDenied("Search Indexer".into()));
        }
        self.search_exclusions.retain(|f| !folders.contains(&f.as_str()));
        Ok(())
    }

    fn path_exists(&self, path: &str) -> bool {
        self.files.contains_key(path) || self.dirs.contains(path) || self.dir_sizes.contains_key(path)
    }

    fn is_process_running(&self, name: &str) -> bool {
        self.running_procs.contains(&name.to_ascii_lowercase())
    }

    fn read_file(&self, path: &str) -> Option<String> {
        self.files.get(path).cloned()
    }

    fn write_file(&mut self, path: &str, content: &str) -> Result<(), SaneError> {
        self.files.insert(path.to_string(), content.to_string());
        Ok(())
    }

    fn list_subdirs(&self, parent: &str) -> Vec<String> {
        let prefix = format!("{}\\", parent.trim_end_matches(['\\', '/']));
        let mut found: Vec<String> = self
            .dirs
            .iter()
            .filter(|d| d.starts_with(&prefix) && !d[prefix.len()..].contains('\\'))
            .cloned()
            .collect();
        found.sort();
        found
    }

    fn find_subfolders_named(&self, root: &str, folder_name: &str) -> Vec<String> {
        let suffix = format!("\\{folder_name}");
        self.dirs
            .iter()
            .filter(|d| d.starts_with(root) && d.ends_with(&suffix))
            .cloned()
            .collect()
    }

    fn path_size(&self, path: &str, _min_age_days: u32) -> u64 {
        if let Some(size) = self.dir_sizes.get(path) {
            return *size;
        }
        self.files.get(path).map_or(0, |s| s.len() as u64)
    }

    fn delete_path(&mut self, path: &str, _min_age_days: u32, _children_only: bool) -> Result<u64, SaneError> {
        let freed = self.path_size(path, 0);
        self.dir_sizes.remove(path);
        self.files.remove(path);
        self.dirs.remove(path);
        self.free_c_bytes = self.free_c_bytes.saturating_add(freed);
        Ok(freed)
    }

    fn free_space_c(&self) -> u64 {
        self.free_c_bytes
    }

    fn find_command(&self, cmd: &str) -> Option<String> {
        self.commands.get(&cmd.to_ascii_lowercase()).cloned()
    }

    fn run_command(&mut self, program: &str, args: &[&str]) -> Result<String, SaneError> {
        self.command_log.push(format!("{program} {}", args.join(" ")));
        Ok(format!("mock ok: {program}"))
    }

    fn user_env_path(&self) -> String {
        self.env_user_path.clone()
    }

    fn set_user_env_path(&mut self, new_path: &str) -> Result<(), SaneError> {
        self.env_user_path = new_path.to_string();
        Ok(())
    }

    fn create_restore_point(&mut self, description: &str) -> Result<(), SaneError> {
        if !self.admin {
            return Err(SaneError::PermissionDenied("System Restore Point".into()));
        }
        self.restore_points.push(description.to_string());
        Ok(())
    }

    fn restart_explorer(&mut self) -> Result<(), SaneError> {
        self.explorer_restarted += 1;
        Ok(())
    }
}
