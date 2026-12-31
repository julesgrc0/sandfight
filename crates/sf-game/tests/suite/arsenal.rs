use crate::support::{calm_settings, fill, flat_map, held, idle, step_until, to_phase};
use sf_core::{IRect, IVec2};
use sf_game::tuning::{DRILL_IDLE_TICKS, MAX_HP, RIFLE_RANGE};
use sf_game::{
    Behavior, Buttons, Command, CrateKind, CrateRate, Game, GameEvent, GameSettings, Motion, Phase,
    TickInput, VehicleKind, WeaponKind, teleport_rect, wall_preview,
};
use sf_sim::{Material, World};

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

fn skip_turn(game: &mut Game) -> u8 {
    let current = active_unit(game);
    game.step(&command(Command::SkipTurn));
    assert!(step_until(game, 5000, |game| {
        game.phase() == Phase::Action && game.active_unit() != Some(current)
    }));
    active_unit(game)
}

fn pick_and_skip(game: &mut Game, weapon: WeaponKind) {
    select(game, weapon);
    skip_turn(game);
}

#[test]
fn every_player_finds_their_own_weapon_again() {
    let mut game = squad_game();
    let first = active_unit(&game);
    pick_and_skip(&mut game, WeaponKind::Rifle);
    let second = active_unit(&game);
    assert_eq!(game.selected_weapon(), WeaponKind::Rocket);
    pick_and_skip(&mut game, WeaponKind::Grenade);
    assert_ne!(active_unit(&game), first);
    assert_eq!(game.selected_weapon(), WeaponKind::Rifle);
    assert_eq!(game.shots_left(), 2);
    skip_turn(&mut game);
    assert_ne!(active_unit(&game), second);
    assert_eq!(game.selected_weapon(), WeaponKind::Grenade);
    assert_eq!(game.shots_left(), 1);
}

#[test]
fn a_new_round_gives_every_player_the_rocket() {
    let mut game = squad_game();
    pick_and_skip(&mut game, WeaponKind::Rifle);
    pick_and_skip(&mut game, WeaponKind::Grenade);
    let loser = active_player(&game);
    game.forfeit(loser);
    assert!(step_until(&mut game, 20_000, |game| game.round() == 2));
    to_phase(&mut game, Phase::Action);
    assert_eq!(game.selected_weapon(), WeaponKind::Rocket);
    skip_turn(&mut game);
    assert_eq!(game.selected_weapon(), WeaponKind::Rocket);
}

