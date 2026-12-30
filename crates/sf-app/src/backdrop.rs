use crate::ambience::{Air, Ambience};
use crate::calendar::Theme;
use crate::draw_stats::{self, Category, CountingDraw};
use crate::gfx::{GridView, color, faded};
use crate::graphics::ParticleLevel;
use crate::home::cycle::HomePhase;
use crate::home::scene::{self, Placed};
use crate::home::{Events, Home, map_size, scene_settings};
use crate::look::Look;
use crate::particles::Particles;
use crate::scenery::{
    PlaneSpot, Scenery, SceneryConfig, SceneryInput, open_sea_level, open_sea_runs,
};
use crate::scenery_view::{SceneryMapping, SceneryView};
use crate::sprite_atlas::{Sprite, SpriteAtlas};
use crate::theme::theme;
use crate::weather::{Weather, WeatherKind};
use raylib::prelude::*;
use sf_assets::look::styled;
use sf_assets::{Catalog, Rgba, SpriteId, Team};
use sf_game::{CARGO_TOP, JET_TOP, Season};
use std::cell::Cell;
use std::time::Instant;

pub const FULL_TICK_SECONDS: f32 = 1.0 / 60.0;
pub const ECONOMY_TICK_SECONDS: f32 = 1.0 / 30.0;
pub const MAX_TICKS_PER_FRAME: u32 = 4;
pub const VEIL_ALPHA: f32 = 0.6;
pub const LIVELY_VEIL_ALPHA: f32 = 0.3;
const WEATHER_DENSITY: usize = 100;
const FLASH_STEP: f32 = 0.03;
const FLASH_MAX: f32 = 0.07;
const FLASH_DECAY_PER_SECOND: f32 = 0.4;
const BENCH_SEED: u64 = 0xBE_4C;
const AMBIENCE_SEED_SALT: u32 = 0xA1B1_E4CE;
const BURST_COLORS: [u32; 7] = [
    0xc2a060, 0x82808a, 0x7a3a2a, 0xd9b46c, 0x4a4a52, 0xffd23f, 0xff8a1f,
];
const PICKUP_COLORS: [u32; 2] = [0xffd23f, 0xfffaf0];
const PICKUP_RADIUS: i32 = 3;
const SAND_COLORS: [u32; 2] = [0xd9b46c, 0xc2a060];
const PUFF_RADIUS: i32 = 2;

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

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Cover {
    pub scale: i32,
    pub origin: (i32, i32),
    pub grid: (i32, i32),
}

impl Cover {
    pub fn new(grid: (i32, i32), screen: (i32, i32)) -> Cover {
        let scale = cover_scale(grid, screen);
        let origin = (
            ((screen.0 as f32 - (grid.0 * scale) as f32) / 2.0).floor() as i32,
            ((screen.1 as f32 - (grid.1 * scale) as f32) / 2.0).floor() as i32,
        );
        Cover {
            scale,
            origin,
            grid,
        }
    }

    pub fn cell(&self, x: i32, y: i32) -> (i32, i32) {
        (
            self.origin.0 + x * self.scale,
            self.origin.1 + y * self.scale,
        )
    }

    pub fn world_rect(&self) -> Rectangle {
        Rectangle::new(
            self.origin.0 as f32,
            self.origin.1 as f32,
            (self.grid.0 * self.scale) as f32,
            (self.grid.1 * self.scale) as f32,
        )
    }
}

pub fn home_look(theme: Theme) -> Look {
    let season = (theme == Theme::Holiday(crate::calendar::Holiday::SaintValentin))
        .then_some(Season::Printemps);
    Look::resolve(season, theme)
}

pub fn advance_home(
    home: &mut Home,
    accumulator: &mut f32,
    frame_seconds: f32,
    animated: bool,
    economy: bool,
) -> Events {
    home.set_economy(economy);
    let mut events = Events::default();
    if !animated {
        return events;
    }
    let tick_seconds = if economy {
        ECONOMY_TICK_SECONDS
    } else {
        FULL_TICK_SECONDS
    };
    for _ in 0..ticks_due(accumulator, frame_seconds, tick_seconds) {
        let tick = home.tick(tick_seconds);
        events.blasts.extend(tick.blasts);
        events.pickups.extend(tick.pickups);
        events.puffs.extend(tick.puffs);
    }
    events
}

#[derive(Default)]
pub(crate) struct HomeSprites {
    sprites: Vec<Vec<Vec<Sprite>>>,
    timings: Vec<Vec<u8>>,
}

