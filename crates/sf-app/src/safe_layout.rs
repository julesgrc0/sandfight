use crate::hud::{HudLayout, hud_layout, hud_layout_for, weapon_card_band, weapon_card_top};
use crate::layout::{Insets, Rect, safe_area};
use crate::quick_chat::{ChatMenuLayout, menu_layout};
use crate::spectator::{BarLayout, bar_layout, speed_bar_layout};
use crate::time_view::{choice_buttons, prompt_rect};
use crate::touch::{PadLayout, pad_layout};

#[derive(Clone, Copy, Debug)]
pub struct SafeScreen {
    pub screen: (i32, i32),
    pub area: Rect,
    pub scale: i32,
    pub world_scale: i32,
    head: i32,
    foot: i32,
    players: usize,
}

impl SafeScreen {
    pub fn new(screen: (i32, i32), insets: Insets, scale: i32) -> SafeScreen {
        let area = safe_area(screen, insets);
        SafeScreen {
            screen,
            area,
            scale,
            world_scale: scale.min(2),
            head: hud_layout((area.w, area.h), scale).top_bar.h,
            foot: weapon_card_band(scale),
            players: 0,
        }
    }

    pub fn with_players(self, players: usize) -> SafeScreen {
        SafeScreen {
            head: hud_layout_for(self.size(), self.scale, players).top_bar.h,
            players,
            ..self
        }
    }

    pub fn with_world_scale(self, world_scale: i32) -> SafeScreen {
        SafeScreen {
            world_scale,
            ..self
        }
    }

    pub fn under_panel(self, bottom: i32) -> SafeScreen {
        SafeScreen {
            head: bottom - self.area.y,
            foot: 0,
            ..self
        }
    }

    pub fn head(&self) -> i32 {
        self.head
    }

    fn size(&self) -> (i32, i32) {
        (self.area.w, self.area.h)
    }

    fn local_hud(&self) -> HudLayout {
        hud_layout_for(self.size(), self.scale, self.players)
    }

    pub fn hud(&self) -> HudLayout {
        self.local_hud()
            .shifted(self.area.x, self.area.y)
            .spanning(self.screen.0)
    }

    pub fn pad(&self) -> PadLayout {
        pad_layout(self.size(), self.head, self.foot).shifted(self.area.x, self.area.y)
    }

    pub fn bar(&self, with_speeds: bool) -> BarLayout {
        let layout = if with_speeds {
            speed_bar_layout(self.size(), self.scale)
        } else {
            bar_layout(self.size(), self.scale)
        };
        layout.shifted(self.area.x, self.area.y)
    }

    pub fn notice(&self, height: i32, with_speeds: bool) -> (i32, i32) {
        let bar = self.bar(with_speeds);
        let card = weapon_card_top(&self.hud().weapon_card, self.scale);
        let top = bar
            .speeds
            .into_iter()
            .flatten()
            .map(|rect| rect.y)
            .fold(bar.previous.y.min(card), i32::min);
        let gap = 2 * self.scale;
        (self.area.x + gap, top - height - gap)
    }

    pub fn prompt(&self) -> Rect {
        prompt_rect(self.size(), self.scale, self.head).shifted(self.area.x, self.area.y)
    }

    pub fn choices(&self) -> [Rect; 3] {
        choice_buttons(self.size(), self.scale, self.head)
            .map(|button| button.shifted(self.area.x, self.area.y))
    }

    pub fn chat(&self, coarse: bool, label_width: i32) -> ChatMenuLayout {
        menu_layout(self.scale, coarse, &self.local_hud(), label_width)
            .shifted(self.area.x, self.area.y)
    }
}

#[cfg(test)]
pub(crate) fn within(inner: &Rect, outer: &Rect) -> bool {
    inner.x >= outer.x
        && inner.y >= outer.y
        && inner.x + inner.w <= outer.x + outer.w
        && inner.y + inner.h <= outer.y + outer.h
}

