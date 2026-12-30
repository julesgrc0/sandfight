use super::*;
use crate::battle_view::{BattleView, category_icon};
use crate::camera::Camera;
use crate::hints::{Cap, Hint};
use crate::layout::fitted_material_label;
use crate::level_picker::{PickerLayout, constraints, level_squares};
use crate::mission_framing::TextMetrics;
use crate::mission_layout::{
    BOB, EndCard, HintChip, MARK_GAP, MARK_ICON, MARK_MARGIN, MissionPanel, counter_text,
    edge_arrow, end_card, iconed_room, mark_rect, mark_slot, shared_frames, target_frame,
    title_scale,
};
use crate::touch::{DpadState, PadControl};
use crate::touch_view::draw_symbol;
use crate::tutorial::{
    Emblem, EndAction, EndButton, EndContent, MISSIONS, TutorialProgress, VEHICLES, lessons,
    vehicle_name,
};
use crate::tutorial_layout::{CardFace, Shelf, TutorialLayout, TutorialTab, page_face};
use sf_game::WeaponCategory;
use sf_game::tutorial::{Level, Mark, MarkKind, Mission, Subject};
use sf_lang::tr;
use sf_sim::Material;

const PORTRAIT_ALPHA: f32 = 1.0;
const CORNER: i32 = 5;
const DASH: i32 = 4;
const DASH_SPEED: f32 = 16.0;
const BOB_SPEED: f32 = 4.0;
const ARROW_CARD: i32 = 20;
const SPRITE: i32 = 24;
const SMALL_SPRITE: i32 = 12;
const ROOMY_CARD: i32 = 120;
const PICKER_VEIL: Color = Color::new(0, 0, 0, 150);
pub const WEAPONS_TAB: &str = "Armes";
pub const VEHICLES_TAB: &str = "Véhicules";
pub const ELEMENTS_TAB: &str = "Bac à sable";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TutorialAction {
    Back,
    Show(TutorialTab),
    Open(Subject),
    Start(Subject, Level),
    Dismiss,
    Learn(Material),
}

fn selection(shown: bool) -> Emphasis {
    if shown {
        Emphasis::Selected
    } else {
        Emphasis::Normal
    }
}

struct PageCard {
    emblem: Emblem,
    name: &'static str,
    suggested: bool,
    done: bool,
    levels: Option<[bool; 3]>,
}

pub struct TutorialView<'a> {
    pub screen: (i32, i32),
    pub picker: Option<(Subject, PickerLayout)>,
    pub progress: &'a TutorialProgress,
    pub shown: TutorialTab,
    pub battle: &'a BattleView,
}

pub struct PanelView<'a> {
    pub title: &'a str,
    pub status: &'a str,
    pub objective: &'a str,
    pub icon: Icon,
    pub emblem: Emblem,
    pub progress: Option<(u32, u32)>,
    pub gauge: bool,
    pub step: usize,
    pub steps: usize,
    pub flash: bool,
}

