use crate::support::{calm_settings, flat_map, idle};
use sf_core::StateHasher;
use sf_game::mapgen::generate;
use sf_game::stress::settings;
use sf_game::{Game, MapSize};

const SEED: u64 = 1;

fn fingerprint(bytes: &[u8]) -> u64 {
    let mut hasher = StateHasher::new();
    hasher.write_bytes(bytes);
    hasher.finish()
}

fn played(mut game: Game, ticks: u32) -> Game {
    for _ in 0..ticks {
        game.step(&idle());
    }
    game
}

#[test]
fn a_generated_medium_match_saves_the_same_bytes() {
    let settings = settings(MapSize::Medium);
    let world = generate(&settings, 4, SEED);
    let game = played(Game::new(settings, 4, &world, SEED), 400);
    let bytes = game.save();
    assert_eq!(
        (bytes.len(), fingerprint(&bytes)),
        (564934, 14480718642148706525)
    );
}

#[test]
fn a_flat_two_player_match_saves_the_same_bytes() {
    let game = played(Game::new(calm_settings(), 2, &flat_map(), SEED), 200);
    let bytes = game.save();
    assert_eq!(
        (bytes.len(), fingerprint(&bytes)),
        (254220, 14419057026365559043)
    );
}
