export type Step = 0 | 1 | 2 | "settings";
export type View = "original" | "clean" | "vector";
export type ThemeMode = "light" | "dark" | "system";
export type BusyKind = "load" | "clean" | "vector" | "export";
export type Busy = { kind: BusyKind; textKey: string } | null;
export type ToastLevel = "info" | "success" | "error";
