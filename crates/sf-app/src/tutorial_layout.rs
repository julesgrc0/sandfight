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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardFace {
    Tall,
    Wide,
}

impl CardFace {
    fn smallest(self) -> (i32, i32) {
        match self {
            CardFace::Tall => (76, 52),
            CardFace::Wide => (96, 32),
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
    pub face: CardFace,
}

struct Cards {
    area: Rect,
    columns: i32,
    rows: i32,
    size: (i32, i32),
}

impl Cards {
    fn fitting(area: Rect, columns: i32, rows: i32, face: CardFace) -> Option<Cards> {
        let share = |room: i32, count: i32| (room - CARD_GAP * (count - 1)) / count;
        let size = (
            share(area.w, columns),
            share(area.h, rows).min(face.tallest()),
        );
        let smallest = face.smallest();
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
    let cards = Cards::fitting(area, SHELF, SHELVES, face)?;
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

fn one_shelf(body: Rect, category: WeaponCategory) -> (Shelf, CardFace) {
    let found = PAGES.into_iter().find_map(|(columns, face)| {
        let rows = (SHELF + columns - 1) / columns;
        Some((Cards::fitting(body, columns, rows, face)?, face))
    });
    let (cards, face) = found.unwrap_or((
        Cards {
            area: body,
            columns: 1,
            rows: SHELF,
            size: (body.w, ((body.h - CARD_GAP * (SHELF - 1)) / SHELF).max(1)),
        },
        CardFace::Wide,
    ));
    let shelf = Shelf {
        category,
        heading: None,
        cards: (0..SHELF).map(|index| cards.cell(index)).collect(),
    };
    (shelf, face)
}

impl TutorialLayout {
    fn mapped(self, place: impl Fn(Rect) -> Rect + Copy) -> TutorialLayout {
        TutorialLayout {
            back: place(self.back),
            title: place(self.title),
            count: place(self.count),
            tabs: self.tabs.into_iter().map(place).collect(),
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
    shown: WeaponCategory,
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
    let (tabs, shelves, face) = match whole_page(below(first)) {
        Some((shelves, face)) => (Vec::new(), shelves, face),
        None => {
            let row = centered(width, TABS_WIDTH, first, button);
            let tab = (row.w - gap * (SHELVES - 1)) / SHELVES;
            let tabs = (0..SHELVES)
                .map(|index| Rect {
                    x: row.x + index * (tab + gap),
                    w: tab,
                    ..row
                })
                .collect();
            let (shelf, face) = one_shelf(below(row.y + row.h + gap), shown);
            (tabs, vec![shelf], face)
        }
    };
    TutorialLayout {
        scale,
        back,
        title,
        count,
        tabs,
        shelves,
        face,
    }
    .mapped(|rect| rect.scaled(scale))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fit::fit_text;
    use crate::layout::ui_scale;
    use crate::setup_layout::TEST_SCREENS;
    use sf_assets::Font;
    use sf_game::WeaponKind;

    fn layout_of(screen: (i32, i32), coarse: bool, shown: WeaponCategory) -> TutorialLayout {
        let metrics = MenuMetrics {
            scale: ui_scale(screen, coarse),
            coarse,
        };
        tutorial_layout(screen, &metrics, shown)
    }

    fn rects(layout: &TutorialLayout) -> Vec<Rect> {
        let mut rects = vec![layout.back, layout.title, layout.count];
        rects.extend(&layout.tabs);
        for shelf in &layout.shelves {
            rects.extend(shelf.heading);
            rects.extend(&shelf.cards);
        }
        rects
    }

    #[test]
    fn nothing_overlaps_nor_leaves_the_screen() {
        for (screen, coarse) in TEST_SCREENS {
            let layout = layout_of(screen, coarse, WeaponCategory::Tools);
            let rects = rects(&layout);
            for (index, rect) in rects.iter().enumerate() {
                assert!(rect.x >= 0 && rect.y >= 0, "{screen:?} {rect:?}");
                assert!(rect.x + rect.w <= screen.0, "{screen:?} {rect:?}");
                assert!(rect.y + rect.h <= screen.1, "{screen:?} {rect:?}");
                for other in &rects[index + 1..] {
                    assert!(!rect.intersects(other), "{screen:?} {rect:?} {other:?}");
                }
            }
        }
    }

    #[test]
    fn cards_never_shrink_below_their_face() {
        for (screen, coarse) in TEST_SCREENS {
            let layout = layout_of(screen, coarse, WeaponCategory::Shots);
            let (width, height) = layout.face.smallest();
            for card in layout.shelves.iter().flat_map(|shelf| &shelf.cards) {
                assert!(card.w >= width * layout.scale, "{screen:?} {card:?}");
                assert!(card.h >= height * layout.scale, "{screen:?} {card:?}");
            }
        }
    }

    #[test]
    fn a_large_screen_shows_every_weapon_and_a_phone_one_category() {
        let desktop = layout_of((1280, 720), false, WeaponCategory::Shots);
        assert!(desktop.tabs.is_empty());
        assert_eq!(desktop.shelves.len(), 4);
        assert_eq!(desktop.shelves[2].category, WeaponCategory::Materials);
        let phone = layout_of((844, 390), true, WeaponCategory::Materials);
        assert_eq!(phone.tabs.len(), 4);
        assert_eq!(phone.shelves.len(), 1);
        assert_eq!(phone.shelves[0].category, WeaponCategory::Materials);
        assert_eq!(phone.shelves[0].cards.len(), 5);
        let upright = layout_of((390, 844), true, WeaponCategory::Shots);
        assert_eq!(upright.face, CardFace::Wide);
        assert_eq!(upright.shelves[0].cards[0].x, upright.shelves[0].cards[4].x);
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
        for (screen, coarse) in TEST_SCREENS {
            let layout = layout_of(screen, coarse, WeaponCategory::Shots);
            let width = layout.shelves[0].cards[0].w / layout.scale;
            let room = name_room(layout.face, width);
            for weapon in WeaponKind::ALL {
                let name = weapon.spec().name_fr;
                if !fit_text(name, room, 2, measure).is_whole() {
                    cut.push((screen, layout.face, width, name));
                }
            }
        }
        assert!(cut.is_empty(), "{cut:?}");
    }
}
