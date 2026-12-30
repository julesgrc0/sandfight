use crate::layout::Rect;

pub const MENU_WIDTH: i32 = 200;
pub const SHOWN_NAMES: usize = 4;
pub const EDGE: i32 = 4;
const COARSE_GAP: i32 = 4;
const FINE_GAP: i32 = 3;
const COARSE_BUTTON: i32 = 28;
const COARSE_TIGHT_BUTTON: i32 = 22;
const FINE_TIGHT_BUTTON: i32 = 20;
const COARSE_LABEL: i32 = 8;
const FINE_BUTTON: i32 = 22;
const FINE_TEXT_PAD: i32 = 8;
const COARSE_TEXT_PAD: i32 = 10;
const COARSE_PAD: i32 = 6;
const FINE_PAD: i32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuMetrics {
    pub scale: i32,
    pub coarse: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Button,
    Label,
    Big,
}

impl MenuMetrics {
    pub fn button(&self) -> i32 {
        self.button_sized(false)
    }

    pub fn compact_button(&self) -> i32 {
        self.button_sized(true)
    }

    fn button_sized(&self, tight: bool) -> i32 {
        match (self.coarse, tight) {
            (true, false) => COARSE_BUTTON,
            (true, true) => COARSE_TIGHT_BUTTON,
            (false, false) => FINE_BUTTON,
            (false, true) => FINE_TIGHT_BUTTON,
        }
    }

    pub fn text_pad(&self) -> i32 {
        if self.coarse {
            COARSE_TEXT_PAD
        } else {
            FINE_TEXT_PAD
        }
    }

    pub fn pad(&self) -> i32 {
        if self.coarse { COARSE_PAD } else { FINE_PAD }
    }

    fn foot_gap(&self) -> i32 {
        2 * self.pad()
    }

    pub fn gap(&self) -> i32 {
        if self.coarse { COARSE_GAP } else { FINE_GAP }
    }

    fn label(&self, tight: bool) -> i32 {
        if self.coarse {
            COARSE_LABEL
        } else {
            self.button_sized(tight)
        }
    }

    fn height(&self, item: Item, tight: bool) -> i32 {
        match item {
            Item::Button | Item::Big => self.button_sized(tight),
            Item::Label => self.label(tight),
        }
    }

