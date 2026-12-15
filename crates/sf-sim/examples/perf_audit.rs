use sf_sim::scenes::idle_terrain;
use sf_sim::{Material, World};
use std::hint::black_box;
use std::time::Instant;

const SIZES: [(&str, i32, i32); 4] = [
    ("Petite", 320, 180),
    ("Moyenne", 480, 270),
    ("Grande", 640, 360),
    ("Immense", 960, 540),
];
const SEED: u64 = 1;
const TICKS: usize = 120;
const CHUNK: i32 = 64;

fn fill(world: &mut World, min_x: i32, min_y: i32, max_x: i32, max_y: i32, mat: Material) {
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            world.place(x, y, mat);
        }
    }
}

fn idle(width: i32, height: i32) -> World {
    idle_terrain(width, height, SEED)
}

fn sand(width: i32, height: i32) -> World {
    let mut world = World::new(width, height, SEED);
    fill(
        &mut world,
        0,
        0,
        width - 1,
        height * 3 / 10 - 1,
        Material::Sand,
    );
    world
}

fn liquids(width: i32, height: i32) -> World {
    let mut world = World::new(width, height, SEED);
    let bottom = height * 3 / 10 - 1;
    let half = width / 2;
    fill(&mut world, 0, 0, half - 1, bottom, Material::Water);
    fill(&mut world, half, 0, width - 1, bottom, Material::Lava);
    world
}

fn total_chunks(width: i32, height: i32) -> usize {
    (((width + CHUNK - 1) / CHUNK) * ((height + CHUNK - 1) / CHUNK)) as usize
}

fn percentile(sorted: &[f64], ratio: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * ratio) as usize]
}

fn measure_scene(name: &str, size: &str, width: i32, height: i32, build: fn(i32, i32) -> World) {
    let mut world = build(width, height);
    let total = total_chunks(width, height);
    let mut times = Vec::with_capacity(TICKS);
    let mut awake_sum = 0usize;
    for _ in 0..TICKS {
        let start = Instant::now();
        world.step();
        times.push(start.elapsed().as_secs_f64() * 1000.0);
        awake_sum += world.active_chunks();
    }
    let mean = times.iter().sum::<f64>() / times.len() as f64;
    let mut sorted = times.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let awake = awake_sum as f64 / TICKS as f64 / total as f64 * 100.0;
    println!(
        "step|{name}|{size}|{:.3}|{:.3}|{:.3}|{:.3}|{:.0}",
        percentile(&sorted, 0.5),
        mean,
        percentile(&sorted, 0.99),
        sorted[sorted.len() - 1],
        awake
    );
}

fn time_loop<T>(iterations: u32, mut work: impl FnMut() -> T) -> f64 {
    for _ in 0..3 {
        black_box(work());
    }
    let mut samples = Vec::new();
    for _ in 0..iterations {
        let start = Instant::now();
        black_box(work());
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
    samples[samples.len() / 2]
}

fn main() {
    for (size, width, height) in SIZES {
        measure_scene("repos", size, width, height, idle);
        measure_scene("sable", size, width, height, sand);
        measure_scene("liquides", size, width, height, liquids);
    }
    for (size, width, height) in SIZES {
        let world = idle(width, height);
        let checksum = time_loop(200, || world.checksum());
        let snapshot = time_loop(200, || world.snapshot());
        println!(
            "encode|{size}|{checksum:.4}|{snapshot:.4}|{}",
            world.snapshot().len()
        );
    }
}
