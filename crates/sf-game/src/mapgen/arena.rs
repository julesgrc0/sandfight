use super::{
    Biome, Canvas, SEED_SEA, SEED_SKIN, SEED_SOIL, Terrain, fold_seed, into_world, island, relief,
    stage_seed,
};
use crate::settings::GameSettings;
use sf_core::IRect;
use sf_sim::{Material, World};

const ARENA_SEED: u64 = 7;
const REST_TICKS: u32 = 600;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub area: IRect,
    pub material: Material,
}

impl Block {
    pub const fn new(area: IRect, material: Material) -> Block {
        Block { area, material }
    }
}

fn height_at(points: &[(i32, i32)], x: i32) -> i32 {
    let after = points.iter().position(|&(at, _)| at > x);
    match after {
        Some(0) => points[0].1,
        Some(next) => {
            let (left, from) = points[next - 1];
            let (right, to) = points[next];
            from + (to - from) * (x - left) / (right - left)
        }
        None => points.last().map_or(0, |&(_, y)| y),
    }
}

pub fn build(settings: &GameSettings, points: &[(i32, i32)], blocks: &[Block]) -> World {
    let (width, height) = settings.map_size.dimensions();
    let margin = settings.sea_margin();
    let folded = fold_seed(ARENA_SEED);
    let sea = stage_seed(folded, SEED_SEA);
    let surface = (0..width).map(|x| height_at(points, x + margin)).collect();
    let mut terrain = Terrain::bare(
        Biome::Temperate,
        surface,
        island::inland_span(width, sea, island::Shore::Wide),
    );
    island::shape(&mut terrain, sea, height, island::Shore::Wide);
    let mut canvas = Canvas::new(width, height);
    relief::lay_layers(
        &mut canvas,
        &terrain,
        stage_seed(folded, SEED_SOIL),
        stage_seed(folded, SEED_SKIN),
    );
    island::lay_beach(&mut canvas, &terrain);
    island::fill_sea(&mut canvas, &terrain);
    let mut world = into_world(&canvas.with_sea(margin, &terrain, sea), ARENA_SEED);
    for block in blocks {
        for y in block.area.min_y..=block.area.max_y {
            for x in block.area.min_x..=block.area.max_x {
                world.place(x, y, block.material);
            }
        }
    }
    world.wake_all();
    for _ in 0..REST_TICKS {
        if world.is_settled() {
            break;
        }
        world.step();
    }
    world
}

#[cfg(test)]
mod tests {
    use super::{Block, build, height_at};
    use crate::settings::{GameSettings, MapSize, TerrainMode};
    use sf_core::IRect;
    use sf_sim::Material;

    const FLAT: &[(i32, i32)] = &[(0, 130)];

    fn settings() -> GameSettings {
        GameSettings {
            map_size: MapSize::Small,
            terrain: TerrainMode::Generated,
            ..GameSettings::default()
        }
    }

    #[test]
    fn heights_run_straight_between_the_points() {
        let points = [(10, 100), (20, 50), (30, 50)];
        let heights = [0, 10, 15, 20, 25, 30, 90].map(|x| height_at(&points, x));
        assert_eq!(heights, [100, 100, 75, 50, 50, 50, 50]);
    }

    #[test]
    fn the_ground_follows_the_relief() {
        let world = build(&settings(), &[(300, 130), (340, 90)], &[]);
        assert_eq!(world.material(280, 129), Material::Empty);
        assert!(world.is_blocking(280, 130));
        assert_eq!(world.material(400, 89), Material::Empty);
        assert!(world.is_blocking(400, 90));
        assert!(world.is_settled());
    }

    #[test]
    fn blocks_replace_what_they_cover() {
        let room = IRect::new(300, 140, 320, 150);
        let slab = IRect::new(305, 145, 310, 146);
        let blocks = [
            Block::new(room, Material::Empty),
            Block::new(slab, Material::Rock),
        ];
        let world = build(&settings(), FLAT, &blocks);
        let empty = world.count_in_rect(room, |material| material == Material::Empty);
        assert_eq!(empty, 21 * 11 - 6 * 2);
        assert_eq!(world.count_in_rect(slab, |m| m == Material::Rock), 12);
    }

    #[test]
    fn an_arena_is_always_the_same() {
        let blocks = [Block::new(IRect::new(330, 132, 374, 138), Material::Lava)];
        let first = build(&settings(), FLAT, &blocks);
        let second = build(&settings(), FLAT, &blocks);
        assert_eq!(first.checksum(), second.checksum());
    }
}
