use crate::home::Home;
use crate::home::drop::{PARACHUTE_OPEN_CELLS, PLANE_HEIGHT, SupplyKind};
use crate::home::people::{Doing, Mode, Person};
use crate::reactions::{Emote, Mood};
use crate::sprites::{ANIMATION_TICKS, UnitPose, timed_frame, unit_sprite};
use sf_assets::look::Look as SpriteLook;
use sf_assets::{Catalog, SpriteId};
use sf_core::hash32;
use sf_game::tuning::{SEA_MARGIN, TICKS_PER_SECOND};
use sf_game::{CARGO_TOP, CRATE_SIZE, JET_TOP, Motion};
use sf_sim::World;

pub const FRAME_SECONDS: f32 = 8.0 / 60.0;
pub const PLANE_FRAME_SECONDS: f32 = 0.1;
pub const BUBBLE_OFFSET: (i32, i32) = (1, -11);
pub const ICON_INSET: (i32, i32) = (2, 1);
pub const HELD_REACH: i32 = 4;
pub const HELD_LIFT: i32 = 3;
pub const BODY_WIDTH: i32 = 5;
pub const BODY_HEIGHT: i32 = 9;

pub const SPRITES: [SpriteId; 24] = [
    SpriteId::SkySun,
    SpriteId::DecorFir,
    SpriteId::DecorTree,
    SpriteId::DecorPumpkin,
    SpriteId::DecorFlowers,
    SpriteId::UnitIdle,
    SpriteId::UnitWalk,
    SpriteId::UnitJump,
    SpriteId::UnitFall,
    SpriteId::UnitScared,
    SpriteId::UnitAim,
    SpriteId::UnitVictory,
    SpriteId::UnitLaugh,
    SpriteId::UnitSwim,
    SpriteId::WeaponRockWall,
    SpriteId::PlaneJet,
    SpriteId::PlaneCargo,
    SpriteId::PlaneCargoOpen,
    SpriteId::ProjMissile,
    SpriteId::CrateWeapon,
    SpriteId::CrateHealth,
    SpriteId::Parachute,
    SpriteId::EmoteBubble,
    SpriteId::EmoteIcon,
];

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    pub id: SpriteId,
    pub frame: usize,
    pub team: usize,
    pub x: i32,
    pub y: i32,
    pub mirrored: bool,
    pub ticks: Option<u64>,
}

impl Placed {
    pub fn shown_frame(&self, timing: &[u8], frames: usize) -> usize {
        match self.ticks {
            Some(ticks) if !timing.is_empty() => {
                timed_frame(ticks, timing, frames, ANIMATION_TICKS)
            }
            _ => self.frame % frames.max(1),
        }
    }
}

#[derive(Clone, Debug)]
pub struct SpriteSizes {
    sizes: Vec<(i32, i32)>,
}

impl SpriteSizes {
    pub fn load() -> SpriteSizes {
        let catalog = Catalog::load();
        SpriteSizes {
            sizes: SpriteId::ALL
                .iter()
                .map(|id| {
                    let sprite = catalog.sprite(*id);
                    let density = id.density();
                    (
                        sprite.width as i32 / density,
                        sprite.height as i32 / density,
                    )
                })
                .collect(),
        }
    }

    pub fn of(&self, id: SpriteId) -> (i32, i32) {
        self.sizes[id as usize]
    }
}

fn frame_of(clock: f32, offset: f32, step: f32) -> usize {
    ((clock + offset).max(0.0) / step) as usize
}

fn ticks_of(clock: f32, step: f32) -> u64 {
    (clock.max(0.0) * TICKS_PER_SECOND as f32 * (FRAME_SECONDS / step)).round() as u64
}

fn pose_of(person: &Person) -> UnitPose {
    let mood = if person.doing == Doing::Cheer {
        Some(Mood::Happy)
    } else if person.frightened {
        Some(Mood::Scared)
    } else {
        None
    };
    UnitPose {
        alive: true,
        motion: if person.mode == Mode::Air {
            Motion::Airborne
        } else {
            Motion::Grounded
        },
        rising: person.vy < 0.0,
        moving: person.moved,
        aiming: person.doing == Doing::Work,
        hurt: false,
        in_water: person.mode == Mode::Water,
        floating: false,
        mood,
    }
}

