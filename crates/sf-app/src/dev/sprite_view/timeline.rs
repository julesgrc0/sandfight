use super::SpriteView;
use super::canvas::{draw_checker, draw_pixels};
use super::layout::{SpriteLayout, bounds, fitted};
use super::playback::{SPEEDS, marked_end, marked_start, span};
use super::strip::{Hit, Strip};
use crate::dev::sprite_editor::SpriteEditor;
use crate::gfx::color;
use crate::input::FrameInput;
use crate::layout::Rect;
use crate::theme::theme;
use crate::ui::UiResources;
use crate::widget_style::Emphasis;
use raylib::prelude::*;
use sf_assets::{Icon, MAX_FRAME_TICKS};

const TICK_PIXELS: i32 = 4;
const GRAB_PIXELS: i32 = 4;
const WHEEL_TICKS: i32 = 8;
const EDGE_SCROLL_TICKS: i32 = 2;
const MINOR_TICKS: u32 = 5;
const LABEL_TICKS: u32 = 10;

const FRAME_HINTS: [&str; 5] = [
    "Ajouter une image",
    "Dupliquer l'image",
    "Supprimer l'image",
    "Déplacer l'image vers la gauche",
    "Déplacer l'image vers la droite",
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Drag {
    Head,
    Resize {
        frame: usize,
        from_x: f32,
        ticks: u8,
    },
    Reorder {
        frame: usize,
        from_x: f32,
        moved: bool,
    },
}

#[derive(Default)]
pub(super) struct Timeline {
    pub scroll: i32,
    sprite: Option<(usize, usize)>,
    followed: Option<(usize, usize)>,
    drag: Option<Drag>,
}

fn resized(ticks: u8, delta: f32, px: i32) -> u8 {
    let moved = i32::from(ticks) + (delta / px as f32).round() as i32;
    moved.clamp(1, i32::from(MAX_FRAME_TICKS)) as u8
}

fn level_with(area: &Rect, mouse: (f32, f32)) -> bool {
    mouse.1 >= area.y as f32 && mouse.1 < (area.y + area.h) as f32
}

fn overlap(first: &Rect, second: &Rect) -> Option<Rect> {
    let x = first.x.max(second.x);
    let y = first.y.max(second.y);
    let w = (first.x + first.w).min(second.x + second.w) - x;
    let h = (first.y + first.h).min(second.y + second.h) - y;
    (w > 0 && h > 0).then_some(Rect { x, y, w, h })
}

struct Buttons<'a> {
    ui: &'a UiResources,
    mouse: (f32, f32),
    hint: Option<(Rect, &'static str)>,
}

impl Buttons<'_> {
    fn press(
        &mut self,
        d: &mut impl RaylibDraw,
        rect: &Rect,
        face: (&str, Option<Icon>),
        emphasis: Emphasis,
        enabled: bool,
        hint: &'static str,
    ) -> bool {
        if rect.contains(self.mouse) {
            self.hint = Some((*rect, hint));
        }
        self.ui.press(d, bounds(rect), face, emphasis, enabled)
    }
}

impl SpriteView {
    pub(super) fn strip(&self, editor: &SpriteEditor, layout: &SpriteLayout, scale: i32) -> Strip {
        Strip::new(
            layout.ruler,
            layout.track,
            &editor.durations(),
            TICK_PIXELS * scale,
            self.timeline.scroll,
        )
    }

    fn follow_sprite(&mut self, editor: &mut SpriteEditor) {
        if self.timeline.sprite == Some(editor.selected()) {
            return;
        }
        if matches!(self.timeline.drag, Some(Drag::Resize { .. })) {
            editor.end_stroke();
        }
        if self.timeline.sprite.is_some() {
            self.range = None;
            self.clock = 0.0;
        }
        self.timeline = Timeline {
            sprite: Some(editor.selected()),
            ..Timeline::default()
        };
    }

