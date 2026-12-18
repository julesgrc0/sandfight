use sf_core::{Fx, FxVec2, IVec2};
use sf_game::tuning::{OUTSIDE_DAMAGE, OUTSIDE_DAMAGE_TICKS, OUTSIDE_REACH};
use sf_game::{Motion, Unit, UnitControl, step_unit_reaching};
use sf_sim::{Material, World};

const WIDTH: i32 = 200;
const HEIGHT: i32 = 120;
const SEA_TOP: i32 = 60;
const HP: i32 = 200;

fn sea() -> World {
    let mut world = World::new(WIDTH, HEIGHT, 3);
    for y in SEA_TOP..HEIGHT {
        for x in 0..WIDTH {
            let material = if y >= 110 {
                Material::Rock
            } else {
                Material::Water
            };
            world.place(x, y, material);
        }
    }
    world
}

fn floating_unit(x: i32) -> Unit {
    let mut unit = Unit::new(0, 0, IVec2 { x, y: SEA_TOP - 4 }, HP);
    unit.motion = Motion::Airborne;
    unit
}

fn step(unit: &mut Unit, world: &World, control: UnitControl) -> i32 {
    step_unit_reaching(unit, world, control, 0, true, OUTSIDE_REACH).damage
}

fn settle(unit: &mut Unit, world: &World) {
    for _ in 0..120 {
        step(unit, world, UnitControl::default());
    }
}

#[test]
fn a_unit_can_swim_past_the_map_edge() {
    let world = sea();
    let mut unit = floating_unit(4);
    settle(&mut unit, &world);
    assert!(unit.floating());
    let mut leftmost = unit.center().x;
    for _ in 0..200 {
        let control = UnitControl {
            left: true,
            ..UnitControl::default()
        };
        step(&mut unit, &world, control);
        leftmost = leftmost.min(unit.center().x);
    }
    assert!(leftmost < 0);
}

#[test]
fn units_outside_the_map_take_damage_over_time() {
    let world = sea();
    let mut unit = floating_unit(-30);
    settle_in_place(&mut unit, &world);
    unit.hp = HP;
    unit.outside_clock = 0;
    let mut taken = 0;
    for _ in 0..OUTSIDE_DAMAGE_TICKS * 2 {
        taken += step(&mut unit, &world, UnitControl::default());
    }
    assert_eq!(taken, OUTSIDE_DAMAGE * 2);
    assert_eq!(unit.hp, HP - taken);
}

fn settle_in_place(unit: &mut Unit, world: &World) {
    let x = unit.pos.x;
    for _ in 0..120 {
        step(unit, world, UnitControl::default());
        unit.pos.x = x;
    }
}

#[test]
fn units_inside_the_map_take_no_outside_damage() {
    let world = sea();
    let mut unit = floating_unit(100);
    for _ in 0..300 {
        step(&mut unit, &world, UnitControl::default());
    }
    assert_eq!(unit.hp, HP);
}

#[test]
fn the_current_pulls_units_back_to_the_map() {
    let world = sea();
    let mut unit = floating_unit(-40);
    settle_in_place(&mut unit, &world);
    let mut previous = unit.pos.x;
    for _ in 0..260 {
        step(&mut unit, &world, UnitControl::default());
        assert!(unit.pos.x >= previous);
        previous = unit.pos.x;
    }
    assert!(unit.center().x >= 0);
}

#[test]
fn swimming_against_the_current_does_not_win() {
    let world = sea();
    let mut unit = floating_unit(10);
    settle(&mut unit, &world);
    let control = UnitControl {
        right: true,
        ..UnitControl::default()
    };
    let mut rightmost = unit.center().x;
    for _ in 0..1200 {
        step(&mut unit, &world, control);
        rightmost = rightmost.max(unit.center().x);
    }
    assert!(rightmost < WIDTH + 12);
}

#[test]
fn units_cannot_go_beyond_the_outside_reach() {
    let world = sea();
    let mut unit = floating_unit(-OUTSIDE_REACH + 6);
    unit.motion = Motion::Airborne;
    let mut leftmost = i32::MAX;
    for _ in 0..200 {
        unit.vel = FxVec2::new(Fx::from_int(-3), Fx::ZERO);
        step(&mut unit, &world, UnitControl::default());
        leftmost = leftmost.min(unit.rect().min_x);
    }
    assert!(leftmost >= -OUTSIDE_REACH);
    let mut unit = floating_unit(WIDTH + OUTSIDE_REACH - 12);
    let mut rightmost = i32::MIN;
    for _ in 0..200 {
        unit.vel = FxVec2::new(Fx::from_int(3), Fx::ZERO);
        step(&mut unit, &world, UnitControl::default());
        rightmost = rightmost.max(unit.rect().max_x);
    }
    assert!(rightmost < WIDTH + OUTSIDE_REACH);
}

#[test]
fn the_map_edge_stays_a_wall_without_reach() {
    let world = sea();
    let mut unit = floating_unit(4);
    settle(&mut unit, &world);
    let control = UnitControl {
        left: true,
        ..UnitControl::default()
    };
    for _ in 0..400 {
        step_unit_reaching(&mut unit, &world, control, 0, true, 0);
    }
    assert!(unit.rect().min_x >= 0);
}

#[test]
fn solid_edge_rows_stay_blocking_outside() {
    let mut world = sea();
    for y in 0..HEIGHT {
        world.place(0, y, Material::Rock);
    }
    let mut unit = floating_unit(4);
    settle(&mut unit, &world);
    let control = UnitControl {
        left: true,
        ..UnitControl::default()
    };
    for _ in 0..400 {
        step(&mut unit, &world, control);
    }
    assert!(unit.rect().min_x >= 1);
}
