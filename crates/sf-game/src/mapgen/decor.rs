use super::{Biome, Canvas, Terrain};
use sf_core::{Rng, hash32};
use sf_sim::Material;

const TUFT_GAP: (u32, u32) = (3, 9);
const TUFT_GAP_FROZEN: (u32, u32) = (20, 45);
const TUFT_WIDTH_SPREAD: u32 = 3;
const TUFT_HEIGHT_SPREAD: u32 = 2;
const TUFT_HEIGHT_FROZEN: i32 = 2;
const BLADE_SALT: u32 = 0x6B;
const CROWN_SALT: u32 = 0xC7;
const EDGE_MARGIN: i32 = 8;
const TRUNK_WIDTH: (i32, i32) = (2, 3);
const TRUNK_HEIGHT: (i32, i32) = (8, 14);
const CROWN_RADIUS: (i32, i32) = (4, 7);
const PALM_RADIUS: (i32, i32) = (3, 4);
const SITE_SLOPE: i32 = 3;
const CROWN_REACH: i32 = 8;

fn tree_spacing(biome: Biome) -> (i32, i32) {
    match biome {
        Biome::Temperate => (14, 28),
        Biome::Frozen => (24, 48),
        Biome::Desert => (70, 140),
    }
}

fn tree_ground(biome: Biome) -> Material {
    match biome {
        Biome::Temperate => Material::Grass,
        Biome::Frozen => Material::Ice,
        Biome::Desert => Material::Sand,
    }
}

pub(crate) fn tall_grass(canvas: &mut Canvas, terrain: &Terrain, seed: u32) {
    let (gap, ground) = match terrain.biome {
        Biome::Temperate => (TUFT_GAP, Material::Grass),
        Biome::Frozen => (TUFT_GAP_FROZEN, Material::Ice),
        Biome::Desert => return,
    };
    let mut x = 0;
    while x < canvas.width() {
        let hash = hash32(seed, x as u32, BLADE_SALT);
        let width = 2 + (hash % TUFT_WIDTH_SPREAD) as i32;
        let peak = match terrain.biome {
            Biome::Frozen => TUFT_HEIGHT_FROZEN,
            _ => 2 + (hash / TUFT_WIDTH_SPREAD % TUFT_HEIGHT_SPREAD) as i32,
        };
        for offset in 0..width {
            let column = x + offset;
            let surface = terrain.surface_at(column);
            if terrain.is_occupied(column, column) || canvas.get(column, surface) != ground {
                continue;
            }
            let edge = offset == 0 || offset == width - 1;
            let blades = if edge { peak - 1 } else { peak };
            for lift in 1..=blades {
                canvas.set_if_empty(column, surface - lift, Material::Grass);
            }
        }
        let span = gap.1 - gap.0 + 1;
        x += width + (gap.0 + hash / 64 % span) as i32;
    }
}

pub(crate) fn trees(canvas: &mut Canvas, terrain: &mut Terrain, rng: &mut Rng) {
    let (gap_min, gap_max) = tree_spacing(terrain.biome);
    let ground = tree_ground(terrain.biome);
    let width = canvas.width();
    let mut x = rng.range_i32(EDGE_MARGIN, EDGE_MARGIN + gap_max / 2);
    while x < width - EDGE_MARGIN - TRUNK_WIDTH.1 {
        let trunk = rng.range_i32(TRUNK_WIDTH.0, TRUNK_WIDTH.1);
        let height = rng.range_i32(TRUNK_HEIGHT.0, TRUNK_HEIGHT.1);
        let radius = match terrain.biome {
            Biome::Desert => rng.range_i32(PALM_RADIUS.0, PALM_RADIUS.1),
            _ => rng.range_i32(CROWN_RADIUS.0, CROWN_RADIUS.1),
        };
        if tree_site_fits(canvas, terrain, x, trunk, ground) {
            plant(canvas, terrain, x, trunk, height, radius);
        }
        x += rng.range_i32(gap_min, gap_max);
    }
}

fn tree_site_fits(
    canvas: &Canvas,
    terrain: &Terrain,
    x: i32,
    trunk: i32,
    ground: Material,
) -> bool {
    if terrain.is_occupied(x - CROWN_REACH, x + trunk + CROWN_REACH) {
        return false;
    }
    let (highest, lowest) = terrain.span_surface(x - 1, x + trunk);
    lowest - highest <= SITE_SLOPE
        && (x..x + trunk).all(|column| canvas.get(column, terrain.surface_at(column)) == ground)
}

fn plant(canvas: &mut Canvas, terrain: &mut Terrain, x: i32, trunk: i32, height: i32, radius: i32) {
    let (base, _) = terrain.span_surface(x, x + trunk - 1);
    let top = base - height;
    let centre_x2 = 2 * x + trunk - 1;
    let (reach_x, reach_y) = (radius + 1, radius);
    let limit = 4 * reach_x * reach_x * reach_y * reach_y;
    for dy in -reach_y..=reach_y {
        for column in x - reach_x..=x + trunk + reach_x {
            let dx2 = 2 * column - centre_x2;
            let y = top + 1 + dy;
            let roughness = (hash32(column as u32, y as u32, CROWN_SALT)
                % (4 * reach_x * reach_y) as u32) as i32
                - 2 * reach_x * reach_y;
            let distance = dx2 * dx2 * reach_y * reach_y + 4 * dy * dy * reach_x * reach_x;
            if distance <= limit + roughness * reach_x * reach_y {
                canvas.set_if_empty(column, y, Material::Leaves);
            }
        }
    }
    for column in x..x + trunk {
        for y in top..terrain.surface_at(column) {
            canvas.set(column, y, Material::Wood);
        }
    }
    terrain
        .occupied
        .push((x - radius - 2, x + trunk + radius + 2));
}
