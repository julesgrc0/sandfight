use super::*;
use crate::battle_view::{BattleView, category_icon, draw_wind_bar};
use crate::camera::Camera;
use crate::hint_bulb::{HINT_TITLE, HintBubble, hint_lines, most_hint_lines};
use crate::hints::{Cap, Hint};
use crate::layout::fitted_material_label;
use crate::mission_framing::{TextMetrics, WIND_LABEL};
use crate::mission_layout::{
    BOB, EndCard, HintChip, MARK_ICON, MissionPanel, SHORT_STAR, Sentence, WindBox, counter_text,
    edge_arrow, end_card, iconed_room, mark_rect, mark_spot, title_scale,
};
use crate::page_scroll::PageFrame;
use crate::target_arrow::TargetArrow;
use crate::touch::{DpadState, PadControl};
use crate::touch_view::draw_symbol;
use crate::tutorial::{Emblem, EndAction, EndButton, EndContent, TutorialProgress};
use crate::tutorial_layout::{
    CardTail, Entry, EntryCard, ResumeCard, Section, TutorialLayout, list_window, notice_frame,
    subject_name,
};
use sf_core::IRect;
use sf_game::tutorial::{Level, MAX_STARS, Mark, MarkKind, Subject};
use sf_lang::tr;
use sf_sim::Material;

const PORTRAIT_ALPHA: f32 = 1.0;
const CORNER: i32 = 5;
const DASH: i32 = 4;
const DASH_SPEED: f32 = 16.0;
const BOB_SPEED: f32 = 4.0;
const ARROW_CARD: i32 = 20;
const STAR_SIDE: i32 = 7;
const STAR_GAP: i32 = 1;
const LOCK_SIDE: i32 = 9;
const UNSEEN_ABOVE: i32 = 1 << 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TutorialAction {
    Back,
    Jump(Section),
    Start(Subject, Level),
    Locked(Level, i32),
    Learn(Material),
}

fn selection(shown: bool) -> Emphasis {
    if shown {
        Emphasis::Selected
    } else {
        Emphasis::Normal
    }
}

fn section_icon(section: Section) -> Icon {
    match section {
        Section::Weapons(category) => category_icon(category),
        Section::Vehicles => Icon::Truck,
        Section::Elements => Icon::FlaskConical,
    }
}

pub struct TutorialView<'a> {
    pub progress: &'a TutorialProgress,
    pub battle: &'a BattleView,
    pub notice: Option<&'a str>,
    pub notice_row: i32,
    pub area: (i32, i32),
    pub offset: i32,
    pub pinned: Option<usize>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TutorialDrawn {
    pub action: Option<TutorialAction>,
    pub focused: Option<ViewRect>,
}

pub struct PanelView<'a> {
    pub title: &'a str,
    pub status: &'a str,
    pub short: &'a str,
    pub starred_short: bool,
    pub stars: u8,
    pub objective: &'a str,
    pub icon: Icon,
    pub emblem: Emblem,
    pub progress: Option<(u32, u32)>,
    pub gauge: bool,
    pub step: usize,
    pub steps: usize,
    pub flash: bool,
    pub hint_open: bool,
    pub hint_cap: Option<&'a Cap>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelPress {
    Pause,
    Hint,
}

pub struct MarkView<'a> {
    pub marks: &'a [Mark],
    pub labels: &'a [ViewRect],
    pub arrows: &'a [TargetArrow],
    pub spots: &'a [(IRect, ViewRect)],
    pub camera: &'a Camera,
    pub screen: (i32, i32),
    pub origin: (i32, i32),
    pub area: ViewRect,
    pub panel: ViewRect,
    pub clock: f32,
    pub animated: bool,
    pub scale: i32,
}

fn inset(rect: &ViewRect, by: i32) -> ViewRect {
    ViewRect {
        x: rect.x + by,
        y: rect.y + by,
        w: (rect.w - 2 * by).max(0),
        h: (rect.h - 2 * by).max(0),
    }
}

impl UiResources {
    fn block(&self, d: &mut impl RaylibDraw, rect: &ViewRect, tint: Rgba) {
        d.draw_rectangle(rect.x, rect.y, rect.w, rect.h, self.tint(tint));
    }

    pub(crate) fn frame_of(
        &self,
        d: &mut impl RaylibDraw,
        rect: &ViewRect,
        thickness: i32,
        tint: Rgba,
    ) {
        let side = |x, y, w, h| ViewRect { x, y, w, h };
        let tall = rect.h - 2 * thickness;
        self.block(d, &side(rect.x, rect.y, rect.w, thickness), tint);
        let bottom = rect.y + rect.h - thickness;
        self.block(d, &side(rect.x, bottom, rect.w, thickness), tint);
        self.block(d, &side(rect.x, rect.y + thickness, thickness, tall), tint);
        let right = rect.x + rect.w - thickness;
        self.block(d, &side(right, rect.y + thickness, thickness, tall), tint);
    }