    fn press_on_strip(
        &mut self,
        editor: &mut SpriteEditor,
        strip: &Strip,
        input: &FrameInput,
        scale: i32,
    ) {
        let from_x = input.mouse.0;
        self.timeline.drag = match strip.hit(input.mouse, GRAB_PIXELS * scale) {
            Some(Hit::Ruler) => {
                self.playing = false;
                Some(Drag::Head)
            }
            Some(Hit::Edge(frame)) => {
                editor.set_frame(frame);
                editor.begin_stroke();
                Some(Drag::Resize {
                    frame,
                    from_x,
                    ticks: strip.duration(frame),
                })
            }
            Some(Hit::Frame(frame)) => {
                editor.set_frame(frame);
                Some(Drag::Reorder {
                    frame,
                    from_x,
                    moved: false,
                })
            }
            None => None,
        };
    }

    pub(super) fn timeline_input(
        &mut self,
        editor: &mut SpriteEditor,
        layout: &SpriteLayout,
        input: &FrameInput,
        scale: i32,
    ) {
        self.follow_sprite(editor);
        if matches!(self.timeline.drag, Some(Drag::Resize { .. })) && !editor.is_stroking() {
            self.timeline.drag = None;
        }
        let strip = self.strip(editor, layout, scale);
        self.timeline.scroll = strip.scroll;
        let over = strip.ruler.contains(input.mouse) || strip.track.contains(input.mouse);
        if over && input.wheel != 0.0 {
            let step = WHEEL_TICKS * strip.px * input.wheel.signum() as i32;
            self.timeline.scroll = (strip.scroll - step).clamp(0, strip.max_scroll());
        }
        if input.left_pressed {
            self.press_on_strip(editor, &strip, input, scale);
        }
        match self.timeline.drag {
            Some(Drag::Head) => {
                editor.set_frame(strip.frame_at(input.mouse.0));
                if !input.left_down {
                    self.timeline.drag = None;
                }
            }
            Some(Drag::Resize {
                frame,
                from_x,
                ticks,
            }) => {
                if input.left_down {
                    editor.set_duration(frame, resized(ticks, input.mouse.0 - from_x, strip.px));
                } else {
                    editor.end_stroke();
                    self.timeline.drag = None;
                }
            }
            Some(Drag::Reorder {
                frame,
                from_x,
                moved,
            }) => {
                if input.left_down {
                    let moved =
                        moved || (input.mouse.0 - from_x).abs() > (GRAB_PIXELS * scale) as f32;
                    if moved {
                        self.scroll_past_the_edges(&strip, input);
                    }
                    self.timeline.drag = Some(Drag::Reorder {
                        frame,
                        from_x,
                        moved,
                    });
                } else {
                    if moved && level_with(&strip.track, input.mouse) {
                        editor.move_frame_to(frame, strip.frame_at(input.mouse.0));
                    }
                    self.timeline.drag = None;
                }
            }
            None => {}
        }
        self.follow_frame(editor, layout, scale);
    }

    fn scroll_past_the_edges(&mut self, strip: &Strip, input: &FrameInput) {
        let step = EDGE_SCROLL_TICKS * strip.px;
        if input.mouse.0 < strip.track.x as f32 {
            self.timeline.scroll = (strip.scroll - step).max(0);
        } else if input.mouse.0 >= (strip.track.x + strip.track.w) as f32 {
            self.timeline.scroll = (strip.scroll + step).min(strip.max_scroll());
        }
    }

    fn follow_frame(&mut self, editor: &SpriteEditor, layout: &SpriteLayout, scale: i32) {
        if self.timeline.drag.is_some() {
            return;
        }
        let seen = (editor.frame(), self.playhead(editor).0);
        let Some(before) = self.timeline.followed.replace(seen) else {
            return;
        };
        let target = if before.0 != seen.0 {
            seen.0
        } else if before.1 != seen.1 {
            seen.1
        } else {
            return;
        };
        self.timeline.scroll = self.strip(editor, layout, scale).showing(target);
    }

    fn drop_target(&self, strip: &Strip, input: &FrameInput) -> Option<usize> {
        matches!(self.timeline.drag, Some(Drag::Reorder { moved: true, .. }))
            .then(|| strip.frame_at(input.mouse.0))
    }

