use super::{BEDROCK_ROWS, Canvas, Terrain, decor};
use sf_core::{Rng, hash32};
use sf_sim::{Material, MaterialKind};

const SITE_ATTEMPTS: u32 = 12;
const SITE_MARGIN: i32 = 10;
const SITE_GAP: i32 = 4;
const TOWER_WIDTH: (i32, i32) = (6, 8);
const TOWER_HEIGHT: (i32, i32) = (16, 26);
const TOWER_SLOPE: i32 = 4;
const TOWER_SALT: u32 = 0x70;
const RUIN_ODDS: u32 = 3;
const RUIN_DEPTH: (i32, i32) = (3, 6);
const RUIN_STEP: u32 = 3;
const CRENEL_ROWS: i32 = 2;
const CRENEL_PERIOD: i32 = 3;
const STEP_WIDTH: i32 = 2;
const STEP_HEIGHT: i32 = 2;
const STEP_COUNT: (i32, i32) = (4, 7);
const LANDING_WIDTH: (i32, i32) = (6, 10);
const STAIRS_SLOPE: i32 = 6;
const CURB_WIDTH: i32 = 2;
const CURB_HEIGHT: i32 = 3;
const SHAFT_WIDTH: i32 = 4;
const WELL_DEPTH: (i32, i32) = (10, 16);
const WELL_WATER_ROWS: i32 = 3;
const WELL_CAVE_MARGIN: i32 = 2;
const WELL_POST_HEIGHT: i32 = 7;
const WELL_SLOPE: i32 = 2;
const PLATFORM_WIDTH: (i32, i32) = (12, 20);
const PLATFORM_SLOPE: i32 = 6;
const PLATFORM_LIFT: (i32, i32) = (12, 18);
const PLANK_ROWS: i32 = 2;
const POST_WIDTH: i32 = 2;
const BRIDGE_OVERHANG: i32 = 4;
const PILLAR_SPACING: i32 = 10;
const KIND_ROLLS: i32 = 4;

enum Kind {
    Tower,
    Stairs,
    Well,
    Platform,
    Bridge,
}

pub(crate) fn build(canvas: &mut Canvas, terrain: &mut Terrain, rng: &mut Rng, count: i32) {
    let mut bridged = 0;
    for index in 0..count {
        if index == 0 {
            if rng.chance(1, 2) {
                if !tower(canvas, terrain, rng) {
                    stairs(canvas, terrain, rng);
                }
            } else if !stairs(canvas, terrain, rng) {
                tower(canvas, terrain, rng);
            }
            continue;
        }
        let kind = match rng.range_i32(0, KIND_ROLLS) {
            0 => Kind::Tower,
            1 => Kind::Stairs,
            2 => Kind::Well,
            3 => Kind::Platform,
            _ if bridged < terrain.lakes.len() => Kind::Bridge,
            _ => Kind::Tower,
        };
        match kind {
            Kind::Tower => {
                tower(canvas, terrain, rng);
            }
            Kind::Stairs => {
                stairs(canvas, terrain, rng);
            }
            Kind::Well => {
                well(canvas, terrain, rng);
            }
            Kind::Platform => platform(canvas, terrain, rng),
            Kind::Bridge => {
                bridge(canvas, terrain, bridged);
                bridged += 1;
            }
        }
    }
}

fn find_site(
    canvas: &Canvas,
    terrain: &Terrain,
    rng: &mut Rng,
    width: i32,
    max_slope: i32,
    accepts: impl Fn(&Canvas, &Terrain, i32, i32) -> bool,
) -> Option<(i32, i32)> {
    let map_width = terrain.surface.len() as i32;
    for _ in 0..SITE_ATTEMPTS {
        let x = rng.range_i32(SITE_MARGIN, map_width - width - SITE_MARGIN);
        if terrain.is_occupied(x - SITE_GAP, x + width + SITE_GAP)
            || (x - 1..=x + width).any(|column| decor::is_wet_column(canvas, terrain, column))
        {
            continue;
        }
        let (highest, lowest) = terrain.span_surface(x, x + width - 1);
        if lowest - highest <= max_slope && accepts(canvas, terrain, x, highest) {
            return Some((x, highest));
        }
    }
    None
}

