use super::noise::{Fbm2, ONE, noise1};
use super::walk::{self, Sweep, Walk};
use super::{BEDROCK_ROWS, Canvas, Entrance, Terrain, soil_base};
use super::{chambers, depths, dwelling, mines};
use crate::map_options::{Caves, MapOptions, Structures};
use crate::settings::MapSize;
use crate::tuning::UNIT_HEIGHT;
use sf_core::{Rng, hash32};
use sf_sim::{CLUSTER_FALL, Material, MaterialKind};

const CAVE_PERIOD: i32 = 64;
const CAVE_STRETCH_DIVISOR: i32 = 2;
pub(super) const CAVE_BOX_WIDTH: i32 = 7;
pub(super) const CAVE_BOX_HEIGHT: i32 = 11;
const CAVE_OCTAVES: u32 = 2;
const CAVE_DEPTH_MIN: i32 = 8;
const CAVE_DEPTH_DIVISOR: i32 = 60;
const WARP_SALT: u32 = 0xDD;
const WARP_PERIOD: i32 = 96;
const WARP_OCTAVES: u32 = 2;
const WARP_AMPLITUDE: i32 = 10;
const CAVERN_PERIOD: i32 = 160;
const CAVERN_OCTAVES: u32 = 3;
const CAVERN_EXTRA_DEPTH: i32 = 12;
pub(super) const CAVERN_FLOOR_MARGIN: i32 = 6;
const CAVERN_THRESHOLD: i32 = ONE * 22 / 100;
const FEW_CAVE_PERIOD: i32 = 160;
const FEW_CAVERN_THRESHOLD: i32 = ONE * 42 / 100;
const CAVERN_EDGE: i32 = ONE * 3 / 100;
const EDGE_SALT: u32 = 0xED;
const EDGE_ODDS: u32 = 3;
const COARSE_STEP: i32 = 4;
const BASIN_ZONE_DIVISOR: i32 = 6;
const BASIN_ATTEMPTS: u32 = 24;
const BASIN_EDGE_MARGIN: i32 = 12;
const BASIN_MAX_WIDTH: i32 = 30;
const BASIN_ROWS: i32 = 3;
const SPREAD_PER_WIDTH: i32 = 110;
const SPREAD_COUNT: (i32, i32) = (3, 8);
const SPREAD_LEVELS: i32 = 3;
const POCKETS_BASE: i32 = 2;
const POCKETS_DIVISOR: i32 = 120;
const POCKET_RADIUS: (i32, i32) = (2, 4);
const POCKET_EDGE_MARGIN: i32 = 8;
const POCKET_DEPTH_MARGIN: i32 = 8;
const POCKET_SALT: u32 = 0x70;
const BASIN_SALT: u32 = 0xBA;
const POCKET_SEAL_MARGIN: i32 = 2;
const OIL_NUMERATOR: u32 = 1;
const OIL_DENOMINATOR: u32 = 2;
const WET_REACH: usize = 5;
const ICE_DEPTH_CHECK: i32 = 2;
const MIN_GALLERY_CELLS: usize = 40;
pub(super) const ROOF_CLEARANCE: i32 = 1;
pub(super) const COVER_ROWS: i32 = 6;
const MEANDER_PERIOD: i64 = 48;
const MEANDER_AMPLITUDE: i32 = 4;
const MEANDER_FADE: i32 = 12;
const VERTICAL_WEIGHT: i64 = 4;
const ENTRANCE_PER_WIDTH: i32 = 240;
const ENTRANCE_COUNT: (i32, i32) = (2, 4);
const ENTRANCE_ATTEMPTS: u32 = 12;
const ISLAND_SECTORS: i32 = 2;
const LARGE_ISLAND_SECTORS: i32 = 4;
const ENTRANCE_SLOPE_SPAN: i32 = 3;
const ENTRANCE_MAX_SLOPE: i32 = 4;
const ENTRANCE_LAKE_GAP: i32 = 12;
const RAMP_MAX_POINTS: usize = 64;
pub(super) const ROOM_WIDTH: i32 = 9;
const CLIMB_MAX_ROWS: i32 = 20;
const CLIMB_NET: i32 = CLIMB_MAX_ROWS - ROOM_WIDTH;
pub(super) const WALL_SKIP: usize = 3;
const LEVEL_SWEEPS: usize = 8;
const LEVEL_STEP: i32 = 4;
const FLOAT_TOLERANCE: i32 = 3;
pub(super) const MOUTH_MARGIN: i32 = 8;
const SAND_REACH: i32 = 2;
const CHAMBER_SALT: u32 = 0xCB;
const WORKS_SALT: u32 = 0x3F;
const CHAMBER_STEP_ROWS: i32 = 4;
const BRIDGE_ROWS: i32 = 2;
const ENTRANCE_SALT: u32 = 0xE7;
const SPELEOTHEM_DEPTH: i32 = 6;
const SPELEOTHEM_NOISE_STEP: i32 = 6;
const SPELEOTHEM_NOISE: i32 = ONE / 10;
const STALACTITE_SALT: u32 = 0x51A;
const STALAGMITE_SALT: u32 = 0x51B;
const STALACTITE_ROOM: i32 = 10;
const STALACTITE_LENGTH: (i32, u32) = (3, 6);
const STALACTITE_CLEARANCE: i32 = 3;
const STALACTITE_GAP: i32 = 4;
const STALAGMITE_ROOM: i32 = 8;
const STALAGMITE_HEIGHT_MIN: i32 = 2;
const STALAGMITE_GAP: i32 = 6;
const STALAGMITE_LEVEL: i32 = 4;

struct Coarse {
    values: Vec<i32>,
    columns: usize,
}

impl Coarse {
    fn new(seed: u32, period: i32, octaves: u32, width: i32, height: i32) -> Coarse {
        let reach = 2 * COARSE_STEP;
        let field = Fbm2::new(seed, period, octaves, width + reach, height + reach);
        let columns = width / COARSE_STEP + 2;
        let rows = height / COARSE_STEP + 2;
        let mut values = Vec::with_capacity((columns * rows) as usize);
        for row in 0..rows {
            for column in 0..columns {
                values.push(field.sample(column * COARSE_STEP, row * COARSE_STEP));
            }
        }
        Coarse {
            values,
            columns: columns as usize,
        }
    }

    #[inline(always)]
    fn sample(&self, x: i32, y: i32) -> i32 {
        let index = (y / COARSE_STEP) as usize * self.columns + (x / COARSE_STEP) as usize;
        let (right, down) = (x % COARSE_STEP, y % COARSE_STEP);
        let between =
            |from: usize| self.values[from] * (COARSE_STEP - right) + self.values[from + 1] * right;
        (between(index) * (COARSE_STEP - down) + between(index + self.columns) * down)
            / (COARSE_STEP * COARSE_STEP)
    }
}

#[derive(Copy, Clone)]
pub(crate) struct Density {
    period: i32,
    threshold: i32,
}

impl Density {
    const FEW: Density = Density {
        period: FEW_CAVE_PERIOD,
        threshold: FEW_CAVERN_THRESHOLD,
    };
    const MANY: Density = Density {
        period: CAVE_PERIOD,
        threshold: CAVERN_THRESHOLD,
    };

    pub(crate) fn of(caves: Caves) -> Option<Density> {
        match caves {
            Caves::None => None,
            Caves::Few => Some(Density::FEW),
            Caves::Many => Some(Density::MANY),
        }
    }
}

fn cavern_cell(cavern: &Coarse, threshold: i32, x: i32, y: i32) -> bool {
    let value = cavern.sample(x, y);
    if (value - threshold).abs() < CAVERN_EDGE {
        !hash32(x as u32, y as u32, EDGE_SALT).is_multiple_of(EDGE_ODDS)
    } else {
        value > threshold
    }
}

pub(crate) fn carve(canvas: &mut Canvas, terrain: &Terrain, density: Density, seed: u32) {
    let (width, height) = (canvas.width(), canvas.height());
    let depth = CAVE_DEPTH_MIN + height / CAVE_DEPTH_DIVISOR;
    let gallery = gallery_cells(terrain, (seed, density.period), (width, height), depth);
    let cavern = Coarse::new(
        hash32(seed, 3, WARP_SALT),
        CAVERN_PERIOD,
        CAVERN_OCTAVES,
        width,
        height,
    );
    let wet = wet_mask(canvas);
    for x in 0..width {
        let first = terrain.surface_at(x) + depth;
        for y in first..height - BEDROCK_ROWS {
            let index = (y * width + x) as usize;
            if wet[index] || !matches!(canvas.cells[index], Material::Dirt | Material::Rock) {
                continue;
            }
            let roomy = y >= first + CAVERN_EXTRA_DEPTH
                && y < height - BEDROCK_ROWS - CAVERN_FLOOR_MARGIN
                && cavern_cell(&cavern, density.threshold, x, y);
            if roomy || gallery[index] {
                canvas.set(x, y, Material::Empty);
            }
        }
    }
}

