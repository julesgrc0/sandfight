use crate::fit::fit_text;
use crate::layout::{Rect, fitted_material_label};
use crate::menu_plan::{EDGE, MenuMetrics};
use crate::page_scroll::PageFrame;
use crate::tutorial::{
    ELEMENTS_TAB, TutorialProgress, VEHICLES, VEHICLES_TAB, subjects, vehicle_name,
};
use sf_game::WeaponCategory;
use sf_game::tutorial::{Level, MAX_STARS, Subject};
use sf_lang::tr;
use sf_sim::Material;

pub const PAGE_WIDTH: i32 = 940;
pub const TWO_COLUMNS: i32 = 420;
pub const THREE_COLUMNS: i32 = 800;
pub const ONE_LINE_CARD: i32 = 270;
pub const LEVEL_WIDTH: i32 = 44;
pub const LEVEL_HEIGHT: i32 = 28;
pub const ICON_SIDE: i32 = 24;
pub const MARK_SIDE: i32 = 16;
const BACK: i32 = 80;
const COUNT: i32 = 80;
const PLAY: i32 = 70;
const RESUME_NAME: i32 = 90;
const HEADING: i32 = 18;
const GAP: i32 = 4;
const PAD: i32 = 4;
const BUTTON_GAP: i32 = 2;
const SECTION_GAP: i32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Weapons(WeaponCategory),
    Vehicles,
    Elements,
}

impl Section {
    pub const COUNT: usize = WeaponCategory::ALL.len() + 2;

    pub fn all() -> impl Iterator<Item = Section> {
        let weapons = WeaponCategory::ALL.into_iter().map(Section::Weapons);
        weapons.chain([Section::Vehicles, Section::Elements])
    }

