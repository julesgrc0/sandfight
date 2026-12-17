use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use sf_sim::scenes::{busy_scene, idle_terrain, sand_rain, water_pool};
use sf_sim::{CLUSTER_REACH, Material, World};
use std::hint::black_box;

const WIDTH: i32 = 640;
const HEIGHT: i32 = 360;
const SEED: u64 = 1;
const EXPLOSION_RADIUS: i32 = 16;

fn advanced(mut world: World, steps: u32) -> World {
    for _ in 0..steps {
        world.step();
    }
    world
}

fn bench_step(c: &mut Criterion, name: &str, prepared: World) {
    c.bench_function(name, |b| {
        b.iter_batched(
            || prepared.clone(),
            |mut world| {
                world.step();
                world
            },
            BatchSize::LargeInput,
        )
    });
}

fn steps(c: &mut Criterion) {
    bench_step(
        c,
        "step_sand_rain_640x360",
        advanced(sand_rain(WIDTH, HEIGHT, SEED), 30),
    );
    let mut pool = water_pool(WIDTH, HEIGHT, SEED);
    for y in HEIGHT / 2..HEIGHT {
        pool.place(WIDTH / 2, y, Material::Empty);
    }
    bench_step(c, "step_water_pool_640x360", advanced(pool, 60));
    bench_step(c, "step_busy_480x270", advanced(busy_scene(SEED), 100));
    bench_step(c, "step_idle_640x360", idle_terrain(WIDTH, HEIGHT, SEED));
}

fn explosion(c: &mut Criterion) {
    let mut terrain = World::new(WIDTH, HEIGHT, SEED);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            terrain.place(x, y, Material::Dirt);
        }
    }
    let region = sf_core::IRect::new(
        WIDTH / 2 - EXPLOSION_RADIUS - CLUSTER_REACH,
        HEIGHT / 2 - EXPLOSION_RADIUS - CLUSTER_REACH,
        WIDTH / 2 + EXPLOSION_RADIUS + CLUSTER_REACH,
        HEIGHT / 2 + EXPLOSION_RADIUS + CLUSTER_REACH,
    );
    c.bench_function("cluster_analysis_r16", |b| {
        b.iter(|| black_box(&terrain).clusters(region))
    });
    c.bench_function("explode_r16", |b| {
        b.iter_batched(
            || terrain.clone(),
            |mut world| {
                let report = world.explode(WIDTH / 2, HEIGHT / 2, EXPLOSION_RADIUS);
                (world, report)
            },
            BatchSize::LargeInput,
        )
    });
}

fn encoding(c: &mut Criterion) {
    let world = idle_terrain(WIDTH, HEIGHT, SEED);
    c.bench_function("snapshot_640x360", |b| {
        b.iter(|| black_box(&world).snapshot())
    });
    c.bench_function("checksum_640x360", |b| {
        b.iter(|| black_box(&world).checksum())
    });
}

criterion_group!(benches, steps, explosion, encoding);
criterion_main!(benches);
