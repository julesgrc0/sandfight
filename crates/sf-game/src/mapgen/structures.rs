use super::{BEDROCK_ROWS, Canvas, Site, SiteKind, Terrain, decor};
use crate::tuning::MAX_STEP_UP;
use sf_core::{Rng, hash32};
use sf_sim::{Material, MaterialKind};

const SITE_ATTEMPTS: u32 = 24;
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
const STEP_WIDTH: i32 = 5;
const STEP_HEIGHT: i32 = MAX_STEP_UP;
const STEP_COUNT: (i32, i32) = (4, 6);
const SINGLE_FLIGHT_ODDS: (u32, u32) = (2, 3);
const EXTENSION_STEPS: i32 = 6;
const LANDING_WIDTH: (i32, i32) = (6, 8);
const STAIRS_SLOPE: i32 = 16;
const STAIRS_ATTEMPTS: u32 = 80;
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

#[derive(Copy, Clone, PartialEq, Eq)]
enum Kind {
    Tower,
    Stairs,
    Well,
    Platform,
    Bridge,
}

pub(crate) fn build(canvas: &mut Canvas, terrain: &mut Terrain, rng: &mut Rng, count: i32) {
    let mut kinds = vec![Kind::Tower, Kind::Stairs, Kind::Well, Kind::Platform];
    if !terrain.lakes.is_empty() {
        kinds.push(Kind::Bridge);
    }
    build_from(kinds, canvas, terrain, rng, count);
}

pub(crate) fn build_indoors(canvas: &mut Canvas, terrain: &mut Terrain, rng: &mut Rng, count: i32) {
    let kinds = vec![Kind::Tower, Kind::Stairs, Kind::Platform];
    build_from(kinds, canvas, terrain, rng, count);
}

fn build_from(
    mut kinds: Vec<Kind>,
    canvas: &mut Canvas,
    terrain: &mut Terrain,
    rng: &mut Rng,
    count: i32,
) {
    let mut placed = 0;
    if count > 0 {
        let order = if rng.chance(1, 2) {
            [Kind::Tower, Kind::Stairs]
        } else {
            [Kind::Stairs, Kind::Tower]
        };
        for kind in order {
            if place(canvas, terrain, rng, kind) {
                kinds.retain(|&other| other != kind);
                placed += 1;
                break;
            }
        }
    }
    while placed < count && !kinds.is_empty() {
        let kind = kinds.remove(rng.range_i32(0, kinds.len() as i32 - 1) as usize);
        if place(canvas, terrain, rng, kind) {
            placed += 1;
        }
    }
}

fn place(canvas: &mut Canvas, terrain: &mut Terrain, rng: &mut Rng, kind: Kind) -> bool {
    match kind {
        Kind::Tower => tower(canvas, terrain, rng),
        Kind::Stairs => stairs(canvas, terrain, rng),
        Kind::Well => well(canvas, terrain, rng),
        Kind::Platform => platform(canvas, terrain, rng),
        Kind::Bridge => {
            bridge(canvas, terrain, 0);
            true
        }
    }
}