#[cfg(test)]
pub(crate) fn menu_metrics(screen: (i32, i32), coarse: bool) -> crate::menu_plan::MenuMetrics {
    crate::menu_plan::MenuMetrics {
        scale: crate::layout::ui_scale(screen, coarse),
        coarse,
    }
}

#[cfg(test)]
pub(crate) fn layout_cases() -> Vec<((i32, i32), Insets, bool)> {
    crate::setup_layout::TEST_SCREENS
        .into_iter()
        .map(|(screen, coarse)| (screen, Insets::default(), coarse))
        .chain(
            SAFE_SCREENS
                .into_iter()
                .flat_map(|screen| NOTCHES.into_iter().map(move |notch| (screen, notch, true))),
        )
        .collect()
}

#[cfg(test)]
pub(crate) const SAFE_SCREENS: [(i32, i32); 5] =
    [(568, 320), (667, 375), (844, 390), (932, 430), (1024, 768)];

#[cfg(test)]
pub(crate) const NOTCHES: [Insets; 5] = [
    Insets {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    },
    Insets {
        left: 59,
        top: 0,
        right: 0,
        bottom: 21,
    },
    Insets {
        left: 0,
        top: 0,
        right: 59,
        bottom: 21,
    },
    Insets {
        left: 47,
        top: 0,
        right: 47,
        bottom: 21,
    },
    Insets {
        left: 0,
        top: 24,
        right: 0,
        bottom: 0,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compact_plan::{compact_plan, is_compact};
    use crate::layout::{PanelView, inset_layout, layout, ui_scale};
    use crate::menu_plan::{
        Item, MenuMetrics, MenuPlan, client_items, join_code_row, join_items, result_items,
        titled_items,
    };
    use crate::settings_screen::{SETTINGS_TABS, settings_layout};
    use crate::setup::SetupTab;
    use crate::setup_layout::{SetupContent, setup_layout};
    use crate::skin_screen::skin_layout;
    use crate::touch::{PadControl, PadPart};

    fn safe(screen: (i32, i32), insets: Insets) -> SafeScreen {
        SafeScreen::new(screen, insets, ui_scale(screen, true))
    }

    #[test]
    fn the_notice_sits_above_the_bottom_bar_and_the_weapon_card() {
        const HEIGHT: i32 = 20;
        for screen in SAFE_SCREENS.into_iter().chain([(640, 360), (1280, 720)]) {
            for insets in NOTCHES {
                for with_speeds in [false, true] {
                    let safe = safe(screen, insets);
                    let (x, y) = safe.notice(HEIGHT * safe.scale, with_speeds);
                    assert_eq!(x, safe.area.x + 2 * safe.scale);
                    let bottom = y + HEIGHT * safe.scale;
                    let bar = safe.bar(with_speeds);
                    let card = safe.hud().weapon_card;
                    let written = weapon_card_top(&card, safe.scale);
                    let mut below = vec![bar.previous, bar.label, bar.next, bar.eye, card];
                    below.extend(bar.speeds.into_iter().flatten());
                    let highest = below.iter().map(|rect| rect.y).min().unwrap().min(written);
                    assert_eq!(bottom, highest - 2 * safe.scale, "{screen:?} {insets:?}");
                    assert!(y >= safe.area.y, "{screen:?} {insets:?}");
                }
            }
        }
    }

    #[derive(Clone, Copy, Debug)]
    enum Shown {
        Playing,
        WeaponList,
        Messages,
        TimeChoice,
        Watching,
    }

    const EVERY_STATE: [Shown; 5] = [
        Shown::Playing,
        Shown::WeaponList,
        Shown::Messages,
        Shown::TimeChoice,
        Shown::Watching,
    ];

    fn controls(safe: &SafeScreen, shown: Shown) -> Vec<(String, Rect)> {
        let hud = safe.hud();
        let mut found = vec![
            ("wind".to_string(), hud.wind),
            ("season".to_string(), hud.season),
            ("timer".to_string(), hud.timer),
            ("teams".to_string(), hud.teams),
        ];
        let pad = |found: &mut Vec<(String, Rect)>, wanted: &dyn Fn(PadPart) -> bool| {
            for (part, rect) in safe.pad().parts() {
                if wanted(part) {
                    found.push((format!("pad {part:?}"), rect));
                }
            }
        };
        let corner = |part: PadPart| {
            [
                PadControl::Options,
                PadControl::Chat,
                PadControl::L1,
                PadControl::R1,
            ]
            .map(PadPart::Button)
            .contains(&part)
        };
        match shown {
            Shown::Playing => {
                found.push(("weapon_card".to_string(), hud.weapon_card));
                pad(&mut found, &|_| true);
            }
            Shown::WeaponList => found.push(("weapon_menu".to_string(), hud.weapon_menu)),
            Shown::Messages => {
                found.push(("chat_panel".to_string(), safe.chat(true, 120).panel));
            }
            Shown::TimeChoice => {
                found.push(("prompt".to_string(), safe.prompt()));
                for (index, rect) in safe.choices().into_iter().enumerate() {
                    found.push((format!("choice {index}"), rect));
                }
                pad(&mut found, &|part| {
                    corner(part)
                        && part != PadPart::Button(PadControl::L1)
                        && part != PadPart::Button(PadControl::R1)
                });
            }
            Shown::Watching => {
                let bar = safe.bar(true);
                for (name, rect) in [
                    ("previous", bar.previous),
                    ("label", bar.label),
                    ("next", bar.next),
                    ("eye", bar.eye),
                ] {
                    found.push((format!("bar {name}"), rect));
                }
                for (index, rect) in bar.speeds.into_iter().flatten().enumerate() {
                    found.push((format!("speed {index}"), rect));
                }
                pad(&mut found, &corner);
            }
        }
        found
    }

    fn overlaps(found: &[(String, Rect)]) -> Vec<(&str, &str)> {
        let mut pairs = Vec::new();
        for (index, (name, rect)) in found.iter().enumerate() {
            for (other, against) in &found[index + 1..] {
                if rect.intersects(against) {
                    pairs.push((name.as_str(), other.as_str()));
                }
            }
        }
        pairs
    }

    #[test]
    fn every_battle_control_stays_in_the_safe_area() {
        for screen in SAFE_SCREENS.into_iter().chain([(812, 375)]) {
            for shown in EVERY_STATE {
                let plain = controls(&safe(screen, Insets::default()), shown);
                let today = overlaps(&plain);
                for insets in NOTCHES {
                    let safe = safe(screen, insets);
                    let found = controls(&safe, shown);
                    for (name, rect) in &found {
                        assert!(
                            within(rect, &safe.area),
                            "{screen:?} {insets:?} {shown:?} {name} {rect:?}"
                        );
                    }
                    for pair in overlaps(&found) {
                        assert!(
                            today.contains(&pair),
                            "{screen:?} {insets:?} {shown:?} {pair:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn without_insets_the_battle_screen_is_unchanged() {
        for screen in SAFE_SCREENS.into_iter().chain([(1280, 720), (1920, 1080)]) {
            for coarse in [false, true] {
                let scale = ui_scale(screen, coarse);
                let safe = SafeScreen::new(screen, Insets::default(), scale);
                let hud = hud_layout(screen, scale);
                let moved = safe.hud();
                assert_eq!(
                    (moved.top_bar, moved.wind, moved.timer, moved.weapon_card),
                    (hud.top_bar, hud.wind, hud.timer, hud.weapon_card)
                );
                assert_eq!(moved.weapon_cells, hud.weapon_cells);
                assert_eq!(
                    safe.pad(),
                    pad_layout(screen, hud.top_bar.h, weapon_card_band(scale))
                );
                assert_eq!(safe.bar(false), bar_layout(screen, scale));
                assert_eq!(safe.bar(true), speed_bar_layout(screen, scale));
                assert_eq!(safe.prompt(), prompt_rect(screen, scale, hud.top_bar.h));
                assert_eq!(safe.choices(), choice_buttons(screen, scale, hud.top_bar.h));
                assert_eq!(
                    safe.chat(coarse, 120),
                    menu_layout(scale, coarse, &hud, 120)
                );
            }
        }
    }

    #[test]
    fn the_top_bar_reaches_the_edges_while_its_content_moves_in() {
        let safe = safe((844, 390), NOTCHES[1]);
        let hud = safe.hud();
        assert_eq!((hud.top_bar.x, hud.top_bar.w), (0, 844));
        assert!(hud.teams.x >= 59);
        let lowered = SafeScreen::new((844, 390), NOTCHES[4], safe.scale).hud();
        assert_eq!(lowered.top_bar.y, 0);
        assert_eq!(
            lowered.top_bar.h,
            lowered.wind.y + lowered.wind.h + lowered.wind.y - 24
        );
    }

    #[test]
    fn the_touch_zones_follow_the_drawn_pad() {
        let plain = safe((844, 390), Insets::default()).pad();
        let moved = safe((844, 390), NOTCHES[1]).pad();
        assert!(moved.dpad.center.0 >= plain.dpad.center.0 + 40.0);
        let (x, y) = moved.dpad.center;
        let up = (x, y - moved.dpad.size * 0.4);
        assert!(moved.hit(up, None, false).is_some());
        assert!(moved.hit(up, None, true).is_some());
        for (control, rect) in &moved.buttons {
            if *control == PadControl::Options {
                let middle = ((rect.x + rect.w / 2) as f32, (rect.y + rect.h / 2) as f32);
                assert!(moved.hit(middle, None, false).is_some());
            }
        }
    }

    type Plan = (&'static str, Vec<Item>);

    fn menu_checks(screen: (i32, i32), insets: Insets) {
        let metrics = MenuMetrics {
            scale: ui_scale(screen, true),
            coarse: true,
        };
        let area = safe_area(screen, insets.balanced());
        let size = (area.w, area.h);
        let compact = is_compact(size, metrics);
        let plans: Vec<Plan> = vec![
            ("main", titled_items(4)),
            ("short", titled_items(3)),
            ("join", join_items()),
            ("result", result_items(8)),
            ("client", client_items(8, false)),
        ];
        if compact {
            let plan = compact_plan(size, metrics, true, true).shifted(area.x, area.y);
            let rects = [
                Some(plan.back),
                Some(plan.title),
                plan.action,
                Some(plan.body),
            ];
            for rect in rects
                .into_iter()
                .flatten()
                .chain(plan.tabs.into_iter().flatten())
            {
                assert!(within(&rect, &area), "{screen:?} {insets:?} {rect:?}");
            }
        }
        for tab in [SetupTab::Map, SetupTab::Players, SetupTab::Rules] {
            for lobby in [None, Some(4), Some(8)] {
                for map_fields in [3, 9, 10] {
                    let tabs = [28, 41, 33].map(|width| width * metrics.scale);
                    let content = SetupContent {
                        tab,
                        lobby,
                        map_fields,
                        full_width_fields: 0,
                        tabs,
                        seats: 8,
                    };
                    let layout = setup_layout(size, metrics, &content).shifted(area.x, area.y);
                    for rect in layout.zones() {
                        assert!(
                            within(&rect, &area),
                            "{screen:?} {insets:?} {content:?} {rect:?}"
                        );
                    }
                }
            }
        }
        for (name, items) in plans {
            let plan = MenuPlan::new(size, &metrics, &items).shifted(area);
            for slot in plan.slots() {
                let rect = slot.cell(&metrics, 1, 0, 1);
                assert!(
                    within(&rect, &area),
                    "{screen:?} {insets:?} {name} {rect:?}"
                );
                if name == "join" {
                    let (field, paste) = join_code_row(slot, &metrics);
                    assert!(within(&field, &area) && within(&paste, &area));
                }
            }
            for card in plan.cards(&metrics, screen) {
                assert!(
                    within(&card, &area),
                    "{screen:?} {insets:?} {name} {card:?}"
                );
            }
        }
        for tab in SETTINGS_TABS {
            let layout =
                settings_layout(tab, size, metrics.scale, true, false).shifted(area.x, area.y);
            let rect = layout.content();
            assert!(
                within(&rect, &area),
                "{screen:?} {insets:?} {tab:?} {rect:?}"
            );
        }
        let skin = skin_layout(size, metrics).shifted(area.x, area.y);
        for rect in [
            skin.title,
            skin.back,
            skin.preview,
            skin.shuffle,
            skin.confirm,
        ] {
            assert!(within(&rect, &area), "{screen:?} {insets:?} skin {rect:?}");
        }
        for rect in skin
            .swatches
            .into_iter()
            .chain(skin.rows.iter().flat_map(|row| [row.previous, row.next]))
        {
            assert!(within(&rect, &area), "{screen:?} {insets:?} skin {rect:?}");
        }
    }

    #[test]
    fn menus_stay_centred_in_the_safe_area() {
        for screen in SAFE_SCREENS {
            for insets in NOTCHES {
                menu_checks(screen, insets);
            }
        }
    }

    #[test]
    fn without_insets_the_menus_are_unchanged() {
        for screen in SAFE_SCREENS {
            let area = safe_area(screen, Insets::default());
            let metrics = MenuMetrics {
                scale: ui_scale(screen, true),
                coarse: true,
            };
            let items = titled_items(6);
            let plain = MenuPlan::new(screen, &metrics, &items);
            let moved = plain.clone().shifted(area);
            assert_eq!(plain.slots(), moved.slots());
            assert_eq!(plain.cards(&metrics, screen), moved.cards(&metrics, screen));
        }
    }

    #[test]
    fn the_build_panel_keeps_its_content_in_the_safe_area() {
        let count = sf_sim::Material::paintable().count();
        for screen in SAFE_SCREENS {
            for insets in NOTCHES {
                for collapsed in [false, true] {
                    let view = PanelView {
                        collapsed,
                        ..PanelView::default()
                    };
                    let area = safe_area(screen, insets);
                    let l = inset_layout(screen, insets, count, true, view);
                    let mut rects: Vec<_> = l.fold.into_iter().collect();
                    if let Some(bar) = &l.floating {
                        rects.extend([bar.group, bar.timer, bar.done, bar.pause]);
                    }
                    if !collapsed {
                        rects.extend(l.materials.iter().copied());
                        rects.extend(l.tools.iter().copied());
                        rects.push(l.done);
                    }
                    for rect in rects {
                        assert!(
                            rect.x >= area.x && rect.x + rect.w <= area.x + area.w,
                            "{screen:?} {insets:?} {collapsed} {rect:?}"
                        );
                        assert!(rect.y >= area.y, "{screen:?} {insets:?} {rect:?}");
                    }
                    assert_eq!(l.panel.x, 0);
                    assert_eq!(l.panel.h, screen.1);
                    assert_eq!(l.viewport.x + l.viewport.w, screen.0);
                }
            }
        }
    }

    #[test]
    fn without_insets_the_build_panel_is_unchanged() {
        let count = sf_sim::Material::paintable().count();
        for screen in SAFE_SCREENS {
            for collapsed in [false, true] {
                let view = PanelView {
                    collapsed,
                    ..PanelView::default()
                };
                let none = Insets::default();
                assert_eq!(
                    inset_layout(screen, none, count, true, view),
                    layout(screen, count, true, view)
                );
            }
        }
    }
}
