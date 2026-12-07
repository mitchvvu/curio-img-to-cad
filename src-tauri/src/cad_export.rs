use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use acadrust::entities::hatch::{BoundaryEdge, BoundaryPath, Hatch, HatchStyleType, PolylineEdge};
use acadrust::{
    CadDocument, Color, DxfVersion, DxfWriter, DwgWriter, EntityType, Layer, LineWeight, LwPolyline,
    Vector2,
};

use crate::models::{AppError, ExportPayload, VectorResult};

const VALID_LINEWEIGHTS: [i32; 24] = [
    0, 5, 9, 13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140, 158,
    200, 211,
];

#[derive(Debug, Clone)]
pub struct ExportOutcome {
    pub path: PathBuf,
    pub format: String,
    pub width_mm: f64,
    pub height_mm: f64,
    pub entities: usize,
    pub backend: String,
    pub elapsed_ms: u64,
}

fn nearest_lineweight(value: i32) -> i32 {
    let value = value.clamp(0, 211);
    *VALID_LINEWEIGHTS
        .iter()
        .min_by_key(|candidate| (*candidate - value).abs())
        .unwrap_or(&25)
}

fn clean_points(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    if points.is_empty() {
        return Vec::new();
    }
    let mut result = vec![points[0]];
    for point in &points[1..] {
        let last = result[result.len() - 1];
        let dx = point[0] - last[0];
        let dy = point[1] - last[1];
        if (dx * dx + dy * dy).sqrt() > 1e-7 {
            result.push(*point);
        }
    }
    if result.len() >= 2 {
        let first = result[0];
        let last = result[result.len() - 1];
        if (first[0] - last[0]).abs() < 1e-7 && (first[1] - last[1]).abs() < 1e-7 {
            result.pop();
        }
    }
    result
}

fn signed_area(points: &[[f64; 2]]) -> f64 {
    if points.len() < 3 {
        return 0.0;
    }
    let mut sum = 0.0;
    for index in 0..points.len() {
        let current = points[index];
        let next = points[(index + 1) % points.len()];
        sum += current[0] * next[1] - next[0] * current[1];
    }
    0.5 * sum
}

/// Add the layers that exported geometry is placed on.
fn add_layers(document: &mut CadDocument, lineweight: i32) {
    for name in ["CENTERLINE", "OUTLINE", "FILL"] {
        let mut layer = Layer::new(name);
        layer.color = Color::WHITE;
        layer.line_weight = LineWeight::from_value(lineweight as i16);
        let _ = document.layers.add(layer);
    }
}

fn polyline_entity(
    layer: &str,
    points: &[[f64; 2]],
    closed: bool,
    lineweight: i32,
) -> LwPolyline {
    let mut polyline = LwPolyline::from_points(
        points
            .iter()
            .map(|point| Vector2::new(point[0], point[1]))
            .collect(),
    );
    polyline.is_closed = closed;
    polyline.common.layer = layer.to_string();
    polyline.common.color = Color::ByLayer;
    polyline.common.line_weight = LineWeight::from_value(lineweight as i16);
    polyline
}

fn polygon_path(points: &[[f64; 2]], external: bool) -> BoundaryPath {
    let mut path = BoundaryPath::new();
    path.flags.set_external(external);
    let vertices = points
        .iter()
        .map(|point| Vector2::new(point[0], point[1]))
        .collect();
    path.add_edge(BoundaryEdge::Polyline(PolylineEdge::new(vertices, true)));
    path
}

fn hatch_entity(outer: &[[f64; 2]], holes: &[Vec<[f64; 2]>], lineweight: i32) -> Option<Hatch> {
    if outer.len() < 3 {
        return None;
    }
    let mut hatch = Hatch::solid();
    hatch.common.layer = "FILL".to_string();
    hatch.common.color = Color::ByLayer;
    hatch.common.line_weight = LineWeight::from_value(lineweight as i16);
    hatch.style = HatchStyleType::Normal;
    hatch.add_path(polygon_path(outer, true));
    for hole in holes {
        if hole.len() >= 3 {
            hatch.add_path(polygon_path(hole, false));
        }
    }
    Some(hatch)
}

struct Transform {
    min_x: f64,
    max_y: f64,
    scale: f64,
    width_mm: f64,
    height_mm: f64,
}

impl Transform {
    fn apply(&self, point: [f64; 2]) -> [f64; 2] {
        [
            (point[0] - self.min_x) * self.scale,
            (self.max_y - point[1]) * self.scale,
        ]
    }
}

