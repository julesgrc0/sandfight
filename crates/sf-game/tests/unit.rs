use sf_core::{Fx, FxVec2, IRect, IVec2};
use sf_game::tuning::{LIQUID_FALL_SPEED, PARACHUTE_FALL_SPEED};
use sf_game::{Motion, Unit, UnitControl, UnitStep, step_unit};
use sf_sim::{Material, World};

const GROUND_TOP: i32 = 91;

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

fn grounded_unit(x: i32, y: i32) -> Unit {
    let mut unit = Unit::new(0, 0, IVec2 { x, y }, 200);
    unit.motion = Motion::Grounded;
    unit
}

fn airborne_unit(x: i32, y: i32) -> Unit {
    let mut unit = grounded_unit(x, y);
    unit.motion = Motion::Airborne;
    unit
}

fn run(
    unit: &mut Unit,
    world: &World,
    control: UnitControl,
    ticks: u32,
    wind: i32,
    fall_damage: bool,
) -> UnitStep {
    let mut total = UnitStep::default();
    for _ in 0..ticks {
        let step = step_unit(unit, world, control, wind, fall_damage);
        total.landed |= step.landed;
        total.jumped |= step.jumped;
        total.damage += step.damage;
        total.died |= step.died;
    }
    total
}

fn right() -> UnitControl {
    UnitControl {
        right: true,
        ..UnitControl::default()
    }
}

fn left() -> UnitControl {
    UnitControl {
        left: true,
        ..UnitControl::default()
    }
}

fn jump() -> UnitControl {
    UnitControl {
        jump: true,
        ..UnitControl::default()
    }
}

fn backflip() -> UnitControl {
    UnitControl {
        backflip: true,
        ..UnitControl::default()
    }
}

fn tall_world() -> World {
    let mut world = World::new(200, 200, 7);
    fill(&mut world, IRect::new(0, 150, 199, 199), Material::Rock);
    world
}

#[test]
fn unit_rests_on_flat_ground() {
    let world = flat_world();
    let mut unit = grounded_unit(50, GROUND_TOP);
    run(&mut unit, &world, UnitControl::default(), 120, 0, true);
    assert_eq!(unit.pos, FxVec2::from_ints(50, GROUND_TOP));
    assert_eq!(unit.motion, Motion::Grounded);
    assert_eq!(unit.hp, 200);
}

#[test]
fn walks_twelve_cells_per_second() {
    let world = flat_world();
    let mut unit = grounded_unit(50, GROUND_TOP);
    run(&mut unit, &world, right(), 60, 0, true);
    assert_eq!(
        unit.pos.floor(),
        IVec2 {
            x: 62,
            y: GROUND_TOP
        }
    );
    run(&mut unit, &world, left(), 60, 0, true);
    assert_eq!(
        unit.pos.floor(),
        IVec2 {
            x: 50,
            y: GROUND_TOP
        }
    );
}

#[test]
fn climbs_three_cell_steps_but_not_four() {
    let mut world = flat_world();
    fill(&mut world, IRect::new(55, 97, 90, 99), Material::Rock);
    let mut unit = grounded_unit(50, GROUND_TOP);
    run(&mut unit, &world, right(), 100, 0, true);
    assert_eq!(unit.pos.floor().y, GROUND_TOP - 3);
    assert!(unit.pos.floor().x > 60);
    assert_eq!(unit.motion, Motion::Grounded);

    let mut world = flat_world();
    fill(&mut world, IRect::new(55, 96, 90, 99), Material::Rock);
    let mut unit = grounded_unit(50, GROUND_TOP);
    run(&mut unit, &world, right(), 100, 0, true);
    assert_eq!(
        unit.pos.floor(),
        IVec2 {
            x: 50,
            y: GROUND_TOP
        }
    );
}

#[test]
fn walks_down_stairs_without_falling() {
    let mut world = flat_world();
    for x in 60..200 {
        let drop = ((x - 60) / 2).min(15);
        fill(
            &mut world,
            IRect::new(x, 100, x, 99 + drop),
            Material::Empty,
        );
    }
    let mut unit = grounded_unit(50, GROUND_TOP);
    for _ in 0..200 {
        step_unit(&mut unit, &world, right(), 0, true);
        assert_eq!(unit.motion, Motion::Grounded);
    }
    assert!(unit.pos.floor().y > GROUND_TOP + 10);
}

