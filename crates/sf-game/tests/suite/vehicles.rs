use crate::support::turns::{bot_input, bots_of};
use crate::support::{calm_settings, fill, flat_map, held, idle, step_until, to_phase};
use sf_core::{IRect, IVec2, Rng};
use sf_game::tuning::MAX_VEHICLES;
use sf_game::{
    BotLevel, Buttons, Command, CrateKind, CrateRate, DevCommand, Game, GameEvent, GameSettings,
    Motion, Phase, TickInput, TimeStage, Unit, VehicleKind, VehicleMotion, WeaponKind,
};
use sf_sim::{Material, World};

fn vehicle_settings() -> GameSettings {
    GameSettings {
        units_per_player: 1,
        crates: CrateRate::Off,
        vehicles: true,
        sudden_death_turn: None,
        ..calm_settings()
    }
}

fn command(command: Command) -> TickInput {
    TickInput {
        buttons: Buttons::empty(),
        commands: vec![command],
    }
}

fn island_map() -> World {
    let mut world = World::new(480, 270, 11);
    fill(&mut world, IRect::new(0, 230, 479, 269), Material::Water);
    fill(&mut world, IRect::new(120, 200, 359, 269), Material::Rock);
    world
}

fn next_turn(game: &mut Game) -> Vec<GameEvent> {
    let turn = game.turns_played();
    let mut events = game.drain_events();
    game.step(&command(Command::SkipTurn));
    for _ in 0..5000 {
        events.extend(game.drain_events());
        if game.turns_played() > turn && game.phase() == Phase::Action {
            return events;
        }
        game.step(&idle());
    }
    panic!("the next turn never came");
}

#[test]
fn nothing_is_dropped_without_the_option() {
    let mut game = Game::new(GameSettings::default(), 2, &flat_map(), 7);
    let mut bots = bots_of(&[BotLevel::Moyen, BotLevel::Moyen], 3);
    let mut sums = Vec::new();
    for tick in 0..4000 {
        let input = bot_input(&mut bots, &game);
        game.step(&input);
        assert!(game.vehicles().is_empty());
        if tick % 800 == 799 {
            sums.push(game.checksum());
        }
    }
    assert!(game.turns_played() >= 5);
    assert_eq!(
        sums,
        [
            10654725876892688430,
            10386408530867961115,
            11375066628640095328,
            17658888583501353102,
            14407431001715335895,
        ]
    );
}

#[test]
fn the_hauler_drops_a_vehicle_on_land() {
    for seed in 0..4 {
        let spawns = [IVec2 { x: 150, y: 0 }, IVec2 { x: 330, y: 0 }];
        let mut game = Game::with_spawns(vehicle_settings(), 2, &island_map(), seed, &spawns);
        to_phase(&mut game, Phase::Action);
        let mut dropped = 0;
        for _ in 0..60 {
            let events = next_turn(&mut game);
            dropped += events
                .iter()
                .filter(|event| matches!(event, GameEvent::VehicleDropped { .. }))
                .count();
            assert!(game.vehicles().len() <= MAX_VEHICLES);
        }
        assert_eq!(dropped, MAX_VEHICLES, "seed {seed}");
        assert!(step_until(&mut game, 2000, |game| game
            .vehicles()
            .iter()
            .all(|vehicle| vehicle.motion == VehicleMotion::Grounded)));
        for vehicle in game.vehicles() {
            let rect = vehicle.rect();
            assert_eq!(rect.max_y, 199, "seed {seed}");
            assert!(rect.max_x >= 120 && rect.min_x <= 359, "seed {seed}");
        }
    }
}

#[test]
fn nothing_is_dropped_underground() {
    let settings = GameSettings {
        terrain: sf_game::TerrainMode::Generated,
        map: sf_game::MapOptions {
            landform: sf_game::Landform::Cavern,
            ..sf_game::MapOptions::default()
        },
        ..vehicle_settings()
    };
    let (map, _) = sf_game::mapgen::generate_scene(&settings, 2, 3);
    let mut game = Game::new(settings, 2, &map, 3);
    to_phase(&mut game, Phase::Action);
    for _ in 0..30 {
        let events = next_turn(&mut game);
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, GameEvent::VehicleDropped { .. }))
        );
    }
}

fn parked(game: &mut Game, kind: VehicleKind, x: i32) -> u8 {
    let top = 200 - kind.size().1;
    let id = game
        .spawn_vehicle(kind, IVec2 { x, y: top })
        .expect("vehicle");
    for _ in 0..3 {
        game.step(&idle());
    }
    assert_eq!(vehicle(game, id).motion, VehicleMotion::Grounded);
    id
}

fn vehicle(game: &Game, id: u8) -> &sf_game::Vehicle {
    game.vehicles()
        .iter()
        .find(|vehicle| vehicle.id == id)
        .expect("vehicle")
}

