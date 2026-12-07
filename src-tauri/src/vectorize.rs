use std::cmp::Ordering;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use std::time::Instant;

use image::imageops::FilterType;
use image::{GrayImage, ImageFormat};

use crate::models::{AppError, VectorPath, VectorResult};
use crate::paths::new_preview_path;

const PREVIEW_MAX_DIM: u32 = 1800;
const NEIGHBOURS: [(i32, i32); 8] = [
    (-1, -1),
    (-1, 0),
    (-1, 1),
    (0, -1),
    (0, 1),
    (1, -1),
    (1, 0),
    (1, 1),
];

fn clamp(value: f64, low: f64, high: f64) -> f64 {
    value.max(low).min(high)
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

#[derive(Debug, Clone)]
struct TraceParams {
    detail: i32,
    min_area: f64,
    min_hole: f64,
    epsilon: f64,
    spur: f64,
    min_path_len: f64,
    dot_radius: f64,
    deadline: Instant,
}

const TRACE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

impl TraceParams {
    fn new(detail: i32, width: u32, height: u32) -> Self {
        let detail = detail.clamp(1, 100);
        let t = detail as f64 / 100.0;
        let pixels = (width as f64 * height as f64).max(1.0);
        let short = width.min(height).max(1) as f64;
        Self {
            detail,
            min_area: clamp(lerp(0.000095, 0.000002, t) * pixels, 3.0, 520.0),
            min_hole: clamp(lerp(0.00014, 0.000004, t) * pixels, 4.0, 700.0),
            epsilon: lerp(2.3, 0.32, t),
            spur: clamp(lerp(0.0075, 0.0009, t) * short, 2.0, 30.0),
            min_path_len: lerp(9.0, 1.4, t),
            dot_radius: (short * 0.0012).max(0.9),
            deadline: Instant::now() + TRACE_TIMEOUT,
        }
    }

    fn timed_out(&self) -> bool {
        Instant::now() >= self.deadline
    }
}

// ---------------------------------------------------------------------------
// Binary mask helpers

fn for_each_neighbour<F: FnMut(usize, usize)>(
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    mut visit: F,
) {
    for (dy, dx) in NEIGHBOURS {
        let nx = x as i32 + dx;
        let ny = y as i32 + dy;
        if nx >= 0 && ny >= 0 && (nx as usize) < width && (ny as usize) < height {
            visit(nx as usize, ny as usize);
        }
    }
}

fn remove_small_objects(mask: &[bool], width: usize, height: usize, min_area: f64) -> Vec<bool> {
    let mut output = mask.to_vec();
    let mut visited = vec![false; mask.len()];
    let mut queue: VecDeque<usize> = VecDeque::new();
    let mut component: Vec<usize> = Vec::new();
    for start in 0..mask.len() {
        if !mask[start] || visited[start] {
            continue;
        }
        visited[start] = true;
        queue.clear();
        component.clear();
        queue.push_back(start);
        component.push(start);
        while let Some(index) = queue.pop_front() {
            let x = index % width;
            let y = index / width;
            for_each_neighbour(x, y, width, height, |nx, ny| {
                let neighbour = ny * width + nx;
                if mask[neighbour] && !visited[neighbour] {
                    visited[neighbour] = true;
                    queue.push_back(neighbour);
                    component.push(neighbour);
                }
            });
        }
        if (component.len() as f64) < min_area {
            for index in &component {
                output[*index] = false;
            }
        }
    }
    output
}

fn remove_small_holes(mask: &[bool], width: usize, height: usize, min_hole: f64) -> Vec<bool> {
    let mut output = mask.to_vec();
    let mut visited = vec![false; mask.len()];
    let mut queue: VecDeque<usize> = VecDeque::new();
    let mut component: Vec<usize> = Vec::new();
    for start in 0..mask.len() {
        if mask[start] || visited[start] {
            continue;
        }
        visited[start] = true;
        queue.clear();
        component.clear();
        queue.push_back(start);
        component.push(start);
        let mut touches_border = false;
        while let Some(index) = queue.pop_front() {
            let x = index % width;
            let y = index / width;
            if x == 0 || y == 0 || x + 1 == width || y + 1 == height {
                touches_border = true;
            }
            for (dy, dx) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let nx = x as i32 + dx;
                let ny = y as i32 + dy;
                if nx < 0 || ny < 0 || nx as usize >= width || ny as usize >= height {
                    continue;
                }
                let neighbour = ny as usize * width + nx as usize;
                if !mask[neighbour] && !visited[neighbour] {
                    visited[neighbour] = true;
                    queue.push_back(neighbour);
                    component.push(neighbour);
                }
            }
        }
        if !touches_border && (component.len() as f64) < min_hole {
            for index in &component {
                output[*index] = true;
            }
        }
    }
    output
}

