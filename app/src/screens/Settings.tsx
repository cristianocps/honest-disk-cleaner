import { useEffect, useState } from "react";
import {
  ArrowLeft,
  Bell,
  BellRing,
  CalendarClock,
  FolderX,
  ListChecks,
  Loader2,
  Sparkles,
  X,
} from "lucide-react";
import {
  addIgnorePattern,
  getCategories,
  getScheduleStatus,
  installSchedule,
  removeIgnorePattern,
  saveConfig,
  uninstallSchedule,
} from "@/lib/ipc";
import type { AppConfig, CategoryInfo, CategoryKind, ScheduleStatus } from "@/lib/types";
import { cn } from "@/lib/utils";
import { Button } from "@/components/ui/button";
import { Slider } from "@/components/ui/slider";
import { Switch } from "@/components/ui/switch";
import { ThemeToggle } from "@/components/ThemeToggle";

const WEEKDAYS = [
  "domingo",
  "segunda-feira",
  "terça-feira",
  "quarta-feira",
  "quinta-feira",
  "sexta-feira",
  "sábado",
];

export function SettingsScreen({
  config,
  onConfigChange,
  onBack,
}: {
  config: AppConfig;
  onConfigChange: (next: AppConfig) => void;
  onBack: () => void;
}) {
  const [status, setStatus] = useState<ScheduleStatus | null>(null);
  const [categories, setCategories] = useState<CategoryInfo[]>([]);
  const [busy, setBusy] = useState(false);
  const [newPattern, setNewPattern] = useState("");
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    getScheduleStatus().then(setStatus).catch(() => setStatus(null));
    getCategories().then(setCategories).catch(() => setCategories([]));
  }, []);

  const persist = async (next: AppConfig) => {
    onConfigChange(next);
    try {
      await saveConfig(next);
    } catch (e) {
      setError(String(e));
    }
  };

  const toggleSchedule = async (enabled: boolean) => {
    setBusy(true);
    setError(null);
    try {
      const next: AppConfig = {
        ...config,
        schedule: { ...config.schedule, enabled },
      };
      if (enabled) {
        const s = await installSchedule(next);
        setStatus(s);
      } else {
        const s = await uninstallSchedule();
        setStatus(s);
      }
      onConfigChange(next);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const setScheduleField = async (field: "weekday" | "hour" | "mode", value: number | string) => {
    const next: AppConfig = {
      ...config,
      schedule: { ...config.schedule, [field]: value },
    };
    onConfigChange(next);
    if (config.schedule.enabled) {
      // Reinstala para atualizar o plist com o novo dia/hora.
      try {
        await installSchedule(next);
      } catch (e) {
        setError(String(e));
      }
    } else {
      await persist(next);
    }
  };

  const submitPattern = async () => {
    const p = newPattern.trim();
    if (!p) return;
    try {
      const patterns = await addIgnorePattern(p);
      onConfigChange({ ...config, ignorePatterns: patterns });
    } catch (e) {
      setError(String(e));
    }
    setNewPattern("");
  };

  const removePattern = async (p: string) => {
    try {
      const patterns = await removeIgnorePattern(p);
      onConfigChange({ ...config, ignorePatterns: patterns });
    } catch (e) {
      setError(String(e));
    }
  };

  const toggleCategory = async (id: CategoryKind, enabled: boolean) => {
    const current = config.categories;
    const next = enabled ? [...current, id] : current.filter((c) => c !== id);
    // Nunca deixa o scan sem nenhuma categoria.
    if (next.length === 0) return;
    await persist({ ...config, categories: next });
  };

  return (
    <div className="h-full overflow-y-auto">
      <div className="mx-auto flex min-h-full w-full max-w-xl flex-col gap-2.5 px-6 py-4">
      <div className="flex shrink-0 items-center gap-3">
        <Button variant="ghost" size="icon" onClick={onBack} aria-label="Voltar">
          <ArrowLeft className="h-4 w-4" />
        </Button>
        <div className="min-w-0 flex-1">
          <h1 className="text-lg font-bold tracking-tight">Configurações</h1>
          <p className="text-xs text-muted-foreground">Aplicadas aos próximos escaneamentos.</p>
        </div>
        <ThemeToggle />
      </div>

      {error && (
        <div className="shrink-0 rounded-lg border border-destructive/40 bg-destructive/10 px-3 py-2 text-xs text-destructive">
          {error}
        </div>
      )}

      {/* Agendamento semanal */}
      <div className="glass shrink-0 rounded-2xl border p-3.5">
        <div className="flex items-center justify-between gap-3">
          <div className="flex items-center gap-2 text-sm font-medium">
            <CalendarClock className="h-4 w-4 text-muted-foreground" />
            Limpeza agendada
            {busy && <Loader2 className="h-3.5 w-3.5 animate-spin text-muted-foreground" />}
          </div>
          <Switch
            checked={config.schedule.enabled}
            onCheckedChange={toggleSchedule}
            disabled={busy}
            aria-label="Ativar limpeza agendada"
          />
        </div>

        {config.schedule.enabled && (
          <div className="mt-3 space-y-2.5 border-t border-border/60 pt-3">
            <div className="flex items-center gap-2 text-xs">
              <span className="text-muted-foreground">Toda</span>
              <select
                value={config.schedule.weekday}
                onChange={(e) => setScheduleField("weekday", Number(e.target.value))}
                className="rounded-md border border-input bg-transparent px-2 py-1 text-xs focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                aria-label="Dia da semana"
              >
                {WEEKDAYS.map((d, i) => (
                  <option key={d} value={i}>
                    {d}
                  </option>
                ))}
              </select>
              <span className="text-muted-foreground">às</span>
              <input
                type="number"
                min={0}
                max={23}
                value={config.schedule.hour}
                onChange={(e) =>
                  setScheduleField("hour", Math.max(0, Math.min(23, Number(e.target.value))))
                }
                className="w-14 rounded-md border border-input bg-transparent px-2 py-1 text-center text-xs focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                aria-label="Hora do dia"
              />
              <span className="text-muted-foreground">h</span>
            </div>

            <div className="grid grid-cols-2 gap-2">
              <ModeCard
                active={config.schedule.mode === "notify"}
                onClick={() => setScheduleField("mode", "notify")}
                icon={<Bell className="h-3.5 w-3.5" />}
                title="Com aprovação"
                description="Escaneia e notifica; você aprova no app"
              />
              <ModeCard
                active={config.schedule.mode === "auto-safe"}
                onClick={() => setScheduleField("mode", "auto-safe")}
                icon={<BellRing className="h-3.5 w-3.5" />}
                title="Automática"
                description="Limpa só itens seguros (lixeira)"
              />
            </div>

            <p className="text-[11px] text-muted-foreground">
              {status?.installed
                ? "Agent instalado no macOS (LaunchAgent). Rodará mesmo com o app fechado."
                : "Instalando…"}
            </p>
          </div>
        )}
      </div>

      {/* Categorias do scan */}
      <div className="glass shrink-0 rounded-2xl border p-3.5">
        <div className="flex items-center gap-2 text-sm font-medium">
          <ListChecks className="h-4 w-4 text-muted-foreground" />
          Categorias do scan
        </div>
        <p className="mt-0.5 text-[11px] text-muted-foreground">
          O que procurar a cada escaneamento. Categorias lentas ficam fora do padrão.
        </p>
        <div className="mt-2.5 grid grid-cols-2 gap-x-3 gap-y-2">
          {categories.map((c) => {
            const enabled = config.categories.includes(c.id);
            const isLastEnabled = enabled && config.categories.length === 1;
            return (
              <div key={c.id} className="flex items-center justify-between gap-2">
                <span className="min-w-0 truncate text-xs" title={c.description}>
                  {c.title}
                  {c.optIn && (
                    <span className="ml-1 text-[10px] text-muted-foreground">(lento)</span>
                  )}
                </span>
                <Switch
                  checked={enabled}
                  disabled={isLastEnabled}
                  onCheckedChange={(v) => toggleCategory(c.id, v)}
                  aria-label={`Categoria ${c.title}`}
                  className="scale-90"
                />
              </div>
            );
          })}
        </div>
      </div>

      {/* Limiares */}
      <div className="glass shrink-0 rounded-2xl border p-3.5">
        <div className="grid grid-cols-2 gap-4">
          <div>
            <SettingRow
              label="Arquivos grandes"
              description="Tamanho mínimo"
              value={`${config.largeFileMb} MB`}
            />
            <Slider
              value={[config.largeFileMb]}
              min={50}
              max={5000}
              step={50}
              onValueChange={([v]) => onConfigChange({ ...config, largeFileMb: v })}
              onValueCommit={() => persist(config)}
              aria-label="Limiar de arquivos grandes em MB"
              className="mt-2"
            />
          </div>
          <div>
            <SettingRow
              label="Arquivos antigos"
              description="Dias sem acesso"
              value={`${config.oldFileDays} dias`}
            />
            <Slider
              value={[config.oldFileDays]}
              min={30}
              max={1825}
              step={30}
              onValueChange={([v]) => onConfigChange({ ...config, oldFileDays: v })}
              onValueCommit={() => persist(config)}
              aria-label="Idade mínima de arquivos antigos em dias"
              className="mt-2"
            />
          </div>
        </div>
      </div>

      {/* Ignorados */}
      <div className="glass flex min-h-[11rem] flex-1 flex-col rounded-2xl border p-3.5">
        <div className="flex items-center gap-2 text-sm font-medium">
          <FolderX className="h-4 w-4 text-muted-foreground" />
          Ignorados
        </div>
        <p className="mt-0.5 text-[11px] text-muted-foreground">
          Padrões glob excluídos de todo scan (ex.: <code>**/.venv</code>,{" "}
          <code>~/projeto/**</code>). Também dá para ignorar um achado direto na tela de
          resultados.
        </p>
        <div className="mt-2 flex shrink-0 gap-2">
          <input
            value={newPattern}
            onChange={(e) => setNewPattern(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && submitPattern()}
            placeholder="~/projetos-importantes/**"
            className="min-w-0 flex-1 rounded-md border border-input bg-transparent px-2.5 py-1.5 font-mono text-xs placeholder:text-muted-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
            aria-label="Novo padrão a ignorar"
          />
          <Button size="sm" variant="secondary" onClick={submitPattern} disabled={!newPattern.trim()}>
            Adicionar
          </Button>
        </div>
        <div className="mt-2 min-h-0 flex-1 overflow-y-auto">
          {config.ignorePatterns.length === 0 ? (
            <p className="py-3 text-center text-xs text-muted-foreground">
              Nenhum padrão — tudo é varrido.
            </p>
          ) : (
            <ul className="space-y-1">
              {config.ignorePatterns.map((p) => (
                <li
                  key={p}
                  className="group flex items-center gap-2 rounded-md bg-secondary/50 px-2.5 py-1.5"
                >
                  <code className="min-w-0 flex-1 truncate text-xs">{p}</code>
                  <button
                    onClick={() => removePattern(p)}
                    className="shrink-0 rounded p-0.5 text-muted-foreground opacity-0 transition-opacity hover:text-foreground group-hover:opacity-100"
                    aria-label={`Remover padrão ${p}`}
                  >
                    <X className="h-3.5 w-3.5" />
                  </button>
                </li>
              ))}
            </ul>
          )}
        </div>
      </div>

      <p className="flex shrink-0 items-center justify-center gap-1.5 pb-1 text-center text-[11px] text-muted-foreground">
        <Sparkles className="h-3 w-3" />
        Fucking Honest Disk Cleaner — nada é removido sem a sua confirmação.
      </p>
      </div>
    </div>
  );
}

function SettingRow({
  label,
  description,
  value,
}: {
  label: string;
  description: string;
  value: string;
}) {
  return (
    <div className="flex items-baseline justify-between gap-3">
      <div>
        <div className="text-sm font-medium">{label}</div>
        <div className="text-[11px] text-muted-foreground">{description}</div>
      </div>
      <span className="tabular shrink-0 text-sm font-medium text-primary">{value}</span>
    </div>
  );
}

function ModeCard({
  active,
  onClick,
  icon,
  title,
  description,
}: {
  active: boolean;
  onClick: () => void;
  icon: React.ReactNode;
  title: string;
  description: string;
}) {
  return (
    <button
      onClick={onClick}
      className={cn(
        "flex flex-col items-start gap-0.5 rounded-lg border p-2.5 text-left transition-colors",
        active
          ? "border-primary/50 bg-primary/10"
          : "border-border/60 bg-secondary/30 hover:bg-secondary/60",
      )}
    >
      <span className={cn("flex items-center gap-1.5 text-xs font-medium", active && "text-primary")}>
        {icon}
        {title}
      </span>
      <span className="text-[11px] text-muted-foreground">{description}</span>
    </button>
  );
}
