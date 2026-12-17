import { useRef, useState } from "react";
import { ThemeProvider } from "@/lib/theme";
import { getConfig, isTauri } from "@/lib/ipc";
import { applyLocalePreference } from "@/lib/i18n";
import type { AppConfig, Finding, Report } from "@/lib/types";
import { WelcomeScreen } from "@/screens/Welcome";
import { ScanningScreen } from "@/screens/Scanning";
import { ResultsScreen } from "@/screens/Results";
import { ConfirmScreen } from "@/screens/Confirm";
import { SettingsScreen } from "@/screens/Settings";
import { TreemapScreen } from "@/screens/Treemap";
import { CleaningOverlay } from "@/components/CleaningOverlay";
import { useEffect } from "react";

export type Screen =
  | "welcome"
  | "scanning"
  | "results"
  | "confirm"
  | "settings"
  | "treemap";

export interface ScanConfig {
  roots: string[];
  categories: string[];
}

const defaultConfig: AppConfig = {
  schedule: { enabled: false, mode: "notify", weekday: 0, hour: 9 },
  ignorePatterns: [],
  largeFileMb: 500,
  oldFileDays: 365,
  staleProjectDays: 90,
  categories: ["dev-artifacts", "package-caches", "system-caches", "trash", "containers", "wsl"],
  locale: null,
};

export default function App() {
  const [screen, setScreen] = useState<Screen>("welcome");
  const [config, setConfig] = useState<AppConfig>(defaultConfig);
  const [scanConfig, setScanConfig] = useState<ScanConfig>({ roots: [], categories: [] });
  const [report, setReport] = useState<Report | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [freedBytes, setFreedBytes] = useState<number | null>(null);
  // Limpeza direta ("Bro, clean this sh*t"): achados a limpar com animação.
  const [autoCleaning, setAutoCleaning] = useState<Finding[] | null>(null);
  const autoCleanRef = useRef<ScanConfig | null>(null);

  useEffect(() => {
    getConfig()
      .then((cfg) => {
        setConfig(cfg);
        void applyLocalePreference(cfg.locale ?? null);
      })
      .catch(() => {});
  }, []);

  // Deep-links de demonstração (modo browser/mock): "#scan" inicia um scan
  // falso e "#settings" abre as configurações. Útil para screenshots.
  useEffect(() => {
    if (isTauri) return;
    const hash = window.location.hash;
    if (hash === "#scan") {
      beginScan({ roots: ["/Users/voce"], categories: defaultConfig.categories });
    } else if (hash === "#settings") {
      setScreen("settings");
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const beginScan = (cfg: ScanConfig) => {
    setScanConfig(cfg);
    setFreedBytes(null);
    setScreen("scanning");
  };

  const onScanDone = (r: Report) => {
    if (autoCleanRef.current) {
      // "Bro, clean this sh*t": escaneou — limpa tudo direto para a lixeira,
      // com a animação item a item do CleaningOverlay.
      autoCleanRef.current = null;
      setReport(null);
      setSelected(new Set());
      setScreen("welcome");
      setAutoCleaning(r.findings);
      return;
    }
    setReport(r);
    // Seleção padrão: itens seguros já vêm marcados.
    setSelected(new Set(r.findings.filter((f) => f.risk === "safe").map((f) => f.path)));
    setScreen("results");
  };

  const selectedFindings: Finding[] =
    report?.findings.filter((f) => selected.has(f.path)) ?? [];

  return (
    <ThemeProvider>
      <div className="app-surface relative h-full overflow-hidden text-foreground">
        {autoCleaning && (
          <CleaningOverlay
            findings={autoCleaning}
            mode="trash"
            onDone={(outcomes) => {
              setAutoCleaning(null);
              const freed = outcomes
                .filter((o) => o.ok)
                .reduce((a, o) => a + o.size_bytes, 0);
              if (freed > 0) setFreedBytes(freed);
            }}
          />
        )}
        {screen === "welcome" && (
          <WelcomeScreen
            freedBytes={freedBytes}
            config={config}
            onBegin={beginScan}
            onOpenSettings={() => setScreen("settings")}
            onOpenTreemap={() => setScreen("treemap")}
            onReviewPending={(r) => {
              setReport(r);
              setSelected(new Set(r.findings.filter((f) => f.risk === "safe").map((f) => f.path)));
              setScreen("results");
            }}
            onCleanAll={(cfg) => {
              // Escaneia e limpa tudo direto para a lixeira, sem revisão.
              autoCleanRef.current = cfg;
              beginScan(cfg);
            }}
          />
        )}
        {screen === "scanning" && (
          <ScanningScreen
            config={scanConfig}
            onDone={onScanDone}
            onCancel={() => {
              autoCleanRef.current = null;
              setScreen("welcome");
            }}
          />
        )}
        {screen === "results" && report && (
          <ResultsScreen
            report={report}
            selected={selected}
            onSelectionChange={setSelected}
            onProceed={() => setScreen("confirm")}
            onIgnore={(path) => {
              // Remove o achado ignorado da seleção e sincroniza a config.
              setSelected((prev) => {
                if (!prev.has(path)) return prev;
                const next = new Set(prev);
                next.delete(path);
                return next;
              });
              getConfig().then(setConfig).catch(() => {});
            }}
          />
        )}
        {screen === "confirm" && (
          <ConfirmScreen
            findings={selectedFindings}
            onBack={() => setScreen("results")}
            onCleaned={(outcomes) => {
              const freed = outcomes
                .filter((o) => o.ok)
                .reduce((a, o) => a + o.size_bytes, 0);
              setFreedBytes(freed);
              setReport(null);
              setSelected(new Set());
              setScreen("welcome");
            }}
          />
        )}
        {screen === "settings" && (
          <SettingsScreen
            config={config}
            onConfigChange={setConfig}
            onBack={() => setScreen("welcome")}
          />
        )}
        {screen === "treemap" && (
          <TreemapScreen onBack={() => setScreen("welcome")} />
        )}
      </div>
    </ThemeProvider>
  );
}
