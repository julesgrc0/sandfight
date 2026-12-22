mod support;

use sf_core::{IRect, IVec2};
use sf_game::tuning::{DRILL_TICKS, DRILL_TICKS_PER_ROW, MAX_HP};
use sf_game::{
    Buttons, Command, CrateKind, CrateRate, Game, GameEvent, GameSettings, Motion, Phase,
    TickInput, WeaponKind, teleport_rect,
};
use sf_sim::Material;
use support::{calm_settings, flat_map, held, idle, step_until, to_phase};

const GROUND_OFFSET: i32 = 70;
const SQUAD_SIZE: u8 = 4;

fn duel_settings() -> GameSettings {
    GameSettings {
        units_per_player: 1,
        ..calm_settings()
    }
}

fn action_game(settings: GameSettings) -> Game {
    action_game_at(settings, 225, 315)
}

fn action_game_at(settings: GameSettings, first_x: i32, second_x: i32) -> Game {
    let spawns = [IVec2 { x: first_x, y: 0 }, IVec2 { x: second_x, y: 0 }];
    let mut game = Game::with_spawns(settings, 2, &flat_map(), 1, &spawns);
    to_phase(&mut game, Phase::Action);
    game.drain_events();
    game
}

fn ground_top(game: &Game) -> i32 {
    game.world().height() - GROUND_OFFSET
}

fn command(command: Command) -> TickInput {
    TickInput {
        buttons: Buttons::empty(),
        commands: vec![command],
    }
}

fn select(game: &mut Game, weapon: WeaponKind) {
    game.step(&command(Command::SelectWeapon(weapon)));
    assert_eq!(game.selected_weapon(), weapon);
}

fn hold_for(game: &mut Game, buttons: Buttons, ticks: u32) {
    for _ in 0..ticks {
        game.step(&held(buttons));
    }
}

fn throw(game: &mut Game, power_ticks: u32) {
    hold_for(game, Buttons::FIRE, power_ticks);
    game.step(&idle());
}

fn active_player(game: &Game) -> u8 {
    game.active_player().expect("active player")
}

fn active_unit(game: &Game) -> u8 {
    game.active_unit().expect("active unit")
}

fn squad_game() -> Game {
    let mut settings = GameSettings {
        units_per_player: 2,
        unit_hp: MAX_HP,
        crates: CrateRate::Off,
        ..calm_settings()
    };
    settings.ammo[WeaponKind::Dynamite.index()] = 1;
    let spawns = [60, 160, 260, 360].map(|x| IVec2 { x, y: 0 });
    let mut game = Game::with_spawns(settings, 2, &flat_map(), 1, &spawns);
    to_phase(&mut game, Phase::Action);
    game.drain_events();
    game
}

fn skip_to_unit(game: &mut Game, unit: u8) {
    for _ in 0..SQUAD_SIZE {
        if game.active_unit() == Some(unit) {
            return;
        }
        let current = active_unit(game);
        game.step(&command(Command::SkipTurn));
        assert!(step_until(game, 5000, |game| {
            game.phase() == Phase::Action && game.active_unit() != Some(current)
        }));
    }
    assert_eq!(game.active_unit(), Some(unit));
}

fn next_turn(game: &mut Game) -> u8 {
    let current = active_unit(game);
    assert!(step_until(game, 5000, |game| {
        game.phase() == Phase::TurnIntro && game.active_unit() != Some(current)
    }));
    active_unit(game)
}

#[test]
fn firing_only_empties_the_active_unit() {
    let mut game = squad_game();
    skip_to_unit(&mut game, 0);
    select(&mut game, WeaponKind::Dynamite);
    game.step(&held(Buttons::FIRE));
    assert_eq!(game.ammo(0, WeaponKind::Dynamite), 0);
    assert_eq!(game.ammo(1, WeaponKind::Dynamite), 1);
    assert_eq!(game.ammo(2, WeaponKind::Dynamite), 1);
    assert_eq!(game.ammo(3, WeaponKind::Dynamite), 1);
    assert_eq!(game.ammo(SQUAD_SIZE, WeaponKind::Dynamite), 0);
}

