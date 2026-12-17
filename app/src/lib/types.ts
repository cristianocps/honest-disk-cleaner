/** Tipos espelhando o modelo serde do hdc-core. */

export type Risk = "safe" | "review" | "caution";

export type CategoryKind =
  | "dev-artifacts"
  | "package-caches"
  | "system-caches"
  | "trash"
  | "large-files"
  | "old-files"
  | "duplicates"
  | "containers"
  | "wsl";

export interface Finding {
  path: string;
  category: CategoryKind;
  size_bytes: number;
  file_count: number;
  risk: Risk;
  reason: string;
  /** Id estável do tipo (regra/alvo que casou): "node-modules", "pnpm-store"… */
  kind?: string | null;
  duplicate_group?: number | null;
  last_accessed?: string | null;
  stale_days?: number | null;
}

export interface CategoryMeta {
  kind: CategoryKind;
  title: string;
  description: string;
}

export interface CategorySummary {
  category: CategoryMeta;
  total_bytes: number;
  item_count: number;
  file_count: number;
}

export interface Report {
  roots: string[];
  scanned_at: string;
  findings: Finding[];
  summaries: CategorySummary[];
  total_bytes: number;
}

export type ScanPhase = "preparing" | "walking" | "sizing" | "hashing" | "done";

export interface ProgressEvent {
  phase: ScanPhase;
  current_path?: string | null;
  dirs_visited: number;
  files_visited: number;
  findings: number;
}

export type CleanMode = "dry-run" | "trash" | "permanent";

export interface CleanOutcome {
  path: string;
  size_bytes: number;
  ok: boolean;
  error?: string | null;
  mode: CleanMode;
}

export interface CategoryInfo {
  id: CategoryKind;
  title: string;
  description: string;
  defaultEnabled: boolean;
  optIn: boolean;
}

// ---------------------------------------------------------------------------
// Config, agendamento, histórico, treemap
// ---------------------------------------------------------------------------

export type ScheduleMode = "notify" | "auto-safe";

export interface ScheduleConfig {
  enabled: boolean;
  mode: ScheduleMode;
  weekday: number;
  hour: number;
}

export interface AppConfig {
  schedule: ScheduleConfig;
  ignorePatterns: string[];
  largeFileMb: number;
  oldFileDays: number;
  staleProjectDays: number;
  categories: CategoryKind[];
  /** Idioma da interface; null/ausente = seguir o sistema. */
  locale?: string | null;
}

export interface ScheduleStatus {
  installed: boolean;
  plistPath?: string | null;
  binary?: string | null;
}

export interface CleanupRecord {
  timestamp: string;
  source: "manual" | "scheduled";
  mode: CleanMode;
  items: number;
  succeeded: number;
  bytesFreed: number;
}

export interface DiskMapNode {
  path: string;
  name: string;
  sizeBytes: number;
  isDir: boolean;
}
