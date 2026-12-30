use crate::support::turns;

use crate::support::{calm_settings, fill, flat_map, to_phase};
use sf_core::{IRect, IVec2};
use sf_game::{
    Bot, BotLevel, Buttons, Game, GameEvent, GameSettings, Personality, Phase, ShotPlan, WeaponKind,
};
use sf_sim::{Material, World};
use turns::{active_player, ammo_of, bot_input, bots_of, hp_of_player, run_turn};

const SEED: u64 = 7;
const SHOOTER_X: i32 = 150;
const FAR_X: i32 = 300;
const NEAR_X: i32 = 230;
const FRAIL_HP: i32 = 20;
const SPENT_HP: i32 = 10;
const SKILLED: [BotLevel; 2] = [BotLevel::Moyen, BotLevel::Fort];
const EVERY_LEVEL: [BotLevel; 3] = [BotLevel::Faible, BotLevel::Moyen, BotLevel::Fort];
const WORMS: [WeaponKind; 8] = [
    WeaponKind::Bat,
    WeaponKind::MachineGun,
    WeaponKind::Girder,
    WeaponKind::BlessedGrenade,
    WeaponKind::Banana,
    WeaponKind::Napalm,
    WeaponKind::Sheep,
    WeaponKind::HomingMissile,
];

fn settings(weapons: &[WeaponKind], unit_hp: i32, units_per_player: u8) -> GameSettings {
    let mut entries: Vec<(WeaponKind, i8)> = weapons.iter().map(|&weapon| (weapon, 1)).collect();
    entries.push((WeaponKind::Fist, -1));
    GameSettings {
        units_per_player,
        unit_hp,
        ammo: ammo_of(&entries),
        ..calm_settings()
    }
}

