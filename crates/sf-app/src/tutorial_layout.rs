use crate::layout::Rect;
use crate::menu_plan::{EDGE, MenuMetrics};
use sf_game::WeaponCategory;

const PAGE_WIDTH: i32 = 620;
const TABS_WIDTH: i32 = 480;
const BACK: i32 = 80;
const COUNT: i32 = 62;
const HEADING: i32 = 76;
const CARD_GAP: i32 = 5;
const SHELF: i32 = 5;
const SHELVES: i32 = 4;
const ELEMENTS: i32 = 10;
const PAGE_TAB: i32 = 150;
const PHONE_TABS: i32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TutorialTab {
    Weapons(WeaponCategory),
    Elements,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardFace {
    Tall,
    Wide,
}

impl CardFace {
    fn smallest(self) -> (i32, i32) {
        match self {
            CardFace::Tall => (76, 52),
            CardFace::Wide => (96, 29),
        }
    }

    fn element_smallest(self) -> (i32, i32) {
        match self {
            CardFace::Tall => (48, 42),
            CardFace::Wide => (80, 32),
        }
    }

    fn tallest(self) -> i32 {
        match self {
            CardFace::Tall => 92,
            CardFace::Wide => 56,
        }
    }
}

const PAGES: [(i32, CardFace); 4] = [
    (SHELF, CardFace::Tall),
    (3, CardFace::Wide),
    (2, CardFace::Wide),
    (1, CardFace::Wide),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shelf {
    pub category: WeaponCategory,
    pub heading: Option<Rect>,
    pub cards: Vec<Rect>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TutorialLayout {
    pub scale: i32,
    pub back: Rect,
    pub title: Rect,
    pub count: Rect,
    pub tabs: Vec<Rect>,
    pub shelves: Vec<Shelf>,
    pub elements: Vec<Rect>,
    pub face: CardFace,
}

struct Cards {
    area: Rect,
    columns: i32,
    rows: i32,
    size: (i32, i32),
}

impl Cards {
    fn fitting(
        area: Rect,
        columns: i32,
        rows: i32,
        face: CardFace,
        smallest: (i32, i32),
    ) -> Option<Cards> {
        let share = |room: i32, count: i32| (room - CARD_GAP * (count - 1)) / count;
        let size = (
            share(area.w, columns),
            share(area.h, rows).min(face.tallest()),
        );
        (size.0 >= smallest.0 && size.1 >= smallest.1).then_some(Cards {
            area,
            columns,
            rows,
            size,
        })
    }

    fn cell(&self, index: i32) -> Rect {
        let used = self.rows * (self.size.1 + CARD_GAP) - CARD_GAP;
        let top = self.area.y + (self.area.h - used) / 2;
        Rect {
            x: self.area.x + index % self.columns * (self.size.0 + CARD_GAP),
            y: top + index / self.columns * (self.size.1 + CARD_GAP),
            w: self.size.0,
            h: self.size.1,
        }
    }
}

fn centered(screen_width: i32, width: i32, y: i32, height: i32) -> Rect {
    let w = width.min(screen_width - 2 * EDGE);
    Rect {
        x: (screen_width - w) / 2,
        y,
        w,
        h: height,
    }
}

fn whole_page(body: Rect) -> Option<(Vec<Shelf>, CardFace)> {
    let area = Rect {
        x: body.x + HEADING + CARD_GAP,
        w: body.w - HEADING - CARD_GAP,
        ..body
    };
    let face = CardFace::Tall;
    let cards = Cards::fitting(area, SHELF, SHELVES, face, face.smallest())?;
    let shelves = WeaponCategory::ALL
        .into_iter()
        .zip(0..)
        .map(|(category, row)| Shelf {
            category,
            heading: Some(Rect {
                x: body.x,
                w: HEADING,
                ..cards.cell(row * SHELF)
            }),
            cards: (0..SHELF)
                .map(|column| cards.cell(row * SHELF + column))
                .collect(),
        })
        .collect();
    Some((shelves, face))
}

fn arranged(body: Rect, count: i32, smallest: fn(CardFace) -> (i32, i32)) -> (Vec<Rect>, CardFace) {
    let found = PAGES.into_iter().find_map(|(columns, face)| {
        let rows = (count + columns - 1) / columns;
        Some((
            Cards::fitting(body, columns, rows, face, smallest(face))?,
            face,
        ))
    });
    let (cards, face) = found.unwrap_or((
        Cards {
            area: body,
            columns: 1,
            rows: count,
            size: (body.w, ((body.h - CARD_GAP * (count - 1)) / count).max(1)),
        },
        CardFace::Wide,
    ));
    ((0..count).map(|index| cards.cell(index)).collect(), face)
}

impl TutorialLayout {
    fn mapped(self, place: impl Fn(Rect) -> Rect + Copy) -> TutorialLayout {
        TutorialLayout {
            back: place(self.back),
            title: place(self.title),
            count: place(self.count),
            tabs: self.tabs.into_iter().map(place).collect(),
            elements: self.elements.into_iter().map(place).collect(),
            shelves: self
                .shelves
                .into_iter()
                .map(|shelf| Shelf {
                    category: shelf.category,
                    heading: shelf.heading.map(place),
                    cards: shelf.cards.into_iter().map(place).collect(),
                })
                .collect(),
            ..self
        }
    }

    pub fn shifted(self, dx: i32, dy: i32) -> TutorialLayout {
        self.mapped(|rect| rect.shifted(dx, dy))
    }
}

pub fn tutorial_layout(
    screen: (i32, i32),
    metrics: &MenuMetrics,
    shown: TutorialTab,
) -> TutorialLayout {
    let scale = metrics.scale;
    let (width, height) = (screen.0 / scale, screen.1 / scale);
    let button = metrics.button();
    let gap = metrics.gap() + 2;
    let bar = centered(width, PAGE_WIDTH, EDGE, button);
    let back = Rect { w: BACK, ..bar };
    let count = Rect {
        x: bar.x + bar.w - COUNT,
        w: COUNT,
        ..bar
    };
    let title = Rect {
        x: back.x + back.w + gap,
        w: count.x - back.x - back.w - 2 * gap,
        ..bar
    };
    let below = |top: i32| centered(width, PAGE_WIDTH, top, height - EDGE - 2 - top);
    let first = bar.y + bar.h + gap;
    let under = below(first + button + gap);
    let row_of = |total: i32, parts: i32| {
        let row = centered(width, total, first, button);
        let tab = (row.w - gap * (parts - 1)) / parts;
        (0..parts)
            .map(|index| Rect {
                x: row.x + index * (tab + gap),
                w: tab,
                ..row
            })
            .collect::<Vec<_>>()
    };
    let large = whole_page(under);
    let tabs = if large.is_some() {
        row_of(2 * PAGE_TAB + gap, 2)
    } else {
        row_of(TABS_WIDTH, PHONE_TABS)
    };
    let (shelves, elements, face) = match shown {
        TutorialTab::Elements => {
            let body = below(first + button + CARD_GAP);
            let (cards, face) = arranged(body, ELEMENTS, CardFace::element_smallest);
            (Vec::new(), cards, face)
        }
        TutorialTab::Weapons(category) => match large {
            Some((shelves, face)) => (shelves, Vec::new(), face),
            None => {
                let (cards, face) = arranged(under, SHELF, CardFace::smallest);
                let shelf = Shelf {
                    category,
                    heading: None,
                    cards,
                };
                (vec![shelf], Vec::new(), face)
            }
        },
    };
    TutorialLayout {
        scale,
        back,
        title,
        count,
        tabs,
        shelves,
        elements,
        face,
    }
    .mapped(|rect| rect.scaled(scale))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fit::fit_text;
    use crate::layout::{Insets, safe_area, ui_scale};
    use crate::safe_layout::{NOTCHES, SAFE_SCREENS};
    use crate::setup_layout::TEST_SCREENS;
    use sf_assets::Font;
    use sf_game::WeaponKind;

    fn layout_of(screen: (i32, i32), coarse: bool, shown: TutorialTab) -> TutorialLayout {
        let metrics = MenuMetrics {
            scale: ui_scale(screen, coarse),
            coarse,
        };
        tutorial_layout(screen, &metrics, shown)
    }

    fn weapons(category: WeaponCategory) -> TutorialTab {
        TutorialTab::Weapons(category)
    }

    fn cases() -> Vec<((i32, i32), Insets, bool)> {
        TEST_SCREENS
            .into_iter()
            .map(|(screen, coarse)| (screen, Insets::default(), coarse))
            .chain(
                SAFE_SCREENS
                    .into_iter()
                    .flat_map(|screen| NOTCHES.into_iter().map(move |notch| (screen, notch, true))),
            )
            .collect()
    }

    fn rects(layout: &TutorialLayout) -> Vec<Rect> {
        let mut rects = vec![layout.back, layout.title, layout.count];
        rects.extend(&layout.tabs);
        rects.extend(&layout.elements);
        for shelf in &layout.shelves {
            rects.extend(shelf.heading);
            rects.extend(&shelf.cards);
        }
        rects
    }

    #[test]
    fn nothing_overlaps_nor_leaves_the_screen() {
        for (screen, insets, coarse) in cases() {
            let area = safe_area(screen, insets.balanced());
            for shown in [weapons(WeaponCategory::Tools), TutorialTab::Elements] {
                let layout = layout_of((area.w, area.h), coarse, shown);
                let rects = rects(&layout);
                for (index, rect) in rects.iter().enumerate() {
                    assert!(rect.x >= 0 && rect.y >= 0, "{screen:?} {rect:?}");
                    assert!(rect.x + rect.w <= area.w, "{screen:?} {rect:?}");
                    assert!(rect.y + rect.h <= area.h, "{screen:?} {rect:?}");
                    for other in &rects[index + 1..] {
                        assert!(!rect.intersects(other), "{screen:?} {rect:?} {other:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn cards_never_shrink_below_their_face() {
        for (screen, insets, coarse) in cases() {
            let area = safe_area(screen, insets.balanced());
            for shown in [weapons(WeaponCategory::Shots), TutorialTab::Elements] {
                let layout = layout_of((area.w, area.h), coarse, shown);
                let (width, height) = match shown {
                    TutorialTab::Elements => layout.face.element_smallest(),
                    TutorialTab::Weapons(_) => layout.face.smallest(),
                };
                let shelved = layout.shelves.iter().flat_map(|shelf| &shelf.cards);
                for card in shelved.chain(&layout.elements) {
                    assert!(card.w >= width * layout.scale, "{screen:?} {card:?}");
                    assert!(card.h >= height * layout.scale, "{screen:?} {card:?}");
                }
            }
        }
    }

    #[test]
    fn a_large_screen_shows_every_weapon_and_a_phone_one_category() {
        let desktop = layout_of((1280, 720), false, weapons(WeaponCategory::Shots));
        assert_eq!(desktop.tabs.len(), 2);
        assert_eq!(desktop.shelves.len(), 4);
        assert_eq!(desktop.shelves[2].category, WeaponCategory::Materials);
        let phone = layout_of((844, 390), true, weapons(WeaponCategory::Materials));
        assert_eq!(phone.tabs.len(), 5);
        assert_eq!(phone.shelves.len(), 1);
        assert_eq!(phone.shelves[0].category, WeaponCategory::Materials);
        assert_eq!(phone.shelves[0].cards.len(), 5);
        let upright = layout_of((390, 844), true, weapons(WeaponCategory::Shots));
        assert_eq!(upright.face, CardFace::Wide);
        assert_eq!(upright.shelves[0].cards[0].x, upright.shelves[0].cards[4].x);
    }

    #[test]
    fn the_ten_elements_lie_five_by_two_on_its_side_and_two_by_five_upright() {
        let columns = |screen, coarse| {
            let layout = layout_of(screen, coarse, TutorialTab::Elements);
            assert_eq!(layout.elements.len(), 10);
            let top = layout.elements[0].y;
            layout.elements.iter().filter(|card| card.y == top).count()
        };
        for screen in [(1280, 720), (1024, 768), (844, 390)] {
            assert_eq!(columns(screen, screen.0 < 1280), 5, "{screen:?}");
        }
        for screen in [(390, 844), (360, 800)] {
            assert_eq!(columns(screen, true), 2, "{screen:?}");
        }
    }

    fn name_room(face: CardFace, width: i32) -> i32 {
        match face {
            CardFace::Tall => width - 6,
            CardFace::Wide if width >= 120 => width - 44,
            CardFace::Wide => width - 28,
        }
    }

    #[test]
    fn every_weapon_name_fits_its_card() {
        let font = Font::load();
        let measure = |text: &str| text.chars().map(|ch| font.advance(ch) as i32).sum();
        let mut cut = Vec::new();
        for (screen, insets, coarse) in cases() {
            let area = safe_area(screen, insets.balanced());
            let layout = layout_of((area.w, area.h), coarse, weapons(WeaponCategory::Shots));
            let card = layout.shelves[0].cards[0];
            let width = card.w / layout.scale;
            let room = name_room(layout.face, width);
            for weapon in WeaponKind::ALL {
                let name = weapon.spec().name_fr;
                let fitted = fit_text(name, room, 2, measure);
                let tall = fitted.line_count() as i32 * font.height() as i32;
                let body = card.h / layout.scale;
                if !fitted.is_whole() || tall > body {
                    cut.push((screen, insets, layout.face, width, body, name));
                }
            }
        }
        assert!(cut.is_empty(), "{cut:?}");
    }
}
