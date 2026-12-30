use crate::season::Season;
use sf_core::{IRect, hash32};
use sf_sim::{Material, MaterialKind, World};

const EDGE_MARGIN: i32 = 6;
const GAP_MIN: u32 = 6;
const GAP_MAX: u32 = 14;
const REED_GAP: i32 = 3;
const REED_REACH: i32 = 3;
const DECOR_SALT: u32 = 0xDEC0;
const KIND_SALT: u32 = 0xDEC1;
const REED_SALT: u32 = 0xDEC2;
const VARIANT_SALT: u32 = 0xDEC3;
const SPRITE_CLEARANCE: i32 = 2;
const REED_CLEARANCE: i32 = 1;
const CLEARANCE_HEIGHT: i32 = 3;
const ICE_PROBE_DEPTH: i32 = 4;
const SCAN_SALT: u32 = 0xDEC4;
const CAVE_DECOR_SALT: u32 = 0xDEC5;
const CAVE_KIND_SALT: u32 = 0xDEC6;
const CAVE_GAP_MIN: u32 = 26;
const CAVE_GAP_MAX: u32 = 58;
const CAVE_HEADROOM: i32 = 4;
const CAVE_COVER: i32 = 8;
const CAVE_SPACING: i32 = 10;
const CAVE_LINE_REACH: i32 = 12;
const SUPPORT_SALT: u32 = 0xDEC7;
const FURNISH_SALT: u32 = 0xDEC8;
const SUPPORT_GAP: (i32, u32) = (16, 5);
const SUPPORT_INSET: i32 = 2;
const TILT_REACH: i32 = 3;
const TILT_MAX: f64 = 45.0;
const TILT_ROWS: [i32; 5] = [0, -1, 1, -2, 2];
const FLOWER_VARIANTS: u8 = 4;
const BUSH_VARIANTS: u8 = 2;
const TWO_VARIANTS: u8 = 2;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DecorKind {
    Flower,
    Bush,
    Pebble,
    Mushroom,
    Reed,
    Cactus,
    DryGrass,
    Crystal,
    Bones,
    CaveMushroom,
    Stalagmite,
    MineSupport,
    Lantern,
    MineCart,
    Rails,
    Skull,
    Ribs,
    Pickaxe,
    Shovel,
    Barrel,
    BrokenCrate,
    Urn,
    Helmet,
    Campfire,
    Fossil,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DecorForm {
    Flower,
    Bush,
    Pebble,
    Mushroom,
    Reed,
    Cactus,
    DryGrass,
    LeafPile,
    Crystal,
    Bones,
    CaveMushroom,
    Stalagmite,
    MineSupport,
    Lantern,
    MineCart,
    Rails,
    Skull,
    Ribs,
    Pickaxe,
    Shovel,
    Barrel,
    BrokenCrate,
    Urn,
    Helmet,
    Campfire,
    Fossil,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DecorLook {
    pub form: DecorForm,
    pub frame: u8,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DecorSprite {
    pub x: i32,
    pub y: i32,
    pub kind: DecorKind,
    pub variant: u8,
    pub tilt: i8,
}

pub fn decor_look(sprite: &DecorSprite, season: Option<Season>) -> Option<DecorLook> {
    let variant = sprite.variant;
    let look = |form, frame| Some(DecorLook { form, frame });
    match sprite.kind {
        DecorKind::Flower => match season {
            None | Some(Season::Printemps) | Some(Season::Ete) => {
                look(DecorForm::Flower, variant % FLOWER_VARIANTS)
            }
            Some(Season::Automne) => look(DecorForm::LeafPile, variant % TWO_VARIANTS),
            Some(Season::Hiver) => None,
        },
        DecorKind::Bush => {
            let frame = match season {
                None | Some(Season::Ete) => 0,
                Some(Season::Printemps) => 1 - variant % BUSH_VARIANTS,
                Some(Season::Automne) => 2,
                Some(Season::Hiver) => 3,
            };
            look(DecorForm::Bush, frame)
        }
        DecorKind::Mushroom => match season {
            Some(Season::Hiver) => None,
            _ => look(DecorForm::Mushroom, variant % TWO_VARIANTS),
        },
        DecorKind::Pebble => look(DecorForm::Pebble, variant % TWO_VARIANTS),
        DecorKind::Reed => look(DecorForm::Reed, variant % TWO_VARIANTS),
        DecorKind::Cactus => look(DecorForm::Cactus, variant % TWO_VARIANTS),
        DecorKind::DryGrass => look(DecorForm::DryGrass, variant % TWO_VARIANTS),
        DecorKind::Crystal => look(DecorForm::Crystal, variant % TWO_VARIANTS),
        DecorKind::Bones => look(DecorForm::Bones, variant % TWO_VARIANTS),
        DecorKind::CaveMushroom => look(DecorForm::CaveMushroom, variant % TWO_VARIANTS),
        DecorKind::Stalagmite => look(DecorForm::Stalagmite, variant % TWO_VARIANTS),
        DecorKind::MineSupport => look(DecorForm::MineSupport, 0),
        DecorKind::Lantern => look(DecorForm::Lantern, variant % TWO_VARIANTS),
        DecorKind::MineCart => look(DecorForm::MineCart, 0),
        DecorKind::Rails => look(DecorForm::Rails, 0),
        DecorKind::Skull => look(DecorForm::Skull, variant % TWO_VARIANTS),
        DecorKind::Ribs => look(DecorForm::Ribs, 0),
        DecorKind::Pickaxe => look(DecorForm::Pickaxe, variant % TWO_VARIANTS),
        DecorKind::Shovel => look(DecorForm::Shovel, 0),
        DecorKind::Barrel => look(DecorForm::Barrel, variant % TWO_VARIANTS),
        DecorKind::BrokenCrate => look(DecorForm::BrokenCrate, 0),
        DecorKind::Urn => look(DecorForm::Urn, variant % TWO_VARIANTS),
        DecorKind::Helmet => look(DecorForm::Helmet, 0),
        DecorKind::Campfire => look(DecorForm::Campfire, 0),
        DecorKind::Fossil => look(DecorForm::Fossil, 0),
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum BridgeMaterial {
    Stone,
    Timber,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct BridgePart {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub material: BridgeMaterial,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MapScene {
    decor: Vec<DecorSprite>,
    alive: Vec<bool>,
    bridge: Vec<BridgePart>,
}

fn solid(material: Material) -> bool {
    matches!(material.kind(), MaterialKind::Static | MaterialKind::Powder)
}

fn passable(material: Material) -> bool {
    matches!(
        material.kind(),
        MaterialKind::Empty | MaterialKind::Gas | MaterialKind::Fire
    )
}

fn top_cell(world: &World, x: i32) -> Option<(i32, Material)> {
    (0..world.height())
        .map(|y| (y, world.material(x, y)))
        .find(|&(_, material)| !passable(material))
}

fn near_water(world: &World, x: i32, y: i32) -> bool {
    (x - REED_REACH..=x + REED_REACH).any(|column| world.material(column, y) == Material::Water)
}

fn liquid(world: &World, x: i32, y: i32) -> bool {
    world.material(x, y).kind() == MaterialKind::Liquid
}

fn clear_of_liquid(world: &World, x: i32, y: i32, reach: i32) -> bool {
    !(x - reach..=x + reach)
        .any(|column| (y - CLEARANCE_HEIGHT..y).any(|row| liquid(world, column, row)))
}

fn over_frozen_water(world: &World, x: i32, y: i32) -> bool {
    matches!(world.material(x, y), Material::Ice | Material::Snow)
        && (y + 1..=y + ICE_PROBE_DEPTH).any(|row| liquid(world, x, row))
}

fn ground_kind(material: Material, roll: u32) -> Option<DecorKind> {
    let percent = roll % 100;
    match material {
        Material::Grass => Some(match percent {
            0..45 => DecorKind::Flower,
            45..70 => DecorKind::Bush,
            70..82 => DecorKind::Mushroom,
            _ => DecorKind::Pebble,
        }),
        Material::Sand => Some(match percent {
            0..50 => DecorKind::DryGrass,
            50..80 => DecorKind::Pebble,
            _ => DecorKind::Cactus,
        }),
        Material::Ice | Material::Snow => Some(if percent < 45 {
            DecorKind::Bush
        } else {
            DecorKind::Pebble
        }),
        _ => None,
    }
}

fn cave_kind(material: Material, roll: u32) -> Option<DecorKind> {
    let percent = roll % 100;
    match material {
        Material::Rock | Material::Obsidian => match percent {
            0..18 => Some(DecorKind::Crystal),
            18..34 => Some(DecorKind::Stalagmite),
            34..44 => Some(DecorKind::Fossil),
            44..52 => Some(DecorKind::Skull),
            52..60 => Some(DecorKind::Pickaxe),
            60..66 => Some(DecorKind::Helmet),
            66..74 => Some(DecorKind::Barrel),
            74..80 => Some(DecorKind::Urn),
            80..86 => Some(DecorKind::Campfire),
            86..91 => Some(DecorKind::Shovel),
            _ => None,
        },
        Material::Dirt => match percent {
            0..18 => Some(DecorKind::CaveMushroom),
            18..29 => Some(DecorKind::Bones),
            29..38 => Some(DecorKind::Skull),
            38..46 => Some(DecorKind::Ribs),
            46..54 => Some(DecorKind::Pickaxe),
            54..60 => Some(DecorKind::Shovel),
            60..68 => Some(DecorKind::Barrel),
            68..76 => Some(DecorKind::BrokenCrate),
            76..83 => Some(DecorKind::Urn),
            83..88 => Some(DecorKind::Campfire),
            88..94 => Some(DecorKind::Stalagmite),
            _ => None,
        },
        _ => None,
    }
}

fn open_above(world: &World, x: i32, y: i32) -> bool {
    (y - CAVE_HEADROOM..y).all(|row| world.material(x, row) == Material::Empty)
}

fn crowded(sprites: &[DecorSprite], x: i32, y: i32) -> bool {
    sprites.iter().any(|sprite| {
        (sprite.x - x).abs() < CAVE_SPACING && (sprite.y - y).abs() <= CAVE_LINE_REACH
    })
}

fn scatter_underground(world: &World, seed: u32, sprites: &mut Vec<DecorSprite>) {
    let width = world.width();
    let mut x = EDGE_MARGIN + (hash32(seed, 0, CAVE_DECOR_SALT) % CAVE_GAP_MAX) as i32;
    while x < width - EDGE_MARGIN {
        if let Some((top, _)) = top_cell(world, x) {
            for y in top + CAVE_COVER + 1..world.height() {
                let ground = world.material(x, y);
                if ground.kind() != MaterialKind::Static
                    || !open_above(world, x, y)
                    || over_frozen_water(world, x, y)
                    || !clear_of_liquid(world, x, y, SPRITE_CLEARANCE)
                    || crowded(sprites, x, y)
                {
                    continue;
                }
                let roll = hash32(seed ^ CAVE_KIND_SALT, x as u32, y as u32);
                if let Some(kind) = cave_kind(ground, roll) {
                    sprites.push(DecorSprite {
                        x,
                        y,
                        kind,
                        variant: (hash32(seed ^ VARIANT_SALT, x as u32, y as u32) % 256) as u8,
                        tilt: 0,
                    });
                }
            }
        }
        let roll = hash32(seed, x as u32, CAVE_DECOR_SALT);
        x += (CAVE_GAP_MIN + roll % (CAVE_GAP_MAX - CAVE_GAP_MIN + 1)) as i32;
    }
}

fn is_timbered(world: &World, x: i32, y: i32) -> bool {
    world.material(x, y) == Material::Wood
        && open_above(world, x, y)
        && clear_of_liquid(world, x, y, SPRITE_CLEARANCE)
        && top_cell(world, x).is_some_and(|(top, _)| y > top + CAVE_COVER)
}

fn furnishing(roll: u32) -> Option<DecorKind> {
    match roll % 100 {
        0..20 => Some(DecorKind::Rails),
        20..30 => Some(DecorKind::Lantern),
        30..36 => Some(DecorKind::MineCart),
        36..42 => Some(DecorKind::Barrel),
        42..48 => Some(DecorKind::BrokenCrate),
        48..53 => Some(DecorKind::Pickaxe),
        53..56 => Some(DecorKind::Helmet),
        56..60 => Some(DecorKind::Shovel),
        _ => None,
    }
}

fn furnish(seed: u32, (left, right): (i32, i32), y: i32, sprites: &mut Vec<DecorSprite>) {
    let sprite = |x: i32, kind: DecorKind| DecorSprite {
        x,
        y,
        kind,
        variant: (hash32(seed ^ VARIANT_SALT, x as u32, y as u32) % 256) as u8,
        tilt: 0,
    };
    let mut x = left + SUPPORT_INSET;
    let mut previous = None;
    while x <= right - SUPPORT_INSET {
        sprites.push(sprite(x, DecorKind::MineSupport));
        if let Some(before) = previous {
            let middle = (before + x) / 2;
            let roll = hash32(seed ^ FURNISH_SALT, middle as u32, y as u32);
            if let Some(kind) = furnishing(roll) {
                sprites.push(sprite(middle, kind));
            }
        }
        previous = Some(x);
        let roll = hash32(seed ^ SUPPORT_SALT, x as u32, y as u32);
        x += SUPPORT_GAP.0 + (roll % SUPPORT_GAP.1) as i32;
    }
}

fn scatter_timbered(world: &World, seed: u32, sprites: &mut Vec<DecorSprite>) {
    let width = world.width();
    for y in 0..world.height() {
        let mut start = None;
        for x in EDGE_MARGIN..=width - EDGE_MARGIN {
            let timbered = x < width - EDGE_MARGIN && is_timbered(world, x, y);
            match (start, timbered) {
                (None, true) => start = Some(x),
                (Some(left), false) => {
                    furnish(seed, (left, x - 1), y, sprites);
                    start = None;
                }
                _ => {}
            }
        }
    }
}

fn is_floor(world: &World, x: i32, y: i32) -> bool {
    solid(world.material(x, y)) && !solid(world.material(x, y - 1))
}

fn floor_end(world: &World, (x, y): (i32, i32), step: i32) -> (i32, i32) {
    let mut end = (x, y);
    for _ in 0..TILT_REACH {
        let column = end.0 + step;
        let Some(row) = TILT_ROWS
            .iter()
            .map(|offset| end.1 + offset)
            .find(|&row| (0..world.width()).contains(&column) && is_floor(world, column, row))
        else {
            break;
        };
        end = (column, row);
    }
    end
}

fn tilt_at(world: &World, x: i32, y: i32) -> i8 {
    let left = floor_end(world, (x, y), -1);
    let right = floor_end(world, (x, y), 1);
    if left.0 == right.0 {
        return 0;
    }
    let degrees = f64::from(right.1 - left.1)
        .atan2(f64::from(right.0 - left.0))
        .to_degrees();
    degrees.round().clamp(-TILT_MAX, TILT_MAX) as i8
}

pub fn scatter(world: &World, seed: u32) -> Vec<DecorSprite> {
    let mut sprites = Vec::new();
    let width = world.width();
    let mut x = EDGE_MARGIN + (hash32(seed, 0, SCAN_SALT) % GAP_MAX) as i32;
    while x < width - EDGE_MARGIN {
        let roll = hash32(seed, x as u32, DECOR_SALT);
        if let Some((y, ground)) = top_cell(world, x)
            && world.material(x, y - 1) == Material::Empty
            && !over_frozen_water(world, x, y)
            && clear_of_liquid(world, x, y, SPRITE_CLEARANCE)
            && let Some(kind) = ground_kind(ground, hash32(seed, x as u32, KIND_SALT))
        {
            sprites.push(DecorSprite {
                x,
                y,
                kind,
                variant: (hash32(seed, x as u32, VARIANT_SALT) % 256) as u8,
                tilt: 0,
            });
        }
        x += (GAP_MIN + roll % (GAP_MAX - GAP_MIN + 1)) as i32;
    }
    let mut last_reed = -REED_GAP;
    for column in EDGE_MARGIN..width - EDGE_MARGIN {
        if column - last_reed < REED_GAP
            || !hash32(seed, column as u32, REED_SALT).is_multiple_of(3)
        {
            continue;
        }
        if let Some((y, ground)) = top_cell(world, column)
            && matches!(ground, Material::Grass | Material::Sand | Material::Dirt)
            && world.material(column, y - 1) == Material::Empty
            && near_water(world, column, y)
            && clear_of_liquid(world, column, y, REED_CLEARANCE)
            && !sprites
                .iter()
                .any(|sprite| (sprite.x - column).abs() < REED_GAP)
        {
            last_reed = column;
            sprites.push(DecorSprite {
                x: column,
                y,
                kind: DecorKind::Reed,
                variant: (hash32(seed, column as u32, VARIANT_SALT) % 256) as u8,
                tilt: 0,
            });
        }
    }
    scatter_underground(world, seed, &mut sprites);
    scatter_timbered(world, seed, &mut sprites);
    sf_core::sort_by_rank(&mut sprites, |sprite| {
        [i64::from(sprite.x), i64::from(sprite.y), 0, 0]
    });
    for sprite in &mut sprites {
        sprite.tilt = tilt_at(world, sprite.x, sprite.y);
    }
    sprites
}

impl MapScene {
    pub fn scan(world: &World, seed: u64) -> MapScene {
        let decor = scatter(world, (seed ^ (seed >> 32)) as u32);
        MapScene {
            alive: vec![true; decor.len()],
            decor,
            bridge: Vec::new(),
        }
    }

    pub fn with_bridge(self, parts: Vec<BridgePart>) -> MapScene {
        MapScene {
            bridge: parts,
            ..self
        }
    }

    pub fn bridge(&self) -> &[BridgePart] {
        &self.bridge
    }

    pub fn decor(&self) -> impl Iterator<Item = &DecorSprite> {
        self.decor
            .iter()
            .zip(&self.alive)
            .filter_map(|(sprite, &alive)| alive.then_some(sprite))
    }

    pub fn decor_in_columns(&self, min_x: i32, max_x: i32) -> impl Iterator<Item = &DecorSprite> {
        let start = self.decor.partition_point(|sprite| sprite.x < min_x);
        let end = self.decor.partition_point(|sprite| sprite.x <= max_x);
        self.decor[start..end]
            .iter()
            .zip(&self.alive[start..end])
            .filter_map(|(sprite, &alive)| alive.then_some(sprite))
    }

    pub fn prune(&mut self, world: &World, rect: IRect) -> Vec<DecorSprite> {
        let start = self.decor.partition_point(|sprite| sprite.x < rect.min_x);
        let end = self.decor.partition_point(|sprite| sprite.x <= rect.max_x);
        let mut removed = Vec::new();
        for index in start..end {
            let sprite = self.decor[index];
            if self.alive[index]
                && sprite.y >= rect.min_y - 1
                && sprite.y <= rect.max_y + 1
                && (!solid(world.material(sprite.x, sprite.y))
                    || liquid(world, sprite.x, sprite.y - 1))
            {
                self.alive[index] = false;
                removed.push(sprite);
            }
        }
        removed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meadow(width: i32) -> World {
        let mut world = World::new(width, 40, 1);
        for x in 0..width {
            world.place(x, 20, Material::Grass);
            for y in 21..40 {
                world.place(x, y, Material::Dirt);
            }
        }
        world
    }

    #[test]
    fn flowers_grow_on_grass_only() {
        let mut world = meadow(300);
        for x in 100..200 {
            world.place(x, 20, Material::Rock);
        }
        let sprites = scatter(&world, 7);
        assert!(
            sprites
                .iter()
                .any(|sprite| sprite.kind == DecorKind::Flower)
        );
        for sprite in sprites
            .iter()
            .filter(|sprite| sprite.kind == DecorKind::Flower)
        {
            assert_eq!(world.material(sprite.x, sprite.y), Material::Grass);
        }
        assert!(!sprites.iter().any(|sprite| (100..200).contains(&sprite.x)));
    }

    #[test]
    fn underground_planks_carry_evenly_spaced_supports() {
        let mut world = meadow(300);
        for x in 50..250 {
            for y in 26..36 {
                world.place(x, y, Material::Empty);
            }
            world.place(x, 36, Material::Wood);
        }
        let sprites = scatter(&world, 7);
        let supports: Vec<i32> = sprites
            .iter()
            .filter(|sprite| sprite.kind == DecorKind::MineSupport)
            .map(|sprite| sprite.x)
            .collect();
        assert!(supports.len() >= 9, "{supports:?}");
        for pair in supports.windows(2) {
            assert!((16..=20).contains(&(pair[1] - pair[0])), "{supports:?}");
        }
        let furnished = sprites.iter().filter(|sprite| {
            matches!(
                sprite.kind,
                DecorKind::Rails
                    | DecorKind::Lantern
                    | DecorKind::MineCart
                    | DecorKind::Barrel
                    | DecorKind::BrokenCrate
                    | DecorKind::Pickaxe
                    | DecorKind::Helmet
                    | DecorKind::Shovel
            )
        });
        for sprite in furnished {
            assert!(!supports.contains(&sprite.x));
            assert!((50..250).contains(&sprite.x) && sprite.y == 36);
        }
    }

    #[test]
    fn decor_placement_is_deterministic() {
        let world = meadow(400);
        assert_eq!(scatter(&world, 3), scatter(&world, 3));
        assert_ne!(scatter(&world, 3), scatter(&world, 4));
        assert_eq!(
            MapScene::scan(&world, 9)
                .decor()
                .copied()
                .collect::<Vec<_>>(),
            MapScene::scan(&world, 9)
                .decor()
                .copied()
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn decor_density_matches_the_target() {
        let width = 1000;
        let sprites = scatter(&meadow(width), 11);
        let columns = (width - 2 * EDGE_MARGIN) as usize;
        assert!(sprites.len() >= columns / GAP_MAX as usize);
        assert!(sprites.len() <= columns / GAP_MIN as usize + 1);
    }

    #[test]
    fn decor_disappears_when_its_cell_is_destroyed() {
        let mut world = meadow(200);
        let mut scene = MapScene::scan(&world, 5);
        let target = *scene.decor().nth(3).expect("sprite");
        let before = scene.decor().count();
        let rect = IRect::new(target.x - 1, target.y - 1, target.x + 1, target.y + 1);
        assert!(scene.prune(&world, rect).is_empty());
        world.place(target.x, target.y, Material::Empty);
        let removed = scene.prune(&world, rect);
        assert_eq!(removed, vec![target]);
        assert_eq!(scene.decor().count(), before - 1);
        assert!(scene.prune(&world, rect).is_empty());
    }

    fn flooded_shores() -> World {
        let mut world = meadow(400);
        for x in 100..160 {
            world.place(x, 20, Material::Empty);
            for y in 20..30 {
                world.place(x, y, Material::Water);
            }
            world.place(x, 30, Material::Grass);
        }
        for x in 250..330 {
            world.place(x, 20, Material::Ice);
            world.place(x, 21, Material::Ice);
            for y in 22..30 {
                world.place(x, y, Material::Water);
            }
        }
        for x in (10..90).step_by(8) {
            world.place(x, 18, Material::Water);
        }
        world
    }

    #[test]
    fn decor_stays_out_of_lakes_and_off_frozen_seas() {
        let world = flooded_shores();
        for seed in 0..16 {
            for sprite in scatter(&world, seed) {
                assert!(!(100..160).contains(&sprite.x), "{seed} {sprite:?}");
                assert!(!(250..330).contains(&sprite.x), "{seed} {sprite:?}");
                let reach = if sprite.kind == DecorKind::Reed { 1 } else { 2 };
                for x in sprite.x - reach..=sprite.x + reach {
                    for y in sprite.y - 3..sprite.y {
                        assert_ne!(
                            world.material(x, y).kind(),
                            MaterialKind::Liquid,
                            "{seed} {sprite:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn submerged_decor_disappears() {
        let mut world = meadow(200);
        let mut scene = MapScene::scan(&world, 5);
        let target = *scene.decor().nth(3).expect("sprite");
        let rect = IRect::new(target.x, target.y - 1, target.x, target.y - 1);
        assert!(scene.prune(&world, rect).is_empty());
        world.place(target.x, target.y - 1, Material::Water);
        assert_eq!(scene.prune(&world, rect), vec![target]);
    }

    fn ground_following(width: i32, row: impl Fn(i32) -> Option<i32>) -> World {
        let mut world = World::new(width, 80, 1);
        for x in 0..width {
            if let Some(top) = row(x) {
                for y in top..80 {
                    world.place(x, y, Material::Dirt);
                }
            }
        }
        world
    }

    #[test]
    fn flat_ground_keeps_decor_upright() {
        let world = ground_following(40, |_| Some(30));
        assert_eq!(tilt_at(&world, 20, 30), 0);
    }

    #[test]
    fn decor_leans_with_the_slope() {
        let right = ground_following(40, |x| Some(20 + x));
        assert!((40..=45).contains(&tilt_at(&right, 20, 40)));
        let left = ground_following(40, |x| Some(60 - x));
        assert!((-45..=-40).contains(&tilt_at(&left, 20, 40)));
        let gentle = ground_following(40, |x| Some(20 + x / 2));
        for x in [20, 21] {
            let tilt = tilt_at(&gentle, x, 20 + x / 2);
            assert!((20..=33).contains(&tilt), "{x}: {tilt}");
        }
    }

    #[test]
    fn decor_at_a_cliff_edge_stays_upright() {
        let world = ground_following(40, |x| (x <= 20).then_some(30));
        assert_eq!(tilt_at(&world, 20, 30), 0);
    }

    #[test]
    fn decor_leans_on_a_cave_slope() {
        let mut world = ground_following(40, |_| Some(10));
        for x in 0..40 {
            for y in 20..30 + x / 2 {
                world.place(x, y, Material::Empty);
            }
        }
        assert!(tilt_at(&world, 20, 40) > 0);
    }

    #[test]
    fn scattered_decor_carries_its_tilt() {
        let slope = |x: i32| 20 + (x % 40).min(40 - x % 40) / 2;
        let mut world = ground_following(300, |x| Some(slope(x)));
        for x in 0..300 {
            world.place(x, slope(x), Material::Grass);
        }
        let sprites = scatter(&world, 7);
        assert!(sprites.iter().any(|sprite| sprite.tilt != 0));
        for sprite in &sprites {
            assert_eq!(sprite.tilt, tilt_at(&world, sprite.x, sprite.y));
        }
    }

    #[test]
    fn a_scene_keeps_the_bridge_it_is_given() {
        let part = BridgePart {
            x: 3,
            y: 4,
            w: 5,
            h: 1,
            material: BridgeMaterial::Timber,
        };
        let scene = MapScene::scan(&meadow(100), 5);
        assert!(scene.bridge().is_empty());
        assert_eq!(scene.with_bridge(vec![part]).bridge(), [part]);
    }

    #[test]
    fn seasonal_decor_follows_the_match_season() {
        let flower = DecorSprite {
            x: 0,
            y: 0,
            kind: DecorKind::Flower,
            variant: 2,
            tilt: 0,
        };
        let bush = DecorSprite {
            kind: DecorKind::Bush,
            ..flower
        };
        let form = |sprite: &DecorSprite, season| decor_look(sprite, season).map(|look| look.form);
        assert_eq!(form(&flower, Some(Season::Ete)), Some(DecorForm::Flower));
        assert_eq!(
            form(&flower, Some(Season::Automne)),
            Some(DecorForm::LeafPile)
        );
        assert_eq!(form(&flower, Some(Season::Hiver)), None);
        let frame = |season| decor_look(&bush, season).map(|look| look.frame);
        assert_eq!(frame(Some(Season::Hiver)), Some(3));
        assert_eq!(frame(Some(Season::Automne)), Some(2));
        assert_eq!(frame(Some(Season::Ete)), Some(0));
    }

    fn gallery(width: i32) -> World {
        let mut world = meadow(width);
        for x in 0..width {
            for y in 30..36 {
                world.place(x, y, Material::Empty);
            }
        }
        world
    }

    fn underground(sprites: &[DecorSprite]) -> impl Iterator<Item = &DecorSprite> {
        sprites.iter().filter(|sprite| sprite.y > 28)
    }

    #[test]
    fn cave_decor_is_deterministic_and_sparse() {
        let width = 1000;
        let world = gallery(width);
        let sprites = scatter(&world, 11);
        assert_eq!(sprites, scatter(&world, 11));
        let count = underground(&sprites).count() as i32;
        assert!((width / 62..=width / 24).contains(&count), "{count}");
        assert!(underground(&sprites).all(|sprite| sprite.y == 36));
    }

    #[test]
    fn stacked_galleries_do_not_pile_decor_up() {
        let width = 1000;
        let mut world = World::new(width, 50, 1);
        for x in 0..width {
            world.place(x, 20, Material::Grass);
            for y in 21..50 {
                world.place(x, y, Material::Dirt);
            }
            for y in (30..36).chain(38..44) {
                world.place(x, y, Material::Empty);
            }
        }
        for seed in 0..8 {
            let sprites = scatter(&world, seed);
            let buried: Vec<&DecorSprite> = underground(&sprites).collect();
            assert!(buried.iter().any(|sprite| sprite.y == 36));
            for (index, first) in buried.iter().enumerate() {
                for second in &buried[index + 1..] {
                    assert!(
                        (first.x - second.x).abs() >= 10 || (first.y - second.y).abs() > 12,
                        "{seed} {first:?} {second:?}"
                    );
                }
            }
        }
    }

    const ROCK_KINDS: [DecorKind; 10] = [
        DecorKind::Crystal,
        DecorKind::Stalagmite,
        DecorKind::Fossil,
        DecorKind::Skull,
        DecorKind::Pickaxe,
        DecorKind::Helmet,
        DecorKind::Barrel,
        DecorKind::Urn,
        DecorKind::Campfire,
        DecorKind::Shovel,
    ];
    const DIRT_KINDS: [DecorKind; 11] = [
        DecorKind::CaveMushroom,
        DecorKind::Bones,
        DecorKind::Skull,
        DecorKind::Ribs,
        DecorKind::Pickaxe,
        DecorKind::Shovel,
        DecorKind::Barrel,
        DecorKind::BrokenCrate,
        DecorKind::Urn,
        DecorKind::Campfire,
        DecorKind::Stalagmite,
    ];

    #[test]
    fn caves_hold_many_kinds_of_decor() {
        let mut world = gallery(1000);
        for x in 500..1000 {
            world.place(x, 36, Material::Rock);
        }
        let found: Vec<DecorKind> = (1..=10)
            .flat_map(|seed| {
                underground(&scatter(&world, seed))
                    .map(|sprite| sprite.kind)
                    .collect::<Vec<_>>()
            })
            .collect();
        for kind in ROCK_KINDS.into_iter().chain(DIRT_KINDS) {
            let count = found.iter().filter(|&&other| other == kind).count();
            assert!(count > 0, "{kind:?} is missing");
            assert!(
                count * 4 <= found.len(),
                "{kind:?}: {count}/{}",
                found.len()
            );
        }
    }

    #[test]
    fn cave_decor_follows_the_floor_material() {
        let mut world = gallery(1000);
        for x in 500..1000 {
            world.place(x, 36, Material::Rock);
        }
        for sprite in underground(&scatter(&world, 11)) {
            let expected: &[DecorKind] = if sprite.x < 500 {
                &DIRT_KINDS
            } else {
                &ROCK_KINDS
            };
            assert!(expected.contains(&sprite.kind), "{sprite:?}");
        }
    }

    #[test]
    fn cave_decor_stays_off_wet_floors() {
        let mut world = gallery(400);
        for x in 100..300 {
            world.place(x, 35, Material::Water);
        }
        let sprites = scatter(&world, 11);
        assert!(underground(&sprites).count() > 0);
        assert!(underground(&sprites).all(|sprite| !(100..300).contains(&sprite.x)));
    }

    #[test]
    fn cave_decor_shows_in_every_season() {
        let seasons = [
            None,
            Some(Season::Printemps),
            Some(Season::Ete),
            Some(Season::Automne),
            Some(Season::Hiver),
        ];
        for kind in ROCK_KINDS.into_iter().chain(DIRT_KINDS) {
            for variant in 0..4 {
                let sprite = DecorSprite {
                    x: 0,
                    y: 0,
                    kind,
                    variant,
                    tilt: 0,
                };
                let first = decor_look(&sprite, None);
                assert!(first.is_some());
                for season in seasons {
                    assert_eq!(decor_look(&sprite, season), first, "{kind:?} {season:?}");
                }
            }
        }
    }
}
