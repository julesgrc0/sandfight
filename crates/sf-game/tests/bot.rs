mod support;

use sf_core::IVec2;
use sf_game::bot::{MAX_SIM_TICKS, PLAN_TICK_BUDGET};
use sf_game::{
    Bot, BotLevel, Buttons, Command, Facing, Game, GameSettings, MapSize, Phase, ShotPlan,
    TickInput, WeaponKind, simulated_ticks_last_plan,
};
use support::{calm_settings, fill, flat_map, flat_map_of, held, idle, to_phase};

const SEED: u64 = 7;
const GAP: i32 = 120;
const FIRST_X: i32 = 150;

fn settings(units_per_player: u8) -> GameSettings {
    GameSettings {
        units_per_player,
        ..calm_settings()
    }
}

fn duel(units_per_player: u8) -> Game {
    let spawns = [
        IVec2 { x: FIRST_X, y: 0 },
        IVec2 {
            x: FIRST_X + GAP,
            y: 0,
        },
    ];
    let mut game = Game::with_spawns(settings(units_per_player), 2, &flat_map(), 1, &spawns);
    to_phase(&mut game, Phase::Action);
    game
}

fn active_player(game: &Game) -> u8 {
    game.active_player().expect("active player")
}

fn enemy_hp(game: &Game, player: u8) -> i32 {
    game.units()
        .iter()
        .filter(|unit| unit.player != player)
        .map(|unit| unit.hp)
        .sum()
}

fn plan_of(game: &Game, level: BotLevel, seed: u64) -> Option<ShotPlan> {
    Bot::new(active_player(game), level, seed).plan_turn(game)
}

fn replay(game: &mut Game, plan: &ShotPlan) {
    let active = game.active_unit().expect("active unit");
    let unit = game.units().iter().find(|unit| unit.id == active).unwrap();
    if unit.facing != plan.facing {
        let button = match plan.facing {
            Facing::Right => Buttons::RIGHT,
            Facing::Left => Buttons::LEFT,
        };
        game.step(&held(button));
    }
    let unit = game.units().iter().find(|unit| unit.id == active).unwrap();
    let delta = plan.aim_degrees - unit.aim_degrees;
    let button = if delta >= 0 {
        Buttons::UP
    } else {
        Buttons::DOWN
    };
    for _ in 0..delta.abs() {
        game.step(&held(button));
    }
    let mut commands = vec![
        Command::SelectWeapon(plan.weapon),
        Command::SetFuse(plan.fuse_seconds),
    ];
    commands.extend(plan.target.map(Command::SetTarget));
    game.step(&TickInput {
        buttons: Buttons::empty(),
        commands,
    });
    let power_ticks = plan.power_ticks.max(1);
    for _ in 0..power_ticks {
        game.step(&held(Buttons::FIRE));
    }
    game.step(&idle());
    for _ in 0..600 {
        game.step(&idle());
    }
}

#[test]
fn difficile_finds_a_damaging_rocket_shot() {
    let mut game = duel(1);
    let plan = plan_of(&game, BotLevel::Difficile, SEED).expect("a plan");
    assert!(plan.score > 0);
    let player = active_player(&game);
    let before = enemy_hp(&game, player);
    replay(&mut game, &plan);
    assert!(enemy_hp(&game, player) < before);
}

#[test]
fn bot_prefers_enemy_damage() {
    let spawns = [
        IVec2 { x: 150, y: 0 },
        IVec2 { x: 278, y: 0 },
        IVec2 { x: 270, y: 0 },
        IVec2 { x: 140, y: 0 },
    ];
    let mut game = Game::with_spawns(settings(2), 2, &flat_map(), 1, &spawns);
    to_phase(&mut game, Phase::Action);
    let player = active_player(&game);
    let plan = plan_of(&game, BotLevel::Difficile, SEED).expect("a plan");
    let hp_of = |game: &Game, own: bool| -> i32 {
        game.units()
            .iter()
            .filter(|unit| (unit.player == player) == own)
            .map(|unit| unit.hp)
            .sum()
    };
    let (own_before, enemy_before) = (hp_of(&game, true), hp_of(&game, false));
    replay(&mut game, &plan);
    let own_loss = own_before - hp_of(&game, true);
    let enemy_loss = enemy_before - hp_of(&game, false);
    assert!(own_loss < enemy_loss, "own {own_loss} enemy {enemy_loss}");
}

#[test]
fn plan_is_bounded() {
    let game = duel(1);
    let mut bot = Bot::new(active_player(&game), BotLevel::Difficile, SEED);
    bot.plan_turn(&game);
    assert!(simulated_ticks_last_plan(&bot) <= PLAN_TICK_BUDGET + MAX_SIM_TICKS);
    assert!(simulated_ticks_last_plan(&bot) > 0);
}

#[test]
fn plans_are_deterministic() {
    for level in [BotLevel::Facile, BotLevel::Moyen, BotLevel::Difficile] {
        let first = duel(1);
        let second = duel(1);
        assert_eq!(plan_of(&first, level, SEED), plan_of(&second, level, SEED));
    }
}

#[test]
fn no_plan_without_targets() {
    let spawns = [
        IVec2 { x: FIRST_X, y: 0 },
        IVec2 {
            x: FIRST_X + GAP,
            y: 0,
        },
    ];
    let mut map = flat_map();
    let height = map.height();
    let hidden = sf_core::IRect::new(
        FIRST_X + GAP - 20,
        height - 70,
        FIRST_X + GAP + 20,
        height - 1,
    );
    fill(&mut map, hidden, sf_sim::Material::Rock);
    let mut game = Game::with_spawns(settings(1), 2, &map, 1, &spawns);
    to_phase(&mut game, Phase::Action);
    if let Some(plan) = plan_of(&game, BotLevel::Difficile, SEED) {
        assert!(plan.score > 0);
        assert_ne!(plan.weapon, WeaponKind::Dynamite);
    }
}

