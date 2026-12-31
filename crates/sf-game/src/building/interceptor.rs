use super::BuildingKind;
use crate::event::GameEvent;
use crate::game::Game;
use crate::projectile::{Load, Projectile};
use crate::tuning::INTERCEPT_TICKS;
use crate::weapon::WeaponKind;
use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Hunt {
    pub building: u8,
    pub ticks: u32,
}

fn is_heavy(projectile: &Projectile) -> bool {
    match projectile.load {
        Load::Shell | Load::Cruise(_) => true,
        Load::Weapon => matches!(
            projectile.weapon,
            WeaponKind::Rocket
                | WeaponKind::HomingMissile
                | WeaponKind::Grenade
                | WeaponKind::FragGrenade
                | WeaponKind::BlessedGrenade
                | WeaponKind::Banana
                | WeaponKind::Airstrike
                | WeaponKind::Napalm
                | WeaponKind::AtomicBomb
        ),
        _ => false,
    }
}

impl Game {
    pub(super) fn step_interceptors(&mut self) {
        self.close_in();
        self.acquire_targets();
    }

    fn close_in(&mut self) {
        let events = &mut self.events;
        self.projectiles.retain_mut(|projectile| {
            let at = projectile.pos.floor();
            let Some(hunt) = &mut projectile.hunted else {
                return true;
            };
            hunt.ticks = hunt.ticks.saturating_sub(1);
            if hunt.ticks > 0 {
                return true;
            }
            events.push(GameEvent::Intercepted {
                x: at.x,
                y: at.y,
                building: hunt.building,
            });
            false
        });
    }

    fn acquire_targets(&mut self) {
        for index in 0..self.projectiles.len() {
            let projectile = &self.projectiles[index];
            if projectile.hunted.is_some() || !is_heavy(projectile) {
                continue;
            }
            let Some(tower) = self.defence_against(projectile) else {
                continue;
            };
            let at = projectile.pos.floor();
            let building = &mut self.buildings[tower];
            building.charges -= 1;
            let id = building.id;
            self.projectiles[index].hunted = Some(Hunt {
                building: id,
                ticks: INTERCEPT_TICKS,
            });
            self.events
                .push(GameEvent::HuntStarted { building: id, at });
        }
    }

    fn defence_against(&self, projectile: &Projectile) -> Option<usize> {
        let at = projectile.pos.floor();
        let attacker = self.camp_of(projectile.owner);
        self.buildings.iter().position(|building| {
            let from = building.center();
            let distance = i64::from(at.x - from.x).pow(2) + i64::from(at.y - from.y).pow(2);
            building.kind == BuildingKind::Interceptor
                && building.hp > 0
                && building.charges > 0
                && self.camp_of(building.owner) != attacker
                && distance <= i64::from(building.radius()).pow(2)
        })
    }

    pub(crate) fn release_orphan_hunts(&mut self) {
        for projectile in &mut self.projectiles {
            if projectile.hunted.is_some_and(|hunt| {
                self.buildings
                    .iter()
                    .all(|building| building.id != hunt.building)
            }) {
                projectile.hunted = None;
            }
        }
    }