fn find_site(
    canvas: &Canvas,
    terrain: &Terrain,
    rng: &mut Rng,
    width: i32,
    (max_slope, attempts): (i32, u32),
    accepts: impl Fn(&Canvas, &Terrain, i32, i32) -> bool,
) -> Option<(i32, i32)> {
    let map_width = terrain.surface.len() as i32;
    for _ in 0..attempts {
        let x = rng.range_i32(SITE_MARGIN, map_width - width - SITE_MARGIN);
        if terrain.is_occupied(x - SITE_GAP, x + width + SITE_GAP)
            || (x - 1..=x + width).any(|column| decor::is_wet_column(canvas, terrain, column))
        {
            continue;
        }
        let (highest, lowest) = terrain.span_surface(x, x + width - 1);
        if highest >= terrain.ceiling
            && lowest - highest <= max_slope
            && accepts(canvas, terrain, x, highest)
        {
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
    let Some((left, base)) = find_site(
        canvas,
        terrain,
        rng,
        width,
        (TOWER_SLOPE, SITE_ATTEMPTS),
        any_site,
    ) else {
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

fn extension(terrain: &Terrain, base: i32, edge: i32, outward: i32) -> Option<Vec<i32>> {
    let mut lift = STEP_HEIGHT;
    let mut column = edge;
    let mut added = Vec::new();
    while terrain.surface_at(column + outward) - (base - lift) > MAX_STEP_UP {
        if added.len() as i32 >= EXTENSION_STEPS * STEP_WIDTH {
            return None;
        }
        lift -= STEP_HEIGHT;
        column += outward * STEP_WIDTH;
        added.extend((0..STEP_WIDTH).map(|_| lift));
    }
    Some(added)
}

fn extend_ramps(
    canvas: &Canvas,
    terrain: &Terrain,
    profile: &[i32],
    left: i32,
    base: i32,
) -> Option<(i32, Vec<i32>)> {
    let right = left + profile.len() as i32 - 1;
    let ramp_end = |lift: Option<&i32>| lift == Some(&STEP_HEIGHT);
    let mut before = if ramp_end(profile.first()) {
        extension(terrain, base, left, -1)?
    } else {
        Vec::new()
    };
    let after = if ramp_end(profile.last()) {
        extension(terrain, base, right, 1)?
    } else {
        Vec::new()
    };
    let start = left - before.len() as i32;
    let end = right + after.len() as i32;
    let map_width = terrain.surface.len() as i32;
    if (start < left || end > right)
        && (start < SITE_MARGIN
            || end >= map_width - SITE_MARGIN
            || terrain.is_occupied(start - SITE_GAP, end + 1 + SITE_GAP)
            || (start - 1..=end + 1).any(|column| decor::is_wet_column(canvas, terrain, column)))
    {
        return None;
    }
    before.reverse();
    before.extend_from_slice(profile);
    before.extend(after);
    Some((start, before))
}

fn stairs(canvas: &mut Canvas, terrain: &mut Terrain, rng: &mut Rng) -> bool {
    let steps = rng.range_i32(STEP_COUNT.0, STEP_COUNT.1);
    let landing = rng.range_i32(LANDING_WIDTH.0, LANDING_WIDTH.1);
    let mirrored = rng.chance(1, 2);
    let single = rng.chance(SINGLE_FLIGHT_ODDS.0, SINGLE_FLIGHT_ODDS.1);
    for both_ramps in [!single, single] {
        let mut profile = stair_profile(steps, landing, both_ramps);
        if mirrored {
            profile.reverse();
        }
        let extendable = |canvas: &Canvas, terrain: &Terrain, left: i32, base: i32| {
            extend_ramps(canvas, terrain, &profile, left, base).is_some()
        };
        let width = profile.len() as i32;
        let Some((left, base)) = find_site(
            canvas,
            terrain,
            rng,
            width,
            (STAIRS_SLOPE, STAIRS_ATTEMPTS),
            extendable,
        ) else {
            continue;
        };
        let Some((start, lifts)) = extend_ramps(canvas, terrain, &profile, left, base) else {
            continue;
        };
        let total = lifts.len() as i32;
        for (x, lift) in (start..).zip(lifts) {
            raise(canvas, terrain, x, base - lift, Material::Rock);
            canvas.set(x, base - lift, Material::Wood);
        }
        reserve(terrain, start, total);
        let (_, lowest) = terrain.span_surface(start, start + total - 1);
        terrain.stairways.push(Site {
            kind: SiteKind::Stairs,
            left: start,
            top: base - steps * STEP_HEIGHT,
            right: start + total - 1,
            bottom: lowest,
        });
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
    let Some((left, base)) = find_site(
        canvas,
        terrain,
        rng,
        width,
        (WELL_SLOPE, SITE_ATTEMPTS),
        sealed,
    ) else {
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

fn platform(canvas: &mut Canvas, terrain: &mut Terrain, rng: &mut Rng) -> bool {
    let width = rng.range_i32(PLATFORM_WIDTH.0, PLATFORM_WIDTH.1);
    let lift = rng.range_i32(PLATFORM_LIFT.0, PLATFORM_LIFT.1);
    let Some((left, base)) = find_site(
        canvas,
        terrain,
        rng,
        width,
        (PLATFORM_SLOPE, SITE_ATTEMPTS),
        any_site,
    ) else {
        return false;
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
    true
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
    use crate::mapgen::caves::is_solid;
    use crate::tuning::{UNIT_HEIGHT, UNIT_WIDTH};

    const WIDTH: i32 = 90;
    const HEIGHT: i32 = 70;
    const GROUND: i32 = 40;
    const SEEDS: u64 = 30;
    const HEADROOM: i32 = 3;
    const SLOPE_TOP: i32 = 30;
    const SLOPE_RUN: i32 = 3;

    type Builder = fn(&mut Canvas, &mut Terrain, &mut Rng) -> bool;

    const BUILDERS: [(&str, Builder); 3] = [("tower", tower), ("stairs", stairs), ("well", well)];

    fn flat() -> (Canvas, Terrain) {
        let mut canvas = Canvas::new(WIDTH, HEIGHT);
        for x in 0..WIDTH {
            for y in GROUND..HEIGHT {
                canvas.set(x, y, Material::Dirt);
            }
        }
        let terrain = Terrain::bare(
            Biome::Temperate,
            vec![GROUND; WIDTH as usize],
            (0, WIDTH - 1),
        );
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
        (x - UNIT_WIDTH / 2..=x + UNIT_WIDTH / 2).all(|column| {
            (y - UNIT_HEIGHT + 1..=y).all(|row| canvas.get(column, row) == Material::Empty)
        }) && (head - HEADROOM + 1..=head)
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

    fn sloped() -> (Canvas, Terrain) {
        let (_, mut terrain) = flat();
        let mut canvas = Canvas::new(WIDTH, HEIGHT);
        for x in 0..WIDTH {
            terrain.surface[x as usize] = SLOPE_TOP + x / SLOPE_RUN;
            for y in terrain.surface_at(x)..HEIGHT {
                canvas.set(x, y, Material::Dirt);
            }
        }
        (canvas, terrain)
    }

    fn ground_top(canvas: &Canvas, x: i32) -> i32 {
        (0..HEIGHT)
            .find(|&y| canvas.get(x, y) != Material::Empty)
            .expect("ground")
    }

    #[test]
    fn stairs_on_a_slope_can_be_climbed_from_the_ground() {
        let mut placed = 0;
        for seed in 1..=SEEDS {
            let (mut canvas, mut terrain) = sloped();
            if !stairs(&mut canvas, &mut terrain, &mut Rng::new(seed)) {
                continue;
            }
            placed += 1;
            let (from, to) = terrain.occupied[0];
            let (first, last) = (from + SITE_GAP, to - SITE_GAP - 1);
            let tops: Vec<i32> = (first - 1..=last + 1)
                .map(|x| ground_top(&canvas, x))
                .collect();
            let landing = *tops.iter().min().expect("landing");
            let summit = tops.iter().position(|&y| y == landing).expect("summit");
            let far = tops.iter().rposition(|&y| y == landing).expect("summit");
            let mut ramps = 0;
            if summit > 1 {
                ramps += 1;
                for pair in tops[..=summit].windows(2) {
                    assert!(pair[0] - pair[1] <= MAX_STEP_UP, "{seed} {tops:?}");
                }
            }
            if far + 2 < tops.len() {
                ramps += 1;
                for pair in tops[far..].windows(2) {
                    assert!(pair[1] - pair[0] <= MAX_STEP_UP, "{seed} {tops:?}");
                }
            }
            assert!(ramps > 0, "{seed} {tops:?}");
        }
        assert!(placed > 0);
    }

    #[test]
    fn stairs_have_wide_wooden_treads_and_mostly_one_flight() {
        let mut single = 0;
        for seed in 1..=SEEDS {
            let (canvas, terrain) = built(stairs, seed);
            let (from, to) = terrain.occupied[0];
            let (first, last) = (from + SITE_GAP, to - SITE_GAP - 1);
            let tops: Vec<i32> = (first..=last).map(|x| ground_top(&canvas, x)).collect();
            for (x, &top) in (first..).zip(&tops) {
                assert_eq!(canvas.get(x, top), Material::Wood, "{seed} {x}");
            }
            for tread in tops.chunk_by(|a, b| a == b) {
                assert!(tread.len() as i32 >= STEP_WIDTH, "{seed} {tops:?}");
            }
            let walls = [tops[0], tops[tops.len() - 1]]
                .iter()
                .filter(|&&top| GROUND - top > MAX_STEP_UP)
                .count();
            single += u64::from(walls == 1);
        }
        assert!(single * 2 > SEEDS && single < SEEDS, "{single}");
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
