use super::noise::{Fbm2, ONE};
use super::{BEDROCK_ROWS, Canvas, Terrain, soil_base};
use sf_core::{Rng, hash32};
use sf_sim::Material;

const CAVE_BAND: i32 = ONE * 4 / 100;
const CAVE_PERIOD: i32 = 40;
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
const OIL_NUMERATOR: u32 = 1;
const OIL_DENOMINATOR: u32 = 2;

pub(crate) fn carve(canvas: &mut Canvas, terrain: &Terrain, seed: u32) {
    let (width, height) = (canvas.width(), canvas.height());
    let field = Fbm2::new(seed, CAVE_PERIOD, CAVE_OCTAVES, width, height);
    let depth = CAVE_DEPTH_MIN + height / CAVE_DEPTH_DIVISOR;
    for x in 0..width {
        let first = terrain.surface_at(x) + depth;
        for y in first..height - BEDROCK_ROWS {
            if field.sample(x, y).abs() >= CAVE_BAND {
                continue;
            }
            if !matches!(canvas.get(x, y), Material::Dirt | Material::Rock) {
                continue;
            }
            canvas.set(x, y, Material::Empty);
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
        if fill_basin(canvas, x, floor) {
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

fn fill_basin(canvas: &mut Canvas, x: i32, floor: i32) -> bool {
    let Some(base) = row_span(canvas, x, floor) else {
        return false;
    };
    fill_row(canvas, base, floor);
    let centre = (base.0 + base.1) / 2;
    for lift in 1..BASIN_ROWS {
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
        fill_pocket(canvas, (x, y), radius, material);
    }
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
