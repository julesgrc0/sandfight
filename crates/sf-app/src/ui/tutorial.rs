use super::*;
use crate::battle_view::{BattleView, category_icon};
use crate::camera::Camera;
use crate::hints::{Cap, Hint};
use crate::mission_layout::{
    ChipSize, EndCard, HintChip, MissionPanel, cap_width, edge_arrow, iconed_room,
};
use crate::touch::{DpadState, PadControl};
use crate::touch_view::draw_symbol;
use crate::tutorial::{EndAction, EndButton, EndContent, MISSIONS, TutorialProgress};
use crate::tutorial_layout::{CardFace, Shelf, TutorialLayout};
use sf_game::tutorial::{Mark, MarkKind};
use sf_game::{WeaponCategory, WeaponKind};

const PORTRAIT_ALPHA: f32 = 1.0;
const MARK_MARGIN: i32 = 2;
const CORNER: i32 = 5;
const DASH: i32 = 4;
const DASH_SPEED: f32 = 16.0;
const BOB_SPEED: f32 = 4.0;
const BOB: f32 = 2.0;
const ARROW_CARD: i32 = 20;
const MARK_ICON: i32 = 16;
const SPRITE: i32 = 24;
const SMALL_SPRITE: i32 = 12;
const ROOMY_CARD: i32 = 120;
const SHELF_SIZE: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TutorialAction {
    Back,
    Show(WeaponCategory),
    Start(WeaponKind),
}

pub struct TutorialView<'a> {
    pub progress: &'a TutorialProgress,
    pub shown: WeaponCategory,
    pub battle: &'a BattleView,
}

pub struct PanelView<'a> {
    pub title: &'a str,
    pub objective: &'a str,
    pub icon: Icon,
    pub weapon: WeaponKind,
    pub progress: Option<(u32, u32)>,
    pub gauge: bool,
    pub step: usize,
    pub steps: usize,
    pub flash: bool,
    pub pausable: bool,
}

