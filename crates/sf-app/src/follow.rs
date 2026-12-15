use sf_game::Game;

const MAX_STEP: i32 = 8;

pub struct Follow {
    pub focus: (i32, i32),
    started: bool,
}

impl Default for Follow {
    fn default() -> Follow {
        Follow::new()
    }
}

fn approach(current: i32, target: i32) -> i32 {
    current + (target - current).clamp(-MAX_STEP, MAX_STEP)
}

fn target_cell(game: &Game) -> (i32, i32) {
    if let Some(projectile) = game.projectiles().last() {
        let cell = projectile.pos.floor();
        return (cell.x, cell.y);
    }
    if let Some(unit) = game
        .active_unit()
        .and_then(|id| game.units().get(usize::from(id)))
    {
        let center = unit.center();
        return (center.x, center.y);
    }
    (game.world().width() / 2, game.world().height() / 2)
}

impl Follow {
    pub fn new() -> Follow {
        Follow {
            focus: (0, 0),
            started: false,
        }
    }

    pub fn update(&mut self, game: &Game, manual_pan: bool) -> (i32, i32) {
        if manual_pan {
            return self.focus;
        }
        let target = target_cell(game);
        if self.started {
            self.focus = (
                approach(self.focus.0, target.0),
                approach(self.focus.1, target.1),
            );
        } else {
            self.focus = target;
            self.started = true;
        }
        self.focus
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_game::game_in_action;
    use sf_game::{Buttons, TickInput};

    fn fire_until_projectile(game: &mut Game) {
        let hold = TickInput {
            buttons: Buttons::FIRE,
            commands: Vec::new(),
        };
        for _ in 0..30 {
            game.step(&hold);
        }
        for _ in 0..30 {
            game.step(&TickInput::default());
            if !game.projectiles().is_empty() {
                return;
            }
        }
    }

    #[test]
    fn follow_prefers_projectiles_and_moves_gradually() {
        let mut game = game_in_action();
        let unit = game.units()[usize::from(game.active_unit().unwrap())].center();
        let mut follow = Follow::new();
        assert_eq!(follow.update(&game, false), (unit.x, unit.y));
        fire_until_projectile(&mut game);
        let projectile = game.projectiles().last().expect("projectile").pos.floor();
        let before = follow.focus;
        let after = follow.update(&game, false);
        assert!((after.0 - before.0).abs() <= MAX_STEP);
        assert!((after.1 - before.1).abs() <= MAX_STEP);
        let distance = |focus: (i32, i32)| {
            (focus.0 - projectile.x)
                .abs()
                .max((focus.1 - projectile.y).abs())
        };
        assert!(distance(after) <= distance(before));
        let mut focus = after;
        for _ in 0..200 {
            focus = follow.update(&game, false);
        }
        assert_eq!(focus, (projectile.x, projectile.y));
    }

    #[test]
    fn manual_pan_suspends_follow() {
        let mut game = game_in_action();
        let mut follow = Follow::new();
        follow.update(&game, false);
        let held = follow.focus;
        fire_until_projectile(&mut game);
        assert_eq!(follow.update(&game, true), held);
        assert_eq!(follow.focus, held);
    }

    #[test]
    fn follow_falls_back_to_the_map_center() {
        let game = Game::new(
            sf_game::GameSettings::default(),
            2,
            &crate::test_game::arena(),
            1,
        );
        let mut follow = Follow::new();
        assert_eq!(follow.update(&game, false), (80, 45));
    }
}
