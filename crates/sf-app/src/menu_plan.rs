use crate::layout::Rect;
use crate::setup::MAX_SEATS;
use std::ops::Range;

pub const MENU_WIDTH: i32 = 200;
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
const COARSE_LEGEND: i32 = 6;
const FINE_LEGEND: i32 = 8;
const COARSE_PAD: i32 = 6;
const FINE_PAD: i32 = 4;
const WIDE_COLUMN: i32 = MENU_WIDTH + 2 * EDGE;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuMetrics {
    pub scale: i32,
    pub coarse: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Button,
    Label,
    Title,
    Big,
    Spacer,
    Legend,
    Fill,
    Foot,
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

    fn legend(&self) -> i32 {
        if self.coarse {
            COARSE_LEGEND
        } else {
            FINE_LEGEND
        }
    }

    fn height(&self, item: Item, tight: bool) -> i32 {
        match item {
            Item::Button | Item::Big | Item::Foot => self.button_sized(tight),
            Item::Label | Item::Title => self.label(tight),
            Item::Legend => self.legend(),
            Item::Spacer | Item::Fill => 0,
        }
    }

    fn pitch(&self, item: Item, split: bool, tight: bool) -> i32 {
        let gap = self.gap();
        let row = self.button_sized(tight) + gap;
        match item {
            Item::Button => row,
            Item::Foot => row + self.foot_gap(),
            Item::Label | Item::Title => self.label(tight) + gap,
            Item::Legend => self.legend() + gap,
            Item::Big if self.coarse => row,
            Item::Big => row + self.foot_gap(),
            Item::Fill => 0,
            Item::Spacer if split => 0,
            Item::Spacer => self.foot_gap(),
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
    pub block: usize,
    full: bool,
}

impl Slot {
    pub fn cell(&self, metrics: &MenuMetrics, columns: i32, column: i32, span: i32) -> Rect {
        let scale = metrics.scale;
        let available = (self.area.width - 2 * EDGE * scale).max(columns);
        let total = if self.full {
            available
        } else {
            (MENU_WIDTH * scale).min(available)
        };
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
    kinds: Vec<Item>,
    cursor: usize,
    split: bool,
    stacked: bool,
    rise: i32,
    bounds: Option<Rect>,
}

fn column_width(area: i32, scale: i32) -> i32 {
    (MENU_WIDTH * scale).min((area - 2 * EDGE * scale).max(1))
}

fn block_of_each(items: &[Item]) -> Vec<usize> {
    let mut current = 0;
    let mut last = 0;
    items
        .iter()
        .map(|item| match item {
            Item::Legend => {
                last += 1;
                current = last;
                current
            }
            Item::Spacer | Item::Foot => {
                current = 0;
                0
            }
            _ => current,
        })
        .collect()
}

impl MenuPlan {
    pub fn new(
        screen: (i32, i32),
        metrics: &MenuMetrics,
        items: &[Item],
        right: Option<Range<usize>>,
    ) -> MenuPlan {
        let roomy = Self::build(screen, metrics, items, right.clone(), false);
        if roomy.fits(screen, metrics) {
            roomy
        } else {
            Self::build(screen, metrics, items, right, true)
        }
    }

    fn fits(&self, screen: (i32, i32), metrics: &MenuMetrics) -> bool {
        let edge = EDGE * metrics.scale;
        self.slots
            .iter()
            .zip(&self.kinds)
            .filter(|(_, kind)| !matches!(kind, Item::Spacer | Item::Fill))
            .all(|(slot, _)| slot.top >= edge && slot.top + slot.height <= screen.1 - edge)
    }

    fn build(
        screen: (i32, i32),
        metrics: &MenuMetrics,
        items: &[Item],
        right: Option<Range<usize>>,
        tight: bool,
    ) -> MenuPlan {
        let scale = metrics.scale;
        let single: i32 = items
            .iter()
            .map(|item| metrics.pitch(*item, false, tight))
            .sum();
        let wide = screen.0 >= 2 * WIDE_COLUMN * scale;
        let split = right.is_some() && (single * scale > screen.1 || wide);
        let range = right.filter(|_| split).unwrap_or(0..0);
        let in_right = |index: usize| range.contains(&index);
        let is_foot = |index: usize| split && items[index] == Item::Foot;
        let heights = |on_right: bool| -> i32 {
            items
                .iter()
                .enumerate()
                .filter(|(index, _)| !split || (in_right(*index) == on_right && !is_foot(*index)))
                .map(|(_, item)| metrics.pitch(*item, split, tight))
                .sum::<i32>()
                * scale
        };
        let foot_height: i32 = items
            .iter()
            .enumerate()
            .filter(|(index, _)| is_foot(*index))
            .map(|(_, item)| metrics.pitch(*item, split, tight))
            .sum::<i32>()
            * scale;
        let titled = items.first() == Some(&Item::Title);
        let head_height = metrics.pitch(Item::Title, split, tight) * scale;
        let head_room = head_height + metrics.pad() * scale;
        let headless_left = heights(false) - head_height;
        let stacked = split
            && titled
            && head_room + headless_left.max(heights(true)) + foot_height <= screen.1;
        let is_head = |index: usize| stacked && index == 0;
        let column_height = |on_right: bool| -> i32 {
            items
                .iter()
                .enumerate()
                .filter(|(index, _)| {
                    !split || (in_right(*index) == on_right && !is_foot(*index) && !is_head(*index))
                })
                .map(|(_, item)| metrics.pitch(*item, split, tight))
                .sum::<i32>()
                * scale
        };
        let fill = if stacked {
            (column_height(true) - column_height(false)).max(0)
        } else {
            0
        };
        let tallest = if stacked {
            head_room + column_height(false).max(column_height(true)) + foot_height
        } else if split {
            (heights(false) + foot_height).max(heights(true))
        } else {
            heights(false)
        };
        let visible = tallest - metrics.gap() * scale;
        let top = ((screen.1 - visible) / 2).max(0);
        let half = screen.0 / 2;
        let left_width = column_width(half, scale);
        let right_width = column_width(screen.0 - half, scale);
        let block_left = (half - left_width) / 2;
        let block_right = half + (screen.0 - half - right_width) / 2 + right_width;
        let area = |on_right: bool| {
            if !split {
                MenuArea {
                    x: 0,
                    width: screen.0,
                }
            } else if on_right {
                MenuArea {
                    x: half,
                    width: screen.0 - half,
                }
            } else {
                MenuArea { x: 0, width: half }
            }
        };
        let span_area = MenuArea {
            x: block_left - EDGE * scale,
            width: block_right - block_left + 2 * EDGE * scale,
        };
        let whole_area = MenuArea {
            x: 0,
            width: screen.0,
        };
        let blocks = block_of_each(items);
        let mut used = [0, 0];
        let mut foot_used = 0;
        let slots = items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let on_right = split && in_right(index);
                let column = usize::from(on_right);
                let lead = if *item == Item::Foot {
                    metrics.foot_gap() * scale
                } else {
                    0
                };
                let offset = if is_head(index) {
                    0
                } else if is_foot(index) {
                    let placed = tallest - foot_height + foot_used;
                    foot_used += metrics.pitch(*item, split, tight) * scale;
                    placed + lead
                } else {
                    let placed = used[column] + if stacked { head_room } else { 0 };
                    used[column] += metrics.pitch(*item, split, tight) * scale;
                    if *item == Item::Fill {
                        used[column] += fill;
                    }
                    placed + lead
                };
                let (slot_area, full) = if is_head(index) {
                    (whole_area, false)
                } else if stacked && is_foot(index) {
                    (span_area, true)
                } else {
                    (area(on_right), false)
                };
                Slot {
                    area: slot_area,
                    top: top + offset,
                    height: metrics.height(*item, tight) * scale,
                    block: blocks[index],
                    full,
                }
            })
            .collect();
        MenuPlan {
            slots,
            kinds: items.to_vec(),
            cursor: 0,
            split,
            stacked,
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

    pub fn is_split(&self) -> bool {
        self.split
    }

    pub fn slots(&self) -> &[Slot] {
        &self.slots
    }

    pub fn set_rise(&mut self, rise: i32) {
        self.rise = rise;
    }

    pub fn cards(&self, metrics: &MenuMetrics, screen: (i32, i32)) -> Vec<Rect> {
        let mut ids: Vec<usize> = self
            .slots
            .iter()
            .map(|slot| slot.block)
            .filter(|id| *id > 0)
            .collect();
        ids.sort_unstable();
        ids.dedup();
        let groups: Vec<Option<usize>> = if ids.is_empty() {
            vec![None]
        } else {
            ids.into_iter().map(Some).collect()
        };
        let contents: Vec<Rect> = groups
            .into_iter()
            .filter_map(|group| {
                let cells: Vec<Rect> = self
                    .slots
                    .iter()
                    .zip(&self.kinds)
                    .filter(|(slot, kind)| {
                        **kind != Item::Spacer && group.is_none_or(|id| slot.block == id)
                    })
                    .map(|(slot, _)| slot.cell(metrics, 1, 0, 1))
                    .collect();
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
            })
            .collect();
        let top = contents.iter().map(|rect| rect.y).min().unwrap_or(0);
        let bottom = contents
            .iter()
            .map(|rect| rect.y + rect.h)
            .max()
            .unwrap_or(0);
        contents
            .into_iter()
            .map(|rect| {
                let aligned = if self.stacked {
                    Rect {
                        y: top,
                        h: bottom - top,
                        ..rect
                    }
                } else {
                    rect
                };
                match self.bounds {
                    Some(bounds) => card_within(aligned, metrics, bounds),
                    None => card_around(aligned, metrics, screen),
                }
            })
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

pub fn settings_items() -> Vec<Item> {
    vec![
        Item::Legend,
        Item::Button,
        Item::Button,
        Item::Button,
        Item::Label,
        Item::Button,
        Item::Button,
        Item::Button,
        Item::Button,
    ]
}

pub fn setup_items() -> (Vec<Item>, Range<usize>) {
    let mut items = vec![Item::Title, Item::Legend];
    items.extend(std::iter::repeat_n(Item::Button, MAX_SEATS));
    items.push(Item::Fill);
    items.push(Item::Button);
    items.push(Item::Spacer);
    let start = items.len();
    items.extend(settings_items());
    let end = items.len();
    items.push(Item::Foot);
    (items, start..end)
}

pub fn host_items(players: usize) -> (Vec<Item>, Range<usize>) {
    let mut items = vec![
        Item::Title,
        Item::Legend,
        Item::Label,
        Item::Big,
        Item::Button,
        Item::Button,
    ];
    items.extend(std::iter::repeat_n(Item::Label, players));
    items.push(Item::Spacer);
    let start = items.len();
    items.extend(settings_items());
    let end = items.len();
    items.push(Item::Foot);
    (items, start..end)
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
        items.extend(std::iter::repeat_n(Item::Label, players));
        items.push(Item::Label);
    }
    items.push(Item::Button);
    items.push(Item::Button);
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

    fn check(
        screen: (i32, i32),
        metrics: &MenuMetrics,
        items: &[Item],
        right: Option<Range<usize>>,
    ) {
        let plan = MenuPlan::new(screen, metrics, items, right);
        for (index, slot) in plan.slots().iter().enumerate() {
            if matches!(items[index], Item::Spacer | Item::Fill) {
                continue;
            }
            for (columns, column, span) in [(1, 0, 1), (2, 0, 1), (2, 1, 1), (3, 2, 1), (2, 0, 2)] {
                let rect = slot.cell(metrics, columns, column, span);
                assert!(inside(&rect, screen), "{screen:?} {index} {rect:?}");
            }
        }
        for (index, a) in plan.slots().iter().enumerate() {
            if matches!(items[index], Item::Spacer | Item::Fill) {
                continue;
            }
            let a = a.cell(metrics, 1, 0, 1);
            for (other, b) in plan.slots().iter().enumerate().skip(index + 1) {
                if matches!(items[other], Item::Spacer | Item::Fill) {
                    continue;
                }
                assert!(
                    !a.intersects(&b.cell(metrics, 1, 0, 1)),
                    "{screen:?} {index} {other}"
                );
            }
        }
    }

    fn check_every_screen(metrics: &MenuMetrics, screen: (i32, i32)) {
        check(screen, metrics, &titled_items(6), None);
        check(screen, metrics, &titled_items(3), None);
        let compact = crate::compact_plan::is_compact(screen, *metrics);
        if !compact {
            let (items, right) = setup_items();
            check(screen, metrics, &items, Some(right));
        }
        for players in [1, 2, 3, 4] {
            if !compact {
                let (items, right) = host_items(players);
                check(screen, metrics, &items, Some(right));
            }
            check(screen, metrics, &client_items(players, false), None);
        }
        check(screen, metrics, &client_items(0, true), None);
        check(screen, metrics, &join_items(), None);
        for lines in [0, 2, 4] {
            check(screen, metrics, &result_items(lines), None);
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
            let mut plan = MenuPlan::new(screen, &metrics, &join_items(), None);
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
            let plan = MenuPlan::new((1280, 720), &metrics, &titled_items(4), None);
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
            let plan = MenuPlan::new(screen, &metrics, &titled_items(6), None);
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
            let plan = MenuPlan::new(screen, &metrics, &items, None);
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

    fn visible_center(plan: &MenuPlan, metrics: &MenuMetrics, items: &[Item]) -> i32 {
        let cells: Vec<Rect> = plan
            .slots()
            .iter()
            .zip(items)
            .filter(|(_, item)| !matches!(item, Item::Spacer | Item::Fill))
            .map(|(slot, _)| slot.cell(metrics, 1, 0, 1))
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
                let plan = MenuPlan::new(screen, &metrics, &items, None);
                let offset = (visible_center(&plan, &metrics, &items) - screen.1 / 2).abs();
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
            let plan = MenuPlan::new(screen, &metrics, &titled_items(6), None);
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
        let plan = MenuPlan::new((844, 390), &touch, &titled_items(3), None);
        let slots = plan.slots();
        assert_eq!(slots[2].top - (slots[1].top + slots[1].height), 4 * 2);
        let plan = MenuPlan::new((800, 600), &mouse, &titled_items(3), None);
        let slots = plan.slots();
        assert_eq!(slots[2].top - (slots[1].top + slots[1].height), 3);
    }

    #[test]
    fn tall_screens_split_into_two_columns_only_when_needed() {
        let metrics = MenuMetrics {
            scale: 2,
            coarse: true,
        };
        let (items, right) = setup_items();
        assert!(MenuPlan::new((1024, 360), &metrics, &items, Some(right.clone())).is_split());
        let desktop = MenuMetrics {
            scale: 1,
            coarse: false,
        };
        let (items, right) = setup_items();
        assert!(MenuPlan::new((800, 600), &desktop, &items, Some(right.clone())).is_split());
        assert!(!MenuPlan::new((400, 800), &desktop, &items, Some(right)).is_split());
    }

    fn every_plan(compact: bool) -> Vec<(Vec<Item>, Option<Range<usize>>)> {
        let mut plans = vec![
            (titled_items(6), None),
            (titled_items(3), None),
            (join_items(), None),
            (result_items(4), None),
            (client_items(3, false), None),
        ];
        if compact {
            return plans;
        }
        let (items, right) = setup_items();
        plans.push((items, Some(right)));
        for players in [1, 2, 3, 4] {
            let (items, right) = host_items(players);
            plans.push((items, Some(right)));
        }
        plans
    }

    #[test]
    fn cards_stay_on_screen_around_their_content() {
        for screen in PHONES.into_iter().chain(DESKTOPS) {
            let coarse = PHONES.contains(&screen);
            let scale = crate::layout::ui_scale(screen, coarse);
            let metrics = MenuMetrics { scale, coarse };
            for (items, right) in every_plan(crate::compact_plan::is_compact(screen, metrics)) {
                let plan = MenuPlan::new(screen, &metrics, &items, right);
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
    fn setup_has_two_blocks_and_a_bottom_foot() {
        let (items, right) = setup_items();
        for (screen, coarse, scale) in [((800, 600), false, 1), ((1024, 768), true, 2)] {
            let metrics = MenuMetrics { scale, coarse };
            let plan = MenuPlan::new(screen, &metrics, &items, Some(right.clone()));
            assert_eq!(plan.cards(&metrics, screen).len(), 2);
            let foot = plan.slots().last().unwrap();
            let lowest = plan
                .slots()
                .iter()
                .map(|slot| slot.top + slot.height)
                .max()
                .unwrap();
            assert_eq!(foot.top + foot.height, lowest);
        }
    }

    #[test]
    fn local_and_host_cards_share_their_top_and_height_with_a_centered_foot() {
        for screen in DESKTOPS {
            let scale = crate::layout::ui_scale(screen, false);
            let metrics = MenuMetrics {
                scale,
                coarse: false,
            };
            for (items, right) in [setup_items(), host_items(3)] {
                let plan = MenuPlan::new(screen, &metrics, &items, Some(right));
                assert!(plan.is_split());
                let cards = plan.cards(&metrics, screen);
                assert_eq!(cards.len(), 2, "{screen:?}");
                assert_eq!(cards[0].y, cards[1].y, "{screen:?}");
                assert_eq!(cards[0].h, cards[1].h, "{screen:?}");
                let title = plan.slots()[0].cell(&metrics, 1, 0, 1);
                assert!(title.y + title.h <= cards[0].y, "{screen:?}");
                assert_eq!(title.x + title.w / 2, screen.0 / 2, "{screen:?}");
                let foot = plan.slots().last().unwrap().cell(&metrics, 2, 0, 2);
                assert!(foot.y >= cards[0].y + cards[0].h, "{screen:?}");
                let block_left = cards[0].x.min(cards[1].x);
                let block_right = (cards[0].x + cards[0].w).max(cards[1].x + cards[1].w);
                let gap_left = foot.x - block_left;
                let gap_right = block_right - (foot.x + foot.w);
                assert!(
                    (gap_left - gap_right).abs() <= 2 * metrics.pad() * scale,
                    "{screen:?}"
                );
                assert!(foot.w >= (block_right - block_left) / 2, "{screen:?}");
            }
        }
    }

    #[test]
    fn setup_offers_every_seat_slot_and_one_remove_button() {
        let (items, right) = setup_items();
        let buttons = items[..right.start]
            .iter()
            .filter(|item| **item == Item::Button)
            .count();
        assert_eq!(buttons, MAX_SEATS + 1);
    }

    #[test]
    fn setup_left_block_matches_the_right_block_height() {
        for (scale, coarse) in [(1, false), (2, true)] {
            let metrics = MenuMetrics { scale, coarse };
            let (items, right) = setup_items();
            let mut stacked = 0;
            for screen in PHONES.into_iter().chain(DESKTOPS) {
                let plan = MenuPlan::new(screen, &metrics, &items, Some(right.clone()));
                if !plan.stacked {
                    continue;
                }
                stacked += 1;
                let remove = plan.slots()[right.start - 2];
                let last = plan.slots()[right.end - 1];
                assert_eq!(
                    remove.top + remove.height,
                    last.top + last.height,
                    "{screen:?}"
                );
            }
            assert!(stacked > 0);
        }
    }

    #[test]
    fn titled_menu_keeps_its_title_close_to_the_first_button() {
        let metrics = MenuMetrics {
            scale: 2,
            coarse: false,
        };
        let plan = MenuPlan::new((1280, 720), &metrics, &titled_items(4), None);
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
        let plan = MenuPlan::new((300, 390), &metrics, &titled_items(1), None);
        let rect = plan.slots()[1].cell(&metrics, 1, 0, 1);
        assert!(rect.x >= 0 && rect.x + rect.w <= 300);
    }
}
