import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { ArrowLeft, ChevronRight, HardDrive, Loader2 } from "lucide-react";
import { ResponsiveContainer, Tooltip, Treemap } from "recharts";
import { getDefaultRoots, getDiskMap } from "@/lib/ipc";
import { formatBytes, cn, shortenPath } from "@/lib/utils";
import type { DiskMapNode } from "@/lib/types";
import { Button } from "@/components/ui/button";

const PALETTE = [
  "var(--chart-1)",
  "var(--chart-2)",
  "var(--chart-3)",
  "var(--chart-4)",
  "var(--chart-5)",
  "var(--chart-6)",
  "var(--chart-7)",
];

interface MapItem {
  name: string;
  path: string;
  isDir: boolean;
  size: number;
  color: string;
  [key: string]: unknown;
}

interface CellProps {
  x?: number;
  y?: number;
  width?: number;
  height?: number;
  name?: string;
  size?: number;
  isDir?: boolean;
  color?: string;
  onEnter?: (path: string) => void;
  path?: string;
}

/** Célula customizada do treemap: bloco com rótulo quando há espaço. */
function TreemapCell(props: CellProps) {
  const { x = 0, y = 0, width = 0, height = 0, name, size = 0, isDir, color, path, onEnter } =
    props;
  if (width < 2 || height < 2) return null;

  const showTitle = width >= 64 && height >= 26;
  const showSize = width >= 88 && height >= 44;

  return (
    <g
      onClick={() => isDir && path && onEnter?.(path)}
      style={{ cursor: isDir ? "pointer" : "default" }}
    >
      <rect
        x={x + 1}
        y={y + 1}
        width={width - 2}
        height={height - 2}
        rx={7}
        fill={color}
        opacity={0.82}
        stroke="var(--background)"
        strokeWidth={1.5}
        className="transition-opacity duration-150 hover:opacity-100"
      />
      {showTitle && (
        <foreignObject x={x + 6} y={y + 5} width={width - 12} height={height - 10}>
          <div className="flex h-full flex-col justify-start overflow-hidden leading-tight">
            <span className="truncate text-[11px] font-medium text-white [text-shadow:0_1px_2px_rgba(0,0,0,0.35)]">
              {name}
            </span>
            {showSize && (
              <span className="tabular text-[10px] text-white/80 [text-shadow:0_1px_2px_rgba(0,0,0,0.35)]">
                {formatBytes(size)}
              </span>
            )}
          </div>
        </foreignObject>
      )}
    </g>
  );
}

export function TreemapScreen({ onBack }: { onBack: () => void }) {
  const { t } = useTranslation();
  const [crumb, setCrumb] = useState<string[]>([]);
  const [nodes, setNodes] = useState<DiskMapNode[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    getDefaultRoots().then((roots) => {
      if (roots.length > 0) setCrumb([roots[0]]);
    });
  }, []);

  useEffect(() => {
    if (crumb.length === 0) return;
    const dir = crumb[crumb.length - 1];
    setLoading(true);
    setError(null);
    getDiskMap(dir, 64)
      .then(setNodes)
      .catch((e) => setError(String(e)))
      .finally(() => setLoading(false));
  }, [crumb]);

  const current = crumb[crumb.length - 1];
  const total = nodes.reduce((a, n) => a + n.sizeBytes, 0);

  const data = useMemo<MapItem[]>(
    () =>
      nodes
        .filter((n) => n.sizeBytes > 0)
        .map((n, i) => ({
          name: n.name,
          path: n.path,
          isDir: n.isDir,
          size: n.sizeBytes,
          color: PALETTE[i % PALETTE.length],
        })),
    [nodes],
  );

  const enter = (path: string) => setCrumb((c) => [...c, path]);
  const goUp = (index: number) => setCrumb((c) => c.slice(0, index + 1));

  return (
    <div className="flex h-full flex-col gap-3 px-6 py-4">
      {/* Topo */}
      <div className="flex shrink-0 items-center gap-3">
        <Button variant="ghost" size="icon" onClick={onBack} aria-label={t("common.back")}>
          <ArrowLeft className="h-4 w-4" />
        </Button>
        <div className="min-w-0 flex-1">
          <h1 className="flex items-center gap-2 text-lg font-bold tracking-tight">
            <HardDrive className="h-4 w-4 text-muted-foreground" />
            {t("treemap.title")}
          </h1>
          <p className="text-xs text-muted-foreground">
            {t("treemap.subtitle")}
          </p>
        </div>
        {total > 0 && (
          <span className="tabular shrink-0 text-sm font-medium text-muted-foreground">
            {formatBytes(total)}
          </span>
        )}
      </div>

      {/* Breadcrumb */}
      <div className="flex shrink-0 items-center gap-1 overflow-x-auto pb-0.5 font-mono text-xs text-muted-foreground">
        {crumb.map((part, i) => (
          <span key={part} className="flex shrink-0 items-center gap-1">
            {i > 0 && <ChevronRight className="h-3 w-3 opacity-50" />}
            <button
              onClick={() => goUp(i)}
              className={cn(
                "rounded px-1 py-0.5 transition-colors hover:bg-accent hover:text-foreground",
                i === crumb.length - 1 && "text-foreground",
              )}
            >
              {i === 0 ? shortenPath(part, 40) : part.split("/").pop()}
            </button>
          </span>
        ))}
      </div>

      {/* Treemap */}
      <div className="glass min-h-0 flex-1 overflow-hidden rounded-2xl border p-2">
        {loading ? (
          <div className="flex h-full items-center justify-center gap-2 text-sm text-muted-foreground">
            <Loader2 className="h-4 w-4 animate-spin" />
            {t("treemap.measuring", { path: shortenPath(current ?? "", 50) })}
          </div>
        ) : error ? (
          <div className="flex h-full items-center justify-center text-sm text-destructive">
            {error}
          </div>
        ) : data.length === 0 ? (
          <div className="flex h-full items-center justify-center text-sm text-muted-foreground">
            {t("treemap.emptyFolder")}
          </div>
        ) : (
          <ResponsiveContainer width="100%" height="100%">
            <Treemap
              data={data}
              dataKey="size"
              nameKey="name"
              isAnimationActive={false}
              content={<TreemapCell onEnter={enter} />}
            >
              <Tooltip
                isAnimationActive={false}
                content={({ payload }) => {
                  const p = payload?.[0]?.payload as MapItem | undefined;
                  if (!p) return null;
                  return (
                    <div className="rounded-lg border bg-popover px-3 py-1.5 text-xs shadow-md">
                      <div className="max-w-64 truncate font-mono font-medium">{p.name}</div>
                      <div className="tabular text-muted-foreground">
                        {formatBytes(p.size)}
                        {p.isDir ? ` · ${t("treemap.folder")}` : ` · ${t("treemap.looseFiles")}`}
                      </div>
                    </div>
                  );
                }}
              />
            </Treemap>
          </ResponsiveContainer>
        )}
      </div>
    </div>
  );
}