#[test]
fn a_crate_fills_the_unit_that_picks_it() {
    let mut game = squad_game();
    skip_to_unit(&mut game, 0);
    let rect = game.units()[1].rect();
    game.spawn_crate(
        IVec2 {
            x: rect.min_x,
            y: rect.min_y,
        },
        CrateKind::Ammo(WeaponKind::Dynamite),
    );
    game.step(&idle());
    assert_eq!(game.ammo(1, WeaponKind::Dynamite), 2);
    assert_eq!(game.ammo(0, WeaponKind::Dynamite), 1);
}

#[test]
fn a_new_round_restores_every_inventory() {
    let mut game = squad_game();
    select(&mut game, WeaponKind::Dynamite);
    let shooter = active_unit(&game);
    let loser = 1 - active_player(&game);
    game.step(&held(Buttons::FIRE));
    assert_eq!(game.ammo(shooter, WeaponKind::Dynamite), 0);
    game.forfeit(loser);
    assert!(step_until(&mut game, 20_000, |game| game.round() == 2));
    for unit in 0..SQUAD_SIZE {
        assert_eq!(game.ammo(unit, WeaponKind::Dynamite), 1, "unit {unit}");
    }
}

#[test]
fn the_next_unit_falls_back_to_the_rocket_when_empty() {
    let mut game = squad_game();
    let first = active_unit(&game);
    select(&mut game, WeaponKind::Dynamite);
    game.step(&held(Buttons::FIRE));
    for _ in 1..SQUAD_SIZE {
        let unit = next_turn(&mut game);
        assert_ne!(unit, first);
        assert_eq!(game.selected_weapon(), WeaponKind::Dynamite, "unit {unit}");
        to_phase(&mut game, Phase::Action);
        game.step(&held(Buttons::FIRE));
        assert_eq!(game.ammo(unit, WeaponKind::Dynamite), 0);
    }
    assert_eq!(next_turn(&mut game), first);
    assert_eq!(game.selected_weapon(), WeaponKind::Rocket);
}

fn fired(events: &[GameEvent], wanted: WeaponKind) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, GameEvent::WeaponFired { weapon, .. } if *weapon == wanted))
        .count()
}

#[test]
fn an_unavailable_weapon_cannot_be_selected() {
    let mut settings = duel_settings();
    settings.ammo = [9; WeaponKind::COUNT];
    let mut game = action_game(settings);
    let before = game.selected_weapon();
    for weapon in WeaponKind::ALL
        .into_iter()
        .filter(|weapon| !weapon.available())
    {
        game.step(&command(Command::SelectWeapon(weapon)));
        assert_eq!(game.selected_weapon(), before, "{weapon:?}");
        assert!(game.projectiles().is_empty(), "{weapon:?}");
    }
}

#[test]
fn a_two_shot_weapon_fires_twice_with_one_round() {
    let mut settings = duel_settings();
    settings.ammo[WeaponKind::Rifle.index()] = 1;
    let mut game = action_game(settings);
    let unit = active_unit(&game);
    select(&mut game, WeaponKind::Rifle);
    hold_for(&mut game, Buttons::DOWN, 30);
    game.drain_events();
    press_fire(&mut game);
    press_fire(&mut game);
    assert_eq!(fired(&game.drain_events(), WeaponKind::Rifle), 2);
    assert_eq!(game.ammo(unit, WeaponKind::Rifle), 0);
    assert_eq!(game.phase(), Phase::Retreat);
}

#[test]
fn an_emptied_weapon_cannot_be_selected_again() {
    let mut game = squad_game();
    let first = active_unit(&game);
    select(&mut game, WeaponKind::Dynamite);
    game.step(&held(Buttons::FIRE));
    for _ in 1..SQUAD_SIZE {
        next_turn(&mut game);
        to_phase(&mut game, Phase::Action);
        game.step(&held(Buttons::FIRE));
    }
    assert_eq!(next_turn(&mut game), first);
    to_phase(&mut game, Phase::Action);
    assert_eq!(game.ammo(first, WeaponKind::Dynamite), 0);
    game.drain_events();
    game.step(&command(Command::SelectWeapon(WeaponKind::Dynamite)));
    assert_ne!(game.selected_weapon(), WeaponKind::Dynamite);
    press_fire(&mut game);
    assert_eq!(fired(&game.drain_events(), WeaponKind::Dynamite), 0);
    assert!(
        game.projectiles()
            .iter()
            .all(|projectile| projectile.weapon != WeaponKind::Dynamite)
    );
}

