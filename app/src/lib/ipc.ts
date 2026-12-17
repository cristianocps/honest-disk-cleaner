/**
 * Wrapper dos comandos Tauri. Quando roda no browser (sem Tauri),
 * usa dados mock para desenvolvimento da UI.
 */

import type {
  AppConfig,
  CategoryInfo,
  CleanMode,
  CleanOutcome,
  CleanupRecord,
  DiskMapNode,
  Finding,
  ProgressEvent,
  Report,
  ScheduleStatus,
} from "./types";

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

export const isTauri = typeof window !== "undefined" && !!window.__TAURI_INTERNALS__;

type Unlisten = () => void;

async function tauriApi() {
  const [{ invoke }, { listen }] = await Promise.all([
    import("@tauri-apps/api/core"),
    import("@tauri-apps/api/event"),
  ]);
  return { invoke, listen };
}

export async function getCategories(): Promise<CategoryInfo[]> {
  if (isTauri) {
    const { invoke } = await tauriApi();
    return invoke<CategoryInfo[]>("get_categories");
  }
  return mockCategories;
}

export async function getDefaultRoots(): Promise<string[]> {
  if (isTauri) {
    const { invoke } = await tauriApi();
    return invoke<string[]>("get_default_roots");
  }
  return ["/Users/voce"];
}

export interface ScanRequest {
  roots: string[];
  categories: string[];
  excludePaths: string[];
  largeFileThresholdBytes?: number;
  oldFileDays?: number;
  duplicateMinBytes?: number;
}

export async function startScan(request: ScanRequest): Promise<Report> {
  if (isTauri) {
    const { invoke } = await tauriApi();
    return invoke<Report>("start_scan", { request });
  }
  return mockScan(request);
}

export async function cancelScan(): Promise<void> {
  if (isTauri) {
    const { invoke } = await tauriApi();
    return invoke("cancel_scan");
  }
  mockCancelled = true;
}

export async function cleanSelected(
  findings: Finding[],
  mode: CleanMode,
): Promise<CleanOutcome[]> {
  if (isTauri) {
    const { invoke } = await tauriApi();
    return invoke<CleanOutcome[]>("clean_selected", { findings, mode });
  }
  // Simula limpeza item a item, emitindo progresso como o backend faz.
  const outcomes: CleanOutcome[] = [];
  for (const f of findings) {
    await new Promise((r) => setTimeout(r, 420));
    const failed = mode === "permanent" && f.risk === "caution";
    const outcome: CleanOutcome = {
      path: f.path,
      size_bytes: f.size_bytes,
      ok: !failed,
      error: failed ? "simulação: bloqueado" : null,
      mode,
    };
    outcomes.push(outcome);
    mockCleanProgressCallback?.(outcome);
  }
  return outcomes;
}

export async function onCleanProgress(
  callback: (outcome: CleanOutcome) => void,
): Promise<Unlisten> {
  if (isTauri) {
    const { listen } = await tauriApi();
    return listen<CleanOutcome>("clean-progress", (e) => callback(e.payload));
  }
  mockCleanProgressCallback = callback;
  return () => {
    mockCleanProgressCallback = null;
  };
}

export async function onScanProgress(
  callback: (event: ProgressEvent) => void,
): Promise<Unlisten> {
  if (isTauri) {
    const { listen } = await tauriApi();
    return listen<ProgressEvent>("scan-progress", (e) => callback(e.payload));
  }
  mockProgressCallback = callback;
  return () => {
    mockProgressCallback = null;
  };
}

// ---------------------------------------------------------------------------
// Config, agendamento, histórico, ignorados, aprovação pendente, treemap
// ---------------------------------------------------------------------------

export async function getConfig(): Promise<AppConfig> {
  if (isTauri) {
    const { invoke } = await tauriApi();
    return invoke<AppConfig>("get_config");
  }
  return mockConfig;
}

export async function saveConfig(config: AppConfig): Promise<void> {
  if (isTauri) {
    const { invoke } = await tauriApi();
    return invoke("save_config", { config });
  }
  Object.assign(mockConfig, config);
}

