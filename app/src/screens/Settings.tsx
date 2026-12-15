import { useEffect, useState } from "react";
import { Trans, useTranslation } from "react-i18next";
import {
  ArrowLeft,
  Bell,
  BellRing,
  CalendarClock,
  FolderX,
  Languages,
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
  isMasBuild,
  removeIgnorePattern,
  saveConfig,
  uninstallSchedule,
} from "@/lib/ipc";
import type { AppConfig, CategoryInfo, CategoryKind, ScheduleStatus } from "@/lib/types";
import { SUPPORTED_LANGUAGES, applyLocalePreference } from "@/lib/i18n";
import { categoryDescription, categoryTitle } from "@/lib/categoryI18n";
import { cn } from "@/lib/utils";
import { Button } from "@/components/ui/button";
import { Slider } from "@/components/ui/slider";
import { Switch } from "@/components/ui/switch";
import { ThemeToggle } from "@/components/ThemeToggle";

export function SettingsScreen({
  config,
  onConfigChange,
  onBack,
}: {
  config: AppConfig;
  onConfigChange: (next: AppConfig) => void;
  onBack: () => void;
}) {
  const { t } = useTranslation();
  const [status, setStatus] = useState<ScheduleStatus | null>(null);
  const [categories, setCategories] = useState<CategoryInfo[]>([]);
  const [mas, setMas] = useState(false);
  const [busy, setBusy] = useState(false);
  const [newPattern, setNewPattern] = useState("");
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    getScheduleStatus().then(setStatus).catch(() => setStatus(null));
    getCategories().then(setCategories).catch(() => setCategories([]));
    isMasBuild().then(setMas).catch(() => {});
  }, []);

  const persist = async (next: AppConfig) => {
    onConfigChange(next);
    try {
      await saveConfig(next);
    } catch (e) {
      setError(String(e));
    }
  };

  const changeLocale = async (value: string) => {
    const locale = value === "system" ? null : value;
    try {
      await applyLocalePreference(locale);
    } catch {
      // mantém o idioma atual se a detecção falhar
    }
    await persist({ ...config, locale });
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
        <Button variant="ghost" size="icon" onClick={onBack} aria-label={t("common.back")}>
          <ArrowLeft className="h-4 w-4" />
        </Button>
        <div className="min-w-0 flex-1">
          <h1 className="text-lg font-bold tracking-tight">{t("settings.title")}</h1>
          <p className="text-xs text-muted-foreground">{t("settings.subtitle")}</p>
        </div>
        <ThemeToggle />
      </div>

      {error && (
        <div className="shrink-0 rounded-lg border border-destructive/40 bg-destructive/10 px-3 py-2 text-xs text-destructive">
          {error}
        </div>
      )}

      {/* Idioma */}
      <div className="glass shrink-0 rounded-2xl border p-3.5">
        <div className="flex items-center justify-between gap-3">
          <div className="flex items-center gap-2 text-sm font-medium">
            <Languages className="h-4 w-4 text-muted-foreground" />
            {t("settings.language")}
          </div>
          <select
            value={config.locale ?? "system"}
            onChange={(e) => changeLocale(e.target.value)}
            className="rounded-md border border-input bg-transparent px-2 py-1 text-xs focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
            aria-label={t("settings.languageDesc")}
          >
            <option value="system">{t("settings.languageSystem")}</option>
            {SUPPORTED_LANGUAGES.map((l) => (
              <option key={l.id} value={l.id}>
                {l.label}
              </option>
            ))}
          </select>
        </div>
      </div>

      {/* Agendamento semanal (indisponível na versão da Mac App Store) */}
      {!mas && (
      <div className="glass shrink-0 rounded-2xl border p-3.5">
        <div className="flex items-center justify-between gap-3">
          <div className="flex items-center gap-2 text-sm font-medium">
            <CalendarClock className="h-4 w-4 text-muted-foreground" />
            {t("settings.schedule")}
            {busy && <Loader2 className="h-3.5 w-3.5 animate-spin text-muted-foreground" />}
          </div>
          <Switch
            checked={config.schedule.enabled}
            onCheckedChange={toggleSchedule}
            disabled={busy}
            aria-label={t("settings.scheduleToggleAria")}
          />
        </div>

        {config.schedule.enabled && (
          <div className="mt-3 space-y-2.5 border-t border-border/60 pt-3">
            <div className="flex items-center gap-2 text-xs">
              <span className="text-muted-foreground">{t("settings.every")}</span>
              <select
                value={config.schedule.weekday}
                onChange={(e) => setScheduleField("weekday", Number(e.target.value))}
                className="rounded-md border border-input bg-transparent px-2 py-1 text-xs focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                aria-label={t("settings.weekdayAria")}
              >
                {[0, 1, 2, 3, 4, 5, 6].map((i) => (
                  <option key={i} value={i}>
                    {t(`weekdays.${i}`)}
                  </option>
                ))}
              </select>
              <span className="text-muted-foreground">{t("settings.at")}</span>
              <input
                type="number"
                min={0}
                max={23}
                value={config.schedule.hour}
                onChange={(e) =>
                  setScheduleField("hour", Math.max(0, Math.min(23, Number(e.target.value))))
                }
                className="w-14 rounded-md border border-input bg-transparent px-2 py-1 text-center text-xs focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                aria-label={t("settings.hourAria")}
              />
              <span className="text-muted-foreground">{t("settings.hourSuffix")}</span>
            </div>

            <div className="grid grid-cols-2 gap-2">
              <ModeCard
                active={config.schedule.mode === "notify"}
                onClick={() => setScheduleField("mode", "notify")}
                icon={<Bell className="h-3.5 w-3.5" />}
                title={t("settings.modeNotify")}
                description={t("settings.modeNotifyDesc")}
              />
              <ModeCard
                active={config.schedule.mode === "auto-safe"}
                onClick={() => setScheduleField("mode", "auto-safe")}
                icon={<BellRing className="h-3.5 w-3.5" />}
                title={t("settings.modeAuto")}
                description={t("settings.modeAutoDesc")}
              />
            </div>

            <p className="text-[11px] text-muted-foreground">
              {status?.installed ? t("settings.agentInstalled") : t("settings.agentInstalling")}
            </p>
          </div>
        )}
      </div>
      )}

      {/* Categorias do scan */}
      <div className="glass shrink-0 rounded-2xl border p-3.5">
        <div className="flex items-center gap-2 text-sm font-medium">
          <ListChecks className="h-4 w-4 text-muted-foreground" />
          {t("settings.categoriesTitle")}
        </div>
        <p className="mt-0.5 text-[11px] text-muted-foreground">
          {t("settings.categoriesDesc")}
        </p>
        <div className="mt-2.5 grid grid-cols-2 gap-x-3 gap-y-2">
          {categories.map((c) => {
            const enabled = config.categories.includes(c.id);
            const isLastEnabled = enabled && config.categories.length === 1;
            const title = categoryTitle(c, t);
            return (
              <div key={c.id} className="flex items-center justify-between gap-2">
                <span
                  className="min-w-0 truncate text-xs"
                  title={categoryDescription(c, t)}
                >
                  {title}
                  {c.optIn && (
                    <span className="ml-1 text-[10px] text-muted-foreground">
                      {t("settings.slowBadge")}
                    </span>
                  )}
                </span>
                <Switch
                  checked={enabled}
                  disabled={isLastEnabled}
                  onCheckedChange={(v) => toggleCategory(c.id, v)}
                  aria-label={t("settings.categoryAria", { title })}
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
              label={t("settings.largeFiles")}
              description={t("settings.minSize")}
              value={`${config.largeFileMb} MB`}
            />
            <Slider
              value={[config.largeFileMb]}
              min={50}
              max={5000}
              step={50}
              onValueChange={([v]) => onConfigChange({ ...config, largeFileMb: v })}
              onValueCommit={() => persist(config)}
              aria-label={t("settings.largeAria")}
              className="mt-2"
            />
          </div>
          <div>
            <SettingRow
              label={t("settings.oldFiles")}
              description={t("settings.daysNoAccess")}
              value={t("settings.daysValue", { count: config.oldFileDays })}
            />
            <Slider
              value={[config.oldFileDays]}
              min={30}
              max={1825}
              step={30}
              onValueChange={([v]) => onConfigChange({ ...config, oldFileDays: v })}
              onValueCommit={() => persist(config)}
              aria-label={t("settings.oldAria")}
              className="mt-2"
            />
          </div>
        </div>
      </div>

      {/* Ignorados */}
      <div className="glass flex min-h-[11rem] flex-1 flex-col rounded-2xl border p-3.5">
        <div className="flex items-center gap-2 text-sm font-medium">
          <FolderX className="h-4 w-4 text-muted-foreground" />
          {t("settings.ignoredTitle")}
        </div>
        <p className="mt-0.5 text-[11px] text-muted-foreground">
          <Trans
            i18nKey="settings.ignoredDesc"
            components={{
              c1: <code />,
              c2: <code />,
            }}
          />
        </p>
        <div className="mt-2 flex shrink-0 gap-2">
          <input
            value={newPattern}
            onChange={(e) => setNewPattern(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && submitPattern()}
            placeholder="~/projetos-importantes/**"
            className="min-w-0 flex-1 rounded-md border border-input bg-transparent px-2.5 py-1.5 font-mono text-xs placeholder:text-muted-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
            aria-label={t("settings.newPatternAria")}
          />
          <Button size="sm" variant="secondary" onClick={submitPattern} disabled={!newPattern.trim()}>
            {t("settings.add")}
          </Button>
        </div>
        <div className="mt-2 min-h-0 flex-1 overflow-y-auto">
          {config.ignorePatterns.length === 0 ? (
            <p className="py-3 text-center text-xs text-muted-foreground">
              {t("settings.noPatterns")}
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
                    aria-label={t("settings.removePatternAria", { pattern: p })}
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
        {mas ? "Honest Disk Cleaner" : "Fucking Honest Disk Cleaner"} — {t("settings.footer")}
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
