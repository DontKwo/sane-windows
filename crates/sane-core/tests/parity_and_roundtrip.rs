//! Differential config parity, MockBackend round-trip, cleanup, and snapshot compatibility tests.

use std::path::PathBuf;

use sane_core::{
    AdapterDns, MockBackend, RegHive, RegValue, SaneConfig, SystemBackend, apply_plan,
    capture_snapshot, clean_targets, compare_snapshots, compute_plan, default_bloatware_list,
    export_current_config, export_ps1_script, load_config_yaml, load_snapshot,
    probe_all_tools, revert_snapshot, save_config_yaml, scan_cleanup_targets, validate_config,
};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root")
        .to_path_buf()
}

#[test]
fn shipped_yaml_configs_parse_and_validate_cleanly() {
    let root = repo_root();
    for rel in ["config.yaml", "profiles/developer.yaml"] {
        let raw = std::fs::read_to_string(root.join(rel)).expect("read shipped yaml");
        let cfg = load_config_yaml(&raw).expect("parse yaml");
        let warnings = validate_config(&raw, &cfg);
        assert!(warnings.is_empty(), "Unexpected warnings for {rel}: {warnings:?}");

        let serialized = save_config_yaml(&cfg, "");
        let reparsed = load_config_yaml(&serialized).expect("reparse saved yaml");
        assert_eq!(cfg.privacy, reparsed.privacy);
        assert_eq!(cfg.explorer, reparsed.explorer);
        assert_eq!(cfg.developer.enable_long_paths, reparsed.developer.enable_long_paths);
    }
}

#[test]
fn false_flags_leave_features_untouched_and_empty_config_plans_nothing() {
    let cfg = SaneConfig {
        privacy: Default::default(),
        explorer: Default::default(),
        performance: Default::default(),
        ui_debloat: Default::default(),
        developer: Default::default(),
        windows_update: Default::default(),
        network: Default::default(),
    };
    let mut mock = MockBackend::default();
    mock.admin = true;
    let plan = compute_plan(&cfg, &mock);
    assert!(plan.changes.is_empty(), "False-only config must plan zero changes");
    assert!(plan.skipped.is_empty());
}

#[test]
fn validation_flags_unknown_dns_and_unlisted_bloatware() {
    let mut cfg = SaneConfig::default();
    cfg.network.secure_dns_provider = Some("custom-bad".to_string());
    cfg.ui_debloat.bloatware_list = vec!["Some.RandomApp".to_string()];
    let warnings = validate_config("unknown_root_section: 1\n", &cfg);
    assert_eq!(warnings.len(), 3);
}

#[test]
fn default_config_uses_only_reversible_settings() {
    let raw = std::fs::read_to_string(repo_root().join("config.yaml")).expect("read config.yaml");
    let cfg = load_config_yaml(&raw).expect("parse config.yaml");
    let mut mock = MockBackend::default();
    mock.admin = true;
    let plan = compute_plan(&cfg, &mock);
    assert!(!plan.changes.is_empty());
    assert!(
        plan.changes.iter().all(|c| c.reversible),
        "Default config.yaml must contain zero manual-only changes"
    );
}

