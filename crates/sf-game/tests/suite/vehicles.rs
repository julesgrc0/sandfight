use crate::support::turns::{bot_input, bots_of};
use crate::support::{calm_settings, fill, flat_map, held, idle, step_until, to_phase};
use sf_core::{IRect, IVec2};
use sf_game::tuning::MAX_VEHICLES;
use sf_game::{
    BotLevel, Buttons, Command, CrateKind, CrateRate, Game, GameEvent, GameSettings, Motion, Phase,
    TickInput, TimeStage, Unit, VehicleKind, VehicleMotion, WeaponKind,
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
    assert!(toppled(&events));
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
