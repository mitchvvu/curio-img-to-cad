import {
  AlertTriangle,
  Download,
  FolderOpen,
  Image as ImageIcon,
  Info,
  RefreshCw,
  RotateCcw,
  Wand2,
} from "lucide-react";

import { useI18n } from "../i18n";
import {
  baseName,
  type CleanMode,
  type CleanPayload,
  type ConverterInfo,
  type ExportPayload,
  type LoadPayload,
  type VectorMode,
  type VectorPayload,
} from "../lib/api";
import type { Busy } from "../lib/types";
import {
  Button,
  Card,
  IconButton,
  LevelsSlider,
  NumberField,
  Segmented,
  Slider,
  Toggle,
  ToggleRow,
} from "./ui";

export type Params = {
  blur: number;
  invert: boolean;
  cleanMode: CleanMode;
  fill: boolean;
  blackPoint: number;
  whitePoint: number;
  detail: number;
  mode: VectorMode;
  autoThreshold: boolean;
  threshold: number;
  outputWidth: number;
  lineWeight: number;
  format: "dxf" | "dwg";
};

export function Inspector({
  step,
  params,
  onChange,
  loaded,
  clean,
  vector,
  vectorStale,
  converter,
  busy,
  lastExport,
  outputHeight,
  onResetClean,
  onGenerate,
  onExport,
  onRefreshConverter,
  onOpenFolder,
}: {
  step: 0 | 1 | 2;
  params: Params;
  onChange: (patch: Partial<Params>) => void;
  loaded: LoadPayload | null;
  clean: CleanPayload | null;
  vector: VectorPayload | null;
  vectorStale: boolean;
  converter: ConverterInfo | null;
  busy: Busy;
  lastExport: ExportPayload | null;
  outputHeight: number;
  onResetClean: () => void;
  onGenerate: () => void;
  onExport: () => void;
  onRefreshConverter: () => void;
  onOpenFolder: () => void;
}) {
  const { t } = useI18n();
  const locked = busy !== null;
  const cleanLocked = busy !== null && busy.kind !== "clean";
  const qualityHint = !loaded || !clean
    ? ""
    : clean.coverage < 0.0008
      ? t("clean.hintLow")
      : clean.coverage > 0.55
        ? t("clean.hintHigh")
        : "";

  return (
    <aside className="inspector">
      <header className="inspector-head">
        <span className="inspector-title">{t("inspector.title")}</span>
        <span className="step-chip">
          {t("inspector.step", { current: step + 1, total: 3 })}
        </span>
        <span className="inspector-head-spacer" />
        {step === 0 ? (
          <IconButton
            title={t("inspector.resetClean")}
            disabled={!loaded || locked}
            onClick={onResetClean}
          >
            <RotateCcw size={14} />
          </IconButton>
        ) : null}
      </header>

      <div className="inspector-scroll">
        {step === 0 ? (
          <>
            <Card>
              <div className="card-title-row">
                <h3>{t("clean.title")}</h3>
                <span className="badge">{t("clean.badge")}</span>
              </div>
              <Segmented
                value={params.cleanMode}
                options={[
                  { value: "auto", label: t("clean.modeAuto") },
                  { value: "manual", label: t("clean.modeManual") },
                ]}
                onChange={(value) => {
                  const next = value as CleanMode;
                  onChange({ cleanMode: next, fill: next === "auto" });
                }}
              />
              <p className="card-desc">
                {params.cleanMode === "auto"
                  ? t("clean.descAuto")
                  : t("clean.descManual")}
              </p>

              <div className="layers-diagram">
                <div className="layer-box layer-back">
                  <ImageIcon size={12} />
                  <span>{t("clean.originalLayer")}</span>
                </div>
                <div className="layer-box layer-front">
                  <Wand2 size={12} />
                  <span>{t("clean.blurLayer")}</span>
                </div>
                <div className="blend-label">
                  <small>{t("clean.blend")}</small>
                  <span>{t("clean.blendValue")}</span>
                </div>
              </div>

              <Slider
                label={t("clean.blur")}
                hint={
                  params.cleanMode === "auto"
                    ? t("clean.blurAutoHint")
                    : t("clean.blurHint")
                }
                value={
                  params.cleanMode === "auto"
                    ? loaded?.autoBlur ?? params.blur
                    : params.blur
                }
                min={1}
                max={100}
                step={1}
                decimals={0}
                unit=" px"
                readOnly={params.cleanMode === "auto"}
                disabled={!loaded || cleanLocked}
                onChange={(value) => onChange({ blur: value })}
              />

              <div className="card-divider" />

              <LevelsSlider
                label={t("clean.levels")}
                hint={
                  params.cleanMode === "auto"
                    ? t("clean.levelsAutoHint")
                    : t("clean.levelsHint")
                }
                black={params.blackPoint}
                white={params.whitePoint}
                min={0}
                max={255}
                readOnly={params.cleanMode === "auto"}
                disabled={!loaded || cleanLocked}
                onChange={(black, white) =>
                  onChange({ blackPoint: black, whitePoint: white })
                }
              />

              <ToggleRow
                label={t("clean.fill")}
                hint={t("clean.fillHint")}
                checked={params.cleanMode === "auto" ? true : params.fill}
                disabled={
                  params.cleanMode === "auto" || !loaded || cleanLocked
                }
                onChange={(value) => onChange({ fill: value })}
              />

              <ToggleRow
                label={t("clean.invert")}
                hint={
                  params.cleanMode === "auto"
                    ? t("clean.invertAutoHint")
                    : t("clean.invertHint")
                }
                checked={
                  params.cleanMode === "auto"
                    ? loaded?.detectedInvert ?? params.invert
                    : params.invert
                }
                disabled={
                  params.cleanMode === "auto" || !loaded || cleanLocked
                }
                onChange={(value) => onChange({ invert: value })}
              />
            </Card>

            {qualityHint ? (
              <div className="notice notice-warning">
                <AlertTriangle size={14} />
                <span>{qualityHint}</span>
              </div>
            ) : null}

            <div className="info-strip">
              <Info size={14} className="info-strip-icon" />
              <span className="info-strip-text">{t("clean.autoRefresh")}</span>
              <Button
                variant="ghost"
                disabled={!loaded || locked}
                onClick={onResetClean}
              >
                {t("clean.recommended")}
              </Button>
            </div>
          </>
        ) : null}

        {step === 1 ? (
          <>
            <Card>
              <div className="card-title-row">
                <h3>{t("vector.title")}</h3>
                <span className="badge badge-muted">{t("vector.badge")}</span>
              </div>

              <Segmented
                value={params.mode}
                options={[
                  { value: "outline", label: t("vector.modeOutline") },
                  { value: "centerline", label: t("vector.modeCenterline") },
                ]}
                onChange={(value) => onChange({ mode: value as VectorMode })}
              />

              <p className="card-desc">
                {params.mode === "centerline"
                  ? t("vector.descCenterline")
                  : t("vector.descOutline")}
              </p>

              <Slider
                label={t("vector.detail")}
                hint={t("vector.detailHint")}
                value={params.detail}
                min={1}
                max={100}
                step={1}
                decimals={0}
                disabled={!loaded || locked}
                onChange={(value) => onChange({ detail: value })}
              />

              <div className="card-divider" />

              <div className="threshold-row">
                <span className="field-label">{t("vector.threshold")}</span>
                <span className="threshold-value">
                  {params.autoThreshold
                    ? t("vector.autoValue", {
                        value: clean?.autoThreshold ?? params.threshold,
                      })
                    : t("vector.manual")}
                </span>
                <Toggle
                  checked={params.autoThreshold}
                  disabled={!loaded || locked}
                  onChange={(value) => onChange({ autoThreshold: value })}
                />
              </div>

              <Slider
                label={t("vector.thresholdFine")}
                hint={t("vector.thresholdFineHint")}
                value={params.threshold}
                min={1}
                max={254}
                step={1}
                decimals={0}
                disabled={!loaded || params.autoThreshold || locked}
                onChange={(value) => onChange({ threshold: value })}
              />

              {vector ? (
                <div className="stats">
                  <div className="stat">
                    <span>
                      {params.mode === "centerline"
                        ? t("vector.statCenterlines")
                        : t("vector.statInkParts")}
                    </span>
                    <strong>
                      {params.mode === "centerline"
                        ? vector.pathCount
                        : vector.inkParts}
                    </strong>
                  </div>
                  <div className="stat-sep" />
                  <div className="stat">
                    <span>
                      {params.mode === "centerline"
                        ? t("vector.statNodes")
                        : t("vector.statHoles")}
                    </span>
                    <strong>
                      {params.mode === "centerline"
                        ? vector.pointCount
                        : vector.holes}
                    </strong>
                  </div>
                  <div className="stat-sep" />
                  <div className="stat">
                    <span>{t("vector.statCoverage")}</span>
                    <strong>{(vector.coverage * 100).toFixed(2)}%</strong>
                  </div>
                </div>
              ) : null}

              {vector && vectorStale ? (
                <div className="notice notice-warning">
                  <AlertTriangle size={14} />
                  <span>{t("vector.stale")}</span>
                </div>
              ) : null}

              {vector && vector.pathCount === 0 ? (
                <div className="notice notice-danger">
                  <AlertTriangle size={14} />
                  <span>{t("vector.noInk")}</span>
                </div>
              ) : null}

              <Button
                variant="primary"
                block
                icon={<Wand2 size={15} />}
                disabled={!loaded || locked}
                onClick={onGenerate}
              >
                {!vector
                  ? t("vector.generate")
                  : vectorStale
                    ? t("vector.regenerateStale")
                    : t("vector.regenerate")}
              </Button>

              <span className="card-footnote">
                {vector
                  ? t("vector.lastTime", { ms: `${vector.elapsedMs} ms` })
                  : t("vector.generateHint")}
              </span>
            </Card>

            {!loaded ? (
              <div className="empty-panel">
                <span>{t("vector.noImage")}</span>
                <small>{t("vector.noImageHint")}</small>
              </div>
            ) : null}
          </>
        ) : null}

        {step === 2 ? (
          <>
            <Card>
              <div className="card-title-row">
                <h3>{t("export.title")}</h3>
                <span className="unit-label">{t("export.unit")}</span>
              </div>

              <div className="inline-row">
                <span className="inline-label">{t("export.width")}</span>
                <NumberField
                  value={params.outputWidth}
                  min={5}
                  max={1000}
                  decimals={1}
                  suffix="mm"
                  disabled={!loaded || locked}
                  onCommit={(value) => onChange({ outputWidth: value })}
                />
              </div>

              <div className="inline-row">
                <span className="inline-label">{t("export.height")}</span>
                <div className="read-only-field">
                  {outputHeight > 0
                    ? `${outputHeight.toFixed(1)} mm`
                    : t("export.heightPending")}
                </div>
              </div>

              <Slider
                label={t("export.lineWeight")}
                value={params.lineWeight}
                min={0.05}
                max={2}
                step={0.05}
                decimals={2}
                unit=" mm"
                disabled={!loaded || locked}
                onChange={(value) => onChange({ lineWeight: value })}
              />

              <p className="card-footnote">{t("export.sizeNote")}</p>
            </Card>

            <Card>
              <div className="card-title-row">
                <h3>{t("export.formatTitle")}</h3>
              </div>

              <Segmented
                value={params.format}
                options={[
                  { value: "dxf", label: t("export.dxf") },
                  { value: "dwg", label: t("export.dwg") },
                ]}
                onChange={(value) =>
                  onChange({ format: value as "dxf" | "dwg" })
                }
              />

              <p className="card-desc">
                {params.format === "dxf"
                  ? t("export.dxfDesc")
                  : t("export.dwgDesc")}
              </p>

              <div className={`converter ${converter?.available ? "is-ok" : "is-bad"}`}>
                <span className="converter-dot" />
                <div className="converter-copy">
                  <span className="converter-title">
                    {converter?.available
                      ? t("export.converterReady", { label: converter.label })
                      : t("export.converterMissing")}
                  </span>
                  <span className="converter-detail">
                    {converter?.available
                      ? converter.detail
                      : t("error.dwgUnavailable")}
                  </span>
                </div>
                <IconButton
                  title={t("export.recheck")}
                  onClick={onRefreshConverter}
                >
                  <RefreshCw size={13} />
                </IconButton>
              </div>
            </Card>

            <Card>
              <Button
                variant="primary"
                block
                icon={<Download size={15} />}
                disabled={
                  !loaded ||
                  locked ||
                  (params.format === "dwg" && !converter?.available)
                }
                title={
                  params.format === "dwg" && !converter?.available
                    ? t("export.converterMissing")
                    : undefined
                }
                onClick={onExport}
              >
                {t("export.action", { format: params.format.toUpperCase() })}
              </Button>

              {vector && vectorStale ? (
                <span className="export-stale">{t("export.staleNote")}</span>
              ) : null}

              {lastExport ? (
                <>
                  <Button
                    variant="secondary"
                    block
                    icon={<FolderOpen size={14} />}
                    onClick={onOpenFolder}
                  >
                    {t("export.openFolder")}
                  </Button>
                  <div className="last-export">
                    <span className="last-export-name">
                      {t("export.lastExport", {
                        name: baseName(lastExport.path),
                      })}
                    </span>
                    <span className="last-export-path">
                      {lastExport.widthMm.toFixed(1)} ×{" "}
                      {lastExport.heightMm.toFixed(1)} mm ·{" "}
                      {lastExport.entities} · {lastExport.backend}
                    </span>
                  </div>
                </>
              ) : null}

              <p className="card-footnote">
                {params.format === "dwg" ? t("export.dwgNote") : t("export.dxfNote")}
              </p>
            </Card>
          </>
        ) : null}
      </div>
    </aside>
  );
}
