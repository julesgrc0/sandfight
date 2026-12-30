use sf_core::{Fx, FxVec2, IRect, IVec2};
use sf_game::tuning::{OWNER_GRACE_TICKS, TICKS_PER_SECOND};
use sf_game::{
    Load, Motion, Projectile, ProjectileStep, Unit, WeaponKind, apply_explosion, damage_units,
    step_projectile,
};
use sf_sim::{Material, World};

fn open_world() -> World {
    World::new(400, 300, 3)
}

fn fill(world: &mut World, rect: IRect, mat: Material) {
    for y in rect.min_y..=rect.max_y {
        for x in rect.min_x..=rect.max_x {
            world.place(x, y, mat);
        }
    }
}

fn shot(weapon: WeaponKind, x: i32, y: i32, vx: i32, vy: i32) -> Projectile {
    Projectile {
        weapon,
        owner: 0,
        pos: FxVec2::from_ints(x, y),
        vel: FxVec2::from_ints(vx, vy),
        age: 0,
        fuse: None,
        load: Load::Weapon,
        homing: None,
        hunted: None,
    }
}

fn unit_at_center(id: u8, x: i32, y: i32, hp: i32) -> Unit {
    Unit::new(id, 0, IVec2 { x: x - 2, y: y - 4 }, hp)
}

fn fly_until_done(
    projectile: &mut Projectile,
    world: &World,
    units: &[Unit],
    wind: i32,
) -> ProjectileStep {
    for _ in 0..2000 {
        let step = step_projectile(projectile, world, units, wind);
        if step != ProjectileStep::Flying {
            return step;
        }
    }
    ProjectileStep::Flying
}

#[test]
fn ballistic_flight_without_wind() {
    let world = open_world();
    let mut rocket = shot(WeaponKind::Rocket, 50, 50, 3, 0);
    for _ in 0..20 {
        assert_eq!(
            step_projectile(&mut rocket, &world, &[], 0),
            ProjectileStep::Flying
        );
    }
    let cell = rocket.pos.floor();
    assert!((cell.x - 110).abs() <= 1, "x {}", cell.x);
    assert!((cell.y - 81).abs() <= 2, "y {}", cell.y);
    assert_eq!(rocket.age, 20);
}

#[test]
fn wind_pushes_wind_weapons_only() {
    let world = open_world();
    let drift = |weapon: WeaponKind, wind: i32| {
        let mut projectile = shot(weapon, 50, 50, 3, 0);
        for _ in 0..30 {
            step_projectile(&mut projectile, &world, &[], wind);
        }
        projectile.pos.floor().x
    };
    let pushed = drift(WeaponKind::Rocket, 10) - drift(WeaponKind::Rocket, 0);
    assert!((17..=20).contains(&pushed), "pushed {pushed}");
    assert_eq!(
        drift(WeaponKind::Grenade, 10),
        drift(WeaponKind::Grenade, 0)
    );
}

#[test]
fn impact_on_terrain() {
    let mut world = open_world();
    fill(&mut world, IRect::new(0, 200, 399, 299), Material::Rock);
    let mut rocket = shot(WeaponKind::Rocket, 50, 100, 2, 0);
    let step = fly_until_done(&mut rocket, &world, &[], 0);
    let ProjectileStep::Impact(cell) = step else {
        panic!("{step:?}");
    };
    assert_eq!(cell.y, 200);
    assert!(world.is_blocking(cell.x, cell.y));
}

#[test]
fn impact_on_unit() {
    let world = open_world();
    let unit = Unit::new(1, 1, IVec2 { x: 100, y: 96 }, 100);
    let mut rocket = shot(WeaponKind::Rocket, 80, 100, 3, 0);
    let step = fly_until_done(&mut rocket, &world, std::slice::from_ref(&unit), 0);
    let ProjectileStep::Impact(cell) = step else {
        panic!("{step:?}");
    };
    assert!(unit.rect().contains(cell.x, cell.y));
    assert_eq!(cell.x, 100);
}

#[test]
fn dead_units_are_not_hit() {
    let world = open_world();
    let mut unit = Unit::new(1, 1, IVec2 { x: 100, y: 96 }, 100);
    unit.alive = false;
    let mut rocket = shot(WeaponKind::Rocket, 80, 100, 3, 0);
    for _ in 0..30 {
        assert_eq!(
            step_projectile(&mut rocket, &world, std::slice::from_ref(&unit), 0),
            ProjectileStep::Flying
        );
    }
}

