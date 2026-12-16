mod support;

use sf_core::{IRect, IVec2};
use sf_game::bot_terrain::{Environment, MIN_DESTINATION_SPACING, WALK_LENGTHS, Walk, distance};
use sf_game::{Facing, Game, GameSettings, Phase, Unit};
use sf_sim::{Material, World};
use support::{calm_settings, fill, flat_map, held, to_phase};

const GROUND: i32 = 200;

fn action_game(map: &World, spawn: IVec2) -> Game {
    let spawns = [spawn, IVec2 { x: 400, y: 0 }];
    let settings = GameSettings {
        units_per_player: 1,
        ..calm_settings()
    };
    let mut game = Game::with_spawns(settings, 2, map, 1, &spawns);
    to_phase(&mut game, Phase::Action);
    game
}

fn bare_terrain(game: &Game) -> World {
    let mut terrain = game.world().clone();
    terrain.clear_bodies();
    terrain
}

fn subject(game: &Game) -> Unit {
    game.units()
        .iter()
        .find(|unit| unit.id == game.active_unit().expect("active unit"))
        .expect("unit")
        .clone()
}

fn walk(facing: Facing, ticks: u32, jump: bool) -> Walk {
    Walk {
        facing,
        ticks,
        jump,
    }
}

fn first_unit_game(map: &World) -> (Game, Unit) {
    let probe = action_game(map, IVec2 { x: 100, y: 0 });
    let active = usize::from(probe.active_player().expect("active player"));
    let mut spawns = [IVec2 { x: 400, y: 0 }; 2];
    spawns[active] = IVec2 { x: 100, y: 0 };
    let settings = GameSettings {
        units_per_player: 1,
        ..calm_settings()
    };
    let mut game = Game::with_spawns(settings, 2, map, 1, &spawns);
    to_phase(&mut game, Phase::Action);
    let unit = subject(&game);
    (game, unit)
}

#[test]
fn walking_covers_one_cell_per_five_ticks_and_is_repeatable() {
    let (game, unit) = first_unit_game(&flat_map());
    let terrain = bare_terrain(&game);
    let environment = Environment::new(&game, &terrain);
    let first = environment.simulate(&unit, walk(Facing::Right, 40, false));
    let second = environment.simulate(&unit, walk(Facing::Right, 40, false));
    assert_eq!(first.unit, second.unit);
    assert_eq!(first.buttons, second.buttons);
    assert_eq!(first.unit.center().x - unit.center().x, 8);
    assert!(!first.died);
    assert_eq!(first.damage, 0);
}

#[test]
fn a_jump_clears_a_wall_that_blocks_walking() {
    let mut map = flat_map();
    fill(
        &mut map,
        IRect::new(110, GROUND - 5, 111, GROUND - 1),
        Material::Rock,
    );
    let (game, unit) = first_unit_game(&map);
    let terrain = bare_terrain(&game);
    let environment = Environment::new(&game, &terrain);
    let plain = environment.simulate(&unit, walk(Facing::Right, 140, false));
    let jumping = environment.simulate(&unit, walk(Facing::Right, 140, true));
    assert!(plain.unit.center().x < 110);
    assert!(jumping.unit.center().x > 112);
}

#[test]
fn walking_off_a_deadly_drop_is_reported_as_death() {
    let mut map = flat_map();
    fill(&mut map, IRect::new(120, GROUND, 400, 269), Material::Empty);
    let (game, unit) = first_unit_game(&map);
    let terrain = bare_terrain(&game);
    let environment = Environment::new(&game, &terrain);
    let reach = environment.simulate(&unit, walk(Facing::Right, 140, false));
    assert!(reach.died || reach.damage > 0);
    let standing = environment.simulate(&unit, walk(Facing::Right, 0, false));
    assert!(environment.rank(&reach) < environment.rank(&standing));
}

#[test]
fn lava_and_map_edges_raise_the_danger() {
    let mut map = flat_map();
    fill(
        &mut map,
        IRect::new(103, GROUND - 3, 120, GROUND - 1),
        Material::Lava,
    );
    let (game, unit) = first_unit_game(&map);
    let terrain = bare_terrain(&game);
    let environment = Environment::new(&game, &terrain);
    let (calm_game, calm_unit) = first_unit_game(&flat_map());
    let calm_terrain = bare_terrain(&calm_game);
    let calm = Environment::new(&calm_game, &calm_terrain);
    assert!(environment.danger(&unit) > calm.danger(&calm_unit) + 20);
    let edge = environment.simulate(&unit, walk(Facing::Left, 140, false));
    assert!(environment.danger(&edge.unit) > calm.danger(&calm_unit));
}

#[test]
fn reachable_destinations_are_distinct_and_start_with_standing_still() {
    let (game, unit) = first_unit_game(&flat_map());
    let terrain = bare_terrain(&game);
    let environment = Environment::new(&game, &terrain);
    let reaches = environment.reachable(&unit, 400, &WALK_LENGTHS, true);
    assert!(reaches[0].buttons.is_empty());
    assert!(reaches.len() > 4);
    for (index, reach) in reaches.iter().enumerate() {
        for other in &reaches[index + 1..] {
            let gap = distance(reach.unit.center(), other.unit.center());
            assert!(gap >= MIN_DESTINATION_SPACING);
        }
    }
}

#[test]
fn an_unreachable_time_limit_leaves_only_the_standing_position() {
    let (game, unit) = first_unit_game(&flat_map());
    let terrain = bare_terrain(&game);
    let environment = Environment::new(&game, &terrain);
    assert_eq!(
        environment.reachable(&unit, 10, &WALK_LENGTHS, true).len(),
        1
    );
}

#[test]
fn the_simulated_buttons_reproduce_the_real_movement() {
    let mut map = flat_map();
    fill(
        &mut map,
        IRect::new(110, GROUND - 5, 111, GROUND - 1),
        Material::Rock,
    );
    for (facing, jump) in [
        (Facing::Right, true),
        (Facing::Left, false),
        (Facing::Right, false),
    ] {
        let (mut game, unit) = first_unit_game(&map);
        let terrain = bare_terrain(&game);
        let reach = Environment::new(&game, &terrain).simulate(&unit, walk(facing, 100, jump));
        for &buttons in &reach.buttons {
            game.step(&held(buttons));
        }
        assert_eq!(subject(&game).pos, reach.unit.pos);
    }
}
