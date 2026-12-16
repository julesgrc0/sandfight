use super::noise::{Fbm2, ONE, noise1};
use super::{BEDROCK_ROWS, Canvas, Terrain, soil_base};
use sf_core::{Rng, hash32};
use sf_sim::Material;

const CAVE_BAND: i32 = ONE * 7 / 100;
const CAVE_PERIOD: i32 = 64;
const CAVE_STRETCH_DIVISOR: i32 = 2;
const CAVE_BOX_WIDTH: i32 = 7;
const CAVE_BOX_HEIGHT: i32 = 11;
const CAVE_OCTAVES: u32 = 2;
const CAVE_DEPTH_MIN: i32 = 8;
const CAVE_DEPTH_DIVISOR: i32 = 60;
const BASIN_ZONE_DIVISOR: i32 = 6;
const BASIN_ATTEMPTS: u32 = 24;
const BASIN_EDGE_MARGIN: i32 = 12;
const BASIN_MAX_WIDTH: i32 = 30;
const BASIN_ROWS: i32 = 3;
const POCKETS_BASE: i32 = 2;
const POCKETS_DIVISOR: i32 = 120;
const POCKET_RADIUS: (i32, i32) = (2, 4);
const POCKET_EDGE_MARGIN: i32 = 8;
const POCKET_DEPTH_MARGIN: i32 = 8;
const POCKET_SALT: u32 = 0x70;
const POCKET_SEAL_MARGIN: i32 = 2;
const OIL_NUMERATOR: u32 = 1;
const OIL_DENOMINATOR: u32 = 2;
const WET_REACH: usize = 5;
const ICE_DEPTH_CHECK: i32 = 2;
const MIN_GALLERY_CELLS: usize = 40;
const ROOF_CLEARANCE: i32 = 1;
const COVER_ROWS: i32 = 6;
const MEANDER_PERIOD: i64 = 48;
const MEANDER_AMPLITUDE: i32 = 4;
const MEANDER_FADE: i32 = 12;
const VERTICAL_WEIGHT: i64 = 4;
const ENTRANCE_PER_WIDTH: i32 = 240;
const ENTRANCE_COUNT: (i32, i32) = (2, 4);
const ENTRANCE_ATTEMPTS: u32 = 12;
const ENTRANCE_SLOPE_SPAN: i32 = 3;
const ENTRANCE_MAX_SLOPE: i32 = 4;
const ENTRANCE_LAKE_GAP: i32 = 12;
const RAMP_POINTS: i32 = 18;
const MOUTH_MARGIN: i32 = 3;
const SAND_REACH: i32 = 2;
const ENTRANCE_SALT: u32 = 0xE7;

pub(crate) fn carve(canvas: &mut Canvas, terrain: &Terrain, seed: u32) {
    let (width, height) = (canvas.width(), canvas.height());
    let field = Fbm2::new(seed, CAVE_PERIOD, CAVE_OCTAVES, width, height);
    let depth = CAVE_DEPTH_MIN + height / CAVE_DEPTH_DIVISOR;
    let wet = wet_mask(canvas);
    for x in 0..width {
        let first = terrain.surface_at(x) + depth;
        for y in first..height - BEDROCK_ROWS {
            if field.sample(x / CAVE_STRETCH_DIVISOR, y).abs() >= CAVE_BAND {
                continue;
            }
            if !matches!(canvas.get(x, y), Material::Dirt | Material::Rock) {
                continue;
            }
            if wet[(y * width + x) as usize] {
                continue;
            }
            canvas.set(x, y, Material::Empty);
        }
    }
}

fn is_wet_source(canvas: &Canvas, x: i32, y: i32) -> bool {
    match canvas.get(x, y) {
        Material::Water | Material::Lava => true,
        Material::Ice => {
            (1..=ICE_DEPTH_CHECK).any(|below| canvas.get(x, y + below) == Material::Water)
        }
        _ => false,
    }
}

fn fill_prefix(prefix: &mut [u32], flags: impl Iterator<Item = bool>) {
    prefix[0] = 0;
    for (index, flag) in flags.enumerate() {
        prefix[index + 1] = prefix[index] + u32::from(flag);
    }
}

fn window_has_flag(prefix: &[u32], index: usize, length: usize) -> bool {
    prefix[(index + WET_REACH + 1).min(length)] > prefix[index.saturating_sub(WET_REACH)]
}