fn unit_of(game: &Game, id: u8) -> &Unit {
    &game.units()[usize::from(id)]
}

fn skip_to_unit(game: &mut Game, unit: u8) {
    for _ in 0..game.units().len() {
        if game.active_unit() == Some(unit) && game.phase() == Phase::Action {
            return;
        }
        next_turn(game);
    }
    assert_eq!(game.active_unit(), Some(unit));
}

fn duel(settings: GameSettings, map: &World, xs: [i32; 2]) -> Game {
    let spawns = xs.map(|x| IVec2 { x, y: 0 });
    let settings = GameSettings {
        vehicles: false,
        ..settings
    };
    let mut game = Game::with_spawns(settings, 2, map, 1, &spawns);
    to_phase(&mut game, Phase::Action);
    skip_to_unit(&mut game, 0);
    game.drain_events();
    game
}

fn tap(game: &mut Game, buttons: Buttons) -> Vec<GameEvent> {
    game.step(&held(buttons));
    let mut events = game.drain_events();
    game.step(&idle());
    events.extend(game.drain_events());
    events
}

fn drive(game: &mut Game, buttons: Buttons, ticks: u32) -> Vec<GameEvent> {
    let mut events = Vec::new();
    for _ in 0..ticks {
        game.step(&held(buttons));
        events.extend(game.drain_events());
    }
    events
}

fn rest(game: &mut Game, ticks: u32) -> Vec<GameEvent> {
    let mut events = Vec::new();
    for _ in 0..ticks {
        game.step(&idle());
        events.extend(game.drain_events());
    }
    events
}

fn boarded(kind: VehicleKind) -> (Game, u8) {
    let mut game = duel(vehicle_settings(), &flat_map(), [200, 330]);
    let id = parked(&mut game, kind, 212);
    tap(&mut game, Buttons::BACKFLIP);
    assert_eq!(unit_of(&game, 0).motion, Motion::Driving);
    (game, id)
}

fn jumped(events: &[GameEvent]) -> bool {
    events.contains(&GameEvent::UnitJumped { unit: 0 })
}

#[test]
fn backflip_boards_a_near_vehicle() {
    let mut game = duel(vehicle_settings(), &flat_map(), [200, 330]);
    let id = parked(&mut game, VehicleKind::Tank, 212);
    assert_eq!(game.vehicle_in_reach(0).map(|vehicle| vehicle.id), Some(id));
    assert!(game.vehicle_of(0).is_none());
    let events = tap(&mut game, Buttons::BACKFLIP);
    assert!(events.contains(&GameEvent::VehicleEntered {
        vehicle: id,
        unit: 0
    }));
    assert!(!jumped(&events));
    assert_eq!(unit_of(&game, 0).motion, Motion::Driving);
    assert_eq!(vehicle(&game, id).driver, Some(0));
    assert_eq!(game.vehicle_of(0).map(|vehicle| vehicle.id), Some(id));
    assert_eq!(unit_of(&game, 0).center(), vehicle(&game, id).center());
    assert_eq!(game.phase(), Phase::Action);
    assert!(game.vehicle_in_reach(0).is_none());
}

#[test]
fn backflip_still_jumps_far_from_one() {
    let mut game = duel(vehicle_settings(), &flat_map(), [200, 330]);
    let id = parked(&mut game, VehicleKind::Tank, 216);
    assert!(game.vehicle_in_reach(0).is_none());
    let events = tap(&mut game, Buttons::BACKFLIP);
    assert!(jumped(&events));
    assert_eq!(vehicle(&game, id).driver, None);
}

#[test]
fn a_driver_leaves_beside_the_vehicle_and_boards_once_a_turn() {
    let (mut game, id) = boarded(VehicleKind::Tank);
    let events = tap(&mut game, Buttons::BACKFLIP);
    assert!(events.contains(&GameEvent::VehicleLeft {
        vehicle: id,
        unit: 0
    }));
    assert!(!jumped(&events));
    assert_eq!(vehicle(&game, id).driver, None);
    let unit = unit_of(&game, 0);
    assert_ne!(unit.motion, Motion::Driving);
    assert!(unit.rect().max_x < vehicle(&game, id).rect().min_x);
    assert_eq!(game.phase(), Phase::Action);
    rest(&mut game, 60);
    let events = tap(&mut game, Buttons::BACKFLIP);
    assert!(jumped(&events));
    assert_eq!(vehicle(&game, id).driver, None);
}

#[test]
fn a_helicopter_is_boarded_and_left() {
    let (mut game, id) = boarded(VehicleKind::Helicopter);
    drive(&mut game, Buttons::RIGHT, 60);
    assert_eq!(vehicle(&game, id).rect().min_x, 212);
    tap(&mut game, Buttons::BACKFLIP);
    assert!(game.vehicle_of(0).is_none());
}

