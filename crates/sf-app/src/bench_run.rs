use crate::app::App;
use crate::bench::{
    BENCH_SEED, BenchReport, BenchResult, CHECKSUM_TICK, MenuResult, REPORT_FILE, checksums_equal,
};
use crate::bench_checks::animation_checks;
use crate::graphics::{
    FpsLimit, GraphicsOption, GraphicsSettings, PRESETS, ParticleLevel, Preset, TerrainRate,
};
use std::time::{Duration, Instant};

const WINDOW: (i32, i32) = (1280, 720);
const GIVE_UP_FACTOR: f32 = 4.0;
const GIVE_UP_MARGIN_SECONDS: f32 = 30.0;

#[derive(Clone, Copy)]
enum Mode {
    Free,
    Capped,
    Synced,
}

const MODES: [Mode; 3] = [Mode::Free, Mode::Capped, Mode::Synced];

impl Mode {
    fn label(self) -> &'static str {
        match self {
            Mode::Free => "libre",
            Mode::Capped => "limite",
            Mode::Synced => "vsync",
        }
    }

    fn graphics(self, preset: Preset) -> GraphicsSettings {
        let mut graphics = GraphicsSettings::for_preset(preset, false);
        graphics.vsync = matches!(self, Mode::Synced);
        if matches!(self, Mode::Free) {
            graphics.fps_limit = FpsLimit::Unlimited;
        }
        graphics
    }
}

struct Variation {
    name: &'static str,
    apply: fn(&mut GraphicsSettings),
    scenery: bool,
}

const fn variation(name: &'static str, apply: fn(&mut GraphicsSettings)) -> Variation {
    Variation {
        name,
        apply,
        scenery: true,
    }
}

const VARIATIONS: [Variation; 8] = [
    variation("Equilibre", |_| {}),
    Variation {
        name: "-décor",
        apply: |_| {},
        scenery: false,
    },
    variation("+interpolation", |graphics| {
        graphics.step(GraphicsOption::Interpolation, 1, false);
    }),
    variation("+lumiere", |graphics| {
        graphics.step(GraphicsOption::ExplosionLight, 1, false);
    }),
    variation("+particules max", |graphics| {
        graphics.particles = ParticleLevel::Many;
    }),
    variation("-animations", |graphics| graphics.animations = false),
    variation("-particules", |graphics| {
        graphics.particles = ParticleLevel::None;
    }),
    variation("terrain 30 Hz", |graphics| {
        graphics.terrain_rate = TerrainRate::ThirtyHz;
    }),
];

fn measure(
    app: &mut App,
    name: &str,
    mode: &str,
    graphics: GraphicsSettings,
    scenery: bool,
    seconds: f32,
) -> BenchResult {
    app.start_bench_match(graphics, BENCH_SEED, scenery);
    let started = Instant::now();
    let give_up = Duration::from_secs_f32(seconds * GIVE_UP_FACTOR + GIVE_UP_MARGIN_SECONDS);
    let mut completed = true;
    while app.bench_elapsed() < seconds {
        if app.rl.window_should_close() || started.elapsed() > give_up {
            completed = false;
            break;
        }
        app.frame();
    }
    let probe = app.finish_bench_match();
    probe
        .map(|probe| probe.finish(name, mode, completed))
        .unwrap_or_else(|| crate::bench::BenchProbe::new(0.0).finish(name, mode, false))
}

fn measure_menu(app: &mut App, preset: Preset, backdrop: bool, seconds: f32) -> MenuResult {
    app.start_bench_menu(Mode::Free.graphics(preset), backdrop);
    let started = Instant::now();
    let give_up = Duration::from_secs_f32(seconds * GIVE_UP_FACTOR + GIVE_UP_MARGIN_SECONDS);
    let mut completed = true;
    while app.bench_menu_elapsed() < seconds {
        if app.rl.window_should_close() || started.elapsed() > give_up {
            completed = false;
            break;
        }
        app.frame();
    }
    app.finish_bench_menu()
        .map(|probe| probe.finish(preset.label(), backdrop, completed))
        .unwrap_or_else(|| {
            crate::bench::MenuProbe::new(0.0).finish(preset.label(), backdrop, false)
        })
}

const MENU_PRESETS: [Preset; 2] = [Preset::Economy, Preset::Balanced];

pub fn run(seconds: f32) {
    let mut app = App::new();
    let mut results = Vec::new();
    for mode in MODES {
        for preset in PRESETS {
            let result = measure(
                &mut app,
                preset.label(),
                mode.label(),
                mode.graphics(preset),
                true,
                seconds,
            );
            println!("{}", result.line());
            results.push(result);
        }
    }
    for variation in VARIATIONS {
        let mut graphics = Mode::Free.graphics(Preset::Balanced);
        (variation.apply)(&mut graphics);
        let result = measure(
            &mut app,
            variation.name,
            "variante",
            graphics,
            variation.scenery,
            seconds,
        );
        println!("{}", result.line());
        results.push(result);
    }
    let mut menu = Vec::new();
    for preset in MENU_PRESETS {
        for backdrop in [true, false] {
            let result = measure_menu(&mut app, preset, backdrop, seconds);
            println!("{}", result.line());
            menu.push(result);
        }
    }
    let animation_checks = animation_checks();
    for check in &animation_checks {
        println!(
            "animation {} : {:.3} s a 30 images/s, {:.3} s a 144 images/s, {}",
            check.name,
            check.seconds_at_30,
            check.seconds_at_144,
            if check.within_tolerance {
                "ok"
            } else {
                "ECART"
            }
        );
    }
    let equal = checksums_equal(&results);
    println!(
        "sommes de controle du monde au tick {CHECKSUM_TICK} : {}",
        if equal { "identiques" } else { "DIFFERENTES" }
    );
    let report = BenchReport {
        seconds,
        map: "Immense",
        seed: BENCH_SEED,
        window: WINDOW,
        checksum_tick: CHECKSUM_TICK,
        checksums_equal: equal,
        results,
        menu,
        animation_checks,
    };
    match std::fs::write(REPORT_FILE, report.json()) {
        Ok(()) => println!("rapport ecrit dans {REPORT_FILE}"),
        Err(error) => eprintln!("ecriture de {REPORT_FILE} impossible : {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variations_include_one_without_scenery() {
        let without: Vec<&str> = VARIATIONS
            .iter()
            .filter(|variation| !variation.scenery)
            .map(|variation| variation.name)
            .collect();
        assert_eq!(without, ["-décor"]);
    }
}
