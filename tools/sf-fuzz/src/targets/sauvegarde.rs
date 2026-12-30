use super::recording::small_settings;
use super::{kind, label, random_of};
use crate::engine::Target;
use crate::mutate::Rng;
use sf_core::IVec2;
use sf_game::{Buttons, Command, Game, Phase, TickInput, WeaponKind, mapgen};

const TICKS: u32 = 120;
const BUILT_SEED: u64 = 3;
const TURN_LIMIT: u32 = 2_000;
const BUILD_OFFSETS: [i32; 4] = [24, 24, -24, -24];
const BUILD_RISE: i32 = -16;
const BUILDINGS: [WeaponKind; 4] = [
    WeaponKind::Turret,
    WeaponKind::Interceptor,
    WeaponKind::Tesla,
    WeaponKind::Fan,
];

pub fn target() -> Target {
    Target {
        name: "sauvegarde",
        corpus,
        run,
    }
}

fn built_match() -> Vec<u8> {
    let mut settings = small_settings();
    for weapon in BUILDINGS {
        settings.ammo[weapon.index()] = -1;
    }
    let world = mapgen::generate(&settings, 2, BUILT_SEED);
    let mut game = Game::new(settings, 2, &world, BUILT_SEED);
    for (weapon, offset) in BUILDINGS.into_iter().zip(BUILD_OFFSETS) {
        for _ in 0..TURN_LIMIT {
            if game.phase() == Phase::Action {
                break;
            }
            game.step(&TickInput::default());
        }
        let Some(builder) = game
            .active_unit()
            .and_then(|id| game.units().iter().find(|unit| unit.id == id))
        else {
            break;
        };
        let at = builder.center();
        game.step(&TickInput {
            buttons: Buttons::empty(),
            commands: vec![
                Command::SelectWeapon(weapon),
                Command::SetTarget(IVec2 {
                    x: at.x + offset,
                    y: at.y + BUILD_RISE,
                }),
            ],
        });
        game.step(&TickInput {
            buttons: Buttons::FIRE,
            commands: Vec::new(),
        });
        for _ in 0..TICKS {
            game.step(&TickInput::default());
        }
        game.step(&TickInput {
            buttons: Buttons::empty(),
            commands: vec![Command::SkipTurn],
        });
    }
    game.save()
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
    corpus.push(built_match());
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_corpus_holds_a_match_with_buildings() {
        let saved = corpus().pop().expect("built match");
        let game = Game::load(&saved).expect("loadable match");
        let kinds: Vec<_> = game
            .buildings()
            .iter()
            .map(|building| building.kind)
            .collect();
        assert_eq!(kinds.len(), BUILDINGS.len(), "{kinds:?}");
    }
}
