use crate::support::turns;

use crate::support::{calm_settings, fill, flat_map, flat_map_of, held, to_phase};
use sf_core::{IRect, IVec2};
use sf_game::{
    Bot, BotLevel, Brains, BuildingKind, Buttons, Command, Game, GameEvent, GameSettings, MapSize,
    POWER_TICKS, Personality, Phase, ShotPlan, TickInput, WeaponKind,
};
use sf_sim::{Material, World};
use std::sync::Arc;
use turns::{
    active_player, ammo_of, bot_input, bots_of, hp_of_player, reference_bots_of, run_turn,
    subject_first,
};

const SEED: u64 = 7;
const XRAY_SEED: u64 = 2;
const SUBJECT_X: i32 = 150;
const FAR_X: i32 = 300;
const FRAIL_HP: i32 = 20;
const XRAY_DAMAGE: i32 = 35;
const SKILLED: [BotLevel; 2] = [BotLevel::Moyen, BotLevel::Fort];

fn at(x: i32) -> IVec2 {
    IVec2 { x, y: 0 }
}

fn armed(map: &World, enemy_x: i32, weapon: WeaponKind, count: i8) -> Game {
    let ammo = ammo_of(&[(weapon, count), (WeaponKind::Fist, -1)]);
    subject_first(map, at(SUBJECT_X), at(enemy_x), ammo, 1)
}

fn shot_of(game: &Game, level: BotLevel) -> Option<ShotPlan> {
    Bot::new(active_player(game), level, SEED)
        .with_personality(Personality::Artilleur)
        .plan_turn(game)
        .and_then(|plan| plan.shot)
}

fn chosen(game: &Game, level: BotLevel) -> Option<WeaponKind> {
    shot_of(game, level).map(|shot| shot.weapon)
}

fn play(game: &mut Game, level: BotLevel) -> (i32, i32) {
    play_seeded(game, level, SEED)
}

fn play_seeded(game: &mut Game, level: BotLevel, seed: u64) -> (i32, i32) {
    play_bots(game, bots_of(&[level, level], seed))
}

fn play_bots(game: &mut Game, mut bots: Vec<Bot>) -> (i32, i32) {
    let player = active_player(game);
    let round = game.round();
    let own = hp_of_player(game, player);
    let enemy = hp_of_player(game, 1 - player);
    let mut left = (own, enemy);
    run_turn(game, &mut bots, |game| {
        if game.round() == round {
            left = (hp_of_player(game, player), hp_of_player(game, 1 - player));
        }
    });
    (own - left.0, enemy - left.1)
}

fn walled_map() -> World {
    let mut map = flat_map();
    fill(&mut map, IRect::new(215, 140, 234, 199), Material::Rock);
    map
}

fn crowd(map: &World, settings: GameSettings, own: &[i32], enemies: &[i32]) -> Game {
    let build = |spawns: &[IVec2]| {
        let mut game = Game::with_spawns(settings.clone(), 2, map, 1, spawns);
        to_phase(&mut game, Phase::Action);
        game
    };
    let total = own.len() + enemies.len();
    let probe: Vec<IVec2> = (0..total).map(|index| at(60 + 40 * index as i32)).collect();
    let game = build(&probe);
    let player = active_player(&game);
    let shooter = game.active_unit().expect("active unit");
    let mut own_left = own[1..].iter();
    let mut enemy_left = enemies.iter();
    let spawns: Vec<IVec2> = game
        .units()
        .iter()
        .map(|unit| {
            let x = if unit.id == shooter {
                own[0]
            } else if unit.player == player {
                *own_left.next().expect("own spot")
            } else {
                *enemy_left.next().expect("enemy spot")
            };
            at(x)
        })
        .collect();
    build(&spawns)
}

fn squads(units_per_player: u8, weapon: WeaponKind, count: i8) -> GameSettings {
    GameSettings {
        units_per_player,
        ammo: ammo_of(&[(weapon, count), (WeaponKind::Fist, -1)]),
        ..calm_settings()
    }
}

#[test]
fn an_xray_goes_through_a_wall() {
    for level in SKILLED {
        let mut game = armed(&walled_map(), 300, WeaponKind::XRay, 2);
        assert_eq!(chosen(&game, level), Some(WeaponKind::XRay), "{level:?}");
        let (_, dealt) = play_bots(&mut game, reference_bots_of(&[level, level], XRAY_SEED));
        assert_eq!(dealt, XRAY_DAMAGE, "{level:?}");
    }
}

