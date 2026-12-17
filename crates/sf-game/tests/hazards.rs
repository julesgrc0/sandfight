use sf_core::{FxVec2, IRect, IVec2};
use sf_game::tuning::{BURN_TICKS, SINK_TICKS};
use sf_game::{Motion, Unit, UnitControl, escape_direction, step_unit};
use sf_sim::{Material, World};

fn fill(world: &mut World, rect: IRect, mat: Material) {
    for y in rect.min_y..=rect.max_y {
        for x in rect.min_x..=rect.max_x {
            world.place(x, y, mat);
        }
    }
}

fn flat_world() -> World {
    let mut world = World::new(200, 120, 7);
    fill(&mut world, IRect::new(0, 100, 199, 119), Material::Rock);
    world
}

fn pool_world() -> World {
    let mut world = World::new(200, 200, 7);
    fill(&mut world, IRect::new(0, 150, 199, 199), Material::Rock);
    fill(&mut world, IRect::new(0, 70, 199, 149), Material::Water);
    world
}

fn unit_at(x: i32, y: i32, motion: Motion) -> Unit {
    let mut unit = Unit::new(0, 0, IVec2 { x, y }, 200);
    unit.motion = motion;
    unit
}

fn run(unit: &mut Unit, world: &World, control: UnitControl, ticks: u32) -> i32 {
    let mut damage = 0;
    for _ in 0..ticks {
        damage += step_unit(unit, world, control, 0, true).damage;
    }
    damage
}

fn idle() -> UnitControl {
    UnitControl::default()
}

fn count_around(world: &World, unit: &Unit, material: Material) -> u32 {
    world.count_in_rect(unit.rect().expand(1), |m| m == material)
}

fn lava_bucket_world() -> World {
    let mut world = flat_world();
    fill(&mut world, IRect::new(46, 99, 57, 99), Material::Lava);
    world
}

#[test]
fn units_float_with_their_head_above_water() {
    let world = pool_world();
    let mut unit = unit_at(50, 55, Motion::Airborne);
    run(&mut unit, &world, idle(), 300);
    let rect = unit.rect();
    let head = IRect::new(rect.min_x, rect.min_y, rect.max_x, rect.min_y + 2);
    assert!(unit.floating());
    assert_eq!(world.count_in_rect(head, |m| m == Material::Water), 0);
    assert!(world.count_in_rect(rect, |m| m == Material::Water) >= 23);
    assert_eq!(unit.motion, Motion::Grounded);
    assert_eq!(unit.hp, 200);
}

#[test]
fn floating_units_can_swim_and_jump_out() {
    let mut world = World::new(200, 120, 7);
    fill(&mut world, IRect::new(0, 100, 199, 119), Material::Rock);
    fill(&mut world, IRect::new(0, 70, 119, 99), Material::Water);
    fill(&mut world, IRect::new(120, 73, 199, 99), Material::Rock);
    let mut unit = unit_at(50, 67, Motion::Grounded);
    run(&mut unit, &world, idle(), 10);
    let start = unit.pos.floor();
    let right = UnitControl {
        right: true,
        ..UnitControl::default()
    };
    run(&mut unit, &world, right, 60);
    assert!(unit.pos.floor().x >= start.x + 5);

    let jump = UnitControl {
        jump: true,
        ..UnitControl::default()
    };
    let step = step_unit(&mut unit, &world, jump, 0, true);
    assert!(step.jumped);
    run(&mut unit, &world, idle(), 6);
    assert!(unit.pos.floor().y < start.y - 3);

    run(&mut unit, &world, idle(), 100);
    run(&mut unit, &world, right, 600);
    assert_eq!(unit.pos.floor().y, 64);
    assert!(unit.pos.floor().x >= 115);
    assert_eq!(unit.motion, Motion::Grounded);
    assert!(!unit.floating());
}