#[test]
fn forward_jump_arc() {
    let world = flat_world();
    let mut unit = grounded_unit(50, GROUND_TOP);
    let first = step_unit(&mut unit, &world, jump(), 0, true);
    assert!(first.jumped);
    let mut peak = unit.pos.floor().y;
    let mut landed = false;
    for _ in 0..200 {
        let step = step_unit(&mut unit, &world, UnitControl::default(), 0, true);
        peak = peak.min(unit.pos.floor().y);
        if step.landed {
            landed = true;
            break;
        }
    }
    assert!(landed);
    let distance = unit.pos.floor().x - 50;
    assert!((17..=21).contains(&distance), "distance {distance}");
    let rise = GROUND_TOP - peak;
    assert!((7..=9).contains(&rise), "rise {rise}");
    assert_eq!(unit.hp, 200);
}

#[test]
fn backflip_goes_back_and_high() {
    let world = flat_world();
    let mut unit = grounded_unit(100, GROUND_TOP);
    let first = step_unit(&mut unit, &world, backflip(), 0, true);
    assert!(first.jumped);
    let mut peak = unit.pos.floor().y;
    let mut landed = false;
    for _ in 0..200 {
        let step = step_unit(&mut unit, &world, UnitControl::default(), 0, true);
        peak = peak.min(unit.pos.floor().y);
        if step.landed {
            landed = true;
            break;
        }
    }
    assert!(landed);
    let distance = 100 - unit.pos.floor().x;
    assert!((5..=8).contains(&distance), "distance {distance}");
    let rise = GROUND_TOP - peak;
    assert!((17..=20).contains(&rise), "rise {rise}");
}

#[test]
fn jump_wins_over_backflip() {
    let world = flat_world();
    let mut unit = grounded_unit(100, GROUND_TOP);
    let both = UnitControl {
        jump: true,
        backflip: true,
        ..UnitControl::default()
    };
    step_unit(&mut unit, &world, both, 0, true);
    assert!(unit.vel.x > Fx::ZERO);
}

#[test]
fn fall_damage_thresholds() {
    let world = flat_world();
    let mut short = airborne_unit(50, GROUND_TOP - 20);
    let result = run(&mut short, &world, UnitControl::default(), 200, 0, true);
    assert!(result.landed);
    assert_eq!(result.damage, 0);

    let mut long = airborne_unit(50, GROUND_TOP - 60);
    let result = run(&mut long, &world, UnitControl::default(), 300, 0, true);
    assert!(result.landed);
    assert!(
        (30..=33).contains(&result.damage),
        "damage {}",
        result.damage
    );
    assert_eq!(long.hp, 200 - result.damage);

    let mut harmless = airborne_unit(50, GROUND_TOP - 60);
    let result = run(&mut harmless, &world, UnitControl::default(), 300, 0, false);
    assert!(result.landed);
    assert_eq!(result.damage, 0);
}

#[test]
fn parachute_lands_softly() {
    let world = tall_world();
    let mut unit = Unit::new(0, 0, IVec2 { x: 50, y: 41 }, 200);
    let mut landed = false;
    for _ in 0..600 {
        let step = step_unit(&mut unit, &world, UnitControl::default(), 10, true);
        assert!(unit.vel.y <= PARACHUTE_FALL_SPEED);
        assert_eq!(step.damage, 0);
        if step.landed {
            landed = true;
            break;
        }
    }
    assert!(landed);
    assert_eq!(unit.hp, 200);
    assert_eq!(unit.motion, Motion::Grounded);
    assert!(unit.pos.floor().x > 60);

    let mut calm = Unit::new(0, 0, IVec2 { x: 50, y: 41 }, 200);
    run(&mut calm, &world, UnitControl::default(), 600, 0, true);
    assert_eq!(calm.pos.floor().x, 50);
}

#[test]
fn liquid_slows_falling_and_walking() {
    let mut world = flat_world();
    fill(&mut world, IRect::new(20, 40, 150, 99), Material::Water);
    let mut sinking = airborne_unit(50, 50);
    run(&mut sinking, &world, UnitControl::default(), 30, 0, true);
    assert_eq!(sinking.vel.y, LIQUID_FALL_SPEED);
    assert!(sinking.pos.floor().y - 50 <= 19);

    let mut walker = grounded_unit(50, GROUND_TOP);
    run(&mut walker, &world, right(), 60, 0, true);
    assert_eq!(walker.pos.floor().x, 56);
}