#[test]
fn an_xray_never_crosses_a_teammate() {
    for level in SKILLED {
        let clear = crowd(
            &flat_map(),
            squads(2, WeaponKind::XRay, 2),
            &[SUBJECT_X, 100],
            &[260, 290],
        );
        assert_eq!(chosen(&clear, level), Some(WeaponKind::XRay), "{level:?}");
        let mut game = crowd(
            &flat_map(),
            squads(2, WeaponKind::XRay, 2),
            &[SUBJECT_X, 200],
            &[260, 290],
        );
        let (lost, _) = play(&mut game, level);
        assert_eq!(lost, 0, "{level:?}");
    }
}

#[test]
fn an_xray_refuses_a_trade_that_would_pay() {
    let game = crowd(
        &flat_map(),
        squads(3, WeaponKind::XRay, 2),
        &[SUBJECT_X, 190, 100],
        &[250, 280, 310],
    );
    let clear = crowd(
        &flat_map(),
        squads(3, WeaponKind::XRay, 2),
        &[SUBJECT_X, 60, 100],
        &[250, 280, 310],
    );
    for level in SKILLED {
        assert_eq!(chosen(&clear, level), Some(WeaponKind::XRay), "{level:?}");
        let mut game = game.clone();
        let (lost, _) = play(&mut game, level);
        assert_eq!(lost, 0, "{level:?}");
    }
}

#[test]
fn an_atomic_bomb_spares_its_owner() {
    let map = flat_map_of(MapSize::Medium.dimensions());
    for level in SKILLED {
        let mut game = armed(&map, SUBJECT_X + 200, WeaponKind::AtomicBomb, 1);
        skip_opening(&mut game);
        assert_eq!(chosen(&game, level), Some(WeaponKind::AtomicBomb));
        let (lost, dealt) = play(&mut game, level);
        assert_eq!(lost, 0, "{level:?}");
        assert_eq!(dealt, game.settings().unit_hp, "{level:?}");

        let mut near = armed(&map, SUBJECT_X + 50, WeaponKind::AtomicBomb, 1);
        skip_opening(&mut near);
        let (lost, _) = play(&mut near, level);
        assert_eq!(lost, 0, "{level:?}");
    }
}

#[test]
fn a_frag_grenade_hurts_the_enemy_and_spares_the_thrower() {
    for level in SKILLED {
        let mut game = armed(&flat_map(), SUBJECT_X + 110, WeaponKind::FragGrenade, 2);
        assert_eq!(chosen(&game, level), Some(WeaponKind::FragGrenade));
        let (lost, dealt) = play(&mut game, level);
        assert_eq!(lost, 0, "{level:?}");
        assert!(dealt > 0, "{level:?}");
    }
}

#[test]
fn every_level_may_use_its_weapons() {
    let withheld = [
        WeaponKind::Mine,
        WeaponKind::Teleporter,
        WeaponKind::Drill,
        WeaponKind::Grapple,
        WeaponKind::TimePill,
        WeaponKind::Bubble,
        WeaponKind::Girder,
        WeaponKind::Sheep,
        WeaponKind::HomingMissile,
        WeaponKind::Turret,
        WeaponKind::Stairs,
        WeaponKind::Fort,
        WeaponKind::Interceptor,
        WeaponKind::Tesla,
        WeaponKind::Fan,
    ];
    for weapon in WeaponKind::ALL {
        assert_eq!(
            BotLevel::Faible.allows(weapon),
            !withheld.contains(&weapon),
            "{weapon:?}"
        );
        assert!(BotLevel::Moyen.allows(weapon), "{weapon:?}");
        assert!(BotLevel::Fort.allows(weapon), "{weapon:?}");
    }
}

fn skip_turns(game: &mut Game, turns: u32) {
    for _ in 0..turns {
        to_phase(game, Phase::Action);
        game.step(&TickInput {
            commands: vec![Command::SkipTurn],
            ..TickInput::default()
        });
    }
    to_phase(game, Phase::Action);
}