fn person_items(
    home: &Home,
    index: usize,
    person: &Person,
    animated: bool,
    items: &mut Vec<Placed>,
) {
    let sizes = &home.sizes;
    let (id, pose) = if animated {
        let pose = pose_of(person);
        (unit_sprite(&pose), Some(pose))
    } else {
        (SpriteId::UnitIdle, None)
    };
    let (width, height) = sizes.of(id);
    let left = person.col() - width / 2;
    let top = person.row() + 1 - height;
    let step = if person.doing == Doing::Run {
        FRAME_SECONDS / 2.0
    } else {
        FRAME_SECONDS
    };
    let clock = if animated { person.clock } else { 0.0 };
    items.push(Placed {
        id,
        frame: frame_of(clock, 0.0, step),
        team: person.team.index(),
        x: left,
        y: top,
        mirrored: person.dir < 0.0,
        ticks: animated.then(|| ticks_of(clock, step)),
    });
    if !animated || pose.is_none() {
        return;
    }
    if person.doing == Doing::Work && person.mode == Mode::Ground {
        let (held_width, held_height) = sizes.of(SpriteId::WeaponRockWall);
        let side = if person.dir < 0.0 { -1 } else { 1 };
        items.push(Placed {
            id: SpriteId::WeaponRockWall,
            frame: 0,
            team: 0,
            x: person.col() + side * HELD_REACH - held_width / 2,
            y: top + height - held_height - HELD_LIFT,
            mirrored: person.dir < 0.0,
            ticks: None,
        });
    }
    if person.doing == Doing::Cheer {
        let emote = if index.is_multiple_of(2) {
            Emote::Heart
        } else {
            Emote::Laugh
        };
        let corner = (
            person.col() + BODY_WIDTH / 2 + BUBBLE_OFFSET.0,
            person.row() - (BODY_HEIGHT - 1) + BUBBLE_OFFSET.1,
        );
        items.push(Placed {
            id: SpriteId::EmoteBubble,
            frame: 0,
            team: 0,
            x: corner.0,
            y: corner.1,
            mirrored: false,
            ticks: None,
        });
        items.push(Placed {
            id: SpriteId::EmoteIcon,
            frame: emote as usize,
            team: 0,
            x: corner.0 + ICON_INSET.0,
            y: corner.1 + ICON_INSET.1,
            mirrored: false,
            ticks: None,
        });
    }
}

fn supply_sprite(kind: SupplyKind) -> SpriteId {
    match kind {
        SupplyKind::Weapon => SpriteId::CrateWeapon,
        SupplyKind::Health => SpriteId::CrateHealth,
    }
}