#[test]
fn every_power_weapon_charges_and_fires() {
    for weapon in WeaponKind::ALL
        .into_iter()
        .filter(|weapon| weapon.available() && weapon.spec().aiming.charges())
    {
        let mut game = action_game(duel_settings());
        select(&mut game, weapon);
        throw(&mut game, 30);
        assert_eq!(game.projectiles().len(), 1, "{weapon:?}");
        assert_eq!(game.projectiles()[0].weapon, weapon);
        assert_eq!(game.phase(), Phase::Retreat, "{weapon:?}");
    }
}

#[test]
fn grenade_bounces_and_explodes_after_fuse() {
    let mut game = action_game(duel_settings());
    select(&mut game, WeaponKind::Grenade);
    game.step(&command(Command::SetFuse(2)));
    hold_for(&mut game, Buttons::UP, 45);
    throw(&mut game, 40);
    game.drain_events();
    let ground = ground_top(&game);
    let mut previous_vy = game.projectiles()[0].vel.y;
    let mut bounced = false;
    let mut explosions = Vec::new();
    for tick in 1..=200 {
        game.step(&idle());
        if let Some(grenade) = game.projectiles().first() {
            if previous_vy.signum() > 0 && grenade.vel.y.signum() < 0 {
                bounced = true;
            }
            previous_vy = grenade.vel.y;
            assert!(grenade.pos.floor().y <= ground, "tick {tick}");
        }
        for event in game.drain_events() {
            if let GameEvent::Explosion { radius, .. } = event {
                explosions.push((tick, radius));
            }
        }
    }
    assert!(bounced);
    let blast = explosions
        .iter()
        .find(|&&(_, radius)| radius == 9)
        .expect("grenade explosion");
    assert!((115..=125).contains(&blast.0), "explosion at {}", blast.0);
}

#[test]
fn payload_spawns_material_without_damage() {
    let mut game = action_game(duel_settings());
    select(&mut game, WeaponKind::SandBomb);
    hold_for(&mut game, Buttons::UP, 30);
    let before = game.world().count(Material::Sand);
    throw(&mut game, 40);
    game.drain_events();
    let mut events = Vec::new();
    for _ in 0..600 {
        if game.projectiles().is_empty() {
            break;
        }
        game.step(&idle());
        events.extend(game.drain_events());
    }
    assert!(game.projectiles().is_empty());
    assert!(game.world().count(Material::Sand) >= before + 100);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, GameEvent::UnitDamaged { .. }))
    );
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::Payload {
            weapon: WeaponKind::SandBomb,
            ..
        }
    )));
}

#[test]
fn dynamite_rests_then_explodes_after_five_seconds() {
    let mut game = action_game(duel_settings());
    select(&mut game, WeaponKind::Dynamite);
    let unit = &game.units()[usize::from(game.active_unit().unwrap())];
    let placed_x = unit.center().x + unit.facing.sign() * 3;
    game.step(&held(Buttons::FIRE));
    assert_eq!(game.phase(), Phase::Retreat);
    game.drain_events();
    let mut found = Vec::new();
    for tick in 1..=310 {
        game.step(&idle());
        if tick == 30 {
            let dynamite = &game.projectiles()[0];
            assert!((dynamite.pos.floor().x - placed_x).abs() <= 1);
            assert_eq!(dynamite.vel.x.raw(), 0);
            assert_eq!(dynamite.vel.y.raw(), 0);
        }
        for event in game.drain_events() {
            if matches!(event, GameEvent::Explosion { radius: 18, .. }) {
                found.push(tick + 1);
            }
        }
    }
    assert_eq!(found.len(), 1);
    assert!((298..=302).contains(&found[0]), "explosion at {}", found[0]);
}