#[test]
fn boarding_throws_the_occupant_out() {
    let mut game = duel(vehicle_settings(), &flat_map(), [200, 245]);
    let id = parked(&mut game, VehicleKind::Tank, 212);
    skip_to_unit(&mut game, 1);
    tap(&mut game, Buttons::BACKFLIP);
    assert_eq!(vehicle(&game, id).driver, Some(1));
    skip_to_unit(&mut game, 0);
    game.drain_events();
    let hp = unit_of(&game, 1).hp;
    game.step(&held(Buttons::BACKFLIP));
    let events = game.drain_events();
    assert!(events.contains(&GameEvent::UnitEjected {
        vehicle: id,
        unit: 1
    }));
    assert_eq!(vehicle(&game, id).driver, Some(0));
    let thrown = unit_of(&game, 1);
    assert_eq!(thrown.motion, Motion::Airborne);
    assert!(thrown.vel.x > sf_core::Fx::ZERO);
    assert!(thrown.vel.y < sf_core::Fx::ZERO);
    rest(&mut game, 120);
    assert_eq!(unit_of(&game, 1).hp, hp);
    assert_eq!(unit_of(&game, 1).motion, Motion::Grounded);
}

#[test]
fn the_menu_is_ignored_aboard() {
    let (mut game, _) = boarded(VehicleKind::Tank);
    game.step(&command(Command::SelectWeapon(WeaponKind::Grenade)));
    assert_eq!(game.selected_weapon(), WeaponKind::Rocket);
}

#[test]
fn only_the_vehicle_picks_up_crates_for_its_driver() {
    let (mut game, id) = boarded(VehicleKind::Tank);
    let rect = vehicle(&game, id).rect();
    game.spawn_crate(
        IVec2 {
            x: rect.max_x - 4,
            y: rect.min_y - 5,
        },
        CrateKind::Ammo(WeaponKind::Dynamite),
    );
    let ammo = game.ammo(0, WeaponKind::Dynamite);
    let events = rest(&mut game, 60);
    assert!(events.contains(&GameEvent::CratePicked {
        unit: 0,
        kind: CrateKind::Ammo(WeaponKind::Dynamite)
    }));
    assert_eq!(game.ammo(0, WeaponKind::Dynamite), ammo + 1);
}

#[test]
fn a_turn_that_ends_aboard_goes_on() {
    let (mut game, id) = boarded(VehicleKind::Tank);
    let turn = game.turns_played();
    next_turn(&mut game);
    assert_eq!(game.turns_played(), turn + 1);
    assert_eq!(game.active_unit(), Some(1));
    skip_to_unit(&mut game, 0);
    assert_eq!(vehicle(&game, id).driver, Some(0));
    assert_eq!(unit_of(&game, 0).motion, Motion::Driving);
    assert!(step_until(&mut game, 20_000, |game| game.turns_played() > turn + 3));
}

#[test]
fn a_departed_driver_leaves_the_tank() {
    let mut settings = vehicle_settings();
    settings.units_per_player = 2;
    settings.vehicles = false;
    let spawns = [200, 330, 360, 390].map(|x| IVec2 { x, y: 0 });
    let mut game = Game::with_spawns(settings, 2, &flat_map(), 1, &spawns);
    to_phase(&mut game, Phase::Action);
    skip_to_unit(&mut game, 0);
    let id = parked(&mut game, VehicleKind::Tank, 212);
    tap(&mut game, Buttons::BACKFLIP);
    game.forfeit(0);
    assert_eq!(vehicle(&game, id).driver, None);
    assert!(!unit_of(&game, 0).alive);
    assert_ne!(unit_of(&game, 0).motion, Motion::Driving);
    assert!(Game::load(&game.save()).is_ok());
    assert!(step_until(&mut game, 20_000, |game| game.phase() == Phase::RoundOver));
}

#[test]
fn a_boarded_vehicle_survives_a_save() {
    let (mut game, id) = boarded(VehicleKind::Tank);
    let mut loaded = Game::load(&game.save()).expect("load");
    assert_eq!(loaded.checksum(), game.checksum());
    assert_eq!(loaded.vehicles(), game.vehicles());
    for side in [&mut game, &mut loaded] {
        drive(side, Buttons::RIGHT, 90);
        tap(side, Buttons::BACKFLIP);
    }
    assert_eq!(loaded.checksum(), game.checksum());
    assert_eq!(vehicle(&loaded, id).driver, None);
}

