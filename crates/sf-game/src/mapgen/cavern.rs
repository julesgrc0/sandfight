use super::noise::{self, ONE};
use super::{
    BASIN_MAX, BEDROCK_ROWS, Biome, Canvas, LAVA_DENOMINATOR, LAVA_NUMERATOR, SEED_LAVA,
    SEED_RELIEF, SEED_SKIN, SEED_SOIL, SEED_SPELEOTHEMS, Terrain, caves, relief, stage_seed,
    structure_plan, structures,
};
use crate::map_options::{LavaPools, MapOptions};
use crate::settings::GameSettings;
use crate::tuning::UNIT_HEIGHT;
use sf_core::{Rng, hash32};
use sf_sim::Material;

pub(crate) const WALL_REACH: i32 = 14;
const WALL_STEP_MIN: i32 = 4;
const BLOCK_WIDTH: (i32, i32) = (14, 22);
const BLOCK_HEIGHT: (i32, i32) = (10, 16);
const SOCLE_SIDE: i32 = 8;
const SOCLE_TOP: i32 = 4;
const INNER_CLEARANCE: i32 = WALL_REACH + 2;
const CEILING_PERCENT: (i32, i32) = (8, 16);
const CEILING_PERIOD: i64 = 70;
const CEILING_OCTAVES: u32 = 3;
const HEADROOM: i32 = 40;
const PILLAR_PER_WIDTH: i32 = 320;
const PILLAR_COUNT: (i32, i32) = (1, 4);
const PILLAR_WIDTH: (i32, i32) = (10, 18);
const PILLAR_ATTEMPTS: u32 = 16;
const PILLAR_PASSAGE: (i32, i32) = (22, 32);
const PILLAR_REACH: i32 = 12;
const PILLAR_MARGIN: i32 = 4;
const PILLAR_TAPER: i32 = 3;
const PILLAR_SALT: u32 = 0x91;
const SPELEOTHEM_SPACING: (i32, i32) = (14, 30);
const STALACTITE_LENGTH: (i32, i32) = (4, 14);
const STALACTITE_HALF: (i32, i32) = (1, 3);
const STALAGMITE_HEIGHT: (i32, i32) = (3, 7);
const BASIN_WIDTH: (i32, i32) = (12, 24);
const BASIN_DEPTH: (i32, i32) = (3, 5);
const BASIN_ATTEMPTS: u32 = 24;
const BASIN_LINING: i32 = 2;
const BASIN_PER_WIDTH: i32 = 110;
const BASIN_SPREAD: (i32, i32) = (3, 8);

pub(crate) fn draft(settings: &GameSettings, player_count: usize, seed: u64) -> (Canvas, Terrain) {
    let settings = settings.sanitized();
    let options = settings.map;
    let (width, height) = settings.map_size.dimensions();
    let folded = noise::fold_seed(seed);
    let mut rng = Rng::new(seed);
    let biome = Biome::pick(&mut rng).wanted(options.climate);
    let lava = rng.chance(LAVA_NUMERATOR, LAVA_DENOMINATOR);
    let inland = (INNER_CLEARANCE, width - 1 - INNER_CLEARANCE);
    let mut terrain = relief::shape_within(
        relief::HALL_BAND,
        &mut rng,
        biome,
        &options,
        stage_seed(folded, SEED_RELIEF),
        (width, height),
        (inland, None),
    );
    terrain.occupied.push((0, inland.0 - 1));
    terrain.occupied.push((inland.1 + 1, width - 1));
    let mut canvas = Canvas::new(width, height);
    relief::lay_layers(
        &mut canvas,
        &terrain,
        stage_seed(folded, SEED_SOIL),
        stage_seed(folded, SEED_SKIN),
    );
    relief::fill_lakes(&mut canvas, &terrain);
    let speleothem_seed = stage_seed(folded, SEED_SPELEOTHEMS);
    let ceiling = ceiling_rows((width, height), speleothem_seed);
    hang_ceiling(&mut canvas, &ceiling);
    raise_pillars(&mut canvas, &mut terrain, &ceiling, &mut rng);
    sink_lava(&mut canvas, &mut terrain, &options, lava, folded, &mut rng);
    let (rounds, count) = structure_plan(options.structures, player_count);
    for _ in 0..rounds {
        structures::build_indoors(&mut canvas, &mut terrain, &mut rng, count);
    }
    grow_speleothems(&mut canvas, &terrain, &ceiling, speleothem_seed);
    caves::drain_leaks(&mut canvas);
    (canvas, terrain)
}