export async function installSchedule(config: AppConfig): Promise<ScheduleStatus> {
  if (isTauri) {
    const { invoke } = await tauriApi();
    return invoke<ScheduleStatus>("install_schedule", { config });
  }
  Object.assign(mockConfig, config);
  mockScheduleStatus.installed = true;
  return { ...mockScheduleStatus };
}

export async function uninstallSchedule(): Promise<ScheduleStatus> {
  if (isTauri) {
    const { invoke } = await tauriApi();
    return invoke<ScheduleStatus>("uninstall_schedule");
  }
  mockScheduleStatus.installed = false;
  return { ...mockScheduleStatus };
}

export async function getScheduleStatus(): Promise<ScheduleStatus> {
  if (isTauri) {
    const { invoke } = await tauriApi();
    return invoke<ScheduleStatus>("get_schedule_status");
  }
  return { ...mockScheduleStatus };
}

export async function getHistory(): Promise<CleanupRecord[]> {
  if (isTauri) {
    const { invoke } = await tauriApi();
    return invoke<CleanupRecord[]>("get_history");
  }
  return mockHistory;
}

export async function addIgnorePattern(pattern: string): Promise<string[]> {
  if (isTauri) {
    const { invoke } = await tauriApi();
    return invoke<string[]>("add_ignore_pattern", { pattern });
  }
  if (!mockConfig.ignorePatterns.includes(pattern)) {
    mockConfig.ignorePatterns.push(pattern);
  }
  return [...mockConfig.ignorePatterns];
}

export async function removeIgnorePattern(pattern: string): Promise<string[]> {
  if (isTauri) {
    const { invoke } = await tauriApi();
    return invoke<string[]>("remove_ignore_pattern", { pattern });
  }
  mockConfig.ignorePatterns = mockConfig.ignorePatterns.filter((p) => p !== pattern);
  return [...mockConfig.ignorePatterns];
}

export async function getPendingReport(): Promise<Report | null> {
  if (isTauri) {
    const { invoke } = await tauriApi();
    return invoke<Report | null>("get_pending_report");
  }
  return null;
}

export async function clearPendingReport(): Promise<void> {
  if (isTauri) {
    const { invoke } = await tauriApi();
    return invoke("clear_pending_report");
  }
}

// ---------------------------------------------------------------------------
// Mac App Store (build --features mas): sandbox + security-scoped bookmarks
// ---------------------------------------------------------------------------

export async function isMasBuild(): Promise<boolean> {
  if (isTauri) {
    const { invoke } = await tauriApi();
    return invoke<boolean>("is_mas_build");
  }
  return false;
}

/** Persiste o bookmark de uma pasta concedida via NSOpenPanel. */
export async function grantScanRoot(path: string): Promise<void> {
  if (isTauri) {
    const { invoke } = await tauriApi();
    return invoke("grant_scan_root", { path });
  }
}

/** Restaura o acesso às pastas concedidas em sessões anteriores. */
export async function restoreScanRoots(): Promise<string[]> {
  if (isTauri) {
    const { invoke } = await tauriApi();
    return invoke<string[]>("restore_scan_roots");
  }
  return [];
}

export async function getDiskMap(dir: string, top = 18): Promise<DiskMapNode[]> {
  if (isTauri) {
    const { invoke } = await tauriApi();
    return invoke<DiskMapNode[]>("get_disk_map", { dir, top });
  }
  await new Promise((r) => setTimeout(r, 500));
  return mockDiskMap(dir);
}

// ---------------------------------------------------------------------------
// Mocks para desenvolvimento no browser
// ---------------------------------------------------------------------------

