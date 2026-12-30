use crate::layout::Rect;
use crate::menu_plan::{EDGE, MenuMetrics};
use serde::{Deserialize, Serialize};
use sf_game::WeaponCategory;

const PAGE_WIDTH: i32 = 620;
const TABS_WIDTH: i32 = 480;
const BACK: i32 = 80;
const COUNT: i32 = 74;
const HEADING: i32 = 76;
const CARD_GAP: i32 = 5;
const SHELF: i32 = 5;
const SHELVES: i32 = 6;
const CROWDED_CARD_WIDTH: i32 = 75;
const SHELVED_CARD_HEIGHT: i32 = 44;
const ELEMENTS: i32 = 10;
const PAGE_TAB: i32 = 150;
const VEHICLE_CARDS: i32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TutorialTab {
    Weapons(WeaponCategory),
    Vehicles,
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

const NARROW_PAGES: [(i32, CardFace); 3] = [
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
    pub pages: Vec<Rect>,
    pub categories: Vec<Rect>,
    pub shelves: Vec<Shelf>,
    pub vehicles: Vec<Rect>,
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

    fn shared_width(&self, count: i32) -> i32 {
        let span = self.columns * (self.size.0 + CARD_GAP) - CARD_GAP;
        (span - CARD_GAP * (count - 1)) / count
    }

    fn row(&self, row: i32, count: i32) -> Vec<Rect> {
        let first = self.cell(row * self.columns);
        let width = self.shared_width(count);
        (0..count)
            .map(|column| Rect {
                x: first.x + column * (width + CARD_GAP),
                w: width,
                ..first
            })
            .collect()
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
    let smallest = (face.smallest().0, SHELVED_CARD_HEIGHT);
    let cards = Cards::fitting(area, SHELF, SHELVES, face, smallest)?;
    let crowded = WeaponCategory::ALL.map(|category| category.weapons().len() as i32);
    if crowded
        .into_iter()
        .any(|count| count > SHELF && cards.shared_width(count) < CROWDED_CARD_WIDTH)
    {
        return None;
    }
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
            cards: cards.row(row, category.weapons().len() as i32),
        })
        .collect();
    Some((shelves, face))
}

