use super::submarine::{berths, submerged};
use super::{VehicleKind, VehicleMotion};
use crate::bot::{Bot, BotLevel};
use crate::building::BuildingKind;
use crate::event::GameEvent;
use crate::flyover::Cargo;
use crate::game::{Game, Phase};
use crate::input::{Buttons, Command, TickInput};
use crate::mapgen::generate_shaped;
use crate::settings::{CrateRate, GameSettings, MapSize, TerrainMode};
use crate::skyline::{Skyline, shape_bounds};
use crate::tuning::{
    CRUISE_RADIUS, SUBMARINE_DRAFT, SUBMARINE_FUSE_TICKS, SUBMARINE_HP, SUBMARINE_MISSILES,
    SUBMARINE_WIDTH, UNIT_HEIGHT, UNIT_WIDTH,
};
use crate::unit::Facing;
use sf_core::{IRect, IVec2};
use sf_sim::{Material, World};

pub(super) const SURFACE: i32 = 210;
const FLOOR: i32 = 250;

pub(super) fn fill(world: &mut World, rect: IRect, material: Material) {
    for y in rect.min_y..=rect.max_y {
        for x in rect.min_x..=rect.max_x {
            world.place(x, y, material);
        }
    }
}

pub(super) fn pool_map() -> World {
    let mut world = World::new(480, 270, 11);
    fill(&mut world, IRect::new(0, FLOOR, 479, 269), Material::Rock);
    fill(&mut world, IRect::new(0, 200, 99, 269), Material::Rock);
    fill(&mut world, IRect::new(380, 200, 479, 269), Material::Rock);
    fill(
        &mut world,
        IRect::new(100, SURFACE, 379, FLOOR - 1),
        Material::Water,
    );
    world
}

pub(super) fn settings() -> GameSettings {
    GameSettings {
        units_per_player: 1,
        crates: CrateRate::Off,
        vehicles: false,
        wind: false,
        sudden_death_turn: None,
        ..GameSettings::default()
    }
}

pub(super) fn held(buttons: Buttons) -> TickInput {
    TickInput {
        buttons,
        commands: Vec::new(),
    }
}

pub(super) fn run(game: &mut Game, ticks: u32) {
    for _ in 0..ticks {
        game.step(&TickInput::default());
    }
}

pub(super) fn pool(xs: [i32; 2]) -> Game {
    let spawns = xs.map(|x| IVec2 { x, y: 0 });
    let mut game = Game::with_spawns(settings(), 2, &pool_map(), 1, &spawns);
    for _ in 0..5000 {
        if game.phase == Phase::Action {
            break;
        }
        run(&mut game, 1);
    }
    game
}

fn deep(world: &World, x: i32) -> bool {
    let surface = (0..world.height()).find(|&y| world.material(x, y) != Material::Empty);
    surface.is_some_and(|top| {
        (top..top + SUBMARINE_DRAFT)
            .all(|y| y < world.height() && world.material(x, y) == Material::Water)
    })
}

fn dropped(game: &Game) -> Vec<(VehicleKind, i32)> {
    game.flyovers
        .iter()
        .flat_map(|flyover| &flyover.cargo)
        .filter_map(|item| match *item {
            Cargo::Vehicle { kind, x } => Some((kind, x)),
            _ => None,
        })
        .collect()
}

fn drops_of(mut game: Game) -> Vec<(VehicleKind, i32)> {
    game.settings.vehicles = true;
    let mut drops = Vec::new();
    for _ in 0..200 {
        game.flyovers.clear();
        game.drop_vehicle();
        drops.extend(dropped(&game));
    }
    drops
}

