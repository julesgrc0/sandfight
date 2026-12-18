use super::{Canvas, Terrain};
use crate::scene::{BuildingInterior, BuildingKind};
use sf_core::{IRect, Rng, hash32};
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
const KIND_ROLLS: i32 = 4;
const WINDOW_ROWS: (i32, i32) = (6, 9);

struct Cabin {
    kind: BuildingKind,
    width: (i32, i32),
    height: (i32, i32),
    slope: i32,
    wall: i32,
    door: i32,
    max_roof_rows: i32,
    wall_material: Material,
    roof_material: Material,
}

const HOUSE: Cabin = Cabin {
    kind: BuildingKind::House,
    width: (16, 22),
    height: (12, 14),
    slope: 4,
    wall: 2,
    door: 11,
    max_roof_rows: 4,
    wall_material: Material::Wood,
    roof_material: Material::Rock,
};

const HUT: Cabin = Cabin {
    kind: BuildingKind::Hut,
    width: (10, 13),
    height: (11, 12),
    slope: 4,
    wall: 1,
    door: 10,
    max_roof_rows: 3,
    wall_material: Material::Wood,
    roof_material: Material::Leaves,
};

enum Kind {
    Bunker,
    Platform,
    Bridge,
    House,
    Hut,
}

pub(crate) fn build(canvas: &mut Canvas, terrain: &mut Terrain, rng: &mut Rng, count: i32) {
    let mut bridged = 0;
    for index in 0..count {
        if index == 0 {
            let (first, second) = if rng.chance(1, 2) {
                (&HOUSE, &HUT)
            } else {
                (&HUT, &HOUSE)
            };
            if !cabin(canvas, terrain, rng, first) {
                cabin(canvas, terrain, rng, second);
            }
            continue;
        }
        let kind = match rng.range_i32(0, KIND_ROLLS) {
            0 => Kind::Bunker,
            1 => Kind::Platform,
            2 if bridged < terrain.lakes.len() => Kind::Bridge,
            3 => Kind::House,
            4 => Kind::Hut,
            _ => Kind::Bunker,
        };
        match kind {
            Kind::Bunker => bunker(canvas, terrain, rng),
            Kind::Platform => platform(canvas, terrain, rng),
            Kind::House => {
                cabin(canvas, terrain, rng, &HOUSE);
            }
            Kind::Hut => {
                cabin(canvas, terrain, rng, &HUT);
            }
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
    record_interior(
        canvas,
        terrain,
        BuildingKind::Bunker,
        IRect::new(left + WALL, top + WALL, left + width - WALL - 1, base - 1),
        IRect::new(left, top, left + width - 1, base),
        0,
    );
    terrain
        .occupied
        .push((left - SITE_GAP, left + width + SITE_GAP));
}

fn record_interior(
    canvas: &Canvas,
    terrain: &mut Terrain,
    kind: BuildingKind,
    rect: IRect,
    outer: IRect,
    roof_rows: i32,
) {
    let mut back = Vec::with_capacity((rect.width() * rect.height()) as usize);
    for y in rect.min_y..=rect.max_y {
        for x in rect.min_x..=rect.max_x {
            back.push(canvas.get(x, y) == Material::Empty);
        }
    }
    terrain
        .interiors
        .push(BuildingInterior::new(kind, rect, outer, roof_rows, back));
}

fn cabin(canvas: &mut Canvas, terrain: &mut Terrain, rng: &mut Rng, spec: &Cabin) -> bool {
    let width = rng.range_i32(spec.width.0, spec.width.1);
    let height = rng.range_i32(spec.height.0, spec.height.1);
    let door_on_left = rng.chance(1, 2);
    let Some((left, base)) = find_site(terrain, rng, width, spec.slope) else {
        return false;
    };
    let ceiling = base - height - spec.wall;
    for dx in 0..width {
        let x = left + dx;
        let side = dx < spec.wall || dx >= width - spec.wall;
        let door_side = if door_on_left {
            dx < spec.wall
        } else {
            dx >= width - spec.wall
        };
        for y in ceiling..base {
            let beam = y < ceiling + spec.wall;
            let door = door_side && y >= base - spec.door;
            let window =
                side && !door_side && (base - WINDOW_ROWS.1..base - WINDOW_ROWS.0).contains(&y);
            let solid = (side || beam) && !door && !window;
            canvas.set(
                x,
                y,
                if solid {
                    spec.wall_material
                } else {
                    Material::Empty
                },
            );
        }
        for y in base..terrain.surface_at(x) {
            canvas.set(x, y, Material::Rock);
        }
    }
    let rows = ((width + 2) / 4).min(spec.max_roof_rows);
    for row in 0..rows {
        for x in left - 1 + 2 * row..=left + width - 2 * row {
            canvas.set(x, ceiling - 1 - row, spec.roof_material);
        }
    }
    record_interior(
        canvas,
        terrain,
        spec.kind,
        IRect::new(
            left + spec.wall,
            ceiling + spec.wall,
            left + width - spec.wall - 1,
            base - 1,
        ),
        IRect::new(left - 1, ceiling - rows, left + width, base),
        rows,
    );
    terrain
        .occupied
        .push((left - SITE_GAP, left + width + SITE_GAP));
    true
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mapgen::Biome;
    use crate::tuning::UNIT_HEIGHT;

    const WIDTH: i32 = 90;
    const HEIGHT: i32 = 60;
    const GROUND: i32 = 40;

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
            interiors: Vec::new(),
        };
        (canvas, terrain)
    }

    #[test]
    fn houses_have_an_interior_and_a_door() {
        for spec in [&HOUSE, &HUT] {
            for seed in 1..=20 {
                let (mut canvas, mut terrain) = flat();
                cabin(&mut canvas, &mut terrain, &mut Rng::new(seed), spec);
                let interior = &terrain.interiors[0];
                assert_eq!(interior.kind, spec.kind);
                assert!(interior.rect.height() > UNIT_HEIGHT);
                assert_eq!(
                    interior.back_wall_cells() as i32,
                    interior.rect.width() * interior.rect.height()
                );
                let door_cells = |column: i32| {
                    (GROUND - spec.door..GROUND).all(|y| canvas.get(column, y) == Material::Empty)
                };
                let outer = interior.outer;
                assert!(door_cells(outer.min_x + 1) || door_cells(outer.max_x - 1));
                assert_eq!(canvas.get(interior.rect.min_x, GROUND), Material::Dirt);
            }
        }
    }
}
