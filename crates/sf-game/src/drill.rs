use crate::event::GameEvent;
use crate::game::{Game, Phase};
use crate::input::Buttons;
use crate::settings::GameSettings;
use crate::tuning::{DRILL_GRIP, DRILL_MIN_TICKS, DRILL_TICKS_PER_CELL, GRAVITY, MAX_FALL_SPEED};
use crate::unit::{Facing, Motion};
use serde::{Deserialize, Serialize};
use sf_core::{Fx, FxVec2, IRect};
use sf_sim::{Material, World};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Drill {
    pub unit: u8,
    pub dx: i8,
    pub dy: i8,
}

fn cells(rect: IRect) -> impl Iterator<Item = (i32, i32)> {
    (rect.min_y..=rect.max_y).flat_map(move |y| (rect.min_x..=rect.max_x).map(move |x| (x, y)))
}

fn offset(rect: IRect, dx: i32, dy: i32) -> IRect {
    IRect::new(
        rect.min_x + dx,
        rect.min_y + dy,
        rect.max_x + dx,
        rect.max_y + dy,
    )
}

fn has_grip(world: &World, rect: IRect) -> bool {
    cells(rect.expand(DRILL_GRIP)).any(|(x, y)| world.in_bounds(x, y) && world.is_blocking(x, y))
}

fn can_drill_into(world: &World, rect: IRect) -> bool {
    cells(rect).all(|(x, y)| world.in_bounds(x, y) && world.material(x, y) != Material::Bedrock)
}

impl Game {
    pub(crate) fn start_drill(&mut self, index: usize) {
        let remaining = self.phase_ticks_left();
        self.release_rope();
        let driller = &mut self.units[index];
        driller.motion = Motion::Drilling;
        driller.vel = FxVec2::ZERO;
        let unit = driller.id;
        self.drill = Some(Drill { unit, dx: 0, dy: 0 });
        self.events.push(GameEvent::DrillStarted { unit });
        self.finish_shot(index, self.selected_weapon);
        self.phase_limit = remaining.max(DRILL_MIN_TICKS);
    }

    pub(crate) fn stop_drill(&mut self) {
        let Some(drill) = self.drill.take() else {
            return;
        };
        let unit = &mut self.units[usize::from(drill.unit)];
        if unit.motion == Motion::Drilling {
            unit.motion = Motion::Airborne;
            unit.vel = FxVec2::ZERO;
        }
        if self.phase == Phase::Retreat {
            let retreat = GameSettings::ticks(self.settings.retreat_seconds);
            self.phase_limit = self.phase_limit.min(self.phase_elapsed + retreat);
        }
    }

    pub(crate) fn step_drill(&mut self, buttons: Buttons) {
        let Some(mut drill) = self.drill else {
            return;
        };
        if self.phase_elapsed > 0
            && (self.pressed(buttons, Buttons::FIRE) || self.pressed(buttons, Buttons::JUMP))
        {
            self.stop_drill();
            return;
        }
        let index = usize::from(drill.unit);
        let unit = &self.units[index];
        if !unit.alive || unit.motion != Motion::Drilling {
            return;
        }
        let rect = unit.rect();
        self.dig(rect);
        if !has_grip(&self.world, rect) {
            self.drop_driller(index);
            return;
        }
        self.units[index].vel = FxVec2::ZERO;
        if self.phase_elapsed.is_multiple_of(DRILL_TICKS_PER_CELL) {
            let axis = |positive, negative| {
                i8::from(buttons.contains(positive)) - i8::from(buttons.contains(negative))
            };
            drill.dx = axis(Buttons::RIGHT, Buttons::LEFT);
            drill.dy = axis(Buttons::DOWN, Buttons::UP);
            self.drill = Some(drill);
            self.advance_drill(index, drill);
        }
    }

    fn advance_drill(&mut self, index: usize, drill: Drill) {
        let (dx, dy) = (i32::from(drill.dx), i32::from(drill.dy));
        let rect = self.units[index].rect();
        let target = [(dx, dy), (dx, 0), (0, dy)]
            .into_iter()
            .filter(|&step| step != (0, 0))
            .map(|(x, y)| offset(rect, x, y))
            .find(|&target| can_drill_into(&self.world, target));
        let Some(target) = target else {
            return;
        };
        self.dig(target.expand(1));
        let unit = &mut self.units[index];
        unit.pos = FxVec2::from_ints(target.min_x, target.min_y);
        match dx.signum() {
            -1 => unit.facing = Facing::Left,
            1 => unit.facing = Facing::Right,
            _ => {}
        }
    }

