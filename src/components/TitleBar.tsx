import { useEffect, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  Check,
  ChevronDown,
  ChevronRight,
  Globe2,
  Minimize2,
  Minus,
  Moon,
  Settings,
  Square,
  Sun,
  X,
} from "lucide-react";

import { LOCALES, useI18n } from "../i18n";
import { IconButton, Logo } from "./ui";

function windowAction(action: () => Promise<unknown>) {
  action().catch(() => {
    // Ignore failures when running outside the Tauri shell.
  });
}

export function TitleBar({
  dark,
  onToggleTheme,
  lang,
  onLanguageChange,
  onOpenSettings,
  currentLabel,
}: {
  dark: boolean;
  onToggleTheme: () => void;
  lang: string;
  onLanguageChange: (code: string) => void;
  onOpenSettings: () => void;
  currentLabel: string;
}) {
  const { t } = useI18n();
  const [maximized, setMaximized] = useState(false);
  const [langOpen, setLangOpen] = useState(false);
  const langRef = useRef<HTMLDivElement | null>(null);
  const currentLocale = LOCALES.find((locale) => locale.code === lang);

  useEffect(() => {
    if (!langOpen) return;
    const onDown = (event: MouseEvent) => {
      if (langRef.current && !langRef.current.contains(event.target as Node)) {
        setLangOpen(false);
      }
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setLangOpen(false);
    };
    window.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
    };
  }, [langOpen]);

  useEffect(() => {
    let disposed = false;
    const appWindow = getCurrentWindow();
    appWindow
      .isMaximized()
      .then((value) => {
        if (!disposed) setMaximized(value);
      })
      .catch(() => undefined);
    const unlisten = appWindow.onResized(() => {
      appWindow
        .isMaximized()
        .then((value) => {
          if (!disposed) setMaximized(value);
        })
        .catch(() => undefined);
    });
    return () => {
      disposed = true;
      unlisten.then((fn) => fn()).catch(() => undefined);
    };
  }, []);

  const appWindow = getCurrentWindow();

  return (
    <header
      className="titlebar"
      data-tauri-drag-region
      onDoubleClick={() => windowAction(() => appWindow.toggleMaximize())}
    >
      <div className="titlebar-brand" data-tauri-drag-region>
        <Logo size={22} />
        <span className="brand-name" data-tauri-drag-region>
          {t("app.name")}
        </span>
      </div>

      <div className="titlebar-crumbs" data-tauri-drag-region>
        <span className="crumb-muted">{t("titlebar.editor")}</span>
        <ChevronRight size={12} className="crumb-sep" />
        <span className="crumb-current">{currentLabel}</span>
      </div>

      <div className="titlebar-spacer" data-tauri-drag-region />

      <div className="titlebar-actions">
        <div className="lang-select" ref={langRef}>
          <button
            type="button"
            className={`lang-trigger ${langOpen ? "is-open" : ""}`}
            title={t("titlebar.language")}
            aria-haspopup="listbox"
            aria-expanded={langOpen}
            onClick={() => setLangOpen((open) => !open)}
          >
            <Globe2 size={14} className="lang-icon" />
            <span className="lang-label">
              {currentLocale?.label ?? lang}
            </span>
            <ChevronDown size={12} className="lang-chevron" />
          </button>
          {langOpen ? (
            <div className="lang-menu" role="listbox">
              {LOCALES.map((locale) => (
                <button
                  key={locale.code}
                  type="button"
                  role="option"
                  aria-selected={locale.code === lang}
                  className={`lang-option ${
                    locale.code === lang ? "is-active" : ""
                  }`}
                  onClick={() => {
                    onLanguageChange(locale.code);
                    setLangOpen(false);
                  }}
                >
                  <span>{locale.label}</span>
                  {locale.code === lang ? <Check size={13} /> : null}
                </button>
              ))}
            </div>
          ) : null}
        </div>

        <IconButton
          title={t("titlebar.theme")}
          className="title-icon"
          onClick={onToggleTheme}
        >
          {dark ? <Sun size={16} /> : <Moon size={16} />}
        </IconButton>

        <IconButton
          title={t("nav.settings")}
          className="title-icon"
          onClick={onOpenSettings}
        >
          <Settings size={16} />
        </IconButton>

        <span className="titlebar-divider" />

        <div className="window-controls">
          <button
            type="button"
            className="win-btn"
            title={t("titlebar.minimize")}
            aria-label={t("titlebar.minimize")}
            onClick={() => windowAction(() => appWindow.minimize())}
          >
            <Minus size={14} />
          </button>
          <button
            type="button"
            className="win-btn"
            title={maximized ? t("titlebar.restore") : t("titlebar.maximize")}
            aria-label={maximized ? t("titlebar.restore") : t("titlebar.maximize")}
            onClick={() => windowAction(() => appWindow.toggleMaximize())}
          >
            {maximized ? <Minimize2 size={12} /> : <Square size={11} />}
          </button>
          <button
            type="button"
            className="win-btn win-close"
            title={t("titlebar.close")}
            aria-label={t("titlebar.close")}
            onClick={() => windowAction(() => appWindow.close())}
          >
            <X size={14} />
          </button>
        </div>
      </div>
    </header>
  );
}
