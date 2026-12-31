use super::noise::{self, ONE};
use super::{BEDROCK_ROWS, Biome, Canvas, Lake, Terrain, sea_level, soil_base, strait};
use crate::map_options::{Lakes, MapOptions, Relief};
use crate::skyline::shape_bounds;
use crate::tuning::SKY_FRACTION;
use crate::zones::zone_rect;
use sf_core::{Rng, hash32};
use sf_sim::Material;

const FLAT_PERCENT: i32 = 25;
const STEEP_PERCENT: i32 = 240;
const STEEP_SLOPE: i32 = 2;
const EXTRA_LAKES: i32 = 2;
const RELIEF_PERIOD: (i32, i32) = (105, 180);
const SMOOTH_RADIUS: i32 = 4;
const DUNE_PERIOD: (i32, i32) = (110, 160);
const RELIEF_OCTAVES: u32 = 3;
const DUNE_OCTAVES: u32 = 2;
const SOIL_PERIOD: i64 = 24;
const SOIL_OCTAVES: u32 = 2;
const LARGE_WIDTH: i32 = 864;
const MEDIUM_WIDTH: i32 = 640;
const LAKE_RADIUS_MIN: i32 = 8;
const LAKE_RADIUS_CAP: (i32, i32) = (10, 36);
const LAKE_RADIUS_DIVISOR: i32 = 12;
const LAKE_EDGE_MARGIN: i32 = 8;
const LAKE_GAP: i32 = 14;
const LAKE_ATTEMPTS: u32 = 24;
const BANK_STEP: i32 = 3;
const BANK_REACH: i32 = 14;
const BANK_WALL_LIMIT: i32 = 6;
const LAKE_DEPTH_MIN: i32 = 5;
const LAKE_DEPTH_BASE: i32 = 8;
const LAKE_DEPTH_DIVISOR: i32 = 60;
const LAKE_BEACH: i32 = 3;
const FLOOR_MARGIN: i32 = 12;
const GENTLE_SLOPE: i32 = 2;
const BEACH_ROWS: i32 = 3;
const REPOSE_SLOPE: i32 = 1;
const DESERT_SAND_MIN: i32 = 3;
const DESERT_SAND_SPREAD: u32 = 4;
const ICE_ROWS: i32 = 2;
const SKIN_SALT: u32 = 0x5C;
const LINE_PERIOD: i64 = 28;
const LINE_OCTAVES: u32 = 2;
const LINE_WOBBLE: i32 = 4;
const LAND_PERCENT: usize = 35;
const LAND_HEIGHT: i32 = 6;
const BUILD_RISE: i32 = 30;
const CLIFF_SLOPE: i32 = 5;
const JOIN_SLOPE: i32 = 3;

fn scaled(value: i32, factor: i32) -> i32 {
    ((i64::from(value) * i64::from(factor)) >> 16) as i32
}

#[derive(Copy, Clone)]
pub(crate) struct Band {
    top: i32,
    bottom: i32,
    steep_top: i32,
}

const SURFACE_BAND: Band = Band {
    top: 35,
    bottom: 75,
    steep_top: 22,
};

pub(crate) const HALL_BAND: Band = Band {
    top: 55,
    bottom: 85,
    steep_top: 55,
};

pub(crate) fn shape(
    rng: &mut Rng,
    biome: Biome,
    options: &MapOptions,
    seed: u32,
    size: (i32, i32),
    spans: ((i32, i32), Option<(i32, i32)>),
) -> Terrain {
    shape_within(SURFACE_BAND, rng, biome, options, seed, size, spans)
}

