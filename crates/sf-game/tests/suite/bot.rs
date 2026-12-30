use crate::support::turns;

use crate::support::{
    calm_settings, fill, flat_map, flat_map_of, held, idle, step_until, to_phase,
};
use sf_core::IVec2;
use sf_game::bot::PLAN_OVERRUN_TICKS;
use sf_game::tuning::DRILL_IDLE_TICKS;
use sf_game::{
    Bot, BotLevel, BotTask, Buttons, Command, Facing, Game, GameSettings, MapSize, Personality,
    Phase, TickInput, TurnPlan, VehicleKind, WeaponKind, simulated_ticks_last_plan,
};
use std::time::{Duration, Instant};
use turns::{
    active_player, ammo_of, bot_input, bots_of, hp_of_player, run_turn, scenario, subject_first,
};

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
    duel_with(settings(units_per_player))
}

fn duel_with(settings: GameSettings) -> Game {
    let spawns = [
        IVec2 { x: FIRST_X, y: 0 },
        IVec2 {
            x: FIRST_X + GAP,
            y: 0,
        },
    ];
    let mut game = Game::with_spawns(settings, 2, &flat_map(), 1, &spawns);
    to_phase(&mut game, Phase::Action);
    game
}

fn enemy_hp(game: &Game, player: u8) -> i32 {
    game.units()
        .iter()
        .filter(|unit| unit.player != player)
        .map(|unit| unit.hp)
        .sum()
}

fn plan_of(game: &Game, level: BotLevel, seed: u64) -> Option<TurnPlan> {
    Bot::new(active_player(game), level, seed)
        .with_personality(Personality::Artilleur)
        .plan_turn(game)
}