pub struct MarkView<'a> {
    pub marks: &'a [Mark],
    pub camera: &'a Camera,
    pub screen: (i32, i32),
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

    fn frame_of(&self, d: &mut impl RaylibDraw, rect: &ViewRect, thickness: i32, tint: Rgba) {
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
        battle.draw_card(d, view.weapon, &panel.portrait, false, PORTRAIT_ALPHA);
        if let Some(title) = &panel.title {
            self.draw_label(d, view.title, title, scale, colors.accent);
        }
        self.draw_glyph(d, &panel.icon, view.icon, colors.text, scale);
        self.draw_objective(d, view.objective, &panel.objective, scale);
        if let Some(rect) = &panel.progress
            && let Some((done, wanted)) = view.progress
        {
            if view.gauge {
                self.draw_gauge(d, rect, done, wanted, scale);
            } else {
                let text = format!("{done} / {wanted}");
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
            .filter(|_| view.pausable)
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

    pub fn chip_size(&self, hint: &Hint, scale: i32, room: Option<i32>) -> ChipSize {
        let square = cap_width(0, scale);
        let caps = hint
            .caps
            .iter()
            .map(|cap| match cap {
                Cap::Text(text) => cap_width(self.text_width(text, scale), scale),
                Cap::Icon(_) | Cap::Dpad(_) | Cap::Button(_) => square,
            })
            .collect();
        let fitted = self.fit_label(hint.label, room.unwrap_or(i32::MAX), scale);
        let width = fitted
            .lines()
            .map(|line| self.text_width(line, scale))
            .max()
            .unwrap_or(0);
        ChipSize {
            caps,
            label: (width, fitted.line_count() as i32 * self.text_size(scale)),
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
        let bob = ((clock * BOB_SPEED).sin() * BOB * scale as f32).round() as i32;
        for mark in view.marks {
            let margin = if mark.kind == MarkKind::Target {
                MARK_MARGIN
            } else {
                0
            };
            let area = mark.area;
            let from = view
                .camera
                .cell_to_screen((area.min_x - margin, area.min_y - margin), view.screen);
            let to = view
                .camera
                .cell_to_screen((area.max_x + margin, area.max_y + margin), view.screen);
            let rect = ViewRect {
                x: from.0,
                y: from.1,
                w: to.0 - from.0,
                h: to.1 - from.1,
            };
            let (icon, tint) = match mark.kind {
                MarkKind::Target => (Icon::Target, colors.danger),
                MarkKind::Zone => (Icon::Flag, colors.accent),
                MarkKind::Work => (Icon::Crosshair, colors.text),
            };
            let center = (rect.x + rect.w / 2, rect.y + rect.h / 2);
            let side = ARROW_CARD * scale;
            if let Some((card, chevron)) = edge_arrow(&view.area, &view.panel, center, side) {
                self.draw_card(d, &card);
                self.draw_glyph(d, &card, chevron, tint, scale);
                continue;
            }
            if mark.kind == MarkKind::Target {
                self.draw_corners(d, &rect, scale, tint);
            } else {
                self.draw_dashes(d, &rect, scale, clock, tint);
            }
            let lift = if mark.kind == MarkKind::Target {
                bob
            } else {
                0
            };
            let slot = ViewRect {
                x: center.0 - MARK_ICON * scale / 2,
                y: rect.y - (MARK_ICON + 3) * scale + lift,
                w: MARK_ICON * scale,
                h: MARK_ICON * scale,
            };
            self.draw_glyph(d, &slot, icon, tint, scale);
        }
    }

    fn draw_corners(&self, d: &mut impl RaylibDraw, rect: &ViewRect, scale: i32, tint: Rgba) {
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

    pub fn draw_end_card(
        &mut self,
        d: &mut impl RaylibDraw,
        card: &EndCard,
        content: &EndContent,
        (weapon, battle): (WeaponKind, &BattleView),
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
        self.draw_title(d, content.title, &lifted(&card.title), scale * 2, tint);
        battle.draw_card(d, weapon, &lifted(&card.portrait), false, self.alpha.get());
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
        let back = MenuButton::new("Retour").icon(Icon::ArrowLeft);
        if self.menu_button(d, &layout.back, &back) {
            chosen = Some(TutorialAction::Back);
        }
        if self.text_width("Tutoriel", scale) <= layout.title.w {
            self.draw_title_plate(d, "Tutoriel", &layout.title, scale, theme().accent);
        }
        self.draw_count(d, &layout.count, view.progress.done(), scale);
        for (tab, category) in layout.tabs.iter().zip(WeaponCategory::ALL) {
            if self.draw_category_tab(d, tab, category, view, scale) {
                chosen = Some(TutorialAction::Show(category));
            }
        }
        for shelf in &layout.shelves {
            if let Some(weapon) = self.draw_shelf(d, shelf, layout.face, view, scale) {
                chosen = Some(TutorialAction::Start(weapon));
            }
        }
        self.end_reveal(d);
        chosen
    }

    fn draw_count(&self, d: &mut impl RaylibDraw, rect: &ViewRect, done: usize, scale: i32) {
        let colors = theme();
        self.draw_card(d, rect);
        let slot = ViewRect {
            x: rect.x + 3 * scale,
            w: MARK_ICON * scale,
            ..*rect
        };
        self.draw_glyph(d, &slot, Icon::GraduationCap, colors.accent, scale);
        let text = format!("{done} / {MISSIONS}");
        let room = ViewRect {
            x: slot.x + slot.w,
            w: rect.x + rect.w - slot.x - slot.w,
            ..*rect
        };
        self.draw_centered(d, &text, &room, scale, colors.text);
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
        let name = category.name_fr();
        let icon = category_icon(category);
        let iconed = iconed_room(rect, &metrics);
        let plain = rect.w - 2 * metrics.text_pad() * scale;
        let count = format!("{}/{SHELF_SIZE}", view.progress.done_in(category));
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
        let emphasis = if category == view.shown {
            Emphasis::Selected
        } else {
            Emphasis::Normal
        };
        self.press(d, bounds(rect), (label, icon), emphasis, true)
    }

    fn draw_shelf(
        &self,
        d: &mut impl RaylibDraw,
        shelf: &Shelf,
        face: CardFace,
        view: &TutorialView,
        scale: i32,
    ) -> Option<WeaponKind> {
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
            self.draw_label(d, shelf.category.name_fr(), &name, scale, theme().text);
        }
        let mut chosen = None;
        for (card, weapon) in shelf.cards.iter().zip(shelf.category.weapons()) {
            if self.draw_mission_card(d, card, weapon, face, view, scale) {
                chosen = Some(weapon);
            }
        }
        chosen
    }

    fn draw_mission_card(
        &self,
        d: &mut impl RaylibDraw,
        card: &ViewRect,
        weapon: WeaponKind,
        face: CardFace,
        view: &TutorialView,
        scale: i32,
    ) -> bool {
        let emphasis = if view.progress.suggested() == Some(weapon) {
            Emphasis::Primary
        } else {
            Emphasis::Normal
        };
        let (clicked, body, tint) = self.pressed_box(d, bounds(card), emphasis, true);
        let name = weapon.spec().name_fr;
        match face {
            CardFace::Tall => {
                let side = SPRITE * scale;
                let sprite = ViewRect {
                    x: body.x + (body.w - side) / 2,
                    y: body.y + 3 * scale,
                    w: side,
                    h: side,
                };
                view.battle
                    .draw_card(d, weapon, &sprite, false, self.alpha.get());
                let under = ViewRect {
                    x: body.x + 3 * scale,
                    y: sprite.y + side,
                    w: body.w - 6 * scale,
                    h: body.y + body.h - sprite.y - side - scale,
                };
                let fitted = self.fit_label(name, under.w, scale);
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
                view.battle
                    .draw_card(d, weapon, &sprite, false, self.alpha.get());
                let beside = ViewRect {
                    x: body.x + start,
                    w: body.w - taken,
                    ..body
                };
                let fitted = self.fit_label(name, beside.w, scale);
                let size = self.text_size(scale);
                let top = body.y + (body.h - size * fitted.line_count() as i32) / 2;
                for (index, line) in fitted.lines().enumerate() {
                    let at = (beside.x, top + index as i32 * size);
                    self.draw_text(d, line, at, scale, tint);
                }
            }
        }
        if view.progress.is_done(weapon) {
            self.draw_done_badge(d, &body, scale);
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