pub(crate) fn shape_within(
    band: Band,
    rng: &mut Rng,
    biome: Biome,
    options: &MapOptions,
    seed: u32,
    (width, height): (i32, i32),
    (inland, channel): ((i32, i32), Option<(i32, i32)>),
) -> Terrain {
    let top = height * band.top / 100;
    let bottom = height * band.bottom / 100;
    let middle = (top + bottom) / 2;
    let amplitude = match options.relief {
        Relief::Flat => (bottom - top) / 2 * FLAT_PERCENT / 100,
        Relief::Hilly => (bottom - top) / 2,
        Relief::Steep => (bottom - top) / 2 * STEEP_PERCENT / 100,
    };
    let ((period_min, period_max), octaves) = match biome {
        Biome::Desert => (DUNE_PERIOD, DUNE_OCTAVES),
        _ => (RELIEF_PERIOD, RELIEF_OCTAVES),
    };
    let period = i64::from(rng.range_i32(period_min, period_max));
    let mut raw: Vec<i32> = (0..width)
        .map(|x| {
            let position = (i64::from(x) * i64::from(ONE) / period) as i32;
            let sample = noise::fbm1(seed, position, octaves).clamp(-ONE, ONE);
            middle + scaled(sample, amplitude)
        })
        .collect();
    if options.relief == Relief::Steep {
        ease_slopes(
            &mut raw,
            (height * band.steep_top / 100, bottom),
            STEEP_SLOPE,
        );
    }
    let surface = smoothed(&raw);
    let mut terrain = Terrain::bare(biome, surface, inland);
    terrain.strait = channel;
    strait::reserve(&mut terrain, options.great_bridge);
    let drawn = match biome {
        Biome::Desert => 0,
        _ if width >= LARGE_WIDTH => rng.range_i32(1, 3),
        _ if width >= MEDIUM_WIDTH => rng.range_i32(1, 2),
        _ => rng.range_i32(0, 1),
    };
    let lake_count = match options.lakes {
        Lakes::None => 0,
        Lakes::Normal => drawn,
        Lakes::Many => drawn + EXTRA_LAKES,
    };
    for _ in 0..lake_count {
        dig_lake(&mut terrain, rng, height);
    }
    terrain
}

pub(crate) fn follow(
    biome: Biome,
    line: &[i32],
    seed: u32,
    (height, zones): (i32, usize),
    inland: (i32, i32),
) -> Terrain {
    let mut raw: Vec<i32> = line
        .iter()
        .enumerate()
        .map(|(x, &row)| {
            let position = (x as i64 * i64::from(ONE) / LINE_PERIOD) as i32;
            let sample = noise::fbm1(seed, position, LINE_OCTAVES).clamp(-ONE, ONE);
            row + scaled(sample, LINE_WOBBLE)
        })
        .collect();
    keep_land(&mut raw, sea_level(height) - LAND_HEIGHT);
    join_zones(&mut raw, height, zones);
    center_slopes(&mut raw, shape_bounds(height), CLIFF_SLOPE);
    let mut terrain = Terrain::bare(biome, smoothed(&raw), inland);
    terrain.ceiling = height / SKY_FRACTION + BUILD_RISE;
    terrain
}

fn keep_land(raw: &mut [i32], shore: i32) {
    let needed = (raw.len() * LAND_PERCENT).div_ceil(100);
    while raw.iter().filter(|&&row| row <= shore).count() < needed {
        for row in raw.iter_mut() {
            *row -= 1;
        }
    }
}

fn join_zones(raw: &mut [i32], height: i32, zones: usize) {
    let width = raw.len() as i32;
    for index in 1..zones {
        let left = zone_rect(width, height, zones, index - 1);
        let right = zone_rect(width, height, zones, index);
        let border = right.min_x;
        let middle = (raw[(border - 1) as usize] + raw[border as usize]) / 2;
        for x in left.min_x..=right.max_x {
            let distance = if x < border {
                border - 1 - x
            } else {
                x - border
            };
            let reach = JOIN_SLOPE * distance;
            let row = &mut raw[x as usize];
            *row = (*row).clamp(middle - reach, middle + reach);
        }
    }
}

fn center_slopes(raw: &mut [i32], bounds: (i32, i32), slope: i32) {
    let mut filled = raw.to_vec();
    ease_slopes(raw, bounds, 2 * slope);
    fill_slopes(&mut filled, bounds, 2 * slope);
    for (row, fill) in raw.iter_mut().zip(filled) {
        *row = (*row + fill) / 2;
    }
    ease_slopes(raw, bounds, slope);
}

fn fill_slopes(raw: &mut [i32], (highest, lowest): (i32, i32), slope: i32) {
    for level in raw.iter_mut() {
        *level = (*level).clamp(highest, lowest);
    }
    for x in 1..raw.len() {
        raw[x] = raw[x].min(raw[x - 1] + slope);
    }
    for x in (1..raw.len()).rev() {
        raw[x - 1] = raw[x - 1].min(raw[x] + slope);
    }
}

fn ease_slopes(raw: &mut [i32], (highest, lowest): (i32, i32), slope: i32) {
    for level in raw.iter_mut() {
        *level = (*level).clamp(highest, lowest);
    }
    for x in 1..raw.len() {
        raw[x] = raw[x].max(raw[x - 1] - slope);
    }
    for x in (1..raw.len()).rev() {
        raw[x - 1] = raw[x - 1].max(raw[x] - slope);
    }
}

