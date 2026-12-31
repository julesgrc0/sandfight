use super::*;
use crate::aim_readout::{ReadoutView, angle_text, percent_text, readout_places, readout_scale};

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
        let Some(readout) = frame.readout else {
            return;
        };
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
        let places = readout_places(&readout, sizes, &view, placed.clone());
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
