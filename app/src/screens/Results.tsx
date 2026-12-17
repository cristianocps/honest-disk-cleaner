import { useMemo, useState } from "react";
import { Trans, useTranslation } from "react-i18next";
import { Cell, Pie, PieChart, ResponsiveContainer, Tooltip } from "recharts";
import { AlertTriangle, ArrowRight, ShieldCheck, Eye, EyeOff } from "lucide-react";
import { addIgnorePattern } from "@/lib/ipc";
import { FindingIcon } from "@/components/FindingIcon";
import { categoryTitle, findingReason } from "@/lib/categoryI18n";
import { formatBytes, shortenPath } from "@/lib/utils";
import type { CategoryKind, Report, Risk } from "@/lib/types";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { ScrollArea } from "@/components/ui/scroll-area";

const CHART_COLORS: Record<CategoryKind, string> = {
  "dev-artifacts": "var(--chart-1)",
  "package-caches": "var(--chart-2)",
  "system-caches": "var(--chart-3)",
  trash: "var(--chart-4)",
  "large-files": "var(--chart-5)",
  "old-files": "var(--chart-6)",
  duplicates: "var(--chart-7)",
  containers: "var(--chart-8)",
  wsl: "var(--chart-9)",
};

const RISK_VARIANT: Record<Risk, "success" | "secondary" | "warning"> = {
  safe: "success",
  review: "secondary",
  caution: "warning",
};