impl HomeSprites {
    pub(crate) fn load(
        &self,
        atlas: &mut SpriteAtlas,
        look: Look,
        catalog: &Catalog,
    ) -> HomeSprites {
        let mut sprites = Vec::new();
        let timings = SpriteId::ALL
            .iter()
            .map(|&id| catalog.timing(id).to_vec())
            .collect();
        for id in SpriteId::ALL {
            let mut per_team = Vec::new();
            if scene::SPRITES.contains(&id) {
                let sprite = catalog.sprite(id);
                let teams = if sprite.uses_team() {
                    &Team::ALL[..]
                } else {
                    &Team::ALL[..1]
                };
                for (index, team) in teams.iter().enumerate() {
                    let old = self
                        .sprites
                        .get(id as usize)
                        .and_then(|per_team| per_team.get(index));
                    let frames = (0..sprite.frames.len())
                        .map(|frame| {
                            let image = styled(catalog, id, frame, *team, look.sprites());
                            atlas.store(old.and_then(|frames| frames.get(frame)), &image)
                        })
                        .collect();
                    per_team.push(frames);
                }
            }
            sprites.push(per_team);
        }
        HomeSprites { sprites, timings }
    }

    fn draw(&self, d: &mut impl RaylibDraw, cover: &Cover, item: &Placed) {
        let per_team = &self.sprites[item.id as usize];
        if per_team.is_empty() {
            return;
        }
        let frames = &per_team[item.team.min(per_team.len() - 1)];
        let timing = &self.timings[item.id as usize];
        let sprite = &frames[item.shown_frame(timing, frames.len())];
        let at = cover.cell(item.x, item.y);
        let dest = Rectangle::new(
            at.0 as f32,
            at.1 as f32,
            (sprite.width() / item.id.density() * cover.scale) as f32,
            (sprite.height() / item.id.density() * cover.scale) as f32,
        );
        sprite.draw(d, dest, item.mirrored, Color::WHITE);
    }
}

pub fn scenery_mapping(cover: &Cover) -> SceneryMapping {
    SceneryMapping {
        origin_cell: (0, 0),
        size_cells: cover.grid,
        scale: cover.scale,
        offset_px: cover.origin,
    }
}

pub fn home_plane_spots(home: &Home) -> Vec<PlaneSpot> {
    let cargo_height = home.sizes.of(SpriteId::PlaneCargo).1 as f32;
    let jet_height = home.sizes.of(SpriteId::PlaneJet).1 as f32;
    let cargo = home.cargo.plane().map(|plane| PlaneSpot {
        x: plane.x,
        y: CARGO_TOP as f32 + cargo_height / 2.0,
    });
    let jets = home
        .raid
        .jets()
        .iter()
        .filter(|jet| jet.launched)
        .map(|jet| PlaneSpot {
            x: jet.x,
            y: JET_TOP as f32 + jet_height / 2.0,
        });
    cargo.into_iter().chain(jets).collect()
}

fn home_scenery(home: &Home, seed: u64, theme: Theme, level: ParticleLevel) -> Scenery {
    let config = SceneryConfig::of_map(&scene_settings(), seed);
    let mut scenery = Scenery::new(config, home_look(theme).sprites(), level);
    scenery.place_floaters(&open_sea_runs(&home.world, config.sea_level));
    scenery
}

fn palette_view(
    rl: &mut RaylibHandle,
    thread: &RaylibThread,
    size: (i32, i32),
    theme: Theme,
) -> GridView {
    let mut view = GridView::new(rl, thread, size, size);
    view.set_look(home_look(theme));
    view.set_open_sea(open_sea_level(&scene_settings()));
    view.set_cave_wall(true);
    view
}

pub struct Backdrop {
    home: Home,
    particles: Particles,
    ambience: Ambience,
    view: GridView,
    sprites: HomeSprites,
    scenery: Scenery,
    scenery_view: SceneryView,
    scenery_level: ParticleLevel,
    weather: Weather,
    decor: scene::DecorPlan,
    weather_level: ParticleLevel,
    theme: Theme,
    seed: u64,
    accumulator: f32,
    visible: bool,
    timed: bool,
    animated: bool,
    flash: f32,
    update_ms: f32,
    draw_ms: Cell<f32>,
}

