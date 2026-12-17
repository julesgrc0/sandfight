use sf_app::graphics::ParticleLevel;
use sf_app::weather::{WEATHER_MAX, Weather, WeatherKind};
use std::time::Instant;

const ITERATIONS: u32 = 10_000;
const AREA: (f32, f32) = (480.0, 270.0);

fn main() {
    for kind in [
        WeatherKind::Snow,
        WeatherKind::Leaves,
        WeatherKind::Hearts,
        WeatherKind::Fireflies,
    ] {
        let mut weather = Weather::new(kind, 42);
        weather.advance(0.0, 0.0, AREA, ParticleLevel::Many, 100);
        let started = Instant::now();
        for _ in 0..ITERATIONS {
            weather.advance(1.0 / 60.0, 1.0, AREA, ParticleLevel::Many, 100);
        }
        let update = started.elapsed().as_secs_f64() * 1e6 / f64::from(ITERATIONS);
        let started = Instant::now();
        let mut checksum = 0i64;
        for _ in 0..ITERATIONS {
            checksum += weather
                .dots()
                .map(|dot| i64::from(dot.x) + i64::from(dot.y))
                .sum::<i64>();
        }
        let dots = started.elapsed().as_secs_f64() * 1e6 / f64::from(ITERATIONS);
        let quads: usize = weather
            .dots()
            .map(|dot| if dot.heart { 6 } else { 1 })
            .sum();
        println!(
            "{kind:?}: particles={} cap={WEATHER_MAX} update={update:.2}us dots={dots:.2}us quads={quads} checksum={checksum}",
            weather.len()
        );
    }
}