#[test]
fn the_time_pill_brings_vehicles_back() {
    let mut game = duel(vehicle_settings(), &flat_map(), [200, 330]);
    let id = parked(&mut game, VehicleKind::Tank, 212);
    game.step(&command(Command::SelectWeapon(WeaponKind::TimePill)));
    game.step(&held(Buttons::FIRE));
    game.step(&idle());
    assert_eq!(
        game.time_split().map(|split| split.stage),
        Some(TimeStage::First)
    );
    let start = vehicle(&game, id).clone();
    tap(&mut game, Buttons::BACKFLIP);
    drive(&mut game, Buttons::RIGHT, 90);
    assert_ne!(*vehicle(&game, id), start);
    game.step(&command(Command::SkipTurn));
    assert!(step_until(&mut game, 5000, |game| {
        game.phase() == Phase::Action
            && game
                .time_split()
                .is_some_and(|split| split.stage == TimeStage::Second)
    }));
    assert_eq!(*vehicle(&game, id), start);
    assert_ne!(unit_of(&game, 0).motion, Motion::Driving);
}

fn driving_on(map: &World) -> (Game, u8) {
    let mut game = duel(vehicle_settings(), map, [200, 420]);
    let id = parked(&mut game, VehicleKind::Tank, 212);
    tap(&mut game, Buttons::BACKFLIP);
    assert_eq!(unit_of(&game, 0).motion, Motion::Driving);
    (game, id)
}

fn map_with(rect: IRect, mat: Material) -> World {
    let mut world = flat_map();
    fill(&mut world, rect, mat);
    world
}

fn tank_left(game: &Game, id: u8) -> i32 {
    vehicle(game, id).rect().min_x
}

fn toppled(events: &[GameEvent]) -> bool {
    events
        .iter()
        .any(|event| matches!(event, GameEvent::Toppled { .. }))
}

#[test]
fn the_tank_rolls_and_climbs_small_steps() {
    let (mut game, id) = driving_on(&map_with(IRect::new(250, 195, 479, 199), Material::Rock));
    drive(&mut game, Buttons::RIGHT, 30);
    assert_eq!(tank_left(&game, id), 222);
    drive(&mut game, Buttons::RIGHT, 90);
    assert_eq!(tank_left(&game, id), 252);
    assert_eq!(vehicle(&game, id).rect().max_y, 194);
    assert_eq!(unit_of(&game, 0).center(), vehicle(&game, id).center());
    drive(&mut game, Buttons::LEFT, 200);
    assert_eq!(vehicle(&game, id).rect().max_y, 199);
    assert_eq!(vehicle(&game, id).motion, VehicleMotion::Grounded);
}

#[test]
fn tracks_mark_the_ground() {
    for (ground, after) in [
        (Material::Grass, Material::Dirt),
        (Material::Sand, Material::Sand),
        (Material::Snow, Material::Snow),
        (Material::Dirt, Material::Dirt),
        (Material::Rock, Material::Rock),
    ] {
        let (mut game, _) = driving_on(&map_with(IRect::new(0, 200, 479, 200), ground));
        let untouched: Vec<u8> = (260..290).map(|x| game.world().get(x, 200).shade).collect();
        drive(&mut game, Buttons::RIGHT, 60);
        let shades: Vec<u8> = (236..250).map(|x| game.world().get(x, 200).shade).collect();
        assert!(
            (236..250).all(|x| game.world().material(x, 200) == after),
            "{ground:?}"
        );
        let ridged: Vec<u8> = (236..250).map(|x| [0, 0, 3][(x % 3) as usize]).collect();
        assert_eq!(shades == ridged, ground != Material::Rock, "{ground:?}");
        let ahead: Vec<u8> = (260..290).map(|x| game.world().get(x, 200).shade).collect();
        assert_eq!(untouched, ahead, "{ground:?}");
    }
}

#[test]
fn the_tank_fells_a_tree_and_rolls_over_it() {
    let mut map = map_with(IRect::new(250, 180, 252, 199), Material::Wood);
    fill(&mut map, IRect::new(248, 170, 255, 179), Material::Leaves);
    let (mut game, id) = driving_on(&map);
    let events = drive(&mut game, Buttons::RIGHT, 400);
    let falls = events
        .iter()
        .filter(|event| matches!(event, GameEvent::Toppled { .. }))
        .count();
    assert_eq!(falls, 1);
    assert!(tank_left(&game, id) > 290, "{}", tank_left(&game, id));
    assert_eq!(game.world().material(251, 185), Material::Empty);
    assert_eq!(game.world().material(265, 199), Material::Wood);
}

#[test]
fn the_tank_lays_a_thin_wall_down() {
    let (mut game, id) = driving_on(&map_with(IRect::new(250, 180, 252, 199), Material::Rock));
    let events = drive(&mut game, Buttons::RIGHT, 400);
    assert!(events.contains(&GameEvent::Toppled {
        x: 252,
        y: 199,
        cells: 60
    }));
    assert!(tank_left(&game, id) > 280);
    assert_eq!(game.world().material(251, 185), Material::Empty);
    assert_eq!(game.world().material(260, 198), Material::Rock);
}

