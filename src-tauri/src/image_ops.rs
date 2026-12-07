use std::collections::VecDeque;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;
use std::time::Instant;

use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView, ImageFormat, Rgb, RgbImage};
use rayon::prelude::*;

use crate::models::{AppError, CleanResult, LoadedImage};
use crate::paths::new_preview_path;

pub const MAX_WORK_DIM: u32 = 2600;
pub const PREVIEW_MAX_DIM: u32 = 1800;
const SUPPORTED_EXTENSIONS: [&str; 8] = [
    "png", "jpg", "jpeg", "jfif", "webp", "bmp", "tif", "tiff",
];

fn clamp(value: f64, low: f64, high: f64) -> f64 {
    value.max(low).min(high)
}

fn clamp_f32(value: f32, low: f32, high: f32) -> f32 {
    value.max(low).min(high)
}

// ---------------------------------------------------------------------------
// Loading

pub fn load_image(path: &Path, cache: &Path) -> Result<(LoadedImage, CleanResult), AppError> {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !path.is_file() {
        return Err(AppError::new("file_not_found", path.display().to_string()));
    }
    if !SUPPORTED_EXTENSIONS.contains(&extension.as_str()) {
        return Err(AppError::new("unsupported_format", extension));
    }

    let reader = image::ImageReader::open(path)
        .map_err(|error| AppError::new("decode_failed", error.to_string()))?
        .with_guessed_format()
        .map_err(|error| AppError::new("decode_failed", error.to_string()))?;
    let decoded = reader
        .decode()
        .map_err(|error| AppError::new("decode_failed", error.to_string()))?;
    let decoded = apply_exif_orientation(decoded, path);

    let original_size = decoded.dimensions();
    let dpi = read_dpi(path);
    let mut rgb = to_rgb_on_white(&decoded);
    let scale = (MAX_WORK_DIM as f64 / original_size.0.max(original_size.1) as f64).min(1.0);
    if scale < 1.0 {
        let width = ((original_size.0 as f64) * scale).round().max(1.0) as u32;
        let height = ((original_size.1 as f64) * scale).round().max(1.0) as u32;
        rgb = image::imageops::resize(&rgb, width, height, FilterType::Lanczos3);
    }

    let source_preview = new_preview_path(cache, "source");
    save_rgb_preview(&rgb, &source_preview)?;

    let (width, height) = rgb.dimensions();
    let gray = luma_from_rgb(&rgb);
    let detected_invert = detect_inverted_ink(&gray, width, height);
    let auto_blur = clamp(
        (width.min(height) as f64) * 0.0065,
        2.5,
        18.0,
    );
    let auto_blur = (auto_blur * 10.0).round() / 10.0;

    let loaded = LoadedImage {
        gray,
        width,
        height,
        original_size,
        dpi,
        filename: path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("signature")
            .to_string(),
        source_preview,
        detected_invert,
        auto_blur,
    };

    let clean = run_clean(
        &loaded.gray,
        loaded.width,
        loaded.height,
        loaded.auto_blur,
        100.0,
        loaded.detected_invert,
        true,
        cache,
    )?;

    Ok((loaded, clean))
}

fn apply_exif_orientation(image: DynamicImage, path: &Path) -> DynamicImage {
    let Ok(file) = File::open(path) else {
        return image;
    };
    let mut reader = BufReader::new(file);
    let Ok(exif) = exif::Reader::new().read_from_container(&mut reader) else {
        return image;
    };
    let Some(field) = exif.get_field(exif::Tag::Orientation, exif::In::PRIMARY) else {
        return image;
    };
    let value = field.value.get_uint(0).unwrap_or(1);
    match value {
        2 => image.fliph(),
        3 => image.rotate180(),
        4 => image.flipv(),
        5 => image.rotate90().fliph(),
        6 => image.rotate90(),
        7 => image.rotate270().fliph(),
        8 => image.rotate270(),
        _ => image,
    }
}

fn to_rgb_on_white(image: &DynamicImage) -> RgbImage {
    if image.color().has_alpha() {
        let rgba = image.to_rgba8();
        let (width, height) = rgba.dimensions();
        let mut output = RgbImage::new(width, height);
        for (x, y, pixel) in rgba.enumerate_pixels() {
            let alpha = pixel[3] as u32;
            let blend = |channel: u8| -> u8 {
                ((channel as u32 * alpha + 255 * (255 - alpha)) / 255) as u8
            };
            output.put_pixel(
                x,
                y,
                Rgb([blend(pixel[0]), blend(pixel[1]), blend(pixel[2])]),
            );
        }
        output
    } else {
        image.to_rgb8()
    }
}