export function ResultsScreen({
  report,
  selected,
  onSelectionChange,
  onIgnore,
  onProceed,
}: {
  report: Report;
  selected: Set<string>;
  onSelectionChange: (next: Set<string>) => void;
  onIgnore: (path: string) => void;
  onProceed: () => void;
}) {
  const { t, i18n } = useTranslation();
  const [activeCategory, setActiveCategory] = useState<CategoryKind | "all">("all");

  const ignore = async (path: string) => {
    // Ignora o caminho exato e todos os descendentes em scans futuros.
    const pattern = `${path.replace(/\/+$/, "")}/**`;
    try {
      await addIgnorePattern(pattern);
      onIgnore(path);
    } catch {
      // falha ao persistir não deve quebrar a seleção
    }
  };

  const chartData = useMemo(
    () =>
      report.summaries.map((s) => ({
        name: categoryTitle(s.category, t),
        kind: s.category.kind,
        value: s.total_bytes,
      })),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [report, i18n.language],
  );

  const visibleFindings = useMemo(
    () =>
      activeCategory === "all"
        ? report.findings
        : report.findings.filter((f) => f.category === activeCategory),
    [report, activeCategory],
  );

  const selectedBytes = useMemo(
    () =>
      report.findings
        .filter((f) => selected.has(f.path))
        .reduce((a, f) => a + f.size_bytes, 0),
    [report, selected],
  );

  const toggle = (path: string) => {
    const next = new Set(selected);
    if (next.has(path)) next.delete(path);
    else next.add(path);
    onSelectionChange(next);
  };

  const toggleCategory = (kind: CategoryKind) => {
    const paths = report.findings.filter((f) => f.category === kind).map((f) => f.path);
    const next = new Set(selected);
    const allSelected = paths.every((p) => next.has(p));
    if (allSelected) paths.forEach((p) => next.delete(p));
    else paths.forEach((p) => next.add(p));
    onSelectionChange(next);
  };

  const cautionCount = report.findings.filter((f) => f.risk === "caution").length;

  return (
    <div className="flex h-full flex-col">
      <div className="grid min-h-0 flex-1 grid-cols-1 gap-4 px-6 py-5 lg:grid-cols-[320px_1fr]">
        {/* Painel esquerdo: donut + categorias — tudo dentro do frame */}
        <div className="flex min-h-0 flex-col gap-3">
          <div className="animate-fade-up glass shrink-0 rounded-2xl border">
            <div className="relative h-40 p-2">
              <ResponsiveContainer width="100%" height="100%">
                <PieChart>
                  <Pie
                    data={chartData}
                    dataKey="value"
                    nameKey="name"
                    innerRadius="62%"
                    outerRadius="92%"
                    paddingAngle={2}
                    strokeWidth={0}
                    isAnimationActive={true}
                  >
                    {chartData.map((entry) => (
                      <Cell key={entry.kind} fill={CHART_COLORS[entry.kind]} />
                    ))}
                  </Pie>
                  <Tooltip
                    formatter={(value) => formatBytes(Number(value))}
                    contentStyle={{
                      background: "var(--color-popover)",
                      border: "1px solid var(--color-border)",
                      borderRadius: "8px",
                      fontSize: 12,
                    }}
                  />
                </PieChart>
              </ResponsiveContainer>
              <div className="pointer-events-none absolute inset-0 flex flex-col items-center justify-center">
                <span className="tabular text-xl font-bold">{formatBytes(report.total_bytes)}</span>
                <span className="text-[11px] text-muted-foreground">{t("results.recoverable")}</span>
              </div>
            </div>
          </div>

          <ScrollArea className="min-h-0 flex-1">
            <div className="space-y-1.5 pr-2">
              <CategoryRow
                active={activeCategory === "all"}
                color="var(--foreground)"
                title={t("results.allCategories")}
                bytes={report.total_bytes}
                count={report.findings.length}
                onClick={() => setActiveCategory("all")}
              />
              {report.summaries.map((s, i) => (
                <div key={s.category.kind} className="animate-fade-up" style={{ animationDelay: `${i * 35}ms` }}>
                  <CategoryRow
                    active={activeCategory === s.category.kind}
                    color={CHART_COLORS[s.category.kind]}
                    title={categoryTitle(s.category, t)}
                    bytes={s.total_bytes}
                    count={s.item_count}
                    onClick={() => setActiveCategory(s.category.kind)}
                    onToggleAll={() => toggleCategory(s.category.kind)}
                  />
                </div>
              ))}
            </div>
          </ScrollArea>
        </div>

        {/* Painel direito: lista de achados */}
        <div className="animate-fade-up glass flex min-h-0 flex-col overflow-hidden rounded-2xl border" style={{ animationDelay: "60ms" }}>
          <div className="flex shrink-0 items-center justify-between border-b px-4 py-2.5">
            <div className="text-sm font-medium">
              {t("results.items", { count: visibleFindings.length })}
              {cautionCount > 0 && (
                <span className="ml-2 inline-flex items-center gap-1 text-xs text-warning">
                  <AlertTriangle className="h-3 w-3" />
                  {t("results.requireCaution", { count: cautionCount })}
                </span>
              )}
            </div>
            <div className="tabular text-sm text-muted-foreground">
              <Trans
                i18nKey="results.selected"
                values={{ bytes: formatBytes(selectedBytes) }}
                components={{ b: <span className="font-medium text-foreground" /> }}
              />
            </div>
          </div>
          <ScrollArea className="min-h-0 flex-1">
            <ul className="divide-y divide-border/60">
              {visibleFindings.map((f) => {
                const checked = selected.has(f.path);
                return (
                  <li
                    key={f.path}
                    className={`flex cursor-pointer items-center gap-3 px-4 py-2.5 transition-colors hover:bg-accent/40 ${checked ? "bg-accent/20" : ""}`}
                    onClick={() => toggle(f.path)}
                  >
                    <Checkbox
                      checked={checked}
                      onCheckedChange={() => toggle(f.path)}
                      onClick={(e) => e.stopPropagation()}
                    />
                    <FindingIcon finding={f} />
                    <div className="min-w-0 flex-1">
                      <div className="truncate font-mono text-sm" title={f.path}>
                        {shortenPath(f.path, 72)}
                      </div>
                      <div className="mt-0.5 flex items-center gap-2 text-xs text-muted-foreground">
                        <Badge variant={RISK_VARIANT[f.risk]}>{t(`results.risk.${f.risk}`)}</Badge>
                        <span className="truncate">{findingReason(f, t)}</span>
                        {f.duplicate_group != null && (
                          <span className="shrink-0">
                            · {t("results.duplicateGroup", { id: f.duplicate_group })}
                          </span>
                        )}
                        {f.file_count > 1 && (
                          <span className="shrink-0">
                            · {t("results.files", { count: f.file_count })}
                          </span>
                        )}
                        {f.stale_days != null && (
                          <span className="shrink-0 text-chart-5">
                            · {t("results.stale", { count: f.stale_days })}
                          </span>
                        )}
                      </div>
                    </div>
                    <button
                      type="button"
                      title={t("results.ignoreTitle")}
                      className="shrink-0 rounded-md p-1.5 text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
                      onClick={(e) => {
                        e.stopPropagation();
                        ignore(f.path);
                      }}
                    >
                      <EyeOff className="h-4 w-4" />
                    </button>
                    <div className="tabular shrink-0 text-sm font-medium">
                      {formatBytes(f.size_bytes)}
                    </div>
                  </li>
                );
              })}
              {visibleFindings.length === 0 && (
                <li className="flex flex-col items-center gap-2 px-4 py-12 text-center text-sm text-muted-foreground">
                  <ShieldCheck className="h-8 w-8 text-chart-6" />
                  {t("results.emptyCategory")}
                </li>
              )}
            </ul>
          </ScrollArea>
        </div>
      </div>

      <div className="flex shrink-0 items-center justify-between border-t px-6 py-3">
        <div className="text-sm text-muted-foreground">
          <Eye className="mr-1 inline h-4 w-4" />
          {t("results.reviewNote")}
        </div>
        <Button size="lg" className="shrink-0 rounded-xl" disabled={selected.size === 0} onClick={onProceed}>
          {t("results.reviewCleanup", { bytes: formatBytes(selectedBytes) })}
          <ArrowRight className="h-4 w-4" />
        </Button>
      </div>
    </div>
  );
}

function CategoryRow({
  active,
  color,
  title,
  bytes,
  count,
  onClick,
  onToggleAll,
}: {
  active: boolean;
  color: string;
  title: string;
  bytes: number;
  count: number;
  onClick: () => void;
  onToggleAll?: () => void;
}) {
  const { t } = useTranslation();
  return (
    <div
      className={`flex w-full items-center gap-3 rounded-lg border px-3 py-2 text-left text-sm transition-colors cursor-pointer ${active ? "border-primary/60 bg-accent/40" : "hover:bg-accent/30"}`}
      onClick={onClick}
    >
      <span className="h-2.5 w-2.5 shrink-0 rounded-full" style={{ background: color }} />
      <span className="min-w-0 flex-1 truncate">{title}</span>
      <span className="text-xs text-muted-foreground tabular-nums">{count}</span>
      <span className="font-medium tabular-nums">{formatBytes(bytes)}</span>
      {onToggleAll && (
        <Button
          variant="ghost"
          size="sm"
          className="h-6 px-2 text-xs"
          onClick={(e) => {
            e.stopPropagation();
            onToggleAll();
          }}
        >
          {t("results.toggle")}
        </Button>
      )}
    </div>
  );
}