fn sky_items(home: &Home, items: &mut Vec<Placed>) {
    let sizes = &home.sizes;
    let clock = home.clock;
    if let Some(plane) = home.cargo.plane() {
        let (width, _) = sizes.of(SpriteId::PlaneCargo);
        if let Some((kind, progress)) = plane.emerging() {
            let id = supply_sprite(kind);
            let (crate_width, crate_height) = sizes.of(id);
            items.push(Placed {
                id,
                frame: 0,
                team: 0,
                x: plane.x.round() as i32 - crate_width / 2,
                y: CARGO_TOP + PLANE_HEIGHT - crate_height
                    + (progress * crate_height as f32).round() as i32,
                mirrored: false,
                ticks: None,
            });
        }
        let id = if plane.bay_open() {
            SpriteId::PlaneCargoOpen
        } else {
            SpriteId::PlaneCargo
        };
        items.push(Placed {
            id,
            frame: frame_of(clock, 0.0, PLANE_FRAME_SECONDS),
            team: 0,
            x: (plane.x - width as f32 / 2.0).round() as i32,
            y: CARGO_TOP,
            mirrored: plane.vx < 0.0,
            ticks: Some(ticks_of(clock, FRAME_SECONDS)),
        });
    }
    if let Some(supply) = home.cargo.supply() {
        let id = supply_sprite(supply.kind);
        let (width, height) = sizes.of(id);
        items.push(Placed {
            id,
            frame: 0,
            team: 0,
            x: supply.x + (CRATE_SIZE - width) / 2,
            y: supply.y.floor() as i32 + CRATE_SIZE - height,
            mirrored: false,
            ticks: None,
        });
        let opened = supply.y - (CARGO_TOP + PLANE_HEIGHT) as f32 >= PARACHUTE_OPEN_CELLS;
        if !supply.grounded && opened {
            let (chute_width, chute_height) = sizes.of(SpriteId::Parachute);
            items.push(Placed {
                id: SpriteId::Parachute,
                frame: 0,
                team: 0,
                x: supply.x + (CRATE_SIZE - chute_width) / 2,
                y: supply.y.floor() as i32 - chute_height,
                mirrored: false,
                ticks: None,
            });
        }
    }
    for jet in home.raid.jets().iter().filter(|jet| jet.launched) {
        let (width, _) = sizes.of(SpriteId::PlaneJet);
        items.push(Placed {
            id: SpriteId::PlaneJet,
            frame: frame_of(clock, 0.0, PLANE_FRAME_SECONDS),
            team: jet.team,
            x: (jet.x - width as f32 / 2.0).round() as i32,
            y: JET_TOP,
            mirrored: !jet.facing_right(),
            ticks: Some(ticks_of(clock, FRAME_SECONDS)),
        });
    }
    for missile in home.raid.missiles() {
        let (width, height) = sizes.of(SpriteId::ProjMissile);
        items.push(Placed {
            id: SpriteId::ProjMissile,
            frame: frame_of(clock, 0.0, PLANE_FRAME_SECONDS),
            team: 0,
            x: missile.x.floor() as i32 - width / 2,
            y: missile.y.floor() as i32 - height / 2,
            mirrored: false,
            ticks: Some(ticks_of(clock, FRAME_SECONDS)),
        });
    }
}

const FIR_COUNT: i32 = 8;
const TREE_COUNT: i32 = 6;
const PUMPKIN_COUNT: i32 = 7;
const FLOWER_COUNT: i32 = 12;
const DECOR_MARGIN: i32 = 6;
const SUN_DIVISOR: (i32, i32) = (8, 8);
const DECOR_SALT: u32 = 0xDEC0;

#[derive(Clone, Debug)]
pub struct DecorPlan {
    pub id: SpriteId,
    pub spots: Vec<(i32, i32)>,
}

fn flat_ground(world: &World, column: i32, half_width: i32) -> Option<i32> {
    let row = crate::home::ground::dry_surface(world, column)?;
    (column - half_width..=column + half_width)
        .all(|x| crate::home::ground::dry_surface(world, x).is_some_and(|r| (r - row).abs() <= 1))
        .then_some(row)
}

pub fn decor_plan(look: SpriteLook, seed: u64, home: &Home) -> DecorPlan {
    let (id, count) = match look {
        SpriteLook::Hiver | SpriteLook::Noel | SpriteLook::NouvelAn => {
            (SpriteId::DecorFir, FIR_COUNT)
        }
        SpriteLook::Ete | SpriteLook::FeteNationale | SpriteLook::Automne => {
            (SpriteId::DecorTree, TREE_COUNT)
        }
        SpriteLook::Halloween => (SpriteId::DecorPumpkin, PUMPKIN_COUNT),
        SpriteLook::Printemps | SpriteLook::Paques | SpriteLook::SaintValentin => {
            (SpriteId::DecorFlowers, FLOWER_COUNT)
        }
    };
    let width = home.plan.width() - 2 * SEA_MARGIN;
    let half_width = home.sizes.of(id).0 / 2 + 1;
    let slot = ((width - 2 * DECOR_MARGIN) / count).max(1);
    let spots = (0..count)
        .filter_map(|index| {
            let roll = hash32(seed as u32, (seed >> 32) as u32, DECOR_SALT + index as u32);
            (0..slot).find_map(|attempt| {
                let offset = (roll % slot as u32) as i32 + attempt;
                let column = SEA_MARGIN + DECOR_MARGIN + index * slot + offset % slot;
                flat_ground(&home.plan, column, half_width).map(|row| (column, row))
            })
        })
        .collect();
    DecorPlan { id, spots }
}

