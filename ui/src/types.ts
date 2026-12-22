export interface HealthInfo {
  ok: boolean;
  workspace: string;
  workspaceDisplay: string;
  version: string;
  isAdmin: boolean;
  theme: string;
}

export interface TweakSpec {
  key: string;
  label: string;
  description: string;
  requires_admin: boolean;
  reversible: boolean;
}

export interface CategorySpec {
  id: string;
  label: string;
  description: string;
  tweaks: TweakSpec[];
}

export interface SaneConfig {
  privacy: Record<string, boolean>;
  explorer: Record<string, boolean>;
  performance: Record<string, boolean>;
  ui_debloat: Record<string, boolean | string[]> & { bloatware_list: string[] };
  developer: Record<string, boolean | string[]> & { defender_dev_exclusions: string[] };
  windows_update: Record<string, boolean>;
  network: { secure_dns_provider: string | null };
}

export interface ConfigResponse {
  ok: boolean;
  config: SaneConfig;
  catalog: CategorySpec[];
}

export interface PlannedChange {
  category: string;
  setting: string;
  description: string;
  target: string;
  current: string;
  desired: string;
  reversible: boolean;
}

export interface SkippedChange {
  setting: string;
  reason: string;
}

export interface PlanResult {
  isAdmin: boolean;
  windowsBuild: number;
  changes: PlannedChange[];
  skipped: SkippedChange[];
}

export interface PreviewResponse {
  ok: boolean;
  output: string;
  plan?: PlanResult;
}

export interface CleanupItem {
  id: string;
  name: string;
  category: string;
  displayPath: string;
  sizeBytes: number;
  sizeLabel: string;
  effect: string;
  risk: "low" | "review";
  isCommand: boolean;
  selected: boolean;
}

export interface CleanupScanResponse {
  ok: boolean;
  totalBytes: number;
  totalSize: string;
  output: string;
  items: CleanupItem[];
}

export interface ToolStatus {
  tool: string;
  status: string;
  version: string;
  path: string;
}

export interface ToolingResponse {
  ok: boolean;
  output: string;
  tools: ToolStatus[];
}

export interface SnapshotEntry {
  name: string;
  path: string;
}

export interface ActionResponse {
  ok: boolean;
  output: string;
  yaml?: string;
  ps1?: string;
}