fn luma_from_rgb(image: &RgbImage) -> Vec<u8> {
    let mut gray = Vec::with_capacity((image.width() * image.height()) as usize);
    for pixel in image.pixels() {
        let value = 0.299 * pixel[0] as f32 + 0.587 * pixel[1] as f32 + 0.114 * pixel[2] as f32;
        gray.push(clamp_f32(value, 0.0, 255.0).round() as u8);
    }
    gray
}

fn save_rgb_preview(image: &RgbImage, path: &Path) -> Result<(), AppError> {
    let (width, height) = image.dimensions();
    let preview = if width.max(height) > PREVIEW_MAX_DIM {
        let scale = PREVIEW_MAX_DIM as f64 / width.max(height) as f64;
        let new_width = ((width as f64) * scale).round().max(1.0) as u32;
        let new_height = ((height as f64) * scale).round().max(1.0) as u32;
        image::imageops::resize(image, new_width, new_height, FilterType::Lanczos3)
    } else {
        image.clone()
    };
    preview
        .save_with_format(path, ImageFormat::Png)
        .map_err(|error| AppError::new("preview_failed", error.to_string()))
}

fn save_gray_preview(gray: &[u8], width: u32, height: u32, path: &Path) -> Result<(), AppError> {
    let image = image::GrayImage::from_raw(width, height, gray.to_vec())
        .ok_or_else(|| AppError::plain("preview_failed"))?;
    let preview = if width.max(height) > PREVIEW_MAX_DIM {
        let scale = PREVIEW_MAX_DIM as f64 / width.max(height) as f64;
        let new_width = ((width as f64) * scale).round().max(1.0) as u32;
        let new_height = ((height as f64) * scale).round().max(1.0) as u32;
        image::imageops::resize(&image, new_width, new_height, FilterType::Lanczos3)
    } else {
        image
    };
    preview
        .save_with_format(path, ImageFormat::Png)
        .map_err(|error| AppError::new("preview_failed", error.to_string()))
}

fn read_dpi(path: &Path) -> Option<(f64, f64)> {
    let mut file = File::open(path).ok()?;
    let mut buffer = vec![0u8; 96 * 1024];
    let read = file.read(&mut buffer).ok()?;
    let bytes = &buffer[..read];

    let dpi = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        read_png_dpi(bytes)
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        read_jpeg_dpi(bytes)
    } else {
        None
    }?;

    if (20.0..=2400.0).contains(&dpi.0) && (20.0..=2400.0).contains(&dpi.1) {
        Some(dpi)
    } else {
        None
    }
}

fn read_png_dpi(bytes: &[u8]) -> Option<(f64, f64)> {
    let mut offset = 8usize;
    while offset + 8 <= bytes.len() {
        let length = u32::from_be_bytes(bytes[offset..offset + 4].try_into().ok()?) as usize;
        let kind = &bytes[offset + 4..offset + 8];
        let data_start = offset + 8;
        if data_start + length > bytes.len() {
            break;
        }
        if kind == b"pHYs" && length >= 9 && bytes[data_start + 8] == 1 {
            let x = u32::from_be_bytes(bytes[data_start..data_start + 4].try_into().ok()?) as f64;
            let y =
                u32::from_be_bytes(bytes[data_start + 4..data_start + 8].try_into().ok()?) as f64;
            return Some((x * 0.0254, y * 0.0254));
        }
        offset = data_start + length + 4;
    }
    None
}

fn read_jpeg_dpi(bytes: &[u8]) -> Option<(f64, f64)> {
    let mut offset = 2usize;
    while offset + 4 <= bytes.len() {
        if bytes[offset] != 0xFF {
            offset += 1;
            continue;
        }
        let marker = bytes[offset + 1];
        if marker == 0xD9 || marker == 0xDA {
            break;
        }
        let length = u16::from_be_bytes([bytes[offset + 2], bytes[offset + 3]]) as usize;
        if length < 2 || offset + 2 + length > bytes.len() {
            break;
        }
        if marker == 0xE0 && length >= 14 {
            let data = &bytes[offset + 4..offset + 2 + length];
            if data.starts_with(b"JFIF\0") {
                let units = data[7];
                let x = u16::from_be_bytes([data[8], data[9]]) as f64;
                let y = u16::from_be_bytes([data[10], data[11]]) as f64;
                if x > 0.0 && y > 0.0 {
                    return match units {
                        1 => Some((x, y)),
                        2 => Some((x * 2.54, y * 2.54)),
                        _ => None,
                    };
                }
            }
        }
        offset += 2 + length;
    }
    None
}

// ---------------------------------------------------------------------------
// Clean-up

fn histogram(gray: &[u8]) -> [u64; 256] {
    let mut hist = [0u64; 256];
    for &value in gray {
        hist[value as usize] += 1;
    }
    hist
}