fn skip_opening(game: &mut Game) {
    skip_turns(game, Personality::Artilleur.traits().patience * 2);
}

fn stocked(map: &World, enemy_x: i32, settings: GameSettings) -> Game {
    let build = |spawns: &[IVec2]| {
        let mut game = Game::with_spawns(settings.clone(), 2, map, 1, spawns);
        to_phase(&mut game, Phase::Action);
        game
    };
    let probe = build(&[at(SUBJECT_X), at(enemy_x)]);
    let first = usize::from(active_player(&probe));
    let mut spawns = [at(enemy_x); 2];
    spawns[first] = at(SUBJECT_X);
    build(&spawns)
}

#[test]
fn the_atomic_bomb_waits_for_the_opening_to_end() {
    let map = flat_map_of(MapSize::Medium.dimensions());
    let settings = GameSettings {
        units_per_player: 1,
        sudden_death_turn: None,
        ..calm_settings()
    };
    for level in SKILLED {
        let bare = armed(&map, SUBJECT_X + 200, WeaponKind::AtomicBomb, 1);
        assert_ne!(
            chosen(&bare, level),
            Some(WeaponKind::AtomicBomb),
            "{level:?} with nothing else"
        );
        let mut game = stocked(&map, SUBJECT_X + 200, settings.clone());
        assert_ne!(
            chosen(&game, level),
            Some(WeaponKind::AtomicBomb),
            "{level:?}"
        );
        skip_turns(&mut game, Personality::Artilleur.traits().patience * 2 + 1);
        assert_eq!(
            chosen(&game, level),
            Some(WeaponKind::AtomicBomb),
            "{level:?}"
        );
    }
}

#[test]
fn a_cheap_kill_saves_the_rare_weapons() {
    let mut map = flat_map();
    fill(&mut map, IRect::new(284, 140, 296, 199), Material::Rock);
    let settings = GameSettings {
        units_per_player: 1,
        unit_hp: 10,
        ammo: ammo_of(&[
            (WeaponKind::Rocket, -1),
            (WeaponKind::XRay, 2),
            (WeaponKind::Airstrike, 1),
            (WeaponKind::Fist, -1),
        ]),
        ..calm_settings()
    };
    let build = |spawns: &[IVec2]| {
        let mut game = Game::with_spawns(settings.clone(), 4, &map, 1, spawns);
        to_phase(&mut game, Phase::Action);
        game
    };
    let spots = [at(210), at(120), at(290), at(380)];
    let probe = build(&spots);
    let first = usize::from(probe.active_unit().expect("active unit"));
    let mut spawns = spots;
    spawns.swap(0, first);
    let game = build(&spawns);
    let weapon = chosen(&game, BotLevel::Fort).expect("a shot");
    assert_eq!(weapon, WeaponKind::Rocket);
}

#[test]
fn a_bot_never_punches_the_air() {
    let ammo = ammo_of(&[(WeaponKind::Fist, -1)]);
    for level in [BotLevel::Faible, BotLevel::Moyen, BotLevel::Fort] {
        let game = subject_first(&flat_map(), at(60), at(420), ammo, 1);
        assert_ne!(chosen(&game, level), Some(WeaponKind::Fist), "{level:?}");
    }
}

#[test]
fn a_bot_flees_its_own_bomb() {
    let map = flat_map_of(MapSize::Medium.dimensions());
    let settings = GameSettings {
        units_per_player: 2,
        ammo: ammo_of(&[(WeaponKind::AtomicBomb, 1)]),
        ..calm_settings()
    };
    for (level, enemies) in [(BotLevel::Moyen, [370, 270]), (BotLevel::Fort, [370, 290])] {
        let mut game = crowd(&map, settings.clone(), &[300, 600], &enemies);
        skip_turns(
            &mut game,
            (Personality::Artilleur.traits().patience + 1) * 2,
        );
        let shooter = usize::from(game.active_unit().expect("active unit"));
        let mut bots = bots_of(&[level, level], SEED);
        for _ in 0..2000 {
            if game.phase() == Phase::Retreat {
                break;
            }
            let input = bot_input(&mut bots, &game);
            game.step(&input);
        }
        assert_eq!(game.phase(), Phase::Retreat, "{level:?}");
        let target = game.target().expect("target");
        let gap = |game: &Game| (game.units()[shooter].center().x - target.x).abs();
        let before = gap(&game);
        let mut closest = before;
        for _ in 0..600 {
            if game.phase() != Phase::Retreat {
                break;
            }
            let input = bot_input(&mut bots, &game);
            game.step(&input);
            closest = closest.min(gap(&game));
        }
        assert!(closest >= before, "{level:?} {closest} < {before}");
        to_phase(&mut game, Phase::Action);
        assert_eq!(
            game.units()[shooter].hp,
            game.settings().unit_hp,
            "{level:?} was hurt by its own bomb"
        );
    }
}

