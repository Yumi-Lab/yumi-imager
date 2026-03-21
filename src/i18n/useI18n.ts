import { useState, useCallback, useMemo } from "react";
import en from "./en.json";
import fr from "./fr.json";

type Translations = Record<string, unknown>;

const locales: Record<string, Translations> = { en, fr };

function getNestedValue(obj: Translations, path: string): string {
  const keys = path.split(".");
  let current: unknown = obj;
  for (const key of keys) {
    if (current === null || current === undefined || typeof current !== "object") {
      return path;
    }
    current = (current as Record<string, unknown>)[key];
  }
  return typeof current === "string" ? current : path;
}

function detectLocale(): string {
  const nav = navigator.language.split("-")[0];
  return nav in locales ? nav : "en";
}

export function useI18n() {
  const [locale, setLocale] = useState<string>(detectLocale);

  const t = useCallback(
    (key: string): string => {
      const translations = locales[locale] ?? locales.en;
      const value = getNestedValue(translations as Translations, key);
      if (value === key && locale !== "en") {
        return getNestedValue(locales.en as Translations, key);
      }
      return value;
    },
    [locale],
  );

  const availableLocales = useMemo(() => Object.keys(locales), []);

  return { t, locale, setLocale, availableLocales };
}
