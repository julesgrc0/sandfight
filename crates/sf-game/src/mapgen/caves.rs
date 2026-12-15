use super::noise::{Fbm2, ONE};
use super::{BEDROCK_ROWS, Canvas, Terrain, soil_base};
use sf_core::{Rng, hash32};
use sf_sim::Material;

const CAVE_BAND: i32 = ONE * 7 / 100;
const CAVE_PERIOD: i32 = 32;
const CAVE_OCTAVES: u32 = 2;
const CAVE_DEPTH_MIN: i32 = 8;
const CAVE_DEPTH_DIVISOR: i32 = 60;
const LAVA_DIVISOR: i32 = 12;
const POCKETS_BASE: i32 = 2;
const POCKETS_DIVISOR: i32 = 120;
const POCKET_RADIUS: (i32, i32) = (2, 4);
const POCKET_EDGE_MARGIN: i32 = 8;
const POCKET_DEPTH_MARGIN: i32 = 8;
const POCKET_SALT: u32 = 0x70;
const OIL_NUMERATOR: u32 = 1;
const OIL_DENOMINATOR: u32 = 2;

pub(crate) fn carve(canvas: &mut Canvas, terrain: &Terrain, seed: u32, lava: bool) {
    let (width, height) = (canvas.width(), canvas.height());
    let field = Fbm2::new(seed, CAVE_PERIOD, CAVE_OCTAVES, width, height);
    let depth = CAVE_DEPTH_MIN + height / CAVE_DEPTH_DIVISOR;
    let lava_line = height - height / LAVA_DIVISOR;
    for x in 0..width {
        let first = terrain.surface_at(x) + depth;
        for y in first..height - BEDROCK_ROWS {
            if field.sample(x, y).abs() >= CAVE_BAND {
                continue;
            }
            if !matches!(canvas.get(x, y), Material::Dirt | Material::Rock) {
                continue;
            }
            let filling = if lava && y >= lava_line {
                Material::Lava
            } else {
                Material::Empty
            };
            canvas.set(x, y, filling);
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