fn binary_closing(mask: &[bool], width: usize, height: usize) -> Vec<bool> {
    let dilate = |input: &[bool]| {
        let mut output = input.to_vec();
        for y in 0..height {
            for x in 0..width {
                if !input[y * width + x] {
                    continue;
                }
                for (dy, dx) in NEIGHBOURS {
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    if nx >= 0 && ny >= 0 && (nx as usize) < width && (ny as usize) < height {
                        output[ny as usize * width + nx as usize] = true;
                    }
                }
            }
        }
        output
    };
    let erode = |input: &[bool]| {
        let mut output = input.to_vec();
        for y in 0..height {
            for x in 0..width {
                if !input[y * width + x] {
                    continue;
                }
                let mut keep = true;
                for (dy, dx) in NEIGHBOURS {
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    if nx < 0
                        || ny < 0
                        || nx as usize >= width
                        || ny as usize >= height
                        || !input[ny as usize * width + nx as usize]
                    {
                        keep = false;
                        break;
                    }
                }
                output[y * width + x] = keep;
            }
        }
        output
    };
    erode(&dilate(mask))
}

fn build_ink_mask(
    gray: &[u8],
    width: usize,
    height: usize,
    threshold: u8,
    params: &TraceParams,
) -> Vec<bool> {
    let mut mask: Vec<bool> = gray.iter().map(|value| *value < threshold).collect();
    if !mask.iter().any(|value| *value) {
        return mask;
    }
    mask = remove_small_objects(&mask, width, height, params.min_area);
    if params.detail < 55 {
        mask = binary_closing(&mask, width, height);
    }
    mask = remove_small_holes(&mask, width, height, params.min_hole);
    remove_small_objects(&mask, width, height, params.min_area)
}

// ---------------------------------------------------------------------------
// Geometry

fn remove_duplicate_points(points: &[[f64; 2]], tolerance: f64) -> Vec<[f64; 2]> {
    if points.len() < 2 {
        return points.to_vec();
    }
    let mut keep = vec![points[0]];
    for point in &points[1..] {
        let last = keep[keep.len() - 1];
        let dx = point[0] - last[0];
        let dy = point[1] - last[1];
        if (dx * dx + dy * dy).sqrt() > tolerance {
            keep.push(*point);
        }
    }
    keep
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

fn chaikin_closed(points: &[[f64; 2]], iterations: usize) -> Vec<[f64; 2]> {
    let mut result = points.to_vec();
    for _ in 0..iterations {
        if result.len() < 4 {
            break;
        }
        let mut next = Vec::with_capacity(result.len() * 2);
        for index in 0..result.len() {
            let current = result[index];
            let following = result[(index + 1) % result.len()];
            next.push([
                current[0] * 0.75 + following[0] * 0.25,
                current[1] * 0.75 + following[1] * 0.25,
            ]);
            next.push([
                current[0] * 0.25 + following[0] * 0.75,
                current[1] * 0.25 + following[1] * 0.75,
            ]);
        }
        result = next;
    }
    result
}

fn chaikin_open(points: &[[f64; 2]], iterations: usize) -> Vec<[f64; 2]> {
    let mut result = points.to_vec();
    for _ in 0..iterations {
        if result.len() < 3 {
            break;
        }
        let mut next = Vec::with_capacity(result.len() * 2);
        next.push(result[0]);
        for index in 0..result.len() - 1 {
            let current = result[index];
            let following = result[index + 1];
            next.push([
                current[0] * 0.75 + following[0] * 0.25,
                current[1] * 0.75 + following[1] * 0.25,
            ]);
            next.push([
                current[0] * 0.25 + following[0] * 0.75,
                current[1] * 0.25 + following[1] * 0.75,
            ]);
        }
        next.push(result[result.len() - 1]);
        result = next;
    }
    result
}

fn point_segment_distance_sq(point: [f64; 2], start: [f64; 2], end: [f64; 2]) -> f64 {
    let dx = end[0] - start[0];
    let dy = end[1] - start[1];
    let length_sq = dx * dx + dy * dy;
    if length_sq <= 1e-12 {
        let px = point[0] - start[0];
        let py = point[1] - start[1];
        return px * px + py * py;
    }
    let t = (((point[0] - start[0]) * dx + (point[1] - start[1]) * dy) / length_sq).clamp(0.0, 1.0);
    let px = point[0] - (start[0] + t * dx);
    let py = point[1] - (start[1] + t * dy);
    px * px + py * py
}

fn rdp(points: &[[f64; 2]], epsilon: f64) -> Vec<[f64; 2]> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let epsilon_sq = epsilon * epsilon;
    let mut keep = vec![false; points.len()];
    keep[0] = true;
    keep[points.len() - 1] = true;
    let mut stack = vec![(0usize, points.len() - 1)];
    while let Some((start, end)) = stack.pop() {
        if end <= start + 1 {
            continue;
        }
        let mut best_index = start;
        let mut best_distance = -1.0;
        for index in start + 1..end {
            let distance = point_segment_distance_sq(points[index], points[start], points[end]);
            if distance > best_distance {
                best_distance = distance;
                best_index = index;
            }
        }
        if best_distance > epsilon_sq {
            keep[best_index] = true;
            stack.push((start, best_index));
            stack.push((best_index, end));
        }
    }
    let mut output = Vec::new();
    for (index, point) in points.iter().enumerate() {
        if keep[index] {
            output.push(*point);
        }
    }
    output
}