    fn drop_driller(&mut self, index: usize) {
        let unit = &mut self.units[index];
        unit.vel.y = (unit.vel.y + GRAVITY).min(MAX_FALL_SPEED);
        let target = unit.pos.y + unit.vel.y;
        let start = unit.rect();
        let mut rect = start;
        while rect.min_y < target.floor() {
            let below = offset(rect, 0, 1);
            if self.world.rect_blocked(below) {
                break;
            }
            rect = below;
            if has_grip(&self.world, rect) {
                break;
            }
        }
        let stopped = rect.min_y < target.floor() || has_grip(&self.world, rect);
        unit.pos.y = if stopped {
            Fx::from_int(rect.min_y)
        } else {
            target
        };
    }

    fn dig(&mut self, rect: IRect) {
        for (x, y) in cells(rect) {
            if self.world.in_bounds(x, y)
                && self.world.is_blocking(x, y)
                && self.world.material(x, y) != Material::Bedrock
            {
                self.world.place(x, y, Material::Empty);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::event::GameEvent;
    use crate::input::{Buttons, Command, TickInput};
    use crate::projectile::Projectile;
    use crate::{DevCommand, Game, GameSettings, Motion, Phase, WeaponKind};
    use sf_core::{FxVec2, IVec2};
    use sf_sim::{Material, World};

    fn held(buttons: Buttons) -> TickInput {
        TickInput {
            buttons,
            commands: Vec::new(),
        }
    }

    fn drilling_duel() -> Game {
        let mut map = World::new(480, 270, 11);
        for y in 200..270 {
            for x in 0..480 {
                map.place(x, y, Material::Rock);
            }
        }
        let settings = GameSettings {
            units_per_player: 1,
            wind: false,
            ..GameSettings::default()
        };
        let spawns = [IVec2 { x: 225, y: 0 }, IVec2 { x: 315, y: 0 }];
        let mut game = Game::with_spawns(settings, 2, &map, 1, &spawns);
        for _ in 0..5000 {
            if game.phase() == Phase::Action {
                break;
            }
            game.step(&TickInput::default());
        }
        game.step(&TickInput {
            buttons: Buttons::empty(),
            commands: vec![Command::SelectWeapon(WeaponKind::Drill)],
        });
        game.step(&held(Buttons::FIRE));
        assert!(game.drill().is_some());
        game
    }

    #[test]
    fn an_explosion_stops_the_drill() {
        let mut game = drilling_duel();
        for _ in 0..40 {
            game.step(&held(Buttons::DOWN));
        }
        let id = usize::from(game.drill().expect("drill").unit);
        let center = game.units[id].center();
        game.projectiles.push(Projectile {
            weapon: WeaponKind::Dynamite,
            owner: 0,
            pos: FxVec2::from_ints(center.x + 6, center.y),
            vel: FxVec2::ZERO,
            age: 0,
            fuse: Some(1),
            shard: false,
        });
        game.drain_events();
        for _ in 0..5 {
            game.step(&TickInput::default());
            let exploded = game
                .drain_events()
                .iter()
                .any(|event| matches!(event, GameEvent::Explosion { .. }));
            if exploded {
                assert!(game.drill().is_none());
                assert_ne!(game.units[id].motion, Motion::Drilling);
                assert!(Game::load(&game.save()).is_ok());
                return;
            }
        }
        panic!("no explosion");
    }

    fn assert_released(game: &Game, id: usize) {
        assert!(game.drill().is_none());
        assert_ne!(game.units[id].motion, Motion::Drilling);
        assert!(Game::load(&game.save()).is_ok());
    }

    #[test]
    fn a_forfeit_releases_the_driller() {
        let mut game = drilling_duel();
        let id = usize::from(game.drill().expect("drill").unit);
        let player = game.units[id].player;
        game.forfeit(player);
        assert_eq!(game.phase(), Phase::Resolve);
        assert_released(&game, id);
    }

    #[test]
    fn a_dying_driller_releases_the_drill() {
        let mut game = drilling_duel();
        let id = usize::from(game.drill().expect("drill").unit);
        game.units[id].hp = 1;
        game.units[id].burning_ticks = 60;
        for _ in 0..20 {
            if !game.units[id].alive {
                break;
            }
            game.step(&TickInput::default());
        }
        assert!(!game.units[id].alive);
        assert_released(&game, id);
        let retreat = GameSettings::ticks(game.settings().retreat_seconds);
        assert!(game.phase_ticks_left() <= retreat);
    }

    #[test]
    fn a_dev_explosion_releases_the_drill() {
        let mut game = drilling_duel();
        let id = usize::from(game.drill().expect("drill").unit);
        let at = game.units[id].center();
        game.apply_dev(DevCommand::Explode { at, radius: 4 });
        assert_released(&game, id);
    }
}
