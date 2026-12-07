use std::path::PathBuf;

use serde::Serialize;

#[derive(Debug, Clone)]
pub struct AppError {
    pub code: &'static str,
    pub detail: String,
}

impl AppError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }

    pub fn plain(code: &'static str) -> Self {
        Self {
            code,
            detail: String::new(),
        }
    }

    pub fn payload(&self) -> String {
        if self.detail.is_empty() {
            self.code.to_string()
        } else {
            format!("{}|{}", self.code, self.detail)
        }
    }
}

impl From<std::io::Error> for AppError {
    fn from(value: std::io::Error) -> Self {
        AppError::new("io_failed", value.to_string())
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.detail.is_empty() {
            write!(formatter, "{}", self.code)
        } else {
            write!(formatter, "{}: {}", self.code, self.detail)
        }
    }
}

#[derive(Debug)]
pub struct LoadedImage {
    pub gray: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub original_size: (u32, u32),
    pub dpi: Option<(f64, f64)>,
    pub filename: String,
    pub source_preview: PathBuf,
    pub detected_invert: bool,
    pub auto_blur: f64,
}

#[derive(Debug, Clone)]
pub struct CleanResult {
    pub gray: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub auto_threshold: u8,
    pub coverage: f64,
    pub preview: PathBuf,
    pub elapsed_ms: u64,
    pub levels: (u8, u8),
}

#[derive(Debug, Clone)]
pub struct VectorPath {
    pub points: Vec<[f64; 2]>,
    pub closed: bool,
    pub depth: usize,
    pub parent: i32,
    pub area: f64,
}

#[derive(Debug, Clone)]
pub struct VectorResult {
    pub paths: Vec<VectorPath>,
    pub mode: String,
    pub preview: PathBuf,
    pub elapsed_ms: u64,
    pub path_count: usize,
    pub point_count: usize,
    pub ink_parts: usize,
    pub holes: usize,
    pub coverage: f64,
    pub threshold: u8,
    pub width: u32,
    pub height: u32,
    pub bounds: [f64; 4],
    pub aspect: f64,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct LoadPayload {
    pub file_name: String,
    pub image_size_text: String,
    pub source_preview: String,
    pub clean_preview: String,
    pub auto_threshold: u8,
    pub coverage: f64,
    pub clean_elapsed_ms: u64,
    pub auto_blur: f64,
    pub detected_invert: bool,
    pub output_width_mm: f64,
    pub original_size: [u32; 2],
    pub working_size: [u32; 2],
    pub levels_black: u8,
    pub levels_white: u8,
    pub histogram: Vec<u32>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CleanPayload {
    pub preview: String,
    pub auto_threshold: u8,
    pub coverage: f64,
    pub elapsed_ms: u64,
    pub width: u32,
    pub height: u32,
    pub levels_black: u8,
    pub levels_white: u8,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct VectorPayload {
    pub preview: String,
    pub mode: String,
    pub path_count: usize,
    pub point_count: usize,
    pub ink_parts: usize,
    pub holes: usize,
    pub coverage: f64,
    pub threshold: u8,
    pub elapsed_ms: u64,
    pub width: u32,
    pub height: u32,
    pub bounds: [f64; 4],
    pub aspect: f64,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ExportPayload {
    pub path: String,
    pub format: String,
    pub width_mm: f64,
    pub height_mm: f64,
    pub entities: usize,
    pub backend: String,
    pub elapsed_ms: u64,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ConverterPayload {
    pub available: bool,
    pub kind: String,
    pub label: String,
    pub detail: String,
}