#[test]
fn the_tank_lays_walls_down_to_the_left_too() {
    let (mut game, id) = driving_on(&map_with(IRect::new(180, 180, 182, 199), Material::Wood));
    let events = drive(&mut game, Buttons::LEFT, 300);
    assert!(toppled(&events));
    assert!(tank_left(&game, id) < 150);
    assert_eq!(game.world().material(170, 199), Material::Wood);
}

#[test]
fn a_thick_wall_stops_the_tank() {
    for (rect, mat) in [
        (IRect::new(250, 180, 254, 199), Material::Rock),
        (IRect::new(250, 20, 253, 199), Material::Wood),
        (IRect::new(250, 180, 252, 199), Material::Bedrock),
    ] {
        let (mut game, id) = driving_on(&map_with(rect, mat));
        let events = drive(&mut game, Buttons::RIGHT, 300);
        assert!(!toppled(&events), "{mat:?} {rect:?}");
        assert_eq!(vehicle(&game, id).rect().max_x, 249, "{mat:?} {rect:?}");
        assert_eq!(game.world().material(250, 190), mat);
    }
}

fn crushes(events: &[GameEvent]) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, GameEvent::UnitCrushed { unit: 1, .. }))
        .count()
}

fn fired(events: &[GameEvent]) -> bool {
    events
        .iter()
        .any(|event| matches!(event, GameEvent::VehicleFired { .. }))
}

#[test]
fn each_pass_over_a_unit_hurts_a_little() {
    let mut game = duel(vehicle_settings(), &flat_map(), [200, 245]);
    let id = parked(&mut game, VehicleKind::Tank, 212);
    tap(&mut game, Buttons::BACKFLIP);
    let hp = unit_of(&game, 1).hp;
    let events = drive(&mut game, Buttons::RIGHT, 135);
    assert_eq!(crushes(&events), 1);
    assert_eq!(unit_of(&game, 1).hp, hp - 8);
    assert_eq!(game.phase(), Phase::Retreat);
    assert!(tank_left(&game, id) > 249);
    let events = drive(&mut game, Buttons::LEFT, 90);
    assert_eq!(crushes(&events), 1);
    assert_eq!(unit_of(&game, 1).hp, hp - 16);
    let events = tap(&mut game, Buttons::FIRE);
    assert!(!fired(&events));
    assert!(game.projectiles().is_empty());
}

#[test]
fn a_crush_opens_a_long_retreat() {
    let mut game = duel(vehicle_settings(), &flat_map(), [200, 245]);
    parked(&mut game, VehicleKind::Tank, 212);
    tap(&mut game, Buttons::BACKFLIP);
    drive(&mut game, Buttons::RIGHT, 31);
    assert_eq!(game.phase(), Phase::Retreat);
    assert!(game.phase_ticks_left() > 340);
}

#[test]
fn standing_still_over_a_unit_does_not_hurt() {
    let (mut game, id) = boarded(VehicleKind::Tank);
    let events = rest(&mut game, 60);
    assert_eq!(crushes(&events), 0);
    assert_eq!(tank_left(&game, id), 212);
}

#[test]
fn a_bubble_stops_the_tracks() {
    let mut game = duel(vehicle_settings(), &flat_map(), [200, 245]);
    skip_to_unit(&mut game, 1);
    game.step(&command(Command::SelectWeapon(WeaponKind::Bubble)));
    game.step(&held(Buttons::FIRE));
    assert!(unit_of(&game, 1).shielded);
    assert!(step_until(&mut game, 5000, |game| {
        game.phase() == Phase::Action && game.active_unit() == Some(0)
    }));
    let id = parked(&mut game, VehicleKind::Tank, 212);
    tap(&mut game, Buttons::BACKFLIP);
    let events = drive(&mut game, Buttons::RIGHT, 60);
    assert!(events.contains(&GameEvent::ShieldHit { unit: 1 }));
    assert_eq!(crushes(&events), 0);
    assert_eq!(unit_of(&game, 1).hp, game.settings().unit_hp);
    assert_eq!(vehicle(&game, id).driver, Some(0));
}