fn build_document(
    result: &VectorResult,
    width_mm: f64,
    line_weight_mm: f64,
) -> Result<(CadDocument, f64, f64, usize), AppError> {
    if result.paths.is_empty() {
        return Err(AppError::plain("no_vector"));
    }
    let width_mm = width_mm.clamp(5.0, 2000.0);
    let mut min_x = f64::MAX;
    let mut max_x = f64::MIN;
    let mut min_y = f64::MAX;
    let mut max_y = f64::MIN;
    for path in &result.paths {
        for point in &path.points {
            min_x = min_x.min(point[0]);
            max_x = max_x.max(point[0]);
            min_y = min_y.min(point[1]);
            max_y = max_y.max(point[1]);
        }
    }
    let pixel_width = (max_x - min_x).max(1e-6);
    let pixel_height = (max_y - min_y).max(0.0);
    let scale = width_mm / pixel_width;
    let height_mm = pixel_height * scale;
    let transform = Transform {
        min_x,
        max_y,
        scale,
        width_mm,
        height_mm,
    };

    let lineweight = nearest_lineweight((line_weight_mm * 100.0).round() as i32);
    let layer = if result.mode == "centerline" {
        "CENTERLINE"
    } else {
        "OUTLINE"
    };

    let mut document = CadDocument::with_version(DxfVersion::AC1027);
    document.header.insertion_units = 4; // millimetres
    document.header.measurement = 1; // metric
    add_layers(&mut document, lineweight);

    let mut entity_count = 0usize;
    let mut transformed: Vec<Vec<[f64; 2]>> = Vec::with_capacity(result.paths.len());
    for path in &result.paths {
        let points: Vec<[f64; 2]> = path.points.iter().map(|point| transform.apply(*point)).collect();
        let points = clean_points(&points);
        if points.len() >= 2 {
            document
                .add_entity(EntityType::LwPolyline(polyline_entity(
                    layer,
                    &points,
                    path.closed,
                    lineweight,
                )))
                .map_err(|error| AppError::new("dxf_failed", error.to_string()))?;
            entity_count += 1;
        }
        transformed.push(points);
    }

    if result.mode == "outline" {
        for (index, path) in result.paths.iter().enumerate() {
            if path.depth % 2 != 0 {
                continue;
            }
            let mut outer = transformed[index].clone();
            if outer.len() < 3 {
                continue;
            }
            if signed_area(&outer) < 0.0 {
                outer.reverse();
            }
            let mut holes: Vec<Vec<[f64; 2]>> = Vec::new();
            for (child_index, child) in result.paths.iter().enumerate() {
                if child.parent != index as i32 || child.depth % 2 == 0 {
                    continue;
                }
                let mut hole = transformed[child_index].clone();
                if hole.len() < 3 {
                    continue;
                }
                if signed_area(&hole) > 0.0 {
                    hole.reverse();
                }
                holes.push(hole);
            }
            if let Some(hatch) = hatch_entity(&outer, &holes, lineweight) {
                document
                    .add_entity(EntityType::Hatch(Box::new(hatch)))
                    .map_err(|error| AppError::new("dxf_failed", error.to_string()))?;
                entity_count += 1;
            }
        }
    }

    if entity_count == 0 {
        return Err(AppError::plain("no_vector"));
    }
    Ok((document, transform.width_mm, transform.height_mm, entity_count))
}

pub fn export_dxf(
    result: &VectorResult,
    destination: &Path,
    width_mm: f64,
    line_weight_mm: f64,
) -> Result<ExportOutcome, AppError> {
    let started = Instant::now();
    let target = with_extension(destination, "dxf");
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    let (document, actual_width, actual_height, entities) =
        build_document(result, width_mm, line_weight_mm)?;
    let content = DxfWriter::new(&document)
        .write_to_vec()
        .map_err(|error| AppError::new("dxf_failed", error.to_string()))?;
    fs::write(&target, content)?;
    Ok(ExportOutcome {
        path: target,
        format: "dxf".to_string(),
        width_mm: actual_width,
        height_mm: actual_height,
        entities,
        backend: "dxf".to_string(),
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

pub fn export_dwg(
    result: &VectorResult,
    destination: &Path,
    width_mm: f64,
    line_weight_mm: f64,
) -> Result<ExportOutcome, AppError> {
    let started = Instant::now();
    let target = with_extension(destination, "dwg");
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    let (document, actual_width, actual_height, entities) =
        build_document(result, width_mm, line_weight_mm)?;
    DwgWriter::write_to_file(&target, &document)
        .map_err(|error| AppError::new("dwg_failed", error.to_string()))?;
    Ok(ExportOutcome {
        path: target,
        format: "dwg".to_string(),
        width_mm: actual_width,
        height_mm: actual_height,
        entities,
        backend: "acadrust".to_string(),
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

fn with_extension(path: &Path, extension: &str) -> PathBuf {
    if path
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.eq_ignore_ascii_case(extension))
        .unwrap_or(false)
    {
        path.to_path_buf()
    } else {
        path.with_extension(extension)
    }
}

pub fn to_export_payload(outcome: ExportOutcome) -> ExportPayload {
    ExportPayload {
        path: outcome.path.display().to_string(),
        format: outcome.format,
        width_mm: outcome.width_mm,
        height_mm: outcome.height_mm,
        entities: outcome.entities,
        backend: outcome.backend,
        elapsed_ms: outcome.elapsed_ms,
    }
}

