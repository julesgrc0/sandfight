use crate::mapgen::generate;
use crate::{Bot, BotLevel, Game, GameSettings, TickInput};

#[derive(Clone, Debug, PartialEq)]
pub struct LaunchStep {
    pub name: String,
    pub millis: f64,
}

pub fn match_start_steps(
    settings: &GameSettings,
    players: usize,
    bots: &[BotLevel],
    seed: u64,
    clock: &mut dyn FnMut() -> f64,
) -> Vec<LaunchStep> {
    let mut steps = Vec::new();
    let mut record = |name: String, started: f64, ended: f64| {
        steps.push(LaunchStep {
            name,
            millis: (ended - started) * 1000.0,
        });
    };
    let started = clock();
    let world = generate(settings, players, seed);
    let ended = clock();
    record("generate".to_string(), started, ended);
    let started = clock();
    let mut game = Game::new(settings.clone(), players, &world, seed);
    let ended = clock();
    record("Game::new".to_string(), started, ended);
    for (index, level) in bots.iter().enumerate() {
        let player = players.saturating_sub(bots.len()) + index;
        let started = clock();
        let bot = Bot::new(player as u8, *level, seed ^ player as u64);
        let ended = clock();
        std::hint::black_box(&bot);
        record(format!("Bot::new {index}"), started, ended);
    }
    let started = clock();
    game.step(&TickInput::default());
    let ended = clock();
    record("first step".to_string(), started, ended);
    steps
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn match_start_steps_are_reported() {
        let mut ticks = 0.0;
        let mut clock = || {
            ticks += 0.001;
            ticks
        };
        let settings = GameSettings::default();
        let steps = match_start_steps(
            &settings,
            3,
            &[BotLevel::Moyen, BotLevel::Fort],
            7,
            &mut clock,
        );
        let names: Vec<&str> = steps.iter().map(|step| step.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "generate",
                "Game::new",
                "Bot::new 0",
                "Bot::new 1",
                "first step"
            ]
        );
        assert!(steps.iter().all(|step| step.millis > 0.0));
    }
}
