import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Check, Eraser, Trash2, TriangleAlert } from "lucide-react";
import { cleanSelected, onCleanProgress } from "@/lib/ipc";
import { cn, formatBytes, shortenPath } from "@/lib/utils";
import type { CleanMode, CleanOutcome, Finding } from "@/lib/types";
import { FindingIcon } from "@/components/FindingIcon";

type ItemState = "pending" | "active" | "done" | "failed";

/**
 * Overlay de limpeza: anima cada item conforme o modo — "trash" faz o item
 * voar para a lixeira; "permanent" o desintegra. O progresso chega pelo
 * evento `clean-progress` do backend (um por item concluído).
 */
export function CleaningOverlay({
  findings,
  mode,
  onDone,
}: {
  findings: Finding[];
  mode: Exclude<CleanMode, "dry-run">;
  onDone: (outcomes: CleanOutcome[]) => void;
}) {
  const { t } = useTranslation();
  const [outcomes, setOutcomes] = useState<Map<string, CleanOutcome>>(new Map());
  const [error, setError] = useState<string | null>(null);
  const startedRef = useRef(false);

  useEffect(() => {
    if (startedRef.current) return;
    startedRef.current = true;
    let cancelled = false;
    let unlisten: (() => void) | undefined;

    (async () => {
      // Inscreve ANTES de invocar, para não perder nenhum evento.
      unlisten = await onCleanProgress((o) => {
        if (!cancelled) setOutcomes((prev) => new Map(prev).set(o.path, o));
      });
      try {
        const result = await cleanSelected(findings, mode);
        if (cancelled) return;
        // Garante estado final mesmo se algum evento se perdeu.
        setOutcomes(new Map(result.map((o) => [o.path, o])));
        // Deixa a animação do último item terminar antes de sair.
        setTimeout(() => {
          if (!cancelled) onDone(result);
        }, 1000);
      } catch (e) {
        if (!cancelled) setError(String(e));
      }
    })();

    return () => {
      cancelled = true;
      unlisten?.();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const doneCount = outcomes.size;
  const freedSoFar = useMemo(
    () => [...outcomes.values()].filter((o) => o.ok).reduce((a, o) => a + o.size_bytes, 0),
    [outcomes],
  );
  // Item ativo = primeiro ainda sem resultado (a limpeza é sequencial).
  const activePath = findings.find((f) => !outcomes.has(f.path))?.path ?? null;
  const failed = [...outcomes.values()].filter((o) => !o.ok).length;

  const stateOf = (path: string): ItemState => {
    const o = outcomes.get(path);
    if (o) return o.ok ? "done" : "failed";
    return path === activePath ? "active" : "pending";
  };

  return (
    <div className="absolute inset-0 z-50 flex flex-col items-center justify-center gap-5 bg-background/80 px-8 backdrop-blur-md">
      {/* Ícone-alvo: lixeira que "engole" ou borracha que pulsa */}
      <div className="animate-fade-up flex flex-col items-center gap-3">
        <span
          key={doneCount}
          className={cn(
            "glass flex h-16 w-16 items-center justify-center rounded-2xl border",
            doneCount > 0 && mode === "trash" && "animate-trash-gulp",
            mode === "permanent" && "border-destructive/40 text-destructive",
          )}
        >
          {mode === "trash" ? <Trash2 className="h-7 w-7" /> : <Eraser className="h-7 w-7" />}
        </span>
        <div className="text-center">
          <h2 className="text-lg font-bold tracking-tight">
            {mode === "trash" ? t("cleaning.titleTrash") : t("cleaning.titlePermanent")}
          </h2>
          <p className="tabular text-sm text-muted-foreground">
            {doneCount}/{findings.length} ·{" "}
            <span className="font-medium text-foreground">{formatBytes(freedSoFar)}</span>{" "}
            {t("cleaning.freed")}
            {failed > 0 && (
              <span className="text-destructive"> · {t("cleaning.failedCount", { count: failed })}</span>
            )}
          </p>
        </div>
      </div>

      {/* Barra de progresso */}
      <div className="animate-fade-up h-1.5 w-full max-w-md overflow-hidden rounded-full bg-secondary" style={{ animationDelay: "60ms" }}>
        <div
          className="h-full rounded-full bg-primary transition-all duration-300 ease-out"
          style={{ width: `${findings.length ? (doneCount / findings.length) * 100 : 0}%` }}
        />
      </div>

      {/* Itens — cada um sai com a animação do modo ao ser concluído */}
      <div className="glass animate-fade-up max-h-56 w-full max-w-md overflow-y-auto rounded-2xl border" style={{ animationDelay: "120ms" }}>
        <ul className="divide-y divide-border/60 px-4 py-1">
          {findings.map((f) => {
            const state = stateOf(f.path);
            return (
              <li
                key={f.path}
                className={cn(
                  "flex items-center gap-3 py-2 text-sm",
                  state === "pending" && "opacity-45",
                  state === "active" && "animate-pulse-soft",
                  state === "done" && mode === "trash" && "animate-clean-to-trash",
                  state === "done" && mode === "permanent" && "animate-clean-disintegrate",
                  state === "failed" && "animate-clean-shake text-destructive",
                )}
              >
                <FindingIcon finding={f} />
                <span className="min-w-0 flex-1 truncate font-mono" title={f.path}>
                  {shortenPath(f.path, 52)}
                </span>
                {state === "done" && <Check className="h-3.5 w-3.5 shrink-0 text-primary" />}
                {state === "failed" && <TriangleAlert className="h-3.5 w-3.5 shrink-0" />}
                <span className="tabular shrink-0 text-xs text-muted-foreground">
                  {formatBytes(f.size_bytes)}
                </span>
              </li>
            );
          })}
        </ul>
      </div>

      {error && (
        <div className="animate-fade-up flex items-center gap-3 text-sm text-destructive">
          <span>{t("cleaning.error", { message: error })}</span>
          <button
            className="rounded-lg border px-3 py-1 text-xs text-foreground hover:bg-accent/50"
            onClick={() => onDone([...outcomes.values()])}
          >
            {t("common.close")}
          </button>
        </div>
      )}
    </div>
  );
}
