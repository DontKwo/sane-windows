import type {
  ActionResponse,
  CleanupScanResponse,
  ConfigResponse,
  HealthInfo,
  PreviewResponse,
  SaneConfig,
  SnapshotEntry,
  ToolingResponse,
} from "./types";

interface TauriInternals {
  invoke: <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
}

function getTauriInvoke(): TauriInternals["invoke"] | null {
  const win = window as unknown as { __TAURI_INTERNALS__?: TauriInternals };
  return win.__TAURI_INTERNALS__?.invoke ?? null;
}

function getCsrfToken(): string {
  const meta = document.querySelector('meta[name="sw-token"]');
  return meta?.getAttribute("content") ?? "";
}

async function httpRequest<T>(path: string, method: "GET" | "POST", body?: unknown): Promise<T> {
  const headers: Record<string, string> = {};
  const token = getCsrfToken();
  if (token) {
    headers["X-SaneWindows-Token"] = token;
  }
  if (body !== undefined) {
    headers["Content-Type"] = "application/json";
  }
  const resp = await fetch(path, {
    method,
    cache: "no-store",
    headers,
    body: body !== undefined ? JSON.stringify(body) : undefined,
  });
  if (!resp.ok) {
    throw new Error(`Request to ${path} failed (${resp.status})`);
  }
  return (await resp.json()) as T;
}

async function callBackend<T>(tauriCmd: string, httpPath: string, method: "GET" | "POST", payload?: Record<string, unknown>): Promise<T> {
  const tauriInvoke = getTauriInvoke();
  if (tauriInvoke) {
    return tauriInvoke<T>(tauriCmd, payload);
  }
  return httpRequest<T>(httpPath, method, payload);
}

export const api = {
  health: (): Promise<HealthInfo> => callBackend("get_health", "/api/health", "GET"),
  setTheme: (theme: "light" | "dark"): Promise<ActionResponse> =>
    callBackend("set_theme", "/api/prefs", "POST", { theme }),
  getConfig: (profile?: string): Promise<ConfigResponse> =>
    callBackend("get_config", profile ? `/api/config?profile=${encodeURIComponent(profile)}` : "/api/config", "GET", profile ? { profile } : undefined),
  saveConfig: (config: SaneConfig): Promise<ActionResponse> =>
    callBackend("save_config", "/api/config", "POST", { config }),
  exportCurrentYaml: (): Promise<ActionResponse> =>
    callBackend("export_current_yaml", "/api/config/export", "POST", {}),
  exportPs1: (config: SaneConfig): Promise<ActionResponse> =>
    callBackend("export_ps1", "/api/config/export-ps1", "POST", { config }),
  listSnapshots: (): Promise<{ ok: boolean; snapshots: SnapshotEntry[] }> =>
    callBackend("list_snapshots", "/api/snapshots", "GET"),
  previewPlan: (config: SaneConfig): Promise<PreviewResponse> =>
    callBackend("preview_plan", "/api/setup/preview", "POST", { config }),
  applyPlan: (config: SaneConfig, createRestorePoint: boolean): Promise<ActionResponse> =>
    callBackend("apply_tweaks", "/api/setup/apply", "POST", { config, createRestorePoint }),
  revertSnapshot: (snapshot: string): Promise<ActionResponse> =>
    callBackend("revert_snapshot", "/api/setup/revert", "POST", { snapshot }),
  scanCleanup: (minAgeDays: number): Promise<CleanupScanResponse> =>
    callBackend("scan_cleanup", "/api/cleanup/scan", "POST", { minAgeDays }),
  runCleanup: (targetIds: string[], minAgeDays: number): Promise<ActionResponse> =>
    callBackend("clean_storage", "/api/cleanup/run", "POST", { targetIds, minAgeDays }),
  toolingStatus: (): Promise<ToolingResponse> =>
    callBackend("tooling_status", "/api/tooling/status", "POST", {}),
  toolingAction: (mode: "install" | "update", tool?: string): Promise<ToolingResponse> =>
    callBackend("tooling_action", "/api/tooling/action", "POST", { mode, tool: tool ?? "" }),
};