fn wet_mask(canvas: &Canvas) -> Vec<bool> {
    let (width, height) = (canvas.width() as usize, canvas.height() as usize);
    let mut flags: Vec<bool> = (0..width * height)
        .map(|index| is_wet_source(canvas, (index % width) as i32, (index / width) as i32))
        .collect();
    let mut spread = vec![false; width * height];
    let mut prefix = vec![0u32; width.max(height) + 1];
    for y in 0..height {
        fill_prefix(&mut prefix, (0..width).map(|x| flags[y * width + x]));
        for x in 0..width {
            spread[y * width + x] = window_has_flag(&prefix, x, width);
        }
    }
    for x in 0..width {
        fill_prefix(&mut prefix, (0..height).map(|y| spread[y * width + x]));
        for y in 0..height {
            flags[y * width + x] = window_has_flag(&prefix, y, height);
        }
    }
    flags
}

fn gallery_anchors(canvas: &Canvas, terrain: &Terrain) -> Vec<(i32, i32)> {
    let (width, height) = (canvas.width(), canvas.height());
    let index = |x: i32, y: i32| (y * width + x) as usize;
    let underground = |x: i32, y: i32| {
        canvas.get(x, y) == Material::Empty && y > terrain.surface_at(x) + ROOF_CLEARANCE
    };
    let mut labels = vec![0u32; (width * height) as usize];
    let mut sizes: Vec<(usize, i64, i64)> = Vec::new();
    let mut stack = Vec::new();
    for y in 0..height {
        for x in 0..width {
            if labels[index(x, y)] != 0 || !underground(x, y) {
                continue;
            }
            let label = sizes.len() as u32 + 1;
            labels[index(x, y)] = label;
            stack.push((x, y));
            let mut size = (0usize, 0i64, 0i64);
            while let Some((cx, cy)) = stack.pop() {
                size = (size.0 + 1, size.1 + i64::from(cx), size.2 + i64::from(cy));
                for (nx, ny) in [(cx - 1, cy), (cx + 1, cy), (cx, cy - 1), (cx, cy + 1)] {
                    if underground(nx, ny) && labels[index(nx, ny)] == 0 {
                        labels[index(nx, ny)] = label;
                        stack.push((nx, ny));
                    }
                }
            }
            sizes.push(size);
        }
    }
    let centroids: Vec<Option<(i64, i64)>> = sizes
        .iter()
        .map(|&(count, sum_x, sum_y)| {
            (count >= MIN_GALLERY_CELLS).then(|| (sum_x / count as i64, sum_y / count as i64))
        })
        .collect();
    let mut nearest: Vec<Option<(i64, i32, i32)>> = vec![None; sizes.len()];
    for y in 0..height {
        for x in 0..width {
            let label = labels[index(x, y)] as usize;
            if label == 0 || !is_solid(canvas.get(x, y + 1)) {
                continue;
            }
            let Some((centre_x, centre_y)) = centroids[label - 1] else {
                continue;
            };
            let (dx, dy) = (i64::from(x) - centre_x, i64::from(y) - centre_y);
            let candidate = (dx * dx + dy * dy, x, y);
            if nearest[label - 1].is_none_or(|best| candidate < best) {
                nearest[label - 1] = Some(candidate);
            }
        }
    }
    nearest
        .into_iter()
        .flatten()
        .map(|(_, x, y)| (x, y))
        .collect()
}

fn path_points(from: (i32, i32), to: (i32, i32), seed: u32) -> Vec<(i32, i32)> {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let steps = dx.abs().max(dy.abs()).max(1);
    (0..=steps)
        .map(|step| {
            let position = (i64::from(step) * i64::from(ONE) / MEANDER_PERIOD) as i32;
            let swing = noise1(seed, position) * MEANDER_AMPLITUDE / ONE;
            let fade = step.min(steps - step).min(MEANDER_FADE);
            (
                from.0 + dx * step / steps,
                from.1 + dy * step / steps + swing * fade / MEANDER_FADE,
            )
        })
        .collect()
}

fn skin_or_stone(material: Material) -> bool {
    matches!(material, Material::Grass | Material::Ice | Material::Sand)
}

struct Dug {
    x: i32,
    y: i32,
    before: Material,
    ramp: bool,
}