    pub(crate) fn draw_mission_wind(
        &self,
        d: &mut impl RaylibDraw,
        wind: &WindBox,
        strength: f32,
        scale: i32,
    ) {
        self.draw_card(d, &wind.frame);
        let at = (wind.label.x, wind.label.y);
        self.draw_text(d, tr(WIND_LABEL), at, scale, theme().text);
        draw_wind_bar(d, &wind.gauge, strength, scale);
    }

    pub fn draw_mission_panel(
        &self,
        d: &mut impl RaylibDraw,
        panel: &MissionPanel,
        view: &PanelView,
        battle: &BattleView,
        scale: i32,
    ) -> Option<PanelPress> {
        let colors = theme();
        self.draw_card(d, &panel.frame);
        if view.flash {
            self.frame_of(d, &panel.frame, border(scale), colors.accent);
        }
        self.draw_emblem(
            d,
            view.emblem,
            &panel.portrait,
            battle,
            scale,
            PORTRAIT_ALPHA,
        );
        if let Some(title) = &panel.title {
            self.draw_label(d, view.title, title, scale, colors.accent);
        }
        if let Some(status) = &panel.status {
            self.draw_status(d, view, (status, panel), scale);
        }
        if let Some(rect) = &panel.stars {
            self.draw_stars(d, (rect.x + rect.w / 2, rect.y), view.stars, scale);
        }
        let icon = panel.icon;
        let middle = (
            icon.x as f32 + icon.w as f32 / 2.0,
            icon.y as f32 + icon.h as f32 / 2.0,
        );
        self.draw_glyph_sized(d, middle, icon.h as f32, view.icon, colors.text);
        self.draw_objective(d, view.objective, &panel.objective, scale);
        if let Some(rect) = &panel.progress
            && let Some((done, wanted)) = view.progress
        {
            if view.gauge {
                self.draw_gauge(d, rect, done, wanted, scale);
            } else {
                let text = counter_text(done, wanted);
                self.draw_centered(d, &text, rect, scale, colors.text);
            }
        }
        for (index, pip) in panel.pips.iter().enumerate() {
            match index.cmp(&view.step) {
                std::cmp::Ordering::Less => self.block(d, pip, colors.accent),
                std::cmp::Ordering::Equal => self.block(d, pip, colors.text),
                std::cmp::Ordering::Greater => self.frame_of(d, pip, scale, colors.text_dim),
            }
        }
        if let Some((rect, cap)) = panel.bulb_cap.zip(view.hint_cap) {
            self.draw_cap(d, cap, &rect, scale);
        }
        let asked = panel
            .bulb
            .is_some_and(|bulb| self.icon_button(d, &bulb, Icon::Lightbulb, view.hint_open, scale));
        let paused = panel
            .pause
            .zip(panel.pause_tap)
            .is_some_and(|(face, tap)| self.icon_button_within(d, &face, &tap, Icon::Pause));
        if paused {
            Some(PanelPress::Pause)
        } else {
            asked.then_some(PanelPress::Hint)
        }
    }

    fn draw_status(
        &self,
        d: &mut impl RaylibDraw,
        view: &PanelView,
        (rect, panel): (&ViewRect, &MissionPanel),
        scale: i32,
    ) {
        let (text, star) = panel.status_shown(view.status, view.short, view.starred_short);
        let lead = if star { SHORT_STAR * scale } else { 0 };
        let width = self.text_width(text, scale).min(rect.w - lead);
        let room = ViewRect {
            x: rect.x + rect.w - width,
            w: width,
            ..*rect
        };
        if lead > 0 {
            let top = rect.y + (rect.h - STAR_SIDE * scale) / 2;
            self.draw_star(d, (room.x - lead, top), true, scale);
        }
        self.draw_label(d, text, &room, scale, theme().text_dim);
    }

    pub fn draw_hint_bubble(&self, d: &mut impl RaylibDraw, bubble: &HintBubble, scale: i32) {
        let colors = theme();
        self.draw_card(d, &bubble.frame);
        self.draw_label(d, tr(HINT_TITLE), &bubble.title, scale, colors.accent);
        let row = bubble.text.h / bubble.lines.len().max(1) as i32;
        for (index, line) in bubble.lines.iter().enumerate() {
            let y = bubble.text.y + index as i32 * row + (row - self.text_size(scale)) / 2;
            self.draw_text(d, line, (bubble.text.x, y), scale, colors.text);
        }
    }