#[test]
fn selected_weapon_resets_when_the_next_player_has_no_ammo() {
    let mut settings = duel_settings();
    settings.ammo[WeaponKind::Dynamite.index()] = 1;
    let mut game = action_game(settings);
    let first = active_player(&game);
    let shooter = active_unit(&game);
    select(&mut game, WeaponKind::Dynamite);
    game.step(&held(Buttons::FIRE));
    assert!(step_until(&mut game, 5000, |game| {
        game.phase() == Phase::TurnIntro && game.active_player() != Some(first)
    }));
    assert_eq!(game.selected_weapon(), WeaponKind::Dynamite);
    to_phase(&mut game, Phase::Action);
    game.step(&held(Buttons::FIRE));
    assert!(step_until(&mut game, 5000, |game| {
        game.phase() == Phase::TurnIntro && game.active_player() == Some(first)
    }));
    assert_eq!(game.ammo(shooter, WeaponKind::Dynamite), 0);
    assert_eq!(game.selected_weapon(), WeaponKind::Rocket);
}

#[test]
fn finite_ammo_decrements_once() {
    let mut settings = duel_settings();
    settings.ammo[WeaponKind::Dynamite.index()] = 2;
    let mut game = action_game(settings);
    let unit = active_unit(&game);
    select(&mut game, WeaponKind::Dynamite);
    game.step(&held(Buttons::FIRE));
    assert_eq!(game.ammo(unit, WeaponKind::Dynamite), 1);
}

fn press_fire(game: &mut Game) {
    game.step(&held(Buttons::FIRE));
    game.step(&idle());
}

fn face_other_unit(game: &mut Game) {
    let me = &game.units()[usize::from(game.active_unit().unwrap())];
    let other = game.units().iter().find(|unit| unit.id != me.id).unwrap();
    let key = if other.pos.floor().x > me.pos.floor().x {
        Buttons::RIGHT
    } else {
        Buttons::LEFT
    };
    game.step(&held(key));
    game.step(&idle());
}

fn other_unit_index(game: &Game) -> usize {
    let active = game.active_unit().unwrap();
    game.units()
        .iter()
        .position(|unit| unit.id != active)
        .unwrap()
}

fn rock_in(game: &Game, rect: IRect) -> u32 {
    game.world()
        .count_in_rect(rect, |material| material == Material::Rock)
}

fn set_target(game: &mut Game, x: i32, y: i32) {
    game.step(&command(Command::SetTarget(IVec2 { x, y })));
}

#[test]
fn rifle_fires_two_instant_shots() {
    let mut game = action_game(duel_settings());
    select(&mut game, WeaponKind::Rifle);
    hold_for(&mut game, Buttons::DOWN, 30);
    game.drain_events();
    let mut explosions = 0;
    let mut count = |game: &mut Game| {
        explosions += game
            .drain_events()
            .iter()
            .filter(|event| matches!(event, GameEvent::Explosion { radius: 2, .. }))
            .count();
    };
    game.step(&held(Buttons::FIRE));
    assert!(game.projectiles().is_empty());
    count(&mut game);
    game.step(&idle());
    assert_eq!(game.phase(), Phase::Action);
    assert!(game.projectiles().is_empty());
    game.step(&held(Buttons::FIRE));
    count(&mut game);
    assert_eq!(game.phase(), Phase::Retreat);
    assert!(game.projectiles().is_empty());
    assert_eq!(explosions, 2);
}

#[test]
fn rifle_ammo_consumed_once() {
    let mut settings = duel_settings();
    settings.ammo[WeaponKind::Rifle.index()] = 3;
    let mut game = action_game(settings);
    let unit = active_unit(&game);
    select(&mut game, WeaponKind::Rifle);
    hold_for(&mut game, Buttons::DOWN, 30);
    press_fire(&mut game);
    press_fire(&mut game);
    assert_eq!(game.phase(), Phase::Retreat);
    assert_eq!(game.ammo(unit, WeaponKind::Rifle), 2);
}