const mockCategories: CategoryInfo[] = [
  {
    id: "dev-artifacts",
    title: "Artefatos de desenvolvimento",
    description: "node_modules, target, venv, dist e outros diretórios regeneráveis.",
    defaultEnabled: true,
    optIn: false,
  },
  {
    id: "package-caches",
    title: "Caches de gerenciadores de pacotes",
    description: "npm, pnpm, yarn, pip, cargo, go, maven e afins.",
    defaultEnabled: true,
    optIn: false,
  },
  {
    id: "system-caches",
    title: "Caches do sistema",
    description: "Caches de aplicativos e do sistema operacional.",
    defaultEnabled: true,
    optIn: false,
  },
  {
    id: "trash",
    title: "Lixeira",
    description: "Itens na lixeira do sistema.",
    defaultEnabled: true,
    optIn: false,
  },
  {
    id: "large-files",
    title: "Arquivos grandes",
    description: "Arquivos acima do limite de tamanho configurado.",
    defaultEnabled: false,
    optIn: true,
  },
  {
    id: "old-files",
    title: "Arquivos antigos",
    description: "Sem acesso há mais tempo que o limite configurado.",
    defaultEnabled: false,
    optIn: true,
  },
  {
    id: "duplicates",
    title: "Duplicatas",
    description: "Arquivos com conteúdo idêntico (hash blake3).",
    defaultEnabled: false,
    optIn: true,
  },
  {
    id: "containers",
    title: "Containers (Docker/Podman)",
    description: "Cache de build, imagens sem uso e containers parados.",
    defaultEnabled: true,
    optIn: false,
  },
  {
    id: "wsl",
    title: "Caches do WSL",
    description: "Caches de usuário e do apt dentro das distros WSL2.",
    defaultEnabled: true,
    optIn: false,
  },
];

let mockCancelled = false;
let mockProgressCallback: ((e: ProgressEvent) => void) | null = null;
let mockCleanProgressCallback: ((o: CleanOutcome) => void) | null = null;

const mockConfig: AppConfig = {
  schedule: { enabled: false, mode: "notify", weekday: 0, hour: 9 },
  ignorePatterns: [],
  largeFileMb: 500,
  oldFileDays: 365,
  staleProjectDays: 90,
  categories: ["dev-artifacts", "package-caches", "system-caches", "trash", "containers", "wsl"],
};

const mockScheduleStatus: ScheduleStatus = { installed: false, plistPath: null, binary: null };

const mockHistory: CleanupRecord[] = [
  { timestamp: "2026-11-02T14:30:00Z", source: "manual", mode: "trash", items: 42, succeeded: 42, bytesFreed: 8_400_000_000 },
  { timestamp: "2026-11-16T09:05:00Z", source: "scheduled", mode: "trash", items: 18, succeeded: 18, bytesFreed: 3_100_000_000 },
  { timestamp: "2026-11-30T09:05:00Z", source: "scheduled", mode: "trash", items: 25, succeeded: 24, bytesFreed: 5_700_000_000 },
];

function mockDiskMap(dir: string): DiskMapNode[] {
  const entries: [string, number][] = [
    ["projetos", 48_200_000_000],
    ["Library", 31_500_000_000],
    ["Fotos", 18_900_000_000],
    ["Downloads", 9_400_000_000],
    ["Documentos", 6_100_000_000],
    ["Música", 4_300_000_000],
    ["Filmes", 3_800_000_000],
    [".npm", 2_100_000_000],
    [".cargo", 5_600_000_000],
    [".Trash", 912_000_000],
  ];
  return [
    ...entries.map(([name, sizeBytes]) => ({
      path: `${dir}/${name}`,
      name,
      sizeBytes,
      isDir: true,
    })),
    { path: `${dir}/[arquivos]`, name: "[arquivos]", sizeBytes: 1_900_000_000, isDir: false },
  ].sort((a, b) => b.sizeBytes - a.sizeBytes);
}

