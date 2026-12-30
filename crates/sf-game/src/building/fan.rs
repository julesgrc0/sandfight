use super::{Building, BuildingKind};
use crate::tuning::{WIND_MACHINE_BAND, WIND_MACHINE_REACH};
use crate::unit::Facing;
use sf_core::{IRect, IVec2};
use sf_sim::World;

impl Building {
    pub fn wind_zone(&self, world: &World) -> IRect {
        let (rect, side) = (self.rect(), self.facing.sign());
        let mouth = match self.facing {
            Facing::Right => rect.max_x + 1,
            Facing::Left => rect.min_x - 1,
        };
        let top = self.center().y - WIND_MACHINE_BAND;
        let bottom = self.center().y + WIND_MACHINE_BAND;
        let open = (0..WIND_MACHINE_REACH)
            .map(|step| mouth + side * step)
            .take_while(|&x| {
                (0..world.width()).contains(&x)
                    && !(top..=bottom).all(|y| stops_the_wind(world, x, y))
            })
            .count() as i32;
        if open == 0 {
            return IRect::EMPTY;
        }
        let end = mouth + side * (open - 1);
        IRect::new(mouth.min(end), top, mouth.max(end), bottom)
    }
}

fn stops_the_wind(world: &World, x: i32, y: i32) -> bool {
    y >= world.height() || (y >= 0 && world.is_blocking(x, y))
}

pub(crate) fn gust_at(buildings: &[Building], world: &World, at: IVec2) -> i32 {
    buildings
        .iter()
        .filter(|building| building.kind == BuildingKind::Fan && building.hp > 0)
        .filter(|fan| {
            (at.x - fan.center().x).abs() <= fan.radius() + fan.rect().width()
                && (at.y - fan.center().y).abs() <= WIND_MACHINE_BAND
        })
        .filter(|fan| fan.wind_zone(world).contains(at.x, at.y))
        .map(|fan| fan.facing.sign())
        .sum()
}

#[cfg(test)]
mod tests {
    use super::super::BuildingKind;
    use crate::bot_terrain::Environment;
    use crate::game::{Game, Phase};
    use crate::input::{Buttons, Command, TickInput};
    use crate::projectile::{Load, Projectile, Surroundings, step_projectile_among};
    use crate::settings::{CrateRate, GameSettings};
    use crate::tuning::{PROJECTILE_MAX_SPEED, WIND_MACHINE_REACH};
    use crate::unit::{Facing, Motion};
    use crate::weapon::WeaponKind;
    use sf_core::{Fx, FxVec2, IRect, IVec2};
    use sf_sim::{Material, World};

    const GROUND: i32 = 100;
    const FAN_X: i32 = 150;
    const MOUTH: i32 = FAN_X + 6;

    fn map(walls: &[IRect]) -> World {
        let mut map = World::new(400, 160, 1);
        for y in GROUND..160 {
            for x in 0..400 {
                map.place(x, y, Material::Rock);
            }
        }
        for wall in walls {
            for y in wall.min_y..=wall.max_y {
                for x in wall.min_x..=wall.max_x {
                    map.place(x, y, Material::Rock);
                }
            }
        }
        map
    }

    fn arena(walls: &[IRect], unit_x: i32) -> Game {
        let settings = GameSettings {
            units_per_player: 1,
            crates: CrateRate::Off,
            wind: false,
            ..GameSettings::default()
        };
        let spawns = [IVec2 { x: unit_x, y: 0 }, IVec2 { x: 370, y: 0 }];
        let mut game = Game::with_spawns(settings, 2, &map(walls), 1, &spawns);
        for _ in 0..4000 {
            if game.phase() == Phase::Action {
                break;
            }
            game.step(&TickInput::default());
        }
        game
    }

    fn blowing(mut game: Game, facing: Facing) -> Game {
        let site = BuildingKind::Fan.site(IVec2 {
            x: FAN_X,
            y: GROUND - 1,
        });
        let top_left = IVec2 {
            x: site.min_x,
            y: site.min_y,
        };
        game.add_building(BuildingKind::Fan, 0, top_left, facing)
            .unwrap();
        game
    }

    fn shot(x: i32, speed: i32) -> Projectile {
        Projectile {
            weapon: WeaponKind::Rocket,
            owner: 1,
            pos: FxVec2::from_ints(x, 90),
            vel: FxVec2::new(Fx::from_int(speed), Fx::ZERO),
            age: 0,
            fuse: None,
            load: Load::Weapon,
            homing: None,
            hunted: None,
        }
    }

    fn flown(game: &Game, mut projectile: Projectile, ticks: u32) -> Projectile {
        let around = Surroundings {
            buildings: game.buildings(),
            ..Surroundings::open(game.world(), &[], 0)
        };
        for _ in 0..ticks {
            step_projectile_among(&mut projectile, &around);
        }
        projectile
    }

    #[test]
    fn an_enemy_rocket_is_sent_back() {
        let game = blowing(arena(&[], 40), Facing::Right);
        let back = flown(&game, shot(MOUTH + 40, -2), 12);
        assert_eq!(back.vel.x, Fx::ONE);
    }