fn arranged(
    body: Rect,
    count: i32,
    widest: i32,
    smallest: fn(CardFace) -> (i32, i32),
) -> (Vec<Rect>, CardFace) {
    let pages = std::iter::once((widest, CardFace::Tall)).chain(NARROW_PAGES);
    let found = pages.into_iter().find_map(|(columns, face)| {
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
            pages: self.pages.into_iter().map(place).collect(),
            categories: self.categories.into_iter().map(place).collect(),
            vehicles: self.vehicles.into_iter().map(place).collect(),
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

pub fn page_face(
    width: &dyn Fn(&str) -> i32,
    name: &str,
    count: &str,
    iconed: i32,
) -> (String, bool) {
    let counted = format!("{name} {count}");
    if width(&counted) <= iconed {
        (counted, true)
    } else {
        (name.to_string(), width(name) <= iconed)
    }
}

pub fn tutorial_layout(
    screen: (i32, i32),
    metrics: &MenuMetrics,
    shown: TutorialTab,
    lessons_label: i32,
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
    let row_of = |total: i32, parts: i32, top: i32| {
        let row = centered(width, total, top, button);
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
    let categories = WeaponCategory::ALL.len() as i32;
    let second = first + button + gap;
    let mut body_top = second;
    let mut pages_end = first + button;
    let (pages, sorted) = if large.is_some() {
        (row_of(3 * PAGE_TAB + 2 * gap, 3, first), Vec::new())
    } else if screen.1 > screen.0 {
        pages_end = second + button;
        body_top = pages_end + gap;
        let sorted = if matches!(shown, TutorialTab::Weapons(_)) {
            let categories_top = body_top;
            body_top += button + gap;
            row_of(TABS_WIDTH, categories, categories_top)
        } else {
            Vec::new()
        };
        let mut pages = row_of(TABS_WIDTH, 2, first);
        pages.extend(row_of(TABS_WIDTH, 1, second));
        (pages, sorted)
    } else {
        let row = centered(width, TABS_WIDTH, first, button);
        let label = (lessons_label + scale - 1) / scale;
        let lessons = label + 2 * metrics.text_pad();
        let vehicles = button;
        let tab = (row.w - lessons - vehicles - gap * (categories + 1)) / categories;
        let sorted = (0..categories)
            .map(|index| Rect {
                x: row.x + index * (tab + gap),
                w: tab,
                ..row
            })
            .collect();
        let lessons = Rect {
            x: row.x + row.w - lessons,
            w: lessons,
            ..row
        };
        let vehicles = Rect {
            x: lessons.x - gap - vehicles,
            w: vehicles,
            ..row
        };
        (vec![vehicles, lessons], sorted)
    };
    let mut vehicles = Vec::new();
    let (shelves, elements, face) = match shown {
        TutorialTab::Vehicles => {
            let body = below(pages_end + CARD_GAP);
            let (cards, face) = arranged(body, VEHICLE_CARDS, VEHICLE_CARDS, CardFace::smallest);
            vehicles = cards;
            (Vec::new(), Vec::new(), face)
        }
        TutorialTab::Elements => {
            let body = below(pages_end + CARD_GAP);
            let (cards, face) = arranged(body, ELEMENTS, SHELF, CardFace::element_smallest);
            (Vec::new(), cards, face)
        }
        TutorialTab::Weapons(category) => match large {
            Some((shelves, face)) => (shelves, Vec::new(), face),
            None => {
                let count = category.weapons().len() as i32;
                let (cards, face) = arranged(below(body_top), count, count, CardFace::smallest);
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
        pages,
        categories: sorted,
        shelves,
        vehicles,
        elements,
        face,
    }
    .mapped(|rect| rect.scaled(scale))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fit::fit_text;
    use crate::layout::{safe_area, ui_scale};
    use crate::safe_layout::layout_cases as cases;
    use sf_assets::Font;

    fn lessons_width(scale: i32) -> i32 {
        let font = Font::load();
        let advance: u32 = "Bac à sable".chars().map(|ch| font.advance(ch)).sum();
        advance as i32 * scale
    }

    fn layout_of(screen: (i32, i32), coarse: bool, shown: TutorialTab) -> TutorialLayout {
        let metrics = MenuMetrics {
            scale: ui_scale(screen, coarse),
            coarse,
        };
        tutorial_layout(screen, &metrics, shown, lessons_width(metrics.scale))
    }

    fn weapons(category: WeaponCategory) -> TutorialTab {
        TutorialTab::Weapons(category)
    }

    fn rects(layout: &TutorialLayout) -> Vec<Rect> {
        let mut rects = vec![layout.back, layout.title, layout.count];
        rects.extend(&layout.pages);
        rects.extend(&layout.categories);
        rects.extend(&layout.elements);
        rects.extend(&layout.vehicles);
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
            for shown in [
                weapons(WeaponCategory::Tools),
                TutorialTab::Vehicles,
                TutorialTab::Elements,
            ] {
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
            for shown in [
                weapons(WeaponCategory::Shots),
                weapons(WeaponCategory::Tools),
                TutorialTab::Vehicles,
                TutorialTab::Elements,
            ] {
                let layout = layout_of((area.w, area.h), coarse, shown);
                let (width, height) = match shown {
                    TutorialTab::Elements => layout.face.element_smallest(),
                    TutorialTab::Weapons(_) | TutorialTab::Vehicles => layout.face.smallest(),
                };
                let shelved = layout.shelves.iter().flat_map(|shelf| {
                    let crowded = shelf.heading.is_some() && shelf.cards.len() > SHELF as usize;
                    let width = if crowded { CROWDED_CARD_WIDTH } else { width };
                    let height = if shelf.heading.is_some() {
                        SHELVED_CARD_HEIGHT
                    } else {
                        height
                    };
                    shelf.cards.iter().map(move |card| (card, width, height))
                });
                let elements = layout.elements.iter().chain(&layout.vehicles);
                let elements = elements.map(|card| (card, width, height));
                for (card, width, height) in shelved.chain(elements) {
                    assert!(card.w >= width * layout.scale, "{screen:?} {card:?}");
                    assert!(card.h >= height * layout.scale, "{screen:?} {card:?}");
                }
            }
        }
    }

    #[test]
    fn the_vehicle_page_holds_one_card_per_vehicle() {
        for (screen, insets, coarse) in cases() {
            let area = safe_area(screen, insets.balanced());
            let layout = layout_of((area.w, area.h), coarse, TutorialTab::Vehicles);
            assert_eq!(layout.vehicles.len(), 2, "{screen:?}");
            assert!(layout.shelves.is_empty() && layout.elements.is_empty());
        }
    }

    #[test]
    fn a_large_screen_shows_every_weapon_and_a_phone_one_category() {
        let desktop = layout_of((1280, 720), false, weapons(WeaponCategory::Shots));
        assert_eq!((desktop.pages.len(), desktop.categories.len()), (3, 0));
        assert_eq!(desktop.shelves.len(), 6);
        assert_eq!(desktop.shelves[2].category, WeaponCategory::Materials);
        let phone = layout_of((844, 390), true, weapons(WeaponCategory::Materials));
        assert_eq!((phone.pages.len(), phone.categories.len()), (2, 6));
        assert_eq!(phone.shelves.len(), 1);
        assert_eq!(phone.shelves[0].category, WeaponCategory::Materials);
        assert_eq!(phone.shelves[0].cards.len(), 6);
        let upright = layout_of((390, 844), true, weapons(WeaponCategory::Shots));
        assert_eq!(upright.face, CardFace::Wide);
        assert_eq!(upright.shelves[0].cards[0].x, upright.shelves[0].cards[3].x);
    }

    #[test]
    fn the_six_tools_share_the_width_of_a_five_card_shelf() {
        for screen in [(1280, 720), (2048, 1536)] {
            let page = layout_of(screen, false, weapons(WeaponCategory::Shots));
            let [shots, tools] = [&page.shelves[0].cards, &page.shelves[4].cards];
            assert_eq!(tools.len(), 6, "{screen:?}");
            assert_eq!(tools[0].x, shots[0].x);
            let shelf = |count: usize| {
                let cards = &page.shelves[count].cards;
                let last = cards[cards.len() - 1];
                last.x + last.w - cards[0].x
            };
            assert!((shelf(2) - shelf(4)).abs() < 6 * page.scale, "{screen:?}");
            for card in tools {
                assert_eq!(card.w, tools[0].w);
                assert!(
                    card.w >= CROWDED_CARD_WIDTH * page.scale,
                    "{screen:?} {card:?}"
                );
            }
        }
        let phone = layout_of((844, 390), true, weapons(WeaponCategory::Tools));
        let (width, height) = phone.face.smallest();
        assert_eq!(phone.shelves[0].cards.len(), 6);
        for card in &phone.shelves[0].cards {
            assert!(card.w >= width * phone.scale && card.h >= height * phone.scale);
        }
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

    fn cards(layout: &TutorialLayout) -> Vec<Rect> {
        let shelved = layout.shelves.iter().flat_map(|shelf| &shelf.cards);
        shelved.chain(&layout.elements).copied().collect()
    }

    #[test]
    fn a_phone_on_its_side_names_the_lessons_beside_the_six_categories() {
        for (screen, insets, coarse) in cases() {
            let area = safe_area(screen, insets.balanced());
            let size = (area.w, area.h);
            let layout = layout_of(size, coarse, weapons(WeaponCategory::Shots));
            if area.h > area.w || layout.shelves.len() == 6 {
                continue;
            }
            let metrics = MenuMetrics {
                scale: layout.scale,
                coarse,
            };
            let [vehicles, lessons] = layout.pages[..] else {
                panic!("{screen:?}");
            };
            assert_eq!(vehicles.y, lessons.y, "{screen:?}");
            assert!(vehicles.x + vehicles.w < lessons.x, "{screen:?}");
            let pad = 2 * metrics.text_pad() * layout.scale;
            let label = lessons_width(layout.scale);
            assert!(
                (label + pad..label + pad + layout.scale).contains(&lessons.w),
                "{screen:?}"
            );
            assert_eq!(layout.categories.len(), 6, "{screen:?}");
            for tab in &layout.categories {
                assert_eq!(
                    (tab.y, tab.w),
                    (lessons.y, layout.categories[0].w),
                    "{screen:?}"
                );
                assert!(tab.x + tab.w < vehicles.x, "{screen:?}");
            }
        }
    }

    #[test]
    fn an_upright_phone_names_every_page_above_the_categories() {
        for (screen, insets, coarse) in cases() {
            let area = safe_area(screen, insets.balanced());
            let size = (area.w, area.h);
            for shown in [
                weapons(WeaponCategory::Tools),
                TutorialTab::Vehicles,
                TutorialTab::Elements,
            ] {
                let layout = layout_of(size, coarse, shown);
                if area.h <= area.w || layout.shelves.len() == 6 {
                    continue;
                }
                let [armes, vehicles, lessons] = layout.pages[..] else {
                    panic!("{screen:?}");
                };
                assert_eq!((armes.y, armes.w), (vehicles.y, vehicles.w), "{screen:?}");
                assert!(lessons.y > armes.y + armes.h, "{screen:?}");
                let rows = usize::from(matches!(shown, TutorialTab::Weapons(_))) * 6;
                assert_eq!(layout.categories.len(), rows, "{screen:?}");
                let low = layout.categories.first().copied().unwrap_or(lessons);
                assert!(rows == 0 || low.y > lessons.y + lessons.h, "{screen:?}");
                for card in cards(&layout) {
                    assert!(card.y > low.y + low.h, "{screen:?} {card:?}");
                }
            }
        }
    }

    #[test]
    fn a_large_page_keeps_its_geometry() {
        let rect = |x, y, w, h| Rect { x, y, w, h };
        type Page = (
            (i32, i32),
            bool,
            [Rect; 3],
            [Rect; 3],
            [i32; 6],
            (i32, i32),
            (i32, i32, i32),
            ([i32; 4], i32),
            ([i32; 5], i32),
            ([i32; 6], i32),
        );
        let pages: [Page; 1] = [(
            (1280, 720),
            false,
            [
                rect(20, 8, 160, 44),
                rect(190, 8, 912, 44),
                rect(1112, 8, 148, 44),
            ],
            [
                rect(180, 62, 300, 44),
                rect(490, 62, 300, 44),
                rect(800, 62, 300, 44),
            ],
            [116, 216, 316, 416, 516, 616],
            (20, 152),
            (90, 182, 1252),
            ([182, 452, 722, 992], 260),
            ([182, 398, 614, 830, 1046], 206),
            ([182, 362, 542, 722, 902, 1082], 170),
        )];
        for (screen, coarse, head, tabs, rows, heading, size, four, five, six) in pages {
            let (height, left, right) = size;
            let page = layout_of(screen, coarse, weapons(WeaponCategory::Shots));
            assert_eq!([page.back, page.title, page.count], head, "{screen:?}");
            assert_eq!(page.pages, tabs, "{screen:?}");
            assert!(page.categories.is_empty() && page.elements.is_empty());
            for (shelf, y) in page.shelves.iter().zip(rows) {
                let expected: Vec<Rect> = match shelf.cards.len() {
                    6 => six.0.map(|x| rect(x, y, six.1, height)).to_vec(),
                    5 => five.0.map(|x| rect(x, y, five.1, height)).to_vec(),
                    3 => [182, 542, 902].map(|x| rect(x, y, 350, height)).to_vec(),
                    1 => vec![rect(four.0[0], y, 1070, height)],
                    _ => four.0.map(|x| rect(x, y, four.1, height)).to_vec(),
                };
                assert_eq!(shelf.cards, expected, "{screen:?}");
                assert_eq!(
                    shelf.heading,
                    Some(rect(heading.0, y, heading.1, height)),
                    "{screen:?}"
                );
                for card in &shelf.cards {
                    assert!(card.x >= left && card.x + card.w <= right, "{screen:?}");
                }
            }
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
            for category in WeaponCategory::ALL {
                let layout = layout_of((area.w, area.h), coarse, weapons(category));
                let shelf = layout
                    .shelves
                    .iter()
                    .find(|shelf| shelf.category == category)
                    .expect("shelf");
                for (card, weapon) in shelf.cards.iter().zip(category.weapons()) {
                    let width = card.w / layout.scale;
                    let name = weapon.spec().name_fr;
                    let fitted = fit_text(name, name_room(layout.face, width), 2, measure);
                    let tall = fitted.line_count() as i32 * font.height() as i32;
                    let body = card.h / layout.scale;
                    if !fitted.is_whole() || tall > body {
                        cut.push((screen, insets, layout.face, width, body, name));
                    }
                }
            }
        }
        assert!(cut.is_empty(), "{cut:?}");
    }
}