fn replay(game: &mut Game, plan: &TurnPlan) {
    for &buttons in &plan.moves {
        game.step(&held(buttons));
    }
    game.step(&idle());
    let Some(plan) = plan.shot else {
        return;
    };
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
fn fort_finds_a_damaging_rocket_shot() {
    let mut only_rockets = settings(1);
    only_rockets.ammo = [0; WeaponKind::COUNT];
    only_rockets.ammo[WeaponKind::Rocket.index()] = -1;
    let mut game = duel_with(only_rockets);
    let plan = plan_of(&game, BotLevel::Fort, SEED).expect("a plan");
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
    let plan = plan_of(&game, BotLevel::Fort, SEED).expect("a plan");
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
    let mut bot = Bot::new(active_player(&game), BotLevel::Fort, SEED)
        .with_personality(Personality::Artilleur);
    bot.plan_turn(&game);
    assert!(simulated_ticks_last_plan(&bot) <= BotLevel::Fort.tick_budget() + PLAN_OVERRUN_TICKS);
    assert!(simulated_ticks_last_plan(&bot) > 0);
}

#[test]
fn plans_are_deterministic() {
    for level in [BotLevel::Faible, BotLevel::Moyen, BotLevel::Fort] {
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
    if let Some(shot) = plan_of(&game, BotLevel::Fort, SEED).and_then(|plan| plan.shot) {
        assert!(shot.score >= 0);
        assert_ne!(shot.weapon, WeaponKind::Dynamite);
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
    let mut map = flat_map_of(MapSize::Small.dimensions());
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
    bots_of(&vec![BotLevel::Moyen; players], seed)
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
        let unit = game.active_unit().expect("active unit");
        for command in &input.commands {
            if let Command::SelectWeapon(weapon) = command {
                assert_ne!(game.ammo(unit, *weapon), 0, "{weapon:?} has no ammo");
                selections += 1;
            }
        }
    });
    assert!(finished);
    assert!(selections > 5, "only {selections} selections");
}

#[test]
fn bot_matches_terminate() {
    for players in 2..=8usize {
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
fn thirty_two_units_land_on_a_small_map() {
    let settings = GameSettings {
        terrain: sf_game::TerrainMode::Generated,
        map_size: MapSize::Small,
        max_players: 8,
        units_per_player: 4,
        ..calm_settings()
    };
    let map = sf_game::mapgen::generate(&settings, 8, SEED);
    let mut game = Game::new(settings, 8, &map, SEED);
    to_phase(&mut game, Phase::TurnIntro);
    assert_eq!(game.units().len(), 32);
    for unit in game.units() {
        assert!(unit.alive && unit.hp > 0, "{unit:?}");
        let buried_in = game.world().count_in_rect(unit.rect(), |material| {
            !matches!(material, sf_sim::Material::Empty | sf_sim::Material::Body)
        });
        assert_eq!(buried_in, 0, "{unit:?}");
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

fn winter_settings() -> GameSettings {
    GameSettings {
        terrain: sf_game::TerrainMode::Generated,
        seasons: sf_game::SeasonMode::Fixed(sf_game::Season::Hiver),
        ..bot_match_settings(2)
    }
}

#[test]
fn bot_match_in_winter_terminates_and_is_reproducible() {
    let run = |seed: u64| {
        let mut game = Game::new(winter_settings(), 3, &busy_small_map(), seed);
        let mut bots = bots_for(3, seed);
        assert!(play_match(&mut game, &mut bots, |_, _| {}));
        assert!(game.world().count(sf_sim::Material::Snow) > 0 || game.turns_played() > 0);
        game.checksum()
    };
    assert_eq!(run(21), run(21));
}

const OPEN_ROCK_TOP: i32 = 200;

fn basic_ammo() -> [i8; WeaponKind::COUNT] {
    ammo_of(&[
        (WeaponKind::Rocket, -1),
        (WeaponKind::Grenade, -1),
        (WeaponKind::Rifle, -1),
        (WeaponKind::Fist, -1),
    ])
}

fn hill_map() -> sf_sim::World {
    let mut map = flat_map();
    for offset in -20..=20i32 {
        let top = OPEN_ROCK_TOP - (20 - offset.abs());
        fill(
            &mut map,
            sf_core::IRect::new(60 + offset, top, 60 + offset, OPEN_ROCK_TOP - 1),
            sf_sim::Material::Rock,
        );
    }
    map
}

#[test]
fn fort_walks_over_a_hill_before_shooting_a_distant_enemy() {
    let mut game = subject_first(
        &hill_map(),
        IVec2 { x: 20, y: 0 },
        IVec2 { x: 330, y: 0 },
        basic_ammo(),
        1,
    );
    let player = active_player(&game);
    let plan = plan_of(&game, BotLevel::Fort, SEED).expect("a plan");
    assert!(!plan.moves.is_empty());
    assert!(plan.shot.is_some_and(|shot| shot.score > 0));
    let start = game.units()[usize::from(player)].center();
    let mut bots = bots_of(&[BotLevel::Fort, BotLevel::Fort], SEED);
    let before = hp_of_player(&game, 1 - player);
    run_turn(&mut game, &mut bots, |_| {});
    let end = game.units()[usize::from(player)].center();
    assert!(
        (end.x - start.x).abs() >= 10,
        "moved from {start:?} to {end:?}"
    );
    assert!(hp_of_player(&game, 1 - player) < before);
}

fn lava_pit_map() -> sf_sim::World {
    let mut map = flat_map();
    let pit = sf_core::IRect::new(156, OPEN_ROCK_TOP, 175, OPEN_ROCK_TOP + 40);
    fill(&mut map, pit, sf_sim::Material::Empty);
    fill(
        &mut map,
        sf_core::IRect::new(156, OPEN_ROCK_TOP + 6, 175, OPEN_ROCK_TOP + 40),
        sf_sim::Material::Lava,
    );
    map
}

#[test]
fn bot_never_retreats_into_an_adjacent_lava_pit() {
    for level in [BotLevel::Faible, BotLevel::Moyen, BotLevel::Fort] {
        let mut game = subject_first(
            &lava_pit_map(),
            IVec2 { x: 150, y: 0 },
            IVec2 { x: 60, y: 0 },
            basic_ammo(),
            3,
        );
        let mut bots = bots_of(&[level, level], SEED);
        for _ in 0..4 {
            run_turn(&mut game, &mut bots, |game| {
                if !matches!(game.phase(), Phase::Action | Phase::Retreat) {
                    return;
                }
                let active = game.active_unit().expect("active unit");
                let unit = &game.units()[usize::from(active)];
                if unit.hp < 100 {
                    return;
                }
                let center = unit.center();
                let in_pit = (156..=175).contains(&center.x) && center.y >= OPEN_ROCK_TOP;
                assert!(!in_pit, "{level:?} fell into the pit at {center:?}");
            });
            if game.phase() == Phase::MatchOver {
                break;
            }
        }
    }
}

fn duel_damage(level: BotLevel, seed: u64) -> i32 {
    let offset = (seed as i32 * 13) % 40;
    let gap = 110 + (seed as i32 * 29) % 90;
    let spawns = [
        IVec2 {
            x: 40 + offset,
            y: 0,
        },
        IVec2 {
            x: 40 + offset + gap,
            y: 0,
        },
    ];
    let mut game = scenario(&flat_map(), &spawns, basic_ammo(), true, seed);
    let player = active_player(&game);
    let mut bots = bots_of(&[level, level], seed);
    let before = hp_of_player(&game, 1 - player);
    run_turn(&mut game, &mut bots, |_| {});
    before - hp_of_player(&game, 1 - player)
}

#[test]
fn levels_deal_more_damage_as_they_get_stronger() {
    let total = |level: BotLevel| -> i32 { (0..10).map(|seed| duel_damage(level, seed)).sum() };
    let (faible, moyen, fort) = (
        total(BotLevel::Faible),
        total(BotLevel::Moyen),
        total(BotLevel::Fort),
    );
    assert!(fort >= moyen, "fort {fort} moyen {moyen} faible {faible}");
    assert!(moyen >= faible, "fort {fort} moyen {moyen} faible {faible}");
    assert!(fort > faible, "fort {fort} faible {faible}");
}

fn generated_settings() -> GameSettings {
    GameSettings {
        units_per_player: 2,
        rounds_to_win: 1,
        sudden_death_turn: Some(12),
        map_size: MapSize::Medium,
        terrain: sf_game::TerrainMode::Generated,
        ..calm_settings()
    }
}

fn fort_vs_faible(seed: u64) -> bool {
    let fort_seat = (seed % 2) as usize;
    let mut levels = [BotLevel::Faible; 2];
    levels[fort_seat] = BotLevel::Fort;
    let map = sf_game::mapgen::generate(&generated_settings(), 2, seed);
    let mut game = Game::new(generated_settings(), 2, &map, seed);
    let mut bots = bots_of(&levels, seed);
    assert!(play_match(&mut game, &mut bots, |_, _| {}));
    game.scores()[fort_seat] > game.scores()[1 - fort_seat]
}

#[test]
fn fort_beats_faible_on_generated_maps() {
    let wins = (1..=3).filter(|&seed| fort_vs_faible(seed)).count();
    assert!(wins >= 2, "fort won {wins} of 3");
}

fn recorded_inputs(seed: u64) -> Vec<TickInput> {
    let mut game = Game::new(bot_match_settings(2), 2, &busy_small_map(), seed);
    let mut bots = bots_of(&[BotLevel::Fort, BotLevel::Moyen], seed);
    let mut inputs = Vec::new();
    play_match(&mut game, &mut bots, |_, input| inputs.push(input.clone()));
    inputs
}

#[test]
fn same_seed_gives_the_same_inputs() {
    assert_eq!(recorded_inputs(9), recorded_inputs(9));
}

fn used_weapon(game: &Game, level: BotLevel) -> Option<WeaponKind> {
    plan_of(game, level, SEED)
        .and_then(|plan| plan.shot)
        .map(|shot| shot.weapon)
}

#[test]
fn fort_throws_lava_on_an_enemy() {
    let ammo = ammo_of(&[(WeaponKind::LavaCocktail, 3)]);
    let game = subject_first(
        &flat_map(),
        IVec2 { x: 150, y: 0 },
        IVec2 { x: 250, y: 0 },
        ammo,
        1,
    );
    assert_eq!(
        used_weapon(&game, BotLevel::Fort),
        Some(WeaponKind::LavaCocktail)
    );
}

#[test]
fn fort_plants_dynamite_next_to_an_enemy_and_survives() {
    let ammo = ammo_of(&[(WeaponKind::Dynamite, 1)]);
    let mut game = subject_first(
        &flat_map(),
        IVec2 { x: 150, y: 0 },
        IVec2 { x: 160, y: 0 },
        ammo,
        1,
    );
    let player = active_player(&game);
    assert_eq!(
        used_weapon(&game, BotLevel::Fort),
        Some(WeaponKind::Dynamite)
    );
    let mut bots = bots_of(&[BotLevel::Fort, BotLevel::Fort], SEED);
    let before = hp_of_player(&game, player);
    let enemy_before = hp_of_player(&game, 1 - player);
    run_turn(&mut game, &mut bots, |_| {});
    for _ in 0..600 {
        game.step(&idle());
    }
    assert_eq!(hp_of_player(&game, player), before);
    assert!(hp_of_player(&game, 1 - player) < enemy_before);
}

#[test]
fn fort_places_a_mine_when_no_shot_scores() {
    let ammo = ammo_of(&[(WeaponKind::Mine, 2)]);
    let game = subject_first(
        &flat_map(),
        IVec2 { x: 150, y: 0 },
        IVec2 { x: 165, y: 0 },
        ammo,
        1,
    );
    assert_eq!(used_weapon(&game, BotLevel::Fort), Some(WeaponKind::Mine));
    assert_ne!(used_weapon(&game, BotLevel::Faible), Some(WeaponKind::Mine));
}

#[test]
fn fort_drills_when_enclosed() {
    let mut map = flat_map();
    let cell = sf_core::IRect::new(140, OPEN_ROCK_TOP - 30, 170, OPEN_ROCK_TOP - 1);
    fill(&mut map, cell, sf_sim::Material::Rock);
    fill(
        &mut map,
        sf_core::IRect::new(150, OPEN_ROCK_TOP - 20, 155, OPEN_ROCK_TOP - 1),
        sf_sim::Material::Empty,
    );
    let ammo = ammo_of(&[(WeaponKind::Drill, 2), (WeaponKind::Fist, -1)]);
    let game = subject_first(
        &map,
        IVec2 {
            x: 150,
            y: OPEN_ROCK_TOP - 12,
        },
        IVec2 { x: 300, y: 0 },
        ammo,
        1,
    );
    let plan = plan_of(&game, BotLevel::Fort, SEED).and_then(|plan| plan.shot);
    assert!(plan.is_some_and(|shot| shot.weapon == WeaponKind::Drill));
    assert_ne!(
        used_weapon(&game, BotLevel::Faible),
        Some(WeaponKind::Drill)
    );
}

#[test]
fn a_bot_drills_down_then_stops() {
    let mut map = flat_map();
    let cell = sf_core::IRect::new(140, OPEN_ROCK_TOP - 30, 170, OPEN_ROCK_TOP - 1);
    fill(&mut map, cell, sf_sim::Material::Rock);
    fill(
        &mut map,
        sf_core::IRect::new(150, OPEN_ROCK_TOP - 20, 155, OPEN_ROCK_TOP - 1),
        sf_sim::Material::Empty,
    );
    let ammo = ammo_of(&[(WeaponKind::Drill, 2), (WeaponKind::Fist, -1)]);
    let mut game = subject_first(
        &map,
        IVec2 {
            x: 150,
            y: OPEN_ROCK_TOP - 12,
        },
        IVec2 { x: 300, y: 0 },
        ammo,
        1,
    );
    let mut bot = Bot::new(active_player(&game), BotLevel::Fort, SEED)
        .with_personality(Personality::Artilleur);
    for _ in 0..600 {
        if game.drill().is_some() {
            break;
        }
        let input = bot.input(&game);
        game.step(&input);
    }
    let driller = usize::from(game.drill().expect("drill").unit);
    let start = game.units()[driller].rect().max_y;
    let mut ticks = 0;
    while game.drill().is_some() && ticks < 130 + DRILL_IDLE_TICKS {
        let input = bot.input(&game);
        game.step(&input);
        ticks += 1;
    }
    assert!(game.drill().is_none());
    let depth = game.units()[driller].rect().max_y - start;
    assert!(depth >= 20, "depth {depth} in {ticks} ticks");
}

#[test]
fn fort_teleports_out_of_lava() {
    let mut map = flat_map();
    fill(
        &mut map,
        sf_core::IRect::new(140, OPEN_ROCK_TOP - 3, 165, OPEN_ROCK_TOP - 1),
        sf_sim::Material::Lava,
    );
    let ammo = ammo_of(&[(WeaponKind::Teleporter, 1), (WeaponKind::Fist, -1)]);
    let mut game = subject_first(
        &map,
        IVec2 { x: 150, y: 0 },
        IVec2 { x: 300, y: 0 },
        ammo,
        1,
    );
    assert!(step_until(&mut game, 120, |game| {
        let active = game.active_unit().expect("active unit");
        game.units()[usize::from(active)].motion == sf_game::Motion::Grounded
    }));
    assert_eq!(
        used_weapon(&game, BotLevel::Fort),
        Some(WeaponKind::Teleporter)
    );
    assert_eq!(
        used_weapon(&game, BotLevel::Faible),
        Some(WeaponKind::Teleporter)
    );
}

#[test]
#[ignore]
fn fort_planning_time_on_a_large_map() {
    let settings = GameSettings {
        units_per_player: 2,
        map_size: MapSize::Large,
        terrain: sf_game::TerrainMode::Generated,
        ..calm_settings()
    };
    let map = sf_game::mapgen::generate(&settings, 4, 5);
    let mut game = Game::new(settings, 4, &map, 5);
    let mut bots = bots_of(&[BotLevel::Fort; 4], 5);
    let mut slowest = std::time::Duration::ZERO;
    let mut total = std::time::Duration::ZERO;
    let mut calls = 0u32;
    for _ in 0..MATCH_TICK_LIMIT {
        if game.phase() == Phase::MatchOver || game.turns_played() > 12 {
            break;
        }
        let Some(player) = game.active_player() else {
            game.step(&idle());
            continue;
        };
        let started = std::time::Instant::now();
        let input = bots[usize::from(player)].input(&game);
        let elapsed = started.elapsed();
        slowest = slowest.max(elapsed);
        total += elapsed;
        calls += 1;
        game.step(&input);
    }
    println!(
        "slowest {slowest:?} average {:?} over {calls} calls",
        total / calls.max(1)
    );
    assert!(slowest.as_millis() < 8, "slowest {slowest:?}");
}

const HUGE_SEEDS: [u64; 3] = [1, 5, 9];
const HUGE_TURNS: u32 = 12;
const BEST_OF: usize = 3;
const LONGEST_BOT_TICK: Duration = Duration::from_millis(5);
const LONGEST_THINKING: u32 = 90;

struct Sample {
    time: Duration,
    task: BotTask,
    turn: u32,
}

fn huge_match(vehicles: bool, seed: u64) -> Game {
    let settings = GameSettings {
        units_per_player: 4,
        map_size: MapSize::Huge,
        terrain: sf_game::TerrainMode::Generated,
        sudden_death_turn: Some(if seed == HUGE_SEEDS[0] { 4 } else { 20 }),
        vehicles,
        ammo: if vehicles && seed == HUGE_SEEDS[2] {
            ammo_of(&[(WeaponKind::Fist, -1)])
        } else {
            GameSettings::default().ammo
        },
        ..GameSettings::default()
    };
    let map = sf_game::mapgen::generate(&settings, 4, seed);
    let mut game = Game::new(settings, 4, &map, seed);
    to_phase(&mut game, Phase::Action);
    if vehicles {
        for index in 0..game.units().len() {
            let kind = if index % 2 == 0 {
                VehicleKind::Tank
            } else {
                VehicleKind::Helicopter
            };
            let unit = game.units()[index].rect();
            let x = unit.max_x + 2;
            let y = unit.max_y + 1 - kind.size().1;
            game.spawn_vehicle(kind, IVec2 { x, y });
        }
    }
    game
}

fn timed_match(start: &Game, level: BotLevel, seed: u64) -> (Vec<Sample>, u32) {
    let mut game = start.clone();
    let mut bots: Vec<Bot> = (0..4)
        .map(|player| Bot::new(player, level, seed + u64::from(player)))
        .collect();
    let mut samples = Vec::new();
    let mut thinking = 0;
    while game.phase() != Phase::MatchOver && game.turns_played() < HUGE_TURNS {
        let input = match game.active_player() {
            Some(player) => {
                let bot = &mut bots[usize::from(player)];
                let started = Instant::now();
                let input = bot.input(&game);
                samples.push(Sample {
                    time: started.elapsed(),
                    task: bot.task(),
                    turn: game.turns_played(),
                });
                thinking = thinking.max(bot.thinking_ticks());
                input
            }
            None => idle(),
        };
        game.step(&input);
        let events = game.drain_events();
        for bot in &mut bots {
            bot.observe(&events, &game);
        }
    }
    (samples, thinking)
}

fn best_of(passes: Vec<Vec<Sample>>) -> Vec<Sample> {
    passes
        .into_iter()
        .reduce(|mut best, pass| {
            assert_eq!(best.len(), pass.len());
            for (held, sample) in best.iter_mut().zip(pass) {
                held.time = held.time.min(sample.time);
            }
            best
        })
        .expect("a pass")
}

#[test]
#[ignore]
fn every_bot_tick_is_short_on_a_huge_map() {
    let mut late = Vec::new();
    for level in [BotLevel::Faible, BotLevel::Moyen, BotLevel::Fort] {
        for vehicles in [false, true] {
            let mut samples = Vec::new();
            let mut thinking = 0;
            for seed in HUGE_SEEDS {
                let start = huge_match(vehicles, seed);
                let mut passes = Vec::new();
                for _ in 0..BEST_OF {
                    let (pass, longest) = timed_match(&start, level, seed);
                    passes.push(pass);
                    thinking = thinking.max(longest);
                }
                samples.extend(best_of(passes));
            }
            samples.sort_by_key(|sample| sample.time);
            let last = samples.len() - 1;
            let worst = &samples[last];
            println!(
                "{level:?} vehicles {vehicles}: {} calls, p99 {:?}, p99.9 {:?}, max {:?} {:?} turn {}, thinking {thinking}",
                samples.len(),
                samples[last * 99 / 100].time,
                samples[last * 999 / 1000].time,
                worst.time,
                worst.task,
                worst.turn,
            );
            for task in [
                BotTask::Wait,
                BotTask::Survey,
                BotTask::Reach,
                BotTask::Weapons,
                BotTask::Check,
                BotTask::Copy,
                BotTask::Forecast,
                BotTask::Pilot,
                BotTask::Retreat,
            ] {
                if let Some(slowest) = samples.iter().rfind(|sample| sample.task == task) {
                    println!("    {task:?} {:?}", slowest.time);
                }
            }
            if worst.time > LONGEST_BOT_TICK || thinking > LONGEST_THINKING {
                late.push((level, vehicles, worst.time, thinking));
            }
        }
    }
    assert!(late.is_empty(), "{late:?}");
}