#[test]
fn fist_hits_adjacent_enemy_and_knocks_back() {
    let mut game = action_game_at(duel_settings(), 225, 231);
    face_other_unit(&mut game);
    select(&mut game, WeaponKind::Fist);
    let victim = other_unit_index(&game);
    let hp = game.units()[victim].hp;
    let sign = game.units()[usize::from(game.active_unit().unwrap())]
        .facing
        .sign();
    game.step(&held(Buttons::FIRE));
    let victim = &game.units()[victim];
    assert_eq!(victim.hp, hp - 30);
    assert_eq!(victim.motion, Motion::Airborne);
    assert_eq!(victim.vel.x.signum(), sign);
}

#[test]
fn rock_wall_builds_rock_and_spares_units() {
    let mut game = action_game(duel_settings());
    select(&mut game, WeaponKind::RockWall);
    let ground = game.world().height() - 70;
    let sky = IRect::new(0, 0, game.world().width() - 1, ground - 1);
    let before = rock_in(&game, sky);
    game.step(&held(Buttons::FIRE));
    let built = rock_in(&game, sky) - before;
    assert!((20..=100).contains(&built), "built {built}");
    for unit in game.units() {
        assert_eq!(rock_in(&game, unit.rect()), 0);
    }
}

#[test]
fn rock_wall_spares_unit_in_the_way() {
    let mut game = action_game_at(duel_settings(), 225, 233);
    face_other_unit(&mut game);
    select(&mut game, WeaponKind::RockWall);
    game.step(&held(Buttons::FIRE));
    for unit in game.units() {
        assert_eq!(rock_in(&game, unit.rect()), 0);
    }
}

#[test]
fn teleporter_moves_to_free_target_and_rejects_blocked() {
    let mut game = action_game(duel_settings());
    let unit = active_unit(&game);
    select(&mut game, WeaponKind::Teleporter);
    let ground = game.world().height() - 70;
    let failed = |game: &mut Game| game.drain_events().contains(&GameEvent::TeleportFailed);

    set_target(&mut game, 240, ground + 10);
    game.drain_events();
    game.step(&held(Buttons::FIRE));
    assert!(failed(&mut game));
    assert_eq!(game.phase(), Phase::Action);
    assert_eq!(game.ammo(unit, WeaponKind::Teleporter), 1);
    game.step(&idle());

    let other = &game.units()[other_unit_index(&game)];
    let on_unit = other.center();
    set_target(&mut game, on_unit.x, on_unit.y);
    game.drain_events();
    game.step(&held(Buttons::FIRE));
    assert!(failed(&mut game));
    game.step(&idle());

    set_target(&mut game, -50, -50);
    game.drain_events();
    game.step(&held(Buttons::FIRE));
    assert!(failed(&mut game));
    game.step(&idle());
    assert_eq!(game.phase(), Phase::Action);

    set_target(&mut game, 240, 60);
    let id = game.active_unit().unwrap();
    let expected = teleport_rect(game.world(), game.units(), id, IVec2 { x: 240, y: 60 })
        .expect("free sky target");
    game.drain_events();
    game.step(&held(Buttons::FIRE));
    assert!(!failed(&mut game));
    assert_eq!(game.phase(), Phase::Retreat);
    assert_eq!(game.units()[usize::from(id)].pos.floor(), expected);
}

#[test]
fn target_weapons_need_a_target() {
    let mut game = action_game(duel_settings());
    let unit = active_unit(&game);
    select(&mut game, WeaponKind::Airstrike);
    game.step(&held(Buttons::FIRE));
    assert!(game.projectiles().is_empty());
    assert_eq!(game.phase(), Phase::Action);
    assert_eq!(game.ammo(unit, WeaponKind::Airstrike), 1);
}