#[test]
fn a_reloaded_game_remembers_every_weapon() {
    let mut game = squad_game();
    pick_and_skip(&mut game, WeaponKind::Rifle);
    select(&mut game, WeaponKind::Grenade);
    let mut loaded = Game::load(&game.save()).expect("load");
    assert_eq!(loaded.checksum(), game.checksum());
    for expected in [WeaponKind::Rifle, WeaponKind::Grenade] {
        for side in [&mut game, &mut loaded] {
            skip_turn(side);
            assert_eq!(side.selected_weapon(), expected);
        }
        assert_eq!(loaded.checksum(), game.checksum());
    }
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
    for turn in 1..SQUAD_SIZE {
        let unit = next_turn(&mut game);
        assert_ne!(unit, first);
        let inherited = if turn == 1 {
            WeaponKind::Rocket
        } else {
            WeaponKind::Dynamite
        };
        assert_eq!(game.selected_weapon(), inherited, "unit {unit}");
        to_phase(&mut game, Phase::Action);
        select(&mut game, WeaponKind::Dynamite);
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
        .filter(|weapon| weapon.spec().aiming.charges())
    {
        let mut game = action_game(duel_settings());
        select(&mut game, weapon);
        if weapon.spec().aiming.needs_target() {
            game.step(&command(Command::SetTarget(IVec2 { x: 200, y: 60 })));
        }
        throw(&mut game, 30);
        if weapon.behavior() == Behavior::Clone {
            assert_eq!(game.walkers().len(), 1);
            assert!(game.projectiles().is_empty());
        } else {
            let thrown = if weapon.behavior() == Behavior::Launcher {
                6
            } else {
                1
            };
            assert_eq!(game.projectiles().len(), thrown, "{weapon:?}");
            assert!(game.projectiles().iter().all(|shot| shot.weapon == weapon));
        }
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
    assert_eq!(game.selected_weapon(), WeaponKind::Rocket);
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

fn traced(events: &[GameEvent]) -> Vec<(IVec2, IVec2, WeaponKind)> {
    events
        .iter()
        .filter_map(|event| match *event {
            GameEvent::ShotTraced { from, to, weapon } => Some((from, to, weapon)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_shot_that_hits_is_traced_to_the_struck_cell() {
    let mut game = action_game(duel_settings());
    select(&mut game, WeaponKind::Rifle);
    hold_for(&mut game, Buttons::DOWN, 30);
    game.drain_events();
    let shooter = game.units()[usize::from(active_unit(&game))].center();
    game.step(&held(Buttons::FIRE));
    let events = game.drain_events();
    let struck = events
        .iter()
        .find_map(|event| match *event {
            GameEvent::Explosion { x, y, .. } => Some(IVec2 { x, y }),
            _ => None,
        })
        .expect("explosion");
    assert_eq!(traced(&events), [(shooter, struck, WeaponKind::Rifle)]);
}

#[test]
fn a_shot_that_misses_is_traced_to_the_end_of_its_range() {
    let mut game = action_game(duel_settings());
    select(&mut game, WeaponKind::Rifle);
    hold_for(&mut game, Buttons::UP, 120);
    game.drain_events();
    let shooter = game.units()[usize::from(active_unit(&game))].center();
    game.step(&held(Buttons::FIRE));
    let events = game.drain_events();
    let end = IVec2 {
        x: shooter.x,
        y: shooter.y - RIFLE_RANGE,
    };
    assert_eq!(traced(&events), [(shooter, end, WeaponKind::Rifle)]);
}

#[test]
fn every_bullet_of_a_burst_is_traced() {
    let mut settings = duel_settings();
    settings.ammo[WeaponKind::MachineGun.index()] = 1;
    let mut game = action_game(settings);
    select(&mut game, WeaponKind::MachineGun);
    let mut shots = Vec::new();
    for _ in 0..160 {
        game.step(&held(Buttons::FIRE));
        shots.extend(traced(&game.drain_events()));
    }
    assert_eq!(shots.len(), 40);
    assert!(
        shots
            .iter()
            .all(|&(_, _, weapon)| weapon == WeaponKind::MachineGun)
    );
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

fn wall_game(map: &World, second_x: i32) -> Game {
    let spawns = [IVec2 { x: 225, y: 0 }, IVec2 { x: second_x, y: 0 }];
    let mut game = Game::with_spawns(duel_settings(), 2, map, 1, &spawns);
    to_phase(&mut game, Phase::Action);
    face_other_unit(&mut game);
    select(&mut game, WeaponKind::RockWall);
    game
}

fn assert_preview_is_built(mut game: Game) -> usize {
    let mut preview = wall_preview(&game, None).expect("preview").cells;
    let before = game.world().clone();
    game.drain_events();
    game.step(&held(Buttons::FIRE));
    let count = preview.len() as u32;
    assert!(game.drain_events().iter().any(|event| matches!(
        event,
        GameEvent::WallBuilt { cells, .. } if *cells == count
    )));
    let bounds = before.bounds();
    let mut built: Vec<IVec2> = (bounds.min_y..=bounds.max_y)
        .flat_map(|y| (bounds.min_x..=bounds.max_x).map(move |x| IVec2 { x, y }))
        .filter(|cell| {
            before.material(cell.x, cell.y) != Material::Rock
                && game.world().material(cell.x, cell.y) == Material::Rock
        })
        .collect();
    preview.sort_unstable_by_key(|cell| (cell.y, cell.x));
    built.sort_unstable_by_key(|cell| (cell.y, cell.x));
    assert_eq!(preview, built);
    preview.len()
}

#[test]
fn the_wall_preview_matches_the_built_wall() {
    let open = |tilt: Buttons, ticks: u32| {
        let mut game = wall_game(&flat_map(), 315);
        hold_for(&mut game, tilt, ticks);
        assert_preview_is_built(game)
    };
    let whole = open(Buttons::UP, 0);
    for (tilt, ticks) in [
        (Buttons::UP, 30),
        (Buttons::UP, 60),
        (Buttons::UP, 180),
        (Buttons::DOWN, 20),
    ] {
        assert!(open(tilt, ticks) > 0, "{tilt:?} {ticks}");
    }

    let mut cliff = flat_map();
    let ground = cliff.height() - GROUND_OFFSET;
    for x in [205, 236, 295, 326] {
        fill(
            &mut cliff,
            IRect::new(x, ground - 40, x + 9, ground - 1),
            Material::Dirt,
        );
    }
    let against_cliff = assert_preview_is_built(wall_game(&cliff, 315));
    assert!(against_cliff < whole, "{against_cliff} {whole}");

    let near_enemy = assert_preview_is_built(wall_game(&flat_map(), 236));
    assert!(near_enemy < whole, "{near_enemy} {whole}");
}

#[test]
fn the_wall_preview_goes_through_a_parked_vehicle() {
    let mut game = wall_game(&flat_map(), 315);
    let unit = &game.units()[usize::from(active_unit(&game))];
    let (width, height) = VehicleKind::Tank.size();
    let gap = 6;
    let x = if unit.facing.sign() > 0 {
        unit.rect().max_x + gap
    } else {
        unit.rect().min_x - gap - width + 1
    };
    let y = ground_top(&game) - height;
    game.spawn_vehicle(VehicleKind::Tank, IVec2 { x, y })
        .expect("vehicle");
    hold_for(&mut game, Buttons::empty(), 30);
    let cells = wall_preview(&game, None).expect("preview").cells;
    assert!(
        cells
            .iter()
            .any(|cell| game.world().material(cell.x, cell.y) == Material::Body)
    );
    assert_preview_is_built(game);
}

#[test]
fn no_wall_preview_at_the_wheel() {
    let mut game = wall_game(&flat_map(), 315);
    let unit = active_unit(&game);
    let rect = game.units()[usize::from(unit)].rect();
    let top_left = IVec2 {
        x: rect.max_x + 3,
        y: ground_top(&game) - VehicleKind::Tank.size().1,
    };
    game.spawn_vehicle(VehicleKind::Tank, top_left)
        .expect("vehicle");
    assert!(step_until(&mut game, 120, |game| {
        game.vehicle_in_reach(unit).is_some()
    }));
    assert!(wall_preview(&game, None).is_some());
    game.step(&held(Buttons::BACKFLIP));
    game.step(&idle());
    assert!(game.vehicle_of(unit).is_some());
    assert_eq!(game.selected_weapon(), WeaponKind::RockWall);
    assert_eq!(wall_preview(&game, None), None);
}

#[test]
fn no_preview_without_ammo_or_with_another_weapon() {
    let mut game = wall_game(&flat_map(), 315);
    assert!(wall_preview(&game, None).is_some());
    select(&mut game, WeaponKind::Rocket);
    assert_eq!(wall_preview(&game, None), None);
    select(&mut game, WeaponKind::RockWall);
    game.step(&held(Buttons::FIRE));
    assert_eq!(wall_preview(&game, None), None);

    let mut settings = duel_settings();
    settings.ammo[WeaponKind::RockWall.index()] = 1;
    let mut game = action_game(settings);
    let unit = active_unit(&game);
    select(&mut game, WeaponKind::RockWall);
    game.step(&held(Buttons::FIRE));
    assert_eq!(game.ammo(unit, WeaponKind::RockWall), 0);
    assert!(step_until(&mut game, 20_000, |game| {
        game.phase() == Phase::Action && game.active_unit() == Some(unit)
    }));
    assert_eq!(wall_preview(&game, None), None);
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

fn drill_game_at(world: &sf_sim::World, first: IVec2, other_x: i32) -> (Game, usize) {
    let spawns = [IVec2 { x: other_x, y: 0 }, first];
    let mut game = Game::with_spawns(duel_settings(), 2, world, 1, &spawns);
    to_phase(&mut game, Phase::Action);
    game.drain_events();
    select(&mut game, WeaponKind::Drill);
    let id = usize::from(game.active_unit().unwrap());
    assert_eq!(game.units()[id].rect().min_x, first.x);
    (game, id)
}

fn drill_game(world: &sf_sim::World) -> (Game, usize) {
    drill_game_at(world, IVec2 { x: 225, y: 0 }, 315)
}

const POCKET_X: i32 = 225;

fn massif_with_pocket(top: i32) -> sf_sim::World {
    let mut world = flat_map();
    let ground = world.height() - GROUND_OFFSET;
    fill(
        &mut world,
        IRect::new(150, top, 300, ground - 1),
        Material::Rock,
    );
    fill(
        &mut world,
        IRect::new(POCKET_X - 2, ground - 36, POCKET_X + 6, ground - 27),
        Material::Empty,
    );
    world
}

fn drill_in_a_pocket() -> (Game, usize) {
    let height = flat_map().height() - GROUND_OFFSET;
    let world = massif_with_pocket(height - 70);
    let first = IVec2 {
        x: POCKET_X,
        y: height - 36,
    };
    let (mut game, id) = drill_game_at(&world, first, 315);
    assert_eq!(game.units()[id].rect().max_y, height - 27);
    game.step(&held(Buttons::FIRE));
    assert!(game.drill().is_some());
    (game, id)
}

fn displacement(game: &mut Game, id: usize, buttons: Buttons, ticks: u32) -> (i32, i32) {
    let start = game.units()[id].rect();
    hold_for(game, buttons | Buttons::FIRE, ticks);
    assert!(game.drill().is_some());
    let end = game.units()[id].rect();
    (end.min_x - start.min_x, end.min_y - start.min_y)
}

#[test]
fn the_drill_climbs_diagonally() {
    let (mut game, id) = drill_in_a_pocket();
    let (dx, dy) = displacement(&mut game, id, Buttons::UP | Buttons::RIGHT, 80);
    assert!((15..=20).contains(&dx), "dx {dx}");
    assert!((15..=20).contains(&-dy), "dy {dy}");
}

#[test]
fn the_drill_descends_diagonally() {
    let (mut game, id) = drill_in_a_pocket();
    let (dx, dy) = displacement(&mut game, id, Buttons::DOWN | Buttons::LEFT, 80);
    assert!((15..=20).contains(&-dx), "dx {dx}");
    assert!((15..=20).contains(&dy), "dy {dy}");
}

#[test]
fn the_drill_digs_every_direction() {
    let cases = [
        (Buttons::RIGHT, (1, 0)),
        (Buttons::LEFT, (-1, 0)),
        (Buttons::UP, (0, -1)),
        (Buttons::DOWN, (0, 1)),
        (Buttons::UP | Buttons::RIGHT, (1, -1)),
        (Buttons::UP | Buttons::LEFT, (-1, -1)),
        (Buttons::DOWN | Buttons::RIGHT, (1, 1)),
        (Buttons::DOWN | Buttons::LEFT, (-1, 1)),
    ];
    for (buttons, (x, y)) in cases {
        let (mut game, id) = drill_in_a_pocket();
        let moved = displacement(&mut game, id, buttons, 40);
        assert_eq!(moved, (10 * x, 10 * y), "{buttons:?}");
    }
}

#[test]
fn the_drill_pauses_without_direction() {
    let (mut game, id) = drill_in_a_pocket();
    let start = game.units()[id].rect();
    hold_for(&mut game, Buttons::FIRE, 60);
    assert_eq!(game.units()[id].rect(), start);
    assert!(game.drill().is_some());
    assert_eq!(game.units()[id].motion, Motion::Drilling);
}

#[test]
fn the_drill_runs_for_at_least_ten_seconds() {
    let (mut game, _) = drill_game(&flat_map());
    assert!(step_until(&mut game, 5000, |game| game.phase_ticks_left() == 60));
    assert_eq!(game.phase(), Phase::Action);
    game.step(&held(Buttons::FIRE));
    assert!(game.drill().is_some());
    hold_for(&mut game, Buttons::FIRE, 590);
    assert!(game.drill().is_some());
    hold_for(&mut game, Buttons::FIRE, 20);
    assert!(game.drill().is_none());
}

#[test]
fn jump_and_a_second_press_keep_the_drill_out() {
    for button in [Buttons::FIRE, Buttons::JUMP, Buttons::BACKFLIP] {
        let (mut game, _) = drill_game(&flat_map());
        game.step(&held(Buttons::FIRE));
        hold_for(&mut game, Buttons::empty(), 10);
        game.step(&held(button));
        assert!(game.drill().is_some(), "{button:?}");
    }
}

#[test]
fn the_drill_cannot_fly() {
    let (mut game, id) = drill_game(&flat_map());
    let start = game.units()[id].rect();
    game.step(&held(Buttons::FIRE));
    for tick in 0..300 {
        game.step(&held(Buttons::FIRE | Buttons::UP));
        let rect = game.units()[id].rect();
        assert!(rect.min_y >= start.min_y - 3, "flew at tick {tick}");
    }
    assert!(game.drill().is_some());
}

#[test]
fn the_drill_stops_at_bedrock() {
    let mut world = flat_map();
    let ground = world.height() - GROUND_OFFSET;
    let layer = IRect::new(0, ground + 4, world.width() - 1, ground + 4);
    fill(&mut world, layer, Material::Bedrock);
    for buttons in [Buttons::DOWN, Buttons::DOWN | Buttons::RIGHT] {
        let (mut game, id) = drill_game(&world);
        let start = game.units()[id].rect();
        game.step(&held(Buttons::FIRE));
        for _ in 0..200 {
            game.step(&held(buttons | Buttons::FIRE));
            let bedrock = game
                .world()
                .count_in_rect(layer, |material| material == Material::Bedrock);
            assert_eq!(bedrock, layer.width() as u32);
            assert!(game.units()[id].rect().max_y < ground + 4);
        }
        let end = game.units()[id].rect();
        assert_eq!(end.max_y, ground + 3);
        if buttons.contains(Buttons::RIGHT) {
            assert!(end.min_x >= start.min_x + 40);
        } else {
            assert_eq!(end.min_x, start.min_x);
        }
    }
}

#[test]
fn the_drill_stays_inside_the_map() {
    let flat = flat_map();
    let (width, height) = (flat.width(), flat.height());
    let ground = height - GROUND_OFFSET;
    let tall = massif_with_pocket(0);
    let pocket = IVec2 {
        x: POCKET_X,
        y: ground - 36,
    };
    let cases = [
        (&flat, IVec2 { x: 3, y: 0 }, Buttons::LEFT, 100),
        (&flat, IVec2 { x: width - 8, y: 0 }, Buttons::RIGHT, 100),
        (&flat, IVec2 { x: 225, y: 0 }, Buttons::DOWN, 500),
        (&tall, pocket, Buttons::UP, 900),
    ];
    for (world, first, buttons, ticks) in cases {
        let (mut game, id) = drill_game_at(world, first, 315);
        game.step(&held(Buttons::FIRE));
        let mut highest = height;
        for _ in 0..ticks {
            game.step(&held(buttons | Buttons::FIRE));
            let rect = game.units()[id].rect();
            highest = highest.min(rect.min_y);
            assert!(
                rect.min_x >= 0 && rect.max_x < width,
                "{buttons:?} {rect:?}"
            );
            assert!(
                rect.min_y >= 0 && rect.max_y < height,
                "{buttons:?} {rect:?}"
            );
        }
        assert!(game.drill().is_some(), "{buttons:?}");
        let rect = game.units()[id].rect();
        let reached = match buttons {
            Buttons::LEFT => rect.min_x == 0,
            Buttons::RIGHT => rect.max_x == width - 1,
            Buttons::DOWN => rect.max_y == height - 1,
            _ => highest <= 1,
        };
        assert!(reached, "{buttons:?} {rect:?}");
    }
}

#[test]
fn each_unit_drills_without_limit() {
    let mut game = action_game(calm_settings());
    select(&mut game, WeaponKind::Drill);
    let shooter = game.active_unit().unwrap();
    let player = game.units()[usize::from(shooter)].player;
    let mate = game
        .units()
        .iter()
        .find(|unit| unit.player == player && unit.id != shooter)
        .map(|unit| unit.id)
        .unwrap();
    game.step(&held(Buttons::FIRE));
    assert!(game.drill().is_some());
    assert_eq!(game.ammo(shooter, WeaponKind::Drill), -1);
    assert_eq!(game.ammo(mate, WeaponKind::Drill), -1);
}

#[test]
fn the_drill_drowns_in_water() {
    let mut world = flat_map();
    let ground = world.height() - GROUND_OFFSET;
    fill(
        &mut world,
        IRect::new(200, ground + 12, 260, ground + 45),
        Material::Water,
    );
    let (mut game, id) = drill_game(&world);
    let hp = game.units()[id].hp;
    game.step(&held(Buttons::FIRE));
    hold_for(&mut game, Buttons::FIRE | Buttons::DOWN, 200);
    hold_for(&mut game, Buttons::FIRE, 120);
    assert!(game.units()[id].hp < hp);
}

const CAVE_DEPTH: i32 = 20;
const DIG_LIMIT: u32 = 600;

fn surface_of(world: &World) -> i32 {
    world.height() - GROUND_OFFSET
}

fn started_drill(world: &World) -> (Game, usize) {
    let (mut game, id) = drill_game(world);
    game.step(&held(Buttons::FIRE));
    assert!(game.drill().is_some());
    (game, id)
}

fn dig_until(game: &mut Game, id: usize, buttons: Buttons, done: impl Fn(IRect) -> bool) {
    for _ in 0..DIG_LIMIT {
        if done(game.units()[id].rect()) {
            return;
        }
        game.step(&held(buttons | Buttons::FIRE));
    }
    panic!("stuck at {:?}", game.units()[id].rect());
}

fn solid_cells(game: &Game) -> u32 {
    game.world()
        .count_in_rect(game.world().bounds(), |material| material == Material::Rock)
}

#[test]
fn nothing_is_dug_once_fire_is_released() {
    let (mut game, id) = started_drill(&flat_map());
    let start = game.units()[id].rect();
    dig_until(&mut game, id, Buttons::DOWN, |rect| {
        rect.min_y >= start.min_y + 14
    });
    dig_until(&mut game, id, Buttons::RIGHT, |rect| {
        rect.min_x >= start.min_x + 30
    });
    hold_for(&mut game, Buttons::empty(), 1);
    let rock = solid_cells(&game);
    let end = game.units()[id].rect();
    hold_for(&mut game, Buttons::LEFT, 60);
    hold_for(&mut game, Buttons::DOWN | Buttons::RIGHT, 1);
    assert_eq!(solid_cells(&game), rock);
    let walked = game.units()[id].rect();
    assert!(walked.min_x < end.min_x - 5, "{end:?} {walked:?}");
    assert_eq!(walked.max_y, end.max_y);
}

#[test]
fn a_driller_falls_into_a_tunnel() {
    let mut world = flat_map();
    let ground = surface_of(&world);
    let below = IRect::new(200, ground + CAVE_DEPTH, 260, ground + 49);
    fill(&mut world, below, Material::Empty);
    for after in [Buttons::FIRE, Buttons::empty()] {
        let (mut game, id) = started_drill(&world);
        dig_until(&mut game, id, Buttons::DOWN, |rect| {
            rect.max_y > below.min_y
        });
        hold_for(&mut game, after, 90);
        let floor = game.units()[id].rect().max_y;
        assert!(floor >= below.max_y - 1, "{after:?} {floor}");
    }

    let mut world = flat_map();
    let beside = IRect::new(250, ground, 300, ground + 49);
    fill(&mut world, beside, Material::Empty);
    let plug = IRect::new(250, ground, 300, ground + 3);
    fill(&mut world, plug, Material::Rock);
    for after in [Buttons::FIRE, Buttons::empty()] {
        let (mut game, id) = started_drill(&world);
        dig_until(&mut game, id, Buttons::DOWN, |rect| {
            rect.min_y >= ground + 6
        });
        dig_until(&mut game, id, Buttons::RIGHT, |rect| {
            rect.min_x > beside.min_x
        });
        hold_for(&mut game, after, 90);
        let floor = game.units()[id].rect().max_y;
        assert!(floor >= beside.max_y - 1, "{after:?} {floor}");
    }
}

#[test]
fn a_level_tunnel_keeps_its_floor() {
    let (mut game, id) = started_drill(&flat_map());
    let start = game.units()[id].rect();
    dig_until(&mut game, id, Buttons::DOWN, |rect| {
        rect.min_y >= start.min_y + 20
    });
    let level = game.units()[id].rect();
    for _ in 0..DIG_LIMIT {
        game.step(&held(Buttons::FIRE | Buttons::RIGHT));
        let rect = game.units()[id].rect();
        assert!((rect.max_y - level.max_y).abs() <= 1, "{level:?} {rect:?}");
        if rect.min_x >= level.min_x + 40 {
            return;
        }
    }
    panic!("stuck at {:?}", game.units()[id].rect());
}

#[test]
fn a_diagonal_climb_reaches_the_surface() {
    let (mut game, id) = started_drill(&flat_map());
    let start = game.units()[id].rect();
    dig_until(&mut game, id, Buttons::DOWN, |rect| {
        rect.min_y >= start.min_y + 30
    });
    dig_until(&mut game, id, Buttons::UP | Buttons::RIGHT, |rect| {
        rect.max_y <= start.max_y + 1
    });
}

#[test]
fn fire_again_resumes_without_a_second_shot() {
    let (mut game, id) = started_drill(&flat_map());
    hold_for(&mut game, Buttons::FIRE | Buttons::DOWN, 40);
    hold_for(&mut game, Buttons::empty(), 30);
    assert_ne!(game.units()[id].motion, Motion::Drilling);
    game.drain_events();
    let rock = solid_cells(&game);
    hold_for(&mut game, Buttons::FIRE | Buttons::DOWN, 40);
    assert_eq!(game.units()[id].motion, Motion::Drilling);
    assert!(solid_cells(&game) < rock);
    assert!(!game.drain_events().iter().any(|event| matches!(
        event,
        GameEvent::WeaponFired { .. } | GameEvent::DrillStarted { .. }
    )));
}

#[test]
fn fire_again_catches_a_falling_driller() {
    let mut world = flat_map();
    let ground = surface_of(&world);
    let cave = IRect::new(200, ground + CAVE_DEPTH, 260, ground + 60);
    fill(&mut world, cave, Material::Empty);
    let (mut game, id) = started_drill(&world);
    dig_until(&mut game, id, Buttons::DOWN, |rect| rect.max_y > cave.min_y);
    hold_for(&mut game, Buttons::empty(), 4);
    assert_eq!(game.units()[id].motion, Motion::Airborne);
    let rock = solid_cells(&game);
    hold_for(&mut game, Buttons::FIRE | Buttons::DOWN, 90);
    assert!(solid_cells(&game) < rock);
}

#[test]
fn an_idle_drill_is_put_away() {
    let (mut game, _) = started_drill(&flat_map());
    hold_for(&mut game, Buttons::empty(), DRILL_IDLE_TICKS - 1);
    assert!(game.drill().is_some());
    hold_for(&mut game, Buttons::FIRE, 1);
    hold_for(&mut game, Buttons::empty(), DRILL_IDLE_TICKS - 1);
    assert!(game.drill().is_some());
    hold_for(&mut game, Buttons::empty(), 1);
    assert!(game.drill().is_none());
    let retreat = GameSettings::ticks(game.settings().retreat_seconds);
    assert!(game.phase_ticks_left() <= retreat);
}

#[test]
fn a_drill_survives_saving_while_digging_and_resting() {
    let (mut game, _) = started_drill(&flat_map());
    for buttons in [Buttons::FIRE | Buttons::DOWN, Buttons::empty()] {
        hold_for(&mut game, buttons, 40);
        let loaded = Game::load(&game.save()).expect("load");
        assert_eq!(loaded.drill(), game.drill());
    }
}

#[test]
fn only_cells_taken_away_are_reported() {
    let (mut game, id) = started_drill(&flat_map());
    let drilled = |game: &mut Game| {
        game.drain_events()
            .into_iter()
            .filter_map(|event| match event {
                GameEvent::Drilled { x, y, dx, dy, .. } => Some((x, y, dx, dy)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    drilled(&mut game);
    hold_for(&mut game, Buttons::FIRE | Buttons::DOWN, 40);
    let reports = drilled(&mut game);
    let rect = game.units()[id].rect();
    let center = (rect.min_x + rect.max_x + 1) / 2;
    assert_eq!(reports.last(), Some(&(center, rect.max_y + 1, 0, 1)));
    hold_for(&mut game, Buttons::DOWN, 40);
    assert_eq!(drilled(&mut game), []);
}
