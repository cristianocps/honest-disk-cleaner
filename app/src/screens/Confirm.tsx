import { useState } from "react";
import { useTranslation } from "react-i18next";
import { ArrowLeft, Eraser, Eye, Loader2, Trash2, TriangleAlert } from "lucide-react";
import { cleanSelected } from "@/lib/ipc";
import { formatBytes, shortenPath, cn } from "@/lib/utils";
import type { CleanMode, CleanOutcome, Finding } from "@/lib/types";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { ScrollArea } from "@/components/ui/scroll-area";
import { CleaningOverlay } from "@/components/CleaningOverlay";

export function ConfirmScreen({
  findings,
  onBack,
  onCleaned,
}: {
  findings: Finding[];
  onBack: () => void;
  onCleaned: (outcomes: CleanOutcome[]) => void;
}) {
  const { t } = useTranslation();
  const [mode, setMode] = useState<CleanMode>("trash");
  const [running, setRunning] = useState<false | CleanMode>(false);
  const [preview, setPreview] = useState<CleanOutcome[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  // Limpeza de verdade roda dentro do overlay animado item a item.
  const [cleaning, setCleaning] = useState<Exclude<CleanMode, "dry-run"> | null>(null);

  const totalBytes = findings.reduce((a, f) => a + f.size_bytes, 0);
  const caution = findings.filter((f) => f.risk === "caution").length;

  const run = async (m: CleanMode) => {
    if (m !== "dry-run") {
      setCleaning(m);
      return;
    }
    setRunning(m);
    setError(null);
    try {
      const outcomes = await cleanSelected(findings, m);
      setPreview(outcomes);
    } catch (e) {
      setError(String(e));
    } finally {
      setRunning(false);
    }
  };

  return (
    <div className="relative mx-auto flex h-full w-full max-w-3xl flex-col gap-3 px-6 py-5">
      {cleaning && (
        <CleaningOverlay
          findings={findings}
          mode={cleaning}
          onDone={(outcomes) => {
            setCleaning(null);
            onCleaned(outcomes);
          }}
        />
      )}
      {/* Topo */}
      <div className="flex shrink-0 items-center gap-3">
        <Button variant="ghost" size="icon" onClick={onBack} aria-label={t("common.back")}>
          <ArrowLeft className="h-4 w-4" />
        </Button>
        <div className="min-w-0">
          <h1 className="text-lg font-bold tracking-tight">{t("confirm.title")}</h1>
          <p className="text-xs text-muted-foreground">
            {t("confirm.itemsSelected", { count: findings.length })} ·{" "}
            <span className="tabular font-medium text-foreground">{formatBytes(totalBytes)}</span>
          </p>
        </div>
        {caution > 0 && (
          <span className="ml-auto inline-flex shrink-0 items-center gap-1.5 rounded-full border border-warning/50 bg-warning/10 px-3 py-1 text-xs text-warning">
            <TriangleAlert className="h-3.5 w-3.5" />
            {t("confirm.caution", { count: caution })}
          </span>
        )}
      </div>

      {/* Modo de remoção */}
      <div className="grid shrink-0 grid-cols-3 gap-2">
        <ModeCard
          active={mode === "trash"}
          icon={<Trash2 className="h-4 w-4" />}
          title={t("confirm.modeTrash")}
          description={t("confirm.modeTrashDesc")}
          onClick={() => setMode("trash")}
        />
        <ModeCard
          active={mode === "permanent"}
          icon={<Eraser className="h-4 w-4" />}
          title={t("confirm.modePermanent")}
          description={t("confirm.modePermanentDesc")}
          onClick={() => setMode("permanent")}
          danger
        />
        <ModeCard
          active={false}
          icon={<Eye className="h-4 w-4" />}
          title={t("confirm.modeDryRun")}
          description={t("confirm.modeDryRunDesc")}
          onClick={() => run("dry-run")}
        />
      </div>

      {/* Lista — ocupa o resto do frame */}
      <div className="glass flex min-h-0 flex-1 flex-col overflow-hidden rounded-2xl border">
        <div className="flex shrink-0 items-center justify-between border-b px-4 py-2.5">
          <span className="text-sm font-medium">{t("confirm.itemsToRemove")}</span>
          {preview && (
            <span className="tabular text-xs text-muted-foreground">
              {t("confirm.simulation", {
                ok: preview.filter((o) => o.ok).length,
                total: preview.length,
              })}
            </span>
          )}
        </div>
        <ScrollArea className="min-h-0 flex-1">
          <ul className="divide-y divide-border/60 px-4">
            {findings.map((f) => {
              const outcome = preview?.find((o) => o.path === f.path);
              return (
                <li key={f.path} className="flex items-center gap-3 py-2 text-sm">
                  <span className="min-w-0 flex-1 truncate font-mono" title={f.path}>
                    {shortenPath(f.path, 70)}
                  </span>
                  {preview && outcome && (
                    <Badge variant={outcome.ok ? "success" : "destructive"}>
                      {outcome.ok ? t("confirm.wouldRemove") : t("confirm.wouldFail")}
                    </Badge>
                  )}
                  <span className="tabular shrink-0 text-muted-foreground">
                    {formatBytes(f.size_bytes)}
                  </span>
                </li>
              );
            })}
          </ul>
        </ScrollArea>
      </div>

      {error && <p className="shrink-0 text-sm text-destructive">{error}</p>}

      {/* Ações */}
      <div className="flex shrink-0 items-center justify-between pb-1">
        <p className="text-xs text-muted-foreground">
          {preview ? t("confirm.simulationDone") : t("confirm.dryRunHint")}
        </p>
        <div className="flex gap-2">
          <Button variant="outline" className="rounded-xl" disabled={running !== false || cleaning !== null} onClick={() => run("dry-run")}>
            {running === "dry-run" ? (
              <Loader2 className="h-4 w-4 animate-spin" />
            ) : (
              <Eye className="h-4 w-4" />
            )}
            Dry-run
          </Button>
          <Button
            variant={mode === "permanent" ? "destructive" : "default"}
            size="lg"
            className="rounded-xl"
            disabled={running !== false || cleaning !== null || findings.length === 0}
            onClick={() => run(mode)}
          >
            {mode === "permanent" ? (
              <Eraser className="h-4 w-4" />
            ) : (
              <Trash2 className="h-4 w-4" />
            )}
            {mode === "permanent" ? t("confirm.deletePermanently") : t("confirm.moveToTrash")}
          </Button>
        </div>
      </div>
    </div>
  );
}

function ModeCard({
  active,
  icon,
  title,
  description,
  onClick,
  danger,
}: {
  active: boolean;
  icon: React.ReactNode;
  title: string;
  description: string;
  onClick: () => void;
  danger?: boolean;
}) {
  return (
    <button
      onClick={onClick}
      className={cn(
        "rounded-xl border p-3 text-left transition-all duration-150 cursor-pointer",
        active
          ? danger
            ? "border-destructive/60 bg-destructive/10"
            : "border-primary/60 bg-accent/50 shadow-sm"
          : "hover:bg-accent/30",
      )}
    >
      <div className={cn("flex items-center gap-2 text-sm font-medium", danger && "text-destructive")}>
        {icon}
        {title}
      </div>
      <p className="mt-0.5 text-xs text-muted-foreground">{description}</p>
    </button>
  );
}