fn point_in_polygon(point: [f64; 2], polygon: &[[f64; 2]]) -> bool {
    if polygon.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut previous = polygon.len() - 1;
    for current in 0..polygon.len() {
        let a = polygon[current];
        let b = polygon[previous];
        if (a[1] > point[1]) != (b[1] > point[1]) {
            let delta = b[1] - a[1];
            if delta.abs() > 1e-12 {
                let x = a[0] + (point[1] - a[1]) * (b[0] - a[0]) / delta;
                if point[0] < x {
                    inside = !inside;
                }
            }
        }
        previous = current;
    }
    inside
}

fn interior_probe(polygon: &[[f64; 2]]) -> [f64; 2] {
    let mut min_y = f64::MAX;
    let mut max_y = f64::MIN;
    let mut min_x = f64::MAX;
    let mut max_x = f64::MIN;
    for point in polygon {
        min_x = min_x.min(point[0]);
        max_x = max_x.max(point[0]);
        min_y = min_y.min(point[1]);
        max_y = max_y.max(point[1]);
    }
    let scan_y = (min_y + max_y) * 0.5;
    let mut crossings = Vec::new();
    for index in 0..polygon.len() {
        let a = polygon[index];
        let b = polygon[(index + 1) % polygon.len()];
        if (a[1] <= scan_y && b[1] > scan_y) || (b[1] <= scan_y && a[1] > scan_y) {
            let delta = b[1] - a[1];
            if delta.abs() > 1e-12 {
                crossings.push(a[0] + (scan_y - a[1]) * (b[0] - a[0]) / delta);
            }
        }
    }
    crossings.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
    if crossings.len() >= 2 {
        return [(crossings[0] + crossings[1]) * 0.5, scan_y];
    }
    let mut sum = [0.0, 0.0];
    for point in polygon {
        sum[0] += point[0];
        sum[1] += point[1];
    }
    let count = polygon.len().max(1) as f64;
    let centroid = [sum[0] / count, sum[1] / count];
    if point_in_polygon(centroid, polygon) {
        centroid
    } else {
        [(min_x + max_x) * 0.5, (min_y + max_y) * 0.5]
    }
}

// ---------------------------------------------------------------------------
// Contour tracing (Moore-neighbor)