#[test]
fn owner_grace_period() {
    let world = open_world();
    let owner = unit_at_center(0, 100, 100, 100);
    let mut leaving = shot(WeaponKind::Rocket, 100, 100, 1, 0);
    for _ in 0..30 {
        assert_eq!(
            step_projectile(&mut leaving, &world, std::slice::from_ref(&owner), 0),
            ProjectileStep::Flying
        );
    }

    let stranger = unit_at_center(5, 100, 100, 100);
    let mut shot_at_stranger = shot(WeaponKind::Rocket, 100, 100, 1, 0);
    assert!(matches!(
        step_projectile(&mut shot_at_stranger, &world, &[stranger], 0),
        ProjectileStep::Impact(_)
    ));

    let mut late = shot(WeaponKind::Rocket, 100, 100, 1, 0);
    late.age = OWNER_GRACE_TICKS;
    assert!(matches!(
        step_projectile(&mut late, &world, &[owner], 0),
        ProjectileStep::Impact(_)
    ));
}

#[test]
fn no_tunneling_at_max_speed() {
    let mut world = open_world();
    fill(&mut world, IRect::new(200, 0, 200, 299), Material::Rock);
    let mut flat = shot(WeaponKind::Rocket, 150, 100, 8, 0);
    let step = fly_until_done(&mut flat, &world, &[], 0);
    let ProjectileStep::Impact(cell) = step else {
        panic!("{step:?}");
    };
    assert_eq!(cell.x, 200);

    let mut floor = open_world();
    fill(&mut floor, IRect::new(0, 200, 399, 200), Material::Rock);
    let mut diving = shot(WeaponKind::Rocket, 100, 150, 8, 8);
    let step = fly_until_done(&mut diving, &floor, &[], 0);
    let ProjectileStep::Impact(cell) = step else {
        panic!("{step:?}");
    };
    assert_eq!(cell.y, 200);
}

#[test]
fn projectile_leaving_sides_is_lost() {
    let world = open_world();
    let mut left = shot(WeaponKind::Rocket, 5, 100, -8, 0);
    assert_eq!(
        fly_until_done(&mut left, &world, &[], 0),
        ProjectileStep::Lost
    );
    let mut right = shot(WeaponKind::Rocket, 395, 100, 8, 0);
    assert_eq!(
        fly_until_done(&mut right, &world, &[], 0),
        ProjectileStep::Lost
    );
}

#[test]
fn projectile_above_top_keeps_flying() {
    let mut world = open_world();
    fill(&mut world, IRect::new(0, 250, 399, 299), Material::Rock);
    let mut rocket = shot(WeaponKind::Rocket, 100, 20, 1, -6);
    let mut highest = rocket.pos.floor().y;
    let mut result = ProjectileStep::Flying;
    for _ in 0..2000 {
        result = step_projectile(&mut rocket, &world, &[], 0);
        highest = highest.min(rocket.pos.floor().y);
        if result != ProjectileStep::Flying {
            break;
        }
    }
    assert!(highest < 0, "highest {highest}");
    let ProjectileStep::Impact(cell) = result else {
        panic!("{result:?}");
    };
    assert_eq!(cell.y, 250);
}

#[test]
fn bottom_edge_impacts() {
    let world = open_world();
    let mut rocket = shot(WeaponKind::Rocket, 100, 290, 0, 5);
    let step = fly_until_done(&mut rocket, &world, &[], 0);
    assert_eq!(step, ProjectileStep::Impact(IVec2 { x: 100, y: 299 }));
}

#[test]
fn fuse_explodes_in_place() {
    let world = open_world();
    let mut grenade = shot(WeaponKind::Grenade, 100, 100, 0, 0);
    grenade.fuse = Some(3);
    assert_eq!(
        step_projectile(&mut grenade, &world, &[], 0),
        ProjectileStep::Flying
    );
    assert_eq!(
        step_projectile(&mut grenade, &world, &[], 0),
        ProjectileStep::Flying
    );
    let cell = grenade.pos.floor();
    assert_eq!(
        step_projectile(&mut grenade, &world, &[], 0),
        ProjectileStep::Impact(cell)
    );
    assert_eq!(cell, IVec2 { x: 100, y: 100 });
}

#[test]
fn projectile_expires_after_max_age() {
    let world = open_world();
    let mut grenade = shot(WeaponKind::Grenade, 100, 100, 0, 0);
    grenade.age = TICKS_PER_SECOND * 1000;
    assert_eq!(
        step_projectile(&mut grenade, &world, &[], 0),
        ProjectileStep::Lost
    );
}