impl Backdrop {
    pub fn new(
        rl: &mut RaylibHandle,
        thread: &RaylibThread,
        atlas: &mut SpriteAtlas,
        seed: u64,
        theme: Theme,
        catalog: &Catalog,
    ) -> Backdrop {
        let size = map_size();
        let home = Home::new_for(seed, theme);
        let view = palette_view(rl, thread, size, theme);
        let decor = scene::decor_plan(home_look(theme).sprites(), seed, &home);
        let scenery_level = ParticleLevel::Normal;
        let scenery = home_scenery(&home, seed, theme, scenery_level);
        let mut scenery_view = SceneryView::load(atlas, catalog.clone());
        scenery_view.set_seed(atlas, seed);
        Backdrop {
            home,
            scenery,
            scenery_view,
            scenery_level,
            weather: Weather::new(WeatherKind::of(theme), seed),
            decor,
            weather_level: ParticleLevel::Normal,
            particles: Particles::new(seed as u32 | 1),
            ambience: Ambience::new(seed as u32 ^ AMBIENCE_SEED_SALT),
            view,
            sprites: HomeSprites::default().load(atlas, home_look(theme), catalog),
            theme,
            seed,
            accumulator: 0.0,
            visible: true,
            timed: false,
            animated: false,
            flash: 0.0,
            update_ms: 0.0,
            draw_ms: Cell::new(0.0),
        }
    }

    pub fn reload_sprites(&mut self, atlas: &mut SpriteAtlas, catalog: &Catalog) {
        self.sprites = self.sprites.load(atlas, home_look(self.theme), catalog);
        self.scenery_view.reload(atlas, catalog.clone());
    }

    fn rebuild_home(&mut self, seed: u64, theme: Theme) {
        self.home = Home::new_for(seed, theme);
        self.scenery = home_scenery(&self.home, seed, theme, self.scenery_level);
        self.particles.clear();
        self.ambience.clear();
        self.view.invalidate();
        self.accumulator = 0.0;
        self.flash = 0.0;
        self.view.set_look(home_look(theme));
        self.theme = theme;
        self.weather = Weather::new(WeatherKind::of(theme), seed);
        self.decor = scene::decor_plan(home_look(theme).sprites(), seed, &self.home);
    }

    pub fn configure_bench(&mut self, visible: bool) {
        self.visible = visible;
        self.timed = true;
        self.rebuild_home(BENCH_SEED, Theme::Season(Season::Ete));
    }

    pub fn reset_bench(&mut self) {
        self.visible = true;
        self.timed = false;
        self.rebuild_home(self.seed, self.theme);
    }

    pub fn timings_ms(&self) -> (f32, f32) {
        (self.update_ms, self.draw_ms.get())
    }

    pub fn phase(&self) -> HomePhase {
        self.home.phase()
    }

    pub fn update(
        &mut self,
        rl: &mut RaylibHandle,
        thread: &RaylibThread,
        atlas: &mut SpriteAtlas,
        frame_seconds: f32,
        animated: bool,
        economy: bool,
    ) {
        if !self.visible {
            self.update_ms = 0.0;
            return;
        }
        let started = self.timed.then(Instant::now);
        self.animated = animated;
        let level = if economy {
            ParticleLevel::Reduced
        } else {
            ParticleLevel::Normal
        };
        let events = advance_home(
            &mut self.home,
            &mut self.accumulator,
            frame_seconds,
            animated,
            economy,
        );
        if animated {
            let step = frame_seconds.clamp(0.0, 0.1);
            self.react(&events, level);
            self.particles.advance(step);
            self.flash = (self.flash - FLASH_DECAY_PER_SECOND * step).max(0.0);
        }
        self.weather_level = if economy {
            ParticleLevel::None
        } else {
            ParticleLevel::Normal
        };
        if animated {
            let (width, height) = map_size();
            self.weather.advance(
                frame_seconds,
                0.0,
                (width as f32, height as f32),
                self.weather_level,
                WEATHER_DENSITY,
            );
        }
        self.advance_scenery(atlas, frame_seconds, level, &events);
        self.advance_ambience(frame_seconds, level);
        self.view
            .sync(rl, thread, &mut self.home.world, frame_seconds);
        if let Some(started) = started {
            self.update_ms = started.elapsed().as_secs_f32() * 1000.0;
        }
    }

    fn advance_ambience(&mut self, dt: f32, level: ParticleLevel) {
        self.ambience.advance(&Air {
            world: &self.home.world,
            view: self.home.world.bounds(),
            wind: 0.0,
            season: Some(home_look(self.theme).season),
            level,
            animated: self.animated,
            dt,
        });
    }