fn any_site(_: &Canvas, _: &Terrain, _: i32, _: i32) -> bool {
    true
}

fn reserve(terrain: &mut Terrain, left: i32, width: i32) {
    terrain
        .occupied
        .push((left - SITE_GAP, left + width + SITE_GAP));
}

fn raise(canvas: &mut Canvas, terrain: &Terrain, x: i32, top: i32, material: Material) {
    for y in top..terrain.surface_at(x) {
        canvas.set(x, y, material);
    }
}

fn tower(canvas: &mut Canvas, terrain: &mut Terrain, rng: &mut Rng) -> bool {
    let width = rng.range_i32(TOWER_WIDTH.0, TOWER_WIDTH.1);
    let height = rng.range_i32(TOWER_HEIGHT.0, TOWER_HEIGHT.1);
    let ruined = rng.chance(1, RUIN_ODDS);
    let depth = rng.range_i32(RUIN_DEPTH.0, RUIN_DEPTH.1);
    let Some((left, base)) = find_site(canvas, terrain, rng, width, TOWER_SLOPE, any_site) else {
        return false;
    };
    let top = base - height;
    for dx in 0..width {
        raise(canvas, terrain, left + dx, top, Material::Rock);
    }
    for x in left - 1..=left + width {
        canvas.set(x, top + CRENEL_ROWS, Material::Wood);
    }
    if ruined {
        let mut cut = 0;
        for x in left - 1..=left + width {
            cut = (cut + (hash32(x as u32, top as u32, TOWER_SALT) % RUIN_STEP) as i32).min(depth);
            for y in top..top + cut {
                canvas.set(x, y, Material::Empty);
            }
        }
    } else {
        for dx in 0..width {
            let edge = dx == 0 || dx == width - 1;
            if !edge && dx % CRENEL_PERIOD == CRENEL_PERIOD - 1 {
                for y in top..top + CRENEL_ROWS {
                    canvas.set(left + dx, y, Material::Empty);
                }
            }
        }
    }
    reserve(terrain, left, width);
    true
}

fn stair_profile(steps: i32, landing: i32, both_ramps: bool) -> Vec<i32> {
    let ramp: Vec<i32> = (0..steps * STEP_WIDTH)
        .map(|dx| (dx / STEP_WIDTH + 1) * STEP_HEIGHT)
        .collect();
    let mut profile = ramp.clone();
    profile.extend((0..landing).map(|_| steps * STEP_HEIGHT));
    if both_ramps {
        profile.extend(ramp.iter().rev());
    }
    profile
}

fn stairs(canvas: &mut Canvas, terrain: &mut Terrain, rng: &mut Rng) -> bool {
    let steps = rng.range_i32(STEP_COUNT.0, STEP_COUNT.1);
    let landing = rng.range_i32(LANDING_WIDTH.0, LANDING_WIDTH.1);
    let mirrored = rng.chance(1, 2);
    let surface = if rng.chance(1, 2) {
        Material::Wood
    } else {
        Material::Rock
    };
    for both_ramps in [true, false] {
        let mut profile = stair_profile(steps, landing, both_ramps);
        if mirrored {
            profile.reverse();
        }
        let width = profile.len() as i32;
        let Some((left, base)) = find_site(canvas, terrain, rng, width, STAIRS_SLOPE, any_site)
        else {
            continue;
        };
        for (x, lift) in (left..).zip(profile) {
            raise(canvas, terrain, x, base - lift, Material::Rock);
            canvas.set(x, base - lift, surface);
        }
        reserve(terrain, left, width);
        return true;
    }
    false
}

