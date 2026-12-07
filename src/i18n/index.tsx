import { createContext, useContext, useMemo, type ReactNode } from "react";

type LocaleMeta = { label: string; short: string };
type Messages = Record<string, unknown>;

type LocaleModule = { default: Messages & { _meta?: LocaleMeta } };

const modules = import.meta.glob("./locales/*.json", { eager: true }) as Record<
  string,
  LocaleModule
>;

type LoadedLocale = {
  code: string;
  label: string;
  short: string;
  messages: Messages;
};

const loaded: LoadedLocale[] = Object.entries(modules)
  .map(([path, module]) => {
    const code = path.split("/").pop()!.replace(/\.json$/, "");
    const meta = module.default._meta ?? { label: code, short: code };
    return {
      code,
      label: meta.label,
      short: meta.short,
      messages: module.default as Messages,
    };
  })
  .sort((a, b) => {
    if (a.code === "zh-CN") return -1;
    if (b.code === "zh-CN") return 1;
    return a.code.localeCompare(b.code);
  });

export type LocaleInfo = { code: string; label: string; short: string };

export const LOCALES: LocaleInfo[] = loaded.map(({ code, label, short }) => ({
  code,
  label,
  short,
}));

export const DEFAULT_LOCALE = "zh-CN";
const STORAGE_KEY = "curio.lang";

export function detectLocale(): string {
  try {
    const stored = window.localStorage.getItem(STORAGE_KEY);
    if (stored && loaded.some((locale) => locale.code === stored)) {
      return stored;
    }
  } catch {
    // localStorage may be unavailable in restricted contexts
  }
  const navigatorLanguage = (navigator.language || "").toLowerCase();
  const match = loaded.find((locale) =>
    navigatorLanguage.startsWith(locale.code.split("-")[0].toLowerCase()),
  );
  return match?.code ?? DEFAULT_LOCALE;
}

export function persistLocale(locale: string) {
  try {
    window.localStorage.setItem(STORAGE_KEY, locale);
  } catch {
    // ignore
  }
}

function lookup(messages: Messages, key: string): unknown {
  return key.split(".").reduce<unknown>((current, part) => {
    if (current && typeof current === "object") {
      return (current as Record<string, unknown>)[part];
    }
    return undefined;
  }, messages);
}

export type Translate = (
  key: string,
  vars?: Record<string, string | number>,
) => string;

type I18nValue = { lang: string; t: Translate };

const I18nContext = createContext<I18nValue>({
  lang: DEFAULT_LOCALE,
  t: (key) => key,
});

export function I18nProvider({
  lang,
  children,
}: {
  lang: string;
  children: ReactNode;
}) {
  const value = useMemo<I18nValue>(() => {
    const locale =
      loaded.find((item) => item.code === lang) ??
      loaded.find((item) => item.code === DEFAULT_LOCALE) ??
      loaded[0];
    const fallback =
      loaded.find((item) => item.code === DEFAULT_LOCALE) ?? loaded[0];

    const t: Translate = (key, vars) => {
      const direct = lookup(locale.messages, key);
      const raw =
        direct === undefined ? lookup(fallback.messages, key) : direct;
      let text = typeof raw === "string" ? raw : key;
      if (vars) {
        for (const [name, value] of Object.entries(vars)) {
          text = text.replaceAll(`{{${name}}}`, String(value));
        }
      }
      return text;
    };
    return { lang: locale.code, t };
  }, [lang]);

  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
}

export function useI18n(): I18nValue {
  return useContext(I18nContext);
}