async function mockScan(_request: ScanRequest): Promise<Report> {
  mockCancelled = false;
  const phases: ProgressEvent["phase"][] = ["preparing", "walking", "sizing", "done"];
  for (let i = 0; i < 40; i++) {
    if (mockCancelled) throw new Error("scan cancelado");
    await new Promise((r) => setTimeout(r, 60));
    mockProgressCallback?.({
      phase: phases[Math.min(Math.floor(i / 12), 3)],
      current_path: `/Users/voce/projetos/app-${i}/src`,
      dirs_visited: i * 137,
      files_visited: i * 981,
      findings: Math.floor(i / 4),
    });
  }
  const findings: Finding[] = [
    { path: "/Users/voce/projetos/loja/node_modules", category: "dev-artifacts", size_bytes: 1_284_000_000, file_count: 48213, risk: "safe", reason: "dependências Node.js (reinstaláveis)", kind: "node-modules" },
    { path: "/Users/voce/projetos/api-rust/target", category: "dev-artifacts", size_bytes: 3_912_000_000, file_count: 15230, risk: "safe", reason: "artefatos de build Rust", kind: "rust-target" },
    { path: "/Users/voce/projetos/etl/.venv", category: "dev-artifacts", size_bytes: 486_000_000, file_count: 5122, risk: "safe", reason: "ambiente virtual Python", kind: "python-venv" },
    { path: "/Users/voce/.npm", category: "package-caches", size_bytes: 2_104_000_000, file_count: 81234, risk: "safe", reason: "cache do npm", kind: "npm-cache" },
    { path: "/Users/voce/.cargo/registry", category: "package-caches", size_bytes: 5_602_000_000, file_count: 120982, risk: "safe", reason: "registry cache do Cargo", kind: "cargo-registry" },
    { path: "/Users/voce/Library/Caches", category: "system-caches", size_bytes: 7_301_000_000, file_count: 64201, risk: "review", reason: "caches de aplicativos", kind: "app-caches" },
    { path: "/Users/voce/.Trash", category: "trash", size_bytes: 912_000_000, file_count: 412, risk: "safe", reason: "lixeira do sistema", kind: "trash" },
    { path: "/Users/voce/Downloads/video-raw.mov", category: "large-files", size_bytes: 4_812_000_000, file_count: 1, risk: "review", reason: "arquivo com 4.5 GiB", kind: "large-file", last_accessed: "2025-08-14T10:00:00Z" },
    { path: "/Users/voce/Downloads/backup-antigo.zip", category: "old-files", size_bytes: 2_340_000_000, file_count: 1, risk: "review", reason: "sem acesso há mais de 365 dias", kind: "old-file", last_accessed: "2024-11-02T10:00:00Z" },
    { path: "/Users/voce/Fotos/viagem-1.jpg", category: "duplicates", size_bytes: 8_400_000, file_count: 1, risk: "review", reason: "grupo de 2 arquivos idênticos", kind: "duplicate", duplicate_group: 1 },
    { path: "/Users/voce/Fotos/cópia/viagem-1.jpg", category: "duplicates", size_bytes: 8_400_000, file_count: 1, risk: "review", reason: "grupo de 2 arquivos idênticos", kind: "duplicate", duplicate_group: 1 },
    { path: "hdc://containers/docker/build-cache", category: "containers", size_bytes: 3_600_000_000, file_count: 1, risk: "safe", reason: "cache de build do docker (regenerado no próximo build)", kind: "container-build-cache" },
    { path: "hdc://containers/docker/images", category: "containers", size_bytes: 1_900_000_000, file_count: 1, risk: "review", reason: "imagens do docker sem containers as usando", kind: "container-images" },
    { path: "hdc://wsl/Ubuntu/user-cache", category: "wsl", size_bytes: 640_000_000, file_count: 1, risk: "safe", reason: "cache de usuário (~/.cache) da distro WSL \"Ubuntu\"", kind: "wsl-user-cache" },
  ];
  const byCat = new Map<string, { total: number; items: number; files: number }>();
  for (const f of findings) {
    const e = byCat.get(f.category) ?? { total: 0, items: 0, files: 0 };
    e.total += f.size_bytes;
    e.items += 1;
    e.files += f.file_count;
    byCat.set(f.category, e);
  }
  const meta = (kind: string) => mockCategories.find((c) => c.id === kind)!;
  return {
    roots: ["/Users/voce"],
    scanned_at: new Date().toISOString(),
    findings,
    summaries: [...byCat.entries()]
      .map(([kind, v]) => ({
        category: { kind: kind as Finding["category"], title: meta(kind).title, description: meta(kind).description },
        total_bytes: v.total,
        item_count: v.items,
        file_count: v.files,
      }))
      .sort((a, b) => b.total_bytes - a.total_bytes),
    total_bytes: findings.reduce((a, f) => a + f.size_bytes, 0),
  };
}