#[test]
fn damage_in_water_sinks_then_the_unit_rises() {
    let world = pool_world();
    let mut unit = unit_at(50, 67, Motion::Grounded);
    run(&mut unit, &world, idle(), 20);
    let surface = unit.pos.floor().y;
    unit.apply_damage(10);
    step_unit(&mut unit, &world, idle(), 0, true);
    assert_eq!(unit.sink_ticks, SINK_TICKS);
    assert!(!unit.floating());
    run(&mut unit, &world, idle(), 29);
    assert!(unit.pos.floor().y > surface + 10);
    run(&mut unit, &world, idle(), 400);
    assert_eq!(unit.sink_ticks, 0);
    assert!(unit.floating());
    assert_eq!(unit.pos.floor().y, surface);
}

#[test]
fn submerged_units_take_drowning_damage() {
    let world = pool_world();
    let mut unit = unit_at(50, 67, Motion::Grounded);
    run(&mut unit, &world, idle(), 20);
    assert_eq!(unit.hp, 200);
    unit.apply_damage(10);
    run(&mut unit, &world, idle(), 60);
    assert!(unit.hp < 190);
    assert!(unit.hp >= 180);
}

#[test]
fn a_few_lava_cells_hurt_less_than_a_lava_lake() {
    for (cells, expected) in [(1, 1), (4, 1), (10, 3), (30, 5)] {
        let mut world = flat_world();
        let mut placed = 0;
        'fill: for y in 90..=99 {
            for x in 49..=55 {
                if placed == cells {
                    break 'fill;
                }
                world.place(x, y, Material::Lava);
                placed += 1;
            }
        }
        let mut unit = unit_at(50, 91, Motion::Grounded);
        let damage = run(&mut unit, &world, idle(), 15);
        assert_eq!(damage, expected, "{cells} cells");
    }
}

#[test]
fn lava_sets_units_on_fire() {
    let mut world = flat_world();
    world.place(55, 95, Material::Lava);
    let mut unit = unit_at(50, 91, Motion::Grounded);
    assert!(!unit.burning());
    run(&mut unit, &world, idle(), 15);
    assert!(unit.burning());
    assert_eq!(unit.burning_ticks, BURN_TICKS);
}

#[test]
fn water_puts_out_a_burning_unit() {
    let mut world = flat_world();
    world.place(55, 95, Material::Water);
    let mut unit = unit_at(50, 91, Motion::Grounded);
    unit.burning_ticks = BURN_TICKS;
    step_unit(&mut unit, &world, idle(), 0, true);
    assert!(!unit.burning());
}

#[test]
fn burning_units_hop_toward_the_nearest_safe_ground() {
    let world = lava_bucket_world();
    let mut unit = unit_at(50, 91, Motion::Grounded);
    unit.burning_ticks = BURN_TICKS;
    let control = UnitControl {
        left: true,
        ..UnitControl::default()
    };
    let mut hopped = false;
    for _ in 0..30 {
        step_unit(&mut unit, &world, control, 0, true);
        hopped |= unit.motion == Motion::Airborne;
    }
    assert!(hopped);
    assert!(unit.pos.floor().x > 50);
}

#[test]
fn escape_direction_prefers_the_closest_safe_column() {
    let mut world = flat_world();
    let unit = unit_at(50, 91, Motion::Grounded);
    fill(&mut world, IRect::new(46, 99, 57, 99), Material::Lava);
    assert_eq!(escape_direction(&world, &unit), 1);

    let mut world = flat_world();
    fill(&mut world, IRect::new(47, 99, 58, 99), Material::Lava);
    assert_eq!(escape_direction(&world, &unit), -1);

    let mut world = flat_world();
    fill(&mut world, IRect::new(46, 99, 58, 99), Material::Lava);
    assert_eq!(escape_direction(&world, &unit), -1);

    let mut world = flat_world();
    fill(&mut world, IRect::new(0, 99, 199, 99), Material::Lava);
    assert_eq!(escape_direction(&world, &unit), 0);
}

#[test]
fn a_unit_in_a_lava_bucket_escapes_alive() {
    let world = lava_bucket_world();
    let mut unit = Unit::new(0, 0, IVec2 { x: 50, y: 91 }, 100);
    unit.motion = Motion::Grounded;
    run(&mut unit, &world, idle(), 600);
    assert!(unit.alive);
    assert!(unit.hp > 0);
    assert_eq!(count_around(&world, &unit, Material::Lava), 0);
    assert_ne!(unit.pos, FxVec2::from_ints(50, 91));
}

