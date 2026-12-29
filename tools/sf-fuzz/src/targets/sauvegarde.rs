use super::recording::small_settings;
use super::{kind, label, random_of};
use crate::engine::Target;
use crate::mutate::Rng;
use sf_core::IVec2;
use sf_game::{Buttons, Command, Game, TickInput, WeaponKind, mapgen};

const TICKS: u32 = 120;

pub fn target() -> Target {
    Target {
        name: "sauvegarde",
        corpus,
        run,
    }
}

fn corpus() -> Vec<Vec<u8>> {
    let mut corpus = Vec::new();
    for seed in [1, 2] {
        let settings = small_settings();
        let world = mapgen::generate(&settings, 2, seed);
        let mut game = Game::new(settings, 2, &world, seed);
        corpus.push(game.save());
        for _ in 0..40 {
            game.step(&TickInput::default());
        }
        corpus.push(game.save());
    }
    corpus
}

pub fn random_input(rng: &mut Rng) -> TickInput {
    let mut commands = Vec::new();
    match rng.below(6) {
        0 => commands.push(Command::SelectWeapon(
            WeaponKind::ALL[rng.below(WeaponKind::ALL.len())],
        )),
        1 => commands.push(Command::SetFuse(rng.byte())),
        2 => commands.push(Command::SetTarget(IVec2 {
            x: rng.next() as i32,
            y: rng.next() as i32,
        })),
        3 => commands.push(Command::SkipTurn),
        _ => {}
    }
    TickInput {
        buttons: Buttons::from_bits_truncate(rng.next() as u16),
        commands,
    }
}

fn run(input: &[u8]) -> u64 {
    match Game::load(input) {
        Err(error) => label(&kind(&error)),
        Ok(mut game) => {
            let mut rng = random_of(input);
            for _ in 0..TICKS {
                game.step(&random_input(&mut rng));
            }
            label(&format!("ok:{}", kind(&game.phase())))
        }
    }
}