fn dig_box(
    canvas: &mut Canvas,
    terrain: &Terrain,
    wet: &[bool],
    point: (i32, i32),
    ramp: bool,
    dug: &mut Vec<Dug>,
) {
    let (width, height) = (canvas.width(), canvas.height());
    for x in point.0 - CAVE_BOX_WIDTH / 2..=point.0 + CAVE_BOX_WIDTH / 2 {
        for y in point.1 - CAVE_BOX_HEIGHT + 1..=point.1 {
            if x < 0 || x >= width || y < 0 || y >= height - BEDROCK_ROWS {
                continue;
            }
            let material = canvas.get(x, y);
            let open = matches!(material, Material::Empty | Material::Dirt | Material::Rock)
                || (ramp && skin_or_stone(material));
            let covered = ramp || y >= terrain.surface_at(x) + COVER_ROWS;
            if !open || !covered || wet[(y * width + x) as usize] || material == Material::Empty {
                continue;
            }
            canvas.set(x, y, Material::Empty);
            dug.push(Dug {
                x,
                y,
                before: material,
                ramp,
            });
        }
    }
}

fn dig_path(
    canvas: &mut Canvas,
    terrain: &Terrain,
    wet: &[bool],
    points: &[(i32, i32)],
    ramp_points: usize,
) -> Vec<Dug> {
    let mut dug = Vec::new();
    for (step, &point) in points.iter().enumerate() {
        let ramp = step < ramp_points;
        let point = if ramp {
            point
        } else {
            sunk_below_cover(canvas, terrain, point)
        };
        dig_box(canvas, terrain, wet, point, ramp, &mut dug);
    }
    dug
}

fn sunk_below_cover(canvas: &Canvas, terrain: &Terrain, point: (i32, i32)) -> (i32, i32) {
    let highest_ground = (point.0 - CAVE_BOX_WIDTH / 2..=point.0 + CAVE_BOX_WIDTH / 2)
        .map(|x| terrain.surface_at(x))
        .max()
        .unwrap_or(0);
    let shallowest = highest_ground + COVER_ROWS + CAVE_BOX_HEIGHT - 1;
    let deepest = canvas.height() - BEDROCK_ROWS - 1;
    (point.0, point.1.max(shallowest).min(deepest))
}

fn is_free_box(canvas: &Canvas, point: (i32, i32)) -> bool {
    (point.0 - CAVE_BOX_WIDTH / 2..=point.0 + CAVE_BOX_WIDTH / 2).all(|x| {
        (point.1 - CAVE_BOX_HEIGHT + 1..=point.1).all(|y| canvas.get(x, y) == Material::Empty)
    })
}

fn route_is_free(
    canvas: &Canvas,
    terrain: &Terrain,
    points: &[(i32, i32)],
    ramp_points: usize,
) -> bool {
    points.iter().enumerate().all(|(step, &point)| {
        let point = if step < ramp_points {
            point
        } else {
            sunk_below_cover(canvas, terrain, point)
        };
        is_free_box(canvas, point)
    })
}

fn undo(canvas: &mut Canvas, dug: &[Dug]) {
    for cell in dug {
        canvas.set(cell.x, cell.y, cell.before);
    }
}

fn reaches(canvas: &Canvas, from: (i32, i32), to: (i32, i32)) -> bool {
    let (width, height) = (canvas.width(), canvas.height());
    let index = |x: i32, y: i32| (y * width + x) as usize;
    let mut seen = vec![false; (width * height) as usize];
    let mut stack = vec![from];
    seen[index(from.0, from.1)] = true;
    while let Some((x, y)) = stack.pop() {
        if (x, y) == to {
            return true;
        }
        for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
            if canvas.get(nx, ny) == Material::Empty && !seen[index(nx, ny)] {
                seen[index(nx, ny)] = true;
                stack.push((nx, ny));
            }
        }
    }
    false
}

fn find_root(parents: &mut [usize], mut node: usize) -> usize {
    while parents[node] != node {
        parents[node] = parents[parents[node]];
        node = parents[node];
    }
    node
}

fn link_galleries(
    canvas: &mut Canvas,
    terrain: &Terrain,
    wet: &[bool],
    anchors: &[(i32, i32)],
    seed: u32,
) {
    let mut edges = Vec::new();
    for (i, a) in anchors.iter().enumerate() {
        for (j, b) in anchors.iter().enumerate().skip(i + 1) {
            edges.push((link_cost(*a, *b), i, j));
        }
    }
    edges.sort_unstable();
    let mut parents: Vec<usize> = (0..anchors.len()).collect();
    for (_, i, j) in edges {
        let (root_i, root_j) = (find_root(&mut parents, i), find_root(&mut parents, j));
        if root_i == root_j {
            continue;
        }
        let points = path_points(anchors[i], anchors[j], hash32(seed, i as u32, j as u32));
        let dug = dig_path(canvas, terrain, wet, &points, 0);
        if route_is_free(canvas, terrain, &points, 0) && reaches(canvas, anchors[i], anchors[j]) {
            parents[root_i] = root_j;
        } else {
            undo(canvas, &dug);
        }
    }
}

