use sf_core::{Fx, FxVec2, IVec2};
use sf_game::tuning::{OUTSIDE_DAMAGE, OUTSIDE_DAMAGE_TICKS, UNIT_HEIGHT, UNIT_WIDTH};
use sf_game::{Motion, Unit, UnitControl, step_unit, step_unit_within};
use sf_sim::{Material, World};

const WIDTH: i32 = 296;
const HEIGHT: i32 = 120;
const SEA_TOP: i32 = 60;
const HP: i32 = 200;
const BOUNDS: (i32, i32) = (48, 247);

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
    step_unit_within(unit, world, control, 0, true, BOUNDS).damage
}

fn settle(unit: &mut Unit, world: &World) {
    for _ in 0..120 {
        step(unit, world, UnitControl::default());
    }
}

fn settle_in_place(unit: &mut Unit, world: &World) {
    let x = unit.pos.x;
    for _ in 0..120 {
        step(unit, world, UnitControl::default());
        unit.pos.x = x;
    }
}

#[test]
fn a_unit_can_swim_into_the_open_sea() {
    let world = sea();
    let mut unit = floating_unit(BOUNDS.0 + 4);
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
    assert!(leftmost < BOUNDS.0);
}

#[test]
fn units_in_the_open_sea_take_damage_over_time() {
    let world = sea();
    for x in [BOUNDS.0 - 40, BOUNDS.1 + 36] {
        let mut unit = floating_unit(x);
        settle_in_place(&mut unit, &world);
        unit.hp = HP;
        unit.outside_clock = 0;
        let mut taken = 0;
        for _ in 0..OUTSIDE_DAMAGE_TICKS * 2 {
            taken += step(&mut unit, &world, UnitControl::default());
        }
        assert_eq!(taken, OUTSIDE_DAMAGE * 2, "{x}");
        assert_eq!(unit.hp, HP - taken, "{x}");
    }
}

#[test]
fn units_inside_the_play_bounds_feel_no_current() {
    let world = sea();
    let half = UNIT_WIDTH / 2;
    for x in [BOUNDS.0 - half, 150, BOUNDS.1 - half] {
        let mut unit = floating_unit(x);
        for _ in 0..300 {
            step(&mut unit, &world, UnitControl::default());
        }
        assert_eq!(unit.hp, HP, "{x}");
        assert_eq!(unit.outside_clock, 0, "{x}");
        assert_eq!(unit.pos.floor().x, x);
    }
}

#[test]
fn the_open_sea_pulls_units_back() {
    let world = sea();
    for (start, direction) in [(BOUNDS.0 - 40, 1), (BOUNDS.1 + 36, -1)] {
        let mut unit = floating_unit(start);
        settle_in_place(&mut unit, &world);
        let mut previous = unit.pos.x;
        for _ in 0..260 {
            step(&mut unit, &world, UnitControl::default());
            assert!((unit.pos.x - previous) * direction >= Fx::ZERO, "{start}");
            previous = unit.pos.x;
        }
        assert!((BOUNDS.0..=BOUNDS.1).contains(&unit.center().x), "{start}");
    }
}

#[test]
fn swimming_against_the_current_does_not_win() {
    let world = sea();
    let mut unit = floating_unit(BOUNDS.1 - 20);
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
    assert!(rightmost >= BOUNDS.1);
    assert!(rightmost < BOUNDS.1 + 1 + 12);
}

#[test]
fn units_cannot_go_beyond_the_grid_edge() {
    let world = sea();
    let mut unit = floating_unit(6);
    let mut leftmost = i32::MAX;
    for _ in 0..200 {
        unit.vel = FxVec2::new(Fx::from_int(-3), Fx::ZERO);
        step(&mut unit, &world, UnitControl::default());
        leftmost = leftmost.min(unit.rect().min_x);
    }
    assert!(leftmost >= 0);
    let mut unit = floating_unit(WIDTH - 12);
    let mut rightmost = i32::MIN;
    for _ in 0..200 {
        unit.vel = FxVec2::new(Fx::from_int(3), Fx::ZERO);
        step(&mut unit, &world, UnitControl::default());
        rightmost = rightmost.max(unit.rect().max_x);
    }
    assert!(rightmost < WIDTH);
}

#[test]
fn a_plain_step_treats_the_whole_grid_as_playable() {
    let world = sea();
    let mut unit = floating_unit(4);
    settle(&mut unit, &world);
    let hp = unit.hp;
    let control = UnitControl {
        left: true,
        ..UnitControl::default()
    };
    for _ in 0..400 {
        step_unit(&mut unit, &world, control, 0, true);
    }
    assert!(unit.rect().min_x >= 0);
    assert_eq!(unit.outside_clock, 0);
    assert_eq!(unit.hp, hp);
}

fn iced_sea() -> World {
    let mut world = sea();
    for x in 0..WIDTH {
        world.place(x, SEA_TOP, Material::Ice);
    }
    world
}

fn gap_to_bounds(unit: &Unit) -> i32 {
    let x = unit.center().x;
    (BOUNDS.0 - x).max(x - BOUNDS.1).max(0)
}

fn fight_the_current(world: &World, mut unit: Unit, control: UnitControl) -> (i32, i32) {
    settle_in_place(&mut unit, world);
    let before = gap_to_bounds(&unit);
    for _ in 0..200 {
        step(&mut unit, world, control);
    }
    (before, gap_to_bounds(&unit))
}

fn outward_cases() -> [(i32, UnitControl); 2] {
    let left = UnitControl {
        left: true,
        ..UnitControl::default()
    };
    let right = UnitControl {
        right: true,
        ..UnitControl::default()
    };
    [(BOUNDS.0 - 30, left), (BOUNDS.1 + 26, right)]
}

#[test]
fn swimming_outward_loses_on_both_sides() {
    let world = sea();
    let outcomes = outward_cases().map(|(x, control)| {
        let (before, after) = fight_the_current(&world, floating_unit(x), control);
        (x, before, after)
    });
    for (x, before, after) in outcomes {
        assert!(before > 0 && (after < before), "{outcomes:?} {x}");
    }
}

#[test]
fn walking_outward_on_ice_loses_on_both_sides() {
    let world = iced_sea();
    let outcomes = outward_cases().map(|(x, control)| {
        let mut unit = Unit::new(
            0,
            0,
            IVec2 {
                x,
                y: SEA_TOP - UNIT_HEIGHT,
            },
            HP,
        );
        unit.motion = Motion::Grounded;
        let (before, after) = fight_the_current(&world, unit, control);
        (x, before, after)
    });
    for (x, before, after) in outcomes {
        assert!(before > 0 && (after < before), "{outcomes:?} {x}");
    }
}
