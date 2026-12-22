mod support;

use sf_core::{IRect, IVec2};
use sf_game::tuning::{MINE_ARM_TICKS, MINE_FUSE_TICKS};
use sf_game::{Buttons, Command, Game, GameEvent, GameSettings, Phase, TickInput, WeaponKind};
use sf_sim::{Material, World};
use support::{calm_settings, fill, flat_map, held, idle, to_phase};

const PUNCHER_X: i32 = 200;
const VICTIM_X: i32 = 206;
const PIT_X: i32 = 213;
const PIT_WIDTH: i32 = 120;
const PIT_DEPTH: i32 = 30;
const GROUND_OFFSET: i32 = 70;

fn duel(map: &World, unit_hp: i32, active_x: i32, other_x: i32) -> Game {
    let settings = GameSettings {
        units_per_player: 1,
        unit_hp,
        ..calm_settings()
    };
    let build = |first: i32, second: i32| {
        let spawns = [IVec2 { x: first, y: 0 }, IVec2 { x: second, y: 0 }];
        let mut game = Game::with_spawns(settings.clone(), 2, map, 1, &spawns);
        to_phase(&mut game, Phase::Action);
        game.drain_events();
        game
    };
    let game = build(active_x, other_x);
    if game.active_unit() == Some(0) {
        game
    } else {
        build(other_x, active_x)
    }
}

fn lava_map() -> World {
    let mut map = flat_map();
    let top = map.height() - GROUND_OFFSET;
    fill(
        &mut map,
        IRect::new(PIT_X, top, PIT_X + PIT_WIDTH - 1, top + PIT_DEPTH - 1),
        Material::Lava,
    );
    map
}

fn select(game: &mut Game, weapon: WeaponKind) {
    game.step(&TickInput {
        buttons: Buttons::empty(),
        commands: vec![Command::SelectWeapon(weapon)],
    });
    assert_eq!(game.selected_weapon(), weapon);
}

fn shooter_and_victim(game: &Game) -> (u8, u8) {
    let shooter = game.active_unit().expect("active unit");
    (shooter, 1 - shooter)
}

fn run(game: &mut Game, ticks: u32) -> Vec<GameEvent> {
    let mut events = Vec::new();
    for _ in 0..ticks {
        game.step(&idle());
        events.extend(game.drain_events());
    }
    events
}

fn damage_authors(events: &[GameEvent], victim: u8) -> Vec<Option<u8>> {
    events
        .iter()
        .filter_map(|event| match *event {
            GameEvent::UnitDamaged { unit, by, .. } if unit == victim => Some(by),
            _ => None,
        })
        .collect()
}

fn punch(game: &mut Game) -> Vec<GameEvent> {
    select(game, WeaponKind::Fist);
    game.step(&held(Buttons::FIRE));
    game.drain_events()
}

#[test]
fn a_rocket_hit_names_the_shooter() {
    let mut game = duel(&flat_map(), 100, PUNCHER_X, PUNCHER_X + 30);
    let (shooter, victim) = shooter_and_victim(&game);
    for _ in 0..30 {
        game.step(&held(Buttons::FIRE));
    }
    let events = run(&mut game, 120);
    let authors = damage_authors(&events, victim);
    assert!(!authors.is_empty(), "victim was not hit");
    assert!(authors.iter().all(|&by| by == Some(shooter)), "{authors:?}");
}

#[test]
fn a_unit_knocked_into_lava_dies_by_the_attacker() {
    let mut game = duel(&lava_map(), 35, PUNCHER_X, VICTIM_X);
    let (shooter, victim) = shooter_and_victim(&game);
    let mut events = punch(&mut game);
    assert!(game.units()[usize::from(victim)].alive);
    events.extend(run(&mut game, 300));
    assert!(events.contains(&GameEvent::UnitDied {
        unit: victim,
        by: Some(shooter)
    }));
    let authors = damage_authors(&events, victim);
    assert!(authors.len() > 1, "no lava damage: {authors:?}");
    assert!(authors.iter().all(|&by| by == Some(shooter)), "{authors:?}");
}

#[test]
fn a_fall_without_attacker_has_no_author() {
    let mut map = flat_map();
    let ground = map.height() - GROUND_OFFSET;
    fill(
        &mut map,
        IRect::new(180, ground - 90, 205, ground - 1),
        Material::Rock,
    );
    let mut game = duel(&map, 100, PUNCHER_X, 400);
    let (jumper, _) = shooter_and_victim(&game);
    game.step(&held(Buttons::JUMP));
    let mut events = game.drain_events();
    events.extend(run(&mut game, 200));
    let authors = damage_authors(&events, jumper);
    assert!(!authors.is_empty(), "the jump did not hurt");
    assert!(authors.iter().all(Option::is_none), "{authors:?}");
}

#[test]
fn attackers_are_forgotten_on_the_next_turn() {
    let mut game = duel(&flat_map(), 100, PUNCHER_X, VICTIM_X);
    let (shooter, victim) = shooter_and_victim(&game);
    punch(&mut game);
    assert_eq!(
        game.units()[usize::from(victim)].last_attacker,
        Some(shooter)
    );
    to_phase(&mut game, Phase::TurnIntro);
    assert!(game.units().iter().all(|unit| unit.last_attacker.is_none()));
}

#[test]
fn a_mine_names_its_owner_and_not_the_active_unit() {
    let mut game = duel(&flat_map(), 100, PUNCHER_X, PUNCHER_X + 100);
    let (active, owner) = shooter_and_victim(&game);
    let unit = &game.units()[usize::from(active)];
    let at = IVec2 {
        x: unit.center().x,
        y: unit.rect().max_y,
    };
    game.place_mine(at, owner);
    let events = run(&mut game, MINE_ARM_TICKS + MINE_FUSE_TICKS + 30);
    let authors = damage_authors(&events, active);
    assert!(!authors.is_empty(), "the mine did not hurt");
    assert!(authors.iter().all(|&by| by == Some(owner)), "{authors:?}");
}