fn stands_on_ground(world: &World, column: i32, row: i32, half_width: i32) -> bool {
    use crate::home::ground::{cell, supports};
    (column - half_width..=column + half_width)
        .all(|x| supports(cell(world, x, row + 1)) || supports(cell(world, x, row + 2)))
        && crate::home::ground::dry_surface(world, column) == Some(row)
}

pub fn decor_items<'a>(home: &'a Home, plan: &'a DecorPlan) -> impl Iterator<Item = Placed> + 'a {
    let (width, height) = home.sizes.of(plan.id);
    plan.spots.iter().filter_map(move |&(column, row)| {
        stands_on_ground(&home.world, column, row, width / 2).then_some(Placed {
            id: plan.id,
            frame: 0,
            team: 0,
            x: column - width / 2,
            y: row + 1 - height,
            mirrored: column % 2 == 0,
            ticks: None,
        })
    })
}

pub fn sun_item(
    look: SpriteLook,
    sizes: &SpriteSizes,
    view: (i32, i32, i32, i32),
) -> Option<Placed> {
    if !matches!(look, SpriteLook::Ete | SpriteLook::FeteNationale) {
        return None;
    }
    let (width, height) = sizes.of(SpriteId::SkySun);
    Some(Placed {
        id: SpriteId::SkySun,
        frame: 0,
        team: 0,
        x: view.0 + view.2 / SUN_DIVISOR.0 - width / 2,
        y: view.1 + view.3 / SUN_DIVISOR.1 - height / 2,
        mirrored: false,
        ticks: None,
    })
}

