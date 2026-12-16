use super::noise::{Fbm2, ONE};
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
const OIL_NUMERATOR: u32 = 1;
const OIL_DENOMINATOR: u32 = 2;

pub(crate) fn carve(canvas: &mut Canvas, terrain: &Terrain, seed: u32) {
    let (width, height) = (canvas.width(), canvas.height());
    let field = Fbm2::new(seed, CAVE_PERIOD, CAVE_OCTAVES, width, height);
    let depth = CAVE_DEPTH_MIN + height / CAVE_DEPTH_DIVISOR;
    let original = canvas.cells.clone();
    for x in 0..width {
        let first = terrain.surface_at(x) + depth;
        for y in first..height - BEDROCK_ROWS {
            if field.sample(x / CAVE_STRETCH_DIVISOR, y).abs() >= CAVE_BAND {
                continue;
            }
            if !matches!(canvas.get(x, y), Material::Dirt | Material::Rock) {
                continue;
            }
            canvas.set(x, y, Material::Empty);
        }
    }
    seal_unusable(canvas, &original);
}

fn seal_unusable(canvas: &mut Canvas, original: &[Material]) {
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

#[cfg(test)]
mod tests {
    use super::super::{Biome, SEED_CAVES, SEED_RELIEF, SEED_SKIN, SEED_SOIL, relief, stage_seed};
    use super::*;
    use crate::MapSize;
    use crate::mapgen::noise::fold_seed;

    const SEEDS: u64 = 20;
    const MIN_USABLE_PERCENT: usize = 90;

    fn carved(size: MapSize, seed: u64) -> (Canvas, Vec<Material>) {
        let (width, height) = size.dimensions();
        let folded = fold_seed(seed);
        let mut rng = Rng::new(seed);
        let biome = Biome::pick(&mut rng);
        let mut canvas = Canvas::new(width, height);
        let terrain = relief::shape(
            &mut rng,
            biome,
            stage_seed(folded, SEED_RELIEF),
            width,
            height,
        );
        relief::lay_layers(
            &mut canvas,
            &terrain,
            stage_seed(folded, SEED_SOIL),
            stage_seed(folded, SEED_SKIN),
        );
        relief::fill_lakes(&mut canvas, &terrain);
        let before = canvas.cells.clone();
        carve(&mut canvas, &terrain, stage_seed(folded, SEED_CAVES));
        (canvas, before)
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
}
