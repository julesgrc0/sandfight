use crate::calendar::Theme;
use crate::gfx::{GridView, color, faded};
use crate::graphics::ParticleLevel;
use crate::look::Look;
use crate::particles::Particles;
use crate::town::Town;
use crate::town::cycle::TownPhase;
use crate::town::decor::{self, Decor, Item};
use crate::town::plan::{TOWN_HEIGHT, TOWN_WIDTH};
use crate::town::raid::Blast;
use crate::ui::rgba_texture;
use raylib::prelude::*;
use sf_assets::{Catalog, SpriteId, Team};
use sf_game::Season;
use std::cell::Cell;
use std::time::Instant;

pub const FULL_TICK_SECONDS: f32 = 1.0 / 60.0;
pub const ECONOMY_TICK_SECONDS: f32 = 1.0 / 30.0;
pub const MAX_TICKS_PER_FRAME: u32 = 4;
pub const VEIL_ALPHA: f32 = 0.6;
pub const LIVELY_VEIL_ALPHA: f32 = 0.3;
const FLASH_STEP: f32 = 0.03;
const FLASH_MAX: f32 = 0.07;
const FLASH_DECAY_PER_SECOND: f32 = 0.4;
const BENCH_SEED: u64 = 0xBE_4C;
const TOWN_SPRITES: [SpriteId; 12] = [
    SpriteId::TownVillagerWalk,
    SpriteId::TownVillagerRun,
    SpriteId::TownVillagerWork,
    SpriteId::TownVillagerCheer,
    SpriteId::TownBomber,
    SpriteId::TownBomb,
    SpriteId::TownPumpkin,
    SpriteId::TownEgg,
    SpriteId::TownBat,
    SpriteId::TownHeart,
    SpriteId::TownStar,
    SpriteId::TownFlag,
];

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

pub fn advance_town(
    town: &mut Town,
    accumulator: &mut f32,
    frame_seconds: f32,
    animated: bool,
    economy: bool,
) -> Vec<Blast> {
    town.set_economy(economy);
    if !animated {
        return Vec::new();
    }
    let tick_seconds = if economy {
        ECONOMY_TICK_SECONDS
    } else {
        FULL_TICK_SECONDS
    };
    let mut blasts = Vec::new();
    for _ in 0..ticks_due(accumulator, frame_seconds, tick_seconds) {
        blasts.extend(town.tick(tick_seconds));
    }
    blasts
}

struct TownSprites {
    textures: Vec<Vec<Vec<Texture2D>>>,
}

impl TownSprites {
    fn load(rl: &mut RaylibHandle, thread: &RaylibThread, catalog: &Catalog) -> TownSprites {
        let mut textures = Vec::new();
        for id in SpriteId::ALL {
            let mut per_team = Vec::new();
            if TOWN_SPRITES.contains(&id) {
                let sprite = catalog.sprite(id);
                let teams = if sprite.uses_team() {
                    &Team::ALL[..]
                } else {
                    &Team::ALL[..1]
                };
                for team in teams {
                    let frames = (0..sprite.frames.len())
                        .map(|frame| rgba_texture(rl, thread, &catalog.render(id, frame, *team)))
                        .collect();
                    per_team.push(frames);
                }
            }
            textures.push(per_team);
        }
        TownSprites { textures }
    }

    fn draw(&self, d: &mut impl RaylibDraw, cover: &Cover, item: &Item) {
        match *item {
            Item::Rect {
                x,
                y,
                w,
                h,
                color: tint,
            } => {
                let at = cover.cell(x, y);
                d.draw_rectangle(at.0, at.1, w * cover.scale, h * cover.scale, color(tint));
            }
            Item::Sprite {
                id,
                frame,
                team,
                x,
                y,
                mirrored,
            } => {
                let per_team = &self.textures[id as usize];
                if per_team.is_empty() {
                    return;
                }
                let frames = &per_team[team.min(per_team.len() - 1)];
                let texture = &frames[frame % frames.len()];
                let (width, height) = (texture.width as f32, texture.height as f32);
                let at = cover.cell(x, y);
                d.draw_texture_pro(
                    texture,
                    Rectangle::new(0.0, 0.0, if mirrored { -width } else { width }, height),
                    Rectangle::new(
                        at.0 as f32,
                        at.1 as f32,
                        width * cover.scale as f32,
                        height * cover.scale as f32,
                    ),
                    Vector2::zero(),
                    0.0,
                    Color::WHITE,
                );
            }
        }
    }
}