fn link_cost(a: (i32, i32), b: (i32, i32)) -> i64 {
    let (dx, dy) = (i64::from(a.0 - b.0), i64::from(a.1 - b.1));
    dx * dx + VERTICAL_WEIGHT * dy * dy
}

fn entrance_route(
    canvas: &Canvas,
    terrain: &Terrain,
    wet: &[bool],
    anchors: &[(i32, i32)],
    x: i32,
    seed: u32,
) -> Option<Vec<(i32, i32)>> {
    let rise =
        terrain.surface_at(x + ENTRANCE_SLOPE_SPAN) - terrain.surface_at(x - ENTRANCE_SLOPE_SPAN);
    if rise.abs() > ENTRANCE_MAX_SLOPE || terrain.is_occupied(x - MOUTH_MARGIN, x + MOUTH_MARGIN) {
        return None;
    }
    let near_lake = terrain
        .lakes
        .iter()
        .any(|lake| x >= lake.left - ENTRANCE_LAKE_GAP && x <= lake.right + ENTRANCE_LAKE_GAP);
    if near_lake {
        return None;
    }
    let start = (x, terrain.surface_at(x));
    let target = anchors
        .iter()
        .copied()
        .min_by_key(|&anchor| (link_cost(start, anchor), anchor))?;
    let direction = (target.0 - x).signum().max(0) * 2 - 1;
    let ramp: Vec<(i32, i32)> = (0..RAMP_POINTS)
        .map(|step| {
            let column = x + direction * step;
            (column, terrain.surface_at(column) + step)
        })
        .collect();
    let (width, height) = (canvas.width(), canvas.height());
    let blocked = ramp
        .iter()
        .any(|&(px, py)| px < 0 || px >= width || py >= height || wet[(py * width + px) as usize]);
    if blocked {
        return None;
    }
    let end = ramp[ramp.len() - 1];
    let tunnel = path_points(end, target, hash32(seed, x as u32, ENTRANCE_SALT));
    Some(ramp.into_iter().chain(tunnel.into_iter().skip(1)).collect())
}

fn open_entrances(
    canvas: &mut Canvas,
    terrain: &mut Terrain,
    wet: &[bool],
    anchors: &[(i32, i32)],
    seed: u32,
) {
    let (first, last) = terrain.inland;
    let span = last - first + 1;
    let count = (canvas.width() / ENTRANCE_PER_WIDTH).clamp(ENTRANCE_COUNT.0, ENTRANCE_COUNT.1);
    for sector in 0..count {
        let from = first + span * sector / count;
        let to = first + span * (sector + 1) / count - 1;
        for attempt in 0..ENTRANCE_ATTEMPTS {
            let pick = hash32(
                seed,
                sector as u32 * ENTRANCE_ATTEMPTS + attempt,
                ENTRANCE_SALT,
            );
            let x = from + (pick % (to - from + 1).max(1) as u32) as i32;
            let Some(points) = entrance_route(canvas, terrain, wet, anchors, x, seed) else {
                continue;
            };
            let dug = dig_path(canvas, terrain, wet, &points, RAMP_POINTS as usize);
            if !route_is_free(canvas, terrain, &points, RAMP_POINTS as usize) {
                undo(canvas, &dug);
                continue;
            }
            let carved: Vec<(i32, i32)> = dug
                .iter()
                .filter(|cell| cell.ramp)
                .map(|cell| (cell.x, cell.y))
                .collect();
            harden_sand(canvas, &carved);
            if let Some((left, right)) = columns_of(&carved) {
                terrain
                    .occupied
                    .push((left - MOUTH_MARGIN, right + MOUTH_MARGIN));
            }
            break;
        }
    }
}

fn columns_of(cells: &[(i32, i32)]) -> Option<(i32, i32)> {
    let left = cells.iter().map(|&(x, _)| x).min()?;
    let right = cells.iter().map(|&(x, _)| x).max()?;
    Some((left, right))
}

fn harden_sand(canvas: &mut Canvas, carved: &[(i32, i32)]) {
    for &(x, y) in carved {
        for dy in -SAND_REACH..=SAND_REACH {
            for dx in -SAND_REACH..=SAND_REACH {
                if canvas.get(x + dx, y + dy) == Material::Sand {
                    canvas.set(x + dx, y + dy, Material::Rock);
                }
            }
        }
    }
}

