use crate::support::{calm_settings, held, to_phase};
use sf_core::IVec2;
use sf_game::{
    Bot, BotLevel, Brains, Buttons, Game, GameSettings, Personality, Phase, TickInput, WeaponKind,
};
use sf_sim::World;
use std::sync::Arc;

pub fn active_player(game: &Game) -> u8 {
    game.active_player().expect("active player")
}

pub fn ammo_of(entries: &[(WeaponKind, i8)]) -> [i8; WeaponKind::COUNT] {
    let mut ammo = [0; WeaponKind::COUNT];
    for &(weapon, count) in entries {
        ammo[weapon.index()] = count;
    }
    ammo
}

pub const REFERENCE: &str = include_str!("../../data/bots-reference.json");

pub fn reference_brains() -> Arc<Brains> {
    Arc::new(Brains::parse(REFERENCE).expect("reference brains"))
}

pub fn reference_bots_of(levels: &[BotLevel], seed: u64) -> Vec<Bot> {
    let brains = reference_brains();
    bots_of(levels, seed)
        .into_iter()
        .map(|bot| bot.with_brains(brains.clone()))
        .collect()
}

pub fn bots_of(levels: &[BotLevel], seed: u64) -> Vec<Bot> {
    levels
        .iter()
        .enumerate()
        .map(|(player, &level)| {
            Bot::new(player as u8, level, seed + player as u64)
                .with_personality(Personality::Artilleur)
        })
        .collect()
}

pub fn bot_input(bots: &mut [Bot], game: &Game) -> TickInput {
    match game.active_player() {
        Some(player) => bots[usize::from(player)].input(game),
        None => held(Buttons::empty()),
    }
}

pub fn scenario(
    map: &World,
    spawns: &[IVec2],
    ammo: [i8; WeaponKind::COUNT],
    wind: bool,
    seed: u64,
) -> Game {
    let settings = GameSettings {
        units_per_player: 1,
        ammo,
        wind,
        ..calm_settings()
    };
    let mut game = Game::with_spawns(settings, 2, map, seed, spawns);
    to_phase(&mut game, Phase::Action);
    game
}

pub fn subject_first(
    map: &World,
    subject: IVec2,
    other: IVec2,
    ammo: [i8; WeaponKind::COUNT],
    seed: u64,
) -> Game {
    let probe = scenario(map, &[subject, other], ammo, false, seed);
    let first = usize::from(active_player(&probe));
    let mut spawns = [other, other];
    spawns[first] = subject;
    scenario(map, &spawns, ammo, false, seed)
}

pub fn run_turn(game: &mut Game, bots: &mut [Bot], mut observe: impl FnMut(&Game)) {
    let turn = game.turns_played();
    for _ in 0..20_000 {
        if game.turns_played() != turn || game.phase() == Phase::MatchOver {
            return;
        }
        let input = bot_input(bots, game);
        game.step(&input);
        observe(game);
    }
    panic!("turn never ended");
}

pub fn hp_of_player(game: &Game, player: u8) -> i32 {
    game.units()
        .iter()
        .filter(|unit| unit.player == player)
        .map(|unit| unit.hp)
        .sum()
}
