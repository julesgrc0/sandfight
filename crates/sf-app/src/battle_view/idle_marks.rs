use super::*;
use crate::idle;

const EYE_AT: (i32, i32) = (5, 2);
const EYE_WIDTH: i32 = 2;
const LID_TINT: char = 'j';
const SWEAT_AT: (i32, i32) = (-1, 1);
const SWEAT_TINT: char = 'u';
const EXHAUST_TINT: char = 'g';
const EXHAUST_ALPHA: f32 = 0.7;
const EXHAUST_BACK_CELLS: f32 = 5.0;
const EXHAUST_RISE_CELLS: f32 = 4.0;
const EXHAUST_HEIGHT: i32 = 7;
const GLINT_TINT: char = 'w';
const GLINT_LENGTH: i32 = 3;

fn cell_rect(
    d: &mut impl RaylibDraw,
    origin: (i32, i32),
    (x, y): (f32, f32),
    (width, height): (i32, i32),
    zoom: f32,
    tint: Rgba,
) {
    let side = |cells: i32| (cells as f32 * zoom).round().max(1.0) as i32;
    draw_stats::record_shape();
    d.draw_rectangle(
        origin.0 + (x * zoom).round() as i32,
        origin.1 + (y * zoom).round() as i32,
        side(width),
        side(height),
        color(tint),
    );
}

fn palette(key: char) -> Rgba {
    palette_color(key).unwrap_or(theme().text)
}

pub(super) fn draw_blink(d: &mut impl RaylibDraw, body: &Placement, width: i32) {
    let left = if body.mirrored {
        width - EYE_AT.0 - EYE_WIDTH
    } else {
        EYE_AT.0
    };
    let at = (left as f32, (EYE_AT.1 + body.frame as i32 % 2) as f32);
    cell_rect(d, body.at, at, (EYE_WIDTH, 1), body.zoom, palette(LID_TINT));
}

pub(super) fn draw_sweat(d: &mut impl RaylibDraw, body: &Placement, width: i32, fallen: f32) {
    let left = if body.mirrored {
        width - 1 - SWEAT_AT.0
    } else {
        SWEAT_AT.0
    };
    let at = (left as f32, SWEAT_AT.1 as f32 + fallen);
    cell_rect(d, body.at, at, (1, 2), body.zoom, palette(SWEAT_TINT));
}

pub(crate) fn draw_exhaust(
    d: &mut impl RaylibDraw,
    (rear, facing): ((i32, i32), Facing),
    zoom: f32,
    (seconds, animated): (f32, bool),
) {
    let away = -(facing.sign() as f32);
    for age in idle::exhaust_puffs(seconds, animated) {
        let size = 1 + (age * 2.0) as i32;
        let at = (
            away * age * EXHAUST_BACK_CELLS,
            -(EXHAUST_HEIGHT as f32) - age * EXHAUST_RISE_CELLS,
        );
        let tint = faded(palette(EXHAUST_TINT), EXHAUST_ALPHA * (1.0 - age));
        cell_rect(d, rear, at, (size, size), zoom, tint);
    }
}

pub(super) fn draw_glint(
    d: &mut impl RaylibDraw,
    origin: (i32, i32),
    (width, height): (i32, i32),
    zoom: f32,
    progress: f32,
) {
    let reach = width + GLINT_LENGTH;
    let lead = (progress * reach as f32) as i32;
    for step in 0..GLINT_LENGTH {
        let x = lead - step;
        let y = height / 3 + step;
        if (1..width - 1).contains(&x) {
            let tint = faded(palette(GLINT_TINT), 0.8);
            cell_rect(d, origin, (x as f32, y as f32), (1, 1), zoom, tint);
        }
    }
}