pub fn smooth_profile(seed: u64, width: i32, min: i32, max: i32) -> Vec<i32> {
    let mut rng = Rng::new(seed);
    let noise_seed = noise::fold_seed(seed);
    let period = i64::from(rng.range_i32(RELIEF_PERIOD.0, RELIEF_PERIOD.1));
    let middle = (min + max) / 2;
    let amplitude = (max - min) / 2;
    let raw: Vec<i32> = (0..width.max(0))
        .map(|x| {
            let position = (i64::from(x) * i64::from(ONE) / period) as i32;
            let sample = noise::fbm1(noise_seed, position, RELIEF_OCTAVES).clamp(-ONE, ONE);
            middle + scaled(sample, amplitude)
        })
        .collect();
    smoothed(&raw)
        .into_iter()
        .map(|height| height.clamp(min, max))
        .collect()
}

fn smoothed(raw: &[i32]) -> Vec<i32> {
    let last = raw.len() as i32 - 1;
    let window = 2 * SMOOTH_RADIUS + 1;
    (0..=last)
        .map(|x| {
            let total: i32 = (x - SMOOTH_RADIUS..=x + SMOOTH_RADIUS)
                .map(|column| raw[column.clamp(0, last) as usize])
                .sum();
            total / window
        })
        .collect()
}

fn dig_lake(terrain: &mut Terrain, rng: &mut Rng, height: i32) {
    let (first, last) = terrain.inland;
    let width = terrain.surface.len() as i32;
    let cap = (width / LAKE_RADIUS_DIVISOR).clamp(LAKE_RADIUS_CAP.0, LAKE_RADIUS_CAP.1);
    for _ in 0..LAKE_ATTEMPTS {
        let radius = rng.range_i32(LAKE_RADIUS_MIN, cap);
        let centre = rng.range_i32(
            first + radius + LAKE_EDGE_MARGIN,
            last - radius - LAKE_EDGE_MARGIN,
        );
        let left = centre - radius;
        let right = centre + radius;
        if terrain.is_occupied(left - LAKE_GAP, right + LAKE_GAP) {
            continue;
        }
        let level = terrain.surface_at(left).max(terrain.surface_at(right));
        let depth = rng.range_i32(
            LAKE_DEPTH_MIN,
            LAKE_DEPTH_BASE + height / LAKE_DEPTH_DIVISOR,
        );
        let previous = terrain.surface.clone();
        for x in left..=right {
            let distance = i64::from((x - centre).abs()) * i64::from(ONE) / i64::from(radius);
            let squared = scaled(distance as i32, distance as i32);
            let floor = level + scaled(depth, ONE - squared);
            let cell = &mut terrain.surface[x as usize];
            *cell = (*cell).max(floor).min(height - FLOOR_MARGIN);
        }
        soften_banks(terrain, left, right);
        let banks = (left - BANK_REACH - 1, right + BANK_REACH + 1);
        if steepest_wall(terrain, banks.0, banks.1) > BANK_WALL_LIMIT {
            terrain.surface = previous;
            continue;
        }
        terrain.lakes.push(Lake { left, right, level });
        terrain
            .occupied
            .push((left - LAKE_BEACH - 1, right + LAKE_BEACH + 1));
        return;
    }
}

fn soften_banks(terrain: &mut Terrain, left: i32, right: i32) {
    let last = terrain.surface.len() as i32 - 1;
    for step in 1..=BANK_REACH {
        let outer_left = left - step;
        if outer_left >= 0 {
            let limit = terrain.surface[(outer_left + 1) as usize] - BANK_STEP;
            let cell = &mut terrain.surface[outer_left as usize];
            *cell = (*cell).max(limit);
        }
        let outer_right = right + step;
        if outer_right <= last {
            let limit = terrain.surface[(outer_right - 1) as usize] - BANK_STEP;
            let cell = &mut terrain.surface[outer_right as usize];
            *cell = (*cell).max(limit);
        }
    }
}

fn steepest_wall(terrain: &Terrain, from: i32, to: i32) -> i32 {
    (from..to)
        .map(|x| (terrain.surface_at(x + 1) - terrain.surface_at(x)).abs())
        .max()
        .unwrap_or(0)
}

pub(crate) fn lay_layers(canvas: &mut Canvas, terrain: &Terrain, soil_seed: u32, skin_seed: u32) {
    let height = canvas.height();
    let soil_base = soil_base(height);
    for x in 0..canvas.width() {
        let surface = terrain.surface_at(x);
        let position = (i64::from(x) * i64::from(ONE) / SOIL_PERIOD) as i32;
        let wobble = noise::fbm1(soil_seed, position, SOIL_OCTAVES);
        let rock_top = surface + soil_base + scaled(wobble, soil_base / 2);
        for y in surface..height {
            let material = if y >= height - BEDROCK_ROWS {
                Material::Bedrock
            } else if y >= rock_top {
                Material::Rock
            } else {
                Material::Dirt
            };
            canvas.set(x, y, material);
        }
        lay_skin(canvas, terrain, x, hash32(skin_seed, x as u32, SKIN_SALT));
    }
}