    fn pitch(&self, item: Item, tight: bool) -> i32 {
        let gap = self.gap();
        let row = self.button_sized(tight) + gap;
        match item {
            Item::Button => row,
            Item::Label => self.label(tight) + gap,
            Item::Big if self.coarse => row,
            Item::Big => row + self.foot_gap(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuArea {
    pub x: i32,
    pub width: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub area: MenuArea,
    pub top: i32,
    pub height: i32,
}

impl Slot {
    pub fn cell(&self, metrics: &MenuMetrics, columns: i32, column: i32, span: i32) -> Rect {
        let scale = metrics.scale;
        let available = (self.area.width - 2 * EDGE * scale).max(columns);
        let total = (MENU_WIDTH * scale).min(available);
        let gap = metrics.gap() * scale;
        let cell = ((total - gap * (columns - 1)) / columns).max(1);
        Rect {
            x: self.area.x + (self.area.width - total) / 2 + column * (cell + gap),
            y: self.top,
            w: cell * span + gap * (span - 1),
            h: self.height,
        }
    }
}

#[derive(Clone, Debug)]
pub struct MenuPlan {
    slots: Vec<Slot>,
    cursor: usize,
    rise: i32,
    bounds: Option<Rect>,
}

impl MenuPlan {
    pub fn new(screen: (i32, i32), metrics: &MenuMetrics, items: &[Item]) -> MenuPlan {
        let roomy = Self::build(screen, metrics, items, false);
        if roomy.fits(screen, metrics) {
            roomy
        } else {
            Self::build(screen, metrics, items, true)
        }
    }

    fn fits(&self, screen: (i32, i32), metrics: &MenuMetrics) -> bool {
        let edge = EDGE * metrics.scale;
        self.slots
            .iter()
            .all(|slot| slot.top >= edge && slot.top + slot.height <= screen.1 - edge)
    }

    fn build(screen: (i32, i32), metrics: &MenuMetrics, items: &[Item], tight: bool) -> MenuPlan {
        let scale = metrics.scale;
        let tallest = items
            .iter()
            .map(|item| metrics.pitch(*item, tight))
            .sum::<i32>()
            * scale;
        let visible = tallest - metrics.gap() * scale;
        let top = ((screen.1 - visible) / 2).max(0);
        let area = MenuArea {
            x: 0,
            width: screen.0,
        };
        let mut used = 0;
        let slots = items
            .iter()
            .map(|item| {
                let offset = used;
                used += metrics.pitch(*item, tight) * scale;
                Slot {
                    area,
                    top: top + offset,
                    height: metrics.height(*item, tight) * scale,
                }
            })
            .collect();
        MenuPlan {
            slots,
            cursor: 0,
            rise: 0,
            bounds: None,
        }
    }

    pub fn shifted(mut self, area: Rect) -> MenuPlan {
        for slot in &mut self.slots {
            slot.area.x += area.x;
            slot.top += area.y;
        }
        self.bounds = Some(area);
        self
    }

    pub fn slots(&self) -> &[Slot] {
        &self.slots
    }

    pub fn set_rise(&mut self, rise: i32) {
        self.rise = rise;
    }

    pub fn cards(&self, metrics: &MenuMetrics, screen: (i32, i32)) -> Vec<Rect> {
        let cells: Vec<Rect> = self
            .slots
            .iter()
            .map(|slot| slot.cell(metrics, 1, 0, 1))
            .collect();
        let content = || {
            let left = cells.iter().map(|cell| cell.x).min()?;
            let right = cells.iter().map(|cell| cell.x + cell.w).max()?;
            let upper = cells.iter().map(|cell| cell.y).min()?;
            let lower = cells.iter().map(|cell| cell.y + cell.h).max()?;
            Some(Rect {
                x: left,
                y: upper,
                w: right - left,
                h: lower - upper,
            })
        };
        content()
            .map(|content| match self.bounds {
                Some(bounds) => card_within(content, metrics, bounds),
                None => card_around(content, metrics, screen),
            })
            .into_iter()
            .collect()
    }

    pub fn take(&mut self) -> Slot {
        let slot = self.slots[self.cursor.min(self.slots.len() - 1)];
        self.cursor += 1;
        Slot {
            top: slot.top + self.rise,
            ..slot
        }
    }
}

pub fn card_around(content: Rect, metrics: &MenuMetrics, screen: (i32, i32)) -> Rect {
    let whole = Rect {
        x: 0,
        y: 0,
        w: screen.0,
        h: screen.1,
    };
    card_within(content, metrics, whole)
}

pub fn card_within(content: Rect, metrics: &MenuMetrics, bounds: Rect) -> Rect {
    let scale = metrics.scale;
    let pad = metrics.pad() * scale;
    let room = crate::widget_style::card_shadow(scale);
    let right = content.x + content.w;
    let lower = content.y + content.h;
    let x0 = (content.x - pad).max(bounds.x).min(content.x);
    let y0 = (content.y - pad).max(bounds.y).min(content.y);
    let x1 = (right + pad).min(bounds.x + bounds.w - room).max(right);
    let y1 = (lower + pad).min(bounds.y + bounds.h - room).max(lower);
    Rect {
        x: x0,
        y: y0,
        w: x1 - x0,
        h: y1 - y0,
    }
}

pub fn join_items() -> Vec<Item> {
    vec![
        Item::Label,
        Item::Label,
        Item::Button,
        Item::Label,
        Item::Button,
        Item::Button,
        Item::Button,
    ]
}

pub fn join_code_row(slot: &Slot, metrics: &MenuMetrics) -> (Rect, Rect) {
    let row = slot.cell(metrics, 1, 0, 1);
    let paste = slot.cell(metrics, 7, 4, 3);
    let paste = Rect {
        w: row.x + row.w - paste.x,
        ..paste
    };
    (slot.cell(metrics, 7, 0, 4), paste)
}

pub fn result_items(lines: usize) -> Vec<Item> {
    let mut items = vec![Item::Big, Item::Big];
    items.extend(std::iter::repeat_n(Item::Label, lines));
    items.push(Item::Button);
    items
}

pub fn client_items(players: usize, connecting: bool) -> Vec<Item> {
    let mut items = vec![Item::Label];
    if connecting {
        items.extend([Item::Label, Item::Label]);
    } else {
        items.push(Item::Label);
        items.extend(std::iter::repeat_n(Item::Label, players.min(SHOWN_NAMES)));
        items.push(Item::Label);
    }
    items.push(Item::Button);
    items.push(Item::Button);
    items
}

pub fn nearby_items(places: usize) -> Vec<Item> {
    let mut items = vec![Item::Label];
    items.extend(std::iter::repeat_n(
        Item::Button,
        places.clamp(1, SHOWN_NAMES),
    ));
    items.push(Item::Button);
    items.push(Item::Button);
    items
}

pub fn named_items(buttons: usize) -> Vec<Item> {
    let mut items = titled_items(buttons);
    items.splice(1..1, [Item::Label, Item::Button]);
    items
}

pub fn noted_items(buttons: usize) -> Vec<Item> {
    let mut items = titled_items(buttons);
    items.insert(1, Item::Label);
    items
}

pub fn titled_items(buttons: usize) -> Vec<Item> {
    let mut items = vec![Item::Big];
    items.extend(std::iter::repeat_n(Item::Button, buttons));
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    const PHONES: [(i32, i32); 3] = [(844, 390), (740, 360), (667, 375)];
    const DESKTOPS: [(i32, i32); 3] = [(640, 360), (800, 600), (1280, 720)];

    fn inside(rect: &Rect, screen: (i32, i32)) -> bool {
        rect.x >= 0 && rect.y >= 0 && rect.x + rect.w <= screen.0 && rect.y + rect.h <= screen.1
    }

    fn check(screen: (i32, i32), metrics: &MenuMetrics, items: &[Item]) {
        let plan = MenuPlan::new(screen, metrics, items);
        for (index, slot) in plan.slots().iter().enumerate() {
            for (columns, column, span) in [(1, 0, 1), (2, 0, 1), (2, 1, 1), (3, 2, 1), (2, 0, 2)] {
                let rect = slot.cell(metrics, columns, column, span);
                assert!(inside(&rect, screen), "{screen:?} {index} {rect:?}");
            }
        }
        for (index, a) in plan.slots().iter().enumerate() {
            let a = a.cell(metrics, 1, 0, 1);
            for (other, b) in plan.slots().iter().enumerate().skip(index + 1) {
                assert!(
                    !a.intersects(&b.cell(metrics, 1, 0, 1)),
                    "{screen:?} {index} {other}"
                );
            }
        }
    }

    fn check_every_screen(metrics: &MenuMetrics, screen: (i32, i32)) {
        check(screen, metrics, &titled_items(6));
        check(screen, metrics, &titled_items(3));
        for players in [1, 2, 3, 4, 8] {
            check(screen, metrics, &client_items(players, false));
        }
        check(screen, metrics, &client_items(0, true));
        check(screen, metrics, &join_items());
        check(screen, metrics, &named_items(3));
        check(screen, metrics, &noted_items(3));
        for places in [0, 1, 8] {
            check(screen, metrics, &nearby_items(places));
        }
        for lines in [0, 2, 4, 8] {
            check(screen, metrics, &result_items(lines));
        }
    }

    #[test]
    fn the_paste_button_sits_beside_the_code_field() {
        for screen in [(568, 320), (844, 390)] {
            let scale = crate::layout::ui_scale(screen, true);
            let metrics = MenuMetrics {
                scale,
                coarse: true,
            };
            let mut plan = MenuPlan::new(screen, &metrics, &join_items());
            plan.take();
            plan.take();
            let slot = plan.take();
            let row = slot.cell(&metrics, 1, 0, 1);
            let (field, paste) = join_code_row(&slot, &metrics);
            assert_eq!((field.x, field.y, field.h), (row.x, row.y, row.h));
            assert_eq!((paste.y, paste.h), (row.y, row.h));
            assert_eq!(paste.x + paste.w, row.x + row.w, "{screen:?}");
            assert!(
                field.x + field.w < paste.x,
                "{screen:?} {field:?} {paste:?}"
            );
            assert!(field.w > paste.w, "{screen:?} {field:?} {paste:?}");
        }
    }

    #[test]
    fn every_menu_fits_phone_screens_at_scale_two() {
        for screen in PHONES {
            check_every_screen(
                &MenuMetrics {
                    scale: 2,
                    coarse: true,
                },
                screen,
            );
        }
    }

    #[test]
    fn every_menu_fits_desktop_screens() {
        for screen in DESKTOPS {
            let scale = crate::layout::ui_scale(screen, false);
            check_every_screen(
                &MenuMetrics {
                    scale,
                    coarse: false,
                },
                screen,
            );
        }
    }

    #[test]
    fn buttons_leave_padding_around_their_label() {
        let font = sf_assets::Font::load();
        let text_height = font.height() as i32;
        let fine = MenuMetrics {
            scale: 1,
            coarse: false,
        };
        let coarse = MenuMetrics {
            scale: 2,
            coarse: true,
        };
        assert_eq!(fine.button(), 22);
        assert_eq!(coarse.button(), 28);
        assert_eq!(fine.text_pad(), 8);
        assert_eq!(coarse.text_pad(), 10);
        for metrics in [
            fine,
            coarse,
            MenuMetrics {
                scale: 1,
                coarse: true,
            },
        ] {
            for button in [metrics.button(), metrics.compact_button()] {
                assert!((button - text_height) / 2 >= 4, "{button} {text_height}");
            }
            let plan = MenuPlan::new((1280, 720), &metrics, &titled_items(4));
            for slot in &plan.slots()[1..] {
                let cell = slot.cell(&metrics, 1, 0, 1);
                let label = font.measure("Rejoindre").0 as i32 * metrics.scale;
                assert!(
                    cell.w - label >= 2 * metrics.text_pad() * metrics.scale,
                    "{cell:?}"
                );
                assert!(cell.h - text_height * metrics.scale >= 8 * metrics.scale);
            }
        }
    }

    #[test]
    fn touch_buttons_are_at_least_forty_four_css_pixels_tall() {
        for screen in PHONES {
            let metrics = MenuMetrics {
                scale: 2,
                coarse: true,
            };
            let plan = MenuPlan::new(screen, &metrics, &titled_items(6));
            for slot in &plan.slots()[1..] {
                assert!(slot.height >= 44, "{screen:?} {}", slot.height);
            }
        }
    }

    #[test]
    fn touch_menus_fit_and_keep_finger_sized_buttons_in_both_orientations() {
        for screen in [(390, 844), (844, 390)] {
            let scale = crate::layout::touch_ui_scale(screen, 1.0, true);
            let metrics = MenuMetrics {
                scale,
                coarse: true,
            };
            check_every_screen(&metrics, screen);
            let items = titled_items(6);
            let plan = MenuPlan::new(screen, &metrics, &items);
            let cells: Vec<Rect> = plan
                .slots()
                .iter()
                .zip(&items)
                .filter(|(_, item)| matches!(item, Item::Button | Item::Big))
                .map(|(slot, _)| slot.cell(&metrics, 1, 0, 1))
                .collect();
            for cell in &cells {
                assert!(cell.h >= 44, "{screen:?} {cell:?}");
            }
            for pair in cells.windows(2) {
                let (upper, lower) = (&pair[0], &pair[1]);
                if lower.y > upper.y {
                    assert!(lower.y - (upper.y + upper.h) >= 8, "{screen:?} {pair:?}");
                }
            }
        }
    }

    fn visible_center(plan: &MenuPlan, metrics: &MenuMetrics) -> i32 {
        let cells: Vec<Rect> = plan
            .slots()
            .iter()
            .map(|slot| slot.cell(metrics, 1, 0, 1))
            .collect();
        let upper = cells.iter().map(|cell| cell.y).min().unwrap();
        let lower = cells.iter().map(|cell| cell.y + cell.h).max().unwrap();
        (upper + lower) / 2
    }

    #[test]
    fn home_menu_is_vertically_centered() {
        for (screen, coarse) in [((1280, 720), false), ((390, 844), true)] {
            let scale = crate::layout::ui_scale(screen, coarse);
            let metrics = MenuMetrics { scale, coarse };
            for buttons in [3, 4] {
                let items = titled_items(buttons);
                let plan = MenuPlan::new(screen, &metrics, &items);
                let offset = (visible_center(&plan, &metrics) - screen.1 / 2).abs();
                assert!(offset <= 2, "{screen:?} {buttons} {offset}");
            }
        }
    }

    #[test]
    fn fine_buttons_are_at_least_eighteen_units_tall() {
        for (screen, scale) in [((640, 360), 1), ((800, 600), 1), ((1280, 720), 2)] {
            let metrics = MenuMetrics {
                scale,
                coarse: false,
            };
            let plan = MenuPlan::new(screen, &metrics, &titled_items(6));
            for slot in &plan.slots()[1..] {
                assert!(slot.height >= 18 * scale, "{screen:?} {}", slot.height);
            }
        }
    }

    #[test]
    fn menu_gaps_follow_the_pointer() {
        let touch = MenuMetrics {
            scale: 2,
            coarse: true,
        };
        let mouse = MenuMetrics {
            scale: 1,
            coarse: false,
        };
        assert_eq!(touch.gap(), 4);
        assert_eq!(mouse.gap(), 3);
        let plan = MenuPlan::new((844, 390), &touch, &titled_items(3));
        let slots = plan.slots();
        assert_eq!(slots[2].top - (slots[1].top + slots[1].height), 4 * 2);
        let plan = MenuPlan::new((800, 600), &mouse, &titled_items(3));
        let slots = plan.slots();
        assert_eq!(slots[2].top - (slots[1].top + slots[1].height), 3);
    }

    fn every_plan() -> [Vec<Item>; 5] {
        [
            titled_items(6),
            titled_items(3),
            join_items(),
            result_items(4),
            client_items(3, false),
        ]
    }

    #[test]
    fn cards_stay_on_screen_around_their_content() {
        for screen in PHONES.into_iter().chain(DESKTOPS) {
            let coarse = PHONES.contains(&screen);
            let scale = crate::layout::ui_scale(screen, coarse);
            let metrics = MenuMetrics { scale, coarse };
            for items in every_plan() {
                let plan = MenuPlan::new(screen, &metrics, &items);
                let cards = plan.cards(&metrics, screen);
                assert!(!cards.is_empty());
                for card in &cards {
                    assert!(inside(card, screen), "{screen:?} {card:?}");
                }
                for (index, a) in cards.iter().enumerate() {
                    for b in &cards[index + 1..] {
                        assert!(!a.intersects(b), "{screen:?} {a:?} {b:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn titled_menu_keeps_its_title_close_to_the_first_button() {
        let metrics = MenuMetrics {
            scale: 2,
            coarse: false,
        };
        let plan = MenuPlan::new((1280, 720), &metrics, &titled_items(4));
        let title = plan.slots()[0];
        let first = plan.slots()[1];
        assert!(first.top - (title.top + title.height) <= 12 * metrics.scale);
    }

    #[test]
    fn narrow_screens_limit_the_cell_width() {
        let metrics = MenuMetrics {
            scale: 2,
            coarse: true,
        };
        let plan = MenuPlan::new((300, 390), &metrics, &titled_items(1));
        let rect = plan.slots()[1].cell(&metrics, 1, 0, 1);
        assert!(rect.x >= 0 && rect.x + rect.w <= 300);
    }
}
