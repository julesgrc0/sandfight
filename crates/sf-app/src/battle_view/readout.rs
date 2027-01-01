use super::*;
use crate::aim_readout::{Readout, ReadoutView, angle_text, percent_text, readout_scale};
use crate::fine_aim::{FineNote, FinePlaces, NoteSize, fine_places, ruler_bounds};
use sf_lang::tr;

const FINE_NOTE: &str = "Visée fine : 4 fois plus lente";
const HOLD_NOTE: &str = "Rester appuyé : visée fine";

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
        let spoken = fine.and_then(|marks| marks.note).map(|note| match note {
            FineNote::Slower => tr(FINE_NOTE),
            FineNote::Hold => tr(HOLD_NOTE),
        });
        let note = spoken.map(|text| {
            let scale = world_text_scale(shown);
            NoteSize {
                size: (ui.text_width(text, scale), ui.text_size(scale)),
                scale,
            }
        });
        let covers = frame
            .sight
            .as_ref()
            .map_or(&[][..], |sight| sight.taken.as_slice());
        let bodies: Vec<ViewRect> = game
            .units()
            .iter()
            .filter(|unit| unit.alive)
            .map(|unit| unit.rect())
            .chain(game.vehicles().iter().map(Vehicle::rect))
            .map(|rect| {
                let from = to_screen((rect.min_x, rect.min_y));
                let to = to_screen((rect.max_x + 1, rect.max_y + 1));
                ViewRect {
                    x: from.0,
                    y: from.1,
                    w: to.0 - from.0,
                    h: to.1 - from.1,
                }
            })
            .collect();
        let FinePlaces {
            bars,
            numbers: places,
            note: note_at,
        } = fine_places(
            &readout,
            sizes,
            (fine, note),
            (covers, frame.pad_covers, &bodies),
            &view,
            &mut placed.clone(),
        );
        if let Some(bars) = &bars {
            placed.push(ruler_bounds(bars));
            draw_ruler(d, bars, view.zoom, scale);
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
        if let Some(((note, at), text)) = note.zip(note_at).zip(spoken) {
            let style = OutlineStyle {
                scale: note.scale,
                gap: note.scale,
                tint: theme().text,
                outline: theme().background,
            };
            draw_outlined(d, ui, text, (at.x, at.y), style);
            placed.push(outlined(at, note.scale));
        }
    }
}

fn draw_ruler(d: &mut impl RaylibDraw, bars: &[[(f32, f32); 2]], zoom: f32, scale: i32) {
    let line = ((zoom / 3.0).round() as i32).clamp(1, scale);
    let layers = [
        ((line + 2) as f32, theme().background),
        (line as f32, theme().text),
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
