use sf_core::{Fx, FxVec2, IRect, IVec2};
use sf_game::tuning::{
    AIR_JUMP, AIR_JUMPS, BURN_TICKS, CLIMB_TICKS_PER_CELL, ESCAPE_HOP_TICKS, GRAVITY,
    LIQUID_FALL_SPEED, PARACHUTE_FALL_SPEED,
};
use sf_game::{
    Game, GameSettings, Load, Motion, Projectile, ProjectileStep, TickInput, Unit, UnitControl,
    UnitStep, WeaponKind, step_projectile, step_unit,
};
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
    sinking.sink_ticks = 60;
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
        (Material::Lava, 4),
        (Material::Acid, 12),
        (Material::Fire, 6),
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
    fill(&mut world, IRect::new(49, 90, 49, 99), Material::Lava);
    fill(&mut world, IRect::new(55, 90, 55, 99), Material::Lava);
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
fn buried_unit_ignores_controls_and_can_be_dug_out() {
    let mut world = flat_world();
    world.place(52, 93, Material::Sand);
    let mut unit = grounded_unit(50, GROUND_TOP);
    for tick in 0..20 {
        let control = if tick % 2 == 0 { right() } else { jump() };
        step_unit(&mut unit, &world, control, 0, true);
    }
    assert_eq!(unit.pos, FxVec2::from_ints(50, GROUND_TOP - 5));
    world.explode(52, 95, 12);
    run(&mut unit, &world, UnitControl::default(), 120, 0, true);
    assert_eq!(unit.buried_ticks, 0);
    assert!(unit.pos.floor().y > GROUND_TOP);
}

#[test]
fn dead_units_ignore_their_controls() {
    let world = flat_world();
    let mut unit = grave(50, GROUND_TOP);
    let before = unit.clone();
    let step = step_unit(&mut unit, &world, right(), 0, true);
    assert_eq!(unit, before);
    assert_eq!(step, UnitStep::default());
}

fn grave(x: i32, y: i32) -> Unit {
    let mut unit = grounded_unit(x, y);
    unit.hp = 0;
    unit.alive = false;
    unit
}

fn assert_at_rest(unit: &Unit, x: i32, y: i32) {
    assert_eq!(unit.pos, FxVec2::from_ints(x, y));
    assert_eq!(unit.vel, FxVec2::ZERO);
    assert_eq!(unit.motion, Motion::Grounded);
}

#[test]
fn a_grave_falls_when_its_ground_is_blown_away() {
    let mut world = flat_world();
    let mut unit = grave(50, GROUND_TOP);
    fill(&mut world, IRect::new(40, 100, 70, 109), Material::Empty);
    fill(&mut world, IRect::new(50, 100, 50, 109), Material::Rock);
    let step = run(&mut unit, &world, right(), 100, 0, true);
    assert_eq!(step, UnitStep::default());
    assert_at_rest(&unit, 50, GROUND_TOP + 10);
}

#[test]
fn a_unit_killed_in_the_air_lands() {
    let world = flat_world();
    for (motion, y) in [
        (Motion::Airborne, 40),
        (Motion::Parachute, -30),
        (Motion::Climbing, 40),
        (Motion::Roped, 40),
        (Motion::Drilling, 40),
    ] {
        let mut unit = grave(50, y);
        unit.motion = motion;
        unit.vel = FxVec2::from_ints(3, -4);
        let mut last = y;
        for _ in 0..200 {
            step_unit(&mut unit, &world, UnitControl::default(), 3, true);
            assert!(unit.pos.floor().y >= last, "{motion:?}");
            last = unit.pos.floor().y;
        }
        assert_at_rest(&unit, 50, GROUND_TOP);
    }
}

#[test]
fn a_grave_stops_at_the_bottom_of_the_world() {
    let world = World::new(200, 120, 7);
    let mut unit = grave(50, 40);
    run(&mut unit, &world, UnitControl::default(), 200, 0, true);
    assert_at_rest(&unit, 50, 111);
    assert_eq!(unit.rect().max_y, world.height() - 1);
}