#[test]
fn airstrike_drops_five_missiles_on_target_column() {
    let mut game = action_game(duel_settings());
    select(&mut game, WeaponKind::Airstrike);
    set_target(&mut game, 240, 60);
    game.step(&held(Buttons::FIRE));
    assert!(step_until(&mut game, 120, |game| game.projectiles().len() == 5));
    for missile in game.projectiles() {
        assert_eq!(missile.weapon, WeaponKind::Airstrike);
        assert!((228..=252).contains(&missile.pos.floor().x));
    }
    game.drain_events();
    let mut blasts = Vec::new();
    for _ in 0..600 {
        game.step(&idle());
        for event in game.drain_events() {
            if let GameEvent::Explosion { x, radius: 8, .. } = event {
                blasts.push(x);
            }
        }
    }
    assert_eq!(blasts.len(), 5);
    assert!(blasts.iter().all(|x| (220..=260).contains(x)));
}

#[test]
fn drill_digs_down_three_seconds() {
    let mut game = action_game(duel_settings());
    select(&mut game, WeaponKind::Drill);
    let id = usize::from(game.active_unit().unwrap());
    let start = game.units()[id].rect().max_y;
    let ground = game.world().height() - 70;
    let rock_before = rock_in(
        &game,
        IRect::new(0, ground, game.world().width() - 1, ground + 69),
    );
    game.step(&held(Buttons::FIRE));
    assert!(game.drill().is_some());
    for _ in 0..DRILL_TICKS {
        game.step(&idle());
        if game.drill().is_some() {
            assert_ne!(game.phase(), Phase::TurnIntro);
        }
    }
    assert!(game.drill().is_none());
    assert!(game.units()[id].rect().max_y >= start + 10);
    let rock_after = rock_in(
        &game,
        IRect::new(0, ground, game.world().width() - 1, ground + 69),
    );
    assert!(rock_after < rock_before);
}

fn drill_game(world: &sf_sim::World) -> (Game, usize) {
    let spawns = [IVec2 { x: 225, y: 0 }, IVec2 { x: 315, y: 0 }];
    let mut game = Game::with_spawns(duel_settings(), 2, world, 1, &spawns);
    to_phase(&mut game, Phase::Action);
    game.drain_events();
    select(&mut game, WeaponKind::Drill);
    let id = usize::from(game.active_unit().unwrap());
    (game, id)
}

#[test]
fn drill_tunnels_sideways_while_a_direction_is_held() {
    let mut world = flat_map();
    let ground = world.height() - GROUND_OFFSET;
    for y in ground - 20..ground {
        for x in 325..420 {
            world.place(x, y, Material::Rock);
        }
    }
    let (mut game, id) = drill_game(&world);
    let start = game.units()[id].rect();
    game.step(&held(Buttons::FIRE));
    hold_for(&mut game, Buttons::RIGHT, 10 * DRILL_TICKS_PER_ROW);
    let end = game.units()[id].rect();
    assert_eq!(end.max_y, start.max_y);
    assert!(end.max_x > start.max_x);
    hold_for(&mut game, Buttons::RIGHT, DRILL_TICKS);
    let end = game.units()[id].rect();
    assert_eq!(end.max_y, start.max_y);
    assert!(end.max_x >= 340);
    let block = IRect::new(325, ground - 20, 419, ground - 1);
    assert!(rock_in(&game, block) + 100 < 95 * 20);
}

#[test]
fn drill_without_direction_still_digs_down() {
    let (mut game, id) = drill_game(&flat_map());
    let start = game.units()[id].rect();
    game.step(&held(Buttons::FIRE));
    hold_for(&mut game, Buttons::empty(), DRILL_TICKS);
    let end = game.units()[id].rect();
    assert!(end.max_y >= start.max_y + 10);
    assert_eq!(end.min_x, start.min_x);
}

#[test]
fn drill_never_removes_bedrock() {
    let mut world = flat_map();
    let ground = world.height() - GROUND_OFFSET;
    for x in 0..world.width() {
        world.place(x, ground + 4, Material::Bedrock);
    }
    let (mut game, id) = drill_game(&world);
    game.step(&held(Buttons::FIRE));
    hold_for(&mut game, Buttons::DOWN, DRILL_TICKS);
    let rect = game.units()[id].rect();
    assert_eq!(
        game.world().material(rect.min_x, ground + 4),
        Material::Bedrock
    );
    assert!(rect.max_y < ground + 4);
}
