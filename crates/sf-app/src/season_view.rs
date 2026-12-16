use crate::gfx::{color, faded, mixed};
use crate::graphics::ParticleLevel;
use crate::layout::Rect;
use crate::particles::XorShift;
use crate::theme::theme;
use raylib::prelude::*;
use sf_assets::Rgba;
use sf_game::Season;

pub const BANNER_SECONDS: f32 = 2.5;
const BANNER_FADE_SECONDS: f32 = 0.5;
const SKY_TINT_AMOUNT: f32 = 0.16;
const SPAWN_PER_FRAME: usize = 3;
const FALL_SPEED: f32 = 34.0;
const SWAY_SPEED: f32 = 2.2;
const SWAY_WIDTH: f32 = 14.0;

pub fn season_tint(season: Season) -> Rgba {
    match season {
        Season::Printemps => Rgba::hex(0x4aa03a),
        Season::Ete => Rgba::hex(0xecc478),
        Season::Automne => Rgba::hex(0xe88030),
        Season::Hiver => Rgba::hex(0xaad6e2),
    }
}

pub fn sky_color(season: Option<Season>) -> Rgba {
    let background = theme().background;
    season.map_or(background, |season| {
        mixed(background, season_tint(season), SKY_TINT_AMOUNT)
    })
}

pub fn banner_alpha(left: f32) -> f32 {
    let fade_in = (BANNER_SECONDS - left) / BANNER_FADE_SECONDS;
    let fade_out = left / BANNER_FADE_SECONDS;
    fade_in.min(fade_out).clamp(0.0, 1.0)
}

pub fn draw_indicator(
    d: &mut impl RaylibDraw,
    ui: &crate::ui::UiResources,
    rect: &Rect,
    season: Season,
    scale: i32,
) {
    d.draw_rectangle(rect.x, rect.y, rect.w, rect.h, color(theme().button));
    let swatch = scale * 3;
    d.draw_rectangle(rect.x, rect.y, swatch, rect.h, color(season_tint(season)));
    let inner = Rect {
        x: rect.x + swatch,
        w: rect.w - swatch,
        ..*rect
    };
    ui.draw_centered(d, season.name_fr(), &inner, scale, theme().text);
}

pub fn draw_banner(
    d: &mut impl RaylibDraw,
    ui: &crate::ui::UiResources,
    screen: (i32, i32),
    top: i32,
    season: Season,
    left: f32,
    scale: i32,
) {
    let alpha = banner_alpha(left);
    let width = ui.text_width(season.name_fr(), scale * 2) + scale * 16;
    let height = ui.text_size(scale * 2) + scale * 8;
    let rect = Rect {
        x: (screen.0 - width) / 2,
        y: top + scale * 8,
        w: width,
        h: height,
    };
    d.draw_rectangle(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        color(faded(theme().panel, alpha)),
    );
    d.draw_rectangle(
        rect.x,
        rect.y + rect.h - scale * 2,
        rect.w,
        scale * 2,
        color(faded(season_tint(season), alpha)),
    );
    ui.draw_centered(
        d,
        season.name_fr(),
        &rect,
        scale * 2,
        faded(theme().text, alpha),
    );
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flake {
    pub x: f32,
    pub y: f32,
    pub speed: f32,
    pub phase: f32,
    pub side: i32,
    pub tint: Rgba,
}

#[derive(Clone, Debug)]
pub struct SeasonFall {
    flakes: Vec<Flake>,
    rng: XorShift,
}

impl Default for SeasonFall {
    fn default() -> SeasonFall {
        SeasonFall::new(0x51ed_270b)
    }
}

pub fn target_count(season: Option<Season>, level: ParticleLevel) -> usize {
    let base = match level {
        ParticleLevel::None => 0,
        ParticleLevel::Reduced => 60,
        ParticleLevel::Normal => 110,
        ParticleLevel::Many => 200,
    };
    match season {
        Some(Season::Hiver) => base,
        Some(Season::Automne) => base / 2,
        Some(Season::Printemps) => base / 4,
        Some(Season::Ete) | None => 0,
    }
}

fn palette(season: Season) -> &'static [u32] {
    match season {
        Season::Hiver => &[0xffffff, 0xe6eef8, 0xd2e4f2],
        Season::Automne => &[0xe88030, 0xc85a20, 0xd8a040],
        Season::Printemps => &[0xf4b6c8, 0xffd8e4],
        Season::Ete => &[],
    }
}

