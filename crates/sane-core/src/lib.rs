//! Native Rust engine for Sane Windows configuration, rollback snapshots, cleanup, and diagnostics.

pub mod backend;
pub mod catalog;
pub mod cleanup;
pub mod error;
#[cfg(windows)]
pub mod live_windows;
pub mod planner;
pub mod ps1_export;
pub mod snapshot;
pub mod tooling;

pub use backend::{
    AdapterDns, MockBackend, RegHive, RegValue, SystemBackend, TaskState,
};
pub use catalog::{
    BloatwareItem, CategorySpec, SaneConfig, TweakSpec, ValidationError,
    default_bloatware_list, load_config_yaml, save_config_yaml, validate_config,
};
pub use cleanup::{CleanupItem, CleanupRisk, CleanupScanResult, clean_targets, format_byte_size, scan_cleanup_targets};
pub use error::SaneError;
#[cfg(windows)]
pub use live_windows::LiveWindowsBackend;
pub use planner::{PlanResult, PlannedChange, SkippedChange, compute_plan, export_current_config};
pub use ps1_export::export_ps1_script;
pub use snapshot::{
    SnapshotCompareEntry, SnapshotFile, SystemSnapshot, apply_plan, capture_snapshot,
    compare_snapshots, list_snapshots, load_snapshot, revert_snapshot, save_snapshot,
};
pub use tooling::{ToolStatus, probe_all_tools, run_tool_action};