#[test]
fn the_shell_flies_far_and_burns() {
    let mut map = World::new(900, 270, 11);
    fill(&mut map, IRect::new(0, 200, 899, 269), Material::Rock);
    fill(&mut map, IRect::new(720, 0, 740, 199), Material::Rock);
    let mut settings = vehicle_settings();
    settings.wind = true;
    let mut game = duel(settings, &map, [200, 600]);
    let id = parked(&mut game, VehicleKind::Tank, 212);
    tap(&mut game, Buttons::BACKFLIP);
    drive(&mut game, Buttons::UP, 20);
    assert_eq!(vehicle(&game, id).aim_degrees, 20);
    let muzzle = vehicle(&game, id).muzzle();
    let predicted = sf_game::aim_trajectory(&game, unit_of(&game, 0), WeaponKind::Rocket, 1, 600)
        .impact
        .expect("impact");
    let ammo = game.ammo(0, WeaponKind::Rocket);
    let events = tap(&mut game, Buttons::FIRE);
    assert!(events.contains(&GameEvent::VehicleFired {
        vehicle: id,
        unit: 0
    }));
    assert_eq!(game.ammo(0, WeaponKind::Rocket), ammo);
    assert_eq!(game.phase(), Phase::Retreat);
    let mut blast = None;
    for _ in 0..200 {
        game.step(&idle());
        blast = game
            .drain_events()
            .into_iter()
            .find_map(|event| match event {
                GameEvent::Explosion { x, y, radius } => Some((IVec2 { x, y }, radius)),
                _ => None,
            });
        if blast.is_some() {
            break;
        }
    }
    let (at, radius) = blast.expect("explosion");
    assert_eq!(radius, 18);
    assert_eq!(at, predicted);
    assert!(at.x - muzzle.x >= 400, "{at:?} {muzzle:?}");
    let fire = game
        .world()
        .count_in_rect(IRect::new(at.x - 6, at.y - 6, at.x + 6, at.y + 6), |mat| {
            mat == Material::Fire
        });
    assert!(fire > 20, "{fire}");
}

#[test]
fn the_tank_keeps_moving_after_its_shell() {
    let (mut game, id) = boarded(VehicleKind::Tank);
    let events = tap(&mut game, Buttons::FIRE);
    assert!(fired(&events));
    let events = tap(&mut game, Buttons::FIRE);
    assert!(!fired(&events));
    let before = tank_left(&game, id);
    drive(&mut game, Buttons::LEFT, 30);
    assert!(tank_left(&game, id) < before);
}

#[test]
fn the_barrel_stays_within_its_range() {
    let (mut game, id) = boarded(VehicleKind::Tank);
    drive(&mut game, Buttons::UP, 200);
    assert_eq!(vehicle(&game, id).aim_degrees, 70);
    drive(&mut game, Buttons::DOWN, 200);
    assert_eq!(vehicle(&game, id).aim_degrees, -10);
}

fn blast(game: &mut Game, at: IVec2, radius: i32) -> Vec<GameEvent> {
    game.apply_dev(DevCommand::Explode { at, radius });
    rest(game, 1)
}

fn destroyed(events: &[GameEvent]) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, GameEvent::VehicleDestroyed { .. }))
        .count()
}

#[test]
fn the_driver_is_safe_until_the_wreck() {
    let (mut game, id) = boarded(VehicleKind::Tank);
    let hp = game.settings().unit_hp;
    let center = vehicle(&game, id).center();
    let events = blast(&mut game, center, 10);
    assert!(events.contains(&GameEvent::VehicleDamaged {
        vehicle: id,
        amount: 30
    }));
    assert_eq!(vehicle(&game, id).hp, 90);
    assert_eq!(unit_of(&game, 0).hp, hp);
    assert_eq!(unit_of(&game, 0).motion, Motion::Driving);
    let events = blast(&mut game, center, 40);
    assert_eq!(destroyed(&events), 1);
    assert!(events.contains(&GameEvent::UnitEjected {
        vehicle: id,
        unit: 0
    }));
    assert!(game.vehicles().is_empty());
    assert_ne!(unit_of(&game, 0).motion, Motion::Driving);
    assert_eq!(unit_of(&game, 0).hp, hp - 30);
    assert!(Game::load(&game.save()).is_ok());
    assert!(step_until(&mut game, 5000, |game| game.phase() == Phase::Action));
}

#[test]
fn a_driver_who_dies_in_the_wreck_ends_the_turn() {
    let mut settings = vehicle_settings();
    settings.unit_hp = 20;
    settings.units_per_player = 2;
    settings.vehicles = false;
    let spawns = [200, 330, 360, 390].map(|x| IVec2 { x, y: 0 });
    let mut game = Game::with_spawns(settings, 2, &flat_map(), 1, &spawns);
    to_phase(&mut game, Phase::Action);
    skip_to_unit(&mut game, 0);
    let id = parked(&mut game, VehicleKind::Tank, 212);
    tap(&mut game, Buttons::BACKFLIP);
    let center = vehicle(&game, id).center();
    blast(&mut game, center, 40);
    assert!(!unit_of(&game, 0).alive);
    assert_eq!(game.phase(), Phase::Resolve);
    assert!(step_until(&mut game, 5000, |game| game.phase() == Phase::Action));
    assert_ne!(game.active_unit(), Some(0));
}