fn basin_world(material: Material) -> World {
    let mut world = World::new(200, 200, 7);
    fill(&mut world, IRect::new(0, 100, 199, 199), Material::Rock);
    fill(&mut world, IRect::new(90, 100, 109, 114), material);
    world
}

#[test]
fn water_is_never_a_floor() {
    let world = basin_world(Material::Water);
    let rect = IRect::new(95, 95, 99, 99);
    assert!(!world.rect_blocked(rect));
    let unit = unit_at(95, 91, Motion::Grounded);
    assert!(!unit.is_grounded(&world));
    let unit = unit_at(95, 99, Motion::Grounded);
    assert!(!unit.is_grounded(&world));
    let unit = unit_at(95, 100, Motion::Grounded);
    assert!(!unit.is_grounded(&world));
}

#[test]
fn a_unit_dropped_on_a_pond_floats_in_it() {
    let world = basin_world(Material::Water);
    for x in [92, 95, 100, 104] {
        let mut unit = unit_at(x, 60, Motion::Airborne);
        run(&mut unit, &world, idle(), 120);
        let rect = unit.rect();
        let head = IRect::new(rect.min_x, rect.min_y, rect.max_x, rect.min_y + 2);
        assert!(unit.floating(), "x {x} at {:?}", unit.pos.floor());
        assert_eq!(world.count_in_rect(head, |m| m == Material::Water), 0);
        assert!(world.count_in_rect(rect, |m| m == Material::Water) >= 23);
        assert_eq!(unit.motion, Motion::Grounded);
    }
}

#[test]
fn walking_off_a_shore_enters_the_water() {
    let world = basin_world(Material::Water);
    let mut unit = unit_at(80, 91, Motion::Grounded);
    let right = UnitControl {
        right: true,
        ..UnitControl::default()
    };
    run(&mut unit, &world, right, 400);
    run(&mut unit, &world, idle(), 120);
    assert!(unit.pos.floor().x >= 90, "x {:?}", unit.pos.floor());
    assert!(unit.floating(), "at {:?}", unit.pos.floor());
}

#[test]
fn units_sink_into_lava_and_acid() {
    for material in [Material::Lava, Material::Acid] {
        let world = basin_world(material);
        let mut unit = Unit::new(0, 0, IVec2 { x: 98, y: 60 }, 5000);
        unit.motion = Motion::Airborne;
        run(&mut unit, &world, idle(), 120);
        assert!(!unit.floating());
        assert!(
            unit.pos.floor().y > 91,
            "{material:?} at {:?}",
            unit.pos.floor()
        );
    }
}

fn shore_world(liquid: Material) -> World {
    let mut world = World::new(200, 200, 7);
    fill(&mut world, IRect::new(0, 100, 199, 199), Material::Rock);
    fill(&mut world, IRect::new(93, 100, 130, 130), liquid);
    world
}

#[test]
fn a_unit_perched_on_a_shore_edge_slips_into_the_water() {
    let world = shore_world(Material::Water);
    let mut unit = unit_at(91, 91, Motion::Grounded);
    run(&mut unit, &world, idle(), 4);
    assert_eq!(unit.pos.floor().x, 92);
    run(&mut unit, &world, idle(), 200);
    assert!(unit.pos.floor().x >= 93);
    assert!(unit.floating());
}

#[test]
fn cliff_edges_do_not_slip() {
    let mut world = World::new(200, 200, 7);
    fill(&mut world, IRect::new(0, 100, 92, 199), Material::Rock);
    let mut unit = unit_at(91, 91, Motion::Grounded);
    run(&mut unit, &world, idle(), 100);
    assert_eq!(unit.pos.floor(), IVec2 { x: 91, y: 91 });
    assert_eq!(unit.motion, Motion::Grounded);
}

#[test]
fn a_unit_with_three_supported_columns_stays() {
    let world = shore_world(Material::Water);
    let mut unit = unit_at(90, 91, Motion::Grounded);
    run(&mut unit, &world, idle(), 100);
    assert_eq!(unit.pos.floor(), IVec2 { x: 90, y: 91 });
    assert!(!unit.floating());
}