fn events_of_turn(game: &mut Game, level: BotLevel) -> Vec<GameEvent> {
    let mut bots = bots_of(&[level, level], SEED);
    let turn = game.turns_played();
    let mut events = Vec::new();
    for _ in 0..20_000 {
        if game.turns_played() != turn || game.phase() == Phase::MatchOver {
            return events;
        }
        let input = bot_input(&mut bots, game);
        game.step(&input);
        events.extend(game.drain_events());
    }
    panic!("turn never ended");
}

#[test]
fn a_clone_walks_to_the_enemy() {
    for level in SKILLED {
        let mut game = armed(&flat_map(), SUBJECT_X + 60, WeaponKind::Clone, 1);
        let shot = shot_of(&game, level).expect("a shot");
        assert_eq!(shot.weapon, WeaponKind::Clone, "{level:?}");
        assert!(
            (1..=POWER_TICKS).contains(&shot.power_ticks),
            "{level:?} {}",
            shot.power_ticks
        );
        let (lost, dealt) = play(&mut game, level);
        assert_eq!(lost, 0, "{level:?}");
        assert!(dealt > 0, "{level:?}");
    }
}

#[test]
fn a_clone_is_never_sent_when_it_would_explode_on_its_owner() {
    let mut map = flat_map();
    fill(
        &mut map,
        IRect::new(SUBJECT_X - 12, 160, SUBJECT_X - 5, 199),
        Material::Rock,
    );
    fill(
        &mut map,
        IRect::new(SUBJECT_X + 5, 160, SUBJECT_X + 12, 199),
        Material::Rock,
    );
    for level in SKILLED {
        let game = armed(&map, SUBJECT_X + 60, WeaponKind::Clone, 1);
        assert_ne!(chosen(&game, level), Some(WeaponKind::Clone), "{level:?}");
    }
}

fn payload_near_the_enemy(weapon: WeaponKind) {
    let game_at_range = || armed(&flat_map(), SUBJECT_X + 100, weapon, 2);
    for level in SKILLED {
        assert_eq!(chosen(&game_at_range(), level), Some(weapon), "{level:?}");
    }
    let mut game = game_at_range();
    let player = active_player(&game);
    let enemy = game
        .units()
        .iter()
        .find(|unit| unit.player != player)
        .expect("enemy")
        .center();
    let gaps: Vec<i32> = events_of_turn(&mut game, BotLevel::Fort)
        .into_iter()
        .filter_map(|event| match event {
            GameEvent::Payload {
                x,
                y,
                weapon: thrown,
            } if thrown == weapon => Some((x - enemy.x).abs().max((y - enemy.y).abs())),
            _ => None,
        })
        .collect();
    assert_eq!(gaps.len(), 1);
    assert!(gaps[0] < 13, "{gaps:?}");
}

#[test]
fn sand_buries_an_enemy() {
    payload_near_the_enemy(WeaponKind::SandBomb);
}

#[test]
fn water_is_thrown_at_an_enemy() {
    payload_near_the_enemy(WeaponKind::WaterBomb);
}