fn staged(map: &World, settings: &GameSettings, own: &[i32], enemies: &[i32]) -> Game {
    let build = |spawns: &[IVec2]| {
        let mut game = Game::with_spawns(settings.clone(), 2, map, 1, spawns);
        to_phase(&mut game, Phase::Action);
        game
    };
    let total = own.len() + enemies.len();
    let at = |x| IVec2 { x, y: 0 };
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

fn duel(map: &World, weapon: WeaponKind, enemy_x: i32) -> Game {
    staged(map, &settings(&[weapon], 100, 1), &[SHOOTER_X], &[enemy_x])
}

fn crowded(map: &World, weapon: WeaponKind, mate_x: i32, enemy_x: i32) -> Game {
    staged(
        map,
        &settings(&[weapon], 100, 2),
        &[SHOOTER_X, mate_x],
        &[enemy_x, enemy_x + 100],
    )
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

struct Played {
    fired: Vec<WeaponKind>,
    own_loss: i32,
    enemy_loss: i32,
}

fn play(game: &mut Game, level: BotLevel) -> Played {
    let player = active_player(game);
    let own = hp_of_player(game, player);
    let enemy = hp_of_player(game, 1 - player);
    let mut bots = bots_of(&[level, level], SEED);
    let mut fired = Vec::new();
    let turn = game.turns_played();
    let round = game.round();
    let mut left = (own, enemy);
    for _ in 0..20_000 {
        if game.turns_played() != turn || game.phase() == Phase::MatchOver {
            break;
        }
        let input = bot_input(&mut bots, game);
        game.step(&input);
        fired.extend(
            game.drain_events()
                .into_iter()
                .filter_map(|event| match event {
                    GameEvent::WeaponFired { weapon, .. } => Some(weapon),
                    _ => None,
                }),
        );
        if game.round() == round {
            left = (hp_of_player(game, player), hp_of_player(game, 1 - player));
        }
    }
    assert!(game.turns_played() != turn || game.phase() == Phase::MatchOver);
    Played {
        fired,
        own_loss: own - left.0,
        enemy_loss: enemy - left.1,
    }
}

fn assert_plays(mut game: Game, level: BotLevel, weapon: WeaponKind) -> Played {
    assert_eq!(chosen(&game, level), Some(weapon), "{level:?}");
    let played = play(&mut game, level);
    let shots = usize::from(weapon.spec().shots);
    assert_eq!(played.fired, vec![weapon; shots], "{level:?}");
    assert_eq!(played.own_loss, 0, "{level:?} {weapon:?}");
    played
}

fn assert_abstains(game: &Game, level: BotLevel, weapon: WeaponKind) {
    assert_ne!(chosen(game, level), Some(weapon), "{level:?}");
}

fn lava_field() -> World {
    let mut map = flat_map();
    fill(&mut map, IRect::new(168, 200, 330, 215), Material::Lava);
    map
}

fn walled_map() -> World {
    let mut map = flat_map();
    fill(&mut map, IRect::new(215, 140, 234, 199), Material::Rock);
    map
}

fn gorge_map() -> World {
    let mut map = flat_map();
    fill(&mut map, IRect::new(162, 200, 183, 269), Material::Empty);
    map
}

#[test]
fn a_bat_sends_an_enemy_into_the_lava() {
    for level in SKILLED {
        let game = duel(&lava_field(), WeaponKind::Bat, SHOOTER_X + 8);
        let played = assert_plays(game, level, WeaponKind::Bat);
        assert!(played.enemy_loss > 30, "{level:?} {}", played.enemy_loss);
    }
}

#[test]
fn a_bat_never_hits_a_teammate() {
    for level in SKILLED {
        let game = crowded(
            &lava_field(),
            WeaponKind::Bat,
            SHOOTER_X + 7,
            SHOOTER_X + 12,
        );
        assert_abstains(&game, level, WeaponKind::Bat);
    }
}

#[test]
fn a_bot_lobs_its_salvo_at_the_enemy() {
    for level in SKILLED {
        let game = duel(&flat_map(), WeaponKind::GrenadeLauncher, FAR_X);
        let played = assert_plays(game, level, WeaponKind::GrenadeLauncher);
        assert!(played.enemy_loss > 0, "{level:?} {}", played.enemy_loss);
    }
}

#[test]
fn a_machine_gun_fires_up_close() {
    for level in SKILLED {
        let game = duel(&flat_map(), WeaponKind::MachineGun, SHOOTER_X + 40);
        let played = assert_plays(game, level, WeaponKind::MachineGun);
        assert!(played.enemy_loss >= 20, "{level:?} {}", played.enemy_loss);
    }
}

#[test]
fn a_bot_holds_the_trigger_until_the_clip_is_empty() {
    for level in SKILLED {
        let mut game = duel(&flat_map(), WeaponKind::MachineGun, SHOOTER_X + 40);
        let mut bots = bots_of(&[level, level], SEED);
        let mut pressed = Vec::new();
        for _ in 0..4_000 {
            if game.phase() != Phase::Action {
                break;
            }
            let input = bot_input(&mut bots, &game);
            if game.selected_weapon() == WeaponKind::MachineGun && game.shots_left() < 40 {
                pressed.push(input.buttons.contains(Buttons::FIRE));
            }
            game.step(&input);
        }
        assert_eq!(game.shots_left(), 0, "{level:?}");
        assert!(pressed.len() >= 150, "{level:?} {}", pressed.len());
        assert!(pressed.iter().all(|&held| held), "{level:?}");
    }
}

#[test]
fn a_machine_gun_holds_its_fire_behind_a_teammate() {
    const MATE_X: i32 = SHOOTER_X + 20;
    for level in SKILLED {
        let game = crowded(&flat_map(), WeaponKind::MachineGun, MATE_X, SHOOTER_X + 34);
        let plan = Bot::new(active_player(&game), level, SEED)
            .with_personality(Personality::Artilleur)
            .plan_turn(&game)
            .expect("plan");
        let fires = plan
            .shot
            .is_some_and(|shot| shot.weapon == WeaponKind::MachineGun);
        assert!(!fires || plan.destination.x > MATE_X, "{level:?} {plan:?}");
        let mut played = game.clone();
        assert_eq!(play(&mut played, level).own_loss, 0, "{level:?}");
    }
}

#[test]
fn a_bot_about_to_die_shelters_behind_a_girder() {
    for level in SKILLED {
        let game = staged(
            &flat_map(),
            &settings(&[WeaponKind::Girder], FRAIL_HP, 1),
            &[SHOOTER_X],
            &[FAR_X],
        );
        assert_plays(game, level, WeaponKind::Girder);
    }
}

#[test]
fn a_girder_bridges_a_gorge() {
    for level in SKILLED {
        let game = duel(&gorge_map(), WeaponKind::Girder, 400);
        let shot = shot_of(&game, level).expect("a shot");
        assert_eq!(shot.weapon, WeaponKind::Girder, "{level:?}");
        let target = shot.target.expect("a target");
        assert!((150..200).contains(&target.x), "{level:?} {target:?}");
    }
}

#[test]
fn a_girder_that_improves_nothing_is_kept() {
    for level in SKILLED {
        let game = duel(&flat_map(), WeaponKind::Girder, FAR_X);
        assert_abstains(&game, level, WeaponKind::Girder);
    }
}

#[test]
fn explosives_reach_a_distant_enemy() {
    for weapon in [
        WeaponKind::BlessedGrenade,
        WeaponKind::Banana,
        WeaponKind::Napalm,
    ] {
        for level in SKILLED {
            let game = duel(&flat_map(), weapon, FAR_X);
            let played = assert_plays(game, level, weapon);
            assert!(
                level != BotLevel::Fort || played.enemy_loss > 0,
                "{level:?} {weapon:?}"
            );
        }
    }
}

#[test]
fn explosives_spare_the_teammates() {
    for weapon in [
        WeaponKind::BlessedGrenade,
        WeaponKind::Banana,
        WeaponKind::Napalm,
        WeaponKind::Sheep,
        WeaponKind::HomingMissile,
    ] {
        for level in SKILLED {
            let game = staged(
                &flat_map(),
                &settings(&[weapon], 100, 3),
                &[SHOOTER_X, FAR_X - 9, FAR_X + 9],
                &[FAR_X - 3, FAR_X, FAR_X + 3],
            );
            assert_abstains(&game, level, weapon);
        }
    }
}

#[test]
fn rare_weapons_are_not_wasted_on_a_dying_enemy() {
    for weapon in [WeaponKind::BlessedGrenade, WeaponKind::Napalm] {
        for level in SKILLED {
            let game = staged(
                &flat_map(),
                &settings(&[weapon, WeaponKind::Rocket], SPENT_HP, 1),
                &[SHOOTER_X],
                &[FAR_X],
            );
            assert_eq!(
                chosen(&game, level),
                Some(WeaponKind::Rocket),
                "{level:?} {weapon:?}"
            );
        }
    }
}

#[test]
fn a_sheep_is_detonated_next_to_its_enemy() {
    for level in SKILLED {
        let game = duel(&flat_map(), WeaponKind::Sheep, NEAR_X);
        let played = assert_plays(game, level, WeaponKind::Sheep);
        assert!(played.enemy_loss >= 30, "{level:?} {}", played.enemy_loss);
    }
}

#[test]
fn a_released_sheep_is_not_held_down() {
    let mut game = duel(&flat_map(), WeaponKind::Sheep, NEAR_X);
    let mut bots = bots_of(&[BotLevel::Fort, BotLevel::Fort], SEED);
    for _ in 0..20_000 {
        if !game.walkers().is_empty() {
            break;
        }
        let input = bot_input(&mut bots, &game);
        game.step(&input);
    }
    let input = bot_input(&mut bots, &game);
    assert!(!input.buttons.contains(Buttons::FIRE));
}

#[test]
fn a_homing_missile_goes_around_a_wall() {
    for level in SKILLED {
        let game = duel(&walled_map(), WeaponKind::HomingMissile, FAR_X);
        let target = shot_of(&game, level).and_then(|shot| shot.target);
        assert!(target.is_some(), "{level:?}");
        let played = assert_plays(game, level, WeaponKind::HomingMissile);
        assert!(played.enemy_loss > 0, "{level:?}");
    }
}

#[test]
fn a_clear_shot_keeps_the_homing_missile() {
    for level in SKILLED {
        let game = staged(
            &flat_map(),
            &settings(&[WeaponKind::HomingMissile, WeaponKind::Rocket], 100, 1),
            &[SHOOTER_X],
            &[FAR_X],
        );
        assert_eq!(chosen(&game, level), Some(WeaponKind::Rocket), "{level:?}");
    }
}

#[test]
fn a_weak_bot_has_no_girder_sheep_or_missile() {
    for weapon in [
        WeaponKind::Girder,
        WeaponKind::Sheep,
        WeaponKind::HomingMissile,
    ] {
        assert!(!BotLevel::Faible.allows(weapon), "{weapon:?}");
        let game = duel(&flat_map(), weapon, FAR_X);
        assert_abstains(&game, BotLevel::Faible, weapon);
    }
}

#[test]
fn every_new_weapon_ends_the_bot_turn() {
    for weapon in WORMS {
        for level in EVERY_LEVEL {
            for map in [flat_map(), walled_map(), lava_field(), gorge_map()] {
                let mut game = duel(&map, weapon, SHOOTER_X + 60);
                let mut bots = bots_of(&[level, level], SEED);
                run_turn(&mut game, &mut bots, |_| {});
            }
        }
    }
}

#[test]
fn twenty_bot_matches_with_every_weapon_finish() {
    for seed in 0..20 {
        let settings = GameSettings {
            units_per_player: 1,
            rounds_to_win: 1,
            ammo: [2; WeaponKind::COUNT],
            sudden_death_turn: Some(12),
            ..GameSettings::default()
        };
        let world = sf_game::mapgen::generate(&settings, 2, seed);
        let mut game = Game::new(settings, 2, &world, seed);
        let level = EVERY_LEVEL[seed as usize % EVERY_LEVEL.len()];
        let mut bots = bots_of(&[level, BotLevel::Fort], seed);
        let finished = (0..200_000).any(|_| {
            let input = bot_input(&mut bots, &game);
            game.step(&input);
            game.drain_events();
            game.phase() == Phase::MatchOver
        });
        assert!(finished, "seed {seed}");
    }
}