pub(crate) fn connect(canvas: &mut Canvas, terrain: &mut Terrain, seed: u32) {
    let wet = wet_mask(canvas);
    let anchors = gallery_anchors(canvas, terrain);
    link_galleries(canvas, terrain, &wet, &anchors, seed);
    open_entrances(canvas, terrain, &wet, &anchors, seed);
}

pub(crate) fn seal_unusable(canvas: &mut Canvas, original: &[Material]) {
    let (width, height) = (canvas.width() as usize, canvas.height() as usize);
    let (box_width, box_height) = (CAVE_BOX_WIDTH as usize, CAVE_BOX_HEIGHT as usize);
    let stride = width + 1;
    let mut free_sums = vec![0i32; stride * (height + 1)];
    for y in 0..height {
        for x in 0..width {
            let free = i32::from(canvas.cells[y * width + x] == Material::Empty);
            free_sums[(y + 1) * stride + x + 1] =
                free + free_sums[y * stride + x + 1] + free_sums[(y + 1) * stride + x]
                    - free_sums[y * stride + x];
        }
    }
    let area = (box_width * box_height) as i32;
    let mut coverage = vec![0i32; stride * (height + 1)];
    if width >= box_width && height >= box_height {
        for y in 0..=height - box_height {
            for x in 0..=width - box_width {
                let inside = free_sums[(y + box_height) * stride + x + box_width]
                    - free_sums[y * stride + x + box_width]
                    - free_sums[(y + box_height) * stride + x]
                    + free_sums[y * stride + x];
                if inside == area {
                    coverage[y * stride + x] += 1;
                    coverage[y * stride + x + box_width] -= 1;
                    coverage[(y + box_height) * stride + x] -= 1;
                    coverage[(y + box_height) * stride + x + box_width] += 1;
                }
            }
        }
    }
    for y in 0..height {
        for x in 0..width {
            let above = if y > 0 {
                coverage[(y - 1) * stride + x]
            } else {
                0
            };
            let left = if x > 0 {
                coverage[y * stride + x - 1]
            } else {
                0
            };
            let diagonal = if x > 0 && y > 0 {
                coverage[(y - 1) * stride + x - 1]
            } else {
                0
            };
            let covered = coverage[y * stride + x] + above + left - diagonal;
            coverage[y * stride + x] = covered;
            let index = y * width + x;
            if covered == 0 && canvas.cells[index] == Material::Empty {
                canvas.cells[index] = original[index];
            }
        }
    }
}

pub(crate) fn lava_basins(canvas: &mut Canvas, rng: &mut Rng, count: i32) {
    let (width, height) = (canvas.width(), canvas.height());
    let zone_top = height - height / BASIN_ZONE_DIVISOR;
    let mut filled = 0;
    for _ in 0..BASIN_ATTEMPTS {
        if filled >= count {
            return;
        }
        let x = rng.range_i32(BASIN_EDGE_MARGIN, width - BASIN_EDGE_MARGIN - 1);
        let Some(floor) = (zone_top..height - BEDROCK_ROWS)
            .rev()
            .find(|&y| canvas.get(x, y) == Material::Empty && is_solid(canvas.get(x, y + 1)))
        else {
            continue;
        };
        if fill_basin(canvas, x, floor, zone_top) {
            filled += 1;
        }
    }
}

fn is_solid(material: Material) -> bool {
    matches!(
        material,
        Material::Dirt | Material::Rock | Material::Bedrock
    )
}

fn is_support(material: Material) -> bool {
    is_solid(material) || material == Material::Lava
}

fn row_span(canvas: &Canvas, x: i32, y: i32) -> Option<(i32, i32)> {
    let mut left = x;
    while canvas.get(left - 1, y) == Material::Empty {
        left -= 1;
        if x - left > BASIN_MAX_WIDTH {
            return None;
        }
    }
    let mut right = x;
    while canvas.get(right + 1, y) == Material::Empty {
        right += 1;
        if right - left > BASIN_MAX_WIDTH {
            return None;
        }
    }
    let sealed = (left..=right).all(|column| is_support(canvas.get(column, y + 1)));
    (sealed && is_solid(canvas.get(left - 1, y)) && is_solid(canvas.get(right + 1, y)))
        .then_some((left, right))
}