#[test]
fn full_apply_then_revert_roundtrip_restores_mock_state_including_tasks_defender_dns() {
    let dev_raw = std::fs::read_to_string(repo_root().join("profiles/developer.yaml")).expect("read developer.yaml");
    let mut cfg = load_config_yaml(&dev_raw).expect("parse developer.yaml");
    cfg.developer.defender_dev_exclusions = vec!["cargo.exe".into(), "uv.exe".into()];
    cfg.network.secure_dns_provider = Some("cloudflare".into());
    cfg.ui_debloat.remove_bloatware_apps = false;

    let mut mock = MockBackend::default();
    mock.admin = true;
    mock.build_number = 26100;
    let pf = mock.program_files_dir();
    let local = mock.local_app_data_dir();
    mock.commands.insert("git".into(), format!(r"{pf}\Git\cmd\git.exe"));
    mock.commands.insert("code".into(), format!(r"{local}\Programs\Microsoft VS Code\Code.exe"));
    mock.files.insert(format!(r"{pf}\Git\usr\bin\rm.exe"), String::new());
    mock.files.insert(format!(r"{pf}\Git\usr\bin\grep.exe"), String::new());
    mock.files.insert(
        format!(r"{local}\Packages\Microsoft.WindowsTerminal_8wekyb3d8bbwe\LocalState\settings.json"),
        r#"{"keybindings": [], "actions": []}"#.into(),
    );
    mock.seed_reg(
        RegHive::Hklm,
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection",
        "AllowTelemetry",
        RegValue::DWord(3),
    );
    mock.seed_reg(
        RegHive::Hkcu,
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        "HideFileExt",
        RegValue::DWord(1),
    );
    mock.seed_task(r"\Microsoft\Windows\Application Experience\", "ProgramDataUpdater", "Ready");
    mock.defender_procs = vec!["custom-keep.exe".to_string()];
    mock.adapters = vec![AdapterDns {
        alias: "Ethernet".into(),
        guid: "{1234}".into(),
        dhcp_v4: true,
        dhcp_v6: true,
        ipv4_servers: vec![],
        ipv6_servers: vec![],
    }];

    let before_snap = capture_snapshot(&mock, &cfg.developer.defender_dev_exclusions);
    let before_plan = compute_plan(&cfg, &mock);
    assert!(before_plan.changes.len() >= 35, "Expected >= 35 developer changes, got {}", before_plan.changes.len());

    let applied = apply_plan(&before_plan, &mut mock, true).expect("apply plan");
    assert_eq!(applied, before_plan.changes.len());

    // Scheduled tasks disabled, Defender exclusions added, DNS set to Cloudflare
    assert_eq!(
        mock.scheduled_task_state(r"\Microsoft\Windows\Application Experience\", "ProgramDataUpdater").as_deref(),
        Some("Disabled")
    );
    assert!(mock.defender_exclusions().iter().any(|p| p == "cargo.exe"));
    assert!(mock.adapter_dns_list()[0].ipv4_servers.contains(&"1.1.1.1".to_string()));

    let revert_res = revert_snapshot(&before_snap, &mut mock, true).expect("revert");
    assert!(revert_res.reverted > 0);
    assert_eq!(revert_res.skipped_admin, 0);

    // Scheduled task & Defender exclusions & DNS restored (open issue #4)
    assert_eq!(
        mock.scheduled_task_state(r"\Microsoft\Windows\Application Experience\", "ProgramDataUpdater").as_deref(),
        Some("Ready")
    );
    assert_eq!(mock.defender_exclusions(), vec!["custom-keep.exe".to_string()]);
    assert!(mock.adapter_dns_list()[0].dhcp_v4);

    let after_snap = capture_snapshot(&mock, &cfg.developer.defender_dev_exclusions);
    let snap_diffs = compare_snapshots(&before_snap, &after_snap);
    assert!(snap_diffs.is_empty(), "Registry diffs remained after revert: {snap_diffs:?}");
    let after_plan = compute_plan(&cfg, &mock);
    let before_reg: Vec<_> = before_plan.changes.iter().filter(|c| c.target.starts_with("HK")).map(|c| (&c.target, &c.current)).collect();
    let after_reg: Vec<_> = after_plan.changes.iter().filter(|c| c.target.starts_with("HK")).map(|c| (&c.target, &c.current)).collect();
    assert_eq!(before_reg, after_reg, "Registry changes after revert must match pre-apply state");
}

#[test]
fn non_admin_skips_hklm_tweaks_cleanly() {
    let raw = std::fs::read_to_string(repo_root().join("config.yaml")).expect("read config");
    let cfg = load_config_yaml(&raw).expect("parse config");
    let mut mock = MockBackend::default();
    mock.admin = false;
    let plan = compute_plan(&cfg, &mock);
    assert!(!plan.is_admin);
    assert!(!plan.skipped.is_empty());
    assert!(plan.changes.iter().all(|c| !c.target.starts_with("HKLM:")));
}

#[test]
fn saved_snapshot_file_deserializes_cleanly() {
    let snap_path = repo_root().join("snapshots/latest.json");
    if snap_path.is_file() {
        let snap = load_snapshot(&snap_path).expect("parse snapshot json");
        assert!(!snap.registry.is_empty());
    }
}

#[test]
fn cleanup_scanner_skips_running_browsers_and_classifies_risk() {
    let mut mock = MockBackend::default();
    mock.running_procs.insert("msedge".into());
    let local = mock.local_app_data_dir();
    let roaming = mock.roaming_app_data_dir();
    mock.dir_sizes.insert(format!(r"{local}\Microsoft\Edge\User Data\Default\Cache"), 50_000_000);
    mock.dir_sizes.insert(format!(r"{local}\pip\cache"), 120_000_000);
    mock.dir_sizes.insert(format!(r"{roaming}\Microsoft\Windows\PowerShell\PSReadLine\ConsoleHost_history.txt"), 4_096);
    mock.commands.insert("docker".into(), "docker.exe".into());

    let scan = scan_cleanup_targets(&mock, 0);
    assert!(!scan.items.iter().any(|i| i.id == "edge-cache"), "Running browser cache must be skipped");
    let pip = scan.items.iter().find(|i| i.id == "pip-cache").expect("pip-cache");
    assert!(pip.selected);
    let docker = scan.items.iter().find(|i| i.id == "docker-prune").expect("docker-prune");
    assert!(!docker.selected);

    let (reclaimed, names) = clean_targets(&mut mock, &["pip-cache".into()], 0).expect("clean pip");
    assert_eq!(reclaimed, 120_000_000);
    assert_eq!(names, vec!["pip Download Cache"]);
}

#[test]
fn tooling_probe_and_ps1_exporter_cover_all_targets() {
    let mut mock = MockBackend::default();
    let pf = mock.program_files_dir();
    mock.commands.insert("git".into(), format!(r"{pf}\Git\cmd\git.exe"));
    mock.files.insert(format!(r"{pf}\Git\usr\bin\grep.exe"), String::new());
    mock.files.insert(format!(r"{pf}\Git\usr\bin\nano.exe"), String::new());
    let tools = probe_all_tools(&mock);
    assert_eq!(tools.len(), 10);
    assert_eq!(tools.iter().find(|t| t.tool == "grep").unwrap().status, "Installed");

    let cfg = load_config_yaml(&std::fs::read_to_string(repo_root().join("config.yaml")).unwrap()).unwrap();
    let exported = export_current_config(&mock);
    assert_eq!(exported.ui_debloat.bloatware_list, default_bloatware_list());

    let ps1 = export_ps1_script(&cfg);
    assert!(ps1.contains("Set-SaneReg"));
    assert!(ps1.contains("HideFileExt"));
}
