use std::hint::black_box;
use std::sync::OnceLock;
use std::time::Instant;

use sf_profile::{Config, Name, Track, counter, span, start, stop};

const CAPACITY: usize = 65_536;
const PROBES: u32 = 1_000_000;
const PASSES: u32 = 5;

fn clock() -> u64 {
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    ORIGIN.get_or_init(Instant::now).elapsed().as_nanos() as u64
}

fn best_ns(probe: impl Fn(u32)) -> f64 {
    (0..PASSES)
        .map(|_| {
            let began = Instant::now();
            for turn in 0..PROBES {
                probe(black_box(turn));
            }
            began.elapsed().as_nanos() as f64 / f64::from(PROBES)
        })
        .fold(f64::INFINITY, f64::min)
}

fn main() {
    start(Config {
        capacity: CAPACITY,
        clock,
        tracks: Track::ALL,
    });
    let spans = best_ns(|_| {
        let _span = span(black_box(Name::Tick));
    });
    let counters = best_ns(|turn| counter(black_box(Name::DrawCommands), turn));
    black_box(stop());
    println!("portée : {spans:.0} ns");
    println!("compteur : {counters:.0} ns");
}
