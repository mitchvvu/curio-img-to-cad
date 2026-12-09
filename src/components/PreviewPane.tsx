import { useEffect, useRef, useState } from "react";
import {
  AlertTriangle,
  ImagePlus,
  Maximize,
  PenLine,
  X,
  ZoomIn,
  ZoomOut,
} from "lucide-react";

import { useI18n } from "../i18n";
import { assetUrl, type CleanPayload, type LoadPayload, type VectorPayload } from "../lib/api";
import type { Busy, Step, ToastLevel, View } from "../lib/types";
import { Button, IconButton, Spinner, ToastView } from "./ui";

export function PreviewPane({
  step,
  loaded,
  clean,
  vector,
  view,
  onViewChange,
  onChoose,
  onGenerate,
  onCloseImage,
  onStep,
  busy,
  dragOver,
  vectorStale,
  toastMessage,
  toastLevel,
  onToastClose,
}: {
  step: 0 | 1 | 2;
  loaded: LoadPayload | null;
  clean: CleanPayload | null;
  vector: VectorPayload | null;
  view: View;
  onViewChange: (view: View) => void;
  onChoose: () => void;
  onGenerate: () => void;
  onCloseImage: () => void;
  onStep: (step: Step) => void;
  busy: Busy;
  dragOver: boolean;
  vectorStale: boolean;
  toastMessage: string | null;
  toastLevel: ToastLevel;
  onToastClose: () => void;
}) {
  const { t } = useI18n();
  const [zoom, setZoom] = useState(1);
  const [pan, setPan] = useState({ x: 0, y: 0 });
  const dragRef = useRef<{ x: number; y: number; panX: number; panY: number } | null>(
    null,
  );

  useEffect(() => {
    setZoom(1);
    setPan({ x: 0, y: 0 });
  }, [view, loaded?.fileName, vector?.preview]);

  const imagePath =
    view === "original"
      ? loaded?.sourcePreview ?? ""
      : view === "clean"
        ? clean?.preview ?? loaded?.cleanPreview ?? ""
        : vector?.preview ?? "";

  const viewLabel =
    view === "original"
      ? t("preview.original")
      : view === "clean"
        ? t("preview.clean")
        : t("preview.vector");

  const zoomIn = () => setZoom((value) => Math.min(6, value * 1.25));
  const zoomOut = () =>
    setZoom((value) => {
      const next = Math.max(0.5, value / 1.25);
      if (next <= 1) setPan({ x: 0, y: 0 });
      return next;
    });
  const resetView = () => {
    setZoom(1);
    setPan({ x: 0, y: 0 });
  };

  const showBusy = busy !== null && busy.kind !== "clean";
  const canZoom = Boolean(loaded) && Boolean(imagePath);

  const tabs: { key: View; label: string }[] =
    step === 0
      ? [
          { key: "original", label: t("preview.original") },
          { key: "clean", label: t("preview.clean") },
        ]
      : [{ key: "vector", label: t("preview.vector") }];

  return (
    <section className="preview-card">
      <header className="preview-head">
        <div className="preview-title-group">
          <span className="status-dot" />
          <span className="preview-title">{t("preview.title")}</span>
        </div>

        {loaded ? (
          <div className="preview-tabs">
            {tabs.map((tab) => (
              <button
                key={tab.key}
                type="button"
                className={`preview-tab ${view === tab.key ? "is-active" : ""}`}
                onClick={() => onViewChange(tab.key)}
              >
                {tab.label}
              </button>
            ))}
          </div>
        ) : null}

        <div className="preview-head-spacer" />

        {loaded && imagePath ? (
          <div className="zoom-controls">
            <IconButton
              title={t("preview.zoomOut")}
              onClick={zoomOut}
              disabled={zoom <= 0.5}
            >
              <ZoomOut size={15} />
            </IconButton>
            <span className="zoom-value">{Math.round(zoom * 100)}%</span>
            <IconButton
              title={t("preview.zoomIn")}
              onClick={zoomIn}
              disabled={zoom >= 6}
            >
              <ZoomIn size={15} />
            </IconButton>
            <button type="button" className="fit-btn" onClick={resetView}>
              <Maximize size={13} />
              {t("preview.fit")}
            </button>
          </div>
        ) : null}

        {loaded ? (
          <button
            type="button"
            className="fit-btn fit-btn-danger"
            onClick={onCloseImage}
            disabled={busy !== null}
          >
            <X size={13} />
            {t("preview.close")}
          </button>
        ) : null}
      </header>

      {toastMessage ? (
        <div className="preview-toast">
          <ToastView
            message={toastMessage}
            level={toastLevel}
            onClose={onToastClose}
          />
        </div>
      ) : null}

      <div
        className={`preview-canvas ${zoom > 1 ? "is-zoomed" : ""}`}
        onDoubleClick={resetView}
        onWheel={(event) => {
          if (!canZoom) return;
          const factor = event.deltaY < 0 ? 1.1 : 0.9;
          setZoom((value) => {
            const next = Math.min(6, Math.max(0.5, value * factor));
            if (next <= 1) setPan({ x: 0, y: 0 });
            return next;
          });
        }}
        onPointerDown={(event) => {
          if (zoom <= 1) return;
          dragRef.current = {
            x: event.clientX,
            y: event.clientY,
            panX: pan.x,
            panY: pan.y,
          };
          event.currentTarget.setPointerCapture(event.pointerId);
        }}
        onPointerMove={(event) => {
          const drag = dragRef.current;
          if (!drag) return;
          setPan({
            x: drag.panX + (event.clientX - drag.x),
            y: drag.panY + (event.clientY - drag.y),
          });
        }}
        onPointerUp={() => {
          dragRef.current = null;
        }}
        onPointerCancel={() => {
          dragRef.current = null;
        }}
      >
        <div className="canvas-grid" />

        {loaded && imagePath ? (
          <div
            className="canvas-stage"
            style={{
              transform: `translate(${pan.x}px, ${pan.y}px) scale(${zoom})`,
            }}
          >
            <img
              src={assetUrl(imagePath)}
              alt={viewLabel}
              draggable={false}
              className="canvas-image"
            />
          </div>
        ) : null}

        {!loaded ? (
          <div className="empty-state">
            <div className="empty-icon">
              <ImagePlus size={28} />
            </div>
            <h2>{t("preview.emptyTitle")}</h2>
            <p>{t("preview.emptyDesc")}</p>
            <Button
              variant="primary"
              icon={<ImagePlus size={15} />}
              onClick={onChoose}
            >
              {t("preview.choose")}
            </Button>
            <span className="empty-note">{t("preview.privacy")}</span>
          </div>
        ) : null}

        {loaded && view === "vector" && !vector ? (
          <div className="empty-state">
            <div className="empty-icon">
              <PenLine size={26} />
            </div>
            <h2>{t("preview.noVectorTitle")}</h2>
            <p>{t("preview.noVectorDesc")}</p>
            <Button
              variant="primary"
              icon={<PenLine size={15} />}
              onClick={() => {
                onStep(1);
                onGenerate();
              }}
            >
              {t("preview.generate")}
            </Button>
          </div>
        ) : null}

        {vector && vectorStale ? (
          <button
            type="button"
            className="stale-badge"
            onClick={() => onStep(1)}
          >
            <AlertTriangle size={13} />
            {t("preview.stale")}
          </button>
        ) : null}

        {loaded ? (
          <div className="canvas-chips canvas-chips-left">
            <span className="chip chip-file" title={loaded.fileName}>
              <ImagePlus size={12} />
              <span>{loaded.fileName}</span>
            </span>
          </div>
        ) : null}

        {loaded ? (
          <div className="canvas-chips canvas-chips-right">
            <span className="chip">{loaded.imageSizeText}</span>
          </div>
        ) : null}

        {showBusy && busy ? (
          <div className="busy-overlay">
            <div className="busy-box">
              <Spinner size={22} />
              <span>{t(busy.textKey)}</span>
            </div>
          </div>
        ) : null}

        {dragOver ? (
          <div className="drop-overlay">
            <div className="drop-inner">
              <ImagePlus size={26} />
              <span>{t("preview.drop")}</span>
            </div>
          </div>
        ) : null}
      </div>
    </section>
  );
}