    fn draw_objective(&self, d: &mut impl RaylibDraw, text: &str, rect: &ViewRect, scale: i32) {
        let size = self.text_size(scale);
        let lines = (rect.h / size).clamp(1, 3);
        let fitted = fit_text(text, rect.w, lines as usize, |part| {
            self.text_width(part, scale)
        });
        let line = rect.h / fitted.line_count().max(lines as usize) as i32;
        let top = rect.y + (rect.h - line * fitted.line_count() as i32) / 2;
        for (index, part) in fitted.lines().enumerate() {
            let y = top + index as i32 * line + (line - size) / 2;
            self.draw_text(d, part, (rect.x, y), scale, theme().text);
        }
    }

    fn draw_gauge(
        &self,
        d: &mut impl RaylibDraw,
        rect: &ViewRect,
        done: u32,
        wanted: u32,
        scale: i32,
    ) {
        let colors = theme();
        let track = inset(rect, 2 * scale);
        self.block(d, &track, colors.button);
        let filled = i64::from(track.w) * i64::from(done.min(wanted)) / i64::from(wanted.max(1));
        let fill = ViewRect {
            w: filled as i32,
            ..track
        };
        self.block(d, &fill, colors.accent);
    }

    pub fn text_metrics<'a>(
        &self,
        scale: i32,
        measure: &'a dyn Fn(&str) -> i32,
    ) -> TextMetrics<'a> {
        TextMetrics {
            scale,
            line: self.text_size(scale),
            measure,
        }
    }

    pub fn draw_hints(
        &self,
        d: &mut impl RaylibDraw,
        hints: &[Hint],
        chips: &[HintChip],
        alpha: f32,
        scale: i32,
    ) {
        self.alpha.set(alpha);
        let size = self.text_size(scale);
        for (hint, chip) in hints.iter().zip(chips) {
            self.draw_card(d, &chip.frame);
            for (cap, rect) in hint.caps.iter().zip(&chip.caps) {
                self.draw_cap(d, cap, rect, scale);
            }
            let fitted = self.fit_label(hint.label, chip.label.w, scale);
            let top = chip.label.y + (chip.label.h - size * fitted.line_count() as i32) / 2;
            for (index, line) in fitted.lines().enumerate() {
                let at = (chip.label.x, top + index as i32 * size);
                self.draw_text(d, line, at, scale, theme().text);
            }
        }
        self.alpha.set(1.0);
    }

    pub fn draw_sentence(
        &self,
        d: &mut impl RaylibDraw,
        hint: &Hint,
        said: &Sentence,
        chip: &HintChip,
        (alpha, scale): (f32, i32),
    ) {
        self.alpha.set(alpha);
        let size = self.text_size(scale);
        let x = chip.frame.x + (chip.frame.w - said.size.0) / 2;
        let y = chip.label.y + (chip.label.h - said.size.1) / 2;
        self.draw_card(d, &chip.frame);
        for (cap, rect) in hint.caps.iter().zip(&said.caps) {
            self.draw_cap(d, cap, &rect.shifted(x, y), scale);
        }
        for (text, rect) in &said.runs {
            let at = (x + rect.x, y + rect.y + (rect.h - size) / 2);
            self.draw_text(d, text, at, scale, theme().text);
        }
        self.alpha.set(1.0);
    }

    fn draw_cap(&self, d: &mut impl RaylibDraw, cap: &Cap, rect: &ViewRect, scale: i32) {
        let colors = theme();
        match cap {
            Cap::Icon(icon @ (Icon::MouseLeft | Icon::Pointer)) => {
                self.draw_glyph(d, rect, *icon, colors.text, scale);
            }
            Cap::Icon(icon) => {
                self.draw_key(d, rect, scale);
                self.draw_glyph(d, rect, *icon, colors.text, scale);
            }
            Cap::Text(text) => {
                self.draw_key(d, rect, scale);
                self.draw_centered(d, text, rect, scale, colors.text);
            }
            Cap::Dpad(state) => self.draw_cross(d, *state, rect, scale),
            Cap::Button(control) => self.draw_face_cap(d, *control, rect, scale),
        }
    }

    fn draw_key(&self, d: &mut impl RaylibDraw, rect: &ViewRect, scale: i32) {
        let colors = theme();
        self.block(d, rect, colors.text_dim);
        let face = ViewRect {
            x: rect.x + scale,
            y: rect.y + scale,
            w: rect.w - 2 * scale,
            h: rect.h - 3 * scale,
        };
        self.block(d, &face, colors.button);
    }

    fn draw_cross(&self, d: &mut impl RaylibDraw, state: DpadState, rect: &ViewRect, scale: i32) {
        let colors = theme();
        let arm = |x, y, w, h| ViewRect {
            x: rect.x + x * scale,
            y: rect.y + y * scale,
            w: w * scale,
            h: h * scale,
        };
        self.block(d, &arm(6, 6, 5, 5), colors.button);
        for (lit, rect) in [
            (state.up, arm(6, 0, 5, 6)),
            (state.down, arm(6, 11, 5, 6)),
            (state.left, arm(0, 6, 6, 5)),
            (state.right, arm(11, 6, 6, 5)),
        ] {
            let fill = if lit { colors.accent } else { colors.button };
            self.block(d, &rect, fill);
            if !lit {
                self.frame_of(d, &rect, scale, colors.text_dim);
            }
        }
    }

    fn draw_face_cap(
        &self,
        d: &mut impl RaylibDraw,
        control: PadControl,
        rect: &ViewRect,
        scale: i32,
    ) {
        let colors = theme();
        let center = Vector2::new(
            rect.x as f32 + rect.w as f32 / 2.0,
            rect.y as f32 + rect.h as f32 / 2.0,
        );
        let radius = rect.h as f32 / 2.0;
        d.draw_circle_v(center, radius, self.tint(colors.text_dim));
        d.draw_circle_v(center, radius - scale as f32, self.tint(colors.button));
        if control == PadControl::Fuse {
            let side = MARK_ICON * scale / 2;
            let slot = ViewRect {
                x: rect.x + (rect.w - side) / 2,
                y: rect.y + (rect.h - side) / 2,
                w: side,
                h: side,
            };
            self.draw_glyph(d, &slot, Icon::Timer, colors.text, (scale / 2).max(1));
            return;
        }
        let tint = faded(colors.text, self.alpha.get());
        let stroke = 1.5 * scale as f32;
        draw_symbol(d, control, center, radius * 0.4, stroke, tint);
    }

    pub fn draw_marks(&self, d: &mut impl RaylibDraw, view: &MarkView) {
        let colors = theme();
        let scale = view.scale;
        let clock = if view.animated { view.clock } else { 0.0 };
        let bob = ((clock * BOB_SPEED).sin() * (BOB * scale) as f32).round() as i32;
        let taken = [view.panel];
        for mark in view.marks {
            let rect = mark_rect(view.camera, view.screen, mark.area, 0)
                .shifted(view.origin.0, view.origin.1);
            let (icon, tint) = match mark.kind {
                MarkKind::Target => (Icon::Target, colors.danger),
                MarkKind::Zone => (Icon::Flag, colors.accent),
                MarkKind::Work => (Icon::Crosshair, colors.text),
                MarkKind::Brush => (Icon::Paintbrush, colors.accent),
                MarkKind::Blast => (Icon::Bomb, colors.accent),
            };
            let center = (rect.x + rect.w / 2, rect.y + rect.h / 2);
            let card_side = ARROW_CARD * scale;
            if mark.kind == MarkKind::Target {
                continue;
            }
            if let Some((card, chevron)) = edge_arrow(&view.area, &view.panel, center, card_side) {
                self.draw_card(d, &card);
                self.draw_glyph(d, &card, chevron, tint, scale);
                continue;
            }
            self.draw_dashes(d, &rect, view.labels, (scale, clock), tint);
            let spot = view
                .spots
                .iter()
                .find(|(area, _)| *area == mark.area)
                .map(|(_, spot)| spot.shifted(view.origin.0, view.origin.1))
                .unwrap_or_else(|| mark_spot(&rect, view.labels, &taken, &view.area, scale));
            self.draw_glyph(d, &spot, icon, tint, scale);
        }
        for arrow in view.arrows {
            self.draw_target_arrow(d, arrow, bob, scale);
        }
    }

    pub(crate) fn draw_target_arrow(
        &self,
        d: &mut impl RaylibDraw,
        arrow: &TargetArrow,
        bob: i32,
        scale: i32,
    ) {
        let tint = self.tint(Rgba::hex(0xffffff));
        let (disc, tips) = &self.arrow;
        let tip = &tips[arrow.pointing as usize];
        for (sprite, rect) in [(disc, arrow.disc(scale)), (tip, arrow.tip(scale))] {
            sprite.draw(d, bounds(&rect.shifted(0, bob)), false, tint);
        }
    }

    pub(crate) fn draw_corners(
        &self,
        d: &mut impl RaylibDraw,
        rect: &ViewRect,
        scale: i32,
        tint: Rgba,
    ) {
        let long = (CORNER * scale).min(rect.w / 3).max(scale);
        let thick = border(scale);
        let bar = |x, y, w, h| ViewRect { x, y, w, h };
        for (x, along) in [
            (rect.x, rect.x),
            (rect.x + rect.w - thick, rect.x + rect.w - long),
        ] {
            for (y, down) in [
                (rect.y, rect.y),
                (rect.y + rect.h - thick, rect.y + rect.h - long),
            ] {
                self.block(d, &bar(along, y, long, thick), tint);
                self.block(d, &bar(x, down, thick, long), tint);
            }
        }
    }

    fn draw_dashes(
        &self,
        d: &mut impl RaylibDraw,
        rect: &ViewRect,
        numbers: &[ViewRect],
        (scale, clock): (i32, f32),
        tint: Rgba,
    ) {
        let dash = DASH * scale;
        let period = 2 * dash;
        let shift = (clock * DASH_SPEED * scale as f32) as i32 % period;
        let thick = scale;
        let along = |length: i32| {
            (0..=length / period + 1).filter_map(move |index| {
                let start = shift - period + index * period;
                let (from, to) = (start.max(0), (start + dash).min(length));
                (to > from).then_some((from, to - from))
            })
        };
        let drawn = |dash: ViewRect| {
            (!numbers.iter().any(|number| number.intersects(&dash))).then_some(dash)
        };
        for (from, long) in along(rect.w) {
            for y in [rect.y, rect.y + rect.h - thick] {
                let dash = ViewRect {
                    x: rect.x + from,
                    y,
                    w: long,
                    h: thick,
                };
                if let Some(dash) = drawn(dash) {
                    self.block(d, &dash, tint);
                }
            }
        }
        for (from, long) in along(rect.h) {
            for x in [rect.x, rect.x + rect.w - thick] {
                let dash = ViewRect {
                    x,
                    y: rect.y + from,
                    w: thick,
                    h: long,
                };
                if let Some(dash) = drawn(dash) {
                    self.block(d, &dash, tint);
                }
            }
        }
    }

    pub fn fitted_end_card(
        &self,
        area: &ViewRect,
        metrics: &MenuMetrics,
        content: &EndContent,
    ) -> EndCard {
        let scale = metrics.scale;
        let starred = content.stars.is_some();
        let mut card = end_card(area, metrics, 1, starred, 0);
        let note_lines = if self.text_width(&content.note, scale) > card.note.w {
            2
        } else {
            1
        };
        let hint_rows = content.hint.map_or(0, |hint| {
            let measure = |line: &str| self.text_width(line, scale);
            hint_lines(hint, card.title.w, most_hint_lines(area), &measure).len()
        });
        card = end_card(area, metrics, note_lines, starred, hint_rows);
        let margin = 2 * metrics.text_pad() * scale;
        match content.others[..] {
            [first, second] => card.share_others(
                [first, second].map(|button| self.text_width(button.label, scale) + margin),
            ),
            _ => card.span_single_other(),
        }
        card
    }

    pub fn draw_emblem(
        &self,
        d: &mut impl RaylibDraw,
        emblem: Emblem,
        rect: &ViewRect,
        battle: &BattleView,
        scale: i32,
        alpha: f32,
    ) {
        match emblem {
            Emblem::Weapon(weapon) => battle.draw_card(d, weapon, rect, None, alpha),
            Emblem::Vehicle(kind) => {
                let (width, height) = kind.size();
                let zoom =
                    (rect.w as f32 / (width + 8) as f32).min(rect.h as f32 / (height + 4) as f32);
                let origin = (
                    rect.x + (rect.w - (width as f32 * zoom) as i32) / 2,
                    rect.y + (rect.h - (height as f32 * zoom) as i32) / 2,
                );
                battle.draw_dropped_vehicle(d, kind, origin, zoom);
            }
            Emblem::Element(element) => self.draw_sample(d, element, rect, alpha),
            Emblem::Tool(icon) => self.draw_glyph(d, rect, icon, theme().text, scale),
        }
    }

    pub fn draw_sample(
        &self,
        d: &mut impl RaylibDraw,
        element: Material,
        rect: &ViewRect,
        alpha: f32,
    ) {
        let Some((_, sprite)) = self.samples.iter().find(|(kind, _)| *kind == element) else {
            return;
        };
        let tint = Color::new(255, 255, 255, (alpha.clamp(0.0, 1.0) * 255.0) as u8);
        sprite.draw(d, bounds(rect), false, tint);
    }

    pub fn draw_end_card(
        &mut self,
        d: &mut impl RaylibDraw,
        card: &EndCard,
        content: &EndContent,
        (emblem, battle): (Emblem, &BattleView),
        scale: i32,
    ) -> Option<EndAction> {
        let colors = theme();
        self.update_text_size(d, scale);
        let rise = self.begin_row(d, 0, scale);
        let lifted = |rect: &ViewRect| rect.shifted(0, rise);
        self.draw_card(d, &lifted(&card.frame));
        let tint = if content.won {
            colors.accent
        } else {
            colors.danger
        };
        let double = self.text_width(content.title, scale * 2);
        let titled = title_scale(double, card.title.w, scale);
        self.draw_title(d, content.title, &lifted(&card.title), titled, tint);
        if let Some((rect, earned)) = card.stars.zip(content.stars) {
            let rect = lifted(&rect);
            self.draw_stars(d, (rect.x + rect.w / 2, rect.y), earned, 2 * scale);
        }
        self.draw_emblem(
            d,
            emblem,
            &lifted(&card.portrait),
            battle,
            scale,
            self.alpha.get(),
        );
        self.draw_label(d, content.name, &lifted(&card.name), scale, colors.text);
        self.draw_label(
            d,
            &content.note,
            &lifted(&card.note),
            scale,
            colors.text_dim,
        );
        if let Some((rect, hint)) = card.hint.zip(content.hint) {
            let rect = lifted(&rect);
            let lines = {
                let measure = |line: &str| self.text_width(line, scale);
                let most = (rect.h / self.text_size(scale)).max(1) as usize;
                hint_lines(hint, rect.w, most, &measure)
            };
            let row = rect.h / lines.len().max(1) as i32;
            for (index, line) in lines.iter().enumerate() {
                let y = rect.y + index as i32 * row;
                self.draw_text(d, line, (rect.x, y), scale, colors.accent);
            }
        }
        let others = card.others.iter().zip(content.others.iter().copied());
        let metrics = self.metrics(scale);
        let iconed = |(rect, button): (&ViewRect, EndButton)| {
            self.text_width(button.label, scale) <= iconed_room(rect, &metrics)
        };
        let primary = iconed((&card.primary, content.primary));
        let paired = others.clone().all(iconed);
        let buttons = std::iter::once((&card.primary, content.primary, Emphasis::Primary))
            .chain(others.map(|(rect, button)| (rect, button, Emphasis::Normal)));
        let mut chosen = None;
        for (index, (rect, button, emphasis)) in buttons.enumerate() {
            let shown = if index == 0 { primary } else { paired };
            let face = (button.label, shown.then_some(button.icon));
            if self.press(d, bounds(&lifted(rect)), face, emphasis, true) {
                chosen = Some(button.action);
            }
        }
        self.end_reveal(d);
        chosen
    }

    pub fn draw_tutorial(
        &mut self,
        d: &mut impl RaylibDraw,
        layout: &TutorialLayout,
        view: &TutorialView,
    ) -> TutorialDrawn {
        let scale = layout.scale;
        self.update_text_size(d, scale);
        let rise = self.begin_row(d, 0, scale);
        let layout = layout.clone().shifted(0, rise);
        let mut drawn = TutorialDrawn::default();
        let back = MenuButton::new(tr("Retour")).icon(Icon::ArrowLeft);
        if self.menu_button(d, &layout.back, &back) {
            drawn.action = Some(TutorialAction::Back);
        }
        let size = self.title_size(view.area, scale);
        if self.text_width(tr("Tutoriel"), size) <= layout.title.w {
            self.draw_title_plate(d, tr("Tutoriel"), &layout.title, size, theme().accent);
        }
        self.draw_count(d, &layout.count, view.progress.star_count(), scale);
        let limit = layout.frame().limit();
        let current = layout.marked_section(view.offset, limit, view.pinned);
        for (rect, section) in layout.sections.iter().zip(Section::all()) {
            let name = if layout.named {
                tr(section.name_fr())
            } else {
                ""
            };
            let face = (name, Some(section_icon(section)));
            if self.press(d, bounds(rect), face, selection(section == current), true) {
                drawn.action = Some(TutorialAction::Jump(section));
            }
        }
        let height = 2 * self.text_size(scale) + 8 * scale;
        let notice = view.notice.map(|text| {
            let frame = notice_frame(&layout.view, view.notice_row, height, 4 * scale);
            (text, frame)
        });
        let banded = notice.as_ref().map(|(_, frame)| frame);
        let window = list_window(&layout.view, banded, 4 * scale);
        self.draw_page_list(d, (&layout, window), view, &mut drawn);
        self.draw_page_bar(d, &layout.frame(), view.offset);
        if let Some((text, frame)) = notice {
            self.draw_page_notice(d, text, &frame, scale);
        }
        self.end_reveal(d);
        drawn
    }

    fn draw_page_list(
        &self,
        d: &mut impl RaylibDraw,
        (layout, window): (&TutorialLayout, ViewRect),
        view: &TutorialView,
        drawn: &mut TutorialDrawn,
    ) {
        let scale = layout.scale;
        self.clip.set(Some(window));
        let mut list = d.begin_scissor_mode(window.x, window.y, window.w, window.h);
        let placed = |rect: ViewRect| layout.placed(rect, view.offset);
        if let Some(card) = &layout.resume {
            self.draw_resume(&mut list, card, placed, view, drawn, (window, scale));
        }
        for block in &layout.blocks {
            let heading = placed(block.heading);
            if heading.intersects(&window) {
                self.draw_heading(&mut list, block.section, &heading, view, scale);
            }
            for card in &block.cards {
                self.focused_at.set(None);
                let frame = placed(card.frame);
                let action = if frame.intersects(&window) {
                    self.draw_entry(&mut list, card, placed, view, scale)
                } else {
                    self.claim_unseen_entry(card, placed, &window);
                    None
                };
                drawn.action = action.or(drawn.action);
                if self.focused_at.get().is_some() {
                    drawn.focused = Some(card.frame);
                }
            }
        }
        self.clip.set(None);
    }

    fn claim_unseen(&self, rect: ViewRect, window: &ViewRect) {
        let above = rect.y + rect.h <= window.y;
        let parked = if above {
            rect.shifted(0, -UNSEEN_ABOVE)
        } else {
            rect
        };
        if self.nav_zone(bounds(&parked)).0 {
            self.focused_at.set(Some(parked));
        }
    }

    fn claim_unseen_entry(
        &self,
        card: &EntryCard,
        placed: impl Fn(ViewRect) -> ViewRect,
        window: &ViewRect,
    ) {
        match card.tail {
            CardTail::Levels(buttons) => {
                for button in buttons {
                    self.claim_unseen(placed(button), window);
                }
            }
            CardTail::Learned(_) => self.claim_unseen(placed(card.frame), window),
        }
    }

    fn draw_resume(
        &self,
        d: &mut impl RaylibDraw,
        card: &ResumeCard,
        placed: impl Fn(ViewRect) -> ViewRect,
        view: &TutorialView,
        drawn: &mut TutorialDrawn,
        (window, scale): (ViewRect, i32),
    ) {
        self.focused_at.set(None);
        let frame = placed(card.frame);
        if frame.intersects(&window) {
            let colors = theme();
            self.draw_card(d, &frame);
            let emblem = Emblem::from(card.subject);
            let icon = placed(card.icon);
            self.draw_emblem(d, emblem, &icon, view.battle, scale, self.alpha.get());
            let name = subject_name(card.subject);
            self.draw_label(d, name, &placed(card.name), scale, colors.text);
            let level = tr(card.level.name_fr());
            self.draw_label(d, level, &placed(card.level_line), scale, colors.text_dim);
            let face = (tr("Jouer"), Some(Icon::Play));
            let play = bounds(&placed(card.play));
            if self.press(d, play, face, Emphasis::Primary, true) {
                drawn.action = Some(TutorialAction::Start(card.subject, card.level));
            }
        } else {
            self.claim_unseen(placed(card.play), &window);
        }
        if self.focused_at.get().is_some() {
            drawn.focused = Some(card.frame);
        }
    }

    fn draw_heading(
        &self,
        d: &mut impl RaylibDraw,
        section: Section,
        rect: &ViewRect,
        view: &TutorialView,
        scale: i32,
    ) {
        let colors = theme();
        let slot = ViewRect {
            w: MARK_ICON * scale,
            ..*rect
        };
        self.draw_glyph(d, &slot, section_icon(section), colors.accent, scale);
        let (earned, total) = section.stars(view.progress);
        let count = format!("{earned}/{total}");
        let counted = self.text_width(&count, scale);
        let right = rect.x + rect.w - counted;
        let name = ViewRect {
            x: slot.x + slot.w + 2 * scale,
            w: right - slot.x - slot.w - (STAR_SIDE + 6) * scale,
            ..*rect
        };
        self.draw_label(d, tr(section.name_fr()), &name, scale, colors.text);
        let top = rect.y + (rect.h - STAR_SIDE * scale) / 2;
        let star = (right - (STAR_SIDE + 2) * scale, top);
        self.draw_star(d, star, true, scale);
        let count_rect = ViewRect {
            x: right,
            w: counted,
            ..*rect
        };
        self.draw_label(d, &count, &count_rect, scale, colors.text);
    }

    fn draw_star(&self, d: &mut impl RaylibDraw, (x, y): (i32, i32), full: bool, scale: i32) {
        let sprite = &self.stars[usize::from(!full)];
        let at = Vector2::new(x as f32, y as f32);
        sprite.draw_scaled(d, at, scale as f32, self.tint(Rgba::hex(0xffffff)));
    }

    pub fn draw_stars(
        &self,
        d: &mut impl RaylibDraw,
        (middle, top): (i32, i32),
        earned: u8,
        scale: i32,
    ) {
        let step = (STAR_SIDE + STAR_GAP) * scale;
        let left = middle - (3 * step - STAR_GAP * scale) / 2;
        for index in 0..MAX_STARS {
            let at = (left + i32::from(index) * step, top);
            self.draw_star(d, at, index < earned, scale);
        }
    }

    fn draw_entry(
        &self,
        d: &mut impl RaylibDraw,
        card: &EntryCard,
        placed: impl Fn(ViewRect) -> ViewRect,
        view: &TutorialView,
        scale: i32,
    ) -> Option<TutorialAction> {
        let frame = placed(card.frame);
        let icon = placed(card.icon);
        let name = placed(card.name);
        match (card.entry, card.tail) {
            (Entry::Subject(subject), CardTail::Levels(buttons)) => {
                self.draw_card(d, &frame);
                let emblem = Emblem::from(subject);
                self.draw_emblem(d, emblem, &icon, view.battle, scale, self.alpha.get());
                self.draw_label(d, subject_name(subject), &name, scale, theme().text);
                let mut chosen = None;
                for (rect, level) in buttons.into_iter().zip(Level::ALL) {
                    let rect = placed(rect);
                    let action = self.draw_level(d, &rect, subject, level, view, scale);
                    chosen = action.or(chosen);
                }
                chosen
            }
            (Entry::Element(element), CardTail::Learned(mark)) => {
                let (clicked, _, tint) =
                    self.pressed_box(d, bounds(&frame), Emphasis::Normal, true);
                self.draw_sample(d, element, &icon, self.alpha.get());
                let label =
                    fitted_material_label(element, name.w, |text| self.text_width(text, scale));
                self.draw_label(d, label, &name, scale, tint);
                if view.progress.is_learned(element) {
                    self.draw_glyph(d, &placed(mark), Icon::Check, theme().accent, scale);
                }
                clicked.then_some(TutorialAction::Learn(element))
            }
            _ => None,
        }
    }

    fn draw_level(
        &self,
        d: &mut impl RaylibDraw,
        rect: &ViewRect,
        subject: Subject,
        level: Level,
        view: &TutorialView,
        scale: i32,
    ) -> Option<TutorialAction> {
        let open = view.progress.is_open(subject, level);
        let (clicked, body, tint) = if open {
            self.pressed_box(d, bounds(rect), Emphasis::Normal, true)
        } else {
            self.dimmed_box(d, bounds(rect))
        };
        let size = self.text_size(scale);
        let under = if open { STAR_SIDE } else { LOCK_SIDE };
        let top = body.y + (body.h - size - (under + 1) * scale) / 2;
        let label = ViewRect {
            y: top,
            h: size,
            ..body
        };
        self.draw_centered(d, tr(level.name_fr()), &label, scale, tint);
        let middle = body.x + body.w / 2;
        let below = top + size + scale;
        if open {
            let earned = view.progress.stars(subject, level);
            self.draw_stars(d, (middle, below), earned, scale);
        } else {
            let side = (LOCK_SIDE * scale) as f32;
            let center = (middle as f32, below as f32 + side / 2.0);
            self.draw_glyph_sized(d, center, side, Icon::Lock, theme().text_dim);
        }
        let before = Level::ALL[..level as usize].last().copied();
        match (clicked, open, before) {
            (false, ..) => None,
            (true, false, Some(before)) => {
                Some(TutorialAction::Locked(before, rect.y + rect.h / 2))
            }
            (true, ..) => Some(TutorialAction::Start(subject, level)),
        }
    }

    fn draw_page_bar(&self, d: &mut impl RaylibDraw, frame: &PageFrame, offset: i32) {
        if !frame.scrolls() {
            return;
        }
        let colors = theme();
        self.block(d, &frame.bar, colors.button);
        self.block(d, &frame.thumb(offset), colors.accent);
    }

    fn draw_page_notice(&self, d: &mut impl RaylibDraw, notice: &str, card: &ViewRect, scale: i32) {
        self.draw_card(d, card);
        self.draw_label(d, notice, &inset(card, 4 * scale), scale, theme().text);
    }

    fn draw_count(
        &self,
        d: &mut impl RaylibDraw,
        rect: &ViewRect,
        (done, total): (usize, usize),
        scale: i32,
    ) {
        let colors = theme();
        self.draw_card(d, rect);
        let slot = ViewRect {
            x: rect.x + 3 * scale,
            w: MARK_ICON * scale,
            ..*rect
        };
        self.draw_glyph(d, &slot, Icon::Star, colors.accent, scale);
        let text = format!("{done} / {total}");
        let room = ViewRect {
            x: slot.x + slot.w,
            w: rect.x + rect.w - slot.x - slot.w,
            ..*rect
        };
        self.draw_centered(d, &text, &room, scale, colors.text);
    }
}
