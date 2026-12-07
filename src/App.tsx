import { useCallback, useEffect, useRef, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open, save } from "@tauri-apps/plugin-dialog";
import { revealItemInDir } from "@tauri-apps/plugin-opener";

import { Inspector, type Params } from "./components/Inspector";
import { PreviewPane } from "./components/PreviewPane";
import { SettingsPanel } from "./components/SettingsPanel";
import { Sidebar } from "./components/Sidebar";
import { TitleBar } from "./components/TitleBar";
import { Button, Modal, ToastView } from "./components/ui";
import {
  detectLocale,
  I18nProvider,
  persistLocale,
  useI18n,
} from "./i18n";
import {
  api,
  baseName,
  directoryName,
  parseAppError,
  type CleanPayload,
  type CleanRequest,
  type ConverterInfo,
  type ExportPayload,
  type LoadPayload,
  type VectorMode,
  type VectorPayload,
} from "./lib/api";
import type { Busy, Step, ThemeMode, ToastLevel, View } from "./lib/types";

const THEME_KEY = "curio.theme";
const IMAGE_EXTENSIONS = ["png", "jpg", "jpeg", "jfif", "webp", "bmp", "tif", "tiff"];

const DEFAULT_PARAMS: Params = {
  blur: 30,
  invert: false,
  cleanMode: "auto",
  fill: true,
  blackPoint: 0,
  whitePoint: 255,
  detail: 68,
  mode: "outline",
  autoThreshold: true,
  threshold: 160,
  outputWidth: 100,
  lineWeight: 0.25,
  format: "dxf",
};

type StatusDesc = {
  key: string;
  vars?: Record<string, string | number>;
};

type ToastDesc = {
  key: string;
  vars?: Record<string, string | number>;
  level: ToastLevel;
};

type ErrorDesc = {
  title: string;
  message: string;
  detail?: string;
};

type VectorMeta = {
  detail: number;
  mode: VectorMode;
  threshold: number;
  cleanToken: number;
};

type ResizeDirection =
  | "East"
  | "North"
  | "NorthEast"
  | "NorthWest"
  | "South"
  | "SouthEast"
  | "SouthWest"
  | "West";

function cleanKey(values: CleanRequest): string {
  const levels =
    values.mode === "auto"
      ? "auto"
      : `${values.blackPoint}|${values.whitePoint}`;
  return `${values.blur}|${values.strength}|${values.invert}|${values.mode}|${values.fill}|${levels}`;
}

function initialThemeMode(): ThemeMode {
  try {
    const stored = window.localStorage.getItem(THEME_KEY);
    if (stored === "light" || stored === "dark" || stored === "system") {
      return stored;
    }
  } catch {
    // ignore
  }
  return "system";
}

function ResizeGrips() {
  const appWindow = getCurrentWindow();
  const start = (direction: ResizeDirection) => {
    appWindow.startResizeDragging(direction).catch(() => undefined);
  };
  const grips: Array<{ className: string; direction: ResizeDirection }> = [
    { className: "grip-n", direction: "North" },
    { className: "grip-s", direction: "South" },
    { className: "grip-e", direction: "East" },
    { className: "grip-w", direction: "West" },
    { className: "grip-nw", direction: "NorthWest" },
    { className: "grip-ne", direction: "NorthEast" },
    { className: "grip-sw", direction: "SouthWest" },
    { className: "grip-se", direction: "SouthEast" },
  ];
  return (
    <div className="resize-grips" aria-hidden="true">
      {grips.map((grip) => (
        <div
          key={grip.className}
          className={`resize-grip ${grip.className}`}
          onPointerDown={(event) => {
            event.preventDefault();
            start(grip.direction);
          }}
        />
      ))}
    </div>
  );
}

export default function App() {
  const [lang, setLangState] = useState<string>(detectLocale);

  const setLang = (code: string) => {
    setLangState(code);
    persistLocale(code);
  };

  return (
    <I18nProvider lang={lang}>
      <AppShell lang={lang} onLanguageChange={setLang} />
    </I18nProvider>
  );
}