fn trace_contours(
    mask: &[bool],
    width: usize,
    height: usize,
    params: &TraceParams,
) -> Vec<Vec<[f64; 2]>> {
    let padded_width = width + 2;
    let padded_height = height + 2;
    let mut grid = vec![false; padded_width * padded_height];
    for y in 0..height {
        for x in 0..width {
            grid[(y + 1) * padded_width + (x + 1)] = mask[y * width + x];
        }
    }
    let directions: [(i32, i32); 8] = [
        (-1, 0),
        (-1, 1),
        (0, 1),
        (1, 1),
        (1, 0),
        (1, -1),
        (0, -1),
        (-1, -1),
    ];
    let direction_index = |dy: i32, dx: i32| -> usize {
        directions
            .iter()
            .position(|(a, b)| *a == dy && *b == dx)
            .unwrap_or(0)
    };
    let mut visited = vec![false; grid.len()];
    let mut contours: Vec<Vec<[f64; 2]>> = Vec::new();
    let max_steps = (padded_width * padded_height * 4).max(1024);

    for sy in 1..=height {
        if params.timed_out() {
            return contours;
        }
        for sx in 1..=width {
            let start_index = sy * padded_width + sx;
            if !grid[start_index] || visited[start_index] {
                continue;
            }
            let mut is_boundary = false;
            for (dy, dx) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let nx = sx as i32 + dx;
                let ny = sy as i32 + dy;
                if !grid[ny as usize * padded_width + nx as usize] {
                    is_boundary = true;
                    break;
                }
            }
            if !is_boundary {
                continue;
            }

            let mut px = sx as i32;
            let mut py = sy as i32;
            let mut bx = px;
            let mut by = py - 1;
            if grid[by as usize * padded_width + bx as usize] {
                let mut found_background = false;
                for (dy, dx) in directions {
                    let nx = px + dx;
                    let ny = py + dy;
                    if !grid[ny as usize * padded_width + nx as usize] {
                        bx = nx;
                        by = ny;
                        found_background = true;
                        break;
                    }
                }
                if !found_background {
                    continue;
                }
            }

            let start = (px, py);
            let mut path: Vec<(i32, i32)> = Vec::new();
            for step_index in 0..max_steps {
                if step_index % 4096 == 0 && params.timed_out() {
                    return contours;
                }
                path.push((px, py));
                let backtrack = direction_index(by - py, bx - px);
                let mut found = false;
                for step in 1..=8 {
                    let candidate = (backtrack + step) % 8;
                    let (dy, dx) = directions[candidate];
                    let qx = px + dx;
                    let qy = py + dy;
                    if grid[qy as usize * padded_width + qx as usize] {
                        let previous = (backtrack + step + 7) % 8;
                        let (bdy, bdx) = directions[previous];
                        by = py + bdy;
                        bx = px + bdx;
                        px = qx;
                        py = qy;
                        found = true;
                        break;
                    }
                }
                if !found {
                    break;
                }
                if (px, py) == start {
                    break;
                }
            }

            for &(x, y) in &path {
                visited[y as usize * padded_width + x as usize] = true;
            }
            if path.len() < 4 {
                continue;
            }
            let mut points = Vec::with_capacity(path.len());
            for (x, y) in path {
                let point = [x as f64 - 1.0, y as f64 - 1.0];
                if points.last().map_or(true, |last: &[f64; 2]| {
                    (last[0] - point[0]).abs() > 1e-9 || (last[1] - point[1]).abs() > 1e-9
                }) {
                    points.push(point);
                }
            }
            if points.len() >= 4 {
                contours.push(points);
            }
        }
    }
    contours
}

// ---------------------------------------------------------------------------
// Outline vectorisation

fn vectorize_outline(
    mask: &[bool],
    width: u32,
    height: u32,
    params: &TraceParams,
) -> Vec<VectorPath> {
    let contours = trace_contours(mask, width as usize, height as usize, params);
    let mut polygons: Vec<Vec<[f64; 2]>> = Vec::new();

    for mut contour in contours {
        if params.timed_out() {
            return Vec::new();
        }
        if contour.len() > 1 {
            let first = contour[0];
            let last = contour[contour.len() - 1];
            if (first[0] - last[0]).abs() < 1e-6 && (first[1] - last[1]).abs() < 1e-6 {
                contour.pop();
            }
        }
        if contour.len() < 4 {
            continue;
        }
        if params.detail < 78 {
            contour = chaikin_closed(&contour, 1);
        }
        if signed_area(&contour).abs() < params.min_area {
            continue;
        }
        let simplified = rdp(&contour, params.epsilon);
        let mut points = remove_duplicate_points(&simplified, 1e-6);
        if points.len() > 1 {
            let first = points[0];
            let last = points[points.len() - 1];
            if (first[0] - last[0]).abs() < 1e-6 && (first[1] - last[1]).abs() < 1e-6 {
                points.pop();
            }
        }
        if points.len() < 3 {
            continue;
        }
        let area = signed_area(&points).abs();
        if area < params.min_area.max(1.0) * 0.35 {
            continue;
        }
        polygons.push(points);
    }

    if polygons.is_empty() {
        return Vec::new();
    }

    let areas: Vec<f64> = polygons
        .iter()
        .map(|polygon| signed_area(polygon).abs())
        .collect();
    let probes: Vec<[f64; 2]> = polygons.iter().map(|polygon| interior_probe(polygon)).collect();

    let mut paths = Vec::with_capacity(polygons.len());
    for (index, polygon) in polygons.iter().enumerate() {
        if params.timed_out() {
            return Vec::new();
        }
        let probe = probes[index];
        let mut containers: Vec<usize> = Vec::new();
        for other in 0..polygons.len() {
            if other == index {
                continue;
            }
            if params.timed_out() {
                return Vec::new();
            }
            if point_in_polygon(probe, &polygons[other]) {
                containers.push(other);
            }
        }
        let depth = containers.len();
        let parent = containers
            .iter()
            .min_by(|a, b| areas[**a].partial_cmp(&areas[**b]).unwrap_or(Ordering::Equal))
            .map(|value| *value as i32)
            .unwrap_or(-1);
        paths.push(VectorPath {
            points: polygon.clone(),
            closed: true,
            depth,
            parent,
            area: areas[index],
        });
    }
    paths
}

