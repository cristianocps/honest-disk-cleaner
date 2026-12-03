import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}

/** Formata bytes em unidades binárias legíveis. */
export function formatBytes(bytes: number, decimals = 1): string {
  if (!bytes || bytes < 0) return "0 B";
  const k = 1024;
  const units = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
  const i = Math.min(Math.floor(Math.log(bytes) / Math.log(k)), units.length - 1);
  const value = bytes / Math.pow(k, i);
  return `${value.toFixed(value >= 100 || i === 0 ? 0 : decimals)} ${units[i]}`;
}

/** Encurta um caminho para exibição (~ no lugar da home). */
export function shortenPath(path: string, max = 60): string {
  const home = path.match(/^\/(?:Users|home)\/[^/]+/)?.[0];
  let display = home ? path.replace(home, "~") : path;
  if (display.length <= max) return display;
  const parts = display.split("/");
  while (parts.length > 3 && display.length > max) {
    parts.splice(1, 1);
    display = parts.join("/").replace("//", "/…/");
    if (!display.includes("…")) display = parts.join("/…/");
  }
  return display.length <= max ? display : "…" + display.slice(-max);
}
