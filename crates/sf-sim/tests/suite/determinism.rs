use sf_sim::scenes::{busy_scene, calm_scene};
use sf_sim::{Material, World};

const MATERIALS: [Material; 15] = [
    Material::Empty,
    Material::Sand,
    Material::Dirt,
    Material::Rock,
    Material::Water,
    Material::Oil,
    Material::Lava,
    Material::Acid,
    Material::Wood,
    Material::Ice,
    Material::Gunpowder,
    Material::Obsidian,
    Material::Steam,
    Material::Smoke,
    Material::Fire,
];

fn counts(world: &World) -> Vec<usize> {
    MATERIALS.iter().map(|&mat| world.count(mat)).collect()
}

#[test]
fn same_seed_same_result() {
    let mut first = busy_scene(7);
    let mut second = busy_scene(7);
    assert_eq!(first.checksum(), second.checksum());
    for step in 0..600 {
        first.step();
        second.step();
        assert_eq!(first.checksum(), second.checksum(), "step {step}");
    }
}

#[test]
fn different_seed_diverges() {
    let mut first = busy_scene(1);
    let mut second = busy_scene(2);
    for _ in 0..600 {
        first.step();
        second.step();
    }
    assert_ne!(first.checksum(), second.checksum());
}

#[test]
fn sleep_does_not_change_results() {
    let mut sleeping = busy_scene(11);
    let mut awake = busy_scene(11);
    for step in 0..600 {
        awake.wake_all();
        sleeping.step();
        awake.step();
        assert_eq!(sleeping.checksum(), awake.checksum(), "step {step}");
    }
}

#[test]
fn calm_scene_settles() {
    let mut world = calm_scene(5);
    let mut steps = 0;
    while !world.is_settled() && steps < 3000 {
        world.step();
        steps += 1;
    }
    assert!(world.is_settled(), "still active after {steps} steps");
}

#[test]
fn calm_scene_conserves_mass() {
    let mut world = calm_scene(5);
    let initial = counts(&world);
    for step in 0..1000 {
        world.step();
        assert_eq!(counts(&world), initial, "step {step}");
    }
}

#[test]
fn clone_is_independent() {
    let mut world = busy_scene(3);
    for _ in 0..50 {
        world.step();
    }
    let before = world.checksum();
    let mut copy = world.clone();
    for _ in 0..100 {
        copy.step();
    }
    assert_eq!(world.checksum(), before);
    assert_ne!(copy.checksum(), before);
}
