//! Configuration schema, YAML parser/serializer, validation, and human-readable tweak catalog.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::SaneError;

pub const DEFAULT_BLOATWARE_ALLOWLIST: &[&str] = &[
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

pub const DEFAULT_DEFENDER_SUGGESTIONS: &[&str] = &["git.exe", "cargo.exe", "python.exe", "uv.exe"];

pub fn default_bloatware_list() -> Vec<String> {
    DEFAULT_BLOATWARE_ALLOWLIST.iter().map(|s| (*s).to_string()).collect()
}

/// Complete YAML configuration matching `config.yaml` and `profiles/developer.yaml`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SaneConfig {
    pub privacy: PrivacyConfig,
    pub explorer: ExplorerConfig,
    pub performance: PerformanceConfig,
    pub ui_debloat: UiDebloatConfig,
    pub developer: DeveloperConfig,
    pub windows_update: WindowsUpdateConfig,
    pub network: NetworkConfig,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PrivacyConfig {
    pub disable_telemetry: bool,
    pub disable_advertising_id: bool,
    pub disable_bing_search: bool,
    pub disable_activity_history: bool,
    pub disable_feedback_prompts: bool,
    pub disable_telemetry_tasks: bool,
    pub disable_suggested_actions: bool,
    pub disable_diagtrack_service: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ExplorerConfig {
    pub show_file_extensions: bool,
    pub show_hidden_files: bool,
    pub launch_to_this_pc: bool,
    pub show_full_path_in_title: bool,
    pub show_seconds_in_clock: bool,
    pub add_open_with_code: bool,
    pub add_open_in_terminal: bool,
    pub enable_taskbar_end_task: bool,
    pub disable_search_highlights: bool,
    pub disable_store_app_prompt: bool,
    pub disable_lock_screen_ads: bool,
    pub disable_snap_assist_popups: bool,
    pub disable_mouse_sticky_corners: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PerformanceConfig {
    pub disable_startup_delay: bool,
    pub disable_edge_background_tasks: bool,
    pub disable_fast_startup: bool,
    pub unlock_ultimate_performance: bool,
    pub enable_hardware_gpu_scheduling: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiDebloatConfig {
    pub enable_dark_mode: bool,
    pub classic_context_menu: bool,
    pub left_align_taskbar: bool,
    pub disable_aero_shake: bool,
    pub hide_taskbar_copilot_button: bool,
    pub hide_taskbar_task_view: bool,
    pub hide_taskbar_widgets: bool,
    pub disable_widgets_hover: bool,
    pub disable_start_recommendations: bool,
    pub silence_tips_and_suggestions: bool,
    pub remove_bloatware_apps: bool,
    pub disable_sticky_keys_popup: bool,
    pub bloatware_list: Vec<String>,
}

impl Default for UiDebloatConfig {
    fn default() -> Self {
        Self {
            enable_dark_mode: false,
            classic_context_menu: false,
            left_align_taskbar: false,
            disable_aero_shake: false,
            hide_taskbar_copilot_button: false,
            hide_taskbar_task_view: false,
            hide_taskbar_widgets: false,
            disable_widgets_hover: false,
            disable_start_recommendations: false,
            silence_tips_and_suggestions: false,
            remove_bloatware_apps: false,
            disable_sticky_keys_popup: false,
            bloatware_list: default_bloatware_list(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DeveloperConfig {
    pub defender_dev_exclusions: Vec<String>,
    pub enable_developer_mode: bool,
    pub enable_long_paths: bool,
    pub configure_git_autocrlf: bool,
    pub enable_powershell_shortcuts: bool,
    pub enable_unix_commands: bool,
    pub enable_terminal_duplicate_tab: bool,
    pub show_cwd_in_tab_title: bool,
    pub require_ctrl_shift_copy_paste: bool,
    pub exclude_dev_folders_from_search: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowsUpdateConfig {
    pub no_auto_restart_logged_on: bool,
    pub exclude_drivers: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct NetworkConfig {
    pub secure_dns_provider: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BloatwareItem {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TweakSpec {
    pub key: String,
    pub label: String,
    pub description: String,
    pub requires_admin: bool,
    pub reversible: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategorySpec {
    pub id: String,
    pub label: String,
    pub description: String,
    pub tweaks: Vec<TweakSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationError {
    pub warnings: Vec<String>,
}

pub fn manual_undo_settings() -> &'static [&'static str] {
    &["ui_debloat.remove_bloatware_apps"]
}

/// Parse `SaneConfig` from YAML string safely.
pub fn load_config_yaml(raw_yaml: &str) -> Result<SaneConfig, SaneError> {
    let clean = raw_yaml.trim_start_matches('\u{feff}');
    if clean.trim().is_empty() {
        return Ok(SaneConfig::default());
    }
    serde_yaml::from_str::<SaneConfig>(clean).map_err(|err| SaneError::Yaml(err.to_string()))
}

/// Validate config sections, DNS provider values, and allowlisted bloatware apps.
pub fn validate_config(raw_yaml: &str, cfg: &SaneConfig) -> Vec<String> {
    let mut warnings = Vec::new();
    let known_sections = [
        "privacy",
        "explorer",
        "performance",
        "ui_debloat",
        "developer",
        "windows_update",
        "network",
    ];
    if let Ok(val) = serde_yaml::from_str::<serde_yaml::Value>(raw_yaml) {
        if let Some(map) = val.as_mapping() {
            for (k, _) in map {
                if let Some(sec) = k.as_str() {
                    if !known_sections.contains(&sec) {
                        warnings.push(format!("Unknown config section: '{sec}'"));
                    }
                }
            }
        }
    }
    if let Some(ref provider) = cfg.network.secure_dns_provider {
        let lower = provider.trim().to_ascii_lowercase();
        if !lower.is_empty() && !matches!(lower.as_str(), "cloudflare" | "quad9" | "off") {
            warnings.push(format!(
                "Unknown network.secure_dns_provider '{provider}'. Expected 'cloudflare', 'quad9', or 'off'."
            ));
        }
    }
    for app in &cfg.ui_debloat.bloatware_list {
        if !DEFAULT_BLOATWARE_ALLOWLIST.contains(&app.as_str()) {
            warnings.push(format!("App '{app}' is not in the safe bloatware removal allowlist."));
        }
    }
    warnings
}

fn ybool(val: bool) -> &'static str {
    if val { "true" } else { "false" }
}

/// Serialize `SaneConfig` cleanly with readable section headings and comments.
pub fn save_config_yaml(cfg: &SaneConfig, header_note: &str) -> String {
    let mut out = String::new();
    if !header_note.is_empty() {
        out.push_str(header_note);
        if !header_note.ends_with('\n') {
            out.push('\n');
        }
    }
    let push_section = |buf: &mut String, name: &str| {
        buf.push_str(name);
        buf.push(':');
        buf.push('\n');
    };
    push_section(&mut out, "privacy");
    out.push_str(&format!("  disable_telemetry: {}\n", ybool(cfg.privacy.disable_telemetry)));
    out.push_str(&format!("  disable_advertising_id: {}\n", ybool(cfg.privacy.disable_advertising_id)));
    out.push_str(&format!("  disable_bing_search: {}\n", ybool(cfg.privacy.disable_bing_search)));
    out.push_str(&format!("  disable_activity_history: {}\n", ybool(cfg.privacy.disable_activity_history)));
    out.push_str(&format!("  disable_feedback_prompts: {}\n", ybool(cfg.privacy.disable_feedback_prompts)));
    out.push_str(&format!("  disable_telemetry_tasks: {}\n", ybool(cfg.privacy.disable_telemetry_tasks)));
    out.push_str(&format!("  disable_suggested_actions: {}\n", ybool(cfg.privacy.disable_suggested_actions)));
    out.push_str(&format!("  disable_diagtrack_service: {}\n\n", ybool(cfg.privacy.disable_diagtrack_service)));

    push_section(&mut out, "explorer");
    out.push_str(&format!("  show_file_extensions: {}\n", ybool(cfg.explorer.show_file_extensions)));
    out.push_str(&format!("  show_hidden_files: {}\n", ybool(cfg.explorer.show_hidden_files)));
    out.push_str(&format!("  launch_to_this_pc: {}\n", ybool(cfg.explorer.launch_to_this_pc)));
    out.push_str(&format!("  show_full_path_in_title: {}\n", ybool(cfg.explorer.show_full_path_in_title)));
    out.push_str(&format!("  show_seconds_in_clock: {}\n", ybool(cfg.explorer.show_seconds_in_clock)));
    out.push_str(&format!("  add_open_with_code: {}\n", ybool(cfg.explorer.add_open_with_code)));
    out.push_str(&format!("  add_open_in_terminal: {}\n", ybool(cfg.explorer.add_open_in_terminal)));
    out.push_str(&format!("  enable_taskbar_end_task: {}\n", ybool(cfg.explorer.enable_taskbar_end_task)));
    out.push_str(&format!("  disable_search_highlights: {}\n", ybool(cfg.explorer.disable_search_highlights)));
    out.push_str(&format!("  disable_store_app_prompt: {}\n", ybool(cfg.explorer.disable_store_app_prompt)));
    out.push_str(&format!("  disable_lock_screen_ads: {}\n", ybool(cfg.explorer.disable_lock_screen_ads)));
    out.push_str(&format!("  disable_snap_assist_popups: {}\n", ybool(cfg.explorer.disable_snap_assist_popups)));
    out.push_str(&format!("  disable_mouse_sticky_corners: {}\n\n", ybool(cfg.explorer.disable_mouse_sticky_corners)));

    push_section(&mut out, "performance");
    out.push_str(&format!("  disable_startup_delay: {}\n", ybool(cfg.performance.disable_startup_delay)));
    out.push_str(&format!("  disable_edge_background_tasks: {}\n", ybool(cfg.performance.disable_edge_background_tasks)));
    out.push_str(&format!("  disable_fast_startup: {}\n", ybool(cfg.performance.disable_fast_startup)));
    out.push_str(&format!("  unlock_ultimate_performance: {}\n", ybool(cfg.performance.unlock_ultimate_performance)));
    out.push_str(&format!("  enable_hardware_gpu_scheduling: {}\n\n", ybool(cfg.performance.enable_hardware_gpu_scheduling)));

    push_section(&mut out, "ui_debloat");
    out.push_str(&format!("  enable_dark_mode: {}\n", ybool(cfg.ui_debloat.enable_dark_mode)));
    out.push_str(&format!("  classic_context_menu: {}\n", ybool(cfg.ui_debloat.classic_context_menu)));
    out.push_str(&format!("  left_align_taskbar: {}\n", ybool(cfg.ui_debloat.left_align_taskbar)));
    out.push_str(&format!("  disable_aero_shake: {}\n", ybool(cfg.ui_debloat.disable_aero_shake)));
    out.push_str(&format!("  hide_taskbar_copilot_button: {}\n", ybool(cfg.ui_debloat.hide_taskbar_copilot_button)));
    out.push_str(&format!("  hide_taskbar_task_view: {}\n", ybool(cfg.ui_debloat.hide_taskbar_task_view)));
    out.push_str(&format!("  hide_taskbar_widgets: {}\n", ybool(cfg.ui_debloat.hide_taskbar_widgets)));
    out.push_str(&format!("  disable_widgets_hover: {}\n", ybool(cfg.ui_debloat.disable_widgets_hover)));
    out.push_str(&format!("  disable_start_recommendations: {}\n", ybool(cfg.ui_debloat.disable_start_recommendations)));
    out.push_str(&format!("  silence_tips_and_suggestions: {}\n", ybool(cfg.ui_debloat.silence_tips_and_suggestions)));
    out.push_str(&format!("  remove_bloatware_apps: {}\n", ybool(cfg.ui_debloat.remove_bloatware_apps)));
    out.push_str(&format!("  disable_sticky_keys_popup: {}\n", ybool(cfg.ui_debloat.disable_sticky_keys_popup)));
    if cfg.ui_debloat.bloatware_list.is_empty() {
        out.push_str("  bloatware_list: []\n\n");
    } else {
        push_section(&mut out, "  bloatware_list");
        for app in &cfg.ui_debloat.bloatware_list {
            out.push_str(&format!("    - {app}\n"));
        }
        out.push('\n');
    }

    push_section(&mut out, "developer");
    if cfg.developer.defender_dev_exclusions.is_empty() {
        out.push_str("  # defender_dev_exclusions: ['git.exe', 'cargo.exe', 'python.exe', 'uv.exe']\n");
    } else {
        push_section(&mut out, "  defender_dev_exclusions");
        for item in &cfg.developer.defender_dev_exclusions {
            out.push_str(&format!("    - {item}\n"));
        }
    }
    out.push_str(&format!("  enable_developer_mode: {}\n", ybool(cfg.developer.enable_developer_mode)));
    out.push_str(&format!("  enable_long_paths: {}\n", ybool(cfg.developer.enable_long_paths)));
    out.push_str(&format!("  configure_git_autocrlf: {}\n", ybool(cfg.developer.configure_git_autocrlf)));
    out.push_str(&format!("  enable_powershell_shortcuts: {}\n", ybool(cfg.developer.enable_powershell_shortcuts)));
    out.push_str(&format!("  enable_unix_commands: {}\n", ybool(cfg.developer.enable_unix_commands)));
    out.push_str(&format!("  enable_terminal_duplicate_tab: {}\n", ybool(cfg.developer.enable_terminal_duplicate_tab)));
    out.push_str(&format!("  show_cwd_in_tab_title: {}\n", ybool(cfg.developer.show_cwd_in_tab_title)));
    out.push_str(&format!("  require_ctrl_shift_copy_paste: {}\n", ybool(cfg.developer.require_ctrl_shift_copy_paste)));
    out.push_str(&format!("  exclude_dev_folders_from_search: {}\n\n", ybool(cfg.developer.exclude_dev_folders_from_search)));

    push_section(&mut out, "windows_update");
    out.push_str(&format!("  no_auto_restart_logged_on: {}\n", ybool(cfg.windows_update.no_auto_restart_logged_on)));
    out.push_str(&format!("  exclude_drivers: {}\n\n", ybool(cfg.windows_update.exclude_drivers)));

    push_section(&mut out, "network");
    if let Some(ref dns) = cfg.network.secure_dns_provider {
        out.push_str(&format!("  secure_dns_provider: '{dns}'\n"));
    } else {
        out.push_str("  # secure_dns_provider: 'cloudflare'\n");
    }
    out
}

pub fn human_description(category: &str, setting: &str) -> String {
    let entries: &[(&str, &str)] = &[
        ("privacy.disable_telemetry_policies", "Disable Windows telemetry policies"),
        ("privacy.disable_telemetry_system", "Disable Windows telemetry data collection"),
        ("privacy.advertising_id", "Disable advertising ID tracking"),
        ("privacy.tailored_experiences", "Disable tailored experiences with diagnostic data"),
        ("privacy.disable_search_box_suggestions", "Disable search box web suggestions"),
        ("privacy.bing_search_enabled", "Disable Bing search in Start Menu"),
        ("privacy.cortana_consent", "Disable Cortana search consent"),
        ("privacy.activity_feed", "Disable Windows activity feed tracking"),
        ("privacy.publish_user_activities", "Disable publishing user activity history"),
        ("privacy.upload_user_activities", "Disable uploading user activity history"),
        ("privacy.siuf_period", "Disable Windows customer feedback prompts"),
        ("privacy.feedback_notifications", "Disable feedback reminder notifications"),
        ("privacy.disable_suggested_actions", "Disable suggested actions clipboard tracking"),
        ("privacy.disable_diagtrack_service", "Disable Connected User Experiences (DiagTrack) service"),
        ("privacy.disable_telemetry_tasks", "Disable diagnostic and telemetry scheduled tasks"),
        ("explorer.show_file_extensions", "Show file extensions for known file types"),
        ("explorer.show_hidden_files", "Show hidden files, folders, and drives"),
        ("explorer.launch_to_this_pc", "Open File Explorer to This PC instead of Home"),
        ("explorer.show_full_path_in_title", "Display full directory path in Explorer title bar"),
        ("explorer.show_seconds_in_clock", "Show seconds in taskbar system clock"),
        ("explorer.add_open_with_code", "Add Open with Code to context menu"),
        ("explorer.add_open_in_terminal", "Add Open in Windows Terminal to context menu"),
        ("explorer.enable_taskbar_end_task", "Enable End Task option on taskbar app right-click"),
        ("explorer.disable_search_highlights", "Disable search highlights and doodles on taskbar"),
        ("explorer.disable_store_app_prompt", "Disable Search the Store dialog for unknown files"),
        ("explorer.lock_screen_overlay", "Disable fun facts and tips on lock screen"),
        ("explorer.lock_screen_sub", "Disable promotional content subscriptions on lock screen"),
        ("explorer.snap_assist", "Disable Snap Assist suggestions when snapping windows"),
        ("explorer.snap_assist_flyout", "Disable Snap Assist flyout suggestions"),
        ("explorer.snap_bar", "Disable Snap Bar popups when dragging windows"),
        ("explorer.mouse_sticky_corners", "Disable multi-monitor mouse cursor sticky corners"),
        ("performance.startup_delay", "Disable startup delay for desktop applications"),
        ("performance.edge_startup_boost", "Disable Microsoft Edge startup boost"),
        ("performance.edge_background_mode", "Disable Microsoft Edge background pre-launching"),
        ("performance.disable_fast_startup", "Disable Fast Startup hibernation state carryover"),
        ("performance.unlock_ultimate_performance", "Unlock Ultimate Performance power plan"),
        ("performance.enable_hardware_gpu_scheduling", "Enable Hardware Accelerated GPU Scheduling"),
        ("ui_debloat.dark_mode_apps", "Enable dark mode for applications"),
        ("ui_debloat.dark_mode_system", "Enable dark mode for Windows system"),
        ("ui_debloat.classic_context_menu", "Restore classic Windows 10 right-click context menu"),
        ("ui_debloat.left_align_taskbar", "Left-align taskbar buttons and Start menu"),
        ("ui_debloat.disable_aero_shake", "Disable Aero Shake minimizing background windows"),
        ("ui_debloat.hide_copilot", "Hide Copilot button from taskbar"),
        ("ui_debloat.hide_task_view", "Hide Task View button from taskbar"),
        ("ui_debloat.hide_widgets", "Hide Widgets button from taskbar"),
        ("ui_debloat.disable_widgets_hover", "Disable Widgets board opening on hover"),
        ("ui_debloat.disable_start_recommendations", "Disable recommended section in Start Menu"),
        ("ui_debloat.silence_suggestions_338388", "Disable suggestions in Settings"),
        ("ui_debloat.silence_suggestions_338389", "Disable suggestions in Windows Welcome Experience"),
        ("ui_debloat.silence_suggestions_353694", "Disable suggestions in Start Menu"),
        ("ui_debloat.silence_suggestions_353696", "Disable suggestions in Notification Center"),
        ("ui_debloat.soft_landing", "Disable Windows soft-landing tips"),
        ("ui_debloat.system_pane_suggestions", "Disable tips and suggestions in system panes"),
        ("ui_debloat.remove_app", "Uninstall pre-installed bloatware app"),
        ("ui_debloat.disable_sticky_keys_popup", "Disable Sticky Keys and accessibility shortcut popups"),
        ("developer.defender_dev_exclusions", "Exclude developer tools from Defender scanning"),
        ("developer.enable_developer_mode", "Enable Windows Developer Mode"),
        ("developer.enable_long_paths", "Enable Win32 long path support (>260 chars)"),
        ("developer.git_autocrlf", "Configure git core.autocrlf to true"),
        ("developer.powershell_shortcuts", "Configure developer aliases and PSReadLine shortcuts"),
        ("developer.enable_unix_commands", "Enable GNU/Linux commands in Terminal"),
        ("developer.terminal_duplicate_tab", "Configure duplicate tab in current working directory"),
        ("developer.show_cwd_in_tab_title", "Show current folder path in Terminal tab title"),
        ("developer.exclude_dev_folders_from_search", "Exclude dev folders from Windows Search index"),
        ("developer.terminal_ctrl_shift_copy_paste", "Require Ctrl+Shift+C/V for Terminal copy and paste"),
        ("windows_update.no_auto_restart_logged_on", "Prevent automatic reboot with logged-on users"),
        ("windows_update.exclude_drivers", "Exclude third-party drivers from Windows Update"),
        ("network.secure_dns_provider", "Set adapter DNS servers (plain DNS, DoH is not configured)"),
    ];
    let lookup = format!("{category}.{setting}");
    for (k, v) in entries {
        if *k == lookup {
            return (*v).to_string();
        }
    }
    setting.replace('_', " ")
}

/// Provide structured categories & human descriptions for the Astryx React 19 UI.
pub fn all_category_specs() -> Vec<CategorySpec> {
    let tweak = |k: &str, l: &str, d: &str, adm: bool, rev: bool| TweakSpec {
        key: k.to_string(),
        label: l.to_string(),
        description: d.to_string(),
        requires_admin: adm,
        reversible: rev,
    };
    vec![
        CategorySpec {
            id: "privacy".into(),
            label: "Privacy".into(),
            description: "Stop Windows telemetry, advertising tracking, and Start Menu web search.".into(),
            tweaks: vec![
                tweak("disable_telemetry", "Disable Telemetry", "Restricts diagnostic data collection to the minimum security level", true, true),
                tweak("disable_advertising_id", "Disable Advertising Id", "Disables advertising ID, tracking across apps, and tailored experiences", false, true),
                tweak("disable_bing_search", "Disable Bing Search", "Disables Bing/web search results inside Start Menu search", false, true),
                tweak("disable_activity_history", "Disable Activity History", "Stops collecting and uploading Timeline and activity history", true, true),
                tweak("disable_feedback_prompts", "Disable Feedback Prompts", "Disables feedback popups and notifications", true, true),
                tweak("disable_telemetry_tasks", "Disable Telemetry Tasks", "Disables six telemetry and customer experience scheduled tasks", true, true),
                tweak("disable_suggested_actions", "Disable Suggested Actions", "Disables Suggested Actions clipboard tracking", false, true),
                tweak("disable_diagtrack_service", "Disable Diagtrack Service", "Disables Connected User Experiences and Telemetry service", true, true),
            ],
        },
        CategorySpec {
            id: "explorer".into(),
            label: "Explorer".into(),
            description: "Show file extensions, paths, taskbar end task, and disable search ads.".into(),
            tweaks: vec![
                tweak("show_file_extensions", "Show File Extensions", "Show file extensions (.py, .exe, .json, .txt, etc.)", false, true),
                tweak("show_hidden_files", "Show Hidden Files", "Show hidden files, folders, and drives", false, true),
                tweak("launch_to_this_pc", "Launch To This PC", "Open File Explorer directly to This PC instead of Home", false, true),
                tweak("show_full_path_in_title", "Show Full Path In Title", "Displays the full file system path in Explorer title bars", false, true),
                tweak("show_seconds_in_clock", "Show Seconds In Clock", "Displays seconds in the taskbar system clock", false, true),
                tweak("add_open_with_code", "Add Open With Code", "Adds Open with Code to right-click context menu", false, true),
                tweak("add_open_in_terminal", "Add Open In Terminal", "Adds Open in Windows Terminal to right-click context menu", false, true),
                tweak("enable_taskbar_end_task", "Enable Taskbar End Task", "Windows 11 23H2+: Enables End Task on taskbar app right-click", false, true),
                tweak("disable_search_highlights", "Disable Search Highlights", "Disables web search highlights and doodles inside taskbar search", false, true),
                tweak("disable_store_app_prompt", "Disable Store App Prompt", "Prevents Search the Microsoft Store popup for unknown file types", true, true),
                tweak("disable_lock_screen_ads", "Disable Lock Screen Ads", "Disables lock screen rotating spotlights, ads, and tips", false, true),
                tweak("disable_snap_assist_popups", "Disable Snap Assist Popups", "Disables Snap Assist multi-window thumbnail suggestions", false, true),
                tweak("disable_mouse_sticky_corners", "Disable Mouse Sticky Corners", "Disables multi-monitor cursor sticky corners", false, true),
            ],
        },
        CategorySpec {
            id: "performance".into(),
            label: "Performance".into(),
            description: "Remove startup delays, Edge background pre-launch, and unlock Ultimate Performance.".into(),
            tweaks: vec![
                tweak("disable_startup_delay", "Disable Startup Delay", "Removes the built-in startup delay for desktop apps", false, true),
                tweak("disable_edge_background_tasks", "Disable Edge Background Tasks", "Stops Microsoft Edge from pre-launching and idling", true, true),
                tweak("disable_fast_startup", "Disable Fast Startup", "Disables Fast Startup hibernation carryover", true, true),
                tweak("unlock_ultimate_performance", "Unlock Ultimate Performance", "Adds the hidden Windows Ultimate Performance power scheme", false, true),
                tweak("enable_hardware_gpu_scheduling", "Enable Hardware GPU Scheduling", "Enables Hardware Accelerated GPU Scheduling", true, true),
            ],
        },
        CategorySpec {
            id: "ui_debloat".into(),
            label: "UI Cleanliness".into(),
            description: "Clean taskbar, restore classic context menu, and optionally remove promotional apps.".into(),
            tweaks: vec![
                tweak("enable_dark_mode", "Enable Dark Mode", "System-wide dark mode for Windows OS and apps", false, true),
                tweak("classic_context_menu", "Classic Context Menu", "Restores classic Windows 10 right-click context menu", false, true),
                tweak("left_align_taskbar", "Left Align Taskbar", "Reverts centered Windows 11 taskbar to left-aligned", false, true),
                tweak("disable_aero_shake", "Disable Aero Shake", "Prevents background windows minimizing when dragging a title bar", false, true),
                tweak("hide_taskbar_copilot_button", "Hide Taskbar Copilot Button", "Hides the Copilot button from the taskbar", false, true),
                tweak("hide_taskbar_task_view", "Hide Taskbar Task View", "Hides the Task View button from the taskbar", false, true),
                tweak("hide_taskbar_widgets", "Hide Taskbar Widgets", "Hides the Widgets button from the taskbar", false, true),
                tweak("disable_widgets_hover", "Disable Widgets Hover", "Disables Widgets board from opening on hover", false, true),
                tweak("disable_start_recommendations", "Disable Start Recommendations", "Disables Recommended section in Start Menu", false, true),
                tweak("silence_tips_and_suggestions", "Silence Tips And Suggestions", "Silences Windows tips, tricks, and promotional notifications", false, true),
                tweak("remove_bloatware_apps", "Remove Bloatware Apps", "Uninstalls checked bloatware apps for current user (Manual undo)", false, false),
                tweak("disable_sticky_keys_popup", "Disable Sticky Keys Popup", "Disables Sticky Keys, Toggle Keys, and Filter Keys popups", false, true),
            ],
        },
        CategorySpec {
            id: "developer".into(),
            label: "Developer & Terminal".into(),
            description: "Long paths, Git autocrlf, PowerShell shortcuts, GNU tools, and Terminal ergonomy.".into(),
            tweaks: vec![
                tweak("enable_developer_mode", "Enable Developer Mode", "Enables Windows Developer Mode sideloading", true, true),
                tweak("enable_long_paths", "Enable Long Paths", "Enables Win32 Long Path support (>260 chars)", true, true),
                tweak("configure_git_autocrlf", "Configure Git Autocrlf", "Configures git global core.autocrlf to true", false, true),
                tweak("enable_powershell_shortcuts", "Enable PowerShell Shortcuts", "Adds PowerShell aliases and PSReadLine history prediction", false, true),
                tweak("enable_unix_commands", "Enable Unix Commands", "Exposes GNU tools (rm, grep, nano, sed, awk) in Terminal", false, true),
                tweak("enable_terminal_duplicate_tab", "Enable Terminal Duplicate Tab", "Binds Ctrl+Shift+D in Terminal with OSC 9;9 CWD tracker", false, true),
                tweak("show_cwd_in_tab_title", "Show CWD In Tab Title", "Displays current folder path in Terminal tab titles", false, true),
                tweak("require_ctrl_shift_copy_paste", "Require Ctrl+Shift Copy/Paste", "Requires Ctrl+Shift+C and Ctrl+Shift+V in Terminal", false, true),
                tweak("exclude_dev_folders_from_search", "Exclude Dev Folders From Search", "Excludes node_modules, .venv, target, .cargo from Windows Search", true, true),
            ],
        },
        CategorySpec {
            id: "windows_update".into(),
            label: "Windows Update".into(),
            description: "Prevent surprise restarts and driver overwrites.".into(),
            tweaks: vec![
                tweak("no_auto_restart_logged_on", "No Auto Restart Logged On", "Prevents automatic reboot while a user is logged in", true, true),
                tweak("exclude_drivers", "Exclude Drivers", "Excludes third-party drivers from routine Windows Updates", true, true),
            ],
        },
        CategorySpec {
            id: "network".into(),
            label: "Network".into(),
            description: "Configure plain DNS providers across active physical adapters.".into(),
            tweaks: vec![],
        },
    ]
}

/// Format an editable `BTreeMap<String, serde_yaml::Value>` helper check if needed.
pub type SectionMap = BTreeMap<String, serde_yaml::Value>;
