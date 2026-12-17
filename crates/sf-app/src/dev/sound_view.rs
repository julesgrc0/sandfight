use crate::dev::shortcuts::command_held;
use crate::dev::sound_editor::{
    ENVELOPE_PEAK, Handle, HandlePoint, SoundEditor, WAVE_LABELS, axis_seconds, envelope_handles,
    field_label, frequency_handles, frequency_position, seed_label,
};
use crate::dev::sprite_view::{FrameContext, bounds, split_row, stepper};
use crate::gfx::color;
use crate::input::{FrameInput, Key};
use crate::layout::Rect;
use crate::settings_screen::scrolled;
use crate::theme::theme;
use crate::ui::UiResources;
use crate::widget_style::Emphasis;
use raylib::prelude::*;
use sf_assets::{
    Icon, PARAM_FIELDS, SAMPLE_RATE, SynthParams, duration_s, envelope_track, frequency_track,
    render,
};

const LEFT_WIDTH: i32 = 150;
const RIGHT_WIDTH: i32 = 220;
const WAVE_COLUMNS: i32 = 2;
const HANDLE_SIZE: i32 = 3;
const HIT_RADIUS: f32 = 6.0;
const GRID_SHADE: Color = Color::new(255, 255, 255, 40);
const GRAPH_LABELS: [&str; 3] = ["Enveloppe", "Fréquence", "Forme d'onde"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundEvent {
    Play,
    Save,
    Back,
}

pub struct SoundLayout {
    pub list: Rect,
    pub row: i32,
    pub visible_rows: usize,
    pub back: Rect,
    pub readout: Rect,
    pub graphs: [Rect; 3],
    pub waves: [Rect; 5],
    pub params: Rect,
    pub param_rows: usize,
    pub seed: [Rect; 3],
    pub auto_play: Rect,
    pub play: Rect,
    pub undo: Rect,
    pub save: Rect,
    pub status: Rect,
}

impl SoundLayout {
    pub fn rects(&self) -> Vec<Rect> {
        let mut rects = vec![
            self.list,
            self.back,
            self.readout,
            self.params,
            self.auto_play,
            self.play,
            self.undo,
            self.save,
            self.status,
        ];
        rects.extend(self.graphs);
        rects.extend(self.waves);
        rects.extend(self.seed);
        rects
    }
}

pub fn sound_layout(screen: (i32, i32), scale: i32, text: i32) -> SoundLayout {
    let margin = 4 * scale;
    let gap = 2 * scale;
    let row = text + 6 * scale;
    let status = Rect {
        x: margin,
        y: screen.1 - margin - row,
        w: screen.0 - 2 * margin,
        h: row,
    };
    let top = margin;
    let bottom = status.y - gap;
    let list = Rect {
        x: margin,
        y: top,
        w: LEFT_WIDTH * scale,
        h: bottom - top,
    };
    let right_w = RIGHT_WIDTH * scale;
    let right_x = screen.0 - margin - right_w;
    let center_x = list.x + list.w + 2 * gap;
    let center_w = right_x - 2 * gap - center_x;
    let back = Rect {
        x: center_x,
        y: top,
        w: row,
        h: row,
    };
    let readout = Rect {
        x: center_x + row + gap,
        y: top,
        w: center_w - row - gap,
        h: row,
    };
    let graphs_top = top + row + gap;
    let graph_h = (bottom - graphs_top - 2 * gap) / 3;
    let mut graphs = [Rect::default(); 3];
    for (index, slot) in graphs.iter_mut().enumerate() {
        *slot = Rect {
            x: center_x,
            y: graphs_top + index as i32 * (graph_h + gap),
            w: center_w,
            h: graph_h,
        };
    }
    let mut waves = [Rect::default(); 5];
    for (index, slot) in waves.iter_mut().enumerate() {
        let line = index as i32 / WAVE_COLUMNS;
        let cells = split_row(
            Rect {
                x: right_x,
                y: top + line * (row + gap),
                w: right_w,
                h: row,
            },
            WAVE_COLUMNS,
            gap,
        );
        *slot = cells[index % WAVE_COLUMNS as usize];
    }
    let waves_bottom = top + 3 * row + 2 * gap;
    let line = |index: i32| Rect {
        x: right_x,
        y: bottom - (index + 1) * row - index * gap,
        w: right_w,
        h: row,
    };
    let history = split_row(line(0), 2, gap);
    let play = line(1);
    let auto_play = line(2);
    let seed = stepper(line(3), gap);
    let params_top = waves_bottom + gap;
    let params_bottom = seed[0].y - gap;
    let param_rows = ((params_bottom - params_top) / row).max(1) as usize;
    let params = Rect {
        x: right_x,
        y: params_top,
        w: right_w,
        h: param_rows as i32 * row,
    };
    SoundLayout {
        list,
        row,
        visible_rows: (list.h / row).max(1) as usize,
        back,
        readout,
        graphs,
        waves,
        params,
        param_rows,
        seed,
        auto_play,
        play,
        undo: history[0],
        save: history[1],
        status,
    }
}

fn plot_rect(graph: &Rect, scale: i32, text: i32) -> Rect {
    let pad = 4 * scale;
    let top = text + 2 * scale;
    Rect {
        x: graph.x + pad,
        y: graph.y + top,
        w: (graph.w - 2 * pad).max(1),
        h: (graph.h - top - pad).max(1),
    }
}

fn point_of(plot: &Rect, x: f32, y: f32) -> (i32, i32) {
    (
        plot.x + (x * plot.w as f32).round() as i32,
        plot.y + ((1.0 - y) * plot.h as f32).round() as i32,
    )
}

fn clipped(ui: &UiResources, text: &str, width: i32, scale: i32) -> String {
    let mut shown = text.to_string();
    while ui.text_width(&shown, scale) > width && shown.pop().is_some() {}
    shown
}

fn decimal(value: f32, range: f32) -> String {
    let text = if range >= 100.0 {
        format!("{value:.0}")
    } else {
        format!("{value:.2}")
    };
    text.replace('.', ",")
}

struct Curves {
    params: SynthParams,
    points: usize,
    envelope: Vec<f32>,
    frequency: Vec<f32>,
    wave: Vec<f32>,
}

impl Curves {
    fn compute(params: &SynthParams, points: usize) -> Curves {
        Curves {
            params: params.clone(),
            points,
            envelope: envelope_track(params, points),
            frequency: frequency_track(params, points),
            wave: render(params),
        }
    }
}

#[derive(Default)]
pub struct SoundView {
    first_row: usize,
    first_param: usize,
    graph_drag: Option<(Handle, f32)>,
    slider_drag: Option<usize>,
    adjusting: bool,
    events: Vec<SoundEvent>,
    curves: Option<Curves>,
}

impl SoundView {
    pub fn frame(
        &mut self,
        d: &mut impl RaylibDraw,
        ui: &mut UiResources,
        editor: &mut SoundEditor,
        context: &FrameContext,
    ) -> Vec<SoundEvent> {
        let idle = FrameInput::default();
        let input = if context.locked { &idle } else { context.input };
        let scale = context.scale;
        ui.update_text_size(d, scale);
        let text = ui.text_size(scale);
        let layout = sound_layout(context.screen, scale, text);
        d.clear_background(color(theme().background));
        if context.locked {
            d.gui_lock();
        }
        self.handle_keys(editor, input);
        self.draw_list(d, ui, editor, input, &layout, scale);
        self.handle_graphs(editor, input, &layout, scale, text);
        self.draw_graphs(d, ui, editor, input, &layout, scale);
        self.draw_controls(d, ui, editor, input, &layout, scale);
        if ui.icon_button(d, &layout.back, Icon::ArrowLeft, false, scale) {
            self.events.push(SoundEvent::Back);
        }
        let readout = format!(
            "{}  {} s{}",
            editor.sfx(editor.selected()).name(),
            decimal(duration_s(editor.params()), 1.0),
            if editor.is_modified(editor.selected()) {
                "  *"
            } else {
                ""
            },
        );
        let readout = clipped(ui, &readout, layout.readout.w, scale);
        Self::draw_line(d, ui, &readout, &layout.readout, scale);
        let status = clipped(ui, context.status, layout.status.w, scale);
        Self::draw_line(d, ui, &status, &layout.status, scale);
        self.settle_adjustment(editor, input);
        d.gui_unlock();
        std::mem::take(&mut self.events)
    }

    fn draw_line(d: &mut impl RaylibDraw, ui: &UiResources, text: &str, rect: &Rect, scale: i32) {
        ui.draw_text(
            d,
            text,
            (rect.x, rect.y + (rect.h - ui.text_size(scale)) / 2),
            scale,
            theme().text_dim,
        );
    }

    fn settle_adjustment(&mut self, editor: &SoundEditor, input: &FrameInput) {
        let dragging = self.graph_drag.is_some() || self.slider_drag.is_some();
        if self.adjusting && !dragging && !input.left_down {
            self.adjusting = false;
            if editor.auto_play {
                self.events.push(SoundEvent::Play);
            }
        }
    }

    fn handle_keys(&mut self, editor: &mut SoundEditor, input: &FrameInput) {
        let command = command_held(&input.down);
        for key in &input.pressed {
            match key {
                Key::Z if command => editor.revert(),
                Key::S if command => self.events.push(SoundEvent::Save),
                Key::Space => self.events.push(SoundEvent::Play),
                _ => {}
            }
        }
    }

    fn draw_list(
        &mut self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        editor: &mut SoundEditor,
        input: &FrameInput,
        layout: &SoundLayout,
        scale: i32,
    ) {
        let total = editor.len();
        let visible = layout.visible_rows;
        let over = layout.list.contains(input.mouse);
        let first = if over {
            scrolled(self.first_row, input.wheel, total, visible)
        } else {
            self.first_row.min(total.saturating_sub(visible))
        };
        self.first_row = first;
        ui.draw_card(d, &layout.list);
        for slot in 0..visible {
            let index = first + slot;
            if index >= total {
                break;
            }
            let button = Rect {
                x: layout.list.x + 2 * scale,
                y: layout.list.y + slot as i32 * layout.row,
                w: layout.list.w - 4 * scale,
                h: layout.row,
            };
            let mark = if editor.is_modified(index) { " *" } else { "" };
            let name = format!("{}{mark}", editor.sfx(index).name());
            let shown = clipped(ui, &name, button.w - 4 * scale, scale);
            let emphasis = if index == editor.selected() {
                Emphasis::Selected
            } else {
                Emphasis::Normal
            };
            if ui.press(d, bounds(&button), (&shown, None), emphasis, true) {
                editor.select(index);
                self.graph_drag = None;
                self.slider_drag = None;
            }
        }
    }

    fn handle_graphs(
        &mut self,
        editor: &mut SoundEditor,
        input: &FrameInput,
        layout: &SoundLayout,
        scale: i32,
        text: i32,
    ) {
        let envelope_plot = plot_rect(&layout.graphs[0], scale, text);
        let frequency_plot = plot_rect(&layout.graphs[1], scale, text);
        if input.left_pressed && self.graph_drag.is_none() {
            let axis = axis_seconds(editor.params());
            let candidates = [
                (envelope_plot, envelope_handles(editor.params(), axis)),
                (frequency_plot, frequency_handles(editor.params(), axis)),
            ];
            let radius = HIT_RADIUS * scale as f32;
            for (plot, handles) in candidates {
                if let Some(found) = Self::nearest(&plot, &handles, input.mouse, radius) {
                    self.graph_drag = Some((found, axis));
                }
            }
        }
        let Some((handle, axis)) = self.graph_drag else {
            return;
        };
        if !input.left_down {
            self.graph_drag = None;
            return;
        }
        let plot = if Handle::ENVELOPE.contains(&handle) {
            envelope_plot
        } else {
            frequency_plot
        };
        let x = (input.mouse.0 - plot.x as f32) / plot.w as f32;
        let y = 1.0 - (input.mouse.1 - plot.y as f32) / plot.h as f32;
        editor.drag(handle, axis, x, y);
        self.adjusting = true;
    }

    fn nearest(
        plot: &Rect,
        handles: &[HandlePoint; 3],
        mouse: (f32, f32),
        radius: f32,
    ) -> Option<Handle> {
        handles
            .iter()
            .map(|point| {
                let (x, y) = point_of(plot, point.x, point.y);
                let distance = ((x as f32 - mouse.0).powi(2) + (y as f32 - mouse.1).powi(2)).sqrt();
                (point.handle, distance)
            })
            .filter(|(_, distance)| *distance <= radius)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(handle, _)| handle)
    }

    fn draw_graphs(
        &mut self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        editor: &SoundEditor,
        input: &FrameInput,
        layout: &SoundLayout,
        scale: i32,
    ) {
        let text = ui.text_size(scale);
        let params = editor.params();
        let plots = layout.graphs.map(|graph| plot_rect(&graph, scale, text));
        let points = plots[0].w.max(2) as usize;
        let stale = self
            .curves
            .as_ref()
            .is_none_or(|curves| curves.points != points || curves.params != *params);
        if stale {
            self.curves = Some(Curves::compute(params, points));
        }
        let Some(curves) = self.curves.as_ref() else {
            return;
        };
        let axis = self
            .graph_drag
            .map_or_else(|| axis_seconds(params), |(_, frozen)| frozen);
        let covered = (duration_s(params) / axis).clamp(0.0, 1.0);
        for (index, graph) in layout.graphs.iter().enumerate() {
            ui.draw_card(d, graph);
            ui.draw_text(
                d,
                GRAPH_LABELS[index],
                (graph.x + 4 * scale, graph.y + scale),
                scale,
                theme().text_dim,
            );
            let plot = &plots[index];
            for quarter in 0..=4 {
                let x = plot.x + quarter * plot.w / 4;
                d.draw_line(x, plot.y, x, plot.y + plot.h, GRID_SHADE);
            }
        }
        let line = color(theme().accent);
        let thickness = scale as f32;
        let track = |plot: &Rect, values: &[f32], level: &dyn Fn(f32) -> f32| {
            values
                .iter()
                .enumerate()
                .map(|(index, value)| {
                    let along = index as f32 / (values.len() - 1).max(1) as f32 * covered;
                    point_of(plot, along, level(*value))
                })
                .collect::<Vec<_>>()
        };
        let envelope = track(&plots[0], &curves.envelope, &|value| value / ENVELOPE_PEAK);
        let frequency = track(&plots[1], &curves.frequency, &|hz| frequency_position(hz));
        for path in [&envelope, &frequency] {
            for pair in path.windows(2) {
                let from = Vector2::new(pair[0].0 as f32, pair[0].1 as f32);
                let to = Vector2::new(pair[1].0 as f32, pair[1].1 as f32);
                d.draw_line_ex(from, to, thickness, line);
            }
        }
        if params.min_freq_hz > 0.0 {
            let (left, y) = point_of(&plots[1], 0.0, frequency_position(params.min_freq_hz));
            d.draw_line(left, y, left + plots[1].w, y, color(theme().danger));
        }
        let middle = plots[2].y + plots[2].h / 2;
        d.draw_line(
            plots[2].x,
            middle,
            plots[2].x + plots[2].w,
            middle,
            GRID_SHADE,
        );
        let rate = SAMPLE_RATE as f32;
        let columns = plots[2].w as usize;
        for column in 0..columns {
            let start = (column as f32 / columns as f32 * axis * rate) as usize;
            let end = (((column + 1) as f32 / columns as f32 * axis * rate) as usize)
                .max(start + 1)
                .min(curves.wave.len());
            if start >= end {
                break;
            }
            let slice = &curves.wave[start..end];
            let low = slice.iter().copied().fold(f32::MAX, f32::min);
            let high = slice.iter().copied().fold(f32::MIN, f32::max);
            let x = plots[2].x + column as i32;
            let (_, top) = point_of(&plots[2], 0.0, (high + 1.0) / 2.0);
            let (_, bottom) = point_of(&plots[2], 0.0, (low + 1.0) / 2.0);
            d.draw_line(x, top, x, bottom.max(top + 1), line);
        }
        let radius = HIT_RADIUS * scale as f32;
        let handles = [
            (0, envelope_handles(params, axis).to_vec()),
            (1, frequency_handles(params, axis).to_vec()),
        ];
        for (graph, points) in handles {
            for point in points {
                let (x, y) = point_of(&plots[graph], point.x, point.y);
                let hovered = ((x as f32 - input.mouse.0).powi(2)
                    + (y as f32 - input.mouse.1).powi(2))
                .sqrt()
                    <= radius;
                let active = self
                    .graph_drag
                    .is_some_and(|(handle, _)| handle == point.handle);
                let fill = if active || hovered {
                    theme().accent
                } else {
                    theme().text
                };
                let side = 2 * HANDLE_SIZE * scale;
                d.draw_rectangle(
                    x - side / 2,
                    y - side / 2,
                    side,
                    side,
                    color(theme().background),
                );
                let inner = side - 2 * scale;
                d.draw_rectangle(x - inner / 2, y - inner / 2, inner, inner, color(fill));
            }
        }
    }

    fn draw_controls(
        &mut self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        editor: &mut SoundEditor,
        input: &FrameInput,
        layout: &SoundLayout,
        scale: i32,
    ) {
        let current = editor.params().wave;
        for (rect, (wave, label)) in layout.waves.iter().zip(WAVE_LABELS) {
            let emphasis = if wave == current {
                Emphasis::Selected
            } else {
                Emphasis::Normal
            };
            if ui.press(d, bounds(rect), (label, None), emphasis, true) {
                editor.set_wave(wave);
                if editor.auto_play {
                    self.events.push(SoundEvent::Play);
                }
            }
        }
        self.draw_params(d, ui, editor, input, layout, scale);
        let [minus, label, plus] = layout.seed;
        let seed = format!("{} {}", seed_label(), editor.params().seed);
        let shown = clipped(ui, &seed, label.w, scale);
        ui.draw_centered(d, &shown, &label, scale, theme().text);
        for (rect, icon, direction) in [(minus, Icon::Minus, -1), (plus, Icon::Plus, 1)] {
            if ui.icon_button(d, &rect, icon, false, scale) {
                editor.step_seed(direction);
                if editor.auto_play {
                    self.events.push(SoundEvent::Play);
                }
            }
        }
        let auto = if editor.auto_play {
            Emphasis::Selected
        } else {
            Emphasis::Normal
        };
        if ui.press(
            d,
            bounds(&layout.auto_play),
            ("Lecture auto", None),
            auto,
            true,
        ) {
            editor.auto_play = !editor.auto_play;
        }
        if ui.press(
            d,
            bounds(&layout.play),
            ("Jouer", Some(Icon::Play)),
            Emphasis::Normal,
            true,
        ) {
            self.events.push(SoundEvent::Play);
        }
        let modified = editor.is_modified(editor.selected());
        if ui.press(
            d,
            bounds(&layout.undo),
            ("Rétablir", Some(Icon::Undo)),
            Emphasis::Normal,
            modified,
        ) {
            editor.revert();
        }
        if ui.press(
            d,
            bounds(&layout.save),
            ("Enregistrer", Some(Icon::Save)),
            Emphasis::Primary,
            editor.is_dirty(),
        ) {
            self.events.push(SoundEvent::Save);
        }
    }

    fn draw_params(
        &mut self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        editor: &mut SoundEditor,
        input: &FrameInput,
        layout: &SoundLayout,
        scale: i32,
    ) {
        let total = PARAM_FIELDS.len();
        let visible = layout.param_rows;
        let over = layout.params.contains(input.mouse);
        let first = if over {
            scrolled(self.first_param, input.wheel, total, visible)
        } else {
            self.first_param.min(total.saturating_sub(visible))
        };
        self.first_param = first;
        let row = layout.row;
        let gap = 2 * scale;
        let colors = theme();
        if !input.left_down {
            self.slider_drag = None;
        }
        for slot in 0..visible {
            let index = first + slot;
            let Some(field) = PARAM_FIELDS.get(index) else {
                break;
            };
            let area = Rect {
                x: layout.params.x,
                y: layout.params.y + slot as i32 * row,
                w: layout.params.w,
                h: row,
            };
            let [minus, bar, plus] = stepper(area, gap);
            if ui.icon_button(d, &minus, Icon::Minus, false, scale) {
                editor.step_field(field.name, -1);
                if editor.auto_play {
                    self.events.push(SoundEvent::Play);
                }
            }
            if ui.icon_button(d, &plus, Icon::Plus, false, scale) {
                editor.step_field(field.name, 1);
                if editor.auto_play {
                    self.events.push(SoundEvent::Play);
                }
            }
            if input.left_pressed && bar.contains(input.mouse) && self.slider_drag.is_none() {
                self.slider_drag = Some(index);
            }
            if self.slider_drag == Some(index) && input.left_down {
                let fraction = (input.mouse.0 - bar.x as f32) / bar.w as f32;
                editor.set_field_fraction(field.name, fraction);
                self.adjusting = true;
            }
            d.draw_rectangle(bar.x, bar.y, bar.w, bar.h, color(colors.button));
            let filled = (editor.field_fraction(field.name) * bar.w as f32) as i32;
            d.draw_rectangle(bar.x, bar.y, filled, bar.h, color(colors.button_hover));
            let value = editor.params().value(field.name).unwrap_or(field.min);
            let value_text = decimal(value, field.max - field.min);
            let value_width = ui.text_width(&value_text, scale);
            let label = clipped(
                ui,
                field_label(field.name),
                bar.w - value_width - 4 * scale,
                scale,
            );
            let y = bar.y + (bar.h - ui.text_size(scale)) / 2;
            ui.draw_text(d, &label, (bar.x + 2 * scale, y), scale, colors.text);
            ui.draw_text(
                d,
                &value_text,
                (bar.x + bar.w - value_width - 2 * scale, y),
                scale,
                colors.text,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREENS: [((i32, i32), i32); 2] = [((800, 600), 1), ((1280, 720), 2)];
    const FONT_HEIGHT: i32 = 11;

    fn inside(rect: &Rect, screen: (i32, i32)) -> bool {
        rect.w > 0
            && rect.h > 0
            && rect.x >= 0
            && rect.y >= 0
            && rect.x + rect.w <= screen.0
            && rect.y + rect.h <= screen.1
    }

    #[test]
    fn sound_editor_layout_fits_800x600_and_1280x720() {
        for (screen, scale) in SCREENS {
            let layout = sound_layout(screen, scale, FONT_HEIGHT * scale);
            let rects = layout.rects();
            for (index, rect) in rects.iter().enumerate() {
                assert!(inside(rect, screen), "{screen:?} {index} {rect:?}");
                for other in &rects[index + 1..] {
                    assert!(!rect.intersects(other), "{screen:?} {rect:?} {other:?}");
                }
            }
            assert!(layout.visible_rows >= 15);
            assert!(layout.param_rows >= 8);
            if scale == 1 {
                assert!(layout.visible_rows >= 30);
                assert!(layout.param_rows >= PARAM_FIELDS.len());
            }
            for graph in &layout.graphs {
                assert!(graph.w >= 300 && graph.h >= 100 * scale / 2);
            }
        }
    }
}