// ---------------------------------------------------------------------------
// Centre-line vectorisation

fn zhang_suen(mask: &[bool], width: usize, height: usize, params: &TraceParams) -> Vec<bool> {
    let padded_width = width + 2;
    let padded_height = height + 2;
    let mut grid = vec![false; padded_width * padded_height];
    for y in 0..height {
        for x in 0..width {
            grid[(y + 1) * padded_width + (x + 1)] = mask[y * width + x];
        }
    }

    for _ in 0..600 {
        if params.timed_out() {
            break;
        }
        let mut changed = false;
        for step in 0..2 {
            let mut deletions: Vec<usize> = Vec::new();
            for y in 1..=height {
                for x in 1..=width {
                    let index = y * padded_width + x;
                    if !grid[index] {
                        continue;
                    }
                    let p2 = grid[(y - 1) * padded_width + x];
                    let p3 = grid[(y - 1) * padded_width + x + 1];
                    let p4 = grid[y * padded_width + x + 1];
                    let p5 = grid[(y + 1) * padded_width + x + 1];
                    let p6 = grid[(y + 1) * padded_width + x];
                    let p7 = grid[(y + 1) * padded_width + x - 1];
                    let p8 = grid[y * padded_width + x - 1];
                    let p9 = grid[(y - 1) * padded_width + x - 1];

                    let neighbours = [p2, p3, p4, p5, p6, p7, p8, p9];
                    let count = neighbours.iter().filter(|value| **value).count();
                    if !(2..=6).contains(&count) {
                        continue;
                    }
                    let sequence = [p2, p3, p4, p5, p6, p7, p8, p9, p2];
                    let mut transitions = 0;
                    for pair in sequence.windows(2) {
                        if !pair[0] && pair[1] {
                            transitions += 1;
                        }
                    }
                    if transitions != 1 {
                        continue;
                    }
                    let first = if step == 0 {
                        (!p2 || !p4 || !p6) && (!p4 || !p6 || !p8)
                    } else {
                        (!p2 || !p4 || !p8) && (!p2 || !p6 || !p8)
                    };
                    if first {
                        deletions.push(index);
                    }
                }
            }
            if !deletions.is_empty() {
                changed = true;
                for index in deletions {
                    grid[index] = false;
                }
            }
        }
        if !changed {
            break;
        }
    }

    let mut output = vec![false; width * height];
    for y in 0..height {
        for x in 0..width {
            output[y * width + x] = grid[(y + 1) * padded_width + (x + 1)];
        }
    }
    output
}

type Pixel = (i32, i32);

fn edge_key(a: Pixel, b: Pixel) -> (Pixel, Pixel) {
    if a <= b {
        (a, b)
    } else {
        (b, a)
    }
}