#[test]
fn a_bot_runs_from_its_own_clone() {
    let mut map = flat_map();
    fill(
        &mut map,
        IRect::new(SUBJECT_X + 15, 140, SUBJECT_X + 22, 199),
        Material::Rock,
    );
    fill(
        &mut map,
        IRect::new(SUBJECT_X + 8, 175, SUBJECT_X + 14, 186),
        Material::Rock,
    );
    for level in SKILLED {
        let mut game = armed(&map, SUBJECT_X - 90, WeaponKind::Clone, 1);
        let shooter = usize::from(game.active_unit().expect("active unit"));
        game.step(&TickInput {
            commands: vec![Command::SelectWeapon(WeaponKind::Clone)],
            ..TickInput::default()
        });
        game.step(&held(Buttons::RIGHT));
        for _ in 0..30 {
            game.step(&held(Buttons::FIRE));
        }
        game.step(&TickInput::default());
        assert_eq!(game.phase(), Phase::Retreat, "{level:?}");
        assert_eq!(game.walkers().len(), 1, "{level:?}");
        let events = events_of_turn(&mut game, level);
        assert!(
            events
                .iter()
                .any(|event| matches!(event, GameEvent::Explosion { .. })),
            "{level:?} the clone never exploded"
        );
        assert_eq!(
            game.units()[shooter].hp,
            game.settings().unit_hp,
            "{level:?}"
        );
    }
}

const HOLE_X: i32 = 130;
const HOLE_FLOOR: i32 = 236;
const GROUND: i32 = 200;

fn holed_map() -> World {
    let mut map = flat_map();
    fill(
        &mut map,
        IRect::new(HOLE_X - 20, GROUND, HOLE_X + 19, HOLE_FLOOR - 1),
        Material::Empty,
    );
    fill(&mut map, IRect::new(100, 154, 300, 159), Material::Rock);
    for drop in [HOLE_X, 260] {
        fill(
            &mut map,
            IRect::new(drop - 2, 154, drop + 9, 159),
            Material::Empty,
        );
    }
    map
}

#[test]
fn a_bot_swings_out_of_a_hole_then_shoots() {
    let ammo = ammo_of(&[
        (WeaponKind::Grapple, 2),
        (WeaponKind::Rocket, -1),
        (WeaponKind::Fist, -1),
    ]);
    let mut game = subject_first(&holed_map(), at(HOLE_X), at(260), ammo, 1);
    let shooter = usize::from(game.active_unit().expect("active unit"));
    assert!(game.units()[shooter].rect().max_y > GROUND);
    let mut bots = bots_of(&[BotLevel::Fort, BotLevel::Fort], SEED);
    let turn = game.turns_played();
    let mut hooked = false;
    let mut fired_from = None;
    for _ in 0..20_000 {
        if game.turns_played() != turn || fired_from.is_some() {
            break;
        }
        let input = bot_input(&mut bots, &game);
        game.step(&input);
        for event in game.drain_events() {
            match event {
                GameEvent::RopeHooked { .. } => hooked = true,
                GameEvent::WeaponFired { .. } => {
                    fired_from = Some(game.units()[shooter].rect());
                }
                _ => {}
            }
        }
    }
    assert!(hooked, "never hooked");
    let from = fired_from.expect("a shot after the swing");
    assert!(from.max_y < GROUND, "shot from the hole: {from:?}");
}

fn roofed_map() -> World {
    let mut map = flat_map();
    fill(&mut map, IRect::new(100, 130, 380, 135), Material::Rock);
    for drop in [SUBJECT_X, FAR_X] {
        fill(
            &mut map,
            IRect::new(drop - 2, 130, drop + 9, 135),
            Material::Empty,
        );
    }
    map
}

#[test]
fn a_bot_with_a_good_shot_keeps_its_hook() {
    let hook_only = ammo_of(&[(WeaponKind::Grapple, 2), (WeaponKind::Fist, -1)]);
    let mut armed = hook_only;
    for weapon in [WeaponKind::Rocket, WeaponKind::Grenade, WeaponKind::Rifle] {
        armed[weapon.index()] = -1;
    }
    for level in SKILLED {
        let weapon = |ammo| {
            let settings = GameSettings {
                units_per_player: 1,
                unit_hp: FRAIL_HP,
                ammo,
                ..calm_settings()
            };
            let game = crowd(&roofed_map(), settings, &[SUBJECT_X], &[FAR_X]);
            chosen(&game, level)
        };
        assert_eq!(weapon(hook_only), Some(WeaponKind::Grapple), "{level:?}");
        let shot = weapon(armed).expect("a shot");
        assert_ne!(shot, WeaponKind::Grapple, "{level:?}");
    }
}

fn drills_of(game: &mut Game, bot: &mut Bot) -> bool {
    let turn = game.turns_played();
    let mut drilled = false;
    for _ in 0..20_000 {
        if game.turns_played() != turn {
            break;
        }
        let input = bot.input(game);
        game.step(&input);
        drilled |= game.drill().is_some();
    }
    drilled
}