fn solid_around_well(canvas: &Canvas, terrain: &Terrain, left: i32, bottom: i32) -> bool {
    let first = left + CURB_WIDTH - 1 - WELL_CAVE_MARGIN;
    let last = left + CURB_WIDTH + SHAFT_WIDTH + WELL_CAVE_MARGIN;
    bottom + WELL_CAVE_MARGIN < canvas.height() - BEDROCK_ROWS
        && (first..=last).all(|x| {
            (terrain.surface_at(x)..=bottom + WELL_CAVE_MARGIN).all(|y| {
                !matches!(
                    canvas.get(x, y).kind(),
                    MaterialKind::Empty | MaterialKind::Liquid
                )
            })
        })
}

fn well(canvas: &mut Canvas, terrain: &mut Terrain, rng: &mut Rng) -> bool {
    let depth = rng.range_i32(WELL_DEPTH.0, WELL_DEPTH.1);
    let width = 2 * CURB_WIDTH + SHAFT_WIDTH;
    let sealed = |canvas: &Canvas, terrain: &Terrain, left: i32, base: i32| {
        solid_around_well(canvas, terrain, left, base + depth)
    };
    let Some((left, base)) = find_site(canvas, terrain, rng, width, WELL_SLOPE, sealed) else {
        return false;
    };
    let rim = base - CURB_HEIGHT;
    let bottom = base + depth;
    for dx in 0..width {
        raise(canvas, terrain, left + dx, rim, Material::Rock);
    }
    let shaft = left + CURB_WIDTH..left + CURB_WIDTH + SHAFT_WIDTH;
    for y in rim..bottom {
        canvas.set(shaft.start - 1, y, Material::Rock);
        canvas.set(shaft.end, y, Material::Rock);
        let fill = if y >= bottom - WELL_WATER_ROWS {
            Material::Water
        } else {
            Material::Empty
        };
        for x in shaft.clone() {
            canvas.set(x, y, fill);
        }
    }
    for x in shaft.start - 1..=shaft.end {
        canvas.set(x, bottom, Material::Rock);
    }
    let beam = rim - WELL_POST_HEIGHT - 1;
    for y in beam + 1..rim {
        canvas.set(left, y, Material::Wood);
        canvas.set(left + width - 1, y, Material::Wood);
    }
    for x in left..left + width {
        canvas.set(x, beam, Material::Wood);
    }
    reserve(terrain, left, width);
    true
}

fn platform(canvas: &mut Canvas, terrain: &mut Terrain, rng: &mut Rng) {
    let width = rng.range_i32(PLATFORM_WIDTH.0, PLATFORM_WIDTH.1);
    let lift = rng.range_i32(PLATFORM_LIFT.0, PLATFORM_LIFT.1);
    let Some((left, base)) = find_site(canvas, terrain, rng, width, PLATFORM_SLOPE, any_site)
    else {
        return;
    };
    let plank_top = base - lift;
    for dx in 0..width {
        let x = left + dx;
        for y in plank_top..plank_top + PLANK_ROWS {
            canvas.set(x, y, Material::Wood);
        }
        if dx < POST_WIDTH || dx >= width - POST_WIDTH {
            for y in plank_top + PLANK_ROWS..terrain.surface_at(x) {
                canvas.set(x, y, Material::Wood);
            }
        }
    }
    terrain
        .occupied
        .push((left - SITE_GAP, left + width + SITE_GAP));
}

