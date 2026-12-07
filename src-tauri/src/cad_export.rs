use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::models::{AppError, ConverterPayload, ExportPayload, VectorResult};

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

#[derive(Debug, Clone)]
pub struct DwgConverter {
    pub kind: String,
    pub path: PathBuf,
    pub label: String,
}

pub fn converter_payload(converter: Option<&DwgConverter>) -> ConverterPayload {
    match converter {
        Some(converter) => ConverterPayload {
            available: true,
            kind: converter.kind.clone(),
            label: converter.label.clone(),
            detail: converter.path.display().to_string(),
        },
        None => ConverterPayload {
            available: false,
            kind: "none".to_string(),
            label: String::new(),
            detail: String::new(),
        },
    }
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

struct DxfWriter {
    output: String,
    next_handle: u64,
}

impl DxfWriter {
    fn new() -> Self {
        Self {
            output: String::with_capacity(256 * 1024),
            next_handle: 0x100,
        }
    }

    fn pair(&mut self, code: i32, value: impl std::fmt::Display) {
        let _ = writeln!(self.output, "{}", code);
        let _ = writeln!(self.output, "{}", value);
    }

    fn real(&mut self, code: i32, value: f64) {
        self.pair(code, format!("{:.6}", value));
    }

    fn handle(&mut self) -> String {
        let value = format!("{:X}", self.next_handle);
        self.next_handle += 1;
        value
    }

    fn header(&mut self, bounds: [f64; 4]) {
        self.pair(0, "SECTION");
        self.pair(2, "HEADER");
        self.pair(9, "$ACADVER");
        self.pair(1, "AC1027");
        self.pair(9, "$DWGCODEPAGE");
        self.pair(3, "ANSI_1252");
        self.pair(9, "$HANDSEED");
        self.pair(5, "FFFF");
        self.pair(9, "$INSBASE");
        self.real(10, 0.0);
        self.real(20, 0.0);
        self.real(30, 0.0);
        self.pair(9, "$EXTMIN");
        self.real(10, bounds[0]);
        self.real(20, bounds[1]);
        self.real(30, 0.0);
        self.pair(9, "$EXTMAX");
        self.real(10, bounds[2]);
        self.real(20, bounds[3]);
        self.real(30, 0.0);
        self.pair(9, "$LIMMIN");
        self.real(10, bounds[0]);
        self.real(20, bounds[1]);
        self.pair(9, "$LIMMAX");
        self.real(10, bounds[2]);
        self.real(20, bounds[3]);
        self.pair(9, "$INSUNITS");
        self.pair(70, 4);
        self.pair(9, "$MEASUREMENT");
        self.pair(70, 1);
        self.pair(9, "$LUNITS");
        self.pair(70, 2);
        self.pair(9, "$LUPREC");
        self.pair(70, 4);
        self.pair(9, "$AUNITS");
        self.pair(70, 0);
        self.pair(9, "$AUPREC");
        self.pair(70, 2);
        self.pair(9, "$PROJECTNAME");
        self.pair(1, "Curio Trace");
        self.pair(0, "ENDSEC");
    }

    fn tables(&mut self, lineweight: i32) {
        self.pair(0, "SECTION");
        self.pair(2, "TABLES");

        self.pair(0, "TABLE");
        self.pair(2, "LTYPE");
        self.pair(5, "5");
        self.pair(330, "0");
        self.pair(100, "AcDbSymbolTable");
        self.pair(70, 1);
        self.pair(0, "LTYPE");
        self.pair(5, "14");
        self.pair(330, "5");
        self.pair(100, "AcDbSymbolTableRecord");
        self.pair(100, "AcDbLinetypeTableRecord");
        self.pair(2, "CONTINUOUS");
        self.pair(70, 0);
        self.pair(3, "Solid line");
        self.pair(72, 65);
        self.pair(73, 0);
        self.real(40, 0.0);
        self.pair(0, "ENDTAB");

        self.pair(0, "TABLE");
        self.pair(2, "LAYER");
        self.pair(5, "2");
        self.pair(330, "0");
        self.pair(100, "AcDbSymbolTable");
        self.pair(70, 4);
        for (handle, name, layer_lineweight) in [
            ("30", "0", 0),
            ("31", "CENTERLINE", lineweight),
            ("32", "OUTLINE", lineweight),
            ("33", "FILL", lineweight),
        ] {
            self.pair(0, "LAYER");
            self.pair(5, handle);
            self.pair(330, "2");
            self.pair(100, "AcDbSymbolTableRecord");
            self.pair(100, "AcDbLayerTableRecord");
            self.pair(2, name);
            self.pair(70, 0);
            self.pair(62, 7);
            self.pair(6, "CONTINUOUS");
            self.pair(370, layer_lineweight);
        }
        self.pair(0, "ENDTAB");

        self.pair(0, "TABLE");
        self.pair(2, "BLOCK_RECORD");
        self.pair(5, "1");
        self.pair(330, "0");
        self.pair(100, "AcDbSymbolTable");
        self.pair(70, 2);
        for (handle, name) in [("1F", "*Model_Space"), ("1B", "*Paper_Space")] {
            self.pair(0, "BLOCK_RECORD");
            self.pair(5, handle);
            self.pair(330, "1");
            self.pair(100, "AcDbSymbolTableRecord");
            self.pair(100, "AcDbBlockTableRecord");
            self.pair(2, name);
        }
        self.pair(0, "ENDTAB");
        self.pair(0, "ENDSEC");
    }

    fn blocks(&mut self) {
        self.pair(0, "SECTION");
        self.pair(2, "BLOCKS");
        for (record, begin, end, name) in [
            ("1F", "20", "21", "*Model_Space"),
            ("1B", "22", "23", "*Paper_Space"),
        ] {
            self.pair(0, "BLOCK");
            self.pair(5, begin);
            self.pair(330, record);
            self.pair(100, "AcDbEntity");
            self.pair(8, "0");
            self.pair(100, "AcDbBlockBegin");
            self.pair(2, name);
            self.pair(70, 0);
            self.real(10, 0.0);
            self.real(20, 0.0);
            self.real(30, 0.0);
            self.pair(3, name);
            self.pair(1, "");
            self.pair(0, "ENDBLK");
            self.pair(5, end);
            self.pair(330, record);
            self.pair(100, "AcDbEntity");
            self.pair(8, "0");
            self.pair(100, "AcDbBlockEnd");
        }
        self.pair(0, "ENDSEC");
    }

    fn begin_entities(&mut self) {
        self.pair(0, "SECTION");
        self.pair(2, "ENTITIES");
    }

    fn entities_end(&mut self) {
        self.pair(0, "ENDSEC");
    }

    fn objects(&mut self) {
        self.pair(0, "SECTION");
        self.pair(2, "OBJECTS");
        self.pair(0, "DICTIONARY");
        self.pair(5, "C");
        self.pair(330, "0");
        self.pair(100, "AcDbDictionary");
        self.pair(281, 1);
        self.pair(3, "ACAD_GROUP");
        self.pair(350, "D");
        self.pair(0, "DICTIONARY");
        self.pair(5, "D");
        self.pair(330, "C");
        self.pair(100, "AcDbDictionary");
        self.pair(281, 1);
        self.pair(0, "ENDSEC");
    }

    fn polyline(
        &mut self,
        layer: &str,
        points: &[[f64; 2]],
        closed: bool,
        lineweight: i32,
    ) -> bool {
        if points.len() < 2 {
            return false;
        }
        let handle = self.handle();
        self.pair(0, "LWPOLYLINE");
        self.pair(5, handle);
        self.pair(330, "1F");
        self.pair(100, "AcDbEntity");
        self.pair(8, layer);
        self.pair(6, "BYLAYER");
        self.pair(370, lineweight);
        self.pair(100, "AcDbPolyline");
        self.pair(90, points.len());
        self.pair(70, if closed { 1 } else { 0 });
        self.real(43, 0.0);
        for point in points {
            self.real(10, point[0]);
            self.real(20, point[1]);
        }
        true
    }

    fn hatch(
        &mut self,
        outer: &[[f64; 2]],
        holes: &[Vec<[f64; 2]>],
        lineweight: i32,
    ) -> bool {
        if outer.len() < 3 {
            return false;
        }
        let handle = self.handle();
        self.pair(0, "HATCH");
        self.pair(5, handle);
        self.pair(330, "1F");
        self.pair(100, "AcDbEntity");
        self.pair(8, "FILL");
        self.pair(6, "BYLAYER");
        self.pair(370, lineweight);
        self.pair(100, "AcDbHatch");
        self.real(10, 0.0);
        self.real(20, 0.0);
        self.real(30, 0.0);
        self.real(210, 0.0);
        self.real(220, 0.0);
        self.real(230, 1.0);
        self.pair(2, "SOLID");
        self.pair(70, 1);
        self.pair(71, 0);
        self.pair(91, holes.len() + 1);

        let polygon_path = |writer: &mut Self, points: &[[f64; 2]], flag: i32| {
            writer.pair(92, flag);
            writer.pair(72, 0);
            writer.pair(73, 1);
            writer.pair(93, points.len());
            for point in points {
                writer.real(10, point[0]);
                writer.real(20, point[1]);
            }
            writer.pair(97, 0);
        };

        polygon_path(self, outer, 3);
        for hole in holes {
            if hole.len() >= 3 {
                polygon_path(self, hole, 2);
            }
        }

        self.pair(75, 0);
        self.pair(76, 1);
        self.pair(98, 0);
        true
    }

    fn finish(mut self) -> String {
        self.pair(0, "EOF");
        self.output
    }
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

fn build_dxf(
    result: &VectorResult,
    width_mm: f64,
    line_weight_mm: f64,
) -> Result<(String, f64, f64, usize), AppError> {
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

    let mut writer = DxfWriter::new();
    writer.header([
        0.0,
        0.0,
        width_mm.max(1.0),
        height_mm.max(1.0),
    ]);
    writer.tables(lineweight);
    writer.blocks();
    writer.begin_entities();

    let mut entity_count = 0usize;
    let mut transformed: Vec<Vec<[f64; 2]>> = Vec::with_capacity(result.paths.len());
    for path in &result.paths {
        let points: Vec<[f64; 2]> = path.points.iter().map(|point| transform.apply(*point)).collect();
        let points = clean_points(&points);
        if writer.polyline(layer, &points, path.closed, lineweight) {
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
            if writer.hatch(&outer, &holes, lineweight) {
                entity_count += 1;
            }
        }
    }

    writer.entities_end();
    writer.objects();
    if entity_count == 0 {
        return Err(AppError::plain("no_vector"));
    }
    Ok((writer.finish(), transform.width_mm, transform.height_mm, entity_count))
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
    let (content, actual_width, actual_height, entities) =
        build_dxf(result, width_mm, line_weight_mm)?;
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
    let (content, actual_width, actual_height, entities) =
        build_dxf(result, width_mm, line_weight_mm)?;

    let converters = find_dwg_converters();
    if converters.is_empty() {
        return Err(AppError::plain("dwg_unavailable"));
    }

    let work = temp_dir("dwg");
    fs::create_dir_all(&work)?;
    let input = work.join("input.dxf");
    fs::write(&input, content)?;

    let mut errors: Vec<String> = Vec::new();
    let mut used: Option<DwgConverter> = None;
    for converter in &converters {
        match convert_with_autocad(converter, &work, &target) {
            Ok(()) => {
                used = Some(converter.clone());
                break;
            }
            Err(error) => errors.push(format!("{}: {}", converter.label, error)),
        }
    }
    let _ = fs::remove_dir_all(&work);

    let Some(converter) = used else {
        return Err(AppError::new("dwg_failed", errors.join("\n")));
    };
    Ok(ExportOutcome {
        path: target,
        format: "dwg".to_string(),
        width_mm: actual_width,
        height_mm: actual_height,
        entities,
        backend: converter.label,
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

fn temp_dir(prefix: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("curio_trace_{prefix}_{stamp:x}"))
}

fn silence(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
}

fn convert_with_autocad(
    converter: &DwgConverter,
    work: &Path,
    target: &Path,
) -> Result<(), AppError> {
    let input = work.join("input.dxf");
    let output = work.join("output.dwg");
    let script = work.join("convert.scr");
    let work_text = work.display().to_string();
    if !work_text.is_ascii() {
        return Err(AppError::new("dwg_failed", "temp path is not ASCII"));
    }
    let content = format!(
        "(setvar \"FILEDIA\" 0)\n(command \"_.DXFIN\" \"{}\")\n(command \"_.SAVEAS\" \"2018\" \"{}\")\n(command \"_.QUIT\")\n",
        input.display().to_string().replace('\\', "/"),
        output.display().to_string().replace('\\', "/")
    );
    fs::write(&script, content)?;
    let mut command = Command::new(&converter.path);
    command
        .arg("/s")
        .arg(&script)
        .current_dir(std::env::temp_dir());
    silence(&mut command);
    let result = command
        .output()
        .map_err(|error| AppError::new("dwg_failed", error.to_string()))?;
    if !output.is_file() || fs::metadata(&output).map(|meta| meta.len()).unwrap_or(0) < 128 {
        return Err(AppError::new(
            "dwg_failed",
            format!("exit {} {}", result.status, tail_text(&result.stdout)),
        ));
    }
    fs::copy(&output, target)?;
    Ok(())
}

fn add_candidate(candidates: &mut Vec<PathBuf>, path: PathBuf) {
    if path.is_file() && !candidates.iter().any(|item| item == &path) {
        candidates.push(path);
    }
}

fn program_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    for variable in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"] {
        if let Ok(value) = std::env::var(variable) {
            let path = PathBuf::from(value);
            if !dirs.contains(&path) {
                dirs.push(path);
            }
        }
    }
    for fallback in [r"C:\Program Files", r"D:\Program Files"] {
        let path = PathBuf::from(fallback);
        if path.is_dir() && !dirs.contains(&path) {
            dirs.push(path);
        }
    }
    dirs
}

fn tail_text(data: &[u8]) -> String {
    let text = String::from_utf8_lossy(data);
    let chars: Vec<char> = text.chars().collect();
    let start = chars.len().saturating_sub(600);
    chars[start..].iter().collect()
}

fn find_executable(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for folder in std::env::split_paths(&path) {
        let candidate = folder.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn autocad_version_key(path: &Path) -> Vec<i32> {
    let name = path
        .parent()
        .and_then(|parent| parent.file_name())
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .replace("AutoCAD", "")
        .replace('-', " ");
    name.split_whitespace()
        .filter_map(|token| token.parse::<i32>().ok())
        .collect()
}

pub fn find_dwg_converters() -> Vec<DwgConverter> {
    let mut autocad: Vec<PathBuf> = Vec::new();
    if let Ok(override_path) = std::env::var("SIGNATURE_TO_CAD_ACCORE") {
        add_candidate(&mut autocad, PathBuf::from(override_path));
    }
    for base in program_dirs() {
        let autodesk = base.join("Autodesk");
        if let Ok(entries) = fs::read_dir(&autodesk) {
            for entry in entries.flatten() {
                let folder = entry.path();
                add_candidate(&mut autocad, folder.join("accoreconsole.exe"));
            }
        }
    }
    if let Some(found) = find_executable("accoreconsole.exe") {
        add_candidate(&mut autocad, found);
    }
    autocad.sort_by(|a, b| autocad_version_key(b).cmp(&autocad_version_key(a)));

    autocad
        .into_iter()
        .map(|path| {
            let label = path
                .parent()
                .and_then(|parent| parent.file_name())
                .and_then(|value| value.to_str())
                .unwrap_or("AutoCAD")
                .to_string();
            DwgConverter {
                kind: "autocad".to_string(),
                label,
                path,
            }
        })
        .collect()
}

pub fn detect_dwg_converter() -> Option<DwgConverter> {
    find_dwg_converters().into_iter().next()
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