#[test]
fn hazard_damage_rates() {
    let cases = [
        (Material::Lava, 20),
        (Material::Acid, 12),
        (Material::Fire, 8),
    ];
    for (material, expected) in cases {
        let mut world = flat_world();
        world.place(49, 95, material);
        let mut unit = grounded_unit(50, GROUND_TOP);
        let result = run(&mut unit, &world, UnitControl::default(), 60, 0, true);
        assert_eq!(result.damage, expected, "{material:?}");
        assert_eq!(unit.hp, 200 - expected);
    }
    let mut world = flat_world();
    fill(&mut world, IRect::new(45, 91, 60, 91), Material::Water);
    let mut unit = grounded_unit(50, GROUND_TOP);
    let result = run(&mut unit, &world, UnitControl::default(), 60, 0, true);
    assert_eq!(result.damage, 4);
}

#[test]
fn hazards_can_kill() {
    let mut world = flat_world();
    world.place(49, 95, Material::Lava);
    let mut unit = grounded_unit(50, GROUND_TOP);
    unit.hp = 5;
    let result = run(&mut unit, &world, UnitControl::default(), 15, 0, true);
    assert!(result.died);
    assert!(!unit.alive);
    assert_eq!(unit.hp, 0);
}

#[test]
fn world_edges_block() {
    let world = flat_world();
    let mut unit = grounded_unit(3, GROUND_TOP);
    run(&mut unit, &world, left(), 100, 0, true);
    assert_eq!(unit.pos.floor().x, 0);
    let mut unit = grounded_unit(190, GROUND_TOP);
    run(&mut unit, &world, right(), 100, 0, true);
    assert_eq!(unit.pos.floor().x, 195);
    let mut flying = airborne_unit(190, 40);
    flying.vel = FxVec2::from_ints(5, 0);
    run(&mut flying, &world, UnitControl::default(), 100, 0, true);
    assert_eq!(flying.pos.floor().x, 195);
}

#[test]
fn terrain_removed_under_unit_makes_it_fall() {
    let mut world = flat_world();
    let mut unit = grounded_unit(50, GROUND_TOP);
    fill(&mut world, IRect::new(40, 100, 70, 109), Material::Empty);
    step_unit(&mut unit, &world, UnitControl::default(), 0, true);
    assert_eq!(unit.motion, Motion::Airborne);
    let result = run(&mut unit, &world, UnitControl::default(), 100, 0, true);
    assert!(result.landed);
    assert_eq!(unit.pos.floor().y, GROUND_TOP + 10);
}

#[test]
fn knockback_then_landing_applies_fall_damage() {
    let world = flat_world();
    let mut unit = grounded_unit(50, GROUND_TOP);
    unit.knock(FxVec2::from_ints(0, -5));
    assert_eq!(unit.motion, Motion::Airborne);
    let result = run(&mut unit, &world, UnitControl::default(), 300, 0, true);
    assert!(result.landed);
    assert!(
        (40..=50).contains(&result.damage),
        "damage {}",
        result.damage
    );
    assert_eq!(unit.hp, 200 - result.damage);
}

#[test]
fn buried_unit_stays_put_and_can_be_dug_out() {
    let mut world = flat_world();
    world.place(52, 93, Material::Sand);
    let mut unit = grounded_unit(50, GROUND_TOP);
    for tick in 0..60 {
        let control = if tick % 2 == 0 { right() } else { jump() };
        step_unit(&mut unit, &world, control, 0, true);
    }
    assert_eq!(unit.pos, FxVec2::from_ints(50, GROUND_TOP));
    world.explode(52, 95, 12);
    run(&mut unit, &world, UnitControl::default(), 120, 0, true);
    assert!(unit.pos.floor().y > GROUND_TOP);
}

#[test]
fn dead_units_do_not_move() {
    let world = flat_world();
    let mut unit = airborne_unit(50, 40);
    unit.alive = false;
    let before = unit.clone();
    let step = step_unit(&mut unit, &world, right(), 0, true);
    assert_eq!(unit, before);
    assert_eq!(step, UnitStep::default());
}

#[test]
fn apply_damage_reports_only_the_killing_call() {
    let mut unit = grounded_unit(50, GROUND_TOP);
    unit.hp = 10;
    assert!(!unit.apply_damage(0));
    assert!(!unit.apply_damage(-5));
    assert!(!unit.apply_damage(4));
    assert_eq!(unit.hp, 6);
    assert!(unit.apply_damage(100));
    assert_eq!((unit.hp, unit.alive), (0, false));
    assert!(!unit.apply_damage(5));
}