fn vectorize_centerline(
    mask: &[bool],
    width: u32,
    height: u32,
    params: &TraceParams,
) -> Vec<VectorPath> {
    let skeleton = zhang_suen(mask, width as usize, height as usize, params);
    if params.timed_out() {
        return Vec::new();
    }
    let mut pixels: Vec<Pixel> = Vec::new();
    for y in 0..height as usize {
        if params.timed_out() {
            return Vec::new();
        }
        for x in 0..width as usize {
            if skeleton[y * width as usize + x] {
                pixels.push((y as i32, x as i32));
            }
        }
    }
    if pixels.is_empty() {
        return Vec::new();
    }
    let pixel_set: HashSet<Pixel> = pixels.iter().copied().collect();
    let mut adjacency: HashMap<Pixel, Vec<Pixel>> = HashMap::with_capacity(pixels.len());
    for (index, &(row, col)) in pixels.iter().enumerate() {
        if index % 4096 == 0 && params.timed_out() {
            return Vec::new();
        }
        let mut neighbours = Vec::with_capacity(8);
        for (dy, dx) in NEIGHBOURS {
            let candidate = (row + dy, col + dx);
            if !pixel_set.contains(&candidate) {
                continue;
            }
            // Suppress redundant diagonal edges when an orthogonal neighbour
            // already connects the two pixels.  Without this, corners form
            // tiny 3-cycles that fragment the skeleton into many short paths.
            if dy != 0 && dx != 0 {
                let horizontal = (row, col + dx);
                let vertical = (row + dy, col);
                if pixel_set.contains(&horizontal) || pixel_set.contains(&vertical) {
                    continue;
                }
            }
            neighbours.push(candidate);
        }
        adjacency.insert((row, col), neighbours);
    }

    let mut nodes: Vec<Pixel> = adjacency
        .iter()
        .filter(|(_, neighbours)| neighbours.len() != 2)
        .map(|(pixel, _)| *pixel)
        .collect();
    nodes.sort();
    let node_set: HashSet<Pixel> = nodes.iter().copied().collect();

    let mut visited: HashSet<(Pixel, Pixel)> = HashSet::new();
    let mut raw_paths: Vec<(Vec<Pixel>, bool, usize, usize)> = Vec::new();

    for (index, &node) in nodes.iter().enumerate() {
        if index % 512 == 0 && params.timed_out() {
            return Vec::new();
        }
        let neighbours = adjacency.get(&node).cloned().unwrap_or_default();
        for neighbour in neighbours {
            let key = edge_key(node, neighbour);
            if !visited.insert(key) {
                continue;
            }
            let mut path = vec![node];
            let mut previous = node;
            let mut current = neighbour;
            let mut closed = false;
            while !node_set.contains(&current) {
                let options = match adjacency.get(&current) {
                    Some(value) if value.len() == 2 => value,
                    _ => break,
                };
                let next = if options[0] == previous {
                    options[1]
                } else {
                    options[0]
                };
                let next_key = edge_key(current, next);
                if !visited.insert(next_key) {
                    break;
                }
                path.push(current);
                previous = current;
                current = next;
            }
            if current == *path.last().unwrap() {
            } else if current == node {
                closed = true;
                path.push(current);
            } else {
                path.push(current);
            }
            if path.len() >= 2 {
                let degree_start = adjacency.get(&path[0]).map(|v| v.len()).unwrap_or(0);
                let degree_end = adjacency.get(&path[path.len() - 1]).map(|v| v.len()).unwrap_or(0);
                raw_paths.push((path, closed, degree_start, degree_end));
            }
        }
    }

    for &point in &pixels {
        if params.timed_out() {
            return Vec::new();
        }
        let neighbours = adjacency.get(&point).cloned().unwrap_or_default();
        for neighbour in neighbours {
            let key = edge_key(point, neighbour);
            if !visited.insert(key) {
                continue;
            }
            let start = point;
            let mut path = vec![point, neighbour];
            let mut previous = point;
            let mut current = neighbour;
            let mut closed = false;
            for _ in 0..adjacency.len() + 2 {
                if current == start {
                    path.pop();
                    closed = true;
                    break;
                }
                let options = match adjacency.get(&current) {
                    Some(value) if value.len() == 2 => value,
                    _ => break,
                };
                let next = if options[0] == previous {
                    options[1]
                } else {
                    options[0]
                };
                let next_key = edge_key(current, next);
                if !visited.insert(next_key) {
                    break;
                }
                previous = current;
                current = next;
                path.push(current);
            }
            if closed && path.len() >= 3 {
                raw_paths.push((path, true, 2, 2));
            }
        }
    }

    let mut paths: Vec<VectorPath> = Vec::new();
    for (index, (pixels, closed, degree_start, degree_end)) in raw_paths.into_iter().enumerate() {
        if index % 512 == 0 && params.timed_out() {
            return Vec::new();
        }
        if pixels.len() < 2 {
            continue;
        }
        let mut points: Vec<[f64; 2]> = pixels
            .iter()
            .map(|(row, col)| [*col as f64, *row as f64])
            .collect();
        let mut length = 0.0;
        for index in 1..points.len() {
            let dx = points[index][0] - points[index - 1][0];
            let dy = points[index][1] - points[index - 1][1];
            length += (dx * dx + dy * dy).sqrt();
        }
        if closed {
            let dx = points[0][0] - points[points.len() - 1][0];
            let dy = points[0][1] - points[points.len() - 1][1];
            length += (dx * dx + dy * dy).sqrt();
        }

        if closed {
            if length < params.min_path_len * 2.0 {
                continue;
            }
        } else {
            if length < params.min_path_len {
                continue;
            }
            if length < params.spur
                && ((degree_start == 1) != (degree_end == 1))
                && degree_start.max(degree_end) >= 3
            {
                continue;
            }
        }

        if !closed && points.len() >= 4 && params.detail < 88 {
            points = chaikin_open(&points, 1);
        }
        if points.len() >= 3 {
            let mut trace_input = points.clone();
            if closed {
                trace_input.push(points[0]);
            }
            let mut simplified = rdp(&trace_input, (params.epsilon * 0.75).max(0.25));
            if closed && simplified.len() > 1 {
                simplified.pop();
            }
            points = remove_duplicate_points(&simplified, 1e-4);
        }
        if points.len() < 2 {
            continue;
        }
        let area = if closed {
            signed_area(&points).abs()
        } else {
            0.0
        };
        paths.push(VectorPath {
            points,
            closed,
            depth: 0,
            parent: -1,
            area,
        });
    }

    for (row, col) in pixels {
        let mut has_neighbour = false;
        for (dy, dx) in NEIGHBOURS {
            if pixel_set.contains(&(row + dy, col + dx)) {
                has_neighbour = true;
                break;
            }
        }
        if has_neighbour {
            continue;
        }
        let radius = params.dot_radius.max(0.8);
        let segments = 12usize;
        let mut circle = Vec::with_capacity(segments);
        for index in 0..segments {
            let angle = 2.0 * std::f64::consts::PI * index as f64 / segments as f64;
            circle.push([col as f64 + radius * angle.cos(), row as f64 + radius * angle.sin()]);
        }
        let area = signed_area(&circle).abs();
        paths.push(VectorPath {
            points: circle,
            closed: true,
            depth: 0,
            parent: -1,
            area,
        });
    }
    paths
}

