use crate::support::{calm_settings, fill, flat_map, held, idle, to_phase};
use sf_core::{FxVec2, IRect, IVec2};
use sf_game::tuning::{DRILL_IDLE_TICKS, UNIT_HEIGHT, UNIT_WIDTH};
use sf_game::{
    Buttons, Command, Game, GameSettings, Motion, Phase, TickInput, Unit, UnitControl, WeaponKind,
    step_unit,
};
use sf_sim::{Material, World};

const GROUND_OFFSET: i32 = 70;
const UNIT_X: i32 = 238;
const BLOB_RADIUS: i32 = 12;
const FREEDOM_TICKS: u32 = 300;
const GRAIN_FREEDOM_TICKS: u32 = 60;
const CEILING_TICKS: u32 = 1500;

fn ground_top(world: &World) -> i32 {
    world.height() - GROUND_OFFSET
}

fn standing_unit(world: &World) -> Unit {
    let top_left = IVec2 {
        x: UNIT_X,
        y: ground_top(world) - UNIT_HEIGHT,
    };
    let mut unit = Unit::new(0, 0, top_left, 100);
    unit.motion = Motion::Grounded;
    unit
}

fn tick(world: &mut World, unit: &mut Unit) {
    world.clear_bodies();
    step_unit(unit, world, UnitControl::default(), 0, true);
    world.stamp_body(unit.rect());
    world.step();
}

fn assert_surfaces_from_a_blob(material: Material) {
    let mut world = flat_map();
    let mut unit = standing_unit(&world);
    let center = unit.center();
    world.spawn_blob(center.x, center.y, BLOB_RADIUS, material);
    assert!(world.rect_blocked(unit.rect()), "{material:?} did not bury");
    let mut freed_after = None;
    for elapsed in 1..FREEDOM_TICKS {
        tick(&mut world, &mut unit);
        if freed_after.is_none() && unit.buried_ticks == 0 {
            freed_after = Some(elapsed);
        }
    }
    world.clear_bodies();
    let lost = 100 - unit.hp;
    assert!(freed_after.is_some(), "{material:?} trapped the unit");
    assert_eq!(unit.buried_ticks, 0, "{material:?}");
    assert!(!world.rect_blocked(unit.rect()), "{material:?}");
    assert!(unit.alive, "{material:?}");
    assert!((4..=30).contains(&lost), "{material:?} lost {lost}");
}

#[test]
fn a_sand_bomb_never_traps_a_unit() {
    assert_surfaces_from_a_blob(Material::Sand);
}

#[test]
fn burial_works_for_every_solid() {
    for material in [
        Material::Dirt,
        Material::Rock,
        Material::Ice,
        Material::Snow,
    ] {
        assert_surfaces_from_a_blob(material);
    }
}

#[test]
fn a_few_grains_do_not_hurt() {
    let mut world = flat_map();
    let mut unit = standing_unit(&world);
    let rect = unit.rect();
    world.place(rect.min_x, rect.max_y, Material::Sand);
    step_unit(&mut unit, &world, UnitControl::default(), 0, true);
    assert_eq!(unit.hp, 100);
    assert_eq!(unit.buried_ticks, 0);
    assert!(!world.rect_blocked(unit.rect()));
}

#[test]
fn drilling_through_sand_never_suffocates() {
    let mut map = flat_map();
    let bed = IRect::new(0, ground_top(&map), map.width() - 1, map.height() - 1);
    fill(&mut map, bed, Material::Sand);
    let settings = GameSettings {
        units_per_player: 1,
        ..calm_settings()
    };
    let spawns = [
        IVec2 { x: 225, y: 0 },
        IVec2 {
            x: 225 + 18 * UNIT_WIDTH,
            y: 0,
        },
    ];
    let mut game = Game::with_spawns(settings, 2, &map, 1, &spawns);
    to_phase(&mut game, Phase::Action);
    game.step(&TickInput {
        buttons: Buttons::empty(),
        commands: vec![Command::SelectWeapon(WeaponKind::Drill)],
    });
    let id = usize::from(game.active_unit().expect("active unit"));
    let start = &game.units()[id];
    let (hp, depth) = (start.hp, start.rect().max_y);
    game.step(&held(Buttons::FIRE));
    assert!(game.drill().is_some());
    for elapsed in 0..120 {
        game.step(&held(Buttons::FIRE | Buttons::DOWN));
        let unit = &game.units()[id];
        assert_eq!(unit.buried_ticks, 0, "buried at tick {elapsed}");
        assert_eq!(unit.hp, hp, "hurt at tick {elapsed}");
    }
    for _ in 0..DRILL_IDLE_TICKS {
        game.step(&idle());
    }
    assert!(game.drill().is_none());
    assert!(game.units()[id].rect().max_y >= depth + 10);
}

#[test]
fn a_single_stuck_grain_never_hurts() {
    let cells = standing_unit(&flat_map()).rect();
    for y in cells.min_y..=cells.max_y {
        for x in cells.min_x..=cells.max_x {
            let mut world = flat_map();
            let mut unit = standing_unit(&world);
            world.place(x, y, Material::Rock);
            let freed = (1..GRAIN_FREEDOM_TICKS).any(|_| {
                step_unit(&mut unit, &world, UnitControl::default(), 0, true);
                unit.buried_ticks == 0 && !world.rect_blocked(unit.rect())
            });
            assert!(freed, "grain at {x},{y} trapped the unit");
            assert_eq!(unit.hp, 100, "grain at {x},{y}");
        }
    }
}

#[test]
fn a_buried_unit_never_leaves_the_grid_by_the_top() {
    let mut world = flat_map();
    let mut unit = standing_unit(&world);
    unit.hp = 10_000;
    let rect = unit.rect();
    let column = IRect::new(rect.min_x - 3, 0, rect.max_x + 3, rect.max_y);
    fill(&mut world, column, Material::Rock);
    for elapsed in 0..CEILING_TICKS {
        step_unit(&mut unit, &world, UnitControl::default(), 0, true);
        assert!(unit.rect().min_y >= 0, "left the grid at tick {elapsed}");
    }
    assert_eq!(unit.rect().min_y, 0);
    assert!(unit.hp < 10_000);
}

#[test]
fn a_thin_ceiling_never_traps_a_unit_forever() {
    let mut world = flat_map();
    let mut unit = standing_unit(&world);
    unit.pos = FxVec2::from_ints(UNIT_X, 0);
    let rect = unit.rect();
    let ceiling = IRect::new(rect.min_x - 3, 0, rect.max_x + 3, 3);
    fill(&mut world, ceiling, Material::Rock);
    for _ in 0..CEILING_TICKS {
        step_unit(&mut unit, &world, UnitControl::default(), 0, true);
    }
    let free = unit.buried_ticks == 0 && !world.rect_blocked(unit.rect());
    assert!(!unit.alive || free, "stuck with {} hp", unit.hp);
}
