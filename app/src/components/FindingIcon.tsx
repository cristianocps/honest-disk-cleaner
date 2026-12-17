import {
  SiNodedotjs,
  SiRust,
  SiPython,
  SiCocoapods,
  SiXcode,
  SiGradle,
  SiDart,
  SiPhp,
  SiZig,
  SiNpm,
  SiYarn,
  SiPnpm,
  SiPypi,
  SiUv,
  SiPoetry,
  SiGo,
  SiApachemaven,
  SiNuget,
  SiRubygems,
  SiComposer,
  SiHomebrew,
  SiDeno,
  SiBun,
  SiLinux,
} from "@icons-pack/react-simple-icons";
import {
  AppWindow,
  Boxes,
  Clock,
  Container,
  Copy,
  FileClock,
  FileStack,
  FolderCode,
  HardDrive,
  History,
  Layers,
  Package,
  ScrollText,
  Terminal,
  Trash2,
} from "lucide-react";
import type { CategoryKind, Finding } from "@/lib/types";
import { cn } from "@/lib/utils";

type IconRenderer = (props: { className?: string; style?: React.CSSProperties }) => React.ReactNode;

/** Ícones de marca por `Finding.kind` (id estável vindo do core). */
const BRAND_ICONS: Record<string, { icon: React.ComponentType<{ size?: number; color?: string }>; color: string }> = {
  // Dev-artifacts
  "node-modules": { icon: SiNodedotjs, color: "#5FA04E" },
  "rust-target": { icon: SiRust, color: "#DEA584" },
  "python-venv": { icon: SiPython, color: "#3776AB" },
  "python-bytecode": { icon: SiPython, color: "#3776AB" },
  "python-tool-cache": { icon: SiPython, color: "#3776AB" },
  cocoapods: { icon: SiCocoapods, color: "#EE3322" },
  "xcode-derived-data": { icon: SiXcode, color: "#147EFB" },
  "gradle-project-cache": { icon: SiGradle, color: "#6AA3C1" },
  "dart-tool": { icon: SiDart, color: "#0175C2" },
  "php-vendor": { icon: SiPhp, color: "#777BB4" },
  "zig-build": { icon: SiZig, color: "#F7A41D" },
  // Caches de gerenciadores de pacotes
  "npm-cache": { icon: SiNpm, color: "#CB3837" },
  "yarn-cache": { icon: SiYarn, color: "#2C8EBB" },
  "pnpm-store": { icon: SiPnpm, color: "#F69220" },
  "pip-cache": { icon: SiPypi, color: "#3775A9" },
  "uv-cache": { icon: SiUv, color: "#DE5FE9" },
  "poetry-cache": { icon: SiPoetry, color: "#60A5FA" },
  "cargo-registry": { icon: SiRust, color: "#DEA584" },
  "cargo-git-cache": { icon: SiRust, color: "#DEA584" },
  "rustc-cache": { icon: SiRust, color: "#DEA584" },
  "go-mod-cache": { icon: SiGo, color: "#00ADD8" },
  "maven-repository": { icon: SiApachemaven, color: "#C71A36" },
  "gradle-cache": { icon: SiGradle, color: "#6AA3C1" },
  "nuget-cache": { icon: SiNuget, color: "#004880" },
  "gem-cache": { icon: SiRubygems, color: "#E9573F" },
  "composer-cache": { icon: SiComposer, color: "#885630" },
  "homebrew-cache": { icon: SiHomebrew, color: "#FBB040" },
  "deno-cache": { icon: SiDeno, color: "#70FFAF" },
  "bun-cache": { icon: SiBun, color: "#D4A017" },
  // WSL
  "wsl-apt-cache": { icon: SiLinux, color: "#FCC624" },
};

/** Ícones lucide para kinds sem marca e fallback por categoria. */
const GENERIC_KIND_ICONS: Record<string, IconRenderer> = {
  "frontend-build": (p) => <FileStack {...p} />,
  "ivy-cache": (p) => <Package {...p} />,
  "app-caches": (p) => <AppWindow {...p} />,
  "app-logs": (p) => <ScrollText {...p} />,
  "temp-files": (p) => <FileClock {...p} />,
  trash: (p) => <Trash2 {...p} />,
  "large-file": (p) => <FileStack {...p} />,
  "old-file": (p) => <History {...p} />,
  duplicate: (p) => <Copy {...p} />,
  // Containers (Docker/Podman) — cache de build, imagens, containers parados
  "container-build-cache": (p) => <Layers {...p} />,
  "container-images": (p) => <Boxes {...p} />,
  "container-stopped": (p) => <Container {...p} />,
  "wsl-user-cache": (p) => <Terminal {...p} />,
};

const CATEGORY_FALLBACK: Record<CategoryKind, IconRenderer> = {
  "dev-artifacts": (p) => <FolderCode {...p} />,
  "package-caches": (p) => <Package {...p} />,
  "system-caches": (p) => <HardDrive {...p} />,
  trash: (p) => <Trash2 {...p} />,
  "large-files": (p) => <FileStack {...p} />,
  "old-files": (p) => <Clock {...p} />,
  duplicates: (p) => <Copy {...p} />,
  containers: (p) => <Container {...p} />,
  wsl: (p) => <Terminal {...p} />,
};

/**
 * Ícone de um achado: marca do ecossistema quando o `kind` é conhecido,
 * senão um genérico por categoria. Cores de marca fixas (legíveis nos dois temas).
 */
export function FindingIcon({
  finding,
  className,
}: {
  finding: Pick<Finding, "kind" | "category">;
  className?: string;
}) {
  const kind = finding.kind ?? undefined;
  if (kind) {
    const brand = BRAND_ICONS[kind];
    if (brand) {
      const Brand = brand.icon;
      return (
        <span className={cn("flex shrink-0 items-center justify-center", className)} aria-hidden>
          <Brand size={15} color={brand.color} />
        </span>
      );
    }
    const generic = GENERIC_KIND_ICONS[kind];
    if (generic) {
      return generic({ className: cn("h-4 w-4 shrink-0 text-muted-foreground", className) });
    }
  }
  return CATEGORY_FALLBACK[finding.category]({
    className: cn("h-4 w-4 shrink-0 text-muted-foreground", className),
  });
}