#[test]
fn a_stuck_bot_does_not_drill_forever() {
    let mut map = flat_map();
    fill(
        &mut map,
        IRect::new(SUBJECT_X - 30, 170, SUBJECT_X + 30, 239),
        Material::Rock,
    );
    fill(
        &mut map,
        IRect::new(SUBJECT_X, 191, SUBJECT_X + 4, 199),
        Material::Empty,
    );
    fill(
        &mut map,
        IRect::new(SUBJECT_X - 30, 240, SUBJECT_X + 30, 245),
        Material::Bedrock,
    );
    fill(
        &mut map,
        IRect::new(SUBJECT_X - 5, 200, SUBJECT_X + 4, 201),
        Material::Bedrock,
    );
    let ammo = ammo_of(&[(WeaponKind::Drill, -1)]);
    let spot = IVec2 {
        x: SUBJECT_X,
        y: 191,
    };
    let mut game = subject_first(&map, spot, at(FAR_X), ammo, 1);
    let mut bot = Bot::new(active_player(&game), BotLevel::Fort, SEED)
        .with_personality(Personality::Artilleur);
    let mut drills = Vec::new();
    for _ in 0..4 {
        drills.push(drills_of(&mut game, &mut bot));
        skip_turns(&mut game, 1);
    }
    assert!(drills[0], "{drills:?}");
    assert!(
        drills.windows(2).all(|pair| !(pair[0] && pair[1])),
        "{drills:?}"
    );
}

#[test]
fn a_swing_through_a_mine_is_refused() {
    let ammo = ammo_of(&[(WeaponKind::Grapple, 2), (WeaponKind::Fist, -1)]);
    let mut game = subject_first(&holed_map(), at(HOLE_X), at(260), ammo, 1);
    assert_eq!(chosen(&game, BotLevel::Fort), Some(WeaponKind::Grapple));
    for x in (HOLE_X - 20..=HOLE_X + 19).step_by(6) {
        game.place_mine(IVec2 { x, y: GROUND + 8 }, 1);
    }
    assert_ne!(chosen(&game, BotLevel::Fort), Some(WeaponKind::Grapple));
}

#[test]
fn a_bot_does_not_walk_along_with_its_clone() {
    for level in SKILLED {
        for power in [1, 5] {
            for gap in [30, 60] {
                let mut game = armed(&flat_map(), SUBJECT_X + gap, WeaponKind::Clone, 1);
                let shooter = usize::from(game.active_unit().expect("active unit"));
                game.step(&TickInput {
                    commands: vec![Command::SelectWeapon(WeaponKind::Clone)],
                    ..TickInput::default()
                });
                game.step(&held(Buttons::LEFT));
                for _ in 0..power {
                    game.step(&held(Buttons::FIRE));
                }
                game.step(&TickInput::default());
                assert_eq!(game.phase(), Phase::Retreat, "{level:?}");
                assert_eq!(game.walkers().len(), 1, "{level:?}");
                events_of_turn(&mut game, level);
                assert_eq!(
                    game.units()[shooter].hp,
                    game.settings().unit_hp,
                    "{level:?} {power} {gap}"
                );
            }
        }
    }
}

const TRAP_GAP: i32 = 45;

fn planned_by(game: &Game, level: BotLevel, personality: Personality) -> Option<WeaponKind> {
    Bot::new(active_player(game), level, SEED)
        .with_personality(personality)
        .plan_turn(game)
        .and_then(|plan| plan.shot)
        .map(|shot| shot.weapon)
}

#[test]
fn a_careful_bot_lays_a_trap_without_a_good_shot() {
    for level in SKILLED {
        let trap = armed(&flat_map(), SUBJECT_X + TRAP_GAP, WeaponKind::Mine, 2);
        let plan = Bot::new(active_player(&trap), level, SEED)
            .with_personality(Personality::Prudent)
            .plan_turn(&trap)
            .expect("a plan");
        assert_eq!(
            plan.shot.map(|shot| shot.weapon),
            Some(WeaponKind::Mine),
            "{level:?}"
        );
        assert!(plan.moves.is_empty(), "{level:?}");
        let armed_both = subject_first(
            &flat_map(),
            at(SUBJECT_X),
            at(SUBJECT_X + TRAP_GAP),
            ammo_of(&[(WeaponKind::Mine, 2), (WeaponKind::Rocket, -1)]),
            1,
        );
        assert_eq!(
            planned_by(&armed_both, level, Personality::Prudent),
            Some(WeaponKind::Rocket),
            "{level:?}"
        );
    }
}

