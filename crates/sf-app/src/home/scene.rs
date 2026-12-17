use crate::home::Home;
use crate::home::drop::{PARACHUTE_OPEN_CELLS, PLANE_HEIGHT, SupplyKind};
use crate::home::people::{Doing, Mode, Person};
use crate::reactions::{Emote, Mood};
use crate::sprites::{UnitPose, unit_sprite};
use sf_assets::{Catalog, SpriteId};
use sf_game::{CARGO_TOP, CRATE_SIZE, JET_TOP, Motion};

pub const FRAME_SECONDS: f32 = 8.0 / 60.0;
pub const PLANE_FRAME_SECONDS: f32 = 0.1;
pub const BUBBLE_OFFSET: (i32, i32) = (1, -11);
pub const ICON_INSET: (i32, i32) = (2, 1);
pub const HELD_REACH: i32 = 4;
pub const HELD_LIFT: i32 = 3;
pub const BODY_WIDTH: i32 = 5;
pub const BODY_HEIGHT: i32 = 9;

pub const SPRITES: [SpriteId; 19] = [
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
                    (sprite.width as i32, sprite.height as i32)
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
        });
        items.push(Placed {
            id: SpriteId::EmoteIcon,
            frame: emote as usize,
            team: 0,
            x: corner.0 + ICON_INSET.0,
            y: corner.1 + ICON_INSET.1,
            mirrored: false,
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
        });
    }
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