    fn advance_scenery(
        &mut self,
        atlas: &mut SpriteAtlas,
        frame_seconds: f32,
        level: ParticleLevel,
        events: &Events,
    ) {
        let look = home_look(self.theme);
        self.scenery_level = level;
        self.scenery_view
            .set_look(atlas, look.sprites(), look.water());
        let blasts: Vec<(f32, f32)> = events
            .blasts
            .iter()
            .map(|blast| (blast.x as f32, blast.y as f32))
            .collect();
        let (width, height) = map_size();
        self.scenery.advance(&SceneryInput {
            dt: frame_seconds,
            wind: 0.0,
            planes: &home_plane_spots(&self.home),
            blasts: &blasts,
            wakes: &[],
            view: (0.0, 0.0, width as f32, height as f32),
            look: look.sprites(),
            level,
            animated: self.animated,
        });
    }

    fn react(&mut self, events: &Events, level: ParticleLevel) {
        let burst: Vec<Rgba> = BURST_COLORS.iter().map(|value| Rgba::hex(*value)).collect();
        for blast in &events.blasts {
            self.particles
                .burst((blast.x, blast.y), blast.radius, &burst, level);
            self.flash = (self.flash + FLASH_STEP).min(FLASH_MAX);
        }
        let sparks: Vec<Rgba> = PICKUP_COLORS
            .iter()
            .map(|value| Rgba::hex(*value))
            .collect();
        let sand: Vec<Rgba> = SAND_COLORS.iter().map(|value| Rgba::hex(*value)).collect();
        for puff in &events.puffs {
            self.particles.burst(*puff, PUFF_RADIUS, &sand, level);
        }
        for pickup in &events.pickups {
            self.particles.burst(*pickup, PICKUP_RADIUS, &sparks, level);
        }
    }

    pub fn draw(&self, d: &mut impl RaylibDraw, screen: (i32, i32)) {
        self.render(d, screen, VEIL_ALPHA);
    }

    pub fn draw_lively(&self, d: &mut impl RaylibDraw, screen: (i32, i32)) {
        self.render(d, screen, LIVELY_VEIL_ALPHA);
    }