#[test]
fn a_submarine_is_only_dropped_in_deep_water() {
    let mut submarines = 0;
    for map_size in MapSize::ALL {
        for seed in 0..20 {
            let settings = GameSettings {
                map_size,
                ..GameSettings::default()
            };
            let (map, _) = crate::mapgen::generate_scene(&settings, 2, seed);
            let game = Game::new(settings, 2, &map, seed);
            let world = game.world().clone();
            for (kind, x) in drops_of(game) {
                if kind == VehicleKind::Submarine {
                    submarines += 1;
                    assert!(
                        (x..x + SUBMARINE_WIDTH).all(|x| deep(&world, x)),
                        "{map_size:?} {seed} {x}"
                    );
                }
            }
        }
    }
    assert!(submarines > 0);
}

#[test]
fn a_dry_map_never_gets_a_submarine() {
    let mut map = World::new(480, 270, 11);
    fill(&mut map, IRect::new(0, 200, 479, 269), Material::Rock);
    fill(&mut map, IRect::new(200, 200, 279, 210), Material::Water);
    assert!(berths(&map).is_empty());
    let spawns = [IVec2 { x: 40, y: 0 }, IVec2 { x: 400, y: 0 }];
    let game = Game::with_spawns(settings(), 2, &map, 1, &spawns);
    let drops = drops_of(game);
    assert!(!drops.is_empty());
    assert!(
        drops
            .iter()
            .all(|&(kind, _)| kind != VehicleKind::Submarine)
    );
}

#[test]
fn a_drawn_skyline_only_offers_berths_in_deep_water() {
    for map_size in MapSize::ALL {
        let settings = GameSettings {
            map_size,
            terrain: TerrainMode::Shaped,
            ..GameSettings::default()
        };
        let (width, height) = map_size.dimensions();
        let (top, bottom) = shape_bounds(height);
        for row in [top, bottom] {
            let line: Vec<u8> = std::iter::repeat_n((row as u16).to_le_bytes(), width as usize)
                .flatten()
                .collect();
            let skyline = Skyline::decode(&settings, &line).expect("a line within bounds");
            let (world, _) = generate_shaped(&settings, 2, &skyline, 5);
            let found = berths(&world);
            assert!(!found.is_empty(), "{map_size:?} {row}");
            for x in found {
                assert!(
                    (x..x + SUBMARINE_WIDTH).all(|x| deep(&world, x)),
                    "{map_size:?} {row} {x}"
                );
            }
        }
    }
}

#[test]
fn a_berth_is_near_a_shore_when_one_exists() {
    let near = berths(&pool_map());
    assert!(!near.is_empty());
    assert!(
        near.iter()
            .all(|&x| x - 100 <= 12 || 380 - (x + SUBMARINE_WIDTH) <= 12),
        "{near:?}"
    );
    let mut open = World::new(480, 270, 11);
    fill(&mut open, IRect::new(0, 250, 479, 269), Material::Rock);
    fill(&mut open, IRect::new(0, SURFACE, 479, 249), Material::Water);
    assert_eq!(berths(&open).len(), (480 - SUBMARINE_WIDTH + 1) as usize);
}

fn launch(game: &mut Game, x: i32, top: i32) -> usize {
    game.spawn_vehicle(VehicleKind::Submarine, IVec2 { x, y: top })
        .expect("submarine");
    run(game, 600);
    game.vehicles.len() - 1
}

#[test]
fn it_floats_with_eight_rows_under_water() {
    let mut game = pool([40, 420]);
    let sub = launch(&mut game, 200, 100);
    let vehicle = &game.vehicles[sub];
    assert_eq!(vehicle.motion, VehicleMotion::Grounded);
    assert_eq!(vehicle.rect().max_y, SURFACE + 7);
    assert_eq!(vehicle.hp, SUBMARINE_HP);
    assert_eq!(vehicle.rounds, SUBMARINE_MISSILES);
    run(&mut game, 600);
    assert_eq!(game.vehicles[sub].hp, SUBMARINE_HP);
}