const MATCH_TICK_LIMIT: u32 = 150_000;

fn bot_match_settings(units_per_player: u8) -> GameSettings {
    GameSettings {
        units_per_player,
        rounds_to_win: 1,
        sudden_death_turn: Some(10),
        map_size: MapSize::Small,
        ..calm_settings()
    }
}

fn busy_small_map() -> sf_sim::World {
    let mut map = flat_map_of(MapSize::Small);
    fill(
        &mut map,
        sf_core::IRect::new(60, 100, 90, 109),
        sf_sim::Material::Sand,
    );
    fill(
        &mut map,
        sf_core::IRect::new(200, 120, 240, 129),
        sf_sim::Material::Rock,
    );
    fill(
        &mut map,
        sf_core::IRect::new(140, 108, 170, 109),
        sf_sim::Material::Water,
    );
    map
}

fn bots_for(players: usize, seed: u64) -> Vec<Bot> {
    (0..players)
        .map(|player| Bot::new(player as u8, BotLevel::Moyen, seed + player as u64))
        .collect()
}

fn bot_input(bots: &mut [Bot], game: &Game) -> TickInput {
    match game.active_player() {
        Some(player) => bots[usize::from(player)].input(game),
        None => idle(),
    }
}

fn play_match(
    game: &mut Game,
    bots: &mut [Bot],
    mut observe: impl FnMut(&Game, &TickInput),
) -> bool {
    for _ in 0..MATCH_TICK_LIMIT {
        if game.phase() == Phase::MatchOver {
            return true;
        }
        let input = bot_input(bots, game);
        observe(game, &input);
        game.step(&input);
    }
    game.phase() == Phase::MatchOver
}

#[test]
fn bot_always_ends_its_turn() {
    let spawns = [
        IVec2 { x: FIRST_X, y: 0 },
        IVec2 {
            x: FIRST_X + GAP,
            y: 0,
        },
    ];
    let mut map = flat_map();
    let height = map.height();
    fill(
        &mut map,
        sf_core::IRect::new(
            FIRST_X + GAP - 20,
            height - 70,
            FIRST_X + GAP + 20,
            height - 1,
        ),
        sf_sim::Material::Rock,
    );
    let mut ammo = [0; WeaponKind::COUNT];
    for weapon in WeaponKind::ALL {
        let default = weapon.spec().default_ammo;
        ammo[weapon.index()] = if default < 0 { default } else { 0 };
    }
    let settings = GameSettings {
        ammo,
        ..settings(1)
    };
    let mut game = Game::with_spawns(settings, 2, &map, 1, &spawns);
    let mut bots = bots_for(2, SEED);
    let turn_ticks = GameSettings::ticks(game.settings().turn_seconds);
    let mut turns_checked = 0;
    for _ in 0..40_000 {
        if game.phase() == Phase::Action {
            let mut action_ticks = 0;
            while game.phase() == Phase::Action {
                let input = bot_input(&mut bots, &game);
                game.step(&input);
                action_ticks += 1;
                assert!(action_ticks < turn_ticks, "turn ran to the timer");
            }
            turns_checked += 1;
            if turns_checked == 4 {
                return;
            }
        }
        let input = bot_input(&mut bots, &game);
        game.step(&input);
    }
    panic!("only {turns_checked} turns checked");
}

#[test]
fn bot_respects_ammo_and_phases() {
    let mut game = Game::new(bot_match_settings(2), 2, &busy_small_map(), 5);
    let mut bots = bots_for(2, SEED);
    let mut selections = 0;
    let finished = play_match(&mut game, &mut bots, |game, input| {
        if input.commands.is_empty() {
            return;
        }
        assert!(
            matches!(game.phase(), Phase::TurnIntro | Phase::Action),
            "command in {:?}",
            game.phase()
        );
        let player = game.active_player().expect("active player");
        for command in &input.commands {
            if let Command::SelectWeapon(weapon) = command {
                assert_ne!(game.ammo(player, *weapon), 0, "{weapon:?} has no ammo");
                selections += 1;
            }
        }
    });
    assert!(finished);
    assert!(selections > 5, "only {selections} selections");
}

#[test]
fn bot_matches_terminate() {
    for players in 2..=4usize {
        let mut game = Game::new(bot_match_settings(2), players, &busy_small_map(), 11);
        let mut bots = bots_for(players, SEED);
        let finished = play_match(&mut game, &mut bots, |_, _| {});
        assert!(
            finished,
            "{players} players: phase {:?} tick {} turns {} hp {:?} lava {}",
            game.phase(),
            game.tick(),
            game.turns_played(),
            game.units().iter().map(|unit| unit.hp).collect::<Vec<_>>(),
            game.lava_level()
        );
    }
}

#[test]
fn bot_match_is_reproducible() {
    let run = |seed: u64| {
        let mut game = Game::new(bot_match_settings(2), 3, &busy_small_map(), seed);
        let mut bots = bots_for(3, seed);
        assert!(play_match(&mut game, &mut bots, |_, _| {}));
        game.checksum()
    };
    assert_eq!(run(21), run(21));
}
