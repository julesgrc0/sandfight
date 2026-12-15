use crate::layout::Rect;
use std::ops::Range;

pub const MENU_WIDTH: i32 = 200;
pub const MENU_GAP: i32 = 2;
const EDGE: i32 = 4;
const COARSE_BUTTON: i32 = 20;
const COARSE_LABEL: i32 = 10;
const FINE_BUTTON: i32 = 16;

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
    Spacer,
}

impl MenuMetrics {
    pub fn button(&self) -> i32 {
        if self.coarse {
            COARSE_BUTTON
        } else {
            FINE_BUTTON
        }
    }

    fn label(&self) -> i32 {
        if self.coarse {
            COARSE_LABEL
        } else {
            FINE_BUTTON
        }
    }

    fn height(&self, item: Item) -> i32 {
        match item {
            Item::Button | Item::Big => self.button(),
            Item::Label => self.label(),
            Item::Spacer => 0,
        }
    }

    fn pitch(&self, item: Item, split: bool) -> i32 {
        let row = self.button() + MENU_GAP;
        match item {
            Item::Button => row,
            Item::Label => self.label() + MENU_GAP,
            Item::Big if self.coarse => row,
            Item::Big => 2 * row,
            Item::Spacer if split => 0,
            Item::Spacer => row,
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
        let gap = MENU_GAP * scale;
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
    split: bool,
    rise: i32,
}

impl MenuPlan {
    pub fn new(
        screen: (i32, i32),
        metrics: &MenuMetrics,
        items: &[Item],
        right: Option<Range<usize>>,
    ) -> MenuPlan {
        let scale = metrics.scale;
        let single: i32 = items.iter().map(|item| metrics.pitch(*item, false)).sum();
        let split = right.is_some() && single * scale > screen.1;
        let range = right.filter(|_| split).unwrap_or(0..0);
        let in_right = |index: usize| range.contains(&index);
        let heights = |on_right: bool| -> i32 {
            items
                .iter()
                .enumerate()
                .filter(|(index, _)| !split || in_right(*index) == on_right)
                .map(|(_, item)| metrics.pitch(*item, split))
                .sum::<i32>()
                * scale
        };
        let tallest = if split {
            heights(false).max(heights(true))
        } else {
            heights(false)
        };
        let top = ((screen.1 - tallest) / 2).max(0);
        let half = screen.0 / 2;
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
        let mut used = [0, 0];
        let slots = items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let on_right = split && in_right(index);
                let column = usize::from(on_right);
                let slot = Slot {
                    area: area(on_right),
                    top: top + used[column],
                    height: metrics.height(*item) * scale,
                };
                used[column] += metrics.pitch(*item, split) * scale;
                slot
            })
            .collect();
        MenuPlan {
            slots,
            cursor: 0,
            split,
            rise: 0,
        }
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

    pub fn take(&mut self) -> Slot {
        let slot = self.slots[self.cursor.min(self.slots.len() - 1)];
        self.cursor += 1;
        Slot {
            top: slot.top + self.rise,
            ..slot
        }
    }
}

pub fn settings_items(coarse: bool) -> Vec<Item> {
    let mut items = vec![
        Item::Label,
        Item::Button,
        Item::Label,
        Item::Button,
        Item::Label,
        Item::Button,
        Item::Label,
        Item::Button,
        Item::Button,
    ];
    if coarse {
        items.push(Item::Button);
    }
    items
}

pub fn setup_items(seats: usize, coarse: bool) -> (Vec<Item>, Range<usize>) {
    let mut items = vec![Item::Label];
    items.extend(std::iter::repeat_n(Item::Button, seats));
    items.push(Item::Button);
    let start = items.len();
    items.extend(settings_items(coarse));
    let end = items.len();
    items.push(Item::Spacer);
    items.push(Item::Button);
    (items, start..end)
}

pub fn host_items(players: usize, coarse: bool) -> (Vec<Item>, Range<usize>) {
    let mut items = vec![
        Item::Label,
        Item::Label,
        Item::Big,
        Item::Button,
        Item::Label,
    ];
    items.extend(std::iter::repeat_n(Item::Label, players));
    let start = items.len();
    items.extend(settings_items(coarse));
    let end = items.len();
    items.push(Item::Button);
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
    ]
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
            if items[index] == Item::Spacer {
                continue;
            }
            for (columns, column, span) in [(1, 0, 1), (2, 0, 1), (2, 1, 1), (3, 2, 1), (2, 0, 2)] {
                let rect = slot.cell(metrics, columns, column, span);
                assert!(inside(&rect, screen), "{screen:?} {index} {rect:?}");
            }
        }
        for (index, a) in plan.slots().iter().enumerate() {
            if items[index] == Item::Spacer {
                continue;
            }
            let a = a.cell(metrics, 1, 0, 1);
            for (other, b) in plan.slots().iter().enumerate().skip(index + 1) {
                if items[other] == Item::Spacer {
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
        let coarse = metrics.coarse;
        check(screen, metrics, &titled_items(6), None);
        check(screen, metrics, &titled_items(3), None);
        for seats in [2, 3, 4] {
            let (items, right) = setup_items(seats, coarse);
            check(screen, metrics, &items, Some(right));
        }
        for players in [1, 2, 3, 4] {
            let (items, right) = host_items(players, coarse);
            check(screen, metrics, &items, Some(right));
            check(screen, metrics, &client_items(players, false), None);
        }
        check(screen, metrics, &client_items(0, true), None);
        check(screen, metrics, &join_items(), None);
        for lines in [0, 2, 4] {
            check(screen, metrics, &result_items(lines), None);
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
            let scale = if screen.0 >= 1100 { 2 } else { 1 };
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
    fn touch_buttons_are_at_least_forty_css_pixels_tall() {
        for screen in PHONES {
            let metrics = MenuMetrics {
                scale: 2,
                coarse: true,
            };
            let plan = MenuPlan::new(screen, &metrics, &titled_items(6), None);
            for slot in &plan.slots()[1..] {
                assert!(slot.height >= 40, "{screen:?} {}", slot.height);
            }
        }
    }

    #[test]
    fn tall_screens_split_into_two_columns_only_when_needed() {
        let metrics = MenuMetrics {
            scale: 2,
            coarse: true,
        };
        let (items, right) = setup_items(4, true);
        assert!(MenuPlan::new((844, 390), &metrics, &items, Some(right.clone())).is_split());
        let desktop = MenuMetrics {
            scale: 1,
            coarse: false,
        };
        let (items, right) = setup_items(4, false);
        assert!(!MenuPlan::new((800, 600), &desktop, &items, Some(right)).is_split());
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
