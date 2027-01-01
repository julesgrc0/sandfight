use crate::gfx::{color, faded};
use crate::layout::Rect;
use crate::theme::theme;
use crate::time_view::panel_text_area;
use raylib::prelude::*;
use sf_assets::Rgba;
use sf_game::Season;
use sf_lang::tr;

pub const BANNER_SECONDS: f32 = 2.5;
const BANNER_FADE_SECONDS: f32 = 0.5;

pub fn season_tint(season: Season) -> Rgba {
    match season {
        Season::Printemps => Rgba::hex(0x4aa03a),
        Season::Ete => Rgba::hex(0xecc478),
        Season::Automne => Rgba::hex(0xe88030),
        Season::Hiver => Rgba::hex(0xaad6e2),
    }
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
    ui.draw_centered(d, tr(season.name_fr()), &inner, scale, theme().text);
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
    let width = ui.text_width(tr(season.name_fr()), scale * 2) + scale * 16;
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
        tr(season.name_fr()),
        &panel_text_area(&rect, scale),
        scale * 2,
        faded(theme().text, alpha),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banner_fades_in_and_out() {
        assert_eq!(banner_alpha(BANNER_SECONDS), 0.0);
        assert_eq!(banner_alpha(BANNER_SECONDS / 2.0), 1.0);
        assert_eq!(banner_alpha(0.0), 0.0);
    }
}
