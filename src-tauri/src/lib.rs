mod cad_export;
mod image_ops;
mod models;
mod paths;
mod vectorize;

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tauri::Manager;

use models::{
    CleanPayload, CleanResult, ConverterPayload, ExportPayload, LoadPayload, LoadedImage,
    VectorPayload, VectorResult,
};

struct Session {
    loaded: Option<LoadedImage>,
    cleaned: Option<CleanResult>,
    vector: Option<VectorResult>,
}

impl Session {
    fn new() -> Self {
        Self {
            loaded: None,
            cleaned: None,
            vector: None,
        }
    }
}

pub struct AppState {
    cache_dir: PathBuf,
    session: Arc<Mutex<Session>>,
}

impl AppState {
    fn new(cache_dir: PathBuf) -> Self {
        Self {
            cache_dir,
            session: Arc::new(Mutex::new(Session::new())),
        }
    }
}

fn lock_error() -> String {
    "internal|state lock poisoned".to_string()
}

#[tauri::command]
async fn load_image(path: String, state: tauri::State<'_, AppState>) -> Result<LoadPayload, String> {
    let cache = state.cache_dir.clone();
    let session = state.session.clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<LoadPayload, String> {
        let source = PathBuf::from(path);
        let (loaded, clean) =
            image_ops::load_image(&source, &cache).map_err(|error| error.payload())?;
        let histogram: Vec<u32> = image_ops::histogram(&loaded.gray)
            .iter()
            .map(|count| (*count).min(u32::MAX as u64) as u32)
            .collect();
        let output_width = image_ops::suggested_output_width_mm(
            loaded.dpi,
            (loaded.width, loaded.height),
            loaded.original_size,
        );
        let payload = LoadPayload {
            file_name: loaded.filename.clone(),
            image_size_text: format!(
                "{} × {} px",
                loaded.original_size.0, loaded.original_size.1
            ),
            source_preview: loaded.source_preview.display().to_string(),
            clean_preview: clean.preview.display().to_string(),
            auto_threshold: clean.auto_threshold,
            coverage: clean.coverage,
            clean_elapsed_ms: clean.elapsed_ms,
            auto_blur: loaded.auto_blur,
            detected_invert: loaded.detected_invert,
            output_width_mm: output_width,
            original_size: [loaded.original_size.0, loaded.original_size.1],
            working_size: [loaded.width, loaded.height],
            levels_black: clean.levels.0,
            levels_white: clean.levels.1,
            histogram,
        };
        let mut guard = session.lock().map_err(|_| lock_error())?;
        guard.loaded = Some(loaded);
        guard.cleaned = Some(clean);
        guard.vector = None;
        Ok(payload)
    })
    .await
    .map_err(|error| format!("internal|{error}"))?
}

#[tauri::command]
async fn clean_image(
    blur: f64,
    strength: f64,
    invert: bool,
    mode: String,
    fill: bool,
    black_point: f64,
    white_point: f64,
    state: tauri::State<'_, AppState>,
) -> Result<CleanPayload, String> {
    let cache = state.cache_dir.clone();
    let session = state.session.clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<CleanPayload, String> {
        let manual = mode.eq_ignore_ascii_case("manual");
        let levels = if manual {
            let low = black_point.clamp(0.0, 254.0);
            let high = white_point.clamp(low + 1.0, 255.0);
            Some((low, high))
        } else {
            None
        };
        let mut guard = session.lock().map_err(|_| lock_error())?;
        let clean = {
            let loaded = guard
                .loaded
                .as_ref()
                .ok_or_else(|| "no_image|".to_string())?;
            image_ops::run_clean(
                &loaded.gray,
                loaded.width,
                loaded.height,
                blur,
                strength,
                invert,
                fill,
                levels,
                &cache,
            )
            .map_err(|error| error.payload())?
        };
        let payload = CleanPayload {
            preview: clean.preview.display().to_string(),
            auto_threshold: clean.auto_threshold,
            coverage: clean.coverage,
            elapsed_ms: clean.elapsed_ms,
            width: clean.width,
            height: clean.height,
            levels_black: clean.levels.0,
            levels_white: clean.levels.1,
        };
        guard.cleaned = Some(clean);
        Ok(payload)
    })
    .await
    .map_err(|error| format!("internal|{error}"))?
}

