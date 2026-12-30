use crate::support::{fill, flat_map, held, idle, step_until, to_phase};
use crate::vehicles::{drive, duel, parked, rest, tap, unit_of, vehicle, vehicle_settings};
use sf_core::IRect;
use sf_game::tuning::{BORE_BITES, BORE_DAMAGE, BORE_TICKS, VEHICLE_HP};
use sf_game::{Buttons, Game, GameEvent, Motion, Phase, Vehicle, VehicleKind};
use sf_sim::{Material, World};

const HILL: IRect = IRect {
    min_x: 240,
    min_y: 150,
    max_x: 340,
    max_y: 199,
};

fn hill_map() -> World {
    let mut world = flat_map();
    fill(&mut world, HILL, Material::Rock);
    world
}

fn aboard(map: &World) -> (Game, u8) {
    let mut game = duel(vehicle_settings(), map, [200, 420]);
    let id = parked(&mut game, VehicleKind::Borer, 212);
    tap(&mut game, Buttons::BACKFLIP);
    assert_eq!(unit_of(&game, 0).motion, Motion::Driving);
    (game, id)
}

fn working(map: &World) -> (Game, u8) {
    let (mut game, id) = aboard(map);
    let events = tap(&mut game, Buttons::FIRE);
    assert!(events.contains(&GameEvent::BoringStarted {
        vehicle: id,
        unit: 0
    }));
    (game, id)
}

fn borer(game: &Game, id: u8) -> &Vehicle {
    vehicle(game, id)
}

fn count(game: &Game, area: IRect, material: Material) -> u32 {
    game.world().count_in_rect(area, |other| other == material)
}

const BORE: Buttons = Buttons::FIRE.union(Buttons::RIGHT);

#[test]
fn a_borer_tunnels_level_through_a_hill() {
    let (mut game, id) = working(&hill_map());
    let start = borer(&game, id).rect();
    for _ in 0..240 {
        game.step(&held(BORE));
        assert_eq!(borer(&game, id).rect().min_y, start.min_y);
    }
    let end = borer(&game, id).rect();
    assert_eq!(end.min_x - start.min_x, 60);
    let tunnel = IRect::new(HILL.min_x, end.min_y, end.max_x, end.max_y);
    assert_eq!(count(&game, tunnel, Material::Rock), 0);
    let floor = IRect::new(HILL.min_x, 200, end.max_x, 200);
    assert_eq!(count(&game, floor, Material::Rock), floor.width() as u32);
}

#[test]
fn drilling_reports_the_head() {
    let (mut game, _) = working(&hill_map());
    let events = drive(&mut game, BORE, 40);
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::Drilled {
            unit: 0,
            dx: 1,
            dy: 0,
            ..
        }
    )));
}

#[test]
fn a_borer_dives_and_climbs_back_out() {
    let (mut game, id) = working(&flat_map());
    let start = borer(&game, id).rect();
    drive(&mut game, BORE | Buttons::DOWN, 100);
    assert_eq!(borer(&game, id).rect().min_y, start.min_y + 25);
    assert_eq!(borer(&game, id).aim_tenths, -450);
    drive(&mut game, BORE | Buttons::UP, 200);
    assert!(borer(&game, id).rect().max_y <= start.max_y);
    assert_eq!(borer(&game, id).aim_tenths, 450);
}

#[test]
fn a_borer_drops_into_a_cave() {
    let mut map = hill_map();
    let cave = IRect::new(250, 170, 320, 239);
    fill(&mut map, cave, Material::Empty);
    let (mut game, id) = working(&map);
    drive(&mut game, BORE, 420);
    assert_eq!(borer(&game, id).rect().max_y, cave.max_y);
}

#[test]
fn nothing_is_dug_without_fire() {
    let (mut game, id) = working(&hill_map());
    let before = count(&game, HILL, Material::Rock);
    drive(&mut game, Buttons::RIGHT, 100);
    rest(&mut game, 20);
    assert_eq!(count(&game, HILL, Material::Rock), before);
    assert!(borer(&game, id).rect().max_x < HILL.min_x);
}

#[test]
fn bedrock_stops_a_borer() {
    let mut map = hill_map();
    let wall = IRect::new(260, 150, 270, 199);
    fill(&mut map, wall, Material::Bedrock);
    let (mut game, id) = working(&map);
    drive(&mut game, BORE, 400);
    assert_eq!(borer(&game, id).rect().max_x, wall.min_x - 1);
    assert_eq!(
        count(&game, wall, Material::Bedrock),
        (wall.width() * wall.height()) as u32
    );
}

#[test]
fn five_bites_hurt_then_the_head_only_digs() {
    let (mut game, id) = aboard(&flat_map());
    let target = parked(&mut game, VehicleKind::Tank, 238);
    tap(&mut game, Buttons::FIRE);
    assert_eq!(borer(&game, id).rounds, BORE_BITES);
    let events = drive(&mut game, BORE, 120);
    let bites = events
        .iter()
        .filter(|event| matches!(event, GameEvent::BoreBit { .. }))
        .count();
    assert_eq!(bites, usize::from(BORE_BITES));
    let left = VEHICLE_HP - i32::from(BORE_BITES) * BORE_DAMAGE;
    assert_eq!(vehicle(&game, target).hp, left);
    assert_eq!(borer(&game, id).rounds, 0);
    assert_eq!(borer(&game, id).hp, VEHICLE_HP);
}

#[test]
fn a_bite_hurts_a_unit_but_not_the_driver() {
    let mut game = duel(vehicle_settings(), &flat_map(), [200, 236]);
    parked(&mut game, VehicleKind::Borer, 210);
    tap(&mut game, Buttons::BACKFLIP);
    tap(&mut game, Buttons::FIRE);
    let (driver, enemy) = (unit_of(&game, 0).hp, unit_of(&game, 1).hp);
    drive(&mut game, BORE, 15);
    assert_eq!(unit_of(&game, 1).hp, enemy - BORE_DAMAGE);
    assert_eq!(unit_of(&game, 0).hp, driver);
}

#[test]
fn the_work_ends_with_its_time() {
    let (mut game, id) = working(&hill_map());
    assert_eq!(game.phase(), Phase::Action);
    assert!(game.phase_ticks_left() > BORE_TICKS - 10);
    let turn = game.turns_played();
    assert!(step_until(&mut game, BORE_TICKS + 600, |game| game
        .turns_played()
        > turn));
    assert_eq!(borer(&game, id).driver, Some(0));
}

#[test]
fn leaving_ends_the_turn_in_the_tunnel() {
    let (mut game, id) = working(&hill_map());
    drive(&mut game, BORE, 240);
    game.step(&idle());
    tap(&mut game, Buttons::BACKFLIP);
    assert_eq!(borer(&game, id).driver, None);
    assert_eq!(game.phase(), Phase::Resolve);
    rest(&mut game, 30);
    let unit = unit_of(&game, 0);
    assert_eq!(unit.motion, Motion::Grounded);
    assert_eq!(unit.rect().max_y, 199);
    assert!(unit.rect().min_x >= HILL.min_x - 40);
}

#[test]
fn a_game_saved_while_boring_resumes_identically() {
    let (mut game, _) = working(&hill_map());
    drive(&mut game, BORE, 37);
    let mut loaded = Game::load(&game.save()).expect("load");
    assert_eq!(loaded.checksum(), game.checksum());
    drive(&mut game, BORE | Buttons::DOWN, 120);
    drive(&mut loaded, BORE | Buttons::DOWN, 120);
    assert_eq!(loaded.checksum(), game.checksum());
    to_phase(&mut game, Phase::Resolve);
}