pub struct MarkView<'a> {
    pub marks: &'a [Mark],
    pub labels: &'a [ViewRect],
    pub camera: &'a Camera,
    pub screen: (i32, i32),
    pub origin: (i32, i32),
    pub area: ViewRect,
    pub panel: ViewRect,
    pub pause: Option<ViewRect>,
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

    pub fn draw_mission_panel(
        &self,
        d: &mut impl RaylibDraw,
        panel: &MissionPanel,
        view: &PanelView,
        battle: &BattleView,
        scale: i32,
    ) -> bool {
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
            self.draw_label(d, view.status, status, scale, colors.text_dim);
        }
        self.draw_glyph(d, &panel.icon, view.icon, colors.text, scale);
        self.draw_objective(d, view.objective, &panel.objective, scale);
        if let Some(rect) = &panel.progress
            && let Some((done, wanted)) = view.progress
        {
            if view.gauge {
                self.draw_gauge(d, rect, done, wanted, scale);
            } else {
                let text = counter_text(done, wanted, rect.w, scale);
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
        panel
            .pause
            .is_some_and(|pause| self.icon_button(d, &pause, Icon::Pause, false, scale))
    }

    fn draw_objective(&self, d: &mut impl RaylibDraw, text: &str, rect: &ViewRect, scale: i32) {
        let size = self.text_size(scale);
        let lines = (rect.h / size).clamp(1, 2);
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
        let taken: Vec<ViewRect> = [Some(view.panel), view.pause]
            .into_iter()
            .flatten()
            .collect();
        let side = MARK_ICON * scale;
        let slot_of = |rect: &ViewRect| mark_slot(rect, &taken, &view.area, side, MARK_GAP * scale);
        let mut targets = Vec::new();
        for mark in view.marks {
            let margin = if mark.kind == MarkKind::Target {
                MARK_MARGIN
            } else {
                0
            };
            let rect = mark_rect(view.camera, view.screen, mark.area, margin)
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
            if let Some((card, chevron)) = edge_arrow(&view.area, &view.panel, center, card_side) {
                self.draw_card(d, &card);
                self.draw_glyph(d, &card, chevron, tint, scale);
                continue;
            }
            if mark.kind == MarkKind::Target {
                targets.push(target_frame(&rect, view.labels, border(scale)));
                continue;
            }
            self.draw_dashes(d, &rect, scale, clock, tint);
            self.draw_glyph(d, &slot_of(&rect), icon, tint, scale);
        }
        for frame in shared_frames(targets, side) {
            self.draw_corners(d, &frame, scale, colors.danger);
            let slot = slot_of(&frame).shifted(0, bob);
            self.draw_glyph(d, &slot, Icon::Target, colors.danger, scale);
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
        scale: i32,
        clock: f32,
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
        for (from, long) in along(rect.w) {
            for y in [rect.y, rect.y + rect.h - thick] {
                let dash = ViewRect {
                    x: rect.x + from,
                    y,
                    w: long,
                    h: thick,
                };
                self.block(d, &dash, tint);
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
                self.block(d, &dash, tint);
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
        let mut card = end_card(area, metrics, 1);
        if self.text_width(&content.note, scale) > card.note.w {
            card = end_card(area, metrics, 2);
        }
        let margin = 2 * metrics.text_pad() * scale;
        card.share_others(
            content
                .others
                .map(|button| self.text_width(button.label, scale) + margin),
        );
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
        let buttons: [(&ViewRect, EndButton, Emphasis); 3] = [
            (&card.primary, content.primary, Emphasis::Primary),
            (&card.others[0], content.others[0], Emphasis::Normal),
            (&card.others[1], content.others[1], Emphasis::Normal),
        ];
        let metrics = self.metrics(scale);
        let iconed = |(rect, button): (&ViewRect, EndButton)| {
            self.text_width(button.label, scale) <= iconed_room(rect, &metrics)
        };
        let primary = iconed((&card.primary, content.primary));
        let others = card.others.iter().zip(content.others).all(iconed);
        let mut chosen = None;
        for (index, (rect, button, emphasis)) in buttons.into_iter().enumerate() {
            let shown = if index == 0 { primary } else { others };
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
    ) -> Option<TutorialAction> {
        let scale = layout.scale;
        self.update_text_size(d, scale);
        let rise = self.begin_row(d, 0, scale);
        let layout = layout.clone().shifted(0, rise);
        let mut chosen = None;
        self.inert.set(view.picker.is_some());
        let back = MenuButton::new(tr("Retour")).icon(Icon::ArrowLeft);
        if self.menu_button(d, &layout.back, &back) {
            chosen = Some(TutorialAction::Back);
        }
        if self.text_width(tr("Tutoriel"), scale) <= layout.title.w {
            self.draw_title_plate(d, tr("Tutoriel"), &layout.title, scale, theme().accent);
        }
        self.draw_count(d, &layout.count, view.progress.page_count(), scale);
        let suggested = match view.progress.suggested() {
            Some((Subject::Weapon(weapon), _)) => weapon.category(),
            _ => WeaponCategory::Shots,
        };
        let targets = [
            TutorialTab::Weapons(suggested),
            TutorialTab::Vehicles,
            TutorialTab::Elements,
        ];
        let skipped = targets.len() - layout.pages.len();
        let compact = skipped > 0;
        for (tab, target) in layout.pages.iter().zip(targets.into_iter().skip(skipped)) {
            if self.draw_page_tab(d, tab, target, compact, view, scale) {
                chosen = Some(TutorialAction::Show(target));
            }
        }
        for (tab, category) in layout.categories.iter().zip(WeaponCategory::ALL) {
            if self.draw_category_tab(d, tab, category, view, scale) {
                chosen = Some(TutorialAction::Show(TutorialTab::Weapons(category)));
            }
        }
        for shelf in &layout.shelves {
            if let Some(subject) = self.draw_shelf(d, shelf, layout.face, view, scale) {
                chosen = Some(TutorialAction::Open(subject));
            }
        }
        for (card, kind) in layout.vehicles.iter().zip(VEHICLES) {
            let subject = Subject::Vehicle(kind);
            if self.draw_subject_card(d, card, subject, layout.face, view, scale) {
                chosen = Some(TutorialAction::Open(subject));
            }
        }
        for (card, element) in layout.elements.iter().zip(Material::paintable()) {
            if self.draw_element_card(d, card, element, layout.face, view, scale) {
                chosen = Some(TutorialAction::Learn(element));
            }
        }
        self.inert.set(false);
        self.end_reveal(d);
        if let Some((subject, picker)) = &view.picker {
            return self.draw_level_picker(d, picker, *subject, view, scale);
        }
        chosen
    }

    fn draw_level_picker(
        &self,
        d: &mut impl RaylibDraw,
        picker: &PickerLayout,
        subject: Subject,
        view: &TutorialView,
        scale: i32,
    ) -> Option<TutorialAction> {
        let colors = theme();
        d.draw_rectangle(0, 0, view.screen.0, view.screen.1, PICKER_VEIL);
        self.draw_card(d, &picker.card);
        let name = match subject {
            Subject::Weapon(weapon) => weapon.spec().name_fr,
            Subject::Vehicle(kind) => vehicle_name(kind),
        };
        self.draw_label(d, tr(name), &picker.title, scale, colors.accent);
        let mut chosen = None;
        let close = ("", Some(Icon::Close));
        if self.press(d, bounds(&picker.close), close, Emphasis::Normal, true) {
            chosen = Some(TutorialAction::Dismiss);
        }
        let suggested = view.progress.suggested_level(subject);
        for (rect, level) in picker.levels.iter().zip(Level::ALL) {
            let emphasis = if level == suggested {
                Emphasis::Primary
            } else {
                Emphasis::Normal
            };
            let (clicked, body, tint) = self.pressed_box(d, bounds(rect), emphasis, true);
            let mission = Mission::of(subject, level);
            let inner = inset(&body, 2 * scale);
            let title = ViewRect {
                h: self.text_size(scale),
                ..inner
            };
            let rest = ViewRect {
                y: title.y + title.h,
                h: inner.h - title.h,
                ..inner
            };
            self.draw_centered(d, tr(level.name_fr()), &title, scale, tint);
            let limits = constraints(mission.ammo, mission.turns, mission.wind, mission.seconds);
            self.draw_centered(d, &limits, &rest, scale, tint);
            if view.progress.is_done(subject, level) {
                self.draw_done_badge(d, &body, scale);
            }
            if clicked {
                chosen = Some(TutorialAction::Start(subject, level));
            }
        }
        chosen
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
        self.draw_glyph(d, &slot, Icon::GraduationCap, colors.accent, scale);
        let text = format!("{done} / {total}");
        let room = ViewRect {
            x: slot.x + slot.w,
            w: rect.x + rect.w - slot.x - slot.w,
            ..*rect
        };
        self.draw_centered(d, &text, &room, scale, colors.text);
    }

    fn draw_page_tab(
        &self,
        d: &mut impl RaylibDraw,
        rect: &ViewRect,
        target: TutorialTab,
        compact: bool,
        view: &TutorialView,
        scale: i32,
    ) -> bool {
        let (name, icon, done, total, shown) = match target {
            TutorialTab::Elements => (
                tr(ELEMENTS_TAB),
                Icon::FlaskConical,
                view.progress.lessons_done(),
                lessons(),
                view.shown == TutorialTab::Elements,
            ),
            TutorialTab::Vehicles => (
                tr(VEHICLES_TAB),
                Icon::Truck,
                view.progress.vehicle_levels_done(),
                VEHICLES.len() * Level::ALL.len(),
                view.shown == TutorialTab::Vehicles,
            ),
            TutorialTab::Weapons(_) => (
                tr(WEAPONS_TAB),
                Icon::Swords,
                view.progress.weapon_levels_done(),
                MISSIONS * Level::ALL.len(),
                matches!(view.shown, TutorialTab::Weapons(_)),
            ),
        };
        let metrics = self.metrics(scale);
        let plain = rect.w - 2 * metrics.text_pad() * scale;
        let (label, iconed) = if compact && self.text_width(name, scale) > plain {
            (String::new(), true)
        } else if compact {
            (name.to_string(), false)
        } else {
            page_face(
                &|text| self.text_width(text, scale),
                name,
                &format!("{done}/{total}"),
                iconed_room(rect, &metrics),
            )
        };
        let face = (label.as_str(), iconed.then_some(icon));
        self.press(d, bounds(rect), face, selection(shown), true)
    }

    fn draw_category_tab(
        &self,
        d: &mut impl RaylibDraw,
        rect: &ViewRect,
        category: WeaponCategory,
        view: &TutorialView,
        scale: i32,
    ) -> bool {
        let metrics = self.metrics(scale);
        let name = tr(category.name_fr());
        let icon = category_icon(category);
        let iconed = iconed_room(rect, &metrics);
        let plain = rect.w - 2 * metrics.text_pad() * scale;
        let count = format!(
            "{}/{}",
            view.progress.levels_done_in(category),
            category.weapons().len() * Level::ALL.len()
        );
        let (label, icon, room) = if self.text_width(name, scale) <= iconed {
            (name, Some(icon), iconed)
        } else if self.text_width(name, scale) <= plain {
            (name, None, plain)
        } else {
            ("", Some(icon), iconed)
        };
        let counted = format!("{label} {count}");
        let counted = counted.trim_start();
        let label = if self.text_width(counted, scale) <= room {
            counted
        } else {
            label
        };
        let shown = view.shown == TutorialTab::Weapons(category);
        self.press(d, bounds(rect), (label, icon), selection(shown), true)
    }

    fn draw_shelf(
        &self,
        d: &mut impl RaylibDraw,
        shelf: &Shelf,
        face: CardFace,
        view: &TutorialView,
        scale: i32,
    ) -> Option<Subject> {
        if let Some(heading) = &shelf.heading {
            let slot = ViewRect {
                w: MARK_ICON * scale,
                ..*heading
            };
            let tint = theme().accent;
            self.draw_glyph(d, &slot, category_icon(shelf.category), tint, scale);
            let name = ViewRect {
                x: slot.x + slot.w + 2 * scale,
                w: heading.w - slot.w - 2 * scale,
                ..*heading
            };
            self.draw_label(d, tr(shelf.category.name_fr()), &name, scale, theme().text);
        }
        let mut chosen = None;
        for (card, &weapon) in shelf.cards.iter().zip(shelf.category.weapons()) {
            let subject = Subject::Weapon(weapon);
            if self.draw_subject_card(d, card, subject, face, view, scale) {
                chosen = Some(subject);
            }
        }
        chosen
    }

    fn draw_subject_card(
        &self,
        d: &mut impl RaylibDraw,
        card: &ViewRect,
        subject: Subject,
        face: CardFace,
        view: &TutorialView,
        scale: i32,
    ) -> bool {
        let name = match subject {
            Subject::Weapon(weapon) => weapon.spec().name_fr,
            Subject::Vehicle(kind) => vehicle_name(kind),
        };
        let suggested = view.progress.suggested();
        let shown = PageCard {
            emblem: Emblem::from(subject),
            name: tr(name),
            suggested: suggested.is_some_and(|(next, _)| next == subject),
            done: false,
            levels: Some(Level::ALL.map(|level| view.progress.is_done(subject, level))),
        };
        self.draw_page_card(d, card, &shown, face, view.battle, scale)
    }

    fn draw_element_card(
        &self,
        d: &mut impl RaylibDraw,
        card: &ViewRect,
        element: Material,
        face: CardFace,
        view: &TutorialView,
        scale: i32,
    ) -> bool {
        let room = match face {
            CardFace::Tall => card.w - 6 * scale,
            CardFace::Wide if card.w >= ROOMY_CARD * scale => card.w - 44 * scale,
            CardFace::Wide => card.w - 28 * scale,
        };
        let shown = PageCard {
            emblem: Emblem::Element(element),
            name: fitted_material_label(element, room, |text| self.text_width(text, scale)),
            suggested: view.progress.suggested_lesson() == Some(element),
            done: view.progress.is_learned(element),
            levels: None,
        };
        self.draw_page_card(d, card, &shown, face, view.battle, scale)
    }

    fn draw_page_card(
        &self,
        d: &mut impl RaylibDraw,
        card: &ViewRect,
        shown: &PageCard,
        face: CardFace,
        battle: &BattleView,
        scale: i32,
    ) -> bool {
        let emphasis = if shown.suggested {
            Emphasis::Primary
        } else {
            Emphasis::Normal
        };
        let (clicked, body, tint) = self.pressed_box(d, bounds(card), emphasis, true);
        match face {
            CardFace::Tall => {
                let side = SPRITE * scale;
                let wide = match shown.emblem {
                    Emblem::Vehicle(_) => (body.w - 40 * scale).max(side),
                    _ => side,
                };
                let sprite = ViewRect {
                    x: body.x + (body.w - wide) / 2,
                    y: body.y + 3 * scale,
                    w: wide,
                    h: side,
                };
                self.draw_emblem(d, shown.emblem, &sprite, battle, scale, self.alpha.get());
                let under = ViewRect {
                    x: body.x + 3 * scale,
                    y: sprite.y + side,
                    w: body.w - 6 * scale,
                    h: body.y + body.h - sprite.y - side - scale,
                };
                let fitted = self.fit_label(shown.name, under.w, scale);
                self.draw_lines(d, &fitted, &under, scale, tint);
            }
            CardFace::Wide => {
                let roomy = body.w >= ROOMY_CARD * scale;
                let (side, start, taken) = if roomy {
                    (SPRITE * scale, 40 * scale, 44 * scale)
                } else {
                    (SMALL_SPRITE * scale, 22 * scale, 28 * scale)
                };
                let sprite = ViewRect {
                    x: body.x + 6 * scale,
                    y: body.y + (body.h - side) / 2,
                    w: side,
                    h: side,
                };
                self.draw_emblem(d, shown.emblem, &sprite, battle, scale, self.alpha.get());
                let beside = ViewRect {
                    x: body.x + start,
                    w: body.w - taken,
                    ..body
                };
                let fitted = self.fit_label(shown.name, beside.w, scale);
                let size = self.text_size(scale);
                let top = body.y + (body.h - size * fitted.line_count() as i32) / 2;
                for (index, line) in fitted.lines().enumerate() {
                    let at = (beside.x, top + index as i32 * size);
                    self.draw_text(d, line, at, scale, tint);
                }
            }
        }
        if shown.done {
            self.draw_done_badge(d, &body, scale);
        }
        if let Some(levels) = shown.levels {
            for (square, done) in level_squares(&body, face, scale).iter().zip(levels) {
                if done {
                    self.block(d, square, theme().accent);
                } else {
                    self.frame_of(d, square, scale, theme().text_dim);
                }
            }
        }
        clicked
    }

    fn draw_done_badge(&self, d: &mut impl RaylibDraw, card: &ViewRect, scale: i32) {
        let colors = theme();
        let icon_scale = (scale - 1).max(1);
        let side = MARK_ICON * icon_scale;
        let badge = ViewRect {
            x: card.x + card.w - side,
            y: card.y,
            w: side,
            h: side,
        };
        self.block(d, &badge, colors.accent);
        self.draw_glyph(d, &badge, Icon::Check, colors.background, icon_scale);
    }
}