fn percentile(hist: &[u64; 256], total: u64, fraction: f64) -> f64 {
    if total == 0 {
        return 0.0;
    }
    let target = (total as f64 * fraction).round() as u64;
    let mut cumulative = 0u64;
    for (value, count) in hist.iter().enumerate() {
        cumulative += *count;
        if cumulative >= target {
            return value as f64;
        }
    }
    255.0
}

pub fn otsu_threshold(gray: &[u8]) -> u8 {
    if gray.is_empty() {
        return 160;
    }
    let hist = histogram(gray);
    let total = gray.len() as f64;
    let sum_total: f64 = hist
        .iter()
        .enumerate()
        .map(|(value, count)| value as f64 * *count as f64)
        .sum();
    let mut weight_background = 0.0;
    let mut sum_background = 0.0;
    let mut best_threshold = 160usize;
    let mut best_variance = -1.0;
    for threshold in 0..256 {
        weight_background += hist[threshold] as f64;
        if weight_background == 0.0 {
            continue;
        }
        let weight_foreground = total - weight_background;
        if weight_foreground <= 0.0 {
            break;
        }
        sum_background += threshold as f64 * hist[threshold] as f64;
        let mean_background = sum_background / weight_background;
        let mean_foreground = (sum_total - sum_background) / weight_foreground;
        let delta = mean_background - mean_foreground;
        let variance = weight_background * weight_foreground * delta * delta;
        if variance > best_variance {
            best_variance = variance;
            best_threshold = threshold;
        }
    }
    clamp(best_threshold as f64 + 1.0, 35.0, 235.0) as u8
}

pub fn detect_inverted_ink(gray: &[u8], width: u32, height: u32) -> bool {
    if width < 8 || height < 8 {
        return false;
    }
    let x0 = (width as f64 * 0.05) as u32;
    let x1 = ((width as f64 * 0.95) as u32).max(x0 + 1).min(width);
    let y0 = (height as f64 * 0.08) as u32;
    let y1 = ((height as f64 * 0.92) as u32).max(y0 + 1).min(height);
    let mut hist = [0u64; 256];
    let mut total = 0u64;
    for y in y0..y1 {
        let row = (y * width) as usize;
        for x in x0..x1 {
            hist[gray[row + x as usize] as usize] += 1;
            total += 1;
        }
    }
    let median = percentile(&hist, total, 0.5);
    let upper = percentile(&hist, total, 0.75);
    median < 104.0 && upper < 172.0
}

fn gaussian_kernel(sigma: f32) -> (Vec<f32>, i32) {
    let radius = ((sigma * 3.2).ceil() as i32).max(1);
    let denominator = 2.0 * sigma * sigma;
    let mut weights = Vec::with_capacity((radius * 2 + 1) as usize);
    let mut sum = 0.0f32;
    for offset in -radius..=radius {
        let weight = (-((offset * offset) as f32) / denominator).exp();
        weights.push(weight);
        sum += weight;
    }
    for weight in &mut weights {
        *weight /= sum;
    }
    (weights, radius)
}

fn gaussian_blur(source: &[f32], width: usize, height: usize, sigma: f32) -> Vec<f32> {
    if sigma <= 0.01 {
        return source.to_vec();
    }
    let (kernel, radius) = gaussian_kernel(sigma);
    let mut horizontal = vec![0f32; source.len()];
    horizontal
        .par_chunks_mut(width)
        .enumerate()
        .for_each(|(y, row)| {
            let base = y * width;
            for x in 0..width {
                let mut sum = 0.0f32;
                for (index, weight) in kernel.iter().enumerate() {
                    let offset = x as i32 + index as i32 - radius;
                    let clamped = offset.clamp(0, width as i32 - 1) as usize;
                    sum += source[base + clamped] * weight;
                }
                row[x] = sum;
            }
        });

    let mut output = vec![0f32; source.len()];
    output
        .par_chunks_mut(width)
        .enumerate()
        .for_each(|(y, row)| {
            for x in 0..width {
                let mut sum = 0.0f32;
                for (index, weight) in kernel.iter().enumerate() {
                    let offset = y as i32 + index as i32 - radius;
                    let clamped = offset.clamp(0, height as i32 - 1) as usize;
                    sum += horizontal[clamped * width + x] * weight;
                }
                row[x] = sum;
            }
        });
    output
}