#[tauri::command]
async fn vectorize_image(
    detail: u8,
    mode: String,
    auto_threshold: bool,
    manual_threshold: u8,
    state: tauri::State<'_, AppState>,
) -> Result<VectorPayload, String> {
    let cache = state.cache_dir.clone();
    let session = state.session.clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<VectorPayload, String> {
        let mut guard = session.lock().map_err(|_| lock_error())?;
        let result = {
            let cleaned = guard
                .cleaned
                .as_ref()
                .ok_or_else(|| "no_image|".to_string())?;
            let threshold = if auto_threshold {
                cleaned.auto_threshold
            } else {
                manual_threshold.clamp(1, 254)
            };
            vectorize::vectorize(
                &cleaned.gray,
                cleaned.width,
                cleaned.height,
                threshold,
                detail,
                &mode,
                &cache,
            )
            .map_err(|error| error.payload())?
        };
        let payload = VectorPayload {
            preview: result.preview.display().to_string(),
            mode: result.mode.clone(),
            path_count: result.path_count,
            point_count: result.point_count,
            ink_parts: result.ink_parts,
            holes: result.holes,
            coverage: result.coverage,
            threshold: result.threshold,
            elapsed_ms: result.elapsed_ms,
            width: result.width,
            height: result.height,
            bounds: result.bounds,
            aspect: result.aspect,
        };
        guard.vector = Some(result);
        Ok(payload)
    })
    .await
    .map_err(|error| format!("internal|{error}"))?
}

#[tauri::command]
async fn export_cad(
    path: String,
    format: String,
    width_mm: f64,
    line_weight_mm: f64,
    state: tauri::State<'_, AppState>,
) -> Result<ExportPayload, String> {
    let session = state.session.clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<ExportPayload, String> {
        let guard = session.lock().map_err(|_| lock_error())?;
        let vector = guard
            .vector
            .as_ref()
            .ok_or_else(|| "no_vector|".to_string())?;
        let target = PathBuf::from(path);
        let outcome = if format.eq_ignore_ascii_case("dwg") {
            cad_export::export_dwg(vector, &target, width_mm, line_weight_mm)
        } else {
            cad_export::export_dxf(vector, &target, width_mm, line_weight_mm)
        }
        .map_err(|error| error.payload())?;
        Ok(cad_export::to_export_payload(outcome))
    })
    .await
    .map_err(|error| format!("internal|{error}"))?
}

#[tauri::command]
fn detect_dwg_converter() -> ConverterPayload {
    let converter = cad_export::detect_dwg_converter();
    cad_export::converter_payload(converter.as_ref())
}

#[tauri::command]
fn fit_window(window: tauri::WebviewWindow) -> Result<(), String> {
    let scale = window.scale_factor().map_err(|error| error.to_string())?;
    let monitor = window
        .current_monitor()
        .map_err(|error| error.to_string())?
        .or_else(|| window.primary_monitor().ok().flatten());
    let (available_width, available_height) = match monitor {
        Some(monitor) => (
            monitor.size().width as f64 / scale,
            monitor.size().height as f64 / scale,
        ),
        None => (1440.0, 900.0),
    };
    let width = 1280.0_f64
        .min(available_width - 48.0)
        .max(920.0_f64.min(available_width));
    let height = 860.0_f64
        .min(available_height - 80.0)
        .max(560.0_f64.min(available_height));
    window
        .set_size(tauri::LogicalSize::new(width, height))
        .map_err(|error| error.to_string())?;
    let x = ((available_width - width) * 0.5).max(12.0);
    let y = ((available_height - height) * 0.5).max(12.0);
    window
        .set_position(tauri::LogicalPosition::new(x, y))
        .map_err(|error| error.to_string())?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let cache = app
                .path()
                .app_cache_dir()
                .map_err(|error| format!("cache directory unavailable: {error}"))?;
            fs::create_dir_all(&cache)?;
            paths::cleanup_old_previews(&cache, 48);
            app.manage(AppState::new(cache));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            load_image,
            clean_image,
            vectorize_image,
            export_cad,
            detect_dwg_converter,
            fit_window
        ])
        .run(tauri::generate_context!())
        .expect("error while running Curio Trace");
}