fn bridge(canvas: &mut Canvas, terrain: &Terrain, lake_index: usize) {
    let lake = &terrain.lakes[lake_index];
    let plank_top = lake.level - PLANK_ROWS;
    for x in lake.left - BRIDGE_OVERHANG..=lake.right + BRIDGE_OVERHANG {
        for y in plank_top..plank_top + PLANK_ROWS {
            canvas.set_if_empty(x, y, Material::Wood);
        }
    }
    for x in (lake.left..=lake.right).step_by(PILLAR_SPACING as usize) {
        for y in lake.level..terrain.surface_at(x) {
            canvas.set(x, y, Material::Wood);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mapgen::Biome;
    use crate::mapgen::caves::{is_solid, unit_fits};
    use crate::tuning::{UNIT_HEIGHT, UNIT_WIDTH};

    const WIDTH: i32 = 90;
    const HEIGHT: i32 = 70;
    const GROUND: i32 = 40;
    const SEEDS: u64 = 30;
    const HEADROOM: i32 = 3;

    type Builder = fn(&mut Canvas, &mut Terrain, &mut Rng) -> bool;

    const BUILDERS: [(&str, Builder); 3] = [("tower", tower), ("stairs", stairs), ("well", well)];

    fn flat() -> (Canvas, Terrain) {
        let mut canvas = Canvas::new(WIDTH, HEIGHT);
        for x in 0..WIDTH {
            for y in GROUND..HEIGHT {
                canvas.set(x, y, Material::Dirt);
            }
        }
        let terrain = Terrain {
            biome: Biome::Temperate,
            surface: vec![GROUND; WIDTH as usize],
            lakes: Vec::new(),
            occupied: Vec::new(),
            inland: (0, WIDTH - 1),
            entrances: Vec::new(),
            filled_caves: 0,
            anchors: Vec::new(),
            routes: Vec::new(),
        };
        (canvas, terrain)
    }

    fn built(builder: Builder, seed: u64) -> (Canvas, Terrain) {
        let (mut canvas, mut terrain) = flat();
        assert!(builder(&mut canvas, &mut terrain, &mut Rng::new(seed)));
        (canvas, terrain)
    }

    fn enclosed(canvas: &Canvas, (left, right): (i32, i32), x: i32, y: i32) -> bool {
        let reach = UNIT_WIDTH / 2;
        let head = y - UNIT_HEIGHT;
        let solid_in = |from: i32, to: i32| {
            (from..=to).any(|column| (head + 1..=y).any(|row| is_solid(canvas.get(column, row))))
        };
        unit_fits(canvas, x, y)
            && (head - HEADROOM + 1..=head)
                .any(|row| (x - reach..=x + reach).any(|column| is_solid(canvas.get(column, row))))
            && solid_in(left, x - reach - 1)
            && solid_in(x + reach + 1, right)
    }

    #[test]
    fn structures_are_placed_and_deterministic() {
        for (name, builder) in BUILDERS {
            for seed in 1..=SEEDS {
                let (canvas, terrain) = built(builder, seed);
                assert!(
                    (0..WIDTH).any(|x| canvas.get(x, GROUND - 1) != Material::Empty),
                    "{name} {seed}"
                );
                assert_eq!(terrain.occupied.len(), 1, "{name} {seed}");
                assert!(
                    canvas.cells == built(builder, seed).0.cells,
                    "{name} {seed}"
                );
            }
        }
    }

    #[test]
    fn structures_hold_no_closed_room() {
        for (name, builder) in BUILDERS {
            for seed in 1..=SEEDS {
                let (canvas, terrain) = built(builder, seed);
                let (from, to) = terrain.occupied[0];
                let span = (from + SITE_GAP - 1, to - SITE_GAP);
                for y in 0..HEIGHT {
                    for x in span.0..=span.1 {
                        assert!(!enclosed(&canvas, span, x, y), "{name} {seed} {x} {y}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_well_holds_water_at_its_bottom() {
        for seed in 1..=SEEDS {
            let (canvas, terrain) = built(well, seed);
            let x = terrain.occupied[0].0 + SITE_GAP + CURB_WIDTH;
            let water: Vec<i32> = (0..HEIGHT)
                .filter(|&y| canvas.get(x, y) == Material::Water)
                .collect();
            assert_eq!(water.len() as i32, WELL_WATER_ROWS, "{seed}");
            let bottom = *water.last().expect("water");
            assert!(bottom - GROUND + 1 >= WELL_DEPTH.0, "{seed}");
            assert_eq!(canvas.get(x, bottom + 1), Material::Rock);
            assert_eq!(canvas.get(x, water[0] - 1), Material::Empty);
        }
    }

    #[test]
    fn a_well_refuses_a_site_over_a_cave() {
        let (mut canvas, mut terrain) = flat();
        for x in 0..WIDTH {
            canvas.set(x, GROUND + WELL_DEPTH.0, Material::Empty);
        }
        assert!(!well(&mut canvas, &mut terrain, &mut Rng::new(1)));
    }
}