// ---------------------------------------------------------------------------
// Preview rendering

fn fill_polygon(canvas: &mut [u8], canvas_width: usize, canvas_height: usize, points: &[[f64; 2]], value: u8) {
    if points.len() < 3 {
        return;
    }
    let mut min_y = f64::MAX;
    let mut max_y = f64::MIN;
    for point in points {
        min_y = min_y.min(point[1]);
        max_y = max_y.max(point[1]);
    }
    let start_y = min_y.floor().max(0.0) as usize;
    let end_y = max_y.ceil().min(canvas_height as f64) as usize;
    let mut crossings: Vec<f64> = Vec::new();
    for y in start_y..end_y {
        let scan_y = y as f64 + 0.5;
        crossings.clear();
        for index in 0..points.len() {
            let a = points[index];
            let b = points[(index + 1) % points.len()];
            if (a[1] <= scan_y && b[1] > scan_y) || (b[1] <= scan_y && a[1] > scan_y) {
                let delta = b[1] - a[1];
                if delta.abs() > 1e-12 {
                    crossings.push(a[0] + (scan_y - a[1]) * (b[0] - a[0]) / delta);
                }
            }
        }
        crossings.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
        let mut index = 0;
        while index + 1 < crossings.len() {
            let x0 = crossings[index].ceil().max(0.0) as usize;
            let x1 = crossings[index + 1].floor().min(canvas_width as f64 - 1.0) as usize;
            if x0 <= x1 && x0 < canvas_width {
                let row = y * canvas_width;
                for x in x0..=x1 {
                    canvas[row + x] = value;
                }
            }
            index += 2;
        }
    }
}

fn stroke_segment(
    canvas: &mut [u8],
    canvas_width: usize,
    canvas_height: usize,
    start: [f64; 2],
    end: [f64; 2],
    radius: f64,
) {
    let min_x = (start[0].min(end[0]) - radius).floor().max(0.0) as usize;
    let max_x = (start[0].max(end[0]) + radius).ceil().min(canvas_width as f64) as usize;
    let min_y = (start[1].min(end[1]) - radius).floor().max(0.0) as usize;
    let max_y = (start[1].max(end[1]) + radius).ceil().min(canvas_height as f64) as usize;
    let radius_sq = radius * radius;
    for y in min_y..max_y {
        for x in min_x..max_x {
            let point = [x as f64 + 0.5, y as f64 + 0.5];
            if point_segment_distance_sq(point, start, end) <= radius_sq {
                canvas[y * canvas_width + x] = 0;
            }
        }
    }
}

