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
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum BuildingKind {
    House,
    Hut,
    Bunker,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildingInterior {
    pub kind: BuildingKind,
    pub rect: IRect,
    pub outer: IRect,
    pub roof_rows: i32,
    back: Vec<bool>,
}

impl BuildingInterior {
    pub fn new(
        kind: BuildingKind,
        rect: IRect,
        outer: IRect,
        roof_rows: i32,
        back: Vec<bool>,
    ) -> BuildingInterior {
        BuildingInterior {
            kind,
            rect,
            outer,
            roof_rows,
            back,
        }
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let inside = x >= self.rect.min_x
            && x <= self.rect.max_x
            && y >= self.rect.min_y
            && y <= self.rect.max_y;
        inside.then(|| ((y - self.rect.min_y) * self.rect.width() + (x - self.rect.min_x)) as usize)
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        self.index(x, y).is_some()
    }

    pub fn back_wall_at(&self, x: i32, y: i32) -> bool {
        self.index(x, y).is_some_and(|index| self.back[index])
    }

    pub fn back_wall_cells(&self) -> usize {
        self.back.iter().filter(|&&present| present).count()
    }

    fn clear_disc(&mut self, x: i32, y: i32, radius: i32) -> bool {
        let mut changed = false;
        let limit = radius * radius;
        for cy in (y - radius).max(self.rect.min_y)..=(y + radius).min(self.rect.max_y) {
            for cx in (x - radius).max(self.rect.min_x)..=(x + radius).min(self.rect.max_x) {
                let (dx, dy) = (cx - x, cy - y);
                if dx * dx + dy * dy <= limit
                    && let Some(index) = self.index(cx, cy)
                    && self.back[index]
                {
                    self.back[index] = false;
                    changed = true;
                }
            }
        }
        changed
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MapScene {
    decor: Vec<DecorSprite>,
    alive: Vec<bool>,
    interiors: Vec<BuildingInterior>,
    revision: u32,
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
            });
        }
    }
    sprites.sort_by_key(|sprite| (sprite.x, sprite.y));
    sprites
}

impl MapScene {
    pub fn scan(world: &World, seed: u64) -> MapScene {
        let decor = scatter(world, (seed ^ (seed >> 32)) as u32);
        MapScene {
            alive: vec![true; decor.len()],
            decor,
            interiors: Vec::new(),
            revision: 0,
        }
    }

    pub fn with_interiors(mut self, interiors: Vec<BuildingInterior>) -> MapScene {
        self.interiors = interiors;
        self.revision += 1;
        self
    }

    pub fn interiors(&self) -> &[BuildingInterior] {
        &self.interiors
    }

    pub fn revision(&self) -> u32 {
        self.revision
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

    pub fn explode(&mut self, x: i32, y: i32, radius: i32) {
        let mut changed = false;
        for interior in &mut self.interiors {
            if interior.outer.max_x + radius >= x
                && interior.outer.min_x - radius <= x
                && interior.outer.max_y + radius >= y
                && interior.outer.min_y - radius <= y
            {
                changed |= interior.clear_disc(x, y, radius);
            }
        }
        if changed {
            self.revision += 1;
        }
    }

    pub fn interior_at(&self, x: i32, y: i32) -> Option<usize> {
        self.interiors
            .iter()
            .position(|interior| interior.contains(x, y))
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

    #[test]
    fn back_wall_is_cleared_by_explosions() {
        let rect = IRect::new(10, 10, 19, 19);
        let outer = IRect::new(8, 8, 21, 20);
        let interior = BuildingInterior::new(BuildingKind::House, rect, outer, 0, vec![true; 100]);
        let mut scene = MapScene::default().with_interiors(vec![interior]);
        let revision = scene.revision();
        scene.explode(12, 12, 3);
        assert!(!scene.interiors()[0].back_wall_at(12, 12));
        assert!(!scene.interiors()[0].back_wall_at(14, 12));
        assert!(scene.interiors()[0].back_wall_at(18, 18));
        assert!(scene.revision() > revision);
        let revision = scene.revision();
        scene.explode(100, 100, 3);
        assert_eq!(scene.revision(), revision);
    }

    #[test]
    fn interior_lookup_finds_the_building_around_a_point() {
        let rect = IRect::new(10, 10, 19, 19);
        let outer = IRect::new(8, 8, 21, 20);
        let interior = BuildingInterior::new(BuildingKind::Hut, rect, outer, 0, vec![true; 100]);
        let scene = MapScene::default().with_interiors(vec![interior]);
        assert_eq!(scene.interior_at(15, 15), Some(0));
        assert_eq!(scene.interior_at(9, 15), None);
        assert_eq!(scene.interior_at(15, 25), None);
    }

    #[test]
    fn seasonal_decor_follows_the_match_season() {
        let flower = DecorSprite {
            x: 0,
            y: 0,
            kind: DecorKind::Flower,
            variant: 2,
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
}
