import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { ClipboardList, Fingerprint, FolderSearch, Radar, Ruler, X } from "lucide-react";
import { cancelScan, onScanProgress, startScan } from "@/lib/ipc";
import { shortenPath } from "@/lib/utils";
import type { ProgressEvent, Report, ScanPhase } from "@/lib/types";
import type { ScanConfig } from "@/App";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";

const PHASE_ORDER: ScanPhase[] = ["preparing", "walking", "sizing", "hashing", "done"];

/** Ícone de cada fase do scan (o radar central acompanha a fase atual). */
const PHASE_ICONS: Record<ScanPhase, React.ComponentType<{ className?: string }>> = {
  preparing: ClipboardList,
  walking: FolderSearch,
  sizing: Ruler,
  hashing: Fingerprint,
  done: Radar,
};

/** Formata um caminho como segmentos para o ticker (~/a/b/c). */
function pathSegments(path: string): string[] {
  const display = shortenPath(path, 90);
  return display.split("/").filter(Boolean);
}

export function ScanningScreen({
  config,
  onDone,
  onCancel,
}: {
  config: ScanConfig;
  onDone: (report: Report) => void;
  onCancel: () => void;
}) {
  const { t, i18n } = useTranslation();
  const [progress, setProgress] = useState<ProgressEvent>({
    phase: "preparing",
    current_path: null,
    dirs_visited: 0,
    files_visited: 0,
    findings: 0,
  });
  const [error, setError] = useState<string | null>(null);
  const startedRef = useRef(false);

  useEffect(() => {
    if (startedRef.current) return;
    startedRef.current = true;

    let unlisten: (() => void) | undefined;
    onScanProgress(setProgress).then((u) => (unlisten = u));

    // Limiares/ignorados vêm da config persistida no backend.
    startScan({
      roots: config.roots,
      categories: config.categories,
      excludePaths: [],
    })
      .then(onDone)
      .catch((e) => setError(String(e)));

    return () => unlisten?.();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const phaseIndex = PHASE_ORDER.indexOf(progress.phase);
  const segments = progress.current_path ? pathSegments(progress.current_path) : [];
  // Mostra só a cauda do caminho (onde a ação está).
  const tail = segments.slice(-3);

  return (
    <div className="flex h-full flex-col items-center justify-center gap-7 px-8">
      {/* Anel de progresso */}
      <div className="animate-fade-up relative flex h-36 w-36 items-center justify-center">
        <div className="absolute inset-0 rounded-full border-[5px] border-secondary" />
        <div
          className="animate-ring-spin absolute inset-0 rounded-full border-[5px] border-transparent border-t-primary"
          style={{ animationDuration: "1.4s" }}
        />
        <div className="flex flex-col items-center">
          {(() => {
            const PhaseIcon = PHASE_ICONS[progress.phase] ?? Radar;
            return <PhaseIcon className="h-5 w-5 text-primary" />;
          })()}
          <span className="tabular mt-1.5 text-3xl font-bold">{progress.findings}</span>
          <span className="text-[11px] text-muted-foreground">{t("scanning.foundSoFar")}</span>
        </div>
      </div>

      {/* Fases */}
      <div className="animate-fade-up flex items-center gap-5" style={{ animationDelay: "50ms" }}>
        {(["preparing", "walking", "sizing", "hashing"] as ScanPhase[]).map((phase, i) => {
          const active = phaseIndex >= i;
          const current = progress.phase === phase;
          const Icon = PHASE_ICONS[phase];
          return (
            <div
              key={phase}
              className={cn(
                "flex items-center gap-1.5 transition-colors",
                active ? "text-foreground" : "text-muted-foreground/40",
              )}
            >
              <Icon
                className={cn(
                  "h-3.5 w-3.5 transition-all",
                  current ? "text-primary animate-pulse-soft scale-110" : active ? "text-primary/60" : "",
                )}
              />
              <span className="text-xs">{t(`scanning.phase.${phase}`)}</span>
            </div>
          );
        })}
      </div>

      {/* O que está sendo escaneado — ticker de caminho */}
      <div
        className="animate-fade-up glass w-full max-w-lg rounded-2xl border px-5 py-4"
        style={{ animationDelay: "100ms" }}
      >
        <div className="mb-1.5 text-[11px] font-medium uppercase tracking-wider text-muted-foreground">
          {t("scanning.scanningNow")}
        </div>
        <div className="flex h-6 items-center overflow-hidden font-mono text-sm">
          {tail.length > 0 ? (
            tail.map((seg, i) => (
              <span key={`${progress.current_path}-${i}`} className="flex items-center">
                <span className="text-muted-foreground/50">/</span>
                <span
                  className={cn(
                    "animate-ticker whitespace-nowrap",
                    i === tail.length - 1 ? "text-primary font-semibold" : "text-foreground/70",
                  )}
                  style={{ animationDelay: `${i * 45}ms` }}
                >
                  {seg}
                </span>
              </span>
            ))
          ) : (
            <span className="text-muted-foreground/60">{t("scanning.waiting")}</span>
          )}
        </div>
        <div className="tabular mt-3 flex items-center justify-between border-t pt-3 text-xs text-muted-foreground">
          <span>
            <strong className="text-foreground">{progress.dirs_visited.toLocaleString(i18n.language)}</strong>{" "}
            {t("scanning.dirs")}
          </span>
          <span>
            <strong className="text-foreground">{progress.files_visited.toLocaleString(i18n.language)}</strong>{" "}
            {t("scanning.files")}
          </span>
        </div>
      </div>

      {error && (
        <p className="animate-fade-up text-center text-sm text-destructive">
          {t("scanning.error", { message: error })}
        </p>
      )}

      <Button
        variant="ghost"
        size="sm"
        className="text-muted-foreground"
        onClick={() => {
          cancelScan();
          onCancel();
        }}
      >
        <X className="h-4 w-4" />
        {t("scanning.cancel")}
      </Button>
    </div>
  );
}