#[test]
fn weapons_hurt_an_empty_vehicle() {
    for weapon in [
        WeaponKind::Rifle,
        WeaponKind::Fist,
        WeaponKind::XRay,
        WeaponKind::Rocket,
    ] {
        let mut game = duel(vehicle_settings(), &flat_map(), [200, 420]);
        let id = parked(&mut game, VehicleKind::Tank, 207);
        game.step(&command(Command::SelectWeapon(weapon)));
        game.step(&held(Buttons::FIRE));
        let events = rest(&mut game, 30);
        assert!(vehicle(&game, id).hp < 120, "{weapon:?} {events:?}");
    }
}

#[test]
fn one_wreck_sets_off_the_next() {
    let ground = map_with(IRect::new(0, 200, 479, 269), Material::Bedrock);
    let mut game = duel(vehicle_settings(), &ground, [200, 420]);
    let first = parked(&mut game, VehicleKind::Tank, 260);
    let second = parked(&mut game, VehicleKind::Tank, 285);
    let left = vehicle(&game, first).rect();
    let right = vehicle(&game, second).rect();
    let beside_first = IVec2 {
        x: left.min_x - 1,
        y: left.min_y + 6,
    };
    let beside_second = IVec2 {
        x: right.max_x + 1,
        y: right.min_y + 6,
    };
    for _ in 0..4 {
        blast(&mut game, beside_first, 10);
        blast(&mut game, beside_second, 10);
    }
    assert_eq!(vehicle(&game, first).hp, 8);
    assert_eq!(vehicle(&game, second).hp, 8);
    let events = blast(&mut game, beside_first, 10);
    assert_eq!(destroyed(&events), 2);
    assert!(game.vehicles().is_empty());
}

fn pool(mat: Material) -> World {
    map_with(IRect::new(260, 200, 400, 260), mat)
}

#[test]
fn a_flooded_tank_gives_its_driver_back() {
    let (mut game, id) = driving_on(&pool(Material::Water));
    drive(&mut game, Buttons::RIGHT, 300);
    assert!(vehicle(&game, id).rect().min_y > 220);
    let stuck = tank_left(&game, id);
    drive(&mut game, Buttons::LEFT, 30);
    assert_eq!(tank_left(&game, id), stuck);
    let hp = vehicle(&game, id).hp;
    rest(&mut game, 30);
    assert_eq!(vehicle(&game, id).hp, hp - 4);
    let events = rest(&mut game, 1200);
    assert_eq!(destroyed(&events), 1);
    assert!(game.vehicle_of(0).is_none());
    assert_ne!(unit_of(&game, 0).motion, Motion::Driving);
}

#[test]
fn lava_and_acid_eat_a_vehicle() {
    for mat in [Material::Lava, Material::Acid] {
        let mut game = duel(vehicle_settings(), &flat_map(), [200, 420]);
        let id = parked(&mut game, VehicleKind::Tank, 260);
        let rect = vehicle(&game, id).rect();
        game.apply_dev(DevCommand::Pour {
            at: IVec2 {
                x: rect.max_x + 3,
                y: rect.max_y - 2,
            },
            radius: 3,
            lava: mat == Material::Lava,
        });
        if mat == Material::Acid {
            continue;
        }
        rest(&mut game, 60);
        assert!(vehicle(&game, id).hp <= 115, "{}", vehicle(&game, id).hp);
    }
    let (mut game, id) = driving_on(&pool(Material::Acid));
    drive(&mut game, Buttons::RIGHT, 300);
    let hp = vehicle(&game, id).hp;
    rest(&mut game, 30);
    assert_eq!(vehicle(&game, id).hp, hp - 10);
}

#[test]
fn a_mine_only_answers_the_manned_vehicle() {
    for manned in [false, true] {
        let mut game = duel(vehicle_settings(), &flat_map(), [200, 420]);
        let id = parked(&mut game, VehicleKind::Tank, 212);
        if manned {
            tap(&mut game, Buttons::BACKFLIP);
        }
        let rect = vehicle(&game, id).rect();
        game.place_mine(
            IVec2 {
                x: rect.max_x + 3,
                y: rect.max_y,
            },
            1,
        );
        let events = rest(&mut game, 200);
        let triggered = events
            .iter()
            .any(|event| matches!(event, GameEvent::MineTriggered { .. }));
        assert_eq!(triggered, manned);
        assert_eq!(vehicle(&game, id).hp < 120, manned);
        assert_eq!(unit_of(&game, 0).hp, game.settings().unit_hp);
    }
}