    pub fn name_fr(self) -> &'static str {
        match self {
            Section::Weapons(category) => category.name_fr(),
            Section::Vehicles => VEHICLES_TAB,
            Section::Elements => ELEMENTS_TAB,
        }
    }

    pub fn stars(self, progress: &TutorialProgress) -> (usize, usize) {
        let most = usize::from(MAX_STARS);
        self.entries()
            .into_iter()
            .map(|entry| match entry {
                Entry::Element(element) => (usize::from(progress.is_learned(element)), 1),
                Entry::Subject(subject) => {
                    let earned = Level::ALL.map(|level| progress.stars(subject, level));
                    (
                        earned.into_iter().map(usize::from).sum(),
                        Level::ALL.len() * most,
                    )
                }
            })
            .fold((0, 0), |sum, one| (sum.0 + one.0, sum.1 + one.1))
    }

    pub fn entries(self) -> Vec<Entry> {
        let weapon = |&weapon| Entry::Subject(Subject::Weapon(weapon));
        match self {
            Section::Weapons(category) => category.weapons().iter().map(weapon).collect(),
            Section::Vehicles => VEHICLES
                .into_iter()
                .map(|kind| Entry::Subject(Subject::Vehicle(kind)))
                .collect(),
            Section::Elements => Material::paintable().map(Entry::Element).collect(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    Subject(Subject),
    Element(Material),
}

pub fn subject_name(subject: Subject) -> &'static str {
    tr(match subject {
        Subject::Weapon(weapon) => weapon.spec().name_fr,
        Subject::Vehicle(kind) => vehicle_name(kind),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardTail {
    Levels([Rect; 3]),
    Learned(Rect),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EntryCard {
    pub entry: Entry,
    pub frame: Rect,
    pub icon: Rect,
    pub name: Rect,
    pub tail: CardTail,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionBlock {
    pub section: Section,
    pub heading: Rect,
    pub cards: Vec<EntryCard>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResumeCard {
    pub subject: Subject,
    pub level: Level,
    pub frame: Rect,
    pub icon: Rect,
    pub name: Rect,
    pub level_line: Rect,
    pub play: Rect,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TutorialLayout {
    pub scale: i32,
    pub back: Rect,
    pub title: Rect,
    pub count: Rect,
    pub sections: Vec<Rect>,
    pub named: bool,
    pub view: Rect,
    pub bar: Rect,
    pub bar_hit: Rect,
    pub content: i32,
    pub step: i32,
    pub resume: Option<ResumeCard>,
    pub blocks: Vec<SectionBlock>,
}

pub struct PageText<'a> {
    pub width: &'a dyn Fn(&str) -> i32,
    pub line: i32,
}

pub fn columns(list_width: i32) -> i32 {
    if list_width < TWO_COLUMNS {
        1
    } else if list_width < THREE_COLUMNS {
        2
    } else {
        3
    }
}

struct Grid {
    area: Rect,
    columns: i32,
    height: i32,
}

impl Grid {
    fn width(&self) -> i32 {
        (self.area.w - GAP * (self.columns - 1)) / self.columns
    }

    fn cell(&self, index: i32) -> Rect {
        Rect {
            x: self.area.x + index % self.columns * (self.width() + GAP),
            y: self.area.y + index / self.columns * (self.height + GAP),
            w: self.width(),
            h: self.height,
        }
    }

    fn bottom(&self, count: i32) -> i32 {
        let rows = (count + self.columns - 1) / self.columns;
        self.area.y + rows * (self.height + GAP)
    }
}

#[derive(Clone, Copy)]
struct Face {
    one_line: bool,
    button: (i32, i32),
}

impl Face {
    fn fitting(width: i32, button: i32, text: &PageText) -> Face {
        let levels = Level::ALL.map(|level| (text.width)(tr(level.name_fr())) + 2 * PAD);
        let wide = levels.into_iter().fold(LEVEL_WIDTH, i32::max);
        let height = button.max(LEVEL_HEIGHT);
        let lined = Face {
            one_line: true,
            button: (wide, height),
        };
        let room = lined.name_room(width);
        let named = subjects().all(|subject| {
            fit_text(subject_name(subject), room, 2, |part| (text.width)(part)).is_whole()
        });
        if width >= ONE_LINE_CARD && named {
            return lined;
        }
        let share = (width - 2 * PAD - 2 * BUTTON_GAP) / 3;
        Face {
            one_line: false,
            button: (share, height),
        }
    }

    fn name_room(&self, width: i32) -> i32 {
        let buttons = 3 * self.button.0 + 2 * BUTTON_GAP;
        width - ICON_SIDE - buttons - 4 * PAD
    }

    fn height(&self) -> i32 {
        if self.one_line {
            self.button.1 + 2 * PAD
        } else {
            ICON_SIDE + self.button.1 + 3 * PAD
        }
    }

    fn subject_card(&self, entry: Entry, frame: Rect) -> EntryCard {
        let (width, height) = self.button;
        let icon_top = if self.one_line {
            frame.y + (frame.h - ICON_SIDE) / 2
        } else {
            frame.y + PAD
        };
        let icon = Rect {
            x: frame.x + PAD,
            y: icon_top,
            w: ICON_SIDE,
            h: ICON_SIDE,
        };
        let name_left = icon.x + icon.w + PAD;
        let (name, left, top, step) = if self.one_line {
            let span = 3 * width + 2 * BUTTON_GAP;
            let left = frame.x + frame.w - PAD - span;
            let name = Rect {
                x: name_left,
                y: frame.y + PAD,
                w: left - PAD - name_left,
                h: frame.h - 2 * PAD,
            };
            (name, left, frame.y + PAD, width + BUTTON_GAP)
        } else {
            let name = Rect {
                x: name_left,
                y: icon.y,
                w: frame.x + frame.w - PAD - name_left,
                h: ICON_SIDE,
            };
            let left = frame.x + PAD;
            (name, left, icon.y + ICON_SIDE + PAD, width + BUTTON_GAP)
        };
        let buttons = [0, 1, 2].map(|index| Rect {
            x: left + index * step,
            y: top,
            w: width,
            h: height,
        });
        EntryCard {
            entry,
            frame,
            icon,
            name,
            tail: CardTail::Levels(buttons),
        }
    }
}

#[derive(Clone, Copy)]
struct Tile {
    stacked: bool,
    height: i32,
}

impl Tile {
    fn fitting(width: i32, button: i32, text: &PageText) -> Tile {
        let room = width - ICON_SIDE - MARK_SIDE - 4 * PAD;
        let named = Material::paintable().all(|element| {
            let name = fitted_material_label(element, room, |part| (text.width)(part));
            fit_text(name, room, 2, |part| (text.width)(part)).is_whole()
        });
        let height = button.max(LEVEL_HEIGHT) + 2 * PAD;
        Tile {
            stacked: !named,
            height: if named {
                height
            } else {
                ICON_SIDE + 2 * text.line + 3 * PAD
            },
        }
    }

    fn card(&self, entry: Entry, frame: Rect) -> EntryCard {
        let placed = |x, side| {
            let y = if self.stacked {
                frame.y + PAD + (ICON_SIDE - side) / 2
            } else {
                frame.y + (frame.h - side) / 2
            };
            Rect {
                x,
                y,
                w: side,
                h: side,
            }
        };
        let icon = placed(frame.x + PAD, ICON_SIDE);
        let learned = placed(frame.x + frame.w - PAD - MARK_SIDE, MARK_SIDE);
        let name = if self.stacked {
            let top = icon.y + icon.h + PAD;
            Rect {
                x: frame.x + PAD,
                y: top,
                w: frame.w - 2 * PAD,
                h: frame.y + frame.h - PAD - top,
            }
        } else {
            let left = icon.x + icon.w + PAD;
            Rect {
                x: left,
                y: frame.y + PAD,
                w: learned.x - PAD - left,
                h: frame.h - 2 * PAD,
            }
        };
        EntryCard {
            entry,
            frame,
            icon,
            name,
            tail: CardTail::Learned(learned),
        }
    }
}

fn resume_card(
    (subject, level): (Subject, Level),
    list: Rect,
    button: i32,
    text: &PageText,
) -> ResumeCard {
    let height = button.max(LEVEL_HEIGHT);
    let wide = ((text.width)(tr("Jouer")) + 2 * (MARK_SIDE + 6)).max(PLAY);
    let stacked = list.w - ICON_SIDE - wide - 4 * PAD < RESUME_NAME;
    let top = height.max(ICON_SIDE).max(2 * text.line);
    let frame = Rect {
        h: if stacked {
            top + height + 3 * PAD
        } else {
            height + 2 * PAD
        },
        ..list
    };
    let row = if stacked {
        Rect {
            y: frame.y + PAD,
            h: top,
            ..frame
        }
    } else {
        frame
    };
    let icon = Rect {
        x: frame.x + PAD,
        y: row.y + (row.h - ICON_SIDE) / 2,
        w: ICON_SIDE,
        h: ICON_SIDE,
    };
    let play = if stacked {
        Rect {
            x: frame.x + PAD,
            y: row.y + row.h + PAD,
            w: frame.w - 2 * PAD,
            h: height,
        }
    } else {
        Rect {
            x: frame.x + frame.w - PAD - wide,
            y: frame.y + PAD,
            w: wide,
            h: height,
        }
    };
    let left = icon.x + icon.w + PAD;
    let right = if stacked {
        frame.x + frame.w - PAD
    } else {
        play.x - PAD
    };
    let name = Rect {
        x: left,
        y: row.y + (row.h - 2 * text.line) / 2,
        w: right - left,
        h: text.line,
    };
    ResumeCard {
        subject,
        level,
        frame,
        icon,
        name,
        level_line: Rect {
            y: name.y + name.h,
            ..name
        },
        play,
    }
}

impl TutorialLayout {
    fn mapped(
        self,
        screen: impl Fn(Rect) -> Rect + Copy,
        list: impl Fn(Rect) -> Rect + Copy,
    ) -> TutorialLayout {
        let tail = |tail| match tail {
            CardTail::Levels(buttons) => CardTail::Levels(buttons.map(list)),
            CardTail::Learned(mark) => CardTail::Learned(list(mark)),
        };
        TutorialLayout {
            back: screen(self.back),
            title: screen(self.title),
            count: screen(self.count),
            sections: self.sections.into_iter().map(screen).collect(),
            view: screen(self.view),
            bar: screen(self.bar),
            bar_hit: screen(self.bar_hit),
            resume: self.resume.map(|card| ResumeCard {
                frame: list(card.frame),
                icon: list(card.icon),
                name: list(card.name),
                level_line: list(card.level_line),
                play: list(card.play),
                ..card
            }),
            blocks: self
                .blocks
                .into_iter()
                .map(|block| SectionBlock {
                    section: block.section,
                    heading: list(block.heading),
                    cards: block
                        .cards
                        .into_iter()
                        .map(|card| EntryCard {
                            frame: list(card.frame),
                            icon: list(card.icon),
                            name: list(card.name),
                            tail: tail(card.tail),
                            ..card
                        })
                        .collect(),
                })
                .collect(),
            ..self
        }
    }

    pub fn shifted(self, dx: i32, dy: i32) -> TutorialLayout {
        self.mapped(|rect| rect.shifted(dx, dy), |rect| rect.shifted(dx, 0))
    }

    pub fn frame(&self) -> PageFrame {
        PageFrame {
            view: self.view,
            bar: self.bar,
            bar_hit: self.bar_hit,
            content: self.content,
            step: self.step,
        }
    }

    pub fn placed(&self, rect: Rect, offset: i32) -> Rect {
        rect.shifted(0, self.view.y - offset)
    }

    pub fn card_of(&self, entry: Entry) -> Option<Rect> {
        let cards = self.blocks.iter().flat_map(|block| &block.cards);
        cards
            .into_iter()
            .find(|card| card.entry == entry)
            .map(|card| card.frame)
    }

    pub fn section_top(&self, section: Section) -> i32 {
        let block = self.blocks.iter().find(|block| block.section == section);
        block.map_or(0, |block| block.heading.y)
    }

    pub fn marked_section(&self, offset: i32, limit: i32, pinned: Option<usize>) -> Section {
        let pressed = pinned.and_then(|tab| Section::all().nth(tab));
        let ended = (limit > 0 && offset >= limit)
            .then(|| Section::all().last())
            .flatten();
        pressed.or(ended).unwrap_or_else(|| self.section_at(offset))
    }

    pub fn section_at(&self, offset: i32) -> Section {
        let reached = offset + HEADING * self.scale;
        let above = self
            .blocks
            .iter()
            .take_while(|block| block.heading.y <= reached);
        above
            .last()
            .map_or(Section::Weapons(WeaponCategory::Shots), |block| {
                block.section
            })
    }
}

pub fn notice_frame(window: &Rect, pressed_row: i32, height: i32, margin: i32) -> Rect {
    let low = pressed_row > window.y + window.h / 2;
    Rect {
        x: window.x + margin,
        y: if low {
            window.y + margin
        } else {
            window.y + window.h - height - margin
        },
        w: window.w - 2 * margin,
        h: height,
    }
}

pub fn list_window(window: &Rect, notice: Option<&Rect>, margin: i32) -> Rect {
    let Some(notice) = notice else {
        return *window;
    };
    let bottom = window.y + window.h;
    if notice.y < window.y + window.h / 2 {
        let top = (notice.y + notice.h + margin).min(bottom);
        Rect {
            y: top,
            h: bottom - top,
            ..*window
        }
    } else {
        Rect {
            h: (notice.y - margin - window.y).max(0),
            ..*window
        }
    }
}

pub fn tutorial_layout(
    screen: (i32, i32),
    metrics: &MenuMetrics,
    text: &PageText,
    suggested: Option<(Subject, Level)>,
) -> TutorialLayout {
    let scale = metrics.scale;
    let (width, height) = (screen.0 / scale, screen.1 / scale);
    let button = metrics.button();
    let page = PAGE_WIDTH.min(width - 2 * EDGE);
    let bar = Rect {
        x: (width - page) / 2,
        y: EDGE,
        w: page,
        h: button,
    };
    let back = Rect { w: BACK, ..bar };
    let count = Rect {
        x: bar.x + bar.w - COUNT,
        w: COUNT,
        ..bar
    };
    let title = Rect {
        x: back.x + back.w + GAP,
        w: count.x - back.x - back.w - 2 * GAP,
        ..bar
    };
    let tabs = Section::COUNT as i32;
    let tab = (page - SECTION_GAP * (tabs - 1)) / tabs;
    let spare = page - tab * tabs - SECTION_GAP * (tabs - 1);
    let sections: Vec<Rect> = (0..tabs)
        .map(|index| Rect {
            x: bar.x + spare / 2 + index * (tab + SECTION_GAP),
            y: bar.y + bar.h + GAP,
            w: tab,
            h: button,
        })
        .collect();
    let labelled = 2 * (MARK_SIDE + 6);
    let named = Section::all().all(|section| (text.width)(tr(section.name_fr())) + labelled <= tab);
    let top = sections[0].y + button + GAP;
    let view = Rect {
        y: top,
        h: height - EDGE - top,
        ..bar
    };
    let hit = crate::layout::SCROLLBAR_HIT;
    let list = Rect {
        x: view.x,
        y: 0,
        w: view.w - hit,
        h: 0,
    };
    let columns = columns(list.w);
    let card_width = (list.w - GAP * (columns - 1)) / columns;
    let face = Face::fitting(card_width, button, text);
    let element_columns = columns.max(2);
    let element_width = (list.w - GAP * (element_columns - 1)) / element_columns;
    let tile = Tile::fitting(element_width, button, text);
    let resume = suggested.map(|next| resume_card(next, list, button, text));
    let mut y = resume.map_or(0, |card| card.frame.h + 2 * GAP);
    let mut blocks = Vec::new();
    for section in Section::all() {
        let heading = Rect {
            y,
            h: HEADING,
            ..list
        };
        let elements = section == Section::Elements;
        let grid = Grid {
            area: Rect {
                y: y + HEADING + GAP,
                ..list
            },
            columns: if elements { element_columns } else { columns },
            height: if elements { tile.height } else { face.height() },
        };
        let entries = section.entries();
        y = grid.bottom(entries.len() as i32) + GAP;
        let cards = entries
            .into_iter()
            .zip(0..)
            .map(|(entry, index)| match entry {
                Entry::Element(_) => tile.card(entry, grid.cell(index)),
                Entry::Subject(_) => face.subject_card(entry, grid.cell(index)),
            })
            .collect();
        blocks.push(SectionBlock {
            section,
            heading,
            cards,
        });
    }
    TutorialLayout {
        scale,
        back,
        title,
        count,
        sections,
        named,
        view,
        bar: Rect {
            x: view.x + view.w - crate::layout::SCROLLBAR_WIDTH,
            w: crate::layout::SCROLLBAR_WIDTH,
            ..view
        },
        bar_hit: Rect {
            x: view.x + view.w - hit,
            w: hit,
            ..view
        },
        content: (y - 2 * GAP) * scale,
        step: (face.height() + GAP) * scale,
        resume,
        blocks,
    }
    .mapped(|rect| rect.scaled(scale), |rect| rect.scaled(scale))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{safe_area, ui_scale};
    use crate::safe_layout::layout_cases;
    use sf_assets::Font;

    fn laid(screen: (i32, i32), coarse: bool, suggested: bool) -> TutorialLayout {
        let font = Font::load();
        let width =
            |text: &str| -> i32 { text.chars().map(|ch| font.advance(ch) as i32).sum::<i32>() };
        let text = PageText {
            width: &width,
            line: font.height() as i32,
        };
        let metrics = MenuMetrics {
            scale: ui_scale(screen, coarse),
            coarse,
        };
        let next = subjects().next().map(|subject| (subject, Level::Easy));
        tutorial_layout(screen, &metrics, &text, next.filter(|_| suggested))
    }

    #[test]
    fn every_subject_and_element_is_on_the_page_once() {
        let page = laid((1280, 720), false, true);
        let entries: Vec<Entry> = page
            .blocks
            .iter()
            .flat_map(|block| block.cards.iter().map(|card| card.entry))
            .collect();
        let expected = subjects().count() + Material::paintable().count();
        assert_eq!(entries.len(), expected);
        for (index, entry) in entries.iter().enumerate() {
            assert!(!entries[index + 1..].contains(entry), "{entry:?}");
        }
    }

    #[test]
    fn the_stars_of_every_section_add_up_to_the_counter() {
        let mut progress = TutorialProgress::default();
        for subject in subjects().take(3) {
            progress.finish(subject, Level::Easy, 2);
        }
        progress.finish_lesson(Material::Sand);
        let sum = Section::all()
            .map(|section| section.stars(&progress))
            .fold((0, 0), |sum, one| (sum.0 + one.0, sum.1 + one.1));
        assert_eq!(sum, progress.star_count());
    }

    #[test]
    fn the_columns_follow_the_width_of_the_list() {
        assert_eq!([419, 420, 799, 800].map(columns), [1, 2, 2, 3],);
        let across = |screen, coarse| {
            let page = laid(screen, coarse, false);
            let cards = &page.blocks[0].cards;
            let top = cards[0].frame.y;
            cards.iter().filter(|card| card.frame.y == top).count()
        };
        assert_eq!(across((1920, 1080), false), 3);
        assert_eq!(across((1280, 720), false), 2);
        assert_eq!(across((844, 390), true), 1);
        assert_eq!(across((390, 844), true), 1);
    }

    #[test]
    fn a_wide_screen_stops_the_page_at_its_widest() {
        let page = laid((2560, 1440), false, false);
        assert_eq!(page.view.w, PAGE_WIDTH * page.scale);
        assert_eq!(page.view.x, (2560 - page.view.w) / 2);
    }

    #[test]
    fn the_page_stays_on_the_screen_and_scrolls() {
        for (screen, insets, coarse) in layout_cases() {
            let area = safe_area(screen, insets.balanced());
            let page = laid((area.w, area.h), coarse, true);
            let fixed = [page.back, page.title, page.count, page.view];
            for (index, rect) in fixed.iter().chain(&page.sections).enumerate() {
                assert!(rect.x >= 0 && rect.y >= 0, "{screen:?} {index} {rect:?}");
                assert!(rect.x + rect.w <= area.w, "{screen:?} {index} {rect:?}");
                assert!(rect.y + rect.h <= area.h, "{screen:?} {index} {rect:?}");
            }
            assert!(screen.1 >= 2000 || page.content > page.view.h, "{screen:?}");
            assert!(
                page.view.h >= 3 * page.step / 2,
                "{screen:?} {}",
                page.view.h
            );
        }
    }

    #[test]
    fn the_list_gives_its_room_to_the_notice_and_its_shadow() {
        let window = Rect {
            x: 10,
            y: 100,
            w: 300,
            h: 300,
        };
        assert_eq!(list_window(&window, None, 4), window);
        for row in [120, 380] {
            let notice = notice_frame(&window, row, 40, 4);
            let list = list_window(&window, Some(&notice), 4);
            let banded = Rect {
                y: notice.y - 4,
                h: notice.h + 8,
                ..notice
            };
            assert!(!list.intersects(&banded), "{row} {list:?} {notice:?}");
            assert_eq!(list.h, window.h - 48);
        }
    }

    #[test]
    fn the_notice_stays_away_from_the_pressed_row() {
        let window = Rect {
            x: 10,
            y: 100,
            w: 400,
            h: 300,
        };
        assert_eq!(notice_frame(&window, 380, 40, 4).y, 104);
        assert_eq!(notice_frame(&window, 120, 40, 4).y, 356);
        assert_eq!(notice_frame(&window, 250, 40, 4).y, 356);
        assert_eq!(notice_frame(&window, 251, 40, 4).y, 104);
    }

    #[test]
    fn the_section_at_the_top_of_the_view_is_marked() {
        let page = laid((1280, 720), false, true);
        assert_eq!(page.section_at(0), Section::Weapons(WeaponCategory::Shots));
        for section in Section::all() {
            assert_eq!(page.section_at(page.section_top(section)), section);
        }
    }
}
