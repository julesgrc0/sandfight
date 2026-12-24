use crate::setup::Seat;
use sf_game::{Game, Phase};

pub const RATES: [u32; 4] = [1, 2, 3, 4];
const FRAME_BUDGET_SECONDS: f64 = 0.012;

#[derive(Default)]
pub struct FastForward {
    offered: bool,
    chosen: Option<u32>,
}

impl FastForward {
    pub fn offered(game: &Game, seats: &[Seat], online: bool) -> bool {
        let human = |player: u8| matches!(seats.get(usize::from(player)), Some(Seat::Human));
        !online
            && game.phase() != Phase::MatchOver
            && !game.units().is_empty()
            && !game
                .units()
                .iter()
                .any(|unit| unit.alive && human(unit.player))
    }

    pub fn update(&mut self, offered: bool) {
        self.offered = offered;
        if !offered {
            self.chosen = None;
        }
    }

    pub fn choose(&mut self, rate: u32) {
        if self.offered && RATES.contains(&rate) {
            self.chosen = Some(rate);
        }
    }

    pub fn step(&mut self, direction: i32) {
        let current = RATES
            .iter()
            .position(|&rate| rate == self.chosen())
            .unwrap_or(0);
        let next = (current as i32 + direction.signum()).clamp(0, RATES.len() as i32 - 1);
        self.choose(RATES[next as usize]);
    }

    pub fn rate(&self, phase: Phase) -> u32 {
        if phase == Phase::TimeChoice {
            1
        } else {
            self.chosen()
        }
    }

    pub fn chosen(&self) -> u32 {
        self.chosen.unwrap_or(1)
    }
}