fn random_input(rng: &mut Rng) -> TickInput {
    let commands = match rng.range_i32(0, 30) {
        0 => vec![Command::SelectWeapon(
            WeaponKind::ALL[rng.range_i32(0, WeaponKind::COUNT as i32 - 1) as usize],
        )],
        1 => vec![Command::SetTarget(IVec2 {
            x: rng.range_i32(0, 479),
            y: rng.range_i32(0, 269),
        })],
        _ => Vec::new(),
    };
    TickInput {
        buttons: Buttons::from_bits_truncate(rng.next_u32() as u16),
        commands,
    }
}

#[test]
fn random_inputs_with_vehicles_never_panic() {
    for seed in 0..20 {
        let mut rng = Rng::new(seed);
        let spawns = [100, 180, 260, 340].map(|x| IVec2 { x, y: 0 });
        let settings = GameSettings {
            units_per_player: 2,
            vehicles: true,
            ..GameSettings::default()
        };
        let mut game = Game::with_spawns(settings, 2, &island_map(), seed, &spawns);
        let mut buttons = TickInput::default();
        for tick in 0..4000 {
            if tick % 8 == 0 {
                buttons = random_input(&mut rng);
            }
            if tick % 200 == 0 {
                let kind = if rng.range_i32(0, 3) == 0 {
                    VehicleKind::Helicopter
                } else {
                    VehicleKind::Tank
                };
                if let Some(unit) = game.active_unit() {
                    let center = unit_of(&game, unit).center();
                    game.spawn_vehicle(
                        kind,
                        IVec2 {
                            x: center.x + 6,
                            y: center.y - 30,
                        },
                    );
                }
            }
            game.step(&buttons);
            buttons.commands.clear();
            if tick % 500 == 499 {
                let loaded = Game::load(&game.save()).expect("load");
                assert_eq!(loaded.checksum(), game.checksum(), "seed {seed}");
            }
        }
    }
}

#[test]
fn the_tank_crushes_leaves_instead_of_climbing_them() {
    let (mut game, id) = driving_on(&map_with(IRect::new(250, 180, 270, 199), Material::Leaves));
    let events = drive(&mut game, Buttons::RIGHT, 180);
    assert!(!toppled(&events));
    assert_eq!(tank_left(&game, id), 272);
    assert_eq!(vehicle(&game, id).rect().max_y, 199);
    assert_eq!(game.world().material(260, 190), Material::Empty);
    assert_eq!(game.world().material(260, 180), Material::Leaves);
}

#[test]
fn a_low_crown_does_not_stop_the_tank() {
    let mut map = map_with(IRect::new(250, 188, 251, 199), Material::Wood);
    fill(&mut map, IRect::new(244, 178, 259, 190), Material::Leaves);
    fill(&mut map, IRect::new(250, 188, 251, 199), Material::Wood);
    let (mut game, id) = driving_on(&map);
    let events = drive(&mut game, Buttons::RIGHT, 300);
    assert!(toppled(&events));
    assert!(tank_left(&game, id) > 260);
}

#[test]
fn a_tree_on_a_bank_falls_from_the_top_of_the_bank() {
    let mut map = map_with(IRect::new(252, 196, 479, 199), Material::Dirt);
    fill(&mut map, IRect::new(252, 180, 254, 195), Material::Wood);
    let (mut game, id) = driving_on(&map);
    let events = drive(&mut game, Buttons::RIGHT, 400);
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::Toppled {
            y: 195,
            cells: 48,
            ..
        }
    )));
    assert!(tank_left(&game, id) > 290);
}

#[test]
fn a_crown_does_not_drag_the_neighbouring_trunk() {
    let mut map = map_with(IRect::new(250, 180, 251, 199), Material::Wood);
    fill(&mut map, IRect::new(248, 174, 290, 179), Material::Leaves);
    fill(&mut map, IRect::new(280, 180, 281, 199), Material::Wood);
    let (mut game, _) = driving_on(&map);
    let mut events = Vec::new();
    for _ in 0..60 {
        events = drive(&mut game, Buttons::RIGHT, 3);
        if toppled(&events) {
            break;
        }
    }
    assert!(toppled(&events));
    assert_eq!(game.world().material(280, 190), Material::Wood);
    assert_eq!(game.world().material(281, 182), Material::Wood);
    assert_eq!(game.world().material(286, 176), Material::Leaves);
}

#[test]
fn a_felled_trunk_follows_the_ground_down() {
    let mut map = map_with(IRect::new(250, 180, 252, 199), Material::Wood);
    fill(&mut map, IRect::new(256, 200, 300, 203), Material::Empty);
    let (mut game, id) = driving_on(&map);
    let events = drive(&mut game, Buttons::RIGHT, 400);
    assert!(toppled(&events));
    assert_eq!(game.world().material(270, 203), Material::Wood);
    assert_eq!(game.world().material(270, 199), Material::Empty);
    assert!(tank_left(&game, id) > 300);
}
