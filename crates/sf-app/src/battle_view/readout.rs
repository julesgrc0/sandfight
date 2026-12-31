use super::*;
use crate::aim_readout::{
    RING_HALF_CELLS, Readout, ReadoutView, Sight as Reticle, angle_text, percent_text,
    readout_places, readout_scale, ring_centre, ring_sky,
};
use crate::fine_aim::{RULER_BARS, ruler};
use sf_lang::tr;

const FINE_NOTE: &str = "Visée fine : 4 fois plus lente";

const DEGREE_PIXELS: i32 = 3;

impl BattleView {
    pub(super) fn draw_readout(
        &self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        frame: &WorldFrame,
        placed: &mut Vec<ViewRect>,
        to_screen: &dyn Fn((i32, i32)) -> (i32, i32),
    ) {
        let fine = frame.fine;
        let mut readout = frame.readout.unwrap_or_default();
        readout.sight = readout.sight.or(fine.map(|marks| marks.sight));
        if readout == Readout::default() {
            return;
        }
        let game = frame.game;
        let Some(unit) = game
            .active_unit()
            .and_then(|id| game.units().get(usize::from(id)))
        else {
            return;
        };
        let body = game
            .vehicle_of(unit.id)
            .map_or_else(|| unit.rect(), Vehicle::rect);
        let from = to_screen((body.min_x, body.min_y));
        let to = to_screen((body.max_x + 1, body.max_y + 1));
        let shown = frame
            .sight
            .as_ref()
            .map_or(frame.scale, |sight| sight.scale);
        let scale = readout_scale(shown);
        let angle = readout.sight.map(|sight| angle_text(sight.degrees));
        let power = readout.charge.map(|charge| percent_text(charge.power));
        let height = ui.text_size(scale);
        let width =
            |text: &Option<String>| text.as_deref().map_or(0, |text| ui.text_width(text, scale));
        let number = width(&angle);
        let sizes = (
            (number + (DEGREE_PIXELS + 1) * scale, height),
            (width(&power), height),
        );
        let view = ReadoutView {
            screen: frame.viewport,
            zoom: frame.camera.zoom,
            scale,
            body: ViewRect {
                x: from.0,
                y: from.1,
                w: to.0 - from.0,
                h: to.1 - from.1,
            },
            to_screen,
        };
        let bars = fine
            .filter(|marks| marks.ruler)
            .map(|marks| fine_ruler(&marks.sight, &view));
        if let Some(bars) = &bars {
            placed.push(bounds(bars));
        }
        let places = readout_places(&readout, sizes, &view, placed.clone());
        if let Some(bars) = &bars {
            draw_ruler(d, bars, scale);
        }
        let style = || OutlineStyle {
            scale,
            gap: scale,
            tint: theme().text,
            outline: theme().background,
        };
        if let (Some(text), Some(at)) = (power, places.power) {
            draw_outlined(d, ui, &text, (at.x, at.y), style());
            placed.push(outlined(at, scale));
        }
        if let (Some(text), Some(at)) = (angle, places.angle) {
            draw_outlined(d, ui, &text, (at.x, at.y), style());
            draw_degree_mark(d, (at.x + number + scale, at.y), scale);
            placed.push(outlined(at, scale));
        }
        if let Some(marks) = fine.filter(|marks| marks.note) {
            let scale = world_text_scale(shown);
            let text = tr(FINE_NOTE);
            let (w, h) = (ui.text_width(text, scale), ui.text_size(scale));
            let (x, y) = ring_centre(&marks.sight, &view);
            let lift = ((RING_HALF_CELLS * view.zoom) as i32) + 2 * h;
            let wanted = ViewRect {
                x: x as i32 - w / 2,
                y: y as i32 - lift,
                w,
                h,
            };
            let ring = [ring_sky(&marks.sight, &view)];
            let at = place_near(placed, &ring, wanted, scale, &view.screen);
            let style = OutlineStyle {
                scale,
                gap: scale,
                tint: theme().text,
                outline: theme().background,
            };
            draw_outlined(d, ui, text, (at.x, at.y), style);
        }
    }
}

fn fine_ruler(sight: &Reticle, view: &ReadoutView) -> [[(f32, f32); 2]; RULER_BARS] {
    let centre = ring_centre(sight, view);
    ruler(sight, centre, RING_HALF_CELLS * view.zoom, view.scale)
}

fn bounds(bars: &[[(f32, f32); 2]]) -> ViewRect {
    let ends = bars.iter().flatten();
    let (left, top, right, bottom) = ends.fold(
        (f32::MAX, f32::MAX, f32::MIN, f32::MIN),
        |(left, top, right, bottom), &(x, y)| {
            (left.min(x), top.min(y), right.max(x), bottom.max(y))
        },
    );
    ViewRect {
        x: left.floor() as i32,
        y: top.floor() as i32,
        w: (right.ceil() - left.floor()) as i32,
        h: (bottom.ceil() - top.floor()) as i32,
    }
}

fn draw_ruler(d: &mut impl RaylibDraw, bars: &[[(f32, f32); 2]], scale: i32) {
    let layers = [
        ((scale + 2) as f32, theme().background),
        (scale as f32, theme().text),
    ];
    for (thickness, tint) in layers {
        for [from, to] in bars {
            let from = Vector2::new(from.0, from.1);
            let to = Vector2::new(to.0, to.1);
            d.draw_line_ex(from, to, thickness, color(tint));
        }
    }
}

fn draw_degree_mark(d: &mut impl RaylibDraw, at: (i32, i32), scale: i32) {
    let side = DEGREE_PIXELS * scale;
    let bars = [
        (0, 0, side, scale),
        (0, side - scale, side, scale),
        (0, 0, scale, side),
        (side - scale, 0, scale, side),
    ];
    let rings = [
        ((-scale, 0), theme().background),
        ((scale, 0), theme().background),
        ((0, -scale), theme().background),
        ((0, scale), theme().background),
        ((0, 0), theme().text),
    ];
    for ((dx, dy), tint) in rings {
        for (x, y, w, h) in bars {
            d.draw_rectangle(at.0 + x + dx, at.1 + y + dy, w, h, color(tint));
        }
    }
}