pub fn placements(home: &Home, animated: bool) -> Vec<Placed> {
    let mut items = Vec::new();
    if animated {
        sky_items(home, &mut items);
    }
    for (index, person) in home.crowd.visible().enumerate() {
        person_items(home, index, person, animated, &mut items);
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(frame: usize, ticks: Option<u64>) -> Placed {
        Placed {
            id: SpriteId::PlaneJet,
            frame,
            team: 0,
            x: 0,
            y: 0,
            mirrored: false,
            ticks,
        }
    }

    #[test]
    fn durations_drive_the_home_animations_only_when_present() {
        assert_eq!(item(5, Some(30)).shown_frame(&[], 3), 2);
        assert_eq!(item(1, Some(19)).shown_frame(&[20, 4], 2), 0);
        assert_eq!(item(1, Some(20)).shown_frame(&[20, 4], 2), 1);
        assert_eq!(item(1, Some(24)).shown_frame(&[20, 4], 2), 0);
        assert_eq!(item(1, None).shown_frame(&[20, 4], 2), 1);
    }

    #[test]
    fn home_clocks_count_game_ticks_and_runners_go_twice_as_fast() {
        assert_eq!(ticks_of(1.0, FRAME_SECONDS), 60);
        assert_eq!(ticks_of(1.0, FRAME_SECONDS / 2.0), 120);
    }

    #[test]
    fn decor_follows_the_look() {
        assert_eq!(
            decor_plan(SpriteLook::Hiver, 1, &Home::new(3, false)).id,
            SpriteId::DecorFir
        );
        assert_eq!(
            decor_plan(SpriteLook::Noel, 1, &Home::new(3, false)).id,
            SpriteId::DecorFir
        );
        assert_eq!(
            decor_plan(SpriteLook::Ete, 1, &Home::new(3, false)).id,
            SpriteId::DecorTree
        );
        assert_eq!(
            decor_plan(SpriteLook::Automne, 1, &Home::new(3, false)).id,
            SpriteId::DecorTree
        );
        assert_eq!(
            decor_plan(SpriteLook::Halloween, 1, &Home::new(3, false)).id,
            SpriteId::DecorPumpkin
        );
        assert_eq!(
            decor_plan(SpriteLook::Printemps, 1, &Home::new(3, false)).id,
            SpriteId::DecorFlowers
        );
    }

    #[test]
    fn decor_stands_on_dry_ground_inside_the_map() {
        let home = Home::new(3, false);
        let plan = decor_plan(SpriteLook::Ete, 3, &home);
        for item in decor_items(&home, &plan) {
            let (width, height) = home.sizes.of(item.id);
            let column = item.x + width / 2;
            let row = crate::home::ground::dry_surface(&home.world, column).unwrap();
            assert_eq!(item.y + height, row + 1);
            assert!((0..home.world.width()).contains(&column));
        }
    }

    #[test]
    fn decor_hides_when_the_ground_is_dug_away() {
        let mut home = Home::new(3, false);
        let plan = decor_plan(SpriteLook::Printemps, 3, &home);
        assert!(!plan.spots.is_empty());
        let before = decor_items(&home, &plan).count();
        assert_eq!(before, plan.spots.len());
        let (column, row) = plan.spots[0];
        for y in row + 1..home.world.height() {
            home.world.place(column, y, sf_sim::Material::Empty);
        }
        let reach = home.sizes.of(plan.id).0 / 2;
        let unsupported = plan
            .spots
            .iter()
            .filter(|spot| (spot.0 - column).abs() <= reach)
            .count();
        assert_eq!(decor_items(&home, &plan).count(), before - unsupported);
    }

    #[test]
    fn detailed_sprites_keep_their_size_in_cells() {
        let sizes = SpriteSizes::load();
        assert_eq!(sizes.of(SpriteId::ProjMissile), (3, 6));
        assert_eq!(sizes.of(SpriteId::WeaponRockWall), (6, 5));
        assert_eq!(sizes.of(SpriteId::PlaneJet), (32, 12));
    }

    #[test]
    fn sun_shines_only_in_summer_looks() {
        let sizes = SpriteSizes::load();
        let map = (0, 0, 416, 216);
        assert!(sun_item(SpriteLook::Ete, &sizes, map).is_some());
        assert!(sun_item(SpriteLook::FeteNationale, &sizes, map).is_some());
        assert!(sun_item(SpriteLook::Hiver, &sizes, map).is_none());
        assert!(sun_item(SpriteLook::Halloween, &sizes, map).is_none());
    }

    #[test]
    fn static_scene_shows_only_idle_people() {
        let home = Home::new(3, false);
        let items = placements(&home, false);
        assert_eq!(items.len(), home.crowd.visible().count());
        assert!(items.iter().all(|item| item.id == SpriteId::UnitIdle));
    }

    #[test]
    fn people_wear_the_team_colors_in_order() {
        let home = Home::new(3, false);
        let teams: Vec<usize> = placements(&home, false)
            .iter()
            .map(|item| item.team)
            .collect();
        assert_eq!(teams, (0..teams.len()).collect::<Vec<_>>());
    }

    #[test]
    fn feet_rest_on_the_row_below_the_sprite() {
        let home = Home::new(3, false);
        let sizes = &home.sizes;
        for (person, item) in home.crowd.visible().zip(placements(&home, false)) {
            let (_, height) = sizes.of(item.id);
            assert_eq!(item.y + height, person.row() + 1);
        }
    }

    #[test]
    fn every_scene_sprite_is_listed_for_loading() {
        let mut home = Home::new(3, false);
        for _ in 0..(120 * 60) {
            home.tick(1.0 / 60.0);
            for item in placements(&home, true) {
                assert!(SPRITES.contains(&item.id), "{:?}", item.id);
            }
        }
    }
}