fn gallery_cells(
    terrain: &Terrain,
    (seed, period): (u32, i32),
    (width, height): (i32, i32),
    depth: i32,
) -> Vec<bool> {
    let margin = 2 * WARP_AMPLITUDE;
    let coarse = |stage: u32| {
        Coarse::new(
            hash32(seed, stage, WARP_SALT),
            WARP_PERIOD,
            WARP_OCTAVES,
            width,
            height,
        )
    };
    let (warp_x, warp_y) = (coarse(1), coarse(2));
    let field = Coarse::new(
        seed,
        period,
        CAVE_OCTAVES,
        width / CAVE_STRETCH_DIVISOR + margin,
        height + margin,
    );
    let shift =
        |warp: &Coarse, x: i32, y: i32| WARP_AMPLITUDE + warp.sample(x, y) * WARP_AMPLITUDE / ONE;
    let mut gallery = vec![false; (width * height) as usize];
    let mut beside = vec![0; height as usize];
    for x in 0..width {
        let first = (terrain.surface_at(x) + depth).clamp(0, height);
        beside[..first as usize].fill(0);
        let mut above = 0;
        for y in first..height - BEDROCK_ROWS {
            let column = x / CAVE_STRETCH_DIVISOR + shift(&warp_x, x, y);
            let level = field.sample(column, y + shift(&warp_y, x, y));
            let side = if level < 0 { -1 } else { 1 };
            if side * above < 0 || side * beside[y as usize] < 0 {
                for row in (y - CAVE_BOX_HEIGHT + 1).max(0)..=y {
                    let from = (row * width + (x - CAVE_BOX_WIDTH / 2).max(0)) as usize;
                    let to = (row * width + (x + CAVE_BOX_WIDTH / 2).min(width - 1)) as usize;
                    gallery[from..=to].fill(true);
                }
            }
            above = side;
            beside[y as usize] = side;
        }
    }
    gallery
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

#[inline(always)]
fn window_has_flag(prefix: &[u32], index: usize, length: usize) -> bool {
    prefix[(index + WET_REACH + 1).min(length)] > prefix[index.saturating_sub(WET_REACH)]
}

pub(super) fn wet_mask(canvas: &Canvas) -> Vec<bool> {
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
        canvas.get(x, y) == Material::Empty
            && y > terrain.surface_at(x) + ROOF_CLEARANCE
            && !canvas.is_built(x, y)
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
                for &(nx, ny) in [(cx - 1, cy), (cx + 1, cy), (cx, cy - 1), (cx, cy + 1)].iter() {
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

pub(super) struct Room {
    pub(super) left: i32,
    pub(super) right: i32,
    pub(super) top: i32,
    pub(super) bottom: i32,
}

pub(super) struct Wall {
    pub(super) x: i32,
    pub(super) top: i32,
    pub(super) bottom: i32,
}

pub(super) struct Route {
    pub(super) points: Vec<(i32, i32)>,
    pub(super) skip: Vec<bool>,
    pub(super) rooms: Vec<Room>,
    pub(super) walls: Vec<Wall>,
    pub(super) stepped: bool,
}

impl Route {
    pub(super) fn add(&mut self, point: (i32, i32), skip: bool) {
        self.points.push(point);
        self.skip.push(skip);
    }
}

fn slope_points(from: (i32, i32), to: (i32, i32), seed: u32) -> Option<Vec<(i32, i32)>> {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    if dy.abs() > dx.abs() {
        return None;
    }
    let steps = dx.abs();
    let direction = if dx >= 0 { 1 } else { -1 };
    let mut points: Vec<(i32, i32)> = Vec::with_capacity(steps as usize + 1);
    for step in 0..=steps {
        let base_y = if steps == 0 {
            from.1
        } else {
            from.1 + dy * step / steps
        };
        let position = (i64::from(step) * i64::from(ONE) / MEANDER_PERIOD) as i32;
        let swing = noise1(seed, position) * MEANDER_AMPLITUDE / ONE;
        let fade = step.min(steps - step).min(MEANDER_FADE);
        let wanted = base_y + swing * fade / MEANDER_FADE;
        let y = match points.last() {
            None => from.1,
            Some(&(_, previous)) => {
                let lowest = (from.1 - step).max(to.1 - (steps - step));
                let highest = (from.1 + step).min(to.1 + (steps - step));
                (previous + (wanted - previous).clamp(-1, 1)).clamp(lowest, highest)
            }
        };
        points.push((from.0 + direction * step, y));
    }
    Some(points)
}

fn plan_route(from: (i32, i32), to: (i32, i32), seed: u32) -> Option<Route> {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    if dy.abs() <= dx.abs() {
        let points = slope_points(from, to, seed)?;
        let skip = vec![false; points.len()];
        return Some(Route {
            points,
            skip,
            rooms: Vec::new(),
            walls: Vec::new(),
            stepped: false,
        });
    }
    let columns = dx.abs();
    let drop = dy.abs();
    let climbs = (drop - columns + CLIMB_NET - 1) / CLIMB_NET;
    if columns < ROOM_WIDTH * climbs {
        return None;
    }
    let ramp = (drop - CLIMB_MAX_ROWS * climbs).max(0);
    let flat = columns - ramp - ROOM_WIDTH * climbs;
    let direction = if dx >= 0 { 1 } else { -1 };
    let sign = dy.signum();
    let mut points = vec![from];
    let mut skip = vec![false];
    let mut rooms = Vec::new();
    let mut walls = Vec::new();
    let push = |points: &mut Vec<(i32, i32)>, skip: &mut Vec<bool>, rise: i32| {
        let (x, y) = points[points.len() - 1];
        points.push((x + direction, y + rise));
        skip.push(false);
    };
    for _ in 0..flat {
        push(&mut points, &mut skip, 0);
    }
    for _ in 0..ramp {
        push(&mut points, &mut skip, sign);
    }
    let covered = drop - ramp;
    for climb in 0..climbs {
        let height = covered / climbs + i32::from(climb < covered % climbs);
        let last = points.len() - 1;
        if sign > 0 {
            let (wall_x, upper) = points[last];
            for _ in 0..ROOM_WIDTH {
                push(&mut points, &mut skip, 0);
                let index = points.len() - 1;
                points[index].1 = upper + height;
            }
            let end = points.len() - 1;
            skip[last + 1..=last + WALL_SKIP].fill(true);
            rooms.push(Room {
                left: (wall_x + direction).min(points[end].0),
                right: (wall_x + direction).max(points[end].0),
                top: upper - CAVE_BOX_HEIGHT + 1,
                bottom: upper + height,
            });
            walls.push(Wall {
                x: wall_x,
                top: upper + 1,
                bottom: upper + height,
            });
        } else {
            let lower = points[last].1;
            for _ in 0..ROOM_WIDTH - 1 {
                push(&mut points, &mut skip, 0);
            }
            push(&mut points, &mut skip, -height);
            let end = points.len() - 1;
            skip[end - WALL_SKIP..end].fill(true);
            let upper = lower - height;
            rooms.push(Room {
                left: points[last].0.min(points[end].0 - direction),
                right: points[last].0.max(points[end].0 - direction),
                top: upper - CAVE_BOX_HEIGHT + 1,
                bottom: lower,
            });
            walls.push(Wall {
                x: points[end].0,
                top: upper + 1,
                bottom: lower,
            });
        }
    }
    Some(Route {
        points,
        skip,
        rooms,
        walls,
        stepped: true,
    })
}

fn skin_or_stone(material: Material) -> bool {
    matches!(material, Material::Grass | Material::Ice | Material::Sand)
}

pub(super) struct Dig {
    gentle: bool,
    centers: Vec<(i32, i32)>,
    cells: Vec<Dug>,
    marks: Vec<usize>,
    kept: Vec<usize>,
}

impl Dig {
    pub(super) fn changes(&self) -> impl Iterator<Item = ((i32, i32), Material)> {
        let mut changes: Vec<((i32, i32), Material)> = self
            .cells
            .iter()
            .map(|dug| ((dug.x, dug.y), dug.before))
            .collect();
        sf_core::sort_by_rank(&mut changes, |&(cell, _)| {
            [i64::from(cell.0), i64::from(cell.1), 0, 0]
        });
        changes.dedup_by_key(|&mut (cell, _)| cell);
        changes.into_iter()
    }

    pub(super) fn into_centers(self) -> Vec<(i32, i32)> {
        self.centers
    }
}

struct Dug {
    x: i32,
    y: i32,
    before: Material,
    ramp: bool,
}

fn carve_cell(
    canvas: &mut Canvas,
    terrain: &Terrain,
    wet: &[bool],
    (x, y): (i32, i32),
    ramp: bool,
    dug: &mut Dig,
) {
    let (width, height) = (canvas.width(), canvas.height());
    if x < 0 || x >= width || y < 0 || y >= height - BEDROCK_ROWS {
        return;
    }
    let index = (y * width + x) as usize;
    if !canvas.reserved[index] {
        canvas.reserved[index] = true;
        dug.marks.push(index);
    }
    let material = canvas.get(x, y);
    let open = matches!(material, Material::Empty | Material::Dirt | Material::Rock)
        || (ramp && skin_or_stone(material));
    let covered = ramp || y >= terrain.surface_at(x) + COVER_ROWS;
    if !open
        || !covered
        || wet[index]
        || (canvas.kept[index] && dug.gentle)
        || material == Material::Empty
    {
        return;
    }
    canvas.set(x, y, Material::Empty);
    dug.cells.push(Dug {
        x,
        y,
        before: material,
        ramp,
    });
}

fn dig_box(
    canvas: &mut Canvas,
    terrain: &Terrain,
    wet: &[bool],
    point: (i32, i32),
    ramp: bool,
    dug: &mut Dig,
) {
    for x in point.0 - CAVE_BOX_WIDTH / 2..=point.0 + CAVE_BOX_WIDTH / 2 {
        for y in point.1 - CAVE_BOX_HEIGHT + 1..=point.1 {
            carve_cell(canvas, terrain, wet, (x, y), ramp, dug);
        }
    }
}

fn keep_cell(canvas: &mut Canvas, (x, y): (i32, i32), dug: &mut Dig) {
    let (width, height) = (canvas.width(), canvas.height());
    if x < 0 || x >= width || y < 0 || y >= height {
        return;
    }
    let index = (y * width + x) as usize;
    if !canvas.kept[index] {
        canvas.kept[index] = true;
        dug.kept.push(index);
    }
}

fn harden_wall(canvas: &mut Canvas, wall: &Wall, dug: &mut Dig) -> bool {
    let (width, height) = (canvas.width(), canvas.height());
    let mut solid = true;
    for y in wall.top..=wall.bottom {
        if wall.x < 0 || wall.x >= width || y < 0 || y >= height {
            return false;
        }
        let index = (y * width + wall.x) as usize;
        let material = canvas.get(wall.x, y);
        if !canvas.kept[index] {
            canvas.kept[index] = true;
            dug.kept.push(index);
        }
        if matches!(material, Material::Dirt | Material::Rock) {
            continue;
        }
        if (canvas.reserved[index] && material == Material::Empty) || material == Material::Water {
            solid = false;
            continue;
        }
        canvas.set(wall.x, y, Material::Rock);
        dug.cells.push(Dug {
            x: wall.x,
            y,
            before: material,
            ramp: false,
        });
    }
    solid
}

fn is_free_room(canvas: &Canvas, room: &Room) -> bool {
    (room.left..=room.right)
        .all(|x| (room.top..=room.bottom).all(|y| canvas.get(x, y) == Material::Empty))
}

fn ground_above(terrain: &Terrain, left: i32, right: i32) -> i32 {
    (left..=right)
        .map(|x| terrain.surface_at(x))
        .max()
        .unwrap_or(0)
}

fn is_covered(canvas: &Canvas, terrain: &Terrain, route: &Route, ramp_points: usize) -> bool {
    let deepest = canvas.height() - BEDROCK_ROWS - 1;
    let reach = CAVE_BOX_WIDTH / 2;
    let points_fit = route.points.iter().enumerate().all(|(step, &(x, y))| {
        route.skip[step]
            || step < ramp_points
            || (y <= deepest
                && y - CAVE_BOX_HEIGHT + 1
                    >= ground_above(terrain, x - reach, x + reach) + COVER_ROWS)
    });
    points_fit
        && route.rooms.iter().all(|room| {
            room.bottom <= deepest
                && room.top >= ground_above(terrain, room.left, room.right) + COVER_ROWS
        })
}

fn hangs_across_a_chamber(terrain: &Terrain, route: &Route) -> bool {
    route.points.iter().any(|&(x, y)| {
        terrain.chambers.iter().any(|chamber| {
            (chamber.left..=chamber.right).contains(&x)
                && y >= chamber.top
                && y - CAVE_BOX_HEIGHT < chamber.bottom
                && y < chamber.bottom - CHAMBER_STEP_ROWS
        })
    })
}

fn crosses_works(canvas: &Canvas, (x, y): (i32, i32)) -> bool {
    let reach = CAVE_BOX_WIDTH / 2;
    (x - reach..=x + reach)
        .any(|column| (y - CAVE_BOX_HEIGHT + 1..=y + 1).any(|row| canvas.is_built(column, row)))
}

pub(super) fn dig_route(
    canvas: &mut Canvas,
    terrain: &Terrain,
    wet: &[bool],
    route: &Route,
    ramp_points: usize,
) -> (Dig, bool) {
    let mut dug = Dig {
        gentle: ramp_points > 0,
        centers: Vec::new(),
        cells: Vec::new(),
        marks: Vec::new(),
        kept: Vec::new(),
    };
    if hangs_across_a_chamber(terrain, route) {
        return (dug, false);
    }
    let points = if route.stepped {
        if !is_covered(canvas, terrain, route, ramp_points) {
            return (dug, false);
        }
        route.points.clone()
    } else {
        settled_points(canvas, terrain, &route.points, ramp_points)
    };
    if points.iter().any(|&point| crosses_works(canvas, point)) {
        return (dug, false);
    }
    let mut centers = Vec::new();
    for (step, &point) in points.iter().enumerate() {
        if !route.skip[step] {
            dig_box(canvas, terrain, wet, point, step < ramp_points, &mut dug);
            centers.push(point);
        }
    }
    for room in &route.rooms {
        for x in room.left..=room.right {
            for y in room.top..=room.bottom {
                carve_cell(canvas, terrain, wet, (x, y), false, &mut dug);
                keep_cell(canvas, (x, y), &mut dug);
            }
        }
    }
    let mut walls_hold = true;
    for wall in &route.walls {
        walls_hold &= harden_wall(canvas, wall, &mut dug);
    }
    for &(cx, cy) in &centers {
        for x in cx - CAVE_BOX_WIDTH / 2..=cx + CAVE_BOX_WIDTH / 2 {
            for y in cy - CAVE_BOX_HEIGHT + 1..=cy {
                keep_cell(canvas, (x, y), &mut dug);
            }
        }
    }
    let grounded = pave_floor(canvas, wet, &centers, &mut dug);
    dug.centers = centers.clone();
    let free = centers.iter().all(|&point| is_free_box(canvas, point))
        && route.rooms.iter().all(|room| is_free_room(canvas, room));
    (dug, walls_hold && free && grounded)
}

fn pave_floor(canvas: &mut Canvas, wet: &[bool], points: &[(i32, i32)], dug: &mut Dig) -> bool {
    let reach = CAVE_BOX_WIDTH / 2;
    let mut floating = false;
    let Some(left) = points.iter().map(|&(x, _)| x - reach).min() else {
        return true;
    };
    let right = points.iter().map(|&(x, _)| x + reach).max().unwrap_or(left);
    let mut floors: Vec<Option<i32>> = vec![None; (right - left + 1) as usize];
    for &(x, y) in points {
        for column in x - reach..=x + reach {
            let floor = &mut floors[(column - left) as usize];
            *floor = Some(floor.map_or(y, |deepest| deepest.max(y)));
        }
    }
    let (width, height) = (canvas.width(), canvas.height());
    for (offset, floor) in floors.into_iter().enumerate() {
        let (x, Some(y)) = (left + offset as i32, floor) else {
            continue;
        };
        let y = y + 1;
        if x < 0 || x >= width || y >= height - BEDROCK_ROWS {
            continue;
        }
        let index = (y * width + x) as usize;
        if wet[index] {
            continue;
        }
        if canvas.reserved[index] {
            if canvas.get(x, y) == Material::Empty {
                let drop = (y..height)
                    .take_while(|&row| canvas.get(x, row) == Material::Empty)
                    .count() as i32;
                if drop > FLOAT_TOLERANCE {
                    floating = true;
                }
            }
            continue;
        }
        if canvas.get(x, y) == Material::Empty {
            for row in y..(y + BRIDGE_ROWS).min(height - BEDROCK_ROWS) {
                let below = (row * width + x) as usize;
                if canvas.get(x, row) != Material::Empty || canvas.reserved[below] || wet[below] {
                    break;
                }
                canvas.set(x, row, Material::Rock);
                dug.cells.push(Dug {
                    x,
                    y: row,
                    before: Material::Empty,
                    ramp: false,
                });
                keep_cell(canvas, (x, row), dug);
            }
        }
        if is_solid(canvas.get(x, y)) {
            keep_cell(canvas, (x, y), dug);
        }
    }
    !floating
}

fn settled_points(
    canvas: &Canvas,
    terrain: &Terrain,
    points: &[(i32, i32)],
    ramp_points: usize,
) -> Vec<(i32, i32)> {
    let mut settled: Vec<(i32, i32)> = points
        .iter()
        .enumerate()
        .map(|(step, &point)| {
            if step < ramp_points {
                point
            } else {
                sunk_below_cover(canvas, terrain, point)
            }
        })
        .collect();
    for step in ramp_points.max(1)..settled.len() {
        settled[step].1 = settled[step].1.max(settled[step - 1].1 - 1);
    }
    for step in (ramp_points..settled.len().saturating_sub(1)).rev() {
        settled[step].1 = settled[step].1.max(settled[step + 1].1 - 1);
    }
    let deepest = canvas.height() - BEDROCK_ROWS - 1;
    for point in settled.iter_mut().skip(ramp_points) {
        point.1 = point.1.min(deepest);
    }
    settled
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
    for x in point.0 - CAVE_BOX_WIDTH / 2..=point.0 + CAVE_BOX_WIDTH / 2 {
        for y in point.1 - CAVE_BOX_HEIGHT + 1..=point.1 {
            if canvas.get(x, y) != Material::Empty {
                return false;
            }
        }
    }
    true
}

pub(super) fn undo(canvas: &mut Canvas, dug: &Dig) {
    for cell in dug.cells.iter().rev() {
        canvas.set(cell.x, cell.y, cell.before);
    }
    for &index in &dug.marks {
        canvas.reserved[index] = false;
    }
    for &index in &dug.kept {
        canvas.kept[index] = false;
    }
}

pub(super) fn reaches(canvas: &Canvas, from: (i32, i32), to: (i32, i32)) -> bool {
    let (width, height) = (canvas.width(), canvas.height());
    let index = |x: i32, y: i32| (y * width + x) as usize;
    let mut seen = vec![false; (width * height) as usize];
    let mut stack = vec![from];
    seen[index(from.0, from.1)] = true;
    while let Some((x, y)) = stack.pop() {
        if (x, y) == to {
            return true;
        }
        for &(nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)].iter() {
            if canvas.get(nx, ny) == Material::Empty && !seen[index(nx, ny)] {
                seen[index(nx, ny)] = true;
                stack.push((nx, ny));
            }
        }
    }
    false
}

fn link_cost(a: (i32, i32), b: (i32, i32)) -> i64 {
    let (dx, dy) = (i64::from(a.0 - b.0), i64::from(a.1 - b.1));
    dx * dx + VERTICAL_WEIGHT * dy * dy
}

fn ramp_down(
    canvas: &Canvas,
    terrain: &Terrain,
    wet: &[bool],
    start: (i32, i32),
    direction: i32,
) -> Option<Vec<(i32, i32)>> {
    let (width, height) = (canvas.width(), canvas.height());
    let mut ramp = vec![start];
    loop {
        let (column, row) = ramp[ramp.len() - 1];
        let ground = ground_above(
            terrain,
            column - CAVE_BOX_WIDTH / 2,
            column + CAVE_BOX_WIDTH / 2,
        );
        if row >= ground + COVER_ROWS + CAVE_BOX_HEIGHT - 1 {
            break;
        }
        if ramp.len() >= RAMP_MAX_POINTS {
            return None;
        }
        ramp.push((column + direction, row + 1));
    }
    let blocked = ramp.iter().any(|&(px, py)| {
        px < CAVE_BOX_WIDTH
            || px >= width - CAVE_BOX_WIDTH
            || py >= height
            || wet[(py * width + px) as usize]
    });
    (!blocked).then_some(ramp)
}

fn entrance_route(
    canvas: &Canvas,
    terrain: &Terrain,
    wet: &[bool],
    anchors: &[(i32, i32)],
    x: i32,
    seed: u32,
) -> Option<(Route, usize)> {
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
    let nearest = anchors
        .iter()
        .copied()
        .min_by_key(|&anchor| (link_cost(start, anchor), anchor))?;
    let toward = if nearest.0 >= x { 1 } else { -1 };
    for direction in [toward, -toward] {
        let Some(ramp) = ramp_down(canvas, terrain, wet, start, direction) else {
            continue;
        };
        let end = ramp[ramp.len() - 1];
        let mut targets: Vec<(i32, i32)> = anchors
            .iter()
            .copied()
            .filter(|anchor| (anchor.0 - end.0) * direction >= 0)
            .collect();
        sf_core::sort_by_rank(&mut targets, |&anchor| {
            [
                link_cost(end, anchor),
                i64::from(anchor.0),
                i64::from(anchor.1),
                0,
            ]
        });
        for target in targets {
            let Some(plan) = plan_route(end, target, hash32(seed, x as u32, ENTRANCE_SALT)) else {
                continue;
            };
            let columns = ramp.iter().chain(&plan.points).map(|point| point.0);
            let rooms = plan.rooms.iter().flat_map(|room| [room.left, room.right]);
            if columns.chain(rooms).any(|column| {
                terrain.crosses_strait(column - CAVE_BOX_WIDTH, column + CAVE_BOX_WIDTH)
            }) {
                continue;
            }
            let ramp_points = ramp.len();
            let mut points = ramp.clone();
            points.extend(plan.points.iter().skip(1));
            let mut skip = vec![false; ramp_points];
            skip.extend(plan.skip.iter().skip(1));
            return Some((
                Route {
                    points,
                    skip,
                    rooms: plan.rooms,
                    walls: plan.walls,
                    stepped: plan.stepped,
                },
                ramp_points,
            ));
        }
    }
    None
}

pub(super) fn open_entrance(
    canvas: &mut Canvas,
    terrain: &mut Terrain,
    wet: &[bool],
    anchors: &[(i32, i32)],
    x: i32,
    seed: u32,
) -> Option<(i32, i32)> {
    let (route, ramp_points) = entrance_route(canvas, terrain, wet, anchors, x, seed)?;
    let (dug, intact) = dig_route(canvas, terrain, wet, &route, ramp_points);
    let target = route.points[route.points.len() - 1];
    if !intact || !reaches(canvas, route.points[0], target) {
        undo(canvas, &dug);
        return None;
    }
    let carved: Vec<(i32, i32)> = dug
        .cells
        .iter()
        .filter(|cell| cell.ramp)
        .map(|cell| (cell.x, cell.y))
        .collect();
    harden_sand(canvas, &carved);
    terrain.routes.push(dug.centers.clone());
    terrain.entrances.push(Entrance {
        mouth: route.points[0],
        bottom: route.points[ramp_points - 1],
    });
    if let Some((left, right)) = columns_of(&carved) {
        terrain
            .occupied
            .push((left - MOUTH_MARGIN, right + MOUTH_MARGIN));
    }
    Some(target)
}

fn open_in_sector(
    canvas: &mut Canvas,
    terrain: &mut Terrain,
    wet: &[bool],
    anchors: &[(i32, i32)],
    (from, to): (i32, i32),
    (sector, seed): (i32, u32),
) -> bool {
    let mut columns = (0..ENTRANCE_ATTEMPTS).map(|attempt| {
        let pick = hash32(
            seed,
            sector as u32 * ENTRANCE_ATTEMPTS + attempt,
            ENTRANCE_SALT,
        );
        from + (pick % (to - from + 1).max(1) as u32) as i32
    });
    columns.any(|x| open_entrance(canvas, terrain, wet, anchors, x, seed).is_some())
}

fn sector_span((first, last): (i32, i32), sector: i32, count: i32) -> (i32, i32) {
    let span = last - first + 1;
    (
        first + span * sector / count,
        first + span * (sector + 1) / count - 1,
    )
}

fn open_entrances(
    canvas: &mut Canvas,
    terrain: &mut Terrain,
    wet: &[bool],
    anchors: &[(i32, i32)],
    seed: u32,
    taken: usize,
) {
    if let Some(strait) = terrain.strait {
        open_island_entrances(canvas, terrain, wet, anchors, strait, seed);
        return;
    }
    let mut opened = 0;
    let count = (canvas.width() / ENTRANCE_PER_WIDTH).clamp(ENTRANCE_COUNT.0, ENTRANCE_COUNT.1);
    let kept = (count - taken as i32).max(1) as usize;
    for sector in 0..count {
        if opened >= kept {
            break;
        }
        let range = sector_span(terrain.inland, sector, count);
        if open_in_sector(canvas, terrain, wet, anchors, range, (sector, seed)) {
            opened += 1;
        }
    }
}

fn open_island_entrances(
    canvas: &mut Canvas,
    terrain: &mut Terrain,
    wet: &[bool],
    anchors: &[(i32, i32)],
    (left, right): (i32, i32),
    seed: u32,
) {
    let count = if canvas.width() >= MapSize::Large.dimensions().0 {
        LARGE_ISLAND_SECTORS
    } else {
        ISLAND_SECTORS
    };
    let (first, last) = terrain.inland;
    let islands = [
        ((first, left - 1), (0, left - 1)),
        ((right + 1, last), (right + 1, canvas.width() - 1)),
    ];
    for (island, (inland, shores)) in (0..).zip(islands) {
        let own: Vec<(i32, i32)> = anchors
            .iter()
            .copied()
            .filter(|&(x, _)| (shores.0..=shores.1).contains(&x))
            .collect();
        for sector in 0..count {
            let range = sector_span(inland, sector, count);
            let draw = (island * count + sector, seed);
            open_in_sector(canvas, terrain, wet, &own, range, draw);
        }
    }
}

fn columns_of(cells: &[(i32, i32)]) -> Option<(i32, i32)> {
    let left = cells.iter().map(|&(x, _)| x).min()?;
    let right = cells.iter().map(|&(x, _)| x).max()?;
    Some((left, right))
}

pub(super) fn harden_sand(canvas: &mut Canvas, carved: &[(i32, i32)]) {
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

pub(crate) fn connect(canvas: &mut Canvas, terrain: &mut Terrain, options: &MapOptions, seed: u32) {
    let wet = wet_mask(canvas);
    let rooms = if options.caves == Caves::None {
        Vec::new()
    } else {
        chambers::dig(canvas, terrain, &wet, hash32(seed, 0, CHAMBER_SALT))
    };
    let mut rng = Rng::new(u64::from(hash32(seed, 0, WORKS_SALT)));
    let rounds = match options.structures {
        Structures::None => 0,
        Structures::Normal => 1,
        Structures::Many => 2,
    };
    for _ in 0..rounds {
        mines::dig(canvas, terrain, &wet, &mut rng);
        dwelling::dig(canvas, terrain, &wet, &mut rng);
    }
    let mut anchors = gallery_anchors(canvas, terrain);
    anchors.retain(|&(x, y)| {
        !terrain
            .chambers
            .iter()
            .any(|chamber| chamber.contains(x, y))
    });
    open_entrances(canvas, terrain, &wet, &anchors, seed, rooms.len());
    anchors.extend(rooms);
    terrain.anchors = anchors;
}

pub(crate) fn settle(canvas: &mut Canvas, terrain: &mut Terrain, seed: u32) -> usize {
    level_floors(canvas, terrain);
    let walk = depths::link(canvas, terrain);
    canvas.passage = walk.passage(canvas);
    speleothems(canvas, terrain, seed);
    let walk = walk::fill_traps(canvas, terrain);
    terrain.filled_caves = fill_isolated(canvas, terrain, &walk);
    terrain.anchors.retain(|&anchor| walk.passes(anchor));
    terrain
        .routes
        .retain(|route| route.iter().any(|&point| walk.passes(point)));
    brace_sand(canvas);
    walk.sealed_percent(canvas, terrain)
}

fn brace_sand(canvas: &mut Canvas) {
    for y in 0..canvas.height() - 1 {
        for x in 1..canvas.width() - 1 {
            let loose = canvas.get(x, y) == Material::Sand
                && (x - 1..=x + 1).any(|below| canvas.get(below, y + 1) == Material::Empty);
            if loose {
                canvas.set(x, y, Material::Rock);
            }
        }
    }
}

pub(super) struct Crumbs {
    seen: Vec<u32>,
    mark: u32,
}

impl Crumbs {
    pub(super) fn new(canvas: &Canvas) -> Crumbs {
        Crumbs {
            seen: vec![0; canvas.cells.len()],
            mark: 0,
        }
    }

    fn cluster(&mut self, canvas: &Canvas, start: (i32, i32), since: u32) -> Vec<(i32, i32)> {
        self.mark += 1;
        let mut cluster = vec![start];
        let mut head = 0;
        if let Some(index) = canvas.index(start.0, start.1) {
            self.seen[index] = self.mark;
        }
        while head < cluster.len() {
            let (x, y) = cluster[head];
            head += 1;
            for &(nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)].iter() {
                let Some(next) = canvas.index(nx, ny) else {
                    return Vec::new();
                };
                if !is_firm(canvas.cells[next]) || self.seen[next] == self.mark {
                    continue;
                }
                let held = canvas.cells[next] == Material::Bedrock || self.seen[next] > since;
                if held || cluster.len() > CLUSTER_FALL {
                    return Vec::new();
                }
                self.seen[next] = self.mark;
                cluster.push((nx, ny));
            }
        }
        cluster
    }

    pub(super) fn drop_all(&mut self, canvas: &mut Canvas) -> bool {
        let since = self.mark;
        let mut dropped = false;
        for y in 1..canvas.height() - BEDROCK_ROWS {
            for x in 1..canvas.width() - 1 {
                let index = (y * canvas.width() + x) as usize;
                if self.seen[index] > since
                    || !is_firm(canvas.cells[index])
                    || is_firm(canvas.get(x - 1, y))
                    || is_firm(canvas.get(x, y - 1))
                {
                    continue;
                }
                for (cx, cy) in self.cluster(canvas, (x, y), since) {
                    canvas.set(cx, cy, Material::Empty);
                    dropped = true;
                }
            }
        }
        dropped
    }

    pub(super) fn drop_around(
        &mut self,
        canvas: &mut Canvas,
        dug: &mut Dig,
        spare_kept: bool,
    ) -> bool {
        let since = self.mark;
        for slot in 0..dug.cells.len() {
            let (x, y) = (dug.cells[slot].x, dug.cells[slot].y);
            if is_firm(canvas.get(x, y)) {
                continue;
            }
            for &(nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)].iter() {
                let Some(next) = canvas.index(nx, ny) else {
                    continue;
                };
                if !is_firm(canvas.cells[next]) || self.seen[next] > since {
                    continue;
                }
                for (cx, cy) in self.cluster(canvas, (nx, ny), since) {
                    let kept = canvas.index(cx, cy).is_some_and(|index| canvas.kept[index]);
                    if spare_kept && kept {
                        return false;
                    }
                    dug.cells.push(Dug {
                        x: cx,
                        y: cy,
                        before: canvas.get(cx, cy),
                        ramp: false,
                    });
                    canvas.set(cx, cy, Material::Empty);
                }
            }
        }
        true
    }
}

pub(super) fn is_firm(material: Material) -> bool {
    matches!(material.kind(), MaterialKind::Static | MaterialKind::Powder)
}

pub(super) fn level_floors(canvas: &mut Canvas, terrain: &Terrain) {
    let (width, height) = (canvas.width(), canvas.height());
    let soil = soil_base(height);
    for _ in 0..LEVEL_SWEEPS {
        let mut changed = false;
        for x in 0..width {
            for side in [-1, 1] {
                let neighbour = x + side;
                if neighbour < 0 || neighbour >= width {
                    continue;
                }
                let first = terrain.surface_at(x) + ROOF_CLEARANCE + 1;
                for y in first..height - BEDROCK_ROWS {
                    if canvas.get(x, y) != Material::Empty || !is_solid(canvas.get(x, y + 1)) {
                        continue;
                    }
                    let mut floor = y;
                    while canvas.get(neighbour, floor) == Material::Empty
                        && canvas.get(neighbour, floor + 1) == Material::Empty
                    {
                        floor += 1;
                    }
                    if canvas.get(neighbour, y) != Material::Empty
                        || floor - y < LEVEL_STEP
                        || !is_solid(canvas.get(neighbour, floor + 1))
                    {
                        continue;
                    }
                    for row in y + LEVEL_STEP..=floor {
                        let index = (row * width + neighbour) as usize;
                        if canvas.kept[index] || canvas.built[index] {
                            continue;
                        }
                        let material = if row < terrain.surface_at(neighbour) + soil {
                            Material::Dirt
                        } else {
                            Material::Rock
                        };
                        canvas.set(neighbour, row, material);
                        changed = true;
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
}

pub(super) fn fill_isolated(canvas: &mut Canvas, terrain: &Terrain, walk: &Walk) -> usize {
    let (width, height) = (canvas.width(), canvas.height());
    let index = |x: i32, y: i32| (y * width + x) as usize;
    let underground = |canvas: &Canvas, x: i32, y: i32| {
        canvas.get(x, y) == Material::Empty
            && y > terrain.surface_at(x) + ROOF_CLEARANCE
            && !canvas.is_built(x, y)
    };
    let mut marked = vec![false; (width * height) as usize];
    let mut stack: Vec<(i32, i32)> = Vec::new();
    let soil = soil_base(height);
    let mut filled = 0;
    for y in 0..height {
        for x in 0..width {
            if !underground(canvas, x, y) || marked[index(x, y)] {
                continue;
            }
            marked[index(x, y)] = true;
            stack.push((x, y));
            let mut cells = Vec::new();
            while let Some((cx, cy)) = stack.pop() {
                cells.push((cx, cy));
                for &(nx, ny) in [(cx - 1, cy), (cx + 1, cy), (cx, cy - 1), (cx, cy + 1)].iter() {
                    if underground(canvas, nx, ny) && !marked[index(nx, ny)] {
                        marked[index(nx, ny)] = true;
                        stack.push((nx, ny));
                    }
                }
            }
            let rows = UNIT_HEIGHT - 1;
            if cells
                .iter()
                .any(|&(cx, cy)| cy + rows < height && walk.stands(canvas, (cx, cy)))
            {
                continue;
            }
            filled += 1;
            for (cx, cy) in cells {
                let material = if cy < terrain.surface_at(cx) + soil {
                    Material::Dirt
                } else {
                    Material::Rock
                };
                canvas.set(cx, cy, material);
            }
        }
    }
    filled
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
            if covered == 0 && canvas.cells[index] == Material::Empty && !canvas.built[index] {
                canvas.cells[index] = original[index];
            }
        }
    }
}

pub(crate) fn lava_basins(canvas: &mut Canvas, rng: &mut Rng, count: i32) {
    let (width, height) = (canvas.width(), canvas.height());
    let zone = (height - height / BASIN_ZONE_DIVISOR, height);
    let mut filled = 0;
    for _ in 0..BASIN_ATTEMPTS {
        if filled >= count {
            return;
        }
        let x = rng.range_i32(BASIN_EDGE_MARGIN, width - BASIN_EDGE_MARGIN - 1);
        if basin_at(canvas, x, zone) {
            filled += 1;
        }
    }
}

pub(crate) fn spread_basins(canvas: &mut Canvas, seed: u32) {
    let (width, height) = (canvas.width(), canvas.height());
    let count = (width / SPREAD_PER_WIDTH).clamp(SPREAD_COUNT.0, SPREAD_COUNT.1);
    let sector = (width - 2 * BASIN_EDGE_MARGIN) / count;
    for index in 0..count {
        let start = (hash32(seed, index as u32, BASIN_SALT) % sector as u32) as i32;
        let first = BASIN_EDGE_MARGIN + index * sector;
        let bottom = height - height * (index % SPREAD_LEVELS) / BASIN_ZONE_DIVISOR;
        let own = (bottom - height / BASIN_ZONE_DIVISOR, bottom);
        let any = (height / 2, height);
        let _ = [own, any].iter().any(|&zone| {
            (0..sector).any(|step| basin_at(canvas, first + (start + step) % sector, zone))
        });
    }
}

fn basin_at(canvas: &mut Canvas, x: i32, (top, bottom): (i32, i32)) -> bool {
    (top..bottom.min(canvas.height() - BEDROCK_ROWS))
        .rev()
        .find(|&y| canvas.get(x, y) == Material::Empty && is_solid(canvas.get(x, y + 1)))
        .is_some_and(|floor| fill_basin(canvas, x, floor, top))
}

pub(crate) fn drain_leaks(canvas: &mut Canvas) {
    let (width, height) = (canvas.width(), canvas.height());
    let mut draining: Vec<(i32, i32)> = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .filter(|&cell| canvas.get(cell.0, cell.1) == Material::Lava && leaks(canvas, cell))
        .collect();
    while let Some((x, y)) = draining.pop() {
        if canvas.get(x, y) == Material::Lava {
            canvas.set(x, y, Material::Empty);
            draining.extend([(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]);
        }
    }
}

fn leaks(canvas: &Canvas, (x, y): (i32, i32)) -> bool {
    [
        (x - 1, y),
        (x + 1, y),
        (x - 1, y + 1),
        (x, y + 1),
        (x + 1, y + 1),
    ]
    .iter()
    .any(|&(nx, ny)| canvas.get(nx, ny) == Material::Empty)
}

pub(super) fn is_solid(material: Material) -> bool {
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
    let sealed = (left - 1..=right + 1).all(|column| is_support(canvas.get(column, y + 1)));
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

fn place_speleothem(canvas: &mut Canvas, x: i32, y: i32, material: Material) {
    let Some(index) = canvas.index(x, y) else {
        return;
    };
    if !canvas.reserved[index] && !canvas.kept[index] && !canvas.built[index] {
        canvas.set_if_empty(x, y, material);
    }
}

fn is_open(canvas: &Canvas, x: i32, y: i32) -> bool {
    canvas.index(x, y).is_some_and(|index| {
        canvas.cells[index] == Material::Empty
            && !canvas.reserved[index]
            && !canvas.kept[index]
            && !canvas.built[index]
    })
}

fn grows_at(seed: u32, x: i32) -> bool {
    noise1(seed, x * ONE / SPELEOTHEM_NOISE_STEP) > SPELEOTHEM_NOISE
}

fn hang_stalactite(canvas: &mut Canvas, seed: u32, x: i32, y: i32, room: i32) {
    let (shortest, spread) = STALACTITE_LENGTH;
    let wanted = shortest + (hash32(seed, x as u32, y as u32) % spread) as i32;
    let length = wanted.min(room - crate::tuning::UNIT_HEIGHT - STALACTITE_CLEARANCE);
    let ceiling = canvas.get(x, y - 1);
    let material = if matches!(ceiling, Material::Rock | Material::Dirt) {
        ceiling
    } else {
        Material::Rock
    };
    for row in 0..length {
        let (left, right) = match row * 3 / length {
            0 => (x - 1, x + 1),
            1 => (x, x + 1),
            _ => (x, x),
        };
        if (left..=right).any(|column| {
            canvas
                .index(column, y + row)
                .is_some_and(|index| canvas.passage[index] != Sweep::Clear)
        }) {
            break;
        }
        for column in left..=right {
            place_speleothem(canvas, column, y + row, material);
        }
    }
}

fn raise_stalagmite(canvas: &mut Canvas, seed: u32, x: i32, y: i32) {
    let spread = (crate::tuning::MAX_STEP_UP - STALAGMITE_HEIGHT_MIN + 1) as u32;
    let height = STALAGMITE_HEIGHT_MIN + (hash32(seed, x as u32, y as u32) % spread) as i32;
    let level = (x - STALAGMITE_LEVEL..=x + STALAGMITE_LEVEL).all(|column| {
        canvas.get(column, y - 1) == Material::Empty && is_solid(canvas.get(column, y + 2))
    });
    let flown = (x - 1..=x + 1).any(|column| {
        (y - height + 1..=y).any(|row| {
            canvas
                .index(column, row)
                .is_some_and(|index| canvas.passage[index] == Sweep::Flown)
        })
    });
    if !level || flown {
        return;
    }
    for row in 0..height {
        let reach = i32::from(row + 1 < height);
        for column in x - reach..=x + reach {
            place_speleothem(canvas, column, y - row, Material::Rock);
        }
    }
}

pub(super) fn speleothems(canvas: &mut Canvas, terrain: &mut Terrain, seed: u32) {
    let (width, height) = (canvas.width(), canvas.height());
    let hanging = hash32(seed, 0, STALACTITE_SALT);
    let standing = hash32(seed, 0, STALAGMITE_SALT);
    let unit = crate::tuning::UNIT_HEIGHT;
    let (mut last_stalactite, mut last_stalagmite) = (-STALACTITE_GAP, -STALAGMITE_GAP);
    for x in 0..width {
        for y in terrain.surface_at(x) + SPELEOTHEM_DEPTH + 1..height {
            if !is_open(canvas, x, y) {
                continue;
            }
            if x - last_stalactite >= STALACTITE_GAP
                && grows_at(hanging, x)
                && is_solid(canvas.get(x, y - 1))
            {
                let room = (y..height)
                    .take_while(|&row| canvas.get(x, row) == Material::Empty)
                    .count() as i32;
                if room >= unit + STALACTITE_ROOM {
                    hang_stalactite(canvas, hanging, x, y, room);
                    last_stalactite = x;
                    terrain.stalactites.push((x, y));
                }
            }
            if x - last_stalagmite >= STALAGMITE_GAP
                && grows_at(standing, x)
                && is_solid(canvas.get(x, y + 1))
            {
                let room = (0..=y)
                    .rev()
                    .take_while(|&row| canvas.get(x, row) == Material::Empty)
                    .count() as i32;
                if room >= unit + STALAGMITE_ROOM {
                    raise_stalagmite(canvas, standing, x, y);
                    last_stalagmite = x;
                    terrain.stalagmites.push((x, y));
                }
            }
        }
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
            if dx * dx + dy * dy <= reach
                && canvas.get(x, y) == Material::Rock
                && !canvas.is_built(x, y)
            {
                canvas.set(x, y, material);
            }
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::{
        Biome, SEED_CAVES, SEED_RELIEF, SEED_SEA, SEED_SKIN, SEED_SOIL, SEED_TUNNELS, island,
        relief, stage_seed,
    };
    use super::*;
    use crate::MapSize;
    use crate::mapgen::noise::fold_seed;
    use crate::mapgen::survey::{Map, Tally};

    pub(in crate::mapgen) const SEEDS: u64 = 20;
    const MIN_USABLE_PERCENT: usize = 90;
    const FLAT_WIDTH: i32 = 240;
    const FLAT_HEIGHT: i32 = 140;
    const FLAT_SURFACE: i32 = 40;

    fn carved(size: MapSize, seed: u64) -> (Canvas, Vec<Material>) {
        let (canvas, _, before) = linkable(size, seed);
        (canvas, before)
    }

    pub(in crate::mapgen) fn linkable(
        size: MapSize,
        seed: u64,
    ) -> (Canvas, Terrain, Vec<Material>) {
        let (width, height) = size.dimensions();
        let folded = fold_seed(seed);
        let mut rng = Rng::new(seed);
        let biome = Biome::pick(&mut rng);
        let mut canvas = Canvas::new(width, height);
        let sea_seed = stage_seed(folded, SEED_SEA);
        let mut terrain = relief::shape(
            &mut rng,
            biome,
            &MapOptions::default(),
            stage_seed(folded, SEED_RELIEF),
            (width, height),
            (
                island::inland_span(width, sea_seed, island::Shore::Wide),
                None,
            ),
        );
        island::shape(&mut terrain, sea_seed, height, island::Shore::Wide);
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
        carve(
            &mut canvas,
            &terrain,
            Density::MANY,
            stage_seed(folded, SEED_CAVES),
        );
        seal_unusable(&mut canvas, &before);
        connect(
            &mut canvas,
            &mut terrain,
            &MapOptions::default(),
            stage_seed(folded, SEED_TUNNELS),
        );
        seal_unusable(&mut canvas, &before);
        (canvas, terrain, before)
    }

    #[test]
    fn undoing_a_dig_restores_every_cell() {
        let mut canvas = Canvas::new(24, 24);
        let terrain = Terrain::bare(Biome::Temperate, vec![0; 24], (0, 23));
        canvas.set(10, 14, Material::Dirt);
        let start = (
            canvas.cells.clone(),
            canvas.reserved.clone(),
            canvas.kept.clone(),
        );
        let wet = vec![false; canvas.cells.len()];
        let mut dug = Dig {
            gentle: false,
            centers: Vec::new(),
            cells: Vec::new(),
            marks: Vec::new(),
            kept: Vec::new(),
        };
        carve_cell(&mut canvas, &terrain, &wet, (10, 14), false, &mut dug);
        let wall = Wall {
            x: 11,
            top: 13,
            bottom: 14,
        };
        assert!(harden_wall(&mut canvas, &wall, &mut dug));
        assert_eq!(canvas.get(11, 14), Material::Rock);
        assert!(Crumbs::new(&canvas).drop_around(&mut canvas, &mut dug, false));
        assert_eq!(canvas.get(11, 14), Material::Empty);
        undo(&mut canvas, &dug);
        assert!(canvas.cells == start.0);
        assert!(canvas.reserved == start.1);
        assert!(canvas.kept == start.2);
    }

    fn flat_terrain(biome: Biome) -> Terrain {
        Terrain::bare(
            biome,
            vec![FLAT_SURFACE; FLAT_WIDTH as usize],
            (0, FLAT_WIDTH - 1),
        )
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

    fn opened(mut canvas: Canvas) -> (Canvas, Terrain) {
        let mut terrain = flat_terrain(Biome::Temperate);
        connect(&mut canvas, &mut terrain, &MapOptions::default(), 5);
        settle(&mut canvas, &mut terrain, 5);
        (canvas, terrain)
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

    struct SolidSums {
        width: i32,
        height: i32,
        sums: Vec<u32>,
    }

    impl SolidSums {
        fn new(canvas: &Canvas) -> SolidSums {
            let (width, height) = (canvas.width(), canvas.height());
            let stride = width as usize + 1;
            let mut sums = vec![0; stride * (height as usize + 1)];
            for y in 0..height {
                let mut row = 0;
                for x in 0..width {
                    row += u32::from(canvas.get(x, y) != Material::Empty);
                    let index = (y as usize + 1) * stride + x as usize + 1;
                    sums[index] = sums[index - stride] + row;
                }
            }
            SolidSums {
                width,
                height,
                sums,
            }
        }

        fn free_box_at(&self, left: i32, top: i32) -> bool {
            let (right, bottom) = (left + CAVE_BOX_WIDTH, top + CAVE_BOX_HEIGHT);
            if left < 0 || top < 0 || right > self.width || bottom > self.height {
                return false;
            }
            let at =
                |x: i32, y: i32| self.sums[y as usize * (self.width as usize + 1) + x as usize];
            at(right, bottom) + at(left, top) == at(right, top) + at(left, bottom)
        }

        fn in_free_box(&self, x: i32, y: i32) -> bool {
            (x - CAVE_BOX_WIDTH + 1..=x)
                .any(|left| (y - CAVE_BOX_HEIGHT + 1..=y).any(|top| self.free_box_at(left, top)))
        }
    }

    #[test]
    fn summed_free_boxes_match_the_cell_by_cell_search() {
        let (canvas, _) = carved(MapSize::Small, 0);
        let solid = SolidSums::new(&canvas);
        let mut free = 0;
        for y in 0..canvas.height() {
            for x in 0..canvas.width() {
                let expected = in_free_box(&canvas, x, y);
                assert_eq!(solid.in_free_box(x, y), expected, "{x} {y}");
                free += usize::from(expected);
            }
        }
        assert!(free > 0);
    }

    #[test]
    fn carved_cells_belong_to_a_walkable_box() {
        for size in MapSize::ALL {
            for seed in 0..SEEDS {
                let (canvas, before) = carved(size, seed);
                let solid = SolidSums::new(&canvas);
                let mut hollow = 0usize;
                let mut usable = 0usize;
                for y in 0..canvas.height() {
                    for x in 0..canvas.width() {
                        let index = y as usize * canvas.width() as usize + x as usize;
                        if before[index] != Material::Empty && canvas.get(x, y) == Material::Empty {
                            hollow += 1;
                            usable += usize::from(solid.in_free_box(x, y));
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
                hollow * 100 <= underground * 60,
                "{seed}: {hollow} of {underground}"
            );
        }
    }

    #[test]
    fn settling_links_two_separate_caves() {
        let mut canvas = flat_canvas(Material::Dirt);
        hollow_out(&mut canvas, 30, 90, 20, 14);
        hollow_out(&mut canvas, 170, 70, 20, 14);
        let anchors = gallery_anchors(&canvas, &flat_terrain(Biome::Temperate));
        assert_eq!(anchors.len(), 2);
        assert!(!connected(&canvas, anchors[0], anchors[1]));
        let (canvas, terrain) = opened(canvas);
        assert_eq!(terrain.anchors, anchors);
        assert!(connected(&canvas, anchors[0], anchors[1]));
    }

    #[test]
    fn pockets_too_small_for_a_unit_are_filled() {
        let mut canvas = flat_canvas(Material::Dirt);
        hollow_out(&mut canvas, 30, 90, 20, 14);
        hollow_out(&mut canvas, 170, 90, 4, 4);
        let (canvas, terrain) = opened(canvas);
        assert!(terrain.filled_caves > 0);
        assert_ne!(canvas.get(171, 92), Material::Empty);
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
        let (canvas, terrain) = opened(canvas);
        assert_eq!(terrain.anchors.len(), 2);
        let reach = WET_REACH as i32;
        for x in 0..FLAT_WIDTH {
            for y in 0..FLAT_HEIGHT {
                let index = (y * FLAT_WIDTH + x) as usize;
                if before[index] == Material::Empty || canvas.get(x, y) != Material::Empty {
                    continue;
                }
                let close = water
                    .iter()
                    .any(|&(wx, wy)| (wx - x).abs() <= reach && (wy - y).abs() <= reach);
                assert!(!close, "{x},{y}");
            }
        }
    }

    #[test]
    fn tunnels_stay_under_their_cover() {
        let mut canvas = flat_canvas(Material::Dirt);
        hollow_out(&mut canvas, 30, 70, 20, 14);
        hollow_out(&mut canvas, 170, 60, 20, 14);
        hollow_out(&mut canvas, 100, 100, 20, 14);
        let before = canvas.cells.clone();
        let (canvas, terrain) = opened(canvas);
        assert_eq!(terrain.anchors.len(), 3);
        let on_a_ramp = |x: i32| {
            terrain.entrances.iter().any(|entrance| {
                let (mouth, bottom) = (entrance.mouth.0, entrance.bottom.0);
                (mouth.min(bottom) - CAVE_BOX_WIDTH..=mouth.max(bottom) + CAVE_BOX_WIDTH)
                    .contains(&x)
            })
        };
        let mut opened = 0;
        for x in (0..FLAT_WIDTH).filter(|&x| !on_a_ramp(x)) {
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
        connect(&mut canvas, &mut terrain, &MapOptions::default(), 5);
        let air = (10, FLAT_SURFACE - 3);
        assert!(canvas.get(air.0, air.1) == Material::Empty);
        assert_eq!(terrain.anchors.len(), 1);
        assert!(!terrain.entrances.is_empty());
        for entrance in &terrain.entrances {
            assert!(connected(&canvas, air, entrance.bottom));
            assert!(connected(&canvas, entrance.bottom, terrain.anchors[0]));
        }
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
        connect(&mut canvas, &mut terrain, &MapOptions::default(), 5);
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

    #[test]
    fn routes_never_turn_back() {
        for (from, to) in [
            ((100, 60), (160, 100)),
            ((160, 100), (100, 60)),
            ((100, 60), (140, 120)),
            ((140, 120), (100, 60)),
        ] {
            let route = plan_route(from, to, 3).expect("route");
            let direction = (to.0 - from.0).signum();
            assert_eq!(route.points[0], from);
            assert_eq!(route.points[route.points.len() - 1], to);
            for pair in route.points.windows(2) {
                assert_eq!(pair[1].0 - pair[0].0, direction);
            }
        }
    }

    #[test]
    fn gentle_routes_stay_within_forty_five_degrees() {
        let route = plan_route((100, 60), (180, 120), 3).expect("route");
        assert!(!route.stepped);
        for pair in route.points.windows(2) {
            assert!((pair[1].1 - pair[0].1).abs() <= 1);
        }
    }

    #[test]
    fn steep_routes_climb_in_nine_wide_shafts() {
        for (from, to) in [((100, 60), (140, 120)), ((140, 120), (100, 60))] {
            let route = plan_route(from, to, 3).expect("route");
            assert!(route.stepped);
            assert!(!route.rooms.is_empty());
            assert_eq!(route.rooms.len(), route.walls.len());
            for (room, wall) in route.rooms.iter().zip(&route.walls) {
                assert_eq!(room.right - room.left + 1, ROOM_WIDTH);
                assert!(wall.bottom - wall.top < CLIMB_MAX_ROWS);
                assert_eq!(room.bottom, wall.bottom);
                assert!(wall.x < room.left || wall.x > room.right);
            }
        }
    }

    #[test]
    fn narrow_steep_pairs_have_no_route() {
        assert!(plan_route((100, 60), (105, 200), 3).is_none());
        assert!(plan_route((100, 60), (100, 90), 3).is_none());
    }

    fn cavern_floor() -> (Canvas, Terrain) {
        let mut canvas = flat_canvas(Material::Dirt);
        hollow_out(&mut canvas, 20, 70, 200, 40);
        (canvas, flat_terrain(Biome::Temperate))
    }

    #[test]
    fn speleothems_grow_in_a_tall_cave() {
        let (mut canvas, mut terrain) = cavern_floor();
        let before = canvas.cells.clone();
        speleothems(&mut canvas, &mut terrain, 11);
        assert!(!terrain.stalactites.is_empty());
        assert!(!terrain.stalagmites.is_empty());
        let mut standing = 0;
        for x in 20..220 {
            let hanging = (70..110)
                .take_while(|&y| canvas.get(x, y) != Material::Empty)
                .count() as i32;
            let raised = (70..110)
                .rev()
                .take_while(|&y| canvas.get(x, y) != Material::Empty)
                .count() as i32;
            assert!(hanging < 9, "{x}: {hanging}");
            assert!(raised <= crate::tuning::MAX_STEP_UP, "{x}: {raised}");
            assert!(
                40 - hanging - raised >= crate::tuning::UNIT_HEIGHT,
                "{x}: {hanging} {raised}"
            );
            standing += raised;
        }
        assert!(standing > 0);
        assert!(canvas.cells != before);
        let (mut again, mut other) = cavern_floor();
        speleothems(&mut again, &mut other, 11);
        assert!(canvas.cells == again.cells);
    }

    #[test]
    fn speleothems_leave_tunnels_and_shallow_caves_alone() {
        let (mut canvas, mut terrain) = cavern_floor();
        canvas.reserved.fill(true);
        let before = canvas.cells.clone();
        speleothems(&mut canvas, &mut terrain, 11);
        assert!(canvas.cells == before);
        canvas.reserved.fill(false);
        canvas.kept.fill(true);
        speleothems(&mut canvas, &mut terrain, 11);
        assert!(canvas.cells == before);
        let mut shallow = flat_canvas(Material::Dirt);
        hollow_out(&mut shallow, 20, FLAT_SURFACE, 200, 6);
        let before = shallow.cells.clone();
        speleothems(&mut shallow, &mut terrain, 11);
        assert!(shallow.cells == before);
    }

    pub(in crate::mapgen) fn most_maps_of_every_size_hold_stalactites(
        map: &Map,
        tally: &mut Tally,
    ) {
        tally.decorated += u64::from(!map.terrain.stalactites.is_empty());
    }

    pub(in crate::mapgen) fn stalactites_are_common(tally: &Tally) {
        let size = tally.size.expect("surveyed size");
        let decorated = tally.decorated;
        assert!(decorated * 2 > SEEDS, "{size:?}: {decorated}");
    }
}