pub fn out_of_budget(rate: u32, elapsed_seconds: f64, phase: Phase) -> bool {
    rate > 1 && (elapsed_seconds > FRAME_BUDGET_SECONDS || phase == Phase::TimeChoice)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controls::BattleControls;
    use crate::input::{FrameInput, Key};
    use crate::setup::Seat;
    use crate::spectator::{BarHit, bar_layout};
    use crate::test_game::{arena, game_in_action, game_in_time_choice};
    use sf_core::IVec2;
    use sf_game::{BotLevel, Game, GameSettings, Phase, TickInput};

    const BOT: Seat = Seat::Bot(BotLevel::Moyen);

    fn bots_remain() -> Game {
        let mut game = game_in_action();
        game.forfeit(0);
        game
    }

    fn pressed(key: Key) -> FrameInput {
        FrameInput {
            pressed: vec![key],
            ..FrameInput::default()
        }
    }

    #[test]
    fn speed_is_offered_once_only_bots_remain() {
        let seats = [Seat::Human, BOT];
        assert!(FastForward::offered(&bots_remain(), &seats, false));
        assert!(FastForward::offered(&game_in_action(), &[BOT, BOT], false));
    }

    #[test]
    fn speed_is_never_offered_online_or_while_a_human_lives() {
        let seats = [Seat::Human, BOT];
        assert!(!FastForward::offered(&game_in_action(), &seats, false));
        assert!(!FastForward::offered(&bots_remain(), &seats, true));
        assert!(!FastForward::offered(&game_in_action(), &[BOT, BOT], true));
    }

    #[test]
    fn speeds_need_a_match_left_to_bots() {
        let spawns: Vec<IVec2> = [30, 60, 100, 130]
            .into_iter()
            .map(|x| IVec2 { x, y: 60 })
            .collect();
        let settings = GameSettings {
            rounds_to_win: 1,
            units_per_player: 1,
            ..GameSettings::default()
        };
        let mut game = Game::with_spawns(settings, 4, &arena(), 1, &spawns);
        let idle = TickInput::default();
        for _ in 0..5000 {
            if game.phase() == Phase::Action {
                break;
            }
            game.step(&idle);
        }
        let one = [Seat::Human, BOT, BOT, BOT];
        let two = [Seat::Human, Seat::Human, BOT, BOT];
        assert!(!FastForward::offered(&game, &one, false));
        game.forfeit(0);
        assert!(FastForward::offered(&game, &one, false));
        assert!(!FastForward::offered(&game, &one, true));
        assert!(!FastForward::offered(&game, &two, false));
        game.forfeit(2);
        game.forfeit(3);
        for _ in 0..5000 {
            if game.phase() == Phase::MatchOver {
                break;
            }
            game.step(&idle);
        }
        assert_eq!(game.phase(), Phase::MatchOver);
        assert!(!FastForward::offered(&game, &one, false));
        let screen = (844, 390);
        let bar = bar_layout(screen, 2);
        for x in 0..screen.0 {
            for y in 0..screen.1 {
                assert!(!matches!(
                    bar.hit((x as f32, y as f32)),
                    Some(BarHit::Speed(_))
                ));
            }
        }
    }

    #[test]
    fn speed_is_not_offered_before_the_drop_or_after_the_match() {
        let settings = GameSettings {
            rounds_to_win: 1,
            ..GameSettings::default()
        };
        let spawns = [
            IVec2 { x: 30, y: 60 },
            IVec2 { x: 50, y: 60 },
            IVec2 { x: 100, y: 60 },
            IVec2 { x: 120, y: 60 },
        ];
        let mut game = Game::with_spawns(settings, 2, &arena(), 1, &spawns);
        assert!(!FastForward::offered(&game, &[BOT, BOT], false));
        let idle = TickInput::default();
        for _ in 0..5000 {
            if game.phase() == Phase::Action {
                break;
            }
            game.step(&idle);
        }
        game.forfeit(0);
        for _ in 0..5000 {
            if game.phase() == Phase::MatchOver {
                break;
            }
            game.step(&idle);
        }
        assert_eq!(game.phase(), Phase::MatchOver);
        assert!(!FastForward::offered(&game, &[BOT, BOT], false));
    }

    #[test]
    fn the_speed_falls_back_when_no_longer_offered() {
        let mut fast = FastForward::default();
        assert_eq!(fast.chosen(), 1);
        fast.update(true);
        fast.choose(4);
        fast.update(true);
        assert_eq!(fast.chosen(), 4);
        fast.update(false);
        assert_eq!(fast.chosen(), 1);
        fast.update(true);
        assert_eq!(fast.rate(Phase::Action), 1);
    }

    #[test]
    fn choosing_a_future_stays_at_normal_speed() {
        let mut fast = FastForward::default();
        fast.update(true);
        fast.choose(3);
        assert_eq!(fast.rate(game_in_time_choice().phase()), 1);
        assert_eq!(fast.chosen(), 3);
        assert_eq!(fast.rate(Phase::Action), 3);
    }

    #[test]
    fn stepping_stays_within_the_offered_rates() {
        let mut fast = FastForward::default();
        fast.update(true);
        fast.step(-1);
        assert_eq!(fast.chosen(), 1);
        for _ in 0..10 {
            fast.step(1);
        }
        assert_eq!(fast.chosen(), 4);
        fast.step(-1);
        assert_eq!(fast.chosen(), 3);
        fast.step(0);
        fast.choose(5);
        fast.choose(0);
        assert_eq!(fast.chosen(), 3);
    }

    #[test]
    fn speed_keys_choose_and_step_the_speed() {
        let controls = BattleControls::default();
        assert_eq!(controls.speed_choice(&pressed(Key::Num3)), Some(3));
        assert_eq!(controls.speed_choice(&pressed(Key::Num5)), None);
        assert_eq!(controls.speed_step(&pressed(Key::Up)), 1);
        assert_eq!(controls.speed_step(&pressed(Key::Down)), -1);
        assert_eq!(controls.speed_step(&FrameInput::default()), 0);
    }

    #[test]
    fn speed_keys_are_ignored_when_not_offered() {
        let controls = BattleControls::default();
        let mut fast = FastForward::default();
        fast.update(false);
        if let Some(rate) = controls.speed_choice(&pressed(Key::Num4)) {
            fast.choose(rate);
        }
        fast.step(controls.speed_step(&pressed(Key::Up)));
        assert_eq!(fast.chosen(), 1);
    }

    #[test]
    fn only_accelerated_frames_give_up_after_their_budget() {
        assert!(!out_of_budget(1, 0.5, Phase::Action));
        assert!(!out_of_budget(4, 0.011, Phase::Action));
        assert!(out_of_budget(2, 0.013, Phase::Action));
    }

    #[test]
    fn an_accelerated_frame_stops_once_a_future_must_be_chosen() {
        let phase = game_in_time_choice().phase();
        assert!(out_of_budget(4, 0.0, phase));
        assert!(!out_of_budget(1, 0.0, phase));
    }
}
