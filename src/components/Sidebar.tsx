import {
  Check,
  FileOutput,
  PenTool,
  Settings2,
  ShieldCheck,
  Sparkles,
  Wand2,
} from "lucide-react";

import { useI18n } from "../i18n";
import type { Step } from "../lib/types";

const VERSION = "1.0.0";

export function Sidebar({
  step,
  onSelect,
  hasImage,
  hasVector,
  hasExport,
}: {
  step: Step;
  onSelect: (step: Step) => void;
  hasImage: boolean;
  hasVector: boolean;
  hasExport: boolean;
}) {
  const { t } = useI18n();

  const items = [
    {
      key: 0 as Step,
      icon: Wand2,
      title: t("nav.clean"),
      description: t("nav.cleanDesc"),
      done: hasImage,
      available: true,
    },
    {
      key: 1 as Step,
      icon: PenTool,
      title: t("nav.vector"),
      description: t("nav.vectorDesc"),
      done: hasVector,
      available: true,
    },
    {
      key: 2 as Step,
      icon: FileOutput,
      title: t("nav.export"),
      description: t("nav.exportDesc"),
      done: hasExport,
      available: true,
    },
  ];

  return (
    <aside className="sidebar">
      <div className="sidebar-section-head">
        <span>{t("nav.workflow")}</span>
        <span className="sidebar-count">{t("nav.steps")}</span>
      </div>

      <nav className="nav-list">
        {items.map((item) => {
          const Icon = item.icon;
          const active = step === item.key;
          return (
            <button
              key={item.key}
              type="button"
              className={`nav-item ${active ? "is-active" : ""}`}
              onClick={() => onSelect(item.key)}
            >
              <span className="nav-icon">
                <Icon size={16} />
              </span>
              <span className="nav-copy">
                <span className="nav-title">{item.title}</span>
                <span className="nav-desc">{item.description}</span>
              </span>
              {item.done && !active ? (
                <Check size={14} className="nav-check" />
              ) : null}
            </button>
          );
        })}
      </nav>

      <div className="sidebar-section-head nav-secondary-head">
        <span>{t("nav.settings")}</span>
      </div>

      <button
        type="button"
        className={`nav-item nav-item-compact ${step === "settings" ? "is-active" : ""}`}
        onClick={() => onSelect("settings")}
      >
        <span className="nav-icon">
          <Settings2 size={16} />
        </span>
        <span className="nav-copy">
          <span className="nav-title">{t("nav.settings")}</span>
          <span className="nav-desc">{t("nav.settingsDesc")}</span>
        </span>
      </button>

      <div className="sidebar-tip">
        <div className="sidebar-tip-head">
          <Sparkles size={13} />
          <span>{t("sidebar.tipsTitle")}</span>
        </div>
        <p>{t("sidebar.tipsBody")}</p>
        <div className="sidebar-tip-sep" />
        <div className="sidebar-tip-local">
          <ShieldCheck size={13} />
          <div>
            <span>{t("sidebar.local")}</span>
            <small>{t("sidebar.localDesc")}</small>
          </div>
        </div>
      </div>

      <div className="sidebar-spacer" />

      <div className="sidebar-foot">
        <div className="engine-chip">
          <span className="engine-dot" />
          <span>{t("sidebar.engineReady")}</span>
        </div>
        <span className="sidebar-version">v{VERSION}</span>
      </div>
    </aside>
  );
}
