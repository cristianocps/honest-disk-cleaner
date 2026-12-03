import { useEffect, useState } from "react";
import {
  ArrowRight,
  BellRing,
  Box,
  CheckCircle2,
  Copy,
  Database,
  FileClock,
  FileStack,
  Flame,
  FolderSearch,
  HardDrive,
  History,
  Settings2,
  Sparkles,
  Trash2,
} from "lucide-react";
import { getCategories, getDefaultRoots, getHistory, getPendingReport } from "@/lib/ipc";
import { formatBytes, shortenPath, cn } from "@/lib/utils";
import type { AppConfig, CategoryInfo, CategoryKind, CleanupRecord, Report } from "@/lib/types";
import type { ScanConfig } from "@/App";
import { Button } from "@/components/ui/button";
import { ThemeToggle } from "@/components/ThemeToggle";

const CATEGORY_ICONS: Record<CategoryKind, typeof Box> = {
  "dev-artifacts": Box,
  "package-caches": Database,
  "system-caches": FolderSearch,
  trash: Trash2,
  "large-files": FileStack,
  "old-files": FileClock,
  duplicates: Copy,
};

export function WelcomeScreen({
  freedBytes,
  config,
  onBegin,
  onOpenSettings,
  onOpenTreemap,
  onReviewPending,
  onCleanAll,
}: {
  freedBytes: number | null;
  config: AppConfig;
  onBegin: (config: ScanConfig) => void;
  onOpenSettings: () => void;
  onOpenTreemap: () => void;
  onReviewPending: (report: Report) => void;
  onCleanAll: (config: ScanConfig) => void;
}) {
  const [categories, setCategories] = useState<CategoryInfo[]>([]);
  const [roots, setRoots] = useState<string[]>([]);
  const [enabled, setEnabled] = useState<Set<string>>(new Set());
  const [history, setHistory] = useState<CleanupRecord[]>([]);
  const [pending, setPending] = useState<Report | null>(null);

  useEffect(() => {
    getCategories().then((cats) => {
      setCategories(cats);
      setEnabled(new Set(cats.filter((c) => c.defaultEnabled).map((c) => c.id)));
    });
    getDefaultRoots().then(setRoots);
    getHistory().then(setHistory).catch(() => {});
    getPendingReport().then((r) => r && setPending(r)).catch(() => {});
  }, []);

  const totalFreed = history.reduce((a, r) => a + r.bytesFreed, 0);

  const toggle = (id: string) => {
    setEnabled((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  return (
    <div className="relative flex h-full flex-col overflow-hidden">
      {/* Ações flutuantes (sem header) */}
      <div className="absolute right-4 top-4 z-10 flex items-center gap-1">
        <ThemeToggle />
        <Button
          variant="ghost"
          size="icon"
          onClick={onOpenTreemap}
          aria-label="Mapa do disco"
          title="Mapa do disco — onde o espaço está"
        >
          <HardDrive className="h-4 w-4" />
        </Button>
        <Button variant="ghost" size="icon" onClick={onOpenSettings} aria-label="Configurações" title="Agendamento, ignorados e limites">
          <Settings2 className="h-4 w-4" />
        </Button>
      </div>

      <div className="mx-auto flex h-full w-full max-w-2xl flex-col justify-center gap-5 px-8 py-6">
        {/* Identidade */}
        <div className="animate-fade-up space-y-3">
          <div className="flex items-center gap-3">
            <div className="animate-glow flex h-11 w-11 items-center justify-center rounded-2xl bg-primary text-primary-foreground">
              <Sparkles className="h-5 w-5" />
            </div>
            <div>
              <h1 className="text-xl font-bold tracking-tight">Fucking Honest Disk Cleaner</h1>
              <p className="text-xs text-muted-foreground">
                Because clean-up your disk should not be full of f*cking ads and bullsh*ts.
              </p>
            </div>
          </div>

          {/* Aprovação pendente de execução agendada */}
          {pending && (
            <button
              onClick={() => onReviewPending(pending)}
              className="animate-fade-up flex w-full items-center gap-2.5 rounded-xl border border-primary/40 bg-primary/10 px-3.5 py-2.5 text-left transition-colors hover:bg-primary/15"
            >
              <BellRing className="h-4 w-4 shrink-0 text-primary" />
              <p className="min-w-0 flex-1 text-sm">
                Scan agendado encontrou{" "}
                <span className="font-semibold">{formatBytes(pending.total_bytes)}</span>{" "}
                recuperáveis — toque para revisar e aprovar.
              </p>
              <ArrowRight className="h-4 w-4 shrink-0 text-primary" />
            </button>
          )}

          {freedBytes !== null && (
            <div className="animate-fade-up flex items-center gap-2.5 rounded-xl border border-chart-6/40 bg-chart-6/10 px-3.5 py-2.5">
              <CheckCircle2 className="h-4 w-4 shrink-0 text-chart-6" />
              <p className="text-sm">
                Última limpeza liberou{" "}
                <span className="font-semibold">{formatBytes(freedBytes)}</span>. Bom trabalho.
              </p>
            </div>
          )}
        </div>

        {/* Resumo de histórico */}
        {history.length > 0 && (
          <div className="animate-fade-up flex items-center gap-2 text-xs text-muted-foreground" style={{ animationDelay: "40ms" }}>
            <History className="h-3.5 w-3.5" />
            <span>
              {history.length} {history.length === 1 ? "limpeza" : "limpezas"} ·{" "}
              <span className="tabular font-medium text-foreground">{formatBytes(totalFreed)}</span>{" "}
              liberados no total
            </span>
            {config.schedule.enabled && (
              <span className="ml-auto rounded-full bg-primary/10 px-2 py-0.5 text-[10px] font-medium text-primary">
                agendamento ativo
              </span>
            )}
          </div>
        )}

        {/* Categorias */}
        <div className="animate-fade-up space-y-2.5" style={{ animationDelay: "60ms" }}>
          <div className="flex items-baseline justify-between">
            <h2 className="text-sm font-medium">O que procurar</h2>
            <p className="text-xs text-muted-foreground">
              nada é removido sem sua confirmação
            </p>
          </div>
          <div className="grid gap-2 sm:grid-cols-2">
            {categories.map((cat, i) => {
              const Icon = CATEGORY_ICONS[cat.id];
              const checked = enabled.has(cat.id);
              return (
                <button
                  key={cat.id}
                  onClick={() => toggle(cat.id)}
                  style={{ animationDelay: `${80 + i * 30}ms` }}
                  className={cn(
                    "animate-fade-up group flex items-center gap-3 rounded-xl border px-3.5 py-3 text-left transition-all duration-150 cursor-pointer",
                    checked
                      ? "border-primary/50 bg-accent/50 shadow-sm"
                      : "hover:border-muted-foreground/30 hover:bg-accent/20",
                  )}
                >
                  <span
                    className={cn(
                      "flex h-9 w-9 shrink-0 items-center justify-center rounded-lg transition-colors",
                      checked
                        ? "bg-primary text-primary-foreground"
                        : "bg-secondary text-muted-foreground group-hover:text-foreground",
                    )}
                  >
                    <Icon className="h-4 w-4" />
                  </span>
                  <span className="min-w-0 flex-1">
                    <span className="flex items-center gap-2">
                      <span className="truncate text-sm font-medium">{cat.title}</span>
                      {cat.optIn && (
                        <span className="shrink-0 rounded-md bg-secondary px-1.5 py-0.5 text-[10px] font-medium text-muted-foreground">
                          mais lento
                        </span>
                      )}
                    </span>
                    <span className="mt-0.5 block truncate text-xs text-muted-foreground">
                      {cat.description}
                    </span>
                  </span>
                  <span
                    className={cn(
                      "h-4 w-4 shrink-0 rounded-full border-2 transition-all",
                      checked
                        ? "border-primary bg-primary"
                        : "border-muted-foreground/30 group-hover:border-muted-foreground/60",
                    )}
                  >
                    {checked && (
                      <svg viewBox="0 0 16 16" className="h-full w-full text-primary-foreground">
                        <path
                          d="M4 8.5l2.5 2.5L12 5.5"
                          fill="none"
                          stroke="currentColor"
                          strokeWidth="2.2"
                          strokeLinecap="round"
                          strokeLinejoin="round"
                        />
                      </svg>
                    )}
                  </span>
                </button>
              );
            })}
          </div>
        </div>

        {/* Rodapé: raiz + ação principal */}
        <div
          className="animate-fade-up flex items-center justify-between gap-4"
          style={{ animationDelay: "120ms" }}
        >
          <p className="min-w-0 truncate font-mono text-xs text-muted-foreground">
            {roots.map(shortenPath).join("  ·  ")}
          </p>
          <div className="flex shrink-0 items-center gap-2">
            <Button
              size="lg"
              variant="outline"
              className="rounded-xl border-destructive/40 text-destructive hover:bg-destructive/10 hover:text-destructive"
              disabled={enabled.size === 0 || roots.length === 0}
              title="Escaneia e move TUDO para a lixeira, sem revisão. Recuperável pela lixeira."
              onClick={() => onCleanAll({ roots, categories: [...enabled] })}
            >
              <Flame className="h-4 w-4" />
              Bro, clean this sh*t
            </Button>
            <Button
              size="lg"
              className="rounded-xl px-6"
              disabled={enabled.size === 0 || roots.length === 0}
              onClick={() => onBegin({ roots, categories: [...enabled] })}
            >
              Iniciar scan
              <ArrowRight className="h-4 w-4" />
            </Button>
          </div>
        </div>
      </div>
    </div>
  );
}