fn palette_view(
    rl: &mut RaylibHandle,
    thread: &RaylibThread,
    size: (i32, i32),
    theme: Theme,
) -> GridView {
    let mut view = GridView::new(rl, thread, size, size);
    view.set_palette(Look::resolve(None, theme).palette());
    view
}

pub struct Backdrop {
    town: Town,
    decor: Decor,
    particles: Particles,
    view: GridView,
    sprites: TownSprites,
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
        seed: u64,
        theme: Theme,
        catalog: &Catalog,
    ) -> Backdrop {
        let town = Town::new(seed, theme, false);
        let size = (TOWN_WIDTH, TOWN_HEIGHT);
        Backdrop {
            decor: Decor::new(&town, seed),
            town,
            particles: Particles::new(seed as u32 | 1),
            view: palette_view(rl, thread, size, theme),
            sprites: TownSprites::load(rl, thread, catalog),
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

    pub fn reload_sprites(
        &mut self,
        rl: &mut RaylibHandle,
        thread: &RaylibThread,
        catalog: &Catalog,
    ) {
        self.sprites = TownSprites::load(rl, thread, catalog);
    }

    fn rebuild_town(&mut self, seed: u64, theme: Theme) {
        self.town = Town::new(seed, theme, false);
        self.decor = Decor::new(&self.town, seed);
        self.particles.clear();
        self.view.set_palette(Look::resolve(None, theme).palette());
        self.view.invalidate();
        self.accumulator = 0.0;
        self.flash = 0.0;
        self.theme = theme;
    }

    pub fn configure_bench(&mut self, visible: bool) {
        self.visible = visible;
        self.timed = true;
        self.rebuild_town(BENCH_SEED, Theme::Season(Season::Ete));
    }

    pub fn reset_bench(&mut self) {
        self.visible = true;
        self.timed = false;
        self.rebuild_town(self.seed, self.theme);
    }

    pub fn timings_ms(&self) -> (f32, f32) {
        (self.update_ms, self.draw_ms.get())
    }

    pub fn phase(&self) -> TownPhase {
        self.town.phase()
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
        self.animated = animated;
        let level = if economy {
            ParticleLevel::Reduced
        } else {
            ParticleLevel::Normal
        };
        let blasts = advance_town(
            &mut self.town,
            &mut self.accumulator,
            frame_seconds,
            animated,
            economy,
        );
        if animated {
            let step = frame_seconds.clamp(0.0, 0.1);
            self.react(&blasts, level);
            self.particles.advance(step);
            self.decor.advance(step, self.town.phase(), level);
            self.flash = (self.flash - FLASH_DECAY_PER_SECOND * step).max(0.0);
        }
        self.view
            .sync(rl, thread, &mut self.town.world, frame_seconds);
        if let Some(started) = started {
            self.update_ms = started.elapsed().as_secs_f32() * 1000.0;
        }
    }

    fn react(&mut self, blasts: &[Blast], level: ParticleLevel) {
        let palette = decor::burst_palette(self.theme);
        for blast in blasts {
            self.particles
                .burst((blast.x, blast.y), blast.radius, &palette, level);
            self.flash = (self.flash + FLASH_STEP).min(FLASH_MAX);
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
        d.clear_background(color(decor::sky_for(self.theme)));
        if !self.visible {
            self.draw_ms.set(0.0);
            return;
        }
        let cover = Cover::new((TOWN_WIDTH, TOWN_HEIGHT), screen);
        let clock = if self.animated { self.town.clock } else { 0.0 };
        let phase = self.town.phase();
        for item in self.decor.behind_world() {
            self.sprites.draw(d, &cover, &item);
        }
        self.view.draw_cover(d, screen);
        let layers = [
            self.decor.on_world(&self.town, clock),
            decor::villager_items(&self.town),
            decor::raid_items(&self.town),
            self.decor.above(phase, clock),
        ];
        for item in layers.iter().flatten() {
            self.sprites.draw(d, &cover, item);
        }
        for grain in self.particles.grains() {
            let at = cover.cell(grain.x.floor() as i32, grain.y.floor() as i32);
            d.draw_rectangle(
                at.0,
                at.1,
                cover.scale,
                cover.scale,
                color(faded(grain.tint, grain.alpha())),
            );
        }
        if self.flash > 0.0 {
            d.draw_rectangle(
                0,
                0,
                screen.0,
                screen.1,
                color(faded(sf_assets::Rgba::hex(0xfffaf0), self.flash)),
            );
        }
        let veil = faded(decor::veil_base(self.theme), veil_alpha);
        d.draw_rectangle(0, 0, screen.0, screen.1, color(veil));
        if let Some(started) = started {
            self.draw_ms.set(started.elapsed().as_secs_f32() * 1000.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::town::plan::GROUND_Y;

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
        for screen in [(1280, 720), (844, 390), (390, 844), (800, 600)] {
            let cover = Cover::new((TOWN_WIDTH, TOWN_HEIGHT), screen);
            let world = cover.world_rect();
            assert_eq!(cover.cell(0, 0), (world.x as i32, world.y as i32));
            assert_eq!(
                cover.cell(TOWN_WIDTH, TOWN_HEIGHT),
                (
                    (world.x + world.width) as i32,
                    (world.y + world.height) as i32
                )
            );
            let (a, b) = (cover.cell(10, 20), cover.cell(11, 21));
            assert_eq!((b.0 - a.0, b.1 - a.1), (cover.scale, cover.scale));
            assert!(cover.origin.0 <= 0 && cover.origin.1 <= 0);
        }
        let ground = Cover::new((TOWN_WIDTH, TOWN_HEIGHT), (1280, 720)).cell(0, GROUND_Y);
        assert_eq!(ground.1, GROUND_Y * 4);
    }

    #[test]
    fn static_mode_keeps_a_calm_town() {
        let mut town = Town::new(3, Theme::Season(Season::Ete), false);
        let mut accumulator = 0.0;
        for _ in 0..(60 * 60) {
            let blasts = advance_town(&mut town, &mut accumulator, FULL_TICK_SECONDS, false, false);
            assert!(blasts.is_empty());
        }
        assert_eq!(town.phase(), TownPhase::Calm);
        assert_eq!(town.cycle.elapsed(), 0.0);
        assert!(town.raid.bombers().is_empty());
        for _ in 0..(60 * 12) {
            advance_town(&mut town, &mut accumulator, FULL_TICK_SECONDS, true, false);
        }
        assert_ne!(town.phase(), TownPhase::Calm);
    }

    #[test]
    fn economy_runs_the_town_at_half_rate() {
        let mut full = Town::new(3, Theme::Season(Season::Ete), false);
        let mut economy = Town::new(3, Theme::Season(Season::Ete), true);
        let (mut a, mut b) = (0.0, 0.0);
        for _ in 0..120 {
            advance_town(&mut full, &mut a, FULL_TICK_SECONDS, true, false);
            advance_town(&mut economy, &mut b, FULL_TICK_SECONDS, true, true);
        }
        assert!((full.clock - 2.0).abs() < 0.05);
        assert!((economy.clock - 2.0).abs() < 0.07);
        assert_eq!(economy.crowd.visible().count(), 8);
    }
}