fn deep_map() -> World {
    let mut map = flat_map();
    fill(&mut map, IRect::new(0, 200, 479, 269), Material::Dirt);
    fill(&mut map, IRect::new(230, 60, 260, 199), Material::Bedrock);
    map
}

fn digging_brains() -> Arc<Brains> {
    let mut brains = Brains::shipped().as_ref().clone();
    brains.moyen.tuning.digs_in_when_spotted = true;
    brains.fort.tuning.digs_in_when_spotted = true;
    Arc::new(brains)
}

fn hunted(game: &Game, level: BotLevel) -> Bot {
    let player = active_player(game);
    let own = game.active_unit().expect("active unit");
    let culprit = game
        .units()
        .iter()
        .find(|unit| unit.player != player)
        .expect("an enemy")
        .id;
    let mut bot = Bot::new(player, level, SEED)
        .with_personality(Personality::Artilleur)
        .with_brains(digging_brains());
    bot.observe(
        &[GameEvent::UnitDamaged {
            unit: own,
            amount: 10,
            by: Some(culprit),
        }],
        game,
    );
    bot
}

fn burrow_game() -> Game {
    let ammo = ammo_of(&[(WeaponKind::Drill, -1), (WeaponKind::Rocket, -1)]);
    subject_first(&deep_map(), at(SUBJECT_X), at(FAR_X), ammo, 1)
}

#[test]
fn a_hunted_bot_digs_in() {
    for level in SKILLED {
        let game = burrow_game();
        assert_ne!(
            chosen(&game, level),
            Some(WeaponKind::Drill),
            "{level:?} calm"
        );
        let plan = hunted(&game, level).plan_turn(&game).expect("a plan");
        assert_eq!(
            plan.shot.map(|shot| shot.weapon),
            Some(WeaponKind::Drill),
            "{level:?}"
        );
    }
}

#[test]
fn a_bot_sheltered_by_the_drill_comes_back_out() {
    for level in SKILLED {
        let mut game = burrow_game();
        let shooter = game.active_unit().expect("active unit");
        let mut bot = hunted(&game, level);
        assert!(drills_of(&mut game, &mut bot), "{level:?}");
        let mut fired = false;
        for _ in 0..3 {
            for _ in 0..4 {
                if game.active_unit() == Some(shooter) {
                    break;
                }
                skip_turns(&mut game, 1);
            }
            assert_eq!(game.active_unit(), Some(shooter), "{level:?}");
            let turn = game.turns_played();
            for _ in 0..20_000 {
                if game.turns_played() != turn {
                    break;
                }
                let input = bot.input(&game);
                game.step(&input);
                fired |= game.drain_events().iter().any(|event| {
                    matches!(
                        event,
                        GameEvent::WeaponFired { weapon, .. } if *weapon != WeaponKind::Drill
                    )
                });
            }
        }
        assert!(fired, "{level:?}");
    }
}

const WOUNDED_HP: i32 = 40;

fn built(game: &mut Game, level: BotLevel) -> Vec<BuildingKind> {
    play(game, level);
    game.buildings()
        .iter()
        .map(|building| building.kind)
        .collect()
}

fn wounded_duel(weapon: WeaponKind) -> Game {
    let settings = GameSettings {
        unit_hp: WOUNDED_HP,
        ..squads(1, weapon, 1)
    };
    crowd(&flat_map(), settings, &[SUBJECT_X], &[FAR_X])
}

fn crossfire() -> Game {
    crowd(
        &flat_map(),
        squads(2, WeaponKind::Fort, 1),
        &[SUBJECT_X, 100],
        &[260, 320],
    )
}

#[test]
fn a_bot_places_a_turret_that_sees_an_enemy() {
    for level in SKILLED {
        let mut game = armed(&flat_map(), SUBJECT_X + 100, WeaponKind::Turret, 1);
        assert_eq!(chosen(&game, level), Some(WeaponKind::Turret), "{level:?}");
        assert_eq!(built(&mut game, level), [BuildingKind::Turret], "{level:?}");
    }
}

