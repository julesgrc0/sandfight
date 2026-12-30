use super::submarine::berths;
use super::{VehicleKind, VehicleMotion};
use crate::flyover::Cargo;
use crate::game::{Game, Phase};
use crate::input::{Buttons, TickInput};
use crate::settings::{CrateRate, GameSettings, MapSize};
use crate::tuning::{
    SUBMARINE_DRAFT, SUBMARINE_HP, SUBMARINE_MISSILES, SUBMARINE_WIDTH, UNIT_HEIGHT, UNIT_WIDTH,
};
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