fn fill_basin(canvas: &mut Canvas, x: i32, floor: i32, zone_top: i32) -> bool {
    let Some(base) = row_span(canvas, x, floor) else {
        return false;
    };
    fill_row(canvas, base, floor);
    let centre = (base.0 + base.1) / 2;
    for lift in 1..BASIN_ROWS {
        if floor - lift < zone_top {
            break;
        }
        let Some(span) = row_span(canvas, centre, floor - lift) else {
            break;
        };
        fill_row(canvas, span, floor - lift);
    }
    true
}

fn fill_row(canvas: &mut Canvas, span: (i32, i32), y: i32) {
    for column in span.0..=span.1 {
        canvas.set(column, y, Material::Lava);
    }
}

pub(crate) fn pockets(canvas: &mut Canvas, terrain: &Terrain, rng: &mut Rng) {
    let (width, height) = (canvas.width(), canvas.height());
    let soil = soil_base(height);
    for _ in 0..POCKETS_BASE + width / POCKETS_DIVISOR {
        let radius = rng.range_i32(POCKET_RADIUS.0, POCKET_RADIUS.1);
        let x = rng.range_i32(POCKET_EDGE_MARGIN, width - POCKET_EDGE_MARGIN - 1);
        let top = terrain.surface_at(x) + soil + POCKET_DEPTH_MARGIN;
        let bottom = height - BEDROCK_ROWS - POCKET_DEPTH_MARGIN;
        let material = if rng.chance(OIL_NUMERATOR, OIL_DENOMINATOR) {
            Material::Oil
        } else {
            Material::Gunpowder
        };
        if top > bottom {
            continue;
        }
        let y = rng.range_i32(top, bottom);
        if !touches_open_space(canvas, (x, y), radius) {
            fill_pocket(canvas, (x, y), radius, material);
        }
    }
}

fn touches_open_space(canvas: &Canvas, centre: (i32, i32), radius: i32) -> bool {
    let reach = radius + POCKET_SEAL_MARGIN;
    (centre.1 - reach..=centre.1 + reach).any(|y| {
        (centre.0 - reach..=centre.0 + reach).any(|x| {
            matches!(
                canvas.get(x, y),
                Material::Empty | Material::Water | Material::Lava | Material::Sand
            )
        })
    })
}

