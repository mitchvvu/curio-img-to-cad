import { Check, Monitor, Moon, ShieldCheck, Sun } from "lucide-react";

import { LOCALES, useI18n } from "../i18n";
import type { ThemeMode } from "../lib/types";
import { Card, Logo, Segmented } from "./ui";

const VERSION = "1.0.0";

export function SettingsPanel({
  themeMode,
  onThemeMode,
  lang,
  onLanguage,
}: {
  themeMode: ThemeMode;
  onThemeMode: (mode: ThemeMode) => void;
  lang: string;
  onLanguage: (code: string) => void;
}) {
  const { t } = useI18n();

  return (
    <section className="settings-page">
      <header className="settings-head">
        <h1>{t("settings.title")}</h1>
        <p>{t("settings.subtitle")}</p>
      </header>

      <div className="settings-stack">
        <Card>
          <div className="settings-card-head">
            <div>
              <h3>{t("settings.appearance")}</h3>
              <p>{t("settings.appearanceDesc")}</p>
            </div>
          </div>
          <Segmented
            className="segmented-lg"
            value={themeMode}
            options={[
              {
                value: "light",
                label: (
                  <span className="seg-with-icon">
                    <Sun size={14} />
                    {t("settings.light")}
                  </span>
                ),
              },
              {
                value: "dark",
                label: (
                  <span className="seg-with-icon">
                    <Moon size={14} />
                    {t("settings.dark")}
                  </span>
                ),
              },
              {
                value: "system",
                label: (
                  <span className="seg-with-icon">
                    <Monitor size={14} />
                    {t("settings.system")}
                  </span>
                ),
              },
            ]}
            onChange={(value) => onThemeMode(value as ThemeMode)}
          />
          <div className="theme-previews">
            <button
              type="button"
              className={`theme-tile tile-light ${themeMode === "light" ? "is-active" : ""}`}
              onClick={() => onThemeMode("light")}
            >
              <span className="tile-bar" />
              <span className="tile-body">
                <span className="tile-side" />
                <span className="tile-main" />
              </span>
              <span className="tile-label">{t("settings.lightDesc")}</span>
            </button>
            <button
              type="button"
              className={`theme-tile tile-dark ${themeMode === "dark" ? "is-active" : ""}`}
              onClick={() => onThemeMode("dark")}
            >
              <span className="tile-bar" />
              <span className="tile-body">
                <span className="tile-side" />
                <span className="tile-main" />
              </span>
              <span className="tile-label">{t("settings.darkDesc")}</span>
            </button>
          </div>
        </Card>

        <Card>
          <div className="settings-card-head">
            <div>
              <h3>{t("settings.language")}</h3>
              <p>{t("settings.languageDesc")}</p>
            </div>
          </div>
          <div className="language-grid">
            {LOCALES.map((locale) => (
              <button
                key={locale.code}
                type="button"
                className={`language-option ${lang === locale.code ? "is-active" : ""}`}
                onClick={() => onLanguage(locale.code)}
              >
                <span className="lang-option-code">{locale.short}</span>
                <span className="lang-option-label">{locale.label}</span>
                {lang === locale.code ? (
                  <Check size={15} className="lang-option-check" />
                ) : null}
              </button>
            ))}
          </div>
        </Card>

        <Card>
          <div className="about-row">
            <Logo size={46} />
            <div className="about-copy">
              <h3>{t("app.name")}</h3>
              <p>{t("settings.aboutDesc")}</p>
              <span className="about-version">
                {t("settings.version", { version: VERSION })}
              </span>
            </div>
          </div>
          <div className="local-strip">
            <ShieldCheck size={16} />
            <div>
              <strong>{t("settings.local")}</strong>
              <span>{t("settings.localDesc")}</span>
            </div>
          </div>
        </Card>
      </div>
    </section>
  );
}