#[test]
fn a_grave_sinks_through_water() {
    let mut world = flat_world();
    fill(&mut world, IRect::new(0, 60, 199, 99), Material::Water);
    let mut unit = grave(50, 60);
    run(&mut unit, &world, UnitControl::default(), 200, 0, true);
    assert_at_rest(&unit, 50, GROUND_TOP);
}

#[test]
fn a_resting_grave_does_not_change() {
    let mut world = flat_world();
    fill(&mut world, IRect::new(51, 100, 53, 119), Material::Empty);
    let mut unit = grave(50, GROUND_TOP);
    fill(&mut world, IRect::new(53, 100, 53, 119), Material::Rock);
    let before = unit.clone();
    run(&mut unit, &world, UnitControl::default(), 120, 0, true);
    assert_eq!(unit, before);
}

#[test]
fn a_grave_needs_ground_under_its_middle() {
    let mut world = flat_world();
    fill(&mut world, IRect::new(51, 100, 53, 109), Material::Empty);
    let mut unit = grave(50, GROUND_TOP);
    run(&mut unit, &world, UnitControl::default(), 120, 0, true);
    assert_at_rest(&unit, 50, GROUND_TOP + 10);
}

#[test]
fn a_grave_never_blocks_units_or_shots() {
    let settings = GameSettings {
        units_per_player: 1,
        wind: false,
        ..GameSettings::default()
    };
    let spawns = [50, 70, 150].map(|x| IVec2 { x, y: 0 });
    let mut game = Game::with_spawns(settings, 3, &flat_world(), 1, &spawns);
    for _ in 0..600 {
        game.step(&TickInput::default());
    }
    game.forfeit(1);
    game.step(&TickInput::default());
    let fallen = game.units()[1].clone();
    assert!(!fallen.alive);
    assert!(!game.world().rect_blocked(fallen.rect()));
    let mut walker = game.units()[0].clone();
    let mut terrain = game.world().clone();
    terrain.clear_bodies();
    run(&mut walker, &terrain, right(), 200, 0, true);
    assert!(walker.rect().min_x > fallen.rect().max_x);
    let mut shot = Projectile {
        weapon: WeaponKind::Rifle,
        owner: 0,
        pos: FxVec2::from_ints(fallen.rect().min_x - 3, fallen.center().y),
        vel: FxVec2::from_ints(3, 0),
        age: 30,
        fuse: None,
        load: Load::Bullet,
        homing: None,
        hunted: None,
    };
    for _ in 0..4 {
        let step = step_projectile(&mut shot, &terrain, game.units(), 0);
        assert_eq!(step, ProjectileStep::Flying);
    }
    assert!(shot.pos.floor().x > fallen.rect().max_x);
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

fn wall_world(material: Material) -> World {
    let mut world = flat_world();
    fill(&mut world, IRect::new(100, 70, 105, 99), material);
    world
}

fn jump_right() -> UnitControl {
    UnitControl {
        right: true,
        jump: true,
        ..UnitControl::default()
    }
}

fn grab_the_wall(unit: &mut Unit, world: &World) {
    step_unit(unit, world, jump_right(), 0, true);
    step_unit(unit, world, right(), 0, true);
}

#[test]
fn unit_hangs_on_a_wall_after_a_jump_toward_it() {
    let world = wall_world(Material::Rock);
    let mut unit = grounded_unit(95, GROUND_TOP);
    grab_the_wall(&mut unit, &world);
    assert_eq!(unit.motion, Motion::Climbing);
    assert_eq!(unit.vel, FxVec2::ZERO);
}

#[test]
fn unit_climbs_a_tall_wall_and_stands_on_top() {
    let world = wall_world(Material::Rock);
    let mut unit = grounded_unit(95, GROUND_TOP);
    grab_the_wall(&mut unit, &world);
    let limit = 30 * CLIMB_TICKS_PER_CELL + 60;
    let mut ticks = 0;
    while unit.motion != Motion::Grounded && ticks < limit {
        step_unit(&mut unit, &world, right(), 0, true);
        ticks += 1;
    }
    assert_eq!(unit.motion, Motion::Grounded);
    assert!(unit.rect().max_y < 70);
    assert!(unit.rect().max_x >= 100);
}

#[test]
fn releasing_the_direction_drops_the_unit() {
    let world = wall_world(Material::Rock);
    let mut unit = grounded_unit(95, GROUND_TOP);
    grab_the_wall(&mut unit, &world);
    run(
        &mut unit,
        &world,
        right(),
        5 * CLIMB_TICKS_PER_CELL,
        0,
        true,
    );
    let height = unit.pos.y;
    assert_eq!(unit.motion, Motion::Climbing);
    step_unit(&mut unit, &world, UnitControl::default(), 0, true);
    assert_eq!(unit.motion, Motion::Airborne);
    run(&mut unit, &world, UnitControl::default(), 200, 0, true);
    assert_eq!(unit.motion, Motion::Grounded);
    assert!(unit.pos.y > height);
}

#[test]
fn jumping_while_hanging_pushes_away_from_the_wall() {
    let world = wall_world(Material::Rock);
    let mut unit = grounded_unit(95, GROUND_TOP);
    grab_the_wall(&mut unit, &world);
    run(
        &mut unit,
        &world,
        right(),
        3 * CLIMB_TICKS_PER_CELL,
        0,
        true,
    );
    let step = step_unit(&mut unit, &world, jump_right(), 0, true);
    assert!(step.jumped);
    assert_eq!(unit.motion, Motion::Airborne);
    assert_eq!(unit.facing, sf_game::Facing::Left);
    assert!(unit.vel.x < Fx::ZERO);
}

#[test]
fn climbing_unit_falls_when_the_wall_disappears() {
    let mut world = wall_world(Material::Rock);
    let mut unit = grounded_unit(95, GROUND_TOP);
    grab_the_wall(&mut unit, &world);
    fill(&mut world, IRect::new(100, 70, 105, 99), Material::Empty);
    step_unit(&mut unit, &world, right(), 0, true);
    assert_ne!(unit.motion, Motion::Climbing);
}

#[test]
fn unit_cannot_climb_a_wall_of_lava() {
    let world = wall_world(Material::Lava);
    let mut unit = grounded_unit(95, GROUND_TOP);
    step_unit(&mut unit, &world, jump_right(), 0, false);
    for _ in 0..100 {
        step_unit(&mut unit, &world, right(), 0, false);
        assert_ne!(unit.motion, Motion::Climbing);
    }
}

#[test]
fn ceiling_keeps_the_unit_hanging_in_place() {
    let mut world = wall_world(Material::Rock);
    fill(&mut world, IRect::new(90, 80, 99, 81), Material::Rock);
    let mut unit = grounded_unit(95, GROUND_TOP);
    grab_the_wall(&mut unit, &world);
    run(
        &mut unit,
        &world,
        right(),
        20 * CLIMB_TICKS_PER_CELL,
        0,
        true,
    );
    assert_eq!(unit.motion, Motion::Climbing);
    assert!(unit.rect().min_y >= 82);
}

fn ledge_world() -> World {
    let mut world = flat_world();
    fill(&mut world, IRect::new(66, 86, 199, 99), Material::Rock);
    world
}

fn jump_at_wall(world: &World, air_jump_after: Option<u32>) -> Unit {
    let mut unit = grounded_unit(50, GROUND_TOP);
    step_unit(&mut unit, world, jump(), 0, false);
    for tick in 0..120 {
        let control = if Some(tick) == air_jump_after {
            jump()
        } else {
            UnitControl::default()
        };
        step_unit(&mut unit, world, control, 0, false);
    }
    unit
}

#[test]
fn double_jump_reaches_a_ledge_a_single_jump_cannot() {
    let world = ledge_world();
    let single = jump_at_wall(&world, None);
    assert_eq!(single.motion, Motion::Grounded);
    assert_eq!(single.pos.floor().y, GROUND_TOP);
    assert!(single.pos.floor().x < 66);

    let double = jump_at_wall(&world, Some(10));
    assert_eq!(double.motion, Motion::Grounded);
    assert_eq!(double.pos.floor().y, 86 - 9);
    assert!(double.pos.floor().x >= 66);
}

#[test]
fn spamming_jump_cannot_fly() {
    let world = flat_world();
    let mut unit = grounded_unit(20, GROUND_TOP);
    let mut highest = 0;
    let mut jumps_since_landing = 0;
    for tick in 0..600 {
        let control = if tick % 2 == 0 {
            jump()
        } else {
            UnitControl::default()
        };
        let step = step_unit(&mut unit, &world, control, 0, false);
        if step.jumped {
            jumps_since_landing += 1;
        }
        assert!(jumps_since_landing <= 2, "tick {tick}");
        if step.landed {
            jumps_since_landing = 0;
        }
        highest = highest.max(GROUND_TOP - unit.pos.floor().y);
    }
    assert!(highest > 9, "highest {highest}");
    assert!(highest < 20, "highest {highest}");
}

#[test]
fn air_jump_recharges_only_on_landing() {
    let world = flat_world();
    let mut unit = grounded_unit(50, GROUND_TOP);
    step_unit(&mut unit, &world, jump(), 0, false);
    assert_eq!(unit.air_jumps, AIR_JUMPS);
    run(&mut unit, &world, UnitControl::default(), 10, 0, false);
    let step = step_unit(&mut unit, &world, jump(), 0, false);
    assert!(step.jumped);
    assert_eq!(unit.air_jumps, 0);
    assert_eq!(unit.vel.x, AIR_JUMP.x);
    run(&mut unit, &world, UnitControl::default(), 3, 0, false);
    let before = unit.vel;
    let step = step_unit(&mut unit, &world, jump(), 0, false);
    assert!(!step.jumped);
    assert_eq!(unit.vel.x, before.x);
    assert_eq!(unit.vel.y, before.y + GRAVITY);
    assert_eq!(unit.air_jumps, 0);
    for _ in 0..200 {
        if step_unit(&mut unit, &world, UnitControl::default(), 0, false).landed {
            break;
        }
    }
    assert_eq!(unit.motion, Motion::Grounded);
    step_unit(&mut unit, &world, UnitControl::default(), 0, false);
    assert_eq!(unit.air_jumps, AIR_JUMPS);
}

#[test]
fn knock_does_not_recharge_air_jump() {
    let world = flat_world();
    let mut unit = grounded_unit(50, 40);
    unit.air_jumps = 0;
    unit.knock(FxVec2::new(Fx::ZERO, Fx::from_int(-1)));
    let step = step_unit(&mut unit, &world, jump(), 0, false);
    assert!(!step.jumped);
    assert_eq!(unit.vel.y, Fx::from_int(-1) + GRAVITY);
    assert_eq!(unit.air_jumps, 0);
}

#[test]
fn parachute_cannot_air_jump() {
    let world = tall_world();
    let mut unit = Unit::new(0, 0, IVec2 { x: 50, y: 41 }, 200);
    unit.air_jumps = AIR_JUMPS;
    let step = step_unit(&mut unit, &world, jump(), 0, false);
    assert!(!step.jumped);
    assert_eq!(unit.motion, Motion::Parachute);
    assert!(unit.vel.y > Fx::ZERO);
    assert_eq!(unit.air_jumps, AIR_JUMPS);
}

fn steered(control: UnitControl) -> UnitControl {
    UnitControl {
        steered: true,
        ..control
    }
}

fn burning_unit(x: i32, y: i32) -> Unit {
    let mut unit = grounded_unit(x, y);
    unit.burning_ticks = BURN_TICKS;
    unit
}

fn assert_same_path(script: &[(u32, UnitControl)]) {
    let world = flat_world();
    let mut calm = grounded_unit(50, GROUND_TOP);
    let mut burning = burning_unit(50, GROUND_TOP);
    for &(ticks, control) in script {
        for tick in 0..ticks {
            let control = if tick == 0 {
                steered(control)
            } else {
                steered(UnitControl::default())
            };
            step_unit(&mut calm, &world, control, 0, false);
            step_unit(&mut burning, &world, control, 0, false);
            assert_eq!(
                (burning.pos, burning.vel, burning.motion, burning.facing),
                (calm.pos, calm.vel, calm.motion, calm.facing),
            );
        }
    }
}

#[test]
fn a_burning_unit_walks_like_any_other() {
    let world = flat_world();
    let mut calm = grounded_unit(50, GROUND_TOP);
    let mut burning = burning_unit(50, GROUND_TOP);
    run(&mut calm, &world, steered(right()), 30, 0, true);
    run(&mut burning, &world, steered(right()), 30, 0, true);
    assert!(calm.pos.floor().x > 50);
    assert_eq!(burning.pos, calm.pos);
    assert_eq!(burning.facing, calm.facing);
}

#[test]
fn a_burning_unit_jumps_and_flips_on_command() {
    assert_same_path(&[(60, jump())]);
    assert_same_path(&[(60, backflip())]);
    assert_same_path(&[(10, jump()), (60, jump())]);
}

#[test]
fn a_burning_unit_that_aims_stays_put() {
    let world = flat_world();
    let mut unit = burning_unit(50, GROUND_TOP);
    run(
        &mut unit,
        &world,
        steered(UnitControl::default()),
        BURN_TICKS,
        0,
        true,
    );
    assert_eq!(unit.pos, FxVec2::from_ints(50, GROUND_TOP));
    assert_eq!(unit.motion, Motion::Grounded);
}

fn lava_floor_world() -> World {
    let mut world = flat_world();
    fill(&mut world, IRect::new(46, 99, 57, 99), Material::Lava);
    world
}

#[test]
fn an_idle_unit_in_lava_still_hops_out() {
    let world = lava_floor_world();
    let mut unit = grounded_unit(50, GROUND_TOP);
    let mut hopped = false;
    for _ in 0..2 * ESCAPE_HOP_TICKS {
        step_unit(&mut unit, &world, steered(UnitControl::default()), 0, true);
        hopped |= unit.motion == Motion::Airborne;
    }
    assert!(hopped);
}

#[test]
fn a_commanded_unit_in_lava_never_hops_on_its_own() {
    let world = lava_floor_world();
    let mut unit = grounded_unit(50, GROUND_TOP);
    for _ in 0..ESCAPE_HOP_TICKS - 1 {
        step_unit(&mut unit, &world, steered(UnitControl::default()), 0, true);
    }
    step_unit(&mut unit, &world, steered(left()), 0, true);
    assert_eq!(unit.escape_clock, 0);
    assert_eq!(unit.facing, sf_game::Facing::Left);
    assert_eq!(unit.motion, Motion::Grounded);
}

#[test]
fn a_unit_out_of_its_turn_still_flees_the_fire() {
    let world = flat_world();
    let mut unit = burning_unit(50, GROUND_TOP);
    let mut hopped = false;
    for _ in 0..2 * ESCAPE_HOP_TICKS {
        step_unit(&mut unit, &world, UnitControl::default(), 0, true);
        hopped |= unit.motion == Motion::Airborne;
    }
    assert!(hopped);
}