fn fill_pocket(canvas: &mut Canvas, centre: (i32, i32), radius: i32, material: Material) {
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            let (x, y) = (centre.0 + dx, centre.1 + dy);
            let ragged = hash32(x as u32, y as u32, POCKET_SALT) % radius as u32;
            let reach = radius * radius + ragged as i32;
            if dx * dx + dy * dy <= reach && canvas.get(x, y) == Material::Rock {
                canvas.set(x, y, material);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        Biome, SEED_CAVES, SEED_RELIEF, SEED_SEA, SEED_SKIN, SEED_SOIL, SEED_TUNNELS, island,
        relief, stage_seed,
    };
    use super::*;
    use crate::MapSize;
    use crate::mapgen::noise::fold_seed;

    const SEEDS: u64 = 20;
    const MIN_USABLE_PERCENT: usize = 90;
    const FLAT_WIDTH: i32 = 240;
    const FLAT_HEIGHT: i32 = 140;
    const FLAT_SURFACE: i32 = 40;

    fn carved(size: MapSize, seed: u64) -> (Canvas, Vec<Material>) {
        let (width, height) = size.dimensions();
        let folded = fold_seed(seed);
        let mut rng = Rng::new(seed);
        let biome = Biome::pick(&mut rng);
        let mut canvas = Canvas::new(width, height);
        let sea_seed = stage_seed(folded, SEED_SEA);
        let mut terrain = relief::shape(
            &mut rng,
            biome,
            stage_seed(folded, SEED_RELIEF),
            (width, height),
            island::inland_span(width, sea_seed),
        );
        island::shape(&mut terrain, sea_seed, height);
        relief::lay_layers(
            &mut canvas,
            &terrain,
            stage_seed(folded, SEED_SOIL),
            stage_seed(folded, SEED_SKIN),
        );
        island::lay_beach(&mut canvas, &terrain);
        relief::fill_lakes(&mut canvas, &terrain);
        island::fill_sea(&mut canvas, &terrain);
        let before = canvas.cells.clone();
        carve(&mut canvas, &terrain, stage_seed(folded, SEED_CAVES));
        seal_unusable(&mut canvas, &before);
        connect(&mut canvas, &mut terrain, stage_seed(folded, SEED_TUNNELS));
        seal_unusable(&mut canvas, &before);
        (canvas, before)
    }

    fn flat_terrain(biome: Biome) -> Terrain {
        Terrain {
            biome,
            surface: vec![FLAT_SURFACE; FLAT_WIDTH as usize],
            lakes: Vec::new(),
            occupied: Vec::new(),
            inland: (0, FLAT_WIDTH - 1),
        }
    }

    fn flat_canvas(skin: Material) -> Canvas {
        let mut canvas = Canvas::new(FLAT_WIDTH, FLAT_HEIGHT);
        for x in 0..FLAT_WIDTH {
            for y in FLAT_SURFACE..FLAT_HEIGHT {
                let material = if y >= FLAT_HEIGHT - BEDROCK_ROWS {
                    Material::Bedrock
                } else if y < FLAT_SURFACE + 6 {
                    skin
                } else {
                    Material::Rock
                };
                canvas.set(x, y, material);
            }
        }
        canvas
    }

    fn hollow_out(canvas: &mut Canvas, left: i32, top: i32, width: i32, height: i32) {
        for x in left..left + width {
            for y in top..top + height {
                canvas.set(x, y, Material::Empty);
            }
        }
    }

    fn connected(canvas: &Canvas, from: (i32, i32), to: (i32, i32)) -> bool {
        reaches(canvas, from, to)
    }

    fn in_free_box(canvas: &Canvas, x: i32, y: i32) -> bool {
        (x - CAVE_BOX_WIDTH + 1..=x).any(|left| {
            (y - CAVE_BOX_HEIGHT + 1..=y).any(|top| {
                (left..left + CAVE_BOX_WIDTH).all(|column| {
                    (top..top + CAVE_BOX_HEIGHT)
                        .all(|row| canvas.get(column, row) == Material::Empty)
                })
            })
        })
    }

    #[test]
    fn carved_cells_belong_to_a_walkable_box() {
        for size in MapSize::ALL {
            for seed in 0..SEEDS {
                let (canvas, before) = carved(size, seed);
                let mut hollow = 0usize;
                let mut usable = 0usize;
                for y in 0..canvas.height() {
                    for x in 0..canvas.width() {
                        let index = y as usize * canvas.width() as usize + x as usize;
                        if before[index] != Material::Empty && canvas.get(x, y) == Material::Empty {
                            hollow += 1;
                            usable += usize::from(in_free_box(&canvas, x, y));
                        }
                    }
                }
                assert!(
                    usable * 100 >= hollow * MIN_USABLE_PERCENT,
                    "{size:?} {seed}: {usable} of {hollow}"
                );
            }
        }
    }

    #[test]
    fn galleries_keep_a_real_share_of_the_underground() {
        for seed in 0..SEEDS {
            let (canvas, before) = carved(MapSize::Medium, seed);
            let underground = before
                .iter()
                .filter(|&&material| matches!(material, Material::Dirt | Material::Rock))
                .count();
            let hollow = before
                .iter()
                .zip(&canvas.cells)
                .filter(|&(&was, &now)| was != Material::Empty && now == Material::Empty)
                .count();
            assert!(
                hollow * 100 >= underground * 5,
                "{seed}: {hollow} of {underground}"
            );
            assert!(
                hollow * 100 <= underground * 35,
                "{seed}: {hollow} of {underground}"
            );
        }
    }

    #[test]
    fn connect_links_two_separate_caves() {
        let mut canvas = flat_canvas(Material::Dirt);
        hollow_out(&mut canvas, 30, 90, 20, 14);
        hollow_out(&mut canvas, 170, 70, 20, 14);
        let mut terrain = flat_terrain(Biome::Temperate);
        let (first, second) = ((40, 103), (180, 83));
        assert!(!connected(&canvas, first, second));
        connect(&mut canvas, &mut terrain, 5);
        assert!(connected(&canvas, first, second));
    }

    #[test]
    fn small_pockets_are_not_linked() {
        let mut canvas = flat_canvas(Material::Dirt);
        hollow_out(&mut canvas, 30, 90, 20, 14);
        hollow_out(&mut canvas, 170, 90, 4, 4);
        let mut terrain = flat_terrain(Biome::Temperate);
        connect(&mut canvas, &mut terrain, 5);
        assert!(!connected(&canvas, (40, 103), (171, 93)));
    }

    #[test]
    fn tunnels_keep_clear_of_water() {
        let mut canvas = flat_canvas(Material::Dirt);
        hollow_out(&mut canvas, 30, 90, 20, 14);
        hollow_out(&mut canvas, 170, 90, 20, 14);
        let mut water = Vec::new();
        for x in 90..130 {
            for y in 80..100 {
                canvas.set(x, y, Material::Water);
                water.push((x, y));
            }
        }
        let before = canvas.cells.clone();
        let mut terrain = flat_terrain(Biome::Temperate);
        connect(&mut canvas, &mut terrain, 5);
        let reach = WET_REACH as i32;
        let mut opened = 0;
        for x in 0..FLAT_WIDTH {
            for y in 0..FLAT_HEIGHT {
                let index = (y * FLAT_WIDTH + x) as usize;
                if before[index] == Material::Empty || canvas.get(x, y) != Material::Empty {
                    continue;
                }
                opened += 1;
                let close = water
                    .iter()
                    .any(|&(wx, wy)| (wx - x).abs() <= reach && (wy - y).abs() <= reach);
                assert!(!close, "{x},{y}");
            }
        }
        assert!(opened > 0);
    }

    #[test]
    fn tunnels_stay_under_their_cover() {
        let mut canvas = flat_canvas(Material::Dirt);
        hollow_out(&mut canvas, 30, 70, 20, 14);
        hollow_out(&mut canvas, 170, 60, 20, 14);
        hollow_out(&mut canvas, 100, 100, 20, 14);
        let before = canvas.cells.clone();
        let terrain = flat_terrain(Biome::Temperate);
        let wet = wet_mask(&canvas);
        let anchors = gallery_anchors(&canvas, &terrain);
        assert_eq!(anchors.len(), 3);
        link_galleries(&mut canvas, &terrain, &wet, &anchors, 9);
        let mut opened = 0;
        for x in 0..FLAT_WIDTH {
            for y in 0..FLAT_HEIGHT {
                let index = (y * FLAT_WIDTH + x) as usize;
                if before[index] != Material::Empty && canvas.get(x, y) == Material::Empty {
                    opened += 1;
                    assert!(y >= FLAT_SURFACE + COVER_ROWS, "{x},{y}");
                    assert!(y < FLAT_HEIGHT - BEDROCK_ROWS, "{x},{y}");
                }
            }
        }
        assert!(opened > 0);
    }

    #[test]
    fn entrances_reach_a_cave_from_a_gentle_slope() {
        let mut canvas = flat_canvas(Material::Dirt);
        hollow_out(&mut canvas, 100, 80, 40, 20);
        let mut terrain = flat_terrain(Biome::Temperate);
        connect(&mut canvas, &mut terrain, 5);
        let air = (10, FLAT_SURFACE - 3);
        let cave = (110, 99);
        assert!(canvas.get(air.0, air.1) == Material::Empty);
        assert!(connected(&canvas, air, cave));
        assert!(!terrain.occupied.is_empty());
    }

    #[test]
    fn steep_slopes_get_no_entrance() {
        let mut canvas = flat_canvas(Material::Dirt);
        hollow_out(&mut canvas, 100, 80, 40, 20);
        let mut terrain = flat_terrain(Biome::Temperate);
        for (x, row) in terrain.surface.iter_mut().enumerate() {
            *row = FLAT_SURFACE + x as i32 % 12;
        }
        let wet = wet_mask(&canvas);
        let anchors = gallery_anchors(&canvas, &terrain);
        assert!(entrance_route(&canvas, &terrain, &wet, &anchors, 60, 5).is_none());
    }

    #[test]
    fn sand_around_an_entrance_becomes_rock() {
        let mut canvas = flat_canvas(Material::Sand);
        hollow_out(&mut canvas, 100, 80, 40, 20);
        let mut terrain = flat_terrain(Biome::Desert);
        let before = canvas.cells.clone();
        connect(&mut canvas, &mut terrain, 5);
        let mut carved_skin = 0;
        for x in 0..FLAT_WIDTH {
            for y in 0..FLAT_HEIGHT {
                let index = (y * FLAT_WIDTH + x) as usize;
                if before[index] == Material::Sand && canvas.get(x, y) == Material::Empty {
                    carved_skin += 1;
                    for dy in -SAND_REACH..=SAND_REACH {
                        for dx in -SAND_REACH..=SAND_REACH {
                            assert_ne!(canvas.get(x + dx, y + dy), Material::Sand, "{x},{y}");
                        }
                    }
                }
            }
        }
        assert!(carved_skin > 0);
    }
}