    pub(crate) fn hunts_consistent(&self) -> bool {
        self.projectiles
            .iter()
            .filter_map(|projectile| projectile.hunted)
            .all(|hunt| {
                (1..=INTERCEPT_TICKS).contains(&hunt.ticks)
                    && self.buildings.iter().any(|building| {
                        building.id == hunt.building && building.kind == BuildingKind::Interceptor
                    })
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Phase;
    use crate::input::TickInput;
    use crate::projectile::{GirderLean, ProjectileStep};
    use crate::settings::{CrateRate, GameSettings};
    use crate::unit::Facing;
    use sf_core::{FxVec2, IVec2};
    use sf_sim::{Material, World};

    const TOWER: IVec2 = IVec2 { x: 195, y: 87 };

    fn defended() -> Game {
        let mut map = World::new(400, 160, 1);
        for y in 100..160 {
            for x in 0..400 {
                map.place(x, y, Material::Rock);
            }
        }
        let settings = GameSettings {
            units_per_player: 1,
            crates: CrateRate::Off,
            wind: false,
            ..GameSettings::default()
        };
        let spawns = [IVec2 { x: 40, y: 0 }, IVec2 { x: 360, y: 0 }];
        let mut game = Game::with_spawns(settings, 2, &map, 1, &spawns);
        for _ in 0..4000 {
            if game.phase() == Phase::Action {
                break;
            }
            game.step(&TickInput::default());
        }
        game.add_building(BuildingKind::Interceptor, 0, TOWER, Facing::Right)
            .unwrap();
        game.buildings[0].grounded = true;
        game
    }

    fn incoming(weapon: WeaponKind, load: Load, x: i32) -> Projectile {
        Projectile {
            weapon,
            owner: 1,
            pos: FxVec2::from_ints(x, 50),
            vel: FxVec2::ZERO,
            age: 0,
            fuse: Some(1000),
            load,
            homing: None,
            hunted: None,
        }
    }

    fn rocket(x: i32) -> Projectile {
        incoming(WeaponKind::Rocket, Load::Weapon, x)
    }

    fn chased(game: &Game) -> usize {
        game.projectiles
            .iter()
            .filter(|projectile| projectile.hunted.is_some())
            .count()
    }

    #[test]
    fn a_rocket_is_removed_after_the_pursuit() {
        let mut game = defended();
        game.projectiles.push(rocket(200));
        game.step_interceptors();
        assert_eq!(game.buildings[0].charges, 4);
        for _ in 1..INTERCEPT_TICKS {
            game.step_interceptors();
        }
        assert_eq!(game.projectiles.len(), 1);
        game.step_interceptors();
        assert!(game.projectiles.is_empty());
        assert!(game.events.contains(&GameEvent::Intercepted {
            x: 200,
            y: 50,
            building: 0
        }));
    }

    fn advance(game: &mut Game) {
        crate::projectile::step_projectile(&mut game.projectiles[0], &game.world, &game.units, 3);
    }

    #[test]
    fn a_hunted_rocket_crawls_until_it_is_hit() {
        let mut game = defended();
        let mut flying = rocket(180);
        flying.vel = FxVec2::from_ints(4, 0);
        game.projectiles.push(flying);
        game.step_interceptors();
        assert!(game.events.contains(&GameEvent::HuntStarted {
            building: 0,
            at: IVec2 { x: 180, y: 50 }
        }));
        for _ in 0..INTERCEPT_TICKS {
            advance(&mut game);
            assert_eq!(game.projectiles[0].vel, FxVec2::from_ints(4, 0));
            game.step_interceptors();
        }
        assert!(game.projectiles.is_empty());
        assert!(game.events.contains(&GameEvent::Intercepted {
            x: 210,
            y: 50,
            building: 0
        }));
    }

    #[test]
    fn a_freed_target_flies_on() {
        let mut game = defended();
        let mut flying = rocket(180);
        flying.vel = FxVec2::from_ints(4, 0);
        game.projectiles.push(flying);
        game.step_interceptors();
        advance(&mut game);
        assert_eq!(game.projectiles[0].pos.floor().x, 181);
        game.buildings[0].hp = 0;
        game.wreck_buildings();
        advance(&mut game);
        assert!(game.projectiles[0].pos.floor().x >= 185);
        assert!(game.projectiles[0].vel.y > sf_core::Fx::ZERO);
    }

    #[test]
    fn only_heavy_projectiles_are_chased() {
        let mut game = defended();
        game.projectiles = vec![
            incoming(WeaponKind::GrenadeLauncher, Load::Weapon, 190),
            incoming(WeaponKind::MachineGun, Load::Bullet, 191),
            incoming(WeaponKind::FragGrenade, Load::Shard, 192),
            incoming(WeaponKind::Banana, Load::Banana, 193),
            incoming(WeaponKind::Girder, Load::Girder(GirderLean::Flat), 194),
            incoming(WeaponKind::Dynamite, Load::Weapon, 195),
            incoming(WeaponKind::SandBomb, Load::Weapon, 196),
        ];
        game.step_interceptors();
        assert_eq!(chased(&game), 0);
        game.projectiles = vec![incoming(WeaponKind::Rocket, Load::Shell, 200)];
        game.step_interceptors();
        assert_eq!(chased(&game), 1);
    }

    #[test]
    fn the_sixth_projectile_gets_through() {
        let mut game = defended();
        game.projectiles = (0..6).map(|index| rocket(190 + index)).collect();
        game.step_buildings(None);
        assert_eq!(chased(&game), 5);
        assert_eq!(game.buildings.len(), 1);
        for _ in 0..INTERCEPT_TICKS {
            game.step_buildings(None);
        }
        assert_eq!(game.projectiles.len(), 1);
        assert_eq!(game.projectiles[0].hunted, None);
        assert!(game.buildings.is_empty());
    }

    #[test]
    fn two_towers_never_chase_the_same_projectile() {
        let mut game = defended();
        game.add_building(
            BuildingKind::Interceptor,
            0,
            IVec2 { x: 215, y: 87 },
            Facing::Right,
        )
        .unwrap();
        game.projectiles.push(rocket(200));
        game.step_interceptors();
        game.step_interceptors();
        assert_eq!(game.buildings[0].charges + game.buildings[1].charges, 9);
    }

    #[test]
    fn a_wrecked_tower_frees_its_target() {
        let mut game = defended();
        game.projectiles.push(rocket(200));
        game.step_interceptors();
        game.buildings[0].hp = 0;
        game.wreck_buildings();
        assert_eq!(game.projectiles[0].hunted, None);
        assert!(game.hunts_consistent());
        for _ in 0..2 * INTERCEPT_TICKS {
            game.step_interceptors();
        }
        assert_eq!(game.projectiles.len(), 1);
    }

    #[test]
    fn a_hit_before_the_missile_arrives_explodes() {
        let mut game = defended();
        let mut falling = rocket(200);
        falling.pos = FxVec2::from_ints(230, 96);
        falling.vel = FxVec2::from_ints(0, 6);
        falling.fuse = None;
        game.projectiles.push(falling);
        game.step_interceptors();
        assert_eq!(chased(&game), 1);
        let struck = (0..INTERCEPT_TICKS).any(|_| {
            let outcome = crate::projectile::step_projectile(
                &mut game.projectiles[0],
                &game.world,
                &game.units,
                0,
            );
            matches!(outcome, ProjectileStep::Impact(_))
        });
        assert!(struck);
    }

    #[test]
    fn a_bad_hunt_is_refused_on_load() {
        let mut game = defended();
        game.projectiles.push(rocket(200));
        game.step_interceptors();
        assert!(Game::load(&game.save()).is_ok());
        for hunt in [
            Hunt {
                building: 7,
                ticks: 1,
            },
            Hunt {
                building: 0,
                ticks: INTERCEPT_TICKS + 1,
            },
            Hunt {
                building: 0,
                ticks: 0,
            },
        ] {
            let mut bad = Game::load(&game.save()).unwrap();
            bad.projectiles[0].hunted = Some(hunt);
            assert!(Game::load(&bad.save()).is_err(), "{hunt:?}");
        }
    }
}