#[test]
fn it_follows_the_water_and_runs_aground() {
    let mut game = pool([40, 420]);
    let sub = launch(&mut game, 200, 190);
    fill(
        &mut game.world,
        IRect::new(100, SURFACE - 6, 379, SURFACE - 1),
        Material::Water,
    );
    run(&mut game, 60);
    assert_eq!(game.vehicles[sub].rect().max_y, SURFACE + 1);
    fill(
        &mut game.world,
        IRect::new(100, SURFACE - 6, 379, FLOOR - 1),
        Material::Empty,
    );
    run(&mut game, 120);
    let vehicle = &game.vehicles[sub];
    assert_eq!(vehicle.motion, VehicleMotion::Grounded);
    assert_eq!(vehicle.rect().max_y, FLOOR - 1);
}

#[test]
fn lava_and_acid_hurt_it() {
    for material in [Material::Lava, Material::Acid] {
        let mut game = pool([40, 420]);
        let sub = launch(&mut game, 200, 190);
        for _ in 0..40 {
            fill(&mut game.world, IRect::new(228, 208, 231, 216), material);
            run(&mut game, 1);
        }
        assert!(game.vehicles[sub].hp < SUBMARINE_HP, "{material:?}");
    }
}

#[test]
fn a_submarine_survives_a_save() {
    let mut game = pool([40, 420]);
    launch(&mut game, 200, 190);
    let loaded = Game::load(&game.save()).expect("save");
    assert_eq!(loaded.checksum(), game.checksum());
    assert_eq!(loaded.vehicles(), game.vehicles());
}

#[test]
fn a_pilot_boards_from_the_shore_and_steps_back_onto_it() {
    let mut game = pool([92, 420]);
    let sub = launch(&mut game, 100, 190);
    game.active_unit = Some(0);
    let pilot = 0;
    assert!(game.vehicle_in_reach(pilot).is_some());
    game.step(&held(Buttons::BACKFLIP));
    assert_eq!(game.vehicles[sub].driver, Some(pilot));
    run(&mut game, 1);
    let spot = game.hatch_exit(pilot);
    if let Some(spot) = spot {
        assert!(
            spot.x + UNIT_WIDTH <= 100 && spot.y + UNIT_HEIGHT <= 200,
            "{spot:?}"
        );
    } else {
        assert_eq!(game.vehicles[sub].motion, VehicleMotion::Flying);
    }
}

const RADAR: IVec2 = IVec2 { x: 420, y: 199 };

fn manned() -> (Game, u8) {
    let mut game = pool([92, 472]);
    let sub = launch(&mut game, 100, 190);
    game.active_unit = Some(0);
    game.shot_fired = false;
    game.boarded = false;
    game.step(&held(Buttons::BACKFLIP));
    run(&mut game, 1);
    assert_eq!(game.vehicles[sub].motion, VehicleMotion::Flying);
    game.drain_events();
    let id = game.vehicles[sub].id;
    (game, id)
}

fn launch_at(game: &mut Game, target: IVec2) {
    game.step(&TickInput {
        buttons: Buttons::empty(),
        commands: vec![Command::SetTarget(target)],
    });
    game.step(&held(Buttons::FIRE));
    run(game, 1);
}

fn follow(game: &mut Game) -> Vec<GameEvent> {
    let mut events = game.drain_events();
    for _ in 0..1000 {
        if !game.missile_under_way(game.vehicles[0].id) {
            return events;
        }
        run(game, 1);
        events.extend(game.drain_events());
    }
    panic!("the missile never landed");
}

