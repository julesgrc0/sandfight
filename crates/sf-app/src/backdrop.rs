use crate::gfx::{GridView, color, faded};
use crate::theme::theme;
use raylib::prelude::*;
use sf_core::Rng;
use sf_game::{GameSettings, MapSize, TerrainMode, mapgen};
use sf_sim::{Material, World};
use std::cell::Cell;
use std::time::Instant;

pub const FULL_TICK_SECONDS: f32 = 1.0 / 60.0;
pub const ECONOMY_TICK_SECONDS: f32 = 1.0 / 30.0;
pub const MAX_TICKS_PER_FRAME: u32 = 4;
pub const GRAINS_PER_TICK: u32 = 2;
pub const GRAIN_CAP: u32 = 4000;
pub const VEIL_ALPHA: f32 = 0.6;
const PLAYERS: usize = 2;

pub fn ticks_due(accumulator: &mut f32, frame_seconds: f32, tick_seconds: f32) -> u32 {
    *accumulator += frame_seconds.clamp(0.0, 0.25);
    let ticks = ((*accumulator + 1e-4) / tick_seconds).floor() as u32;
    if ticks > MAX_TICKS_PER_FRAME {
        *accumulator = 0.0;
        return MAX_TICKS_PER_FRAME;
    }
    *accumulator = (*accumulator - ticks as f32 * tick_seconds).max(0.0);
    ticks
}

pub fn cover_scale(grid: (i32, i32), screen: (i32, i32)) -> i32 {
    let across = (screen.0 + grid.0 - 1) / grid.0.max(1);
    let down = (screen.1 + grid.1 - 1) / grid.1.max(1);
    across.max(down).max(1)
}

pub fn launch_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos() as u64)
        .unwrap_or(0x5eed)
}

pub struct Rain {
    rng: Rng,
    placed: u32,
}

impl Rain {
    pub fn new(seed: u64) -> Rain {
        Rain {
            rng: Rng::new(seed),
            placed: 0,
        }
    }

    pub fn placed(&self) -> u32 {
        self.placed
    }

    pub fn fall(&mut self, world: &mut World) {
        for _ in 0..GRAINS_PER_TICK {
            if self.placed >= GRAIN_CAP {
                return;
            }
            let x = self.rng.range_i32(0, world.width() - 1);
            if world.material(x, 0) == Material::Empty {
                world.place(x, 0, Material::Sand);
                self.placed += 1;
            }
        }
    }
}

pub struct Backdrop {
    world: World,
    rain: Rain,
    view: GridView,
    accumulator: f32,
    visible: bool,
    timed: bool,
    update_ms: f32,
    draw_ms: Cell<f32>,
}

impl Backdrop {
    pub fn new(rl: &mut RaylibHandle, thread: &RaylibThread, seed: u64) -> Backdrop {
        let settings = GameSettings {
            map_size: MapSize::Small,
            terrain: TerrainMode::Generated,
            ..GameSettings::default()
        };
        let world = mapgen::generate(&settings, PLAYERS, seed);
        let size = (world.width(), world.height());
        Backdrop {
            world,
            rain: Rain::new(seed ^ 0x9E37_79B9),
            view: GridView::new(rl, thread, size, size),
            accumulator: 0.0,
            visible: true,
            timed: false,
            update_ms: 0.0,
            draw_ms: Cell::new(0.0),
        }
    }

    pub fn configure_bench(&mut self, visible: bool) {
        self.visible = visible;
        self.timed = true;
    }

    pub fn reset_bench(&mut self) {
        self.visible = true;
        self.timed = false;
    }

    pub fn timings_ms(&self) -> (f32, f32) {
        (self.update_ms, self.draw_ms.get())
    }