fn ceiling_rows((width, height): (i32, i32), seed: u32) -> Vec<i32> {
    let highest = height * CEILING_PERCENT.0 / 100;
    let lowest = height * CEILING_PERCENT.1 / 100;
    let middle = (highest + lowest) / 2;
    let amplitude = (lowest - highest) / 2;
    (0..width)
        .map(|x| {
            let position = (i64::from(x) * i64::from(ONE) / CEILING_PERIOD) as i32;
            let sample = noise::fbm1(seed, position, CEILING_OCTAVES).clamp(-ONE, ONE);
            let wave = ((i64::from(sample) * i64::from(amplitude)) >> 16) as i32;
            (middle + wave).clamp(highest, lowest)
        })
        .collect()
}

fn hang_ceiling(canvas: &mut Canvas, ceiling: &[i32]) {
    for (x, &depth) in (0..).zip(ceiling) {
        for y in 0..depth {
            let material = if y < SOCLE_TOP {
                Material::Bedrock
            } else {
                Material::Rock
            };
            canvas.set(x, y, material);
        }
    }
}

fn pillar_trim(seed: u32, column: i32, width: i32) -> i32 {
    let edge = column.min(width - 1 - column);
    let jitter = (hash32(seed, column as u32, PILLAR_SALT) % 3) as i32;
    (PILLAR_TAPER - edge).max(0) * PILLAR_TAPER + jitter
}

fn raise_pillars(canvas: &mut Canvas, terrain: &mut Terrain, ceiling: &[i32], rng: &mut Rng) {
    let (first, last) = terrain.inland;
    let count = (canvas.width() / PILLAR_PER_WIDTH).clamp(PILLAR_COUNT.0, PILLAR_COUNT.1);
    let sector = (last - first + 1) / count;
    for index in 0..count {
        for _ in 0..PILLAR_ATTEMPTS {
            let width = rng.range_i32(PILLAR_WIDTH.0, PILLAR_WIDTH.1);
            let start = first + index * sector;
            let left = rng.range_i32(start, start + sector - width);
            let right = left + width - 1;
            if terrain.is_occupied(left - PILLAR_MARGIN, right + PILLAR_MARGIN) {
                continue;
            }
            let roof = (left..=right)
                .map(|x| ceiling[x as usize])
                .max()
                .unwrap_or(0);
            let (floor, _) = terrain.span_surface(left, right);
            raise_pillar(canvas, terrain, ceiling, (left, width), (roof, floor), rng);
            terrain
                .occupied
                .push((left - PILLAR_MARGIN, right + PILLAR_MARGIN));
            break;
        }
    }
}

fn raise_pillar(
    canvas: &mut Canvas,
    terrain: &Terrain,
    ceiling: &[i32],
    (left, width): (i32, i32),
    (roof, floor): (i32, i32),
    rng: &mut Rng,
) {
    let tip = floor - rng.range_i32(PILLAR_PASSAGE.0, PILLAR_PASSAGE.1);
    let hanging = rng.chance(1, 2) || roof + HEADROOM >= floor - PILLAR_REACH;
    let top = if hanging {
        tip
    } else {
        rng.range_i32(roof + HEADROOM, floor - PILLAR_REACH)
    };
    let seed = rng.next_u64() as u32;
    for column in 0..width {
        let x = left + column;
        let trim = pillar_trim(seed, column, width);
        let rows = if hanging {
            ceiling[x as usize]..top - trim
        } else {
            top + trim..terrain.surface_at(x)
        };
        for y in rows {
            canvas.set(x, y, Material::Rock);
        }
    }
}