fn blasts(events: &[GameEvent]) -> Vec<IVec2> {
    events
        .iter()
        .filter_map(|event| match *event {
            GameEvent::Explosion { x, y, radius } if radius == CRUISE_RADIUS => {
                Some(IVec2 { x, y })
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_missile_lands_on_its_target_even_behind_a_mountain() {
    let (mut game, _) = manned();
    fill(
        &mut game.world,
        IRect::new(300, 60, 340, FLOOR - 1),
        Material::Rock,
    );
    let targets = (0..14)
        .map(|index| IVec2 {
            x: 383 + index * 6,
            y: 199,
        })
        .chain((0..6).map(|index| IVec2 {
            x: 6 + index * 10,
            y: 199,
        }));
    for target in targets {
        let mut shot = game.clone();
        launch_at(&mut shot, target);
        let hits = blasts(&follow(&mut shot));
        assert_eq!(hits.len(), 1, "{target:?}");
        let off = (hits[0].x - target.x)
            .abs()
            .max((hits[0].y - target.y).abs());
        assert!(off <= 2, "{target:?} {:?}", hits[0]);
    }
}

#[test]
fn only_one_missile_flies_at_a_time_and_there_are_three() {
    let (mut game, id) = manned();
    launch_at(&mut game, RADAR);
    launch_at(&mut game, RADAR);
    assert_eq!(game.projectiles.len(), 1);
    assert_eq!(game.vehicles[0].rounds, 2);
    follow(&mut game);
    launch_at(&mut game, RADAR);
    follow(&mut game);
    game.step(&held(Buttons::BACKFLIP));
    for _ in 0..2000 {
        if game.phase == Phase::Action && game.active_unit == Some(0) {
            break;
        }
        run(&mut game, 1);
        if game.phase == Phase::Action && game.active_unit != Some(0) {
            game.enter_resolve();
        }
    }
    assert_eq!(game.vehicles[0].motion, VehicleMotion::Grounded);
    assert_eq!(game.vehicles[0].rounds, 1);
    game.step(&held(Buttons::UP));
    launch_at(&mut game, IVec2 { x: 460, y: 199 });
    assert_eq!(game.vehicles[0].rounds, 0);
    follow(&mut game);
    launch_at(&mut game, RADAR);
    assert!(!game.missile_under_way(id));
}

fn spent() -> (Game, u8) {
    let (mut game, id) = manned();
    game.vehicles[0].rounds = 1;
    launch_at(&mut game, IVec2 { x: 460, y: 199 });
    let events = follow(&mut game);
    assert!(events.contains(&GameEvent::SelfDestructArmed { vehicle: id }));
    (game, id)
}

fn until_destroyed(game: &mut Game) -> (u32, Vec<GameEvent>) {
    let mut events = Vec::new();
    for tick in 1..=SUBMARINE_FUSE_TICKS + 100 {
        run(game, 1);
        events.extend(game.drain_events());
        if game.vehicles.is_empty() {
            return (tick, events);
        }
    }
    panic!("it never blew up");
}

#[test]
fn it_destroys_itself_thirty_seconds_after_the_last_missile() {
    let (mut game, id) = spent();
    let left = game.vehicles[0].clock;
    let turns = game.turns_played;
    let health = game.units[0].hp;
    let (ticks, events) = until_destroyed(&mut game);
    assert_eq!(left, SUBMARINE_FUSE_TICKS);
    assert_eq!(ticks, SUBMARINE_FUSE_TICKS);
    assert!(game.turns_played > turns);
    assert!(events.iter().any(
        |event| matches!(event, GameEvent::UnitEjected { vehicle, unit: 0 } if *vehicle == id)
    ));
    assert!(
        events
            .iter()
            .any(|event| matches!(event, GameEvent::Explosion { radius: 18, .. }))
    );
    assert!(game.units[0].hp < health);
}

#[test]
fn an_intercepted_missile_still_arms_the_fuse() {
    let (mut game, id) = manned();
    game.add_building(
        BuildingKind::Interceptor,
        1,
        IVec2 { x: 400, y: 187 },
        Facing::Left,
    )
    .expect("tower");
    game.buildings[0].grounded = true;
    game.vehicles[0].rounds = 1;
    launch_at(&mut game, RADAR);
    let events = follow(&mut game);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, GameEvent::Intercepted { .. }))
    );
    assert!(blasts(&events).is_empty());
    run(&mut game, 1);
    assert!(game.vehicles[0].clock > 0, "{id}");
}

#[test]
fn a_dive_never_leaves_the_water() {
    let (game, _) = manned();
    for buttons in [
        Buttons::UP,
        Buttons::LEFT,
        Buttons::RIGHT,
        Buttons::DOWN,
        Buttons::UP | Buttons::LEFT,
        Buttons::DOWN | Buttons::RIGHT,
    ] {
        let mut dive = game.clone();
        for _ in 0..600 {
            dive.step(&held(buttons));
            let rect = dive.vehicles[0].rect();
            dive.world.clear_bodies();
            assert!(submerged(&dive.world, rect), "{buttons:?} {rect:?}");
            assert!(!dive.world.rect_blocked(rect), "{buttons:?} {rect:?}");
        }
    }
}

#[test]
fn it_surfaces_when_the_dive_is_over() {
    let (mut game, _) = manned();
    for _ in 0..90 {
        game.step(&held(Buttons::DOWN | Buttons::RIGHT));
    }
    assert!(game.vehicles[0].rect().max_y > SURFACE + 20);
    game.step(&held(Buttons::BACKFLIP));
    run(&mut game, 200);
    assert_eq!(game.vehicles[0].motion, VehicleMotion::Grounded);
    assert_eq!(game.vehicles[0].rect().max_y, SURFACE + 7);
}

#[test]
fn saves_and_replays_keep_a_dive_a_missile_and_a_fuse() {
    let (diving, _) = manned();
    let mut flying = diving.clone();
    launch_at(&mut flying, RADAR);
    let (armed, _) = spent();
    for mut game in [diving, flying, armed] {
        let mut loaded = Game::load(&game.save()).expect("save");
        assert_eq!(loaded.checksum(), game.checksum());
        run(&mut game, 300);
        run(&mut loaded, 300);
        assert_eq!(loaded.checksum(), game.checksum());
    }
}

#[test]
fn a_bot_fires_its_three_missiles_and_steps_ashore() {
    let mut game = pool([92, 440]);
    launch(&mut game, 100, 190);
    fill(
        &mut game.world,
        IRect::new(300, 100, 340, FLOOR - 1),
        Material::Rock,
    );
    let mut bot = Bot::new(0, BotLevel::Fort, 3);
    game.units[1].hp = 10_000;
    game.units[0].hp = 10_000;
    let (mut fired, mut left) = (0, false);
    for _ in 0..12_000 {
        let input = if game.active_player == Some(0) {
            bot.input(&game)
        } else {
            if game.phase == Phase::Action {
                game.enter_resolve();
            }
            TickInput::default()
        };
        game.step(&input);
        for event in game.drain_events() {
            fired += u32::from(matches!(event, GameEvent::VehicleFired { .. }));
            left |= matches!(event, GameEvent::VehicleLeft { .. });
        }
        if left {
            break;
        }
    }
    assert_eq!(fired, 3);
    assert!(left, "{:?}", game.vehicles);
    assert!(game.units[0].alive);
}

#[test]
fn a_broken_submarine_save_is_refused() {
    let mut game = pool([40, 420]);
    launch(&mut game, 200, 190);
    let breaks: [fn(&mut Game); 4] = [
        |game| game.vehicles[0].rounds = SUBMARINE_MISSILES + 1,
        |game| game.vehicles[0].clock = 5,
        |game| {
            game.vehicles[0].rounds = 0;
            game.vehicles[0].clock = SUBMARINE_FUSE_TICKS + 1;
        },
        |game| game.vehicles[0].hp = SUBMARINE_HP + 1,
    ];
    for (index, broken) in breaks.iter().enumerate() {
        let mut copy = game.clone();
        broken(&mut copy);
        assert!(Game::load(&copy.save()).is_err(), "{index}");
    }
}