    pub fn update(
        &mut self,
        rl: &mut RaylibHandle,
        thread: &RaylibThread,
        frame_seconds: f32,
        animated: bool,
        economy: bool,
    ) {
        if !self.visible {
            self.update_ms = 0.0;
            return;
        }
        let started = self.timed.then(Instant::now);
        if animated {
            let tick_seconds = if economy {
                ECONOMY_TICK_SECONDS
            } else {
                FULL_TICK_SECONDS
            };
            for _ in 0..ticks_due(&mut self.accumulator, frame_seconds, tick_seconds) {
                self.rain.fall(&mut self.world);
                self.world.step();
            }
        }
        self.view.sync(rl, thread, &mut self.world, frame_seconds);
        if let Some(started) = started {
            self.update_ms = started.elapsed().as_secs_f32() * 1000.0;
        }
    }

    pub fn draw(&self, d: &mut impl RaylibDraw, screen: (i32, i32)) {
        let started = self.timed.then(Instant::now);
        d.clear_background(color(theme().background));
        if !self.visible {
            self.draw_ms.set(0.0);
            return;
        }
        self.view.draw_cover(d, screen);
        let veil = faded(theme().background, VEIL_ALPHA);
        d.draw_rectangle(0, 0, screen.0, screen.1, color(veil));
        if let Some(started) = started {
            self.draw_ms.set(started.elapsed().as_secs_f32() * 1000.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sixty_hz_runs_one_tick_per_frame() {
        let mut accumulator = 0.0;
        let total: u32 = (0..60)
            .map(|_| ticks_due(&mut accumulator, FULL_TICK_SECONDS, FULL_TICK_SECONDS))
            .sum();
        assert_eq!(total, 60);
    }

    #[test]
    fn economy_halves_the_tick_rate() {
        let mut accumulator = 0.0;
        let total: u32 = (0..60)
            .map(|_| ticks_due(&mut accumulator, FULL_TICK_SECONDS, ECONOMY_TICK_SECONDS))
            .sum();
        assert_eq!(total, 30);
    }

    #[test]
    fn long_frames_are_capped() {
        let mut accumulator = 0.0;
        assert_eq!(
            ticks_due(&mut accumulator, 1.0, FULL_TICK_SECONDS),
            MAX_TICKS_PER_FRAME
        );
        assert_eq!(ticks_due(&mut accumulator, 0.0, FULL_TICK_SECONDS), 0);
    }

    #[test]
    fn cover_scale_fills_the_screen_without_gaps() {
        assert_eq!(cover_scale((320, 180), (1280, 720)), 4);
        assert_eq!(cover_scale((320, 180), (800, 600)), 4);
        assert_eq!(cover_scale((320, 180), (640, 360)), 2);
        assert_eq!(cover_scale((320, 180), (844, 390)), 3);
        assert_eq!(cover_scale((320, 180), (100, 100)), 1);
        for screen in [(640, 360), (800, 600), (1920, 1080), (390, 844)] {
            let scale = cover_scale((320, 180), screen);
            assert!(320 * scale >= screen.0 && 180 * scale >= screen.1);
        }
    }

    #[test]
    fn rain_adds_grains_from_the_top_up_to_the_cap() {
        let mut world = World::new(64, 32, 1);
        let mut rain = Rain::new(7);
        rain.fall(&mut world);
        assert_eq!(rain.placed(), GRAINS_PER_TICK.min(2));
        assert_eq!(world.count(Material::Sand), rain.placed() as usize);
        for _ in 0..(GRAIN_CAP * 2) {
            rain.fall(&mut world);
            world.step();
        }
        assert!(rain.placed() <= GRAIN_CAP);
        let before = rain.placed();
        rain.fall(&mut world);
        assert_eq!(rain.placed(), before);
    }

    #[test]
    fn rain_is_deterministic_per_seed() {
        let run = |seed| {
            let mut world = World::new(64, 32, 1);
            let mut rain = Rain::new(seed);
            for _ in 0..50 {
                rain.fall(&mut world);
                world.step();
            }
            world.checksum()
        };
        assert_eq!(run(3), run(3));
        assert_ne!(run(3), run(4));
    }

    #[test]
    fn generated_world_matches_the_quarter_resolution_size() {
        let settings = GameSettings {
            map_size: MapSize::Small,
            terrain: TerrainMode::Generated,
            ..GameSettings::default()
        };
        let world = mapgen::generate(&settings, PLAYERS, 11);
        assert_eq!((world.width(), world.height()), (320, 180));
    }
}
