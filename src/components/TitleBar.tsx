import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  ChevronRight,
  Globe2,
  Minimize2,
  Minus,
  Moon,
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
  currentLabel,
}: {
  dark: boolean;
  onToggleTheme: () => void;
  lang: string;
  onLanguageChange: (code: string) => void;
  currentLabel: string;
}) {
  const { t } = useI18n();
  const [maximized, setMaximized] = useState(false);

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
        <IconButton
          title={t("titlebar.theme")}
          className="title-icon"
          onClick={onToggleTheme}
        >
          {dark ? <Sun size={16} /> : <Moon size={16} />}
        </IconButton>

        <div className="lang-picker" title={t("titlebar.language")}>
          <Globe2 size={14} className="lang-icon" />
          <select
            value={lang}
            onChange={(event) => onLanguageChange(event.target.value)}
            aria-label={t("titlebar.language")}
          >
            {LOCALES.map((locale) => (
              <option key={locale.code} value={locale.code}>
                {locale.label}
              </option>
            ))}
          </select>
          <ChevronRight size={12} className="lang-chevron" />
        </div>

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