    fn draw_strip(
        &self,
        d: &mut (impl RaylibDraw + RaylibScissorModeExt),
        ui: &UiResources,
        editor: &SpriteEditor,
        input: &FrameInput,
        strip: &Strip,
        scale: i32,
    ) {
        let accent = color(theme().accent);
        let track = strip.track;
        d.draw_rectangle_rec(bounds(&track), color(theme().panel));
        d.draw_rectangle_rec(bounds(&strip.ruler), color(theme().panel));
        let sprite = editor.sprite();
        let size = (sprite.width as i32, sprite.height as i32);
        let label_height = ui.text_size(scale);
        for index in 0..strip.frames() {
            let area = strip.box_of(index);
            let Some(shown) = overlap(&area, &track) else {
                continue;
            };
            let mut clip = d.begin_scissor_mode(shown.x, shown.y, shown.w, shown.h);
            draw_checker(&mut clip, &area, (area.h / 6).max(1));
            let picture = Rect {
                h: (area.h - label_height).max(1),
                ..area
            };
            let (fit, zoom) = fitted(picture, size, picture.h);
            draw_pixels(
                &mut clip,
                &sprite.frames[index],
                sprite.width,
                self.team(),
                (fit.x, fit.y),
                zoom,
            );
            let ticks = strip.duration(index).to_string();
            if ui.text_width(&ticks, scale) + 2 * scale <= area.w {
                ui.draw_text(
                    &mut clip,
                    &ticks,
                    (area.x + 2 * scale, area.y + area.h - label_height),
                    scale,
                    theme().text,
                );
            }
            let (shade, thickness) = if index == editor.frame() {
                (accent, 2.0 * scale as f32)
            } else {
                (color(theme().button_hover), scale as f32)
            };
            clip.draw_rectangle_lines_ex(bounds(&area), thickness, shade);
        }
        let whole = Rect {
            h: track.y + track.h - strip.ruler.y,
            ..strip.ruler
        };
        let mut clip = d.begin_scissor_mode(whole.x, whole.y, whole.w, whole.h);
        self.draw_ruler(&mut clip, ui, editor, strip, scale);
        if let Some(target) = self.drop_target(strip, input) {
            let area = strip.box_of(target);
            clip.draw_rectangle_lines_ex(bounds(&area), 2.0 * scale as f32, color(theme().text));
        }
        let (frame, into) = self.playhead(editor);
        let head = strip.x_of(strip.start(frame) + into);
        clip.draw_rectangle(head, whole.y, scale, whole.h, accent);
        if strip.max_scroll() > 0 {
            let length = track.w + strip.max_scroll();
            let thumb = (track.w * track.w / length).max(4 * scale);
            let offset = (track.w - thumb) * strip.scroll / strip.max_scroll();
            clip.draw_rectangle(
                track.x + offset,
                track.y + track.h - 2 * scale,
                thumb,
                2 * scale,
                color(theme().text_dim),
            );
        }
    }

    fn draw_ruler(
        &self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        editor: &SpriteEditor,
        strip: &Strip,
        scale: i32,
    ) {
        let ruler = strip.ruler;
        let dim = color(theme().text_dim);
        let first = (strip.scroll / strip.px) as u32 / LABEL_TICKS * LABEL_TICKS;
        let last = ((strip.scroll + ruler.w) / strip.px) as u32;
        for tick in (first..=last).step_by(MINOR_TICKS as usize) {
            let x = strip.x_of(tick);
            let labelled = tick % LABEL_TICKS == 0;
            let height = if labelled { ruler.h / 2 } else { ruler.h / 4 };
            d.draw_rectangle(x, ruler.y + ruler.h - height, scale, height, dim);
            if labelled {
                ui.draw_text(
                    d,
                    &tick.to_string(),
                    (x + 2 * scale, ruler.y),
                    scale,
                    theme().text_dim,
                );
            }
        }
        let (from, to) = span(self.range, editor.frame_count());
        let left = strip.x_of(strip.start(from));
        let right = strip.x_of(strip.start(to + 1));
        let accent = color(theme().accent);
        d.draw_rectangle(
            left,
            ruler.y + ruler.h - 2 * scale,
            right - left,
            2 * scale,
            accent,
        );
        d.draw_rectangle(left, ruler.y, 2 * scale, ruler.h, accent);
        d.draw_rectangle(right - 2 * scale, ruler.y, 2 * scale, ruler.h, accent);
    }

