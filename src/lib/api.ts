import { convertFileSrc, invoke } from "@tauri-apps/api/core";

export type LoadPayload = {
  fileName: string;
  imageSizeText: string;
  sourcePreview: string;
  cleanPreview: string;
  autoThreshold: number;
  coverage: number;
  cleanElapsedMs: number;
  autoBlur: number;
  detectedInvert: boolean;
  outputWidthMm: number;
  originalSize: [number, number];
  workingSize: [number, number];
  levelsBlack: number;
  levelsWhite: number;
  histogram: number[];
};

export type CleanPayload = {
  preview: string;
  autoThreshold: number;
  coverage: number;
  elapsedMs: number;
  width: number;
  height: number;
  levelsBlack: number;
  levelsWhite: number;
};

export type VectorMode = "centerline" | "outline";

export type VectorPayload = {
  preview: string;
  mode: VectorMode;
  pathCount: number;
  pointCount: number;
  inkParts: number;
  holes: number;
  coverage: number;
  threshold: number;
  elapsedMs: number;
  width: number;
  height: number;
  bounds: [number, number, number, number];
  aspect: number;
};

export type ExportPayload = {
  path: string;
  format: "dxf" | "dwg";
  widthMm: number;
  heightMm: number;
  entities: number;
  backend: string;
  elapsedMs: number;
};

export type ConverterInfo = {
  available: boolean;
  kind: string;
  label: string;
  detail: string;
};

export type CleanMode = "auto" | "manual";

export type CleanRequest = {
  blur: number;
  strength: number;
  invert: boolean;
  mode: CleanMode;
  fill: boolean;
  blackPoint: number;
  whitePoint: number;
};

export type VectorRequest = {
  detail: number;
  mode: VectorMode;
  autoThreshold: boolean;
  manualThreshold: number;
};

export type ExportRequest = {
  path: string;
  format: "dxf" | "dwg";
  widthMm: number;
  lineWeightMm: number;
};

export const api = {
  loadImage: (path: string) => invoke<LoadPayload>("load_image", { path }),
  cleanImage: (request: CleanRequest) =>
    invoke<CleanPayload>("clean_image", request),
  vectorizeImage: (request: VectorRequest) =>
    invoke<VectorPayload>("vectorize_image", request),
  exportCad: (request: ExportRequest) =>
    invoke<ExportPayload>("export_cad", request),
  detectDwgConverter: () =>
    invoke<ConverterInfo>("detect_dwg_converter"),
  fitWindow: () => invoke<void>("fit_window"),
};

export function assetUrl(path: string): string {
  if (!path) return "";
  try {
    return convertFileSrc(path);
  } catch {
    return "";
  }
}

export type AppErrorInfo = { code: string; detail: string };

export function parseAppError(error: unknown): AppErrorInfo {
  const raw =
    typeof error === "string"
      ? error
      : error instanceof Error
        ? error.message
        : String(error);
  const separator = raw.indexOf("|");
  if (separator === -1) {
    return { code: raw.trim() || "unknown", detail: "" };
  }
  return {
    code: raw.slice(0, separator).trim() || "unknown",
    detail: raw.slice(separator + 1),
  };
}

export function baseName(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

export function directoryName(path: string): string {
  const index = Math.max(path.lastIndexOf("\\"), path.lastIndexOf("/"));
  return index > 0 ? path.slice(0, index) : "";
}