    #[test]
    fn a_friendly_rocket_flies_farther_and_stays_under_the_cap() {
        let calm = arena(&[], 40);
        let alone = flown(&calm, shot(MOUTH + 1, 2), 8);
        let game = blowing(calm, Facing::Right);
        let carried = flown(&game, shot(MOUTH + 1, 2), 8);
        assert!(carried.pos.x > alone.pos.x);
        assert_eq!(
            flown(&game, shot(MOUTH + 1, 8), 1).vel.x,
            PROJECTILE_MAX_SPEED
        );
    }

    #[test]
    fn bullets_and_projectiles_out_of_the_zone_are_left_alone() {
        let game = blowing(arena(&[], 40), Facing::Right);
        let bullet = Projectile {
            load: Load::Bullet,
            ..shot(MOUTH + 1, 2)
        };
        assert_eq!(flown(&game, bullet, 3).vel.x, Fx::from_int(2));
        assert_eq!(flown(&game, shot(FAN_X - 40, 2), 3).vel.x, Fx::from_int(2));
        assert_eq!(flown(&game, shot(MOUTH + 80, 2), 3).vel.x, Fx::from_int(2));
    }

    #[test]
    fn the_zone_spans_its_reach_on_the_side_it_faces() {
        let right = blowing(arena(&[], 40), Facing::Right);
        let zone = right.buildings()[0].wind_zone(right.world());
        assert_eq!(
            zone,
            IRect::new(MOUTH, 83, MOUTH + WIND_MACHINE_REACH - 1, 103)
        );
        let left = blowing(arena(&[], 40), Facing::Left);
        let zone = left.buildings()[0].wind_zone(left.world());
        assert_eq!(
            zone,
            IRect::new(FAN_X - 7 - WIND_MACHINE_REACH + 1, 83, FAN_X - 7, 103)
        );
    }

    #[test]
    fn a_full_wall_cuts_the_wind_and_a_low_one_does_not() {
        let tall = blowing(arena(&[IRect::new(180, 60, 182, 99)], 40), Facing::Right);
        assert_eq!(tall.buildings()[0].wind_zone(tall.world()).max_x, 179);
        assert_eq!(flown(&tall, shot(200, 2), 3).vel.x, Fx::from_int(2));
        let low = blowing(arena(&[IRect::new(180, 90, 182, 99)], 40), Facing::Right);
        let zone = low.buildings()[0].wind_zone(low.world());
        assert_eq!(zone.max_x, MOUTH + WIND_MACHINE_REACH - 1);
    }

    #[test]
    fn a_bot_foresees_the_wind_on_an_incoming_grenade() {
        let lands = |game: &Game| {
            let grenade = Projectile {
                weapon: WeaponKind::Grenade,
                fuse: Some(60),
                ..shot(MOUTH + 40, -1)
            };
            let threats = Environment::new(game, game.world()).predicted_threats(&[grenade], 600);
            threats[0].at.x
        };
        let calm = arena(&[], 40);
        let alone = lands(&calm);
        assert!(lands(&blowing(calm, Facing::Right)) > alone + 40);
    }

    fn jump_from(mut game: Game) -> i32 {
        for _ in 0..4000 {
            if game.phase() == Phase::Action && game.active_unit() == Some(0) {
                break;
            }
            let commands = if game.phase() == Phase::Action {
                vec![Command::SkipTurn]
            } else {
                Vec::new()
            };
            game.step(&TickInput {
                buttons: Buttons::empty(),
                commands,
            });
        }
        assert_eq!(game.active_unit(), Some(0));
        game.units[0].facing = Facing::Right;
        let start = game.units()[0].rect().min_x;
        game.step(&TickInput {
            buttons: Buttons::JUMP,
            commands: Vec::new(),
        });
        for _ in 0..300 {
            game.step(&TickInput::default());
        }
        assert_eq!(game.units()[0].motion, Motion::Grounded);
        game.units()[0].rect().min_x - start
    }

    #[test]
    fn a_jump_in_the_wind_goes_farther() {
        let calm = jump_from(arena(&[], MOUTH + 2));
        let carried = jump_from(blowing(arena(&[], MOUTH + 2), Facing::Right));
        assert!(carried >= calm + 10, "{carried} {calm}");
    }

    #[test]
    fn a_standing_unit_does_not_move() {
        let mut game = blowing(arena(&[], MOUTH + 10), Facing::Right);
        let before = game.units()[0].pos;
        for _ in 0..200 {
            game.step(&TickInput::default());
        }
        assert_eq!(game.units()[0].pos, before);
    }

    #[test]
    fn a_parachute_pressed_against_a_wall_still_lands() {
        let wall = IRect::new(100, 40, 110, 99);
        let mut game = blowing(arena(&[wall], 40), Facing::Left);
        game.units[0].pos = FxVec2::from_ints(111, 70);
        game.units[0].motion = Motion::Parachute;
        for _ in 0..400 {
            game.step(&TickInput::default());
        }
        assert_eq!(game.units()[0].motion, Motion::Grounded);
    }
}