fn sink_lava(
    canvas: &mut Canvas,
    terrain: &mut Terrain,
    options: &MapOptions,
    drawn: bool,
    folded: u32,
    rng: &mut Rng,
) {
    match options.lava {
        LavaPools::Any if drawn => {
            for _ in 0..rng.range_i32(1, BASIN_MAX) {
                sink_basin(canvas, terrain, rng);
            }
        }
        LavaPools::Always => {
            let mut spread = Rng::new(u64::from(stage_seed(folded, SEED_LAVA)));
            let count = (canvas.width() / BASIN_PER_WIDTH).clamp(BASIN_SPREAD.0, BASIN_SPREAD.1);
            for _ in 0..count {
                sink_basin(canvas, terrain, &mut spread);
            }
        }
        LavaPools::Any | LavaPools::None => {}
    }
}

fn sink_basin(canvas: &mut Canvas, terrain: &mut Terrain, rng: &mut Rng) {
    let (first, last) = terrain.inland;
    for _ in 0..BASIN_ATTEMPTS {
        let width = rng.range_i32(BASIN_WIDTH.0, BASIN_WIDTH.1);
        let depth = rng.range_i32(BASIN_DEPTH.0, BASIN_DEPTH.1);
        let left = rng.range_i32(first + BASIN_LINING, last - width - BASIN_LINING);
        let right = left + width - 1;
        if terrain.is_occupied(left - PILLAR_MARGIN, right + PILLAR_MARGIN) {
            continue;
        }
        let (_, level) = terrain.span_surface(left - 1, right + 1);
        if level + depth + BASIN_LINING >= canvas.height() - BEDROCK_ROWS {
            continue;
        }
        for x in left - BASIN_LINING..=right + BASIN_LINING {
            for y in terrain.surface_at(x)..=level + depth + BASIN_LINING {
                canvas.set(x, y, Material::Rock);
            }
        }
        for x in left..=right {
            for y in terrain.surface_at(x)..=level + depth {
                let material = if y > level {
                    Material::Lava
                } else {
                    Material::Empty
                };
                canvas.set(x, y, material);
            }
        }
        terrain
            .occupied
            .push((left - PILLAR_MARGIN, right + PILLAR_MARGIN));
        return;
    }
}

fn grow_speleothems(canvas: &mut Canvas, terrain: &Terrain, ceiling: &[i32], seed: u32) {
    let (first, last) = terrain.inland;
    let mut rng = Rng::new(u64::from(seed));
    let mut x = first;
    loop {
        x += rng.range_i32(SPELEOTHEM_SPACING.0, SPELEOTHEM_SPACING.1);
        if x > last {
            break;
        }
        let half = rng.range_i32(STALACTITE_HALF.0, STALACTITE_HALF.1);
        let length = rng.range_i32(STALACTITE_LENGTH.0, STALACTITE_LENGTH.1);
        hang_stalactite(canvas, ceiling, x, (half, length));
        let foot = x + rng.range_i32(SPELEOTHEM_SPACING.0, SPELEOTHEM_SPACING.1) / 2;
        let height = rng.range_i32(STALAGMITE_HEIGHT.0, STALAGMITE_HEIGHT.1);
        let spread = height / 2 + 1;
        if foot + spread <= last && !terrain.is_occupied(foot - spread, foot + spread) {
            raise_stalagmite(canvas, terrain, foot, (spread, height));
        }
    }
}

fn cone(offset: i32, half: i32, length: i32) -> i32 {
    length * (half + 1 - offset.abs()) / (half + 1)
}

fn hang_stalactite(canvas: &mut Canvas, ceiling: &[i32], x: i32, (half, length): (i32, i32)) {
    for offset in -half..=half {
        let Some(&roof) = ceiling.get((x + offset).max(0) as usize) else {
            continue;
        };
        for y in roof..roof + cone(offset, half, length) {
            canvas.set_if_empty(x + offset, y, Material::Rock);
        }
    }
}