#[test]
fn a_bot_keeps_its_turret_when_no_site_sees_an_enemy() {
    let mut map = flat_map();
    fill(&mut map, IRect::new(215, 0, 234, 199), Material::Rock);
    for level in SKILLED {
        let game = armed(&map, SUBJECT_X + 150, WeaponKind::Turret, 1);
        assert_ne!(chosen(&game, level), Some(WeaponKind::Turret), "{level:?}");
    }
}

#[test]
fn a_bot_plants_a_tesla_next_to_an_enemy() {
    for level in SKILLED {
        let mut game = armed(&flat_map(), SUBJECT_X + 70, WeaponKind::Tesla, 1);
        assert_eq!(chosen(&game, level), Some(WeaponKind::Tesla), "{level:?}");
        assert_eq!(built(&mut game, level), [BuildingKind::Tesla], "{level:?}");
        let far = armed(&flat_map(), FAR_X, WeaponKind::Tesla, 1);
        assert_ne!(chosen(&far, level), Some(WeaponKind::Tesla), "{level:?}");
    }
}

#[test]
fn a_wounded_bot_raises_a_missile_defence() {
    for level in SKILLED {
        let mut game = wounded_duel(WeaponKind::Interceptor);
        assert_eq!(
            chosen(&game, level),
            Some(WeaponKind::Interceptor),
            "{level:?}"
        );
        assert_eq!(
            built(&mut game, level),
            [BuildingKind::Interceptor],
            "{level:?}"
        );
        let healthy = armed(&flat_map(), FAR_X, WeaponKind::Interceptor, 1);
        assert_ne!(
            chosen(&healthy, level),
            Some(WeaponKind::Interceptor),
            "{level:?}"
        );
    }
}

#[test]
fn a_bot_under_two_enemies_raises_a_fort() {
    for level in SKILLED {
        let mut game = crossfire();
        assert_eq!(chosen(&game, level), Some(WeaponKind::Fort), "{level:?}");
        let events = events_of_turn(&mut game, level);
        assert!(
            events
                .iter()
                .any(|event| matches!(event, GameEvent::FortRaised { .. })),
            "{level:?}"
        );
        let alone = armed(&flat_map(), FAR_X, WeaponKind::Fort, 1);
        assert_ne!(chosen(&alone, level), Some(WeaponKind::Fort), "{level:?}");
    }
}

#[test]
fn stairs_and_the_wind_machine_are_never_planned() {
    for weapon in [WeaponKind::Stairs, WeaponKind::Fan] {
        for level in SKILLED {
            let game = armed(&flat_map(), SUBJECT_X + 70, weapon, 3);
            assert_ne!(chosen(&game, level), Some(weapon), "{level:?}");
        }
    }
}

#[test]
fn a_good_shot_comes_before_a_building() {
    let ammo = ammo_of(&[
        (WeaponKind::Rocket, 3),
        (WeaponKind::Turret, 1),
        (WeaponKind::Fist, -1),
    ]);
    let game = subject_first(&flat_map(), at(SUBJECT_X), at(SUBJECT_X + 100), ammo, 1);
    for level in SKILLED {
        assert_eq!(chosen(&game, level), Some(WeaponKind::Rocket), "{level:?}");
    }
}

#[test]
fn a_bot_does_not_build_the_same_building_twice() {
    for level in SKILLED {
        let mut game = armed(&flat_map(), SUBJECT_X + 100, WeaponKind::Turret, 3);
        let mut bots = bots_of(&[level, level], SEED);
        for _ in 0..6 {
            run_turn(&mut game, &mut bots, |_| {});
        }
        assert!(
            game.buildings().len() <= 2,
            "{level:?}: {:?}",
            game.buildings()
        );
    }
}

#[test]
fn a_weak_bot_never_builds() {
    for weapon in [
        WeaponKind::Turret,
        WeaponKind::Tesla,
        WeaponKind::Interceptor,
    ] {
        let mut game = armed(&flat_map(), SUBJECT_X + 70, weapon, 1);
        assert_eq!(built(&mut game, BotLevel::Faible), []);
    }
}