    pub(super) fn draw_timeline(
        &mut self,
        d: &mut (impl RaylibDraw + RaylibScissorModeExt),
        ui: &UiResources,
        editor: &mut SpriteEditor,
        input: &FrameInput,
        layout: &SpriteLayout,
        scale: i32,
    ) -> Option<(Rect, &'static str)> {
        self.timeline_input(editor, layout, input, scale);
        let strip = self.strip(editor, layout, scale);
        self.draw_strip(d, ui, editor, input, &strip, scale);
        let mut buttons = Buttons {
            ui,
            mouse: input.mouse,
            hint: None,
        };
        self.draw_frame_buttons(d, editor, layout, &mut buttons);
        self.draw_transport(d, editor, layout, &mut buttons);
        let mut hint = buttons.hint;
        let value = format!("{} img", editor.duration(editor.frame()));
        ui.draw_centered(d, &value, &layout.duration, scale, theme().text);
        if layout.duration.contains(input.mouse) {
            hint = Some((layout.duration, "Durée en images de jeu (60 par seconde)"));
        }
        hint
    }

    fn draw_frame_buttons(
        &mut self,
        d: &mut impl RaylibDraw,
        editor: &mut SpriteEditor,
        layout: &SpriteLayout,
        buttons: &mut Buttons,
    ) {
        let count = editor.frame_count();
        let actions = [
            (Icon::Plus, editor.can_add_frame()),
            (Icon::Copy, editor.can_add_frame()),
            (Icon::Trash, editor.can_delete_frame()),
            (Icon::ChevronLeft, editor.frame() > 0),
            (Icon::ChevronRight, editor.frame() + 1 < count),
        ];
        for (index, (icon, enabled)) in actions.into_iter().enumerate() {
            let rect = &layout.frame_buttons[index];
            let face = ("", Some(icon));
            if !buttons.press(d, rect, face, Emphasis::Normal, enabled, FRAME_HINTS[index]) {
                continue;
            }
            match index {
                0 => editor.add_frame(),
                1 => editor.duplicate_frame(),
                2 => editor.delete_frame(),
                3 => editor.move_frame(-1),
                _ => editor.move_frame(1),
            };
        }
        let frame = editor.frame();
        let ticks = editor.duration(frame);
        let uneven = editor.durations().iter().any(|&other| other != ticks);
        let normal = Emphasis::Normal;
        let shorter = ("-", None);
        if buttons.press(
            d,
            &layout.shorter,
            shorter,
            normal,
            ticks > 1,
            "Durée plus courte",
        ) {
            editor.set_duration(frame, ticks - 1);
        }
        let longer = ("+", None);
        let room = ticks < MAX_FRAME_TICKS;
        if buttons.press(d, &layout.longer, longer, normal, room, "Durée plus longue") {
            editor.set_duration(frame, ticks + 1);
        }
        let all = ("Pour toutes", None);
        let text = "Donner cette durée à toutes les images";
        if buttons.press(d, &layout.all_durations, all, normal, uneven, text) {
            editor.set_all_durations(ticks);
        }
    }

