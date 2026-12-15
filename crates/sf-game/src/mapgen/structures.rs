use super::{Canvas, Terrain};
use sf_core::{Rng, hash32};
use sf_sim::Material;

const SITE_ATTEMPTS: u32 = 12;
const SITE_MARGIN: i32 = 10;
const SITE_GAP: i32 = 4;
const BUNKER_WIDTH: (i32, i32) = (18, 28);
const BUNKER_HEIGHT: (i32, i32) = (13, 17);
const BUNKER_SLOPE: i32 = 6;
const WALL: i32 = 2;
const DOOR_HEIGHT: i32 = 10;
const ROOF_GAP: i32 = 5;
const RUIN_DENOMINATOR: u32 = 8;
const RUIN_SALT: u32 = 0xB1;
const PLATFORM_WIDTH: (i32, i32) = (12, 20);
const PLATFORM_SLOPE: i32 = 6;
const PLATFORM_LIFT: (i32, i32) = (12, 18);
const PLANK_ROWS: i32 = 2;
const POST_WIDTH: i32 = 2;
const BRIDGE_OVERHANG: i32 = 4;
const PILLAR_SPACING: i32 = 10;
const KIND_ROLLS: i32 = 2;

enum Kind {
    Bunker,
    Platform,
    Bridge,
}

pub(crate) fn build(canvas: &mut Canvas, terrain: &mut Terrain, rng: &mut Rng, count: i32) {
    let mut bridged = 0;
    for _ in 0..count {
        let kind = match rng.range_i32(0, KIND_ROLLS) {
            0 => Kind::Bunker,
            1 => Kind::Platform,
            _ if bridged < terrain.lakes.len() => Kind::Bridge,
            _ => Kind::Bunker,
        };
        match kind {
            Kind::Bunker => bunker(canvas, terrain, rng),
            Kind::Platform => platform(canvas, terrain, rng),
            Kind::Bridge => {
                bridge(canvas, terrain, bridged);
                bridged += 1;
            }
        }
    }
}

fn find_site(terrain: &Terrain, rng: &mut Rng, width: i32, max_slope: i32) -> Option<(i32, i32)> {
    let map_width = terrain.surface.len() as i32;
    for _ in 0..SITE_ATTEMPTS {
        let x = rng.range_i32(SITE_MARGIN, map_width - width - SITE_MARGIN);
        if terrain.is_occupied(x - SITE_GAP, x + width + SITE_GAP) {
            continue;
        }
        let (highest, lowest) = terrain.span_surface(x, x + width - 1);
        if lowest - highest <= max_slope {
            return Some((x, highest));
        }
    }
    None
}

fn bunker(canvas: &mut Canvas, terrain: &mut Terrain, rng: &mut Rng) {
    let width = rng.range_i32(BUNKER_WIDTH.0, BUNKER_WIDTH.1);
    let height = rng.range_i32(BUNKER_HEIGHT.0, BUNKER_HEIGHT.1);
    let door_on_left = rng.chance(1, 2);
    let gap_start = rng.range_i32(WALL, width - WALL - ROOF_GAP);
    let broken_roof = rng.chance(1, 2);
    let Some((left, base)) = find_site(terrain, rng, width, BUNKER_SLOPE) else {
        return;
    };
    let top = base - height;
    for dx in 0..width {
        let x = left + dx;
        let side_wall = dx < WALL || dx >= width - WALL;
        let door_side = if door_on_left {
            dx < WALL
        } else {
            dx >= width - WALL
        };
        for y in top..base {
            let roof = y < top + WALL;
            let gap = roof && broken_roof && (gap_start..gap_start + ROOF_GAP).contains(&dx);
            let door = door_side && y >= base - DOOR_HEIGHT;
            let crumbled =
                roof && hash32(x as u32, y as u32, RUIN_SALT).is_multiple_of(RUIN_DENOMINATOR);
            let solid = (side_wall || roof) && !door && !gap && !crumbled;
            canvas.set(
                x,
                y,
                if solid {
                    Material::Rock
                } else {
                    Material::Empty
                },
            );
        }
        for y in base..terrain.surface_at(x) {
            canvas.set(x, y, Material::Rock);
        }
    }
    terrain
        .occupied
        .push((left - SITE_GAP, left + width + SITE_GAP));
}

fn platform(canvas: &mut Canvas, terrain: &mut Terrain, rng: &mut Rng) {
    let width = rng.range_i32(PLATFORM_WIDTH.0, PLATFORM_WIDTH.1);
    let lift = rng.range_i32(PLATFORM_LIFT.0, PLATFORM_LIFT.1);
    let Some((left, base)) = find_site(terrain, rng, width, PLATFORM_SLOPE) else {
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
