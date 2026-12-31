import React, { useEffect, useState } from "react";
import * as stylex from "@stylexjs/stylex";
import {
  AppShell,
  ConfirmDialog,
  ErrorBanner,
  MaskRevealDialog,
  ThemeToggle,
  ToolbarWithDisclosure,
  useConfirmPulse,
} from "@dontkwo/astryx-ui";
import { api } from "./api";
import { CleanupView } from "./CleanupView";
import { appStyles, sx } from "./styles";
import { ToolingView } from "./ToolingView";
import { TweaksView } from "./TweaksView";
import type {
  CategorySpec,
  CleanupItem,
  HealthInfo,
  PlanResult,
  SaneConfig,
  SnapshotEntry,
  ToolStatus,
} from "./types";

type TabId = "tweaks" | "cleanup" | "tooling";

interface ConfirmState {
  title: string;
  message: string;
  details: string[];
  onConfirm: () => Promise<void>;
}

function detectInitialTheme(): "light" | "dark" {
  try {
    const saved = window.localStorage.getItem("sw-theme");
    if (saved === "light" || saved === "dark") {
      return saved;
    }
  } catch {
    return "dark";
  }
  return window.matchMedia?.("(prefers-color-scheme: light)").matches ? "light" : "dark";
}

export function App(): React.ReactElement {
  const [theme, setTheme] = useState<"light" | "dark">(detectInitialTheme);
  const [activeTab, setActiveTab] = useState<TabId>("tweaks");
  const [health, setHealth] = useState<HealthInfo | null>(null);
  const [config, setConfig] = useState<SaneConfig | null>(null);
  const [catalog, setCatalog] = useState<CategorySpec[]>([]);
  const [snapshots, setSnapshots] = useState<SnapshotEntry[]>([]);
  const [selectedSnapshot, setSelectedSnapshot] = useState("");
  const [snapshotOpen, setSnapshotOpen] = useState(false);
  const [createRestorePoint, setCreateRestorePoint] = useState(false);
  const [filterText, setFilterText] = useState("");
  const [plan, setPlan] = useState<PlanResult | null>(null);
  const [planOpen, setPlanOpen] = useState(false);
  const [cleanupItems, setCleanupItems] = useState<CleanupItem[]>([]);
  const [cleanupTotal, setCleanupTotal] = useState("0 B");
  const [minAgeDays, setMinAgeDays] = useState(0);
  const [tools, setTools] = useState<ToolStatus[]>([]);
  const [statusMsg, setStatusMsg] = useState("Ready. Preview changes before applying.");
  const [statusErr, setStatusErr] = useState(false);
  const [showBanner, setShowBanner] = useState(false);
  const [consoleLog, setConsoleLog] = useState("Waiting for command output.");
  const [busy, setBusy] = useState(false);
  const [confirmState, setConfirmState] = useState<ConfirmState | null>(null);
  const revertPulse = useConfirmPulse();
  const revertBtnSx = stylex.props(appStyles.dangerBtn);

  useEffect(() => {
    document.documentElement.setAttribute("data-theme", theme);
    try {
      window.localStorage.setItem("sw-theme", theme);
    } catch {
      // Storage blocked in sandboxed WebView
    }
  }, [theme]);

  useEffect(() => {
    void loadInitial();
  }, []);

  function reportStatus(msg: string, isError: boolean, popBanner: boolean = true): void {
    setStatusMsg(msg);
    setStatusErr(isError);
    setShowBanner(popBanner || isError);
  }

  async function loadInitial(): Promise<void> {
    setBusy(true);
    try {
      const [h, cfgResp, snapResp] = await Promise.all([api.health(), api.getConfig(), api.listSnapshots()]);
      setHealth(h);
      setConfig(cfgResp.config);
      setCatalog(cfgResp.catalog);
      setSnapshots(snapResp.snapshots);
      if (snapResp.snapshots.length > 0) {
        setSelectedSnapshot(snapResp.snapshots[0].name);
      }
      reportStatus(h.isAdmin ? "Ready (Administrator)." : "Ready (Standard User). Preview changes before applying.", false, false);
    } catch (err) {
      reportStatus(`Failed to load configuration: ${String(err)}`, true, true);
    } finally {
      setBusy(false);
    }
  }

  function handleTabKeyDown(e: React.KeyboardEvent<HTMLDivElement>): void {
    const order: TabId[] = ["tweaks", "cleanup", "tooling"];
    const idx = order.indexOf(activeTab);
    let next: TabId | null = null;
    if (e.key === "ArrowRight") next = order[(idx + 1) % order.length];
    if (e.key === "ArrowLeft") next = order[(idx + order.length - 1) % order.length];
    if (e.key === "Home") next = "tweaks";
    if (e.key === "End") next = "tooling";
    if (next) {
      e.preventDefault();
      activateTab(next);
    }
  }

  function activateTab(tab: TabId): void {
    setActiveTab(tab);
    if (tab === "tooling" && tools.length === 0) {
      void refreshTooling();
    }
  }

  async function toggleTheme(): Promise<void> {
    const next = theme === "dark" ? "light" : "dark";
    setTheme(next);
    try {
      await api.setTheme(next);
    } catch {
      // Non-fatal preference save error
    }
  }

  async function handlePreview(): Promise<void> {
    if (!config) return;
    setBusy(true);
    try {
      await api.saveConfig(config);
      const resp = await api.previewPlan(config);
      setConsoleLog(resp.output || "Preview finished.");
      if (!resp.ok || !resp.plan) {
        reportStatus(`Preview failed: ${resp.output}`, true);
        setPlanOpen(false);
        return;
      }
      setPlan(resp.plan);
      setPlanOpen(true);
      reportStatus(`${resp.plan.changes.length} change(s) planned.`, false);
    } catch (err) {
      reportStatus(`Preview failed: ${String(err)}`, true);
    } finally {
      setBusy(false);
    }
  }

  async function handleApplyRequest(): Promise<void> {
    if (!config) return;
    setBusy(true);
    try {
      await api.saveConfig(config);
      const resp = await api.previewPlan(config);
      setConsoleLog(resp.output || "");
      if (!resp.ok || !resp.plan) {
        reportStatus(`Preview failed: ${resp.output}`, true);
        return;
      }
      if (resp.plan.changes.length === 0) {
        setPlan(resp.plan);
        setPlanOpen(true);
        reportStatus("Nothing to apply. Machine matches config.yaml.", false);
        return;
      }
      const manualCount = resp.plan.changes.filter((c) => !c.reversible).length;
      const msg =
        manualCount > 0
          ? `Apply ${resp.plan.changes.length} change(s)? (${manualCount} change(s) marked Manual require manual reinstall to undo.)`
          : `Apply ${resp.plan.changes.length} change(s)? A safety snapshot is saved automatically.`;
      setConfirmState({
        title: "Confirm Snapshot & Apply",
        message: msg,
        details: resp.plan.changes.map((c) => `${c.category}: ${c.description}`),
        onConfirm: async () => {
          setConfirmState(null);
          setBusy(true);
          try {
            const res = await api.applyPlan(config, createRestorePoint);
            setConsoleLog(res.output);
            reportStatus(res.ok ? "Changes applied cleanly." : `Apply failed: ${res.output}`, !res.ok);
            const snapResp = await api.listSnapshots();
            setSnapshots(snapResp.snapshots);
            if (snapResp.snapshots.length > 0) setSelectedSnapshot(snapResp.snapshots[0].name);
          } finally {
            setBusy(false);
          }
        },
      });
    } catch (err) {
      reportStatus(`Apply failed: ${String(err)}`, true);
    } finally {
      setBusy(false);
    }
  }

  async function handleSaveConfig(): Promise<void> {
    if (!config) return;
    setBusy(true);
    try {
      const res = await api.saveConfig(config);
      setConsoleLog(res.output);
      reportStatus("Saved configuration to config.yaml.", false);
    } catch (err) {
      reportStatus(`Save failed: ${String(err)}`, true);
    } finally {
      setBusy(false);
    }
  }

  async function handleLoadProfile(profileName: string): Promise<void> {
    setBusy(true);
    try {
      const resp = await api.getConfig(profileName);
      setConfig(resp.config);
      reportStatus(`Loaded ${profileName} profile cleanly.`, false);
    } catch (err) {
      reportStatus(`Failed to load profile: ${String(err)}`, true);
    } finally {
      setBusy(false);
    }
  }

  async function handleExportYaml(): Promise<void> {
    setBusy(true);
    try {
      const res = await api.exportCurrentYaml();
      setConsoleLog(res.yaml || res.output);
      reportStatus("Exported current configuration to YAML.", false);
    } catch (err) {
      reportStatus(`Export failed: ${String(err)}`, true);
    } finally {
      setBusy(false);
    }
  }

  async function handleExportPs1(): Promise<void> {
    if (!config) return;
    setBusy(true);
    try {
      const res = await api.exportPs1(config);
      setConsoleLog(res.ps1 || res.output);
      reportStatus("Generated standalone PowerShell script preview in Execution Log.", false);
    } catch (err) {
      reportStatus(`PowerShell export failed: ${String(err)}`, true);
    } finally {
      setBusy(false);
    }
  }

  function handleRevertRequest(): void {
    const snap = selectedSnapshot || snapshots[0]?.name || "";
    if (!snap) {
      reportStatus("No snapshot selected or available to revert.", true);
      return;
    }
    setConfirmState({
      title: "Revert Snapshot",
      message: `Restore machine state from snapshot '${snap}'?`,
      details: ["Restores registry keys, context menus, telemetry tasks, Defender exclusions, and DNS."],
      onConfirm: async () => {
        setConfirmState(null);
        setBusy(true);
        try {
          const res = await api.revertSnapshot(snap);
          setConsoleLog(res.output);
          reportStatus(res.ok ? "Reverted snapshot cleanly." : `Revert failed: ${res.output}`, !res.ok);
          setSnapshotOpen(false);
        } finally {
          setBusy(false);
        }
      },
    });
  }

  async function handleScanCleanup(): Promise<void> {
    setBusy(true);
    try {
      const res = await api.scanCleanup(minAgeDays);
      setCleanupItems(res.items);
      setCleanupTotal(res.totalSize);
      setConsoleLog(res.output);
      reportStatus(res.output, false);
    } catch (err) {
      reportStatus(`Cleanup scan failed: ${String(err)}`, true);
    } finally {
      setBusy(false);
    }
  }

  function handleCleanRequest(): void {
    const selected = cleanupItems.filter((i) => i.selected);
    if (selected.length === 0) return;
    setConfirmState({
      title: "Confirm Permanent Cleanup",
      message: `Permanently clean ${selected.length} target(s)?`,
      details: selected.map((s) => `${s.name} (${s.sizeLabel})`),
      onConfirm: async () => {
        setConfirmState(null);
        setBusy(true);
        try {
          const res = await api.runCleanup(
            selected.map((s) => s.id),
            minAgeDays,
          );
          setConsoleLog(res.output);
          setCleanupItems([]);
          setCleanupTotal("0 B");
          reportStatus(res.ok ? `Cleanup finished: ${res.output}` : `Cleanup failed: ${res.output}`, !res.ok);
        } finally {
          setBusy(false);
        }
      },
    });
  }

  async function refreshTooling(): Promise<void> {
    setBusy(true);
    try {
      const res = await api.toolingStatus();
      setTools(res.tools);
      setConsoleLog(res.output || `Probed ${res.tools.length} CLI tools.`);
      reportStatus(`Probed ${res.tools.length} CLI tools.`, false, false);
    } catch (err) {
      reportStatus(`Tooling probe failed: ${String(err)}`, true);
    } finally {
      setBusy(false);
    }
  }

  function requestToolAction(mode: "install" | "update", tool?: string): void {
    const label = tool ? tool : mode === "install" ? "missing tools" : "installed tools";
    setConfirmState({
      title: `${mode === "install" ? "Install" : "Update"} Developer Tools`,
      message: `Run ${mode} for ${label} via system package manager?`,
      details: ["Uses winget, scoop, or choco cleanly without elevated popups when not needed."],
      onConfirm: async () => {
        setConfirmState(null);
        setBusy(true);
        try {
          const res = await api.toolingAction(mode, tool);
          setTools(res.tools);
          setConsoleLog(res.output);
          reportStatus(res.ok ? "Tooling operation completed." : `Tooling operation failed: ${res.output}`, !res.ok);
        } finally {
          setBusy(false);
        }
      },
    });
  }

  const updateSetting = (catId: string, key: string, value: boolean): void => {
    setConfig((prev) => {
      if (!prev) return prev;
      const section = prev[catId as keyof SaneConfig];
      return { ...prev, [catId]: { ...(section as object), [key]: value } };
    });
  };

  return (
    <AppShell
      markText="SW"
      title="Sane Windows"
      headerActions={
        <ToolbarWithDisclosure
          primaryActions={[
            <ThemeToggle key="theme" theme={theme} onToggle={() => void toggleTheme()} testId="headerThemeBtn" />,
          ]}
          secondaryActions={
            <div {...stylex.props(appStyles.actionRow)}>
              <button type="button" data-testid="more.load_developer" onClick={() => void handleLoadProfile("developer")} {...stylex.props(appStyles.secondaryBtn)}>
                Load Developer Profile
              </button>
              <button type="button" data-testid="more.export_yaml" onClick={() => void handleExportYaml()} {...stylex.props(appStyles.secondaryBtn)}>
                Export config.yaml
              </button>
              <button type="button" data-testid="more.export_ps1" onClick={() => void handleExportPs1()} {...stylex.props(appStyles.secondaryBtn)}>
                Export PowerShell Script
              </button>
              <button type="button" data-testid="more.snapshots" onClick={() => setSnapshotOpen(true)} {...stylex.props(appStyles.secondaryBtn)}>
                Snapshots &amp; Rollback
              </button>
            </div>
          }
        />
      }
    >
      <div role="tablist" aria-label="Primary workspaces" onKeyDown={handleTabKeyDown} {...stylex.props(appStyles.tabBar)}>
        <button
          type="button"
          role="tab"
          data-testid="tabs.tweaks"
          aria-selected={activeTab === "tweaks"}
          onClick={() => activateTab("tweaks")}
          {...stylex.props(appStyles.tabBtn, activeTab === "tweaks" && appStyles.tabBtnActive)}
        >
          Tweaks
        </button>
        <button
          type="button"
          role="tab"
          data-testid="tabs.cleanup"
          aria-selected={activeTab === "cleanup"}
          onClick={() => activateTab("cleanup")}
          {...stylex.props(appStyles.tabBtn, activeTab === "cleanup" && appStyles.tabBtnActive)}
        >
          Cleanup
        </button>
        <button
          type="button"
          role="tab"
          data-testid="tabs.tooling"
          aria-selected={activeTab === "tooling"}
          onClick={() => activateTab("tooling")}
          {...stylex.props(appStyles.tabBtn, activeTab === "tooling" && appStyles.tabBtnActive)}
        >
          Tooling
        </button>
      </div>

      {showBanner && <ErrorBanner id="statusBanner" message={statusMsg} isError={statusErr} />}

      {activeTab === "tweaks" && config && (
        <TweaksView
          config={config}
          catalog={catalog}
          filterText={filterText}
          onFilterChange={setFilterText}
          onToggleSetting={updateSetting}
          onUpdateBloatware={(next) =>
            setConfig((p) => (p ? { ...p, ui_debloat: { ...p.ui_debloat, bloatware_list: next } } : p))
          }
          onUpdateDefender={(next) =>
            setConfig((p) => (p ? { ...p, developer: { ...p.developer, defender_dev_exclusions: next } } : p))
          }
          onUpdateDns={(prov) =>
            setConfig((p) => (p ? { ...p, network: { ...p.network, secure_dns_provider: prov } } : p))
          }
          onPreview={() => void handlePreview()}
          onApply={() => void handleApplyRequest()}
          onSaveConfig={() => void handleSaveConfig()}
          busy={busy}
          plan={plan}
          planOpen={planOpen}
          onClosePlan={() => setPlanOpen(false)}
        />
      )}

      {activeTab === "cleanup" && (
        <CleanupView
          items={cleanupItems}
          totalSize={cleanupTotal}
          minAgeDays={minAgeDays}
          onMinAgeChange={setMinAgeDays}
          onScan={() => void handleScanCleanup()}
          onClean={handleCleanRequest}
          onToggleItem={(id, checked) =>
            setCleanupItems((prev) => prev.map((it) => (it.id === id ? { ...it, selected: checked } : it)))
          }
          onToggleAll={(checked) => setCleanupItems((prev) => prev.map((it) => ({ ...it, selected: checked })))}
          busy={busy}
        />
      )}

      {activeTab === "tooling" && (
        <ToolingView
          tools={tools}
          busy={busy}
          onRefresh={() => void refreshTooling()}
          onInstallAll={() => requestToolAction("install")}
          onUpdateAll={() => requestToolAction("update")}
          onRunSingle={(t, m) => requestToolAction(m, t)}
        />
      )}

      <details>
        <summary data-testid="log.toggle">Execution Log</summary>
        <pre id="outputConsole" {...sx("ui-rubber-scroll", appStyles.consoleBox)}>{consoleLog}</pre>
      </details>

      <footer data-testid="footer.info" {...stylex.props(appStyles.footer)}>
        <span>Sane Windows {health?.version ?? "0.2.0"} · {statusMsg}</span>
        <span>Workspace: {health?.workspaceDisplay ?? "."}</span>
      </footer>

      <MaskRevealDialog open={snapshotOpen} title="Snapshots & Rollback" onClose={() => setSnapshotOpen(false)}>
        <label {...stylex.props(appStyles.settingLabel)}>
          <input
            type="checkbox"
            data-testid="snapshot.restore_point"
            checked={createRestorePoint}
            onChange={(e) => setCreateRestorePoint(e.target.checked)}
            {...stylex.props(appStyles.checkbox)}
          />
          <span>Create Windows System Restore Point before Snapshot &amp; Apply</span>
        </label>
        <div {...stylex.props(appStyles.actionRow)}>
          <select
            aria-label="Rollback Snapshot"
            data-testid="snapshot.select"
            value={selectedSnapshot}
            onChange={(e) => setSelectedSnapshot(e.target.value)}
            {...stylex.props(appStyles.secondaryBtn)}
          >
            {snapshots.length === 0 && <option value="">No snapshots saved yet</option>}
            {snapshots.map((s) => (
              <option key={s.name} value={s.name}>{s.name}</option>
            ))}
          </select>
          <button
            type="button"
            data-testid="tweaks.revert_btn"
            data-pulse={revertPulse.pulseProps["data-pulse"]}
            style={revertBtnSx.style}
            className={[revertBtnSx.className, revertPulse.pulseProps.className].filter(Boolean).join(" ")}
            onClick={() => {
              revertPulse.triggerPulse();
              handleRevertRequest();
            }}
          >
            Revert Snapshot
          </button>
          <button
            type="button"
            data-testid="snapshot.close_btn"
            onClick={() => setSnapshotOpen(false)}
            {...stylex.props(appStyles.secondaryBtn)}
          >
            Close
          </button>
        </div>
      </MaskRevealDialog>

      <ConfirmDialog
        open={confirmState !== null}
        title={confirmState?.title ?? "Confirm Action"}
        message={
          confirmState
            ? [confirmState.message, ...confirmState.details.slice(0, 6)].join(" | ")
            : ""
        }
        confirmLabel="Confirm & Proceed"
        onCancel={() => setConfirmState(null)}
        onConfirm={() => {
          if (confirmState) void confirmState.onConfirm();
        }}
      />
    </AppShell>
  );
}