fn paper_background(working: &[f32], width: usize, height: usize, radius: f64, smart: bool) -> Vec<f32> {
    let sigma = (radius * 0.55).max(0.55) as f32;
    if !smart {
        return gaussian_blur(working, width, height, sigma);
    }

    let mut bytes = vec![0u8; working.len()];
    for (index, value) in working.iter().enumerate() {
        bytes[index] = clamp_f32(*value, 0.0, 255.0) as u8;
    }
    let threshold = otsu_threshold(&bytes) as f32;
    let ink: Vec<bool> = working.iter().map(|value| *value < threshold).collect();
    if !ink.iter().any(|value| *value) {
        return gaussian_blur(working, width, height, sigma);
    }

    let mut plate = vec![f32::NAN; working.len()];
    let mut queue: VecDeque<u32> = VecDeque::with_capacity(working.len() / 2);
    for (index, is_ink) in ink.iter().enumerate() {
        if !*is_ink {
            plate[index] = working[index];
            queue.push_back(index as u32);
        }
    }

    let width_i = width as i32;
    let height_i = height as i32;
    while let Some(index) = queue.pop_front() {
        let value = plate[index as usize];
        let x = (index as i32) % width_i;
        let y = (index as i32) / width_i;
        for dy in -1..=1 {
            for dx in -1..=1 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let nx = x + dx;
                let ny = y + dy;
                if nx < 0 || ny < 0 || nx >= width_i || ny >= height_i {
                    continue;
                }
                let neighbor = (ny * width_i + nx) as usize;
                if plate[neighbor].is_nan() {
                    plate[neighbor] = value;
                    queue.push_back(neighbor as u32);
                }
            }
        }
    }

    gaussian_blur(&plate, width, height, sigma)
}

pub fn clean_gray(
    gray: &[u8],
    width: u32,
    height: u32,
    blur_radius: f64,
    strength: f64,
    invert: bool,
    smart_background: bool,
) -> (Vec<u8>, u8, f64) {
    let width_usize = width as usize;
    let height_usize = height as usize;
    let mut working: Vec<f32> = Vec::with_capacity(gray.len());
    for &value in gray {
        let value = value as f32;
        working.push(if invert { 255.0 - value } else { value });
    }

    let alpha = (clamp(strength, 0.0, 100.0) / 100.0) as f32;
    let radius = blur_radius.max(0.0);

    let cleaned_float = if radius < 0.65 || alpha <= 0.001 {
        working
    } else {
        let background = paper_background(
            &working,
            width_usize,
            height_usize,
            radius,
            smart_background,
        );
        let mut cleaned = vec![0f32; working.len()];
        for index in 0..working.len() {
            let divided = clamp_f32(
                working[index] * (255.0 / background[index].max(2.0)),
                0.0,
                255.0,
            );
            cleaned[index] = working[index] * (1.0 - alpha) + divided * alpha;
        }

        let mut bytes = vec![0u8; cleaned.len()];
        for (index, value) in cleaned.iter().enumerate() {
            bytes[index] = clamp_f32(*value, 0.0, 255.0) as u8;
        }
        let hist = histogram(&bytes);
        let total = bytes.len() as u64;
        let paper = percentile(&hist, total, 0.97);
        if paper > 195.0 && paper < 254.5 {
            let factor = 255.0 / paper as f32;
            for value in &mut cleaned {
                *value = clamp_f32(*value * factor, 0.0, 255.0);
            }
        }
        cleaned
    };

    let mut cleaned_bytes = vec![0u8; cleaned_float.len()];
    for (index, value) in cleaned_float.iter().enumerate() {
        cleaned_bytes[index] = clamp_f32(*value, 0.0, 255.0) as u8;
    }
    let threshold = otsu_threshold(&cleaned_bytes);
    let ink = cleaned_bytes
        .iter()
        .filter(|value| **value < threshold)
        .count();
    let coverage = ink as f64 / cleaned_bytes.len().max(1) as f64;
    (cleaned_bytes, threshold, coverage)
}

#[allow(clippy::too_many_arguments)]
pub fn run_clean(
    gray: &[u8],
    width: u32,
    height: u32,
    blur_radius: f64,
    strength: f64,
    invert: bool,
    smart_background: bool,
    cache: &Path,
) -> Result<CleanResult, AppError> {
    let started = Instant::now();
    let (cleaned, threshold, coverage) = clean_gray(
        gray,
        width,
        height,
        blur_radius,
        strength,
        invert,
        smart_background,
    );
    let preview = new_preview_path(cache, "clean");
    save_gray_preview(&cleaned, width, height, &preview)?;
    Ok(CleanResult {
        gray: cleaned,
        width,
        height,
        auto_threshold: threshold,
        coverage,
        preview,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

pub fn suggested_output_width_mm(
    dpi: Option<(f64, f64)>,
    working_size: (u32, u32),
    original_size: (u32, u32),
) -> f64 {
    if let Some((dpi_x, _)) = dpi {
        if dpi_x > 0.0 {
            let width = original_size.0 as f64 / dpi_x * 25.4;
            return (clamp(width, 30.0, 220.0) * 10.0).round() / 10.0;
        }
    }
    let aspect = working_size.0 as f64 / working_size.1.max(1) as f64;
    if aspect > 4.5 {
        150.0
    } else {
        100.0
    }
}