    fn draw_transport(
        &mut self,
        d: &mut impl RaylibDraw,
        editor: &mut SpriteEditor,
        layout: &SpriteLayout,
        buttons: &mut Buttons,
    ) {
        let normal = Emphasis::Normal;
        let icon = if self.playing && !self.playback_finished(editor) {
            Icon::Pause
        } else {
            Icon::Play
        };
        let face = ("", Some(icon));
        if buttons.press(
            d,
            &layout.play,
            face,
            normal,
            true,
            "Lecture ou pause (Espace)",
        ) {
            self.toggle_playback(editor);
        }
        let face = (self.mode.label(), None);
        let text = "Boucle, aller-retour (aperçu non enregistré) ou une fois";
        if buttons.press(d, &layout.mode, face, normal, true, text) {
            self.mode = self.mode.next();
            self.clock = 0.0;
        }
        let (count, frame) = (editor.frame_count(), editor.frame());
        let face = ("Début", None);
        let text = "Commencer la lecture à cette image";
        if buttons.press(d, &layout.range_start, face, normal, true, text) {
            self.range = Some(marked_start(self.range, count, frame));
            self.clock = 0.0;
        }
        let face = ("Fin", None);
        let text = "Arrêter la lecture à cette image";
        if buttons.press(d, &layout.range_end, face, normal, true, text) {
            self.range = Some(marked_end(self.range, count, frame));
            self.clock = 0.0;
        }
        let face = ("", Some(Icon::Close));
        let marked = self.range.is_some();
        if buttons.press(
            d,
            &layout.range_clear,
            face,
            normal,
            marked,
            "Lire toutes les images",
        ) {
            self.range = None;
            self.clock = 0.0;
        }
        for (index, rect) in layout.speeds.iter().enumerate() {
            let emphasis = if index == self.speed {
                Emphasis::Selected
            } else {
                Emphasis::Normal
            };
            let face = (SPEEDS[index].1, None);
            if buttons.press(d, rect, face, emphasis, true, "Vitesse de l'aperçu") {
                self.speed = index;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dev::sprite_view::layout::sprite_layout;
    use sf_assets::{SpriteFile, parse_sprites};

    const SCALE: i32 = 1;

    fn editor() -> SpriteEditor {
        let sprites = parse_sprites("sprite a 1 1 3\nk\nw\n.\n\nsprite b 1 1 2\nk\nk\n").unwrap();
        SpriteEditor::new(vec![SpriteFile {
            path: "data/sprites/test.sfs",
            sprites,
        }])
    }

    fn layout() -> SpriteLayout {
        sprite_layout((800, 600), SCALE, 11)
    }

    fn at(x: i32, y: i32, pressed: bool, down: bool) -> FrameInput {
        FrameInput {
            mouse: (x as f32, y as f32),
            left_pressed: pressed,
            left_down: down,
            ..FrameInput::default()
        }
    }

    fn drag(view: &mut SpriteView, editor: &mut SpriteEditor, from: (i32, i32), to: (i32, i32)) {
        let layout = layout();
        view.timeline_input(editor, &layout, &at(from.0, from.1, true, true), SCALE);
        view.timeline_input(editor, &layout, &at(to.0, to.1, false, true), SCALE);
        view.timeline_input(editor, &layout, &at(to.0, to.1, false, false), SCALE);
    }

    fn tick_x(tick: i32) -> i32 {
        layout().track.x + tick * TICK_PIXELS * SCALE
    }

    fn track_y() -> i32 {
        layout().track.y + 2
    }

    #[test]
    fn dragging_the_right_edge_changes_the_duration_in_one_step() {
        let (mut view, mut editor) = (SpriteView::default(), editor());
        let edge = (tick_x(8) - 2, track_y());
        drag(
            &mut view,
            &mut editor,
            edge,
            (edge.0 + 12 * TICK_PIXELS, edge.1),
        );
        assert_eq!(editor.durations(), [20, 8, 8]);
        assert_eq!(editor.history_len(), 1);
        assert!(editor.undo());
        assert_eq!(editor.durations(), [8, 8, 8]);
    }

    #[test]
    fn dragging_a_frame_moves_it() {
        let (mut view, mut editor) = (SpriteView::default(), editor());
        let first = editor.sprite().frames[0].clone();
        drag(
            &mut view,
            &mut editor,
            (tick_x(2), track_y()),
            (tick_x(20), track_y()),
        );
        assert_eq!(editor.sprite().frames[2], first);
        assert_eq!(editor.frame(), 2);
        assert_eq!(editor.history_len(), 1);
    }

    #[test]
    fn a_frame_released_away_from_the_track_stays_in_place() {
        let (mut view, mut editor) = (SpriteView::default(), editor());
        drag(&mut view, &mut editor, (tick_x(2), track_y()), (0, 0));
        assert_eq!(editor.history_len(), 0);
    }

    #[test]
    fn a_new_frame_out_of_sight_is_scrolled_into_view() {
        let (mut view, mut editor) = (SpriteView::default(), editor());
        editor.set_all_durations(120);
        let layout = layout();
        view.timeline_input(&mut editor, &layout, &FrameInput::default(), SCALE);
        editor.add_frame();
        view.timeline_input(&mut editor, &layout, &FrameInput::default(), SCALE);
        let strip = view.strip(&editor, &layout, SCALE);
        assert!(strip.box_of(editor.frame()).x < layout.track.x + layout.track.w);
        assert!(view.timeline.scroll > 0);
    }

    #[test]
    fn a_click_on_a_frame_only_selects_it() {
        let (mut view, mut editor) = (SpriteView::default(), editor());
        let spot = (tick_x(10), track_y());
        drag(&mut view, &mut editor, spot, spot);
        assert_eq!(editor.frame(), 1);
        assert_eq!(editor.history_len(), 0);
    }

    #[test]
    fn dragging_the_playhead_pauses_and_scrubs() {
        let (mut view, mut editor) = (SpriteView::default(), editor());
        let ruler = layout().ruler.y + 1;
        drag(
            &mut view,
            &mut editor,
            (tick_x(1), ruler),
            (tick_x(18), ruler),
        );
        assert!(!view.playing);
        assert_eq!(editor.frame(), 2);
        assert_eq!(view.playhead(&editor), (2, 0));
        view.toggle_playback(&editor);
        assert_eq!(view.playhead(&editor), (2, 0));
    }

    #[test]
    fn a_resize_never_writes_into_another_sprite() {
        let (mut view, mut editor) = (SpriteView::default(), editor());
        let layout = layout();
        let edge = tick_x(8) - 2;
        view.timeline_input(
            &mut editor,
            &layout,
            &at(edge, track_y(), true, true),
            SCALE,
        );
        editor.open(0, 1);
        view.timeline_input(
            &mut editor,
            &layout,
            &at(edge + 40, track_y(), false, true),
            SCALE,
        );
        view.timeline_input(
            &mut editor,
            &layout,
            &at(edge + 40, track_y(), false, false),
            SCALE,
        );
        assert!(!editor.is_dirty());
    }

    #[test]
    fn another_sprite_forgets_the_range_and_the_scroll() {
        let (mut view, mut editor) = (SpriteView::default(), editor());
        let layout = layout();
        view.timeline_input(&mut editor, &layout, &FrameInput::default(), SCALE);
        view.range = Some((1, 2));
        view.timeline.scroll = 40;
        editor.open(0, 1);
        view.timeline_input(&mut editor, &layout, &FrameInput::default(), SCALE);
        assert_eq!(view.range, None);
        assert_eq!(view.timeline.scroll, 0);
    }

    #[test]
    fn the_wheel_scrolls_an_overflowing_timeline() {
        let (mut view, mut editor) = (SpriteView::default(), editor());
        view.playing = false;
        editor.set_all_durations(120);
        let layout = layout();
        view.timeline_input(&mut editor, &layout, &FrameInput::default(), SCALE);
        let wheel = FrameInput {
            wheel: -1.0,
            ..at(tick_x(1), track_y(), false, false)
        };
        view.timeline_input(&mut editor, &layout, &wheel, SCALE);
        assert_eq!(view.timeline.scroll, WHEEL_TICKS * TICK_PIXELS);
        editor.set_frame(2);
        view.timeline_input(&mut editor, &layout, &FrameInput::default(), SCALE);
        let strip = view.strip(&editor, &layout, SCALE);
        assert!(strip.box_of(2).x < layout.track.x + layout.track.w);
    }
}
