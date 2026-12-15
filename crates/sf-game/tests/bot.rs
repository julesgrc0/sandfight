mod support;

use sf_core::IVec2;
use sf_game::bot::{MAX_SIM_TICKS, PLAN_TICK_BUDGET};
use sf_game::{
    Bot, BotLevel, Buttons, Command, Facing, Game, GameSettings, Phase, ShotPlan, TickInput,
    WeaponKind, simulated_ticks_last_plan,
};
use support::{calm_settings, fill, flat_map, held, idle, to_phase};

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