fn near_lake(terrain: &Terrain, x: i32) -> bool {
    terrain
        .lakes
        .iter()
        .any(|lake| x >= lake.left - LAKE_BEACH && x <= lake.right + LAKE_BEACH)
}

fn at_repose(terrain: &Terrain, x: i32) -> bool {
    let (highest, lowest) = terrain.span_surface(x - 1, x + 1);
    lowest - highest <= REPOSE_SLOPE * 2
        && (terrain.surface_at(x + 1) - terrain.surface_at(x)).abs() <= REPOSE_SLOPE
        && (terrain.surface_at(x) - terrain.surface_at(x - 1)).abs() <= REPOSE_SLOPE
}

fn is_gentle(terrain: &Terrain, x: i32) -> bool {
    let (highest, lowest) = terrain.span_surface(x - 1, x + 1);
    lowest - highest <= GENTLE_SLOPE
}

fn lay_skin(canvas: &mut Canvas, terrain: &Terrain, x: i32, hash: u32) {
    let surface = terrain.surface_at(x);
    let (material, rows) = match terrain.biome {
        Biome::Desert if at_repose(terrain, x) => (
            Material::Sand,
            DESERT_SAND_MIN + (hash % DESERT_SAND_SPREAD) as i32,
        ),
        Biome::Desert => return,
        Biome::Frozen => (Material::Ice, ICE_ROWS),
        Biome::Temperate if near_lake(terrain, x) && at_repose(terrain, x) => {
            (Material::Sand, BEACH_ROWS)
        }
        Biome::Temperate if is_gentle(terrain, x) => (Material::Grass, 1 + (hash & 1) as i32),
        Biome::Temperate => return,
    };
    for y in surface..surface + rows {
        canvas.set(x, y, material);
    }
}

