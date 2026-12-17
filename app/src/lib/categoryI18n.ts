import type { TFunction } from "i18next";

import type { Finding } from "@/lib/types";

/**
 * Títulos/descrições de categorias e razões de achados chegam do backend em pt-BR.
 * Estes helpers traduzem pela chave estável (id/kind), caindo na string do
 * backend quando não há tradução — o que preserva o comportamento atual.
 */

/** Aceita CategoryInfo (`id`) ou CategoryMeta (`kind`). */
function catId(cat: { id?: string; kind?: string }): string {
  return cat.id ?? cat.kind ?? "";
}

export function categoryTitle(
  cat: { id?: string; kind?: string; title: string },
  t: TFunction,
): string {
  return t(`categories.${catId(cat)}.title`, { defaultValue: cat.title });
}

export function categoryDescription(
  cat: { id?: string; kind?: string; description: string },
  t: TFunction,
): string {
  return t(`categories.${catId(cat)}.description`, { defaultValue: cat.description });
}

/** Razão localizada de um achado, quando o `kind` é conhecido. */
export function findingReason(f: Finding, t: TFunction): string {
  switch (f.kind) {
    case "large-file": {
      // Backend: "arquivo com X (limite: Y)" — re-renderiza localizado.
      const m = /^arquivo com (.+) \(limite: (.+)\)$/.exec(f.reason);
      return m ? t("reasons.large-file", { size: m[1], limit: m[2] }) : f.reason;
    }
    case "old-file": {
      // Backend: "sem acesso há mais de N dias"
      const m = /(\d+)/.exec(f.reason);
      return m ? t("reasons.old-file", { days: m[1] }) : f.reason;
    }
    case "duplicate": {
      // Backend: "grupo de N arquivos idênticos"
      const m = /(\d+)/.exec(f.reason);
      return m ? t("reasons.duplicate", { count: Number(m[1]) }) : f.reason;
    }
    case "container-build-cache":
    case "container-images":
    case "container-stopped": {
      // Backend: "… do <runtime> …" — extrai o nome do runtime (docker/podman).
      const m = /\bdo (\S+)/.exec(f.reason);
      return m ? t(`reasons.${f.kind}`, { runtime: m[1] }) : f.reason;
    }
    case "wsl-user-cache":
    case "wsl-apt-cache": {
      // Backend: '… da distro WSL "<distro>" …'
      const m = /distro WSL "(.+)"/.exec(f.reason);
      return m ? t(`reasons.${f.kind}`, { distro: m[1] }) : f.reason;
    }
    default:
      return f.kind ? t(`reasons.${f.kind}`, { defaultValue: f.reason }) : f.reason;
  }
}
