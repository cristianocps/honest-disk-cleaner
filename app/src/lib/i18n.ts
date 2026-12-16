import i18n from "i18next";
import LanguageDetector from "i18next-browser-languagedetector";
import { initReactI18next } from "react-i18next";

import de from "@/locales/de.json";
import en from "@/locales/en.json";
import es from "@/locales/es.json";
import fr from "@/locales/fr.json";
import it from "@/locales/it.json";
import ja from "@/locales/ja.json";
import ptBR from "@/locales/pt-BR.json";
import zhCN from "@/locales/zh-CN.json";

export const SUPPORTED_LANGUAGES = [
  { id: "pt-BR", label: "Português (Brasil)" },
  { id: "en", label: "English" },
  { id: "es", label: "Español" },
  { id: "de", label: "Deutsch" },
  { id: "fr", label: "Français" },
  { id: "it", label: "Italiano" },
  { id: "ja", label: "日本語" },
  { id: "zh-CN", label: "简体中文" },
] as const;

export type LanguageId = (typeof SUPPORTED_LANGUAGES)[number]["id"];

export const LANGUAGE_STORAGE_KEY = "hdc-language";

void i18n
  .use(LanguageDetector)
  .use(initReactI18next)
  .init({
    resources: {
      "pt-BR": { translation: ptBR },
      en: { translation: en },
      es: { translation: es },
      de: { translation: de },
      fr: { translation: fr },
      it: { translation: it },
      ja: { translation: ja },
      "zh-CN": { translation: zhCN },
    },
    supportedLngs: ["pt-BR", "en", "es", "de", "fr", "it", "ja", "zh-CN"],
    // NÃO usar nonExplicitSupportedLngs: no i18next 27 ele quebra a resolução
    // de chaves (t() retorna a chave crua). Códigos não-explícitos (pt, zh-TW…)
    // já são cobertos pelo fallbackLng abaixo.
    fallbackLng: {
      pt: ["pt-BR"],
      zh: ["zh-CN"],
      "zh-Hans": ["zh-CN"],
      "zh-Hant": ["zh-CN"],
      "zh-TW": ["zh-CN"],
      "zh-HK": ["zh-CN"],
      default: ["pt-BR"],
    },
    detection: {
      order: ["localStorage", "navigator"],
      lookupLocalStorage: LANGUAGE_STORAGE_KEY,
      caches: ["localStorage"],
    },
    interpolation: { escapeValue: false },
    returnNull: false,
  });

i18n.on("languageChanged", (lng) => {
  document.documentElement.lang = lng;
});

/** Aplica a preferência persistida na config do app (ou re-detecta do sistema). */
export async function applyLocalePreference(locale: string | null | undefined): Promise<void> {
  if (locale) {
    localStorage.setItem(LANGUAGE_STORAGE_KEY, locale);
    await i18n.changeLanguage(locale);
    return;
  }
  localStorage.removeItem(LANGUAGE_STORAGE_KEY);
  const detected = i18n.services.languageDetector?.detect();
  const lng = Array.isArray(detected) ? detected[0] : detected;
  await i18n.changeLanguage(typeof lng === "string" ? lng : undefined);
}

export default i18n;