impl SeasonFall {
    pub fn new(seed: u32) -> SeasonFall {
        SeasonFall {
            flakes: Vec::new(),
            rng: XorShift::new(seed),
        }
    }

    pub fn flakes(&self) -> &[Flake] {
        &self.flakes
    }

    pub fn clear(&mut self) {
        self.flakes.clear();
    }

    pub fn advance(
        &mut self,
        dt: f32,
        screen: (i32, i32),
        season: Option<Season>,
        level: ParticleLevel,
    ) {
        let (width, height) = (screen.0 as f32, screen.1 as f32);
        for flake in &mut self.flakes {
            flake.phase += dt * SWAY_SPEED;
            flake.y += flake.speed * dt;
        }
        self.flakes.retain(|flake| flake.y < height);
        let target = target_count(season, level);
        if self.flakes.len() > target {
            self.flakes.truncate(target);
        }
        let Some(season) = season else {
            return;
        };
        for _ in 0..SPAWN_PER_FRAME {
            if self.flakes.len() >= target {
                break;
            }
            let colors = palette(season);
            let pick = self.rng.next_u32() as usize % colors.len();
            self.flakes.push(Flake {
                x: self.rng.between(0.0, width),
                y: -2.0,
                speed: self.rng.between(FALL_SPEED * 0.6, FALL_SPEED * 1.4),
                phase: self.rng.between(0.0, std::f32::consts::TAU),
                side: 2 + (self.rng.next_u32() & 1) as i32,
                tint: Rgba::hex(colors[pick]),
            });
        }
    }

    pub fn draw(&self, d: &mut impl RaylibDraw, scale: i32) {
        for flake in &self.flakes {
            let x = flake.x + flake.phase.sin() * SWAY_WIDTH * scale as f32;
            let side = flake.side * scale;
            d.draw_rectangle(x as i32, flake.y as i32, side, side, color(flake.tint));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: (i32, i32) = (640, 360);

    fn run(season: Option<Season>, level: ParticleLevel, seconds: f32) -> SeasonFall {
        let mut fall = SeasonFall::default();
        for _ in 0..(seconds * 60.0) as usize {
            fall.advance(1.0 / 60.0, SCREEN, season, level);
        }
        fall
    }

    #[test]
    fn winter_fills_up_to_the_level_target() {
        let fall = run(Some(Season::Hiver), ParticleLevel::Normal, 30.0);
        assert!(fall.flakes().len() > 40);
        assert!(fall.flakes().len() <= target_count(Some(Season::Hiver), ParticleLevel::Normal));
    }

    #[test]
    fn nothing_falls_in_summer_or_without_seasons_or_without_particles() {
        assert!(
            run(Some(Season::Ete), ParticleLevel::Many, 10.0)
                .flakes()
                .is_empty()
        );
        assert!(run(None, ParticleLevel::Many, 10.0).flakes().is_empty());
        assert!(
            run(Some(Season::Hiver), ParticleLevel::None, 10.0)
                .flakes()
                .is_empty()
        );
    }

    #[test]
    fn flakes_leave_when_the_season_ends() {
        let mut fall = run(Some(Season::Hiver), ParticleLevel::Normal, 10.0);
        for _ in 0..600 {
            fall.advance(1.0 / 60.0, SCREEN, Some(Season::Ete), ParticleLevel::Normal);
        }
        assert!(fall.flakes().is_empty());
    }

    #[test]
    fn autumn_uses_fewer_and_warmer_flakes_than_winter() {
        let winter = target_count(Some(Season::Hiver), ParticleLevel::Normal);
        let autumn = target_count(Some(Season::Automne), ParticleLevel::Normal);
        assert!(autumn < winter);
        let fall = run(Some(Season::Automne), ParticleLevel::Normal, 20.0);
        assert!(
            fall.flakes()
                .iter()
                .all(|flake| flake.tint.r > flake.tint.b)
        );
    }

    #[test]
    fn sky_tint_only_applies_with_a_season() {
        assert_eq!(sky_color(None), theme().background);
        for season in Season::ALL {
            assert_ne!(sky_color(Some(season)), theme().background);
        }
    }

    #[test]
    fn banner_fades_in_and_out() {
        assert_eq!(banner_alpha(BANNER_SECONDS), 0.0);
        assert_eq!(banner_alpha(BANNER_SECONDS / 2.0), 1.0);
        assert_eq!(banner_alpha(0.0), 0.0);
    }
}