function AppShell({
  lang,
  onLanguageChange,
}: {
  lang: string;
  onLanguageChange: (code: string) => void;
}) {
  const { t } = useI18n();
  const tRef = useRef(t);
  tRef.current = t;

  const [themeMode, setThemeModeState] = useState<ThemeMode>(initialThemeMode);
  const [dark, setDark] = useState(false);

  const [step, setStep] = useState<Step>(0);
  const [view, setView] = useState<View>("original");
  const [params, setParams] = useState<Params>(DEFAULT_PARAMS);
  const paramsRef = useRef(params);
  paramsRef.current = params;

  const [loaded, setLoaded] = useState<LoadPayload | null>(null);
  const loadedRef = useRef(loaded);
  loadedRef.current = loaded;

  const [clean, setClean] = useState<CleanPayload | null>(null);
  const [cleanToken, setCleanToken] = useState(0);
  const cleanTokenRef = useRef(cleanToken);
  cleanTokenRef.current = cleanToken;

  const [vector, setVector] = useState<VectorPayload | null>(null);
  const vectorRef = useRef(vector);
  vectorRef.current = vector;

  const [vectorMeta, setVectorMeta] = useState<VectorMeta | null>(null);
  const [lastExport, setLastExport] = useState<ExportPayload | null>(null);
  const lastExportRef = useRef(lastExport);
  lastExportRef.current = lastExport;

  const [converter, setConverter] = useState<ConverterInfo | null>(null);
  const converterRef = useRef(converter);
  converterRef.current = converter;

  const [status, setStatus] = useState<StatusDesc>({ key: "status.idle" });
  const [busy, setBusy] = useState<Busy>(null);
  const busyRef = useRef(false);
  const [toast, setToast] = useState<ToastDesc | null>(null);
  const toastTimer = useRef<number | undefined>(undefined);
  const [error, setError] = useState<ErrorDesc | null>(null);
  const [dragOver, setDragOver] = useState(false);

  const cleanQueueRef = useRef<CleanRequest | null>(null);
  const lastCleanKeyRef = useRef("");

  const effectiveThreshold = params.autoThreshold
    ? clean?.autoThreshold ?? params.threshold
    : params.threshold;

  const effectiveBlur =
    params.cleanMode === "auto" ? loaded?.autoBlur ?? params.blur : params.blur;

  const effectiveInvert =
    params.cleanMode === "auto"
      ? loaded?.detectedInvert ?? params.invert
      : params.invert;

  const vectorStale = Boolean(
    vector &&
      vectorMeta &&
      (vectorMeta.detail !== params.detail ||
        vectorMeta.mode !== params.mode ||
        vectorMeta.threshold !== effectiveThreshold ||
        vectorMeta.cleanToken !== cleanToken),
  );
  const vectorStaleRef = useRef(vectorStale);
  vectorStaleRef.current = vectorStale;

  const outputHeight = vector ? params.outputWidth * vector.aspect : 0;

  const showToast = useCallback(
    (
      key: string,
      vars?: Record<string, string | number>,
      level: ToastLevel = "info",
    ) => {
      setToast({ key, vars, level });
      window.clearTimeout(toastTimer.current);
      toastTimer.current = window.setTimeout(() => setToast(null), 3800);
    },
    [],
  );
  const showToastRef = useRef(showToast);
  showToastRef.current = showToast;

  const handleError = useCallback(
    (rawError: unknown, operation: "load" | "clean" | "vector" | "export") => {
      const { code, detail } = parseAppError(rawError);
      const translate = tRef.current;
      const titleKey =
        operation === "load"
          ? "error.loadTitle"
          : operation === "vector"
            ? "error.vectorTitle"
            : operation === "export"
              ? "error.exportTitle"
              : "error.genericTitle";

      let message = translate("error.unknown");
      let showDetail = true;
      switch (code) {
        case "file_not_found":
          message = translate("error.fileNotFound");
          break;
        case "unsupported_format":
          message = translate("error.unsupportedFormat");
          showDetail = false;
          break;
        case "decode_failed":
          message = translate("error.decodeFailed");
          break;
        case "no_image":
          message = translate("error.noImage");
          showDetail = false;
          break;
        case "no_vector":
          message = translate("error.noVector");
          showDetail = false;
          break;
        case "no_ink":
          message = translate("error.noInk");
          showDetail = false;
          break;
        case "dwg_unavailable":
          message = translate("error.dwgUnavailable");
          showDetail = false;
          break;
        case "dwg_failed":
          message = translate("error.dwgFailed");
          break;
        case "export_failed":
        case "io_failed":
          message = translate("error.exportFailed");
          break;
        case "internal":
          message = translate("error.internal");
          break;
        default:
          message = translate("error.unknown");
          break;
      }
      setError({
        title: translate(titleKey),
        message,
        detail: showDetail && detail ? detail : undefined,
      });
    },
    [],
  );

  // Theme handling ---------------------------------------------------------
  useEffect(() => {
    const query = window.matchMedia("(prefers-color-scheme: dark)");
    const apply = () => {
      const isDark =
        themeMode === "dark" || (themeMode === "system" && query.matches);
      document.documentElement.dataset.theme = isDark ? "dark" : "light";
      setDark(isDark);
    };
    apply();
    const listener = () => {
      if (themeMode === "system") apply();
    };
    query.addEventListener("change", listener);
    return () => query.removeEventListener("change", listener);
  }, [themeMode]);

  const setThemeMode = (mode: ThemeMode) => {
    setThemeModeState(mode);
    try {
      window.localStorage.setItem(THEME_KEY, mode);
    } catch {
      // ignore
    }
  };

  // Cleaning ---------------------------------------------------------------
  const runClean = useCallback(
    async (request: CleanRequest) => {
      if (busyRef.current) {
        cleanQueueRef.current = request;
        return;
      }
      busyRef.current = true;
      setBusy({ kind: "clean", textKey: "busy.cleaning" });
      setStatus({ key: "status.cleaning" });
      try {
        const result = await api.cleanImage(request);
        lastCleanKeyRef.current = cleanKey(request);
        setClean(result);
        setCleanToken((value) => value + 1);
        setParams((current) => ({
          ...current,
          blackPoint: result.levelsBlack,
          whitePoint: result.levelsWhite,
        }));
        setStatus({ key: "status.cleaned", vars: { ms: result.elapsedMs } });
        setView((current) =>
          current === "original" || current === "vector" ? "clean" : current,
        );
      } catch (cleanError) {
        handleError(cleanError, "clean");
      } finally {
        busyRef.current = false;
        setBusy(null);
        const queued = cleanQueueRef.current;
        cleanQueueRef.current = null;
        if (queued && cleanKey(queued) !== lastCleanKeyRef.current) {
          void runClean(queued);
        }
      }
    },
    [handleError],
  );

  useEffect(() => {
    if (!loaded) return;
    const request: CleanRequest = {
      blur: effectiveBlur,
      strength: 100,
      invert: effectiveInvert,
      mode: params.cleanMode,
      fill: params.cleanMode === "auto" ? true : params.fill,
      blackPoint: params.blackPoint,
      whitePoint: params.whitePoint,
    };
    if (cleanKey(request) === lastCleanKeyRef.current) return;
    if (busyRef.current) {
      cleanQueueRef.current = request;
      return;
    }
    const timer = window.setTimeout(() => {
      void runClean(request);
    }, 280);
    return () => window.clearTimeout(timer);
  }, [
    effectiveBlur,
    effectiveInvert,
    params.cleanMode,
    params.fill,
    params.blackPoint,
    params.whitePoint,
    loaded,
    runClean,
  ]);

  // Load -------------------------------------------------------------------
  const loadPath = useCallback(
    async (path: string) => {
      if (busyRef.current) {
        showToastRef.current("toast.busy", undefined, "info");
        return;
      }
      busyRef.current = true;
      setBusy({ kind: "load", textKey: "busy.loading" });
      setStatus({ key: "status.loading" });
      try {
        const result = await api.loadImage(path);
        setLoaded(result);
        setClean({
          preview: result.cleanPreview,
          autoThreshold: result.autoThreshold,
          coverage: result.coverage,
          elapsedMs: result.cleanElapsedMs,
          width: result.workingSize[0],
          height: result.workingSize[1],
          levelsBlack: result.levelsBlack,
          levelsWhite: result.levelsWhite,
        });
        setCleanToken((value) => value + 1);
        setVector(null);
        setVectorMeta(null);
        setView("clean");
        setStep(0);
        setParams((current) => ({
          ...current,
          blur: result.autoBlur,
          invert: result.detectedInvert,
          cleanMode: "auto",
          fill: true,
          blackPoint: result.levelsBlack,
          whitePoint: result.levelsWhite,
          autoThreshold: true,
          threshold: result.autoThreshold,
          outputWidth: result.outputWidthMm,
        }));
        lastCleanKeyRef.current = cleanKey({
          blur: result.autoBlur,
          strength: 100,
          invert: result.detectedInvert,
          mode: "auto",
          fill: true,
          blackPoint: 0,
          whitePoint: 255,
        });
        setStatus({ key: "status.loaded", vars: { ms: result.cleanElapsedMs } });
        showToastRef.current(
          "toast.loaded",
          { name: result.fileName },
          "success",
        );
      } catch (loadError) {
        handleError(loadError, "load");
        setStatus({ key: "status.idle" });
      } finally {
        busyRef.current = false;
        setBusy(null);
      }
    },
    [handleError],
  );
  const loadPathRef = useRef(loadPath);
  loadPathRef.current = loadPath;

  const handleOpen = useCallback(async () => {
    try {
      const selected = await open({
        multiple: false,
        title: tRef.current("dialog.openImageTitle"),
        filters: [
          {
            name: tRef.current("dialog.imageFilter"),
            extensions: IMAGE_EXTENSIONS,
          },
          {
            name: tRef.current("dialog.allFiles"),
            extensions: ["*"],
          },
        ],
      });
      if (typeof selected === "string" && selected) {
        void loadPathRef.current(selected);
      }
    } catch (dialogError) {
      handleError(dialogError, "load");
    }
  }, [handleError]);
  const handleOpenRef = useRef(handleOpen);
  handleOpenRef.current = handleOpen;

  // Trace ------------------------------------------------------------------
  const buildVector = useCallback(
    async (silent = false): Promise<boolean> => {
      if (!loadedRef.current) {
        showToastRef.current("toast.needImage", undefined, "info");
        return false;
      }
      if (busyRef.current) return false;
      busyRef.current = true;
      setBusy({ kind: "vector", textKey: "busy.vectorizing" });
      setStatus({ key: "status.vectorizing" });
      const current = paramsRef.current;
      try {
        const result = await api.vectorizeImage({
          detail: current.detail,
          mode: current.mode,
          autoThreshold: current.autoThreshold,
          manualThreshold: current.threshold,
        });
        setVector(result);
        setVectorMeta({
          detail: current.detail,
          mode: current.mode,
          threshold: result.threshold,
          cleanToken: cleanTokenRef.current,
        });
        setView("vector");
        setStatus({
          key: "status.vectorDone",
          vars: { ms: result.elapsedMs, nodes: result.pointCount },
        });
        if (!silent) {
          if (result.pathCount === 0) {
            showToastRef.current("toast.noInk", undefined, "error");
          } else {
            showToastRef.current("toast.vectorReady", undefined, "success");
          }
        }
        return result.pathCount > 0;
      } catch (vectorError) {
        handleError(vectorError, "vector");
        return false;
      } finally {
        busyRef.current = false;
        setBusy(null);
      }
    },
    [handleError],
  );
  const buildVectorRef = useRef(buildVector);
  buildVectorRef.current = buildVector;

  const handleGenerate = useCallback(() => {
    void buildVectorRef.current(false);
  }, []);

  // Export -----------------------------------------------------------------
  const suggestedFileName = () => {
    const current = paramsRef.current;
    const stem =
      (loadedRef.current?.fileName ?? "signature")
        .replace(/\.[^.]+$/, "")
        .replace(/[^\w\u4e00-\u9fff-]+/g, "_")
        .replace(/^_+|_+$/g, "")
        .slice(0, 48) || "signature";
    return `${stem}_${current.mode}.${current.format}`;
  };

  const handleExport = useCallback(async () => {
    const current = paramsRef.current;
    if (!loadedRef.current) {
      showToastRef.current("toast.needImage", undefined, "info");
      return;
    }
    if (busyRef.current) return;
    if (current.format === "dwg" && !converterRef.current?.available) {
      setError({
        title: tRef.current("error.exportTitle"),
        message: tRef.current("error.dwgUnavailable"),
      });
      return;
    }

    const target = await save({
      title:
        current.format === "dwg"
          ? tRef.current("dialog.saveDwgTitle")
          : tRef.current("dialog.saveDxfTitle"),
      defaultPath: (() => {
        const folder = lastExportRef.current
          ? directoryName(lastExportRef.current.path)
          : "";
        const name = suggestedFileName();
        return folder ? `${folder}\\${name}` : name;
      })(),
      filters: [
        {
          name:
            current.format === "dwg"
              ? tRef.current("dialog.dwgFilter")
              : tRef.current("dialog.dxfFilter"),
          extensions: [current.format],
        },
      ],
    }).catch(() => null);

    if (!target) return;

    const needsTrace = !vectorRef.current || vectorStaleRef.current;
    if (needsTrace) {
      const traced = await buildVectorRef.current(true);
      if (!traced) return;
    }

    busyRef.current = true;
    setBusy({ kind: "export", textKey: "busy.exporting" });
    setStatus({ key: "status.exporting" });
    try {
      const result = await api.exportCad({
        path: target,
        format: current.format,
        widthMm: current.outputWidth,
        lineWeightMm: current.lineWeight,
      });
      setLastExport(result);
      setStatus({
        key: "status.exported",
        vars: {
          name: baseName(result.path),
          width: result.widthMm.toFixed(1),
          height: result.heightMm.toFixed(1),
          entities: result.entities,
        },
      });
      showToastRef.current(
        "toast.exported",
        { name: baseName(result.path) },
        "success",
      );
      setStep(2);
    } catch (exportError) {
      handleError(exportError, "export");
    } finally {
      busyRef.current = false;
      setBusy(null);
    }
  }, [handleError]);
  const handleExportRef = useRef(handleExport);
  handleExportRef.current = handleExport;

  // Converter / files ------------------------------------------------------
  const handleRefreshConverter = useCallback(async () => {
    try {
      const info = await api.detectDwgConverter();
      setConverter(info);
      if (info.available) {
        showToastRef.current(
          "toast.converterFound",
          { label: info.label },
          "success",
        );
      } else {
        showToastRef.current("toast.converterMissing", undefined, "error");
      }
    } catch (converterError) {
      handleError(converterError, "export");
    }
  }, [handleError]);

  const handleOpenFolder = useCallback(() => {
    const last = lastExportRef.current;
    if (!last) return;
    revealItemInDir(last.path).catch(() => {
      showToastRef.current("toast.exported", { name: baseName(last.path) }, "info");
    });
  }, []);

  const handleResetClean = useCallback(() => {
    const image = loadedRef.current;
    if (!image) return;
    setParams((current) => ({
      ...current,
      blur: image.autoBlur,
      invert: image.detectedInvert,
      cleanMode: "auto",
      fill: true,
    }));
    showToastRef.current("toast.paramsReset", undefined, "info");
  }, []);

  const handleParamsChange = useCallback((patch: Partial<Params>) => {
    setParams((current) => ({ ...current, ...patch }));
  }, []);

  const handleCloseImage = useCallback(() => {
    if (busyRef.current) {
      showToastRef.current("toast.busy", undefined, "info");
      return;
    }
    cleanQueueRef.current = null;
    lastCleanKeyRef.current = "";
    setLoaded(null);
    setClean(null);
    setVector(null);
    setVectorMeta(null);
    setLastExport(null);
    setView("original");
    setStep(0);
    setParams(DEFAULT_PARAMS);
    setStatus({ key: "status.idle" });
    showToastRef.current("toast.closed", undefined, "info");
  }, []);

  const handleStep = useCallback((next: Step) => {
    if ((next === 1 || next === 2) && !loadedRef.current) {
      showToastRef.current("toast.needImage", undefined, "info");
      return;
    }
    setStep(next);
    if (next === 0 && loadedRef.current) setView("clean");
    if (next === 1 && vectorRef.current) setView("vector");
  }, []);

  // Effects ----------------------------------------------------------------
  useEffect(() => {
    api.fitWindow().catch(() => undefined);
  }, []);

  useEffect(() => {
    api
      .detectDwgConverter()
      .then(setConverter)
      .catch(() => undefined);
  }, []);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    getCurrentWebview()
      .onDragDropEvent((event) => {
        const payload = event.payload;
        if (payload.type === "over") {
          setDragOver(true);
        } else if (payload.type === "leave") {
          setDragOver(false);
        } else if (payload.type === "drop") {
          setDragOver(false);
          const path = payload.paths.find((value) =>
            /\.(png|jpe?g|jfif|webp|bmp|tiff?)$/i.test(value),
          );
          if (path) void loadPathRef.current(path);
        }
      })
      .then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      })
      .catch(() => undefined);
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    const handler = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey)) return;
      const key = event.key.toLowerCase();
      if (key === "o") {
        event.preventDefault();
        void handleOpenRef.current();
      } else if (key === "g") {
        event.preventDefault();
        void buildVectorRef.current(false);
      } else if (key === "e") {
        event.preventDefault();
        void handleExportRef.current();
      }
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, []);

  useEffect(() => {
    return () => window.clearTimeout(toastTimer.current);
  }, []);

  const currentLabel =
    step === "settings"
      ? t("nav.settings")
      : step === 0
        ? t("nav.clean")
        : step === 1
          ? t("nav.vector")
          : t("nav.export");

  const inspectorStep = step === "settings" ? 0 : step;

  return (
    <div className="app-shell">
      <ResizeGrips />
      <TitleBar
        dark={dark}
        onToggleTheme={() => setThemeMode(dark ? "light" : "dark")}
        lang={lang}
        onLanguageChange={onLanguageChange}
        onOpenSettings={() => handleStep("settings")}
        currentLabel={currentLabel}
      />

      <div className="app-body">
        <Sidebar
          step={step}
          onSelect={handleStep}
          hasImage={Boolean(loaded)}
          hasVector={Boolean(vector)}
          hasExport={Boolean(lastExport)}
        />

        <main className="workspace">
          {step === "settings" ? (
            <SettingsPanel
              themeMode={themeMode}
              onThemeMode={setThemeMode}
              lang={lang}
              onLanguage={onLanguageChange}
            />
          ) : (
            <>
              <PreviewPane
                loaded={loaded}
                clean={clean}
                vector={vector}
                view={view}
                onViewChange={setView}
                onChoose={handleOpen}
                onGenerate={handleGenerate}
                onCloseImage={handleCloseImage}
                onStep={handleStep}
                busy={busy}
                dragOver={dragOver}
                vectorStale={vectorStale}
              />
              <footer className="statusbar">
                <span className="statusbar-text">
                  {t(status.key, status.vars)}
                </span>
                <span className="statusbar-right">
                  <span className="engine-dot" />
                  {t("sidebar.local")}
                </span>
              </footer>
            </>
          )}
        </main>

        {step !== "settings" ? (
          <Inspector
            step={inspectorStep as 0 | 1 | 2}
            params={params}
            onChange={handleParamsChange}
            loaded={loaded}
            clean={clean}
            vector={vector}
            vectorStale={vectorStale}
            converter={converter}
            busy={busy}
            lastExport={lastExport}
            outputHeight={outputHeight}
            onResetClean={handleResetClean}
            onGenerate={handleGenerate}
            onExport={() => void handleExportRef.current()}
            onRefreshConverter={handleRefreshConverter}
            onOpenFolder={handleOpenFolder}
          />
        ) : null}
      </div>

      {toast ? (
        <ToastView
          message={t(toast.key, toast.vars)}
          level={toast.level}
          onClose={() => setToast(null)}
        />
      ) : null}

      {error ? (
        <Modal
          title={error.title}
          onClose={() => setError(null)}
          footer={
            <Button variant="primary" onClick={() => setError(null)}>
              {t("error.ok")}
            </Button>
          }
        >
          <p className="error-message">{error.message}</p>
          {error.detail ? <pre className="error-detail">{error.detail}</pre> : null}
        </Modal>
      ) : null}
    </div>
  );
}