fn raise_stalagmite(canvas: &mut Canvas, terrain: &Terrain, x: i32, (half, height): (i32, i32)) {
    for offset in -half..=half {
        let floor = terrain.surface_at(x + offset);
        let raised = cone(offset, half, height).min(UNIT_HEIGHT - 1);
        for y in floor - raised..floor {
            canvas.set_if_empty(x + offset, y, Material::Rock);
        }
    }
}

struct Course {
    top: i32,
    bottom: i32,
    reach: i32,
    joints: Vec<i32>,
}

fn courses(height: i32, margin: i32, rng: &mut Rng) -> Vec<Course> {
    let mut courses = Vec::new();
    let mut top = 0;
    while top < height {
        let bottom = top + rng.range_i32(BLOCK_HEIGHT.0, BLOCK_HEIGHT.1) + 1;
        let reach = margin + rng.range_i32(WALL_STEP_MIN, WALL_REACH);
        let mut joints = Vec::new();
        let mut joint = reach - 1 - rng.range_i32(BLOCK_WIDTH.0, BLOCK_WIDTH.1);
        while joint >= SOCLE_SIDE {
            joints.push(joint);
            joint -= rng.range_i32(BLOCK_WIDTH.0, BLOCK_WIDTH.1) + 1;
        }
        courses.push(Course {
            top,
            bottom,
            reach,
            joints,
        });
        top = bottom;
    }
    courses
}

fn wall_cell(course: &Course, depth: i32, y: i32, height: i32) -> Material {
    if depth < SOCLE_SIDE || y < SOCLE_TOP || y >= height - BEDROCK_ROWS {
        Material::Bedrock
    } else if y == course.top || course.joints.contains(&depth) {
        Material::Dirt
    } else {
        Material::Rock
    }
}

pub(crate) fn wall_in(hall: &Canvas, margin: i32, seed: u32) -> Canvas {
    let (width, height) = (hall.width, hall.height);
    let mut walled = Canvas::new(width + 2 * margin, height);
    for y in 0..height {
        for x in 0..width {
            walled.set(x + margin, y, hall.get(x, y));
        }
    }
    let mut rng = Rng::new(u64::from(seed));
    let last = walled.width - 1;
    for mirrored in [false, true] {
        for course in courses(height, margin, &mut rng) {
            for y in course.top..course.bottom.min(height) {
                for depth in 0..course.reach {
                    let x = if mirrored { last - depth } else { depth };
                    walled.set(x, y, wall_cell(&course, depth, y, height));
                }
            }
        }
    }
    walled
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map_options::Landform;
    use crate::settings::{MapSize, TerrainMode};

    const SEEDS: u64 = 12;

    #[test]
    fn the_ceiling_stays_in_its_band_high_above_the_floor() {
        for size in MapSize::ALL {
            let (width, height) = size.dimensions();
            for seed in 0..SEEDS as u32 {
                for depth in ceiling_rows((width, height), seed) {
                    assert!(depth >= height * CEILING_PERCENT.0 / 100, "{size:?} {seed}");
                    assert!(depth <= height * CEILING_PERCENT.1 / 100, "{size:?} {seed}");
                    assert!(height * 55 / 100 - depth >= HEADROOM, "{size:?} {seed}");
                }
            }
        }
    }

    #[test]
    fn lava_fills_sealed_basins_in_the_floor() {
        let mut settings = GameSettings {
            terrain: TerrainMode::Generated,
            ..GameSettings::default()
        };
        settings.map.landform = Landform::Cavern;
        settings.map.lava = LavaPools::Always;
        for seed in 1..=SEEDS {
            let (canvas, _) = draft(&settings, 2, seed);
            let lava = canvas
                .cells
                .iter()
                .filter(|&&material| material == Material::Lava)
                .count();
            assert!(lava > 0, "{seed}");
        }
    }
}