pub(crate) fn fill_lakes(canvas: &mut Canvas, terrain: &Terrain) {
    for lake in &terrain.lakes {
        for x in lake.left..=lake.right {
            let floor = terrain.surface_at(x);
            for y in lake.level + 1..floor {
                canvas.set(x, y, Material::Water);
            }
            if terrain.biome == Biome::Frozen && floor > lake.level + 1 {
                canvas.set(x, lake.level + 1, Material::Ice);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning::MAX_STEP_UP;

    const SEEDS: u64 = 16;
    const MAX_STEP: i32 = 2;
    const SIZE: (i32, i32) = (640, 324);
    const ZONES: usize = 2;
    const DRIFT: i32 = 6;
    const RAMP_DRIFT: i32 = 7;

    fn shaped(seed: u64, biome: Biome, options: &MapOptions) -> Terrain {
        let mut rng = Rng::new(seed);
        shape(
            &mut rng,
            biome,
            options,
            seed as u32,
            SIZE,
            ((0, SIZE.0 - 1), None),
        )
    }

    fn near_lake_wall(terrain: &Terrain, x: i32) -> bool {
        terrain
            .lakes
            .iter()
            .any(|lake| x >= lake.left - BANK_REACH - 1 && x <= lake.right + BANK_REACH)
    }

    fn followed(line: &[i32], seed: u32) -> Terrain {
        follow(
            Biome::Temperate,
            line,
            seed,
            (SIZE.1, ZONES),
            (0, SIZE.0 - 1),
        )
    }

    fn walls(first: i32, last: i32, top: i32, base: i32) -> Vec<i32> {
        (0..SIZE.0)
            .map(|x| {
                if (first..=last).contains(&x) {
                    top
                } else {
                    base
                }
            })
            .collect()
    }

    #[test]
    fn a_drawn_mesa_keeps_its_top_and_its_walls() {
        let zone = SIZE.0 / ZONES as i32;
        let (first, last) = (zone / 3, 2 * zone / 3 - 1);
        let (top, base) = (SIZE.1 * 25 / 100, SIZE.1 * 60 / 100);
        let half = (top + base) / 2;
        let width = last - first + 1;
        for seed in 0..SEEDS as u32 {
            let terrain = followed(&walls(first, last, top, base), seed);
            let level = (first..=last)
                .filter(|&x| (terrain.surface_at(x) - top).abs() <= DRIFT)
                .count() as i32;
            assert!(level * 100 >= width * 75, "seed {seed}: {level} of {width}");
            let across = (0..zone).filter(|&x| terrain.surface_at(x) <= half).count() as i32;
            assert!(
                (across - width).abs() <= DRIFT,
                "seed {seed}: {across} wide for {width}"
            );
            for x in 0..zone {
                let inside = (x - first).min(last - x);
                let ramp = (half - CLIFF_SLOPE * (2 * inside + 1) / 2).clamp(top, base);
                let gap = (terrain.surface_at(x) - ramp).abs();
                assert!(gap <= RAMP_DRIFT, "seed {seed} column {x}: {gap}");
            }
        }
    }

    #[test]
    fn a_drawn_tower_keeps_most_of_its_height() {
        let (first, last) = (100, 111);
        let (top, base) = (SIZE.1 * 25 / 100, SIZE.1 * 60 / 100);
        for seed in 0..SEEDS as u32 {
            let terrain = followed(&walls(first, last, top, base), seed);
            let height = base - terrain.surface_at((first + last) / 2);
            assert!(
                height >= (base - top) / 2 - DRIFT,
                "seed {seed}: {height} of {}",
                base - top
            );
        }
    }

    #[test]
    fn centred_slopes_are_never_steeper_than_asked() {
        let bounds = (SIZE.1 * 22 / 100, SIZE.1 * 88 / 100);
        let (top, base) = bounds;
        let sawtooth = (0..SIZE.0).map(|x| top + 9 * (x % 23 - 11).abs()).collect();
        let step = walls(0, SIZE.0 / 2, top, base);
        let tower = walls(100, 111, top, base);
        let comb = (0..SIZE.0)
            .map(|x| if x / 3 % 2 == 0 { top } else { base })
            .collect();
        let mut lines: Vec<Vec<i32>> = vec![sawtooth, step, tower, comb];
        for seed in 0..SEEDS {
            let mut rng = Rng::new(seed);
            lines.push((0..SIZE.0).map(|_| rng.range_i32(0, SIZE.1)).collect());
        }
        for (index, mut line) in lines.into_iter().enumerate() {
            center_slopes(&mut line, bounds, CLIFF_SLOPE);
            for (x, pair) in line.windows(2).enumerate() {
                let gap = (pair[1] - pair[0]).abs();
                assert!(gap <= CLIFF_SLOPE, "line {index} column {x}: {gap}");
            }
            assert!(line.iter().all(|row| (top..=base).contains(row)));
        }
    }

    #[test]
    fn two_zones_meet_on_a_walkable_ramp() {
        let zone = SIZE.0 / ZONES as i32;
        let (high, low) = (SIZE.1 * 25 / 100, SIZE.1 * 80 / 100);
        let line: Vec<i32> = (0..SIZE.0)
            .map(|x| if x < zone { high } else { low })
            .collect();
        for seed in 0..SEEDS as u32 {
            let terrain = followed(&line, seed);
            for x in 0..SIZE.0 - 1 {
                let step = (terrain.surface_at(x + 1) - terrain.surface_at(x)).abs();
                assert!(step <= MAX_STEP_UP, "seed {seed} column {x}: step {step}");
            }
            assert!((terrain.surface_at(zone / 3) - high).abs() <= DRIFT);
            assert!((terrain.surface_at(SIZE.0 - zone / 3) - low).abs() <= DRIFT);
        }
    }

    #[test]
    fn surface_steps_stay_gentle() {
        for relief in Relief::ALL {
            let options = MapOptions {
                relief,
                ..MapOptions::default()
            };
            for seed in 0..SEEDS {
                for biome in [Biome::Temperate, Biome::Desert, Biome::Frozen] {
                    let terrain = shaped(seed, biome, &options);
                    for x in 0..SIZE.0 - 1 {
                        let step = (terrain.surface_at(x + 1) - terrain.surface_at(x)).abs();
                        assert!(
                            step <= MAX_STEP || near_lake_wall(&terrain, x),
                            "{relief:?} seed {seed} column {x}: step {step}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn lakes_on_steep_relief_have_no_cliff() {
        let options = MapOptions {
            relief: Relief::Steep,
            lakes: Lakes::Many,
            ..MapOptions::default()
        };
        for seed in 0..SEEDS * 4 {
            let terrain = shaped(seed, Biome::Temperate, &options);
            let step = steepest_wall(&terrain, 0, SIZE.0 - 1);
            assert!(step <= BANK_WALL_LIMIT, "seed {seed}: step {step}");
        }
    }
}