#[test]
fn explosion_damage_falls_off() {
    let at = IVec2 { x: 100, y: 100 };
    let mut units = [
        unit_at_center(0, 100, 100, 100),
        unit_at_center(1, 105, 100, 100),
        unit_at_center(2, 112, 100, 100),
        unit_at_center(3, 120, 100, 100),
    ];
    let outcome = damage_units(&mut units, at, 10, 45, Fx::ZERO, None);
    let damage = |id: u8| {
        outcome
            .hits
            .iter()
            .find(|hit| hit.0 == id)
            .map_or(0, |hit| hit.1)
    };
    assert_eq!(damage(0), 45);
    assert!((28..=30).contains(&damage(1)), "{}", damage(1));
    assert!((5..=7).contains(&damage(2)), "{}", damage(2));
    assert_eq!(damage(3), 0);
    assert_eq!(units[3].hp, 100);
    assert_eq!(units[0].hp, 55);
    assert!(outcome.kills.is_empty());
}

#[test]
fn explosion_knocks_units_away_and_up() {
    let at = IVec2 { x: 100, y: 100 };
    let mut units = [
        unit_at_center(0, 110, 100, 100),
        unit_at_center(1, 100, 100, 100),
        unit_at_center(2, 90, 105, 100),
    ];
    damage_units(&mut units, at, 10, 45, Fx::from_ratio(5, 2), None);
    assert!(units[0].vel.x > Fx::ZERO);
    assert!(units[0].vel.y < Fx::ZERO);
    assert_eq!(units[0].motion, Motion::Airborne);
    assert_eq!(units[1].vel.x, Fx::ZERO);
    assert!(units[1].vel.y < Fx::ZERO);
    assert!(units[2].vel.x < Fx::ZERO);
    assert!(units[2].vel.y < Fx::ZERO);
}

#[test]
fn explosion_without_knockback_leaves_motion_alone() {
    let at = IVec2 { x: 100, y: 100 };
    let mut units = [unit_at_center(0, 105, 100, 100)];
    let before = units[0].motion;
    damage_units(&mut units, at, 10, 45, Fx::ZERO, None);
    assert_eq!(units[0].motion, before);
    assert_eq!(units[0].vel, FxVec2::ZERO);
}

#[test]
fn explosion_kills_and_reports() {
    let at = IVec2 { x: 100, y: 100 };
    let mut units = [
        unit_at_center(0, 100, 100, 10),
        unit_at_center(1, 103, 100, 200),
        unit_at_center(2, 300, 100, 10),
    ];
    let outcome = damage_units(&mut units, at, 10, 45, Fx::ZERO, None);
    assert_eq!(outcome.kills, vec![0]);
    assert_eq!(outcome.hits.len(), 2);
    assert_eq!(outcome.hits[0], (0, 45));
    assert_eq!(outcome.hits[1].0, 1);
    assert!(!units[0].alive);
    assert_eq!(units[0].hp, 0);
    assert!(units[1].alive);
    assert!(units[2].alive);
}

#[test]
fn apply_explosion_carves_terrain() {
    let mut world = open_world();
    fill(&mut world, IRect::new(0, 100, 399, 299), Material::Rock);
    let mut units = [unit_at_center(0, 100, 94, 100)];
    let outcome = apply_explosion(
        &mut world,
        &mut units,
        IVec2 { x: 100, y: 100 },
        10,
        45,
        Fx::from_int(2),
        None,
    );
    assert!(outcome.cells_removed > 100);
    assert_ne!(world.material(100, 100), Material::Rock);
    assert!(units[0].hp < 100);

    let untouched = apply_explosion(
        &mut world,
        &mut units,
        IVec2 { x: 300, y: 200 },
        0,
        0,
        Fx::ZERO,
        None,
    );
    assert_eq!(untouched.cells_removed, 0);
    assert_eq!(world.material(300, 200), Material::Rock);
}

#[test]
fn an_authorless_explosion_keeps_the_known_attacker() {
    let mut units = [unit_at_center(0, 100, 100, 100)];
    let at = IVec2 { x: 100, y: 100 };
    damage_units(&mut units, at, 10, 0, Fx::ZERO, Some(1));
    assert_eq!(units[0].last_attacker, Some(1));
    damage_units(&mut units, at, 10, 5, Fx::ZERO, None);
    assert_eq!(units[0].last_attacker, Some(1));
}