fn render_preview(
    paths: &[VectorPath],
    width: u32,
    height: u32,
    mode: &str,
    destination: &Path,
    params: &TraceParams,
) -> Result<(), AppError> {
    let scale = (PREVIEW_MAX_DIM as f64 / width.max(height).max(1) as f64).min(1.0);
    let out_width = ((width as f64 * scale).round().max(1.0)) as u32;
    let out_height = ((height as f64 * scale).round().max(1.0)) as u32;
    let supersample = 2usize;
    let canvas_width = out_width as usize * supersample;
    let canvas_height = out_height as usize * supersample;
    let mut canvas = vec![255u8; canvas_width * canvas_height];
    let factor = scale * supersample as f64;

    if mode == "outline" {
        let mut order: Vec<usize> = (0..paths.len()).collect();
        order.sort_by(|a, b| {
            let left = &paths[*a];
            let right = &paths[*b];
            left.depth
                .cmp(&right.depth)
                .then_with(|| right.area.partial_cmp(&left.area).unwrap_or(Ordering::Equal))
        });
        for (index, &index_value) in order.iter().enumerate() {
            if index % 256 == 0 && params.timed_out() {
                return Err(AppError::plain("trace_timeout"));
            }
            let path = &paths[index_value];
            if path.points.len() < 3 {
                continue;
            }
            let scaled: Vec<[f64; 2]> = path
                .points
                .iter()
                .map(|point| [point[0] * factor, point[1] * factor])
                .collect();
            let value = if path.depth % 2 == 0 { 0 } else { 255 };
            fill_polygon(
                &mut canvas,
                canvas_width,
                canvas_height,
                &scaled,
                value,
            );
        }
    } else {
        let line_width = (1.6 * factor).max(2.5);
        let radius = line_width * 0.5;
        for (index, path) in paths.iter().enumerate() {
            if index % 256 == 0 && params.timed_out() {
                return Err(AppError::plain("trace_timeout"));
            }
            if path.points.len() < 2 {
                continue;
            }
            let scaled: Vec<[f64; 2]> = path
                .points
                .iter()
                .map(|point| [point[0] * factor, point[1] * factor])
                .collect();
            for index in 0..scaled.len() - 1 {
                stroke_segment(
                    &mut canvas,
                    canvas_width,
                    canvas_height,
                    scaled[index],
                    scaled[index + 1],
                    radius,
                );
            }
            if path.closed {
                stroke_segment(
                    &mut canvas,
                    canvas_width,
                    canvas_height,
                    scaled[scaled.len() - 1],
                    scaled[0],
                    radius,
                );
            }
        }
    }

    let image = GrayImage::from_raw(canvas_width as u32, canvas_height as u32, canvas)
        .ok_or_else(|| AppError::plain("preview_failed"))?;
    let resized = image::imageops::resize(&image, out_width, out_height, FilterType::Lanczos3);
    resized
        .save_with_format(destination, ImageFormat::Png)
        .map_err(|error| AppError::new("preview_failed", error.to_string()))
}

// ---------------------------------------------------------------------------
// Entry point

pub fn vectorize(
    gray: &[u8],
    width: u32,
    height: u32,
    threshold: u8,
    detail: u8,
    mode: &str,
    cache: &Path,
) -> Result<VectorResult, AppError> {
    if mode != "centerline" && mode != "outline" {
        return Err(AppError::new("unknown_mode", mode));
    }
    let started = Instant::now();
    let params = TraceParams::new(detail as i32, width, height);
    let mask = build_ink_mask(
        gray,
        width as usize,
        height as usize,
        threshold,
        &params,
    );
    let coverage = mask.iter().filter(|value| **value).count() as f64
        / (width as f64 * height as f64).max(1.0);
    if params.timed_out() {
        return Err(AppError::plain("trace_timeout"));
    }

    let paths = if !mask.iter().any(|value| *value) {
        Vec::new()
    } else if mode == "outline" {
        vectorize_outline(&mask, width, height, &params)
    } else {
        vectorize_centerline(&mask, width, height, &params)
    };
    if params.timed_out() {
        return Err(AppError::plain("trace_timeout"));
    }

    let point_count: usize = paths.iter().map(|path| path.points.len()).sum();
    let ink_parts = paths.iter().filter(|path| path.depth % 2 == 0).count();
    let holes = paths.iter().filter(|path| path.depth % 2 == 1).count();

    let bounds = if paths.is_empty() {
        [0.0, 0.0, width as f64, height as f64]
    } else {
        let mut min_x = f64::MAX;
        let mut min_y = f64::MAX;
        let mut max_x = f64::MIN;
        let mut max_y = f64::MIN;
        for path in &paths {
            for point in &path.points {
                min_x = min_x.min(point[0]);
                min_y = min_y.min(point[1]);
                max_x = max_x.max(point[0]);
                max_y = max_y.max(point[1]);
            }
        }
        [min_x, min_y, max_x, max_y]
    };
    let pixel_width = (bounds[2] - bounds[0]).max(1e-6);
    let aspect = (bounds[3] - bounds[1]).max(0.0) / pixel_width;

    let preview = new_preview_path(cache, "vector");
    render_preview(&paths, width, height, mode, &preview, &params)?;
    if params.timed_out() {
        return Err(AppError::plain("trace_timeout"));
    }
    let elapsed_ms = started.elapsed().as_millis() as u64;

    Ok(VectorResult {
        path_count: paths.len(),
        paths,
        mode: mode.to_string(),
        preview,
        elapsed_ms,
        point_count,
        ink_parts,
        holes,
        coverage,
        threshold,
        width,
        height,
        bounds,
        aspect,
    })
}