    fn render(&self, d: &mut impl RaylibDraw, screen: (i32, i32), veil_alpha: f32) {
        let started = self.timed.then(Instant::now);
        d.clear_background(color(home_look(self.theme).sky()));
        if !self.visible {
            self.draw_ms.set(0.0);
            return;
        }
        draw_stats::begin_frame();
        draw_stats::section(Category::Scenery);
        let mut counted = CountingDraw::new(d);
        let cover = Cover::new(map_size(), screen);
        let seconds = if self.animated { self.home.clock } else { 0.0 };
        self.scenery_view.draw(
            &mut counted,
            &self.scenery,
            &scenery_mapping(&cover),
            seconds,
        );
        draw_stats::section(Category::Particles);
        self.weather
            .draw(&mut counted, &|x, y| cover.cell(x, y), cover.scale);
        draw_stats::section(Category::Scenery);
        if let Some(sun) = scene::sun_item(
            home_look(self.theme).sprites(),
            &self.home.sizes,
            (
                -cover.origin.0 / cover.scale,
                -cover.origin.1 / cover.scale,
                screen.0 / cover.scale,
                screen.1 / cover.scale,
            ),
        ) {
            self.sprites.draw(&mut counted, &cover, &sun);
        }
        self.view.draw_cover(&mut counted, screen);
        for item in scene::decor_items(&self.home, &self.decor) {
            self.sprites.draw(&mut counted, &cover, &item);
        }
        for item in scene::placements(&self.home, self.animated) {
            self.sprites.draw(&mut counted, &cover, &item);
        }
        draw_stats::section(Category::Particles);
        for grain in self.ambience.grains().iter().chain(self.particles.grains()) {
            let at = cover.cell(grain.x.floor() as i32, grain.y.floor() as i32);
            let side = cover.scale * i32::from(grain.size);
            counted.draw_rectangle(
                at.0,
                at.1,
                side,
                side,
                color(faded(grain.tint, grain.alpha())),
            );
        }
        draw_stats::section(Category::Effects);
        if self.flash > 0.0 {
            counted.draw_rectangle(
                0,
                0,
                screen.0,
                screen.1,
                color(faded(Rgba::hex(0xfffaf0), self.flash)),
            );
        }
        draw_stats::section(Category::Hud);
        let veil = faded(theme().background, veil_alpha);
        counted.draw_rectangle(0, 0, screen.0, screen.1, color(veil));
        if let Some(started) = started {
            self.draw_ms.set(started.elapsed().as_secs_f32() * 1000.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::Holiday;
    use crate::home::people::{ECONOMY_COUNT, FULL_COUNT};

    #[test]
    fn scenery_mapping_follows_the_cover() {
        for screen in [(1280, 720), (844, 390), (390, 844)] {
            let cover = Cover::new(map_size(), screen);
            let mapping = scenery_mapping(&cover);
            for (x, y) in [(0, 0), (17, 42), (100, 90)] {
                let at = cover.cell(x, y);
                assert_eq!(mapping.column_px(x as f32, 1.0), at.0);
                assert_eq!(mapping.row_px(y), at.1);
            }
        }
    }

    #[test]
    fn plane_spots_follow_the_cargo_plane_and_the_jets() {
        let mut home = Home::new(3, false);
        let expected = |home: &Home| {
            usize::from(home.cargo.plane().is_some())
                + home.raid.jets().iter().filter(|jet| jet.launched).count()
        };
        for _ in 0..4000 {
            home.tick(FULL_TICK_SECONDS);
            let spots = home_plane_spots(&home);
            assert_eq!(spots.len(), expected(&home));
            for spot in spots {
                assert!(spot.y >= JET_TOP as f32);
                assert!(spot.y <= (CARGO_TOP + sf_game::CARGO_HEIGHT) as f32);
            }
        }
    }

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
    fn sprites_align_with_world_cells() {
        let (width, height) = map_size();
        for screen in [(1280, 720), (844, 390), (390, 844), (800, 600)] {
            let cover = Cover::new((width, height), screen);
            let world = cover.world_rect();
            assert_eq!(cover.cell(0, 0), (world.x as i32, world.y as i32));
            assert_eq!(
                cover.cell(width, height),
                (
                    (world.x + world.width) as i32,
                    (world.y + world.height) as i32
                )
            );
            let (a, b) = (cover.cell(10, 20), cover.cell(11, 21));
            assert_eq!((b.0 - a.0, b.1 - a.1), (cover.scale, cover.scale));
            assert!(cover.origin.0 <= 0 && cover.origin.1 <= 0);
        }
        let cover = Cover::new((width, height), (1280, 720));
        assert_eq!(cover.cell(0, 90).1, cover.origin.1 + 90 * cover.scale);
    }

    #[test]
    fn static_mode_keeps_a_calm_map() {
        let mut home = Home::new(3, false);
        let before = home.world.checksum();
        let mut accumulator = 0.0;
        for _ in 0..(60 * 60) {
            let events = advance_home(&mut home, &mut accumulator, FULL_TICK_SECONDS, false, false);
            assert!(events.blasts.is_empty() && events.pickups.is_empty());
        }
        assert_eq!(home.phase(), HomePhase::Calm);
        assert_eq!(home.cycle.elapsed(), 0.0);
        assert!(home.raid.jets().is_empty());
        assert_eq!(home.world.checksum(), before);
        for _ in 0..(60 * 14) {
            advance_home(&mut home, &mut accumulator, FULL_TICK_SECONDS, true, false);
        }
        assert_ne!(home.phase(), HomePhase::Calm);
    }

    #[test]
    fn economy_runs_the_scene_at_half_rate() {
        let mut full = Home::new(3, false);
        let mut economy = Home::new(3, true);
        let (mut a, mut b) = (0.0, 0.0);
        for _ in 0..120 {
            advance_home(&mut full, &mut a, FULL_TICK_SECONDS, true, false);
            advance_home(&mut economy, &mut b, FULL_TICK_SECONDS, true, true);
        }
        assert!((full.clock - 2.0).abs() < 0.05);
        assert!((economy.clock - 2.0).abs() < 0.07);
        assert_eq!(full.crowd.visible().count(), FULL_COUNT);
        assert_eq!(economy.crowd.visible().count(), ECONOMY_COUNT);
    }

    #[test]
    fn home_look_follows_the_theme() {
        let christmas = home_look(Theme::Holiday(Holiday::Noel));
        assert_eq!(christmas.holiday, Some(Holiday::Noel));
        assert_eq!(
            christmas,
            Look::resolve(None, Theme::Holiday(Holiday::Noel))
        );
        let summer = home_look(Theme::Season(Season::Ete));
        assert_eq!((summer.season, summer.holiday), (Season::Ete, None));
        assert_eq!(
            summer.sky(),
            Look::resolve(None, Theme::Season(Season::Ete)).sky()
        );
        assert_ne!(summer.sky(), christmas.sky());
    }
}
