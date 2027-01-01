use crate::compact_plan::compact_button;
use crate::layout::Rect;
use crate::layout::shared_widths;
use crate::list_scroll::{ListFrame, clamp_first_row};
use crate::menu_plan::{EDGE, MenuMetrics, MenuPlan, SHOWN_NAMES};
use crate::settings_screen::BAR_HIT_WIDTH;
use crate::setup::{LocalSetup, MAX_SEATS, RULE_FIELDS, SetupField, SetupTab};
use crate::skin_screen::{SeatCell, seat_cell};
use crate::widget_style::card_shadow;
use sf_lang::tr;

const CONTENT_WIDTH: i32 = 658;
const LEFT_CARD: i32 = 208;
const LEFT_CONTENT: i32 = 200;
const MIN_CELL: i32 = 150;
const LEGEND: i32 = 12;
const NAME: i32 = 12;
const TAB_GAP: i32 = 2;
const BACK: i32 = 80;
const ACTION: i32 = 88;
const SHUFFLE: i32 = 120;
const MIN_PREVIEW: i32 = 139;
const MIN_PLACEHOLDER: i32 = 60;
const LEFT_SURPLUS: i32 = 40;
const MAX_EXTRA_GAP: i32 = 4;
const WIDE_BODY: i32 = 300;
const MAP_HALF_PERCENT: i32 = 46;
const NARROW_PREVIEW_PERCENT: i32 = 35;
const PREVIEW_HEIGHT_PERCENT: i32 = 54;
const SHOWN_SEATS: i32 = 4;
const RULE_ROWS: i32 = 6;
const MAP_COLUMNS: [usize; 2] = [2, 3];
const BAR_WIDTH: i32 = 6;
const COARSE_BAR_WIDTH: i32 = 8;

const INNER_PAD: i32 = 5;
const ICON: i32 = 16;
const ICON_GAP: i32 = 5;
const MARK: i32 = 16;
const MARK_GAP: i32 = 4;
const NAME_VALUE_GAP: i32 = 6;
pub const SWITCH_WIDTH: i32 = MARK + MARK_GAP;
const POPUP_WIDE_COLUMNS: usize = 3;
const POPUP_WIDE_FROM: usize = 6;

#[cfg(test)]
pub(crate) const TEST_SCREENS: [((i32, i32), bool); 22] = [
    ((640, 360), false),
    ((800, 600), false),
    ((1280, 600), false),
    ((1280, 720), false),
    ((1366, 650), false),
    ((960, 600), false),
    ((1920, 1080), false),
    ((640, 480), false),
    ((1024, 768), false),
    ((2560, 1440), false),
    ((3840, 2160), false),
    ((844, 390), true),
    ((740, 360), true),
    ((667, 375), true),
    ((568, 320), true),
    ((1024, 768), true),
    ((1366, 1024), true),
    ((390, 844), true),
    ((360, 800), true),
    ((320, 568), true),
    ((784, 331), true),
    ((932, 430), true),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SetupContent {
    pub tab: SetupTab,
    pub lobby: Option<usize>,
    pub map_fields: usize,
    pub full_width_fields: usize,
    pub tabs: [i32; 3],
    pub seats: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldList {
    pub area: Rect,
    pub bar: Option<Rect>,
    pub rows: Vec<Vec<usize>>,
    pub visible: usize,
    pub row: i32,
    pub pitch: i32,
    pub gap: i32,
}

impl FieldList {
    fn row_cells(&self, fields: &[usize], top: i32) -> Vec<(usize, Rect)> {
        let taken = self.bar.map_or(0, |bar| bar.w + self.gap);
        let count = fields.len().max(1) as i32;
        let width = (self.area.w - taken - self.gap * (count - 1)) / count;
        fields
            .iter()
            .enumerate()
            .map(|(column, field)| {
                let rect = Rect {
                    x: self.area.x + column as i32 * (width + self.gap),
                    y: top,
                    w: width,
                    h: self.row,
                };
                (*field, rect)
            })
            .collect()
    }

    pub fn cells(&self, first_row: usize) -> Vec<(usize, Rect)> {
        let first = clamp_first_row(first_row, self.rows.len(), self.visible);
        self.rows
            .iter()
            .skip(first)
            .take(self.visible)
            .enumerate()
            .flat_map(|(index, fields)| {
                self.row_cells(fields, self.area.y + index as i32 * self.pitch)
            })
            .collect()
    }

    pub fn widths(&self) -> Vec<(usize, i32)> {
        self.rows
            .iter()
            .flat_map(|fields| self.row_cells(fields, self.area.y))
            .map(|(field, rect)| (field, rect.w))
            .collect()
    }

    pub fn frame(&self, scale: i32) -> Option<ListFrame> {
        let bar = self.bar?;
        let hit = BAR_HIT_WIDTH * scale;
        let bar_hit = Rect {
            x: bar.x - ((hit - bar.w) / 2).min(self.gap),
            w: hit,
            ..bar
        };
        Some(ListFrame {
            list: self.area,
            bar,
            bar_hit,
            pitch: self.pitch,
            total: self.rows.len(),
            visible: self.visible,
        })
    }

    pub fn shifted(mut self, dx: i32, dy: i32) -> FieldList {
        self.area = self.area.shifted(dx, dy);
        self.bar = self.bar.map(|bar| bar.shifted(dx, dy));
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapPanel {
    pub card: Option<Rect>,
    pub modes: [Rect; 2],
    pub shuffle: Rect,
    pub preview: Rect,
    pub list: FieldList,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PeoplePanel {
    pub card: Option<Rect>,
    pub legend: Option<Rect>,
    pub code: Option<Rect>,
    pub copy: Option<Rect>,
    pub skin: Option<Rect>,
    pub list: FieldList,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RulesPanel {
    pub card: Option<Rect>,
    pub legend: Option<Rect>,
    pub list: FieldList,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupLayout {
    pub scale: i32,
    pub area: Rect,
    pub back: Rect,
    pub title: Rect,
    pub action: Rect,
    pub tabs: Vec<Rect>,
    pub map: Option<MapPanel>,
    pub people: Option<PeoplePanel>,
    pub rules: Option<RulesPanel>,
}

impl SetupLayout {
    pub fn without_copy_link(mut self) -> SetupLayout {
        if let Some(people) = &mut self.people
            && let Some(copy) = people.copy.take()
            && let Some(skin) = people.skin
        {
            people.skin = Some(if copy.y == skin.y {
                Rect {
                    w: skin.x + skin.w - copy.x,
                    ..copy
                }
            } else {
                copy
            });
        }
        self
    }

    pub fn shifted(self, dx: i32, dy: i32) -> SetupLayout {
        let moved = |rect: Rect| rect.shifted(dx, dy);
        SetupLayout {
            scale: self.scale,
            area: moved(self.area),
            back: moved(self.back),
            title: moved(self.title),
            action: moved(self.action),
            tabs: self.tabs.into_iter().map(moved).collect(),
            map: self.map.map(|map| MapPanel {
                card: map.card.map(moved),
                modes: map.modes.map(moved),
                shuffle: moved(map.shuffle),
                preview: moved(map.preview),
                list: map.list.shifted(dx, dy),
            }),
            people: self.people.map(|people| PeoplePanel {
                card: people.card.map(moved),
                legend: people.legend.map(moved),
                code: people.code.map(moved),
                copy: people.copy.map(moved),
                skin: people.skin.map(moved),
                list: people.list.shifted(dx, dy),
            }),
            rules: self.rules.map(|rules| RulesPanel {
                card: rules.card.map(moved),
                legend: rules.legend.map(moved),
                list: rules.list.shifted(dx, dy),
            }),
        }
    }

    pub fn scrolling(&self, tab: SetupTab) -> Option<&FieldList> {
        let people = self.people.as_ref().map(|people| &people.list);
        if self.tabs.is_empty() {
            return people;
        }
        match tab {
            SetupTab::Map => self.map.as_ref().map(|map| &map.list),
            SetupTab::Rules => self.rules.as_ref().map(|rules| &rules.list),
            SetupTab::Players => people,
        }
    }

    pub fn zones(&self) -> Vec<Rect> {
        let mut zones = vec![self.back, self.action, self.title];
        zones.extend(self.tabs.iter().copied());
        let listed = |zones: &mut Vec<Rect>, list: &FieldList| {
            zones.extend(list.cells(0).into_iter().map(|(_, rect)| rect));
            zones.extend(list.bar);
        };
        if let Some(map) = &self.map {
            zones.extend(map.modes);
            zones.extend([map.shuffle, map.preview]);
            listed(&mut zones, &map.list);
        }
        if let Some(people) = &self.people {
            zones.extend(
                [people.code, people.copy, people.skin]
                    .into_iter()
                    .flatten(),
            );
            listed(&mut zones, &people.list);
        }
        if let Some(rules) = &self.rules {
            listed(&mut zones, &rules.list);
        }
        zones
    }
}

fn column_rows(count: usize, columns: usize) -> Vec<Vec<usize>> {
    (0..count)
        .collect::<Vec<_>>()
        .chunks(columns)
        .map(<[usize]>::to_vec)
        .collect()
}

fn map_rows(fields: usize, full_width: usize, columns: usize) -> Vec<Vec<usize>> {
    let mut rows = column_rows(full_width, 1);
    rows.extend(
        column_rows(fields - full_width, columns)
            .into_iter()
            .map(|row| row.into_iter().map(|field| field + full_width).collect()),
    );
    rows
}

fn seat_lines(content: &SetupContent) -> usize {
    match content.lobby {
        Some(players) => players.min(MAX_SEATS),
        None => (content.seats + 1).min(MAX_SEATS),
    }
}

fn rule_rows(rows: i32) -> Vec<Vec<usize>> {
    let paired = RULE_FIELDS.len() - rows as usize;
    let alone = RULE_FIELDS.len() - 2 * paired;
    let mut all = column_rows(alone, 1);
    all.extend(
        (alone..RULE_FIELDS.len())
            .step_by(2)
            .map(|first| vec![first, first + 1]),
    );
    all
}

struct Sizes {
    scale: i32,
    edge: i32,
    gap: i32,
    row: i32,
    bar: i32,
}

impl Sizes {
    fn new(metrics: MenuMetrics, button: i32) -> Sizes {
        let scale = metrics.scale;
        let bar = if metrics.coarse {
            COARSE_BAR_WIDTH
        } else {
            BAR_WIDTH
        };
        Sizes {
            scale,
            edge: EDGE * scale,
            gap: metrics.gap() * scale,
            row: button * scale,
            bar: bar * scale,
        }
    }

    fn stack(&self, rows: i32) -> i32 {
        rows * self.row + (rows - 1) * self.gap
    }

    fn list(&self, area: Rect, rows: Vec<Vec<usize>>, pitch: i32) -> FieldList {
        self.list_of(area, rows, self.row, pitch)
    }

    fn list_of(&self, area: Rect, rows: Vec<Vec<usize>>, row: i32, pitch: i32) -> FieldList {
        let fitting = ((area.h + pitch - row) / pitch).max(1) as usize;
        let visible = rows.len().min(fitting).max(1);
        let height = visible as i32 * pitch - (pitch - row);
        let area = Rect { h: height, ..area };
        let bar = (rows.len() > visible).then(|| Rect {
            x: area.x + area.w - self.bar,
            w: self.bar,
            ..area
        });
        FieldList {
            area,
            bar,
            rows,
            visible,
            row,
            pitch,
            gap: self.gap,
        }
    }

    fn top_bar(&self, left: i32, right: i32, top: i32) -> (Rect, Rect, Rect) {
        let back = Rect {
            x: left,
            y: top,
            w: BACK * self.scale,
            h: self.row,
        };
        let action = Rect {
            x: right - ACTION * self.scale,
            y: top,
            w: ACTION * self.scale,
            h: self.row,
        };
        let middle = (left + right) / 2;
        let before = middle - (back.x + back.w + self.gap);
        let half = before.min(action.x - self.gap - middle).max(0);
        let start = if half > 0 {
            middle - half
        } else {
            back.x + back.w + self.gap
        };
        let title = Rect {
            x: start,
            y: top,
            w: 2 * half,
            h: self.row,
        };
        (back, title, action)
    }

    fn modes(&self, x: i32, y: i32, width: i32) -> [Rect; 2] {
        let each = (width - self.gap) / 2;
        [0, 1].map(|index| Rect {
            x: x + index * (each + self.gap),
            y,
            w: each,
            h: self.row,
        })
    }
}

fn wide_layout(
    size: (i32, i32),
    metrics: MenuMetrics,
    content: &SetupContent,
) -> Option<SetupLayout> {
    let scale = metrics.scale;
    let (edge, gap, pad) = (EDGE * scale, metrics.gap() * scale, metrics.pad() * scale);
    let shadow = card_shadow(scale);
    let card_gap = 2 * gap + shadow;
    let width = (size.0 - 2 * edge).min(CONTENT_WIDTH * scale);
    let left = (size.0 - width) / 2;
    let right_x = left + LEFT_CARD * scale + card_gap;
    let right_w = left + width - right_x;
    if right_w < 2 * MIN_CELL * scale + gap + 2 * pad {
        return None;
    }
    let legend = LEGEND * scale;
    let fields = content.map_fields;
    let attempts = [
        (metrics.button(), RULE_ROWS),
        (metrics.button(), RULE_ROWS - 1),
        (metrics.compact_button(), RULE_ROWS),
        (metrics.compact_button(), RULE_ROWS - 1),
    ];
    let (sizes, rules_count, players, column, map_min, available, map_rows) = MAP_COLUMNS
        .into_iter()
        .flat_map(|columns| attempts.map(|attempt| (columns, attempt)))
        .find_map(|(columns, (button, rules_count))| {
            let map_rows = map_rows(fields, content.full_width_fields, columns);
            let sizes = Sizes::new(metrics, button);
            let row = sizes.row;
            let available = size.1 - edge - shadow - (edge + row + 2 * gap);
            let head = 2 * pad + legend + gap;
            let players = head
                + if content.lobby.is_some() {
                    row + gap + row + gap + SHOWN_SEATS * NAME * scale
                } else {
                    sizes.stack(SHOWN_SEATS)
                };
            let rules = head + sizes.stack(rules_count);
            let list = sizes.stack(map_rows.len() as i32);
            let preview = if content.full_width_fields > 0 {
                MIN_PLACEHOLDER
            } else {
                MIN_PREVIEW
            };
            let map_min = 2 * pad + row + 2 * gap + preview * scale + list;
            let column = players + card_gap + rules;
            (column <= available && map_min <= available).then_some((
                sizes,
                rules_count,
                players,
                column,
                map_min,
                available,
                map_rows,
            ))
        })?;
    let row = sizes.row;
    let height = available.min(column + LEFT_SURPLUS * scale).max(map_min);
    let extra = (MAX_EXTRA_GAP * scale).min((height - column) / 10);
    let block = row + 2 * gap + height;
    let top = ((size.1 - shadow - block) / 2).max(edge);
    let cards = top + row + 2 * gap;
    let (back, title, action) = sizes.top_bar(left, left + width, top);

    let content_x = left + (LEFT_CARD - LEFT_CONTENT) / 2 * scale;
    let content_w = LEFT_CONTENT * scale;
    let player_gaps = if content.lobby.is_some() {
        2
    } else {
        SHOWN_SEATS - 1
    };
    let players_h = players + player_gaps * extra;
    let people_card = Rect {
        x: left,
        y: cards,
        w: LEFT_CARD * scale,
        h: players_h,
    };
    let legend_of = |card: &Rect| Rect {
        x: content_x,
        y: card.y + pad,
        w: content_w,
        h: legend,
    };
    let rows_top = cards + pad + legend + gap;
    let line = |index: i32| Rect {
        x: content_x,
        y: rows_top + index * (row + gap + extra),
        w: content_w,
        h: row,
    };
    let lines = column_rows(seat_lines(content), 1);
    let people = match content.lobby {
        None => {
            let area = Rect {
                h: SHOWN_SEATS * row + (SHOWN_SEATS - 1) * (gap + extra),
                ..line(0)
            };
            PeoplePanel {
                card: Some(people_card),
                legend: Some(legend_of(&people_card)),
                code: None,
                copy: None,
                skin: None,
                list: sizes.list(area, lines, row + gap + extra),
            }
        }
        Some(_) => {
            let [copy, skin] = sizes.modes(content_x, line(1).y, content_w);
            let name = NAME * scale;
            let area = Rect {
                h: SHOWN_SEATS * name,
                ..line(2)
            };
            PeoplePanel {
                card: Some(people_card),
                legend: Some(legend_of(&people_card)),
                code: Some(line(0)),
                copy: Some(copy),
                skin: Some(skin),
                list: sizes.list_of(area, lines, name, name),
            }
        }
    };

    let rules_y = people_card.y + people_card.h + card_gap;
    let rules_card = Rect {
        x: left,
        y: rules_y,
        w: LEFT_CARD * scale,
        h: cards + height - rules_y,
    };
    let rules_top = rules_y + pad + legend + gap;
    let rules_area = Rect {
        x: content_x,
        y: rules_top,
        w: content_w,
        h: rules_count * row + (rules_count - 1) * (gap + extra),
    };
    let rules = RulesPanel {
        card: Some(rules_card),
        legend: Some(legend_of(&rules_card)),
        list: sizes.list(rules_area, rule_rows(rules_count), row + gap + extra),
    };

    let map_card = Rect {
        x: right_x,
        y: cards,
        w: right_w,
        h: height,
    };
    let inner_x = right_x + pad;
    let inner_w = right_w - 2 * pad;
    let head_y = cards + pad;
    let shuffle = Rect {
        x: inner_x + inner_w - SHUFFLE * scale,
        y: head_y,
        w: SHUFFLE * scale,
        h: row,
    };
    let modes = sizes.modes(inner_x, head_y, inner_w - SHUFFLE * scale - gap);
    let list_h = sizes.stack(map_rows.len() as i32);
    let list_area = Rect {
        x: inner_x,
        y: cards + height - pad - list_h,
        w: inner_w,
        h: list_h,
    };
    let preview_y = head_y + row + gap;
    let preview = Rect {
        x: inner_x,
        y: preview_y,
        w: inner_w,
        h: list_area.y - gap - preview_y,
    };
    let map = MapPanel {
        card: Some(map_card),
        modes,
        shuffle,
        preview,
        list: sizes.list(list_area, map_rows, row + gap),
    };

    Some(SetupLayout {
        scale,
        area: Rect {
            x: 0,
            y: 0,
            w: size.0,
            h: size.1,
        },
        back,
        title,
        action,
        tabs: Vec::new(),
        map: Some(map),
        people: Some(people),
        rules: Some(rules),
    })
}

fn map_tab(sizes: &Sizes, body: Rect, fields: usize) -> MapPanel {
    let (gap, row) = (sizes.gap, sizes.row);
    let rows = column_rows(fields, 1);
    let bottom = body.y + body.h;
    let stacked_preview = (body.w / 2).min(body.h * NARROW_PREVIEW_PERCENT / 100);
    let cramped = body.h < stacked_preview + 4 * row + 3 * gap;
    let (left_w, room_h) = if body.w >= WIDE_BODY * sizes.scale || cramped {
        (body.w * MAP_HALF_PERCENT / 100, body.h - 2 * (row + gap))
    } else {
        (body.w, stacked_preview)
    };
    let preview_h = room_h.min(left_w * PREVIEW_HEIGHT_PERCENT / 100);
    let modes = sizes.modes(body.x, body.y, left_w);
    let preview = Rect {
        x: body.x,
        y: body.y + row + gap,
        w: left_w,
        h: preview_h,
    };
    let shuffle = Rect {
        x: body.x,
        y: preview.y + preview.h + gap,
        w: left_w,
        h: row,
    };
    let list_area = if left_w < body.w {
        Rect {
            x: body.x + left_w + 2 * gap,
            w: body.w - left_w - 2 * gap,
            ..body
        }
    } else {
        let y = shuffle.y + row + gap;
        Rect {
            y,
            h: bottom - y,
            ..body
        }
    };
    MapPanel {
        card: None,
        modes,
        shuffle,
        preview,
        list: sizes.list(list_area, rows, row + gap),
    }
}

fn people_tab(sizes: &Sizes, body: Rect, content: &SetupContent) -> PeoplePanel {
    let (gap, row) = (sizes.gap, sizes.row);
    let wide = body.w >= WIDE_BODY * sizes.scale;
    let stacked_lobby = (3 + SHOWN_SEATS) * row + 3 * gap;
    if content.lobby.is_none() {
        let columns = if wide { 2 } else { 1 };
        return PeoplePanel {
            card: None,
            legend: None,
            code: None,
            copy: None,
            skin: None,
            list: sizes.list(body, column_rows(seat_lines(content), columns), row + gap),
        };
    }
    let wide = wide || body.h < stacked_lobby;
    let width = if wide { (body.w - 2 * gap) / 2 } else { body.w };
    let line = |index: i32| Rect {
        x: body.x,
        y: body.y + index * (row + gap),
        w: width,
        h: row,
    };
    let (names_x, names_y) = if wide {
        (body.x + width + 2 * gap, body.y)
    } else {
        (body.x, line(3).y)
    };
    let area = Rect {
        x: names_x,
        y: names_y,
        w: width,
        h: body.y + body.h - names_y,
    };
    PeoplePanel {
        card: None,
        legend: None,
        code: Some(line(0)),
        copy: Some(line(1)),
        skin: Some(line(2)),
        list: sizes.list(area, column_rows(seat_lines(content), 1), row),
    }
}

fn rules_tab(sizes: &Sizes, body: Rect) -> RulesPanel {
    let columns = if (body.w - sizes.gap) / 2 >= MIN_CELL * sizes.scale {
        2
    } else {
        1
    };
    RulesPanel {
        card: None,
        legend: None,
        list: sizes.list(
            body,
            column_rows(RULE_FIELDS.len(), columns),
            sizes.row + sizes.gap,
        ),
    }
}

fn tabbed_layout(size: (i32, i32), metrics: MenuMetrics, content: &SetupContent) -> SetupLayout {
    let sizes = Sizes::new(metrics, compact_button(size, metrics));
    let (edge, gap, row) = (sizes.edge, sizes.gap, sizes.row);
    let (back, title, action) = sizes.top_bar(edge, size.0 - edge, edge);
    let tabs_y = edge + row + gap;
    let whole = size.0 - 2 * edge;
    let between = TAB_GAP * sizes.scale;
    let wanted = content
        .tabs
        .map(|label| choice_width(metrics, label, false));
    let tabs = shared_widths(whole - 2 * between, wanted)
        .into_iter()
        .scan(edge, |x, w| {
            let rect = Rect {
                x: *x,
                y: tabs_y,
                w,
                h: row,
            };
            *x += w + between;
            Some(rect)
        })
        .collect();
    let body_y = tabs_y + row + 2 * gap;
    let body = Rect {
        x: edge,
        y: body_y,
        w: whole,
        h: (size.1 - edge - body_y).max(0),
    };
    let shown = |tab: SetupTab| content.tab == tab;
    SetupLayout {
        scale: metrics.scale,
        area: Rect {
            x: 0,
            y: 0,
            w: size.0,
            h: size.1,
        },
        back,
        title,
        action,
        tabs,
        map: shown(SetupTab::Map).then(|| map_tab(&sizes, body, content.map_fields)),
        people: shown(SetupTab::Players).then(|| people_tab(&sizes, body, content)),
        rules: shown(SetupTab::Rules).then(|| rules_tab(&sizes, body)),
    }
}

pub fn setup_layout(size: (i32, i32), metrics: MenuMetrics, content: &SetupContent) -> SetupLayout {
    wide_layout(size, metrics, content).unwrap_or_else(|| tabbed_layout(size, metrics, content))
}

pub fn client_names(mut plan: MenuPlan, metrics: &MenuMetrics, players: usize) -> FieldList {
    plan.take();
    plan.take();
    name_list(plan, metrics, players)
}

pub fn nearby_names(mut plan: MenuPlan, metrics: &MenuMetrics, places: usize) -> FieldList {
    plan.take();
    name_list(plan, metrics, places)
}

pub fn incompatible_parts(rect: &Rect, reason_width: i32, scale: i32) -> (Rect, Rect) {
    let pad = INNER_PAD * scale;
    let reason = Rect {
        x: rect.x + rect.w - pad - reason_width,
        w: reason_width,
        ..*rect
    };
    let name = Rect {
        x: rect.x + pad,
        w: (reason.x - rect.x - 2 * pad).max(0),
        ..*rect
    };
    (name, reason)
}

fn name_list(mut plan: MenuPlan, metrics: &MenuMetrics, players: usize) -> FieldList {
    let shown = players.clamp(1, SHOWN_NAMES);
    let cells: Vec<Rect> = (0..shown)
        .map(|_| plan.take().cell(metrics, 1, 0, 1))
        .collect();
    let first = cells[0];
    let pitch = cells.get(1).map_or(first.h, |second| second.y - first.y);
    let area = Rect {
        h: (shown as i32 - 1) * pitch + first.h,
        ..first
    };
    Sizes::new(*metrics, metrics.button()).list_of(area, column_rows(players, 1), first.h, pitch)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Adornments {
    pub icon: bool,
    pub mark: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowParts {
    pub icon: Option<Rect>,
    pub label: Rect,
    pub value: Rect,
    pub mark: Option<Rect>,
}

pub fn adornments(width: i32, widest_text: i32, scale: i32) -> Adornments {
    let room = width - 2 * INNER_PAD * scale - widest_text;
    let taken = (ICON + ICON_GAP) * scale;
    let icon = taken <= room;
    let used = if icon { taken } else { 0 };
    Adornments {
        icon,
        mark: used + (MARK + MARK_GAP) * scale <= room,
    }
}

pub fn row_parts(rect: &Rect, adornments: Adornments, value_width: i32, scale: i32) -> RowParts {
    let mut start = rect.x + INNER_PAD * scale;
    let mut end = rect.x + rect.w - INNER_PAD * scale;
    let icon = adornments.icon.then(|| Rect {
        x: start,
        w: ICON * scale,
        ..*rect
    });
    if adornments.icon {
        start += (ICON + ICON_GAP) * scale;
    }
    let mark = adornments.mark.then(|| Rect {
        x: end - MARK * scale,
        w: MARK * scale,
        ..*rect
    });
    if adornments.mark {
        end -= (MARK + MARK_GAP) * scale;
    }
    let value_x = (end - value_width).max(start);
    let value = Rect {
        x: value_x,
        w: (end - value_x).max(0),
        ..*rect
    };
    let label = Rect {
        x: start,
        w: (value_x - NAME_VALUE_GAP * scale - start).max(0),
        ..*rect
    };
    RowParts {
        icon,
        label,
        value,
        mark,
    }
}

pub fn list_adornments(
    setup: &LocalSetup,
    fields: &[SetupField],
    widths: &[(usize, i32)],
    scale: i32,
    measure: impl Fn(&str) -> i32,
) -> Adornments {
    let texts: Vec<(bool, i32, i32)> = widths
        .iter()
        .filter_map(|&(index, width)| {
            let field = *fields.get(index)?;
            let value = if field.is_switch() {
                SWITCH_WIDTH * scale
            } else {
                measure(&setup.value_label(field))
            };
            let text = measure(tr(field.label())) + NAME_VALUE_GAP * scale + value;
            Some((field.is_switch(), width, text))
        })
        .collect();
    let icon = texts
        .iter()
        .all(|&(_, width, text)| adornments(width, text, scale).icon);
    let used = if icon { (ICON + ICON_GAP) * scale } else { 0 };
    let mark = texts
        .iter()
        .filter(|(switch, _, _)| !switch)
        .all(|&(_, width, text)| text + used + (MARK + MARK_GAP + 2 * INNER_PAD) * scale <= width);
    Adornments { icon, mark }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeatParts {
    pub cell: SeatCell,
    pub value: Rect,
    pub mark: Rect,
}

pub fn seat_parts(rect: &Rect, metrics: MenuMetrics) -> SeatParts {
    let scale = metrics.scale;
    let cell = seat_cell(*rect, &metrics);
    let mark = Rect {
        x: cell.label.x + cell.label.w - (INNER_PAD + MARK) * scale,
        w: MARK * scale,
        ..cell.label
    };
    let start = cell.preview.x + cell.preview.w + ICON_GAP * scale;
    let value = Rect {
        x: start,
        w: (mark.x - MARK_GAP * scale - start).max(0),
        ..cell.label
    };
    SeatParts { cell, value, mark }
}

pub fn icons_fit(rects: &[Rect], text_widths: &[i32], metrics: MenuMetrics) -> bool {
    rects
        .iter()
        .zip(text_widths)
        .all(|(rect, &text)| choice_width(metrics, text, true) <= rect.w)
}

pub fn choice_width(metrics: MenuMetrics, text_width: i32, icon: bool) -> i32 {
    let mut inset = metrics.text_pad() * metrics.scale;
    if icon {
        inset = inset.max((ICON + INNER_PAD + 1) * metrics.scale);
    }
    text_width + 2 * inset
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PopupLayout {
    pub frame: Rect,
    pub cells: Vec<Rect>,
}

pub fn popup_layout(
    area: &Rect,
    anchor: &Rect,
    metrics: MenuMetrics,
    count: usize,
    widest: i32,
) -> PopupLayout {
    let scale = metrics.scale;
    let (edge, pad, gap) = (EDGE * scale, metrics.pad() * scale, metrics.gap() * scale);
    let count = count.max(1);
    let row = anchor.h;
    let room = (area.w - 2 * edge, area.h - 2 * edge);
    let measure = |columns: usize| {
        let rows = count.div_ceil(columns) as i32;
        let columns = columns as i32;
        let share = (anchor.w - 2 * pad - (columns - 1) * gap) / columns;
        let cell = widest.max(share);
        let width = columns * cell + (columns - 1) * gap + 2 * pad;
        let height = rows * row + (rows - 1) * gap + 2 * pad;
        (columns, rows, cell, width, height)
    };
    let preferred = (count > POPUP_WIDE_FROM).then_some(POPUP_WIDE_COLUMNS);
    let (columns, rows, cell, row) = preferred
        .into_iter()
        .chain(1..=count)
        .map(measure)
        .find(|&(_, _, _, width, height)| width <= room.0 && height <= room.1)
        .map_or_else(
            || {
                let (columns, rows, cell, _, _) = measure(count.min(POPUP_WIDE_COLUMNS));
                let widest_cell = (room.0 - 2 * pad - (columns - 1) * gap) / columns;
                let tallest_row = (room.1 - 2 * pad - (rows - 1) * gap) / rows;
                (columns, rows, cell.min(widest_cell), row.min(tallest_row))
            },
            |(columns, rows, cell, _, _)| (columns, rows, cell, row),
        );
    let width = columns * cell + (columns - 1) * gap + 2 * pad;
    let height = rows * row + (rows - 1) * gap + 2 * pad;
    let (left, top) = (area.x + edge, area.y + edge);
    let (right, bottom) = (area.x + area.w - edge, area.y + area.h - edge);
    let x = (anchor.x + anchor.w - width).min(right - width).max(left);
    let below = anchor.y + anchor.h + gap;
    let above = anchor.y - gap - height;
    let y = if below + height <= bottom {
        below
    } else if above >= top {
        above
    } else {
        below.min(bottom - height).max(top)
    };
    let cells = (0..count as i32)
        .map(|index| Rect {
            x: x + pad + index % columns * (cell + gap),
            y: y + pad + index / columns * (row + gap),
            w: cell,
            h: row,
        })
        .collect();
    PopupLayout {
        frame: Rect {
            x,
            y,
            w: width,
            h: height,
        },
        cells,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map_preview::{fitted, shown_columns};
    use crate::menu_plan::{client_items, nearby_items};
    use crate::safe_layout::{menu_metrics, within};
    use crate::setup::{DRAWN_FIELDS, GENERATED_FIELDS, SHAPED_FIELDS};
    use sf_game::MapSize;

    struct Case {
        screen: (i32, i32),
        metrics: MenuMetrics,
        content: SetupContent,
        layout: SetupLayout,
    }

    fn full_width(map_fields: usize) -> usize {
        if map_fields == SHAPED_FIELDS.len() {
            DRAWN_FIELDS.len()
        } else {
            0
        }
    }

    fn cases() -> Vec<Case> {
        let mut cases = Vec::new();
        for (screen, coarse) in TEST_SCREENS {
            for tab in [SetupTab::Map, SetupTab::Players, SetupTab::Rules] {
                for map_fields in [
                    GENERATED_FIELDS.len(),
                    DRAWN_FIELDS.len(),
                    SHAPED_FIELDS.len(),
                ] {
                    for (lobby, seats) in [
                        (None, 2),
                        (None, 4),
                        (None, 8),
                        (Some(1), 2),
                        (Some(4), 4),
                        (Some(8), 8),
                    ] {
                        let metrics = menu_metrics(screen, coarse);
                        let tabs = [28, 41, 33].map(|width| width * metrics.scale);
                        let content = SetupContent {
                            tab,
                            lobby,
                            map_fields,
                            full_width_fields: full_width(map_fields),
                            tabs,
                            seats,
                        };
                        let layout = setup_layout(screen, metrics, &content);
                        cases.push(Case {
                            screen,
                            metrics,
                            content,
                            layout,
                        });
                    }
                }
            }
        }
        cases
    }

    impl Case {
        fn name(&self) -> String {
            format!("{:?} {:?}", self.screen, self.content)
        }

        fn lists(&self) -> Vec<(&FieldList, usize)> {
            let map = self.layout.map.as_ref();
            let rules = self.layout.rules.as_ref();
            map.map(|map| (&map.list, self.content.map_fields))
                .into_iter()
                .chain(rules.map(|rules| (&rules.list, RULE_FIELDS.len())))
                .collect()
        }
    }

    #[test]
    fn tabs_stay_equal_unless_a_label_needs_the_spare_room_of_the_others() {
        assert_eq!(shared_widths(336, [96, 122, 106]), [100, 126, 110]);
        assert_eq!(shared_widths(336, [96, 100, 106]), [112, 112, 112]);
        assert_eq!(shared_widths(300, [96, 122, 106]), [100, 100, 100]);
    }

    #[test]
    fn panels_leave_room_below_their_shadow() {
        for case in cases() {
            let layout = &case.layout;
            if case.screen.0 < case.screen.1 {
                continue;
            }
            let scale = layout.scale;
            let cards = [
                layout.map.as_ref().and_then(|map| map.card),
                layout.people.as_ref().and_then(|people| people.card),
                layout.rules.as_ref().and_then(|rules| rules.card),
            ];
            for card in cards.into_iter().flatten() {
                let foot = card.y + card.h + card_shadow(scale);
                assert!(
                    foot <= case.screen.1 - 3 * scale,
                    "{} {card:?}",
                    case.name()
                );
            }
        }
    }

    #[test]
    fn the_title_sits_in_the_middle_of_the_screen() {
        for case in cases() {
            let title = case.layout.title;
            if title.w == 0 {
                continue;
            }
            let off = 2 * title.x + title.w - case.screen.0;
            assert!(off.abs() <= case.layout.scale, "{} {title:?}", case.name());
        }
    }

    #[test]
    fn everything_stays_on_screen_and_apart() {
        for case in cases() {
            let layout = &case.layout;
            let zones = layout.zones();
            for (index, zone) in zones.iter().enumerate() {
                assert!(within(zone, &layout.area), "{} {zone:?}", case.name());
                assert!(zone.w >= 0 && zone.h > 0, "{} {zone:?}", case.name());
                for other in &zones[index + 1..] {
                    assert!(
                        !zone.intersects(other),
                        "{} {zone:?} {other:?}",
                        case.name()
                    );
                }
            }
            let mut passive = vec![layout.title];
            passive.extend(layout.map.iter().map(|map| map.preview));
            if let Some(people) = &layout.people
                && case.content.lobby.is_some()
            {
                passive.extend(people.code);
                passive.extend(people.list.cells(0).into_iter().map(|(_, rect)| rect));
            }
            let least = case.metrics.compact_button() * case.metrics.scale;
            for zone in zones.iter().filter(|zone| !passive.contains(zone)) {
                assert!(zone.h >= least, "{} {zone:?}", case.name());
            }
        }
    }

    #[test]
    fn large_screens_show_everything_at_once() {
        for case in cases() {
            let large = (!case.metrics.coarse
                && ![(960, 600), (640, 480), (1024, 768)].contains(&case.screen))
                || case.screen == (1366, 1024);
            if !large {
                continue;
            }
            let layout = &case.layout;
            assert!(layout.tabs.is_empty(), "{}", case.name());
            assert!(layout.map.is_some() && layout.people.is_some() && layout.rules.is_some());
            for (list, _) in case.lists() {
                assert_eq!(list.bar, None, "{}", case.name());
            }
        }
    }

    #[test]
    fn every_option_can_be_reached() {
        for case in cases() {
            for (list, count) in case.lists() {
                let mut seen: Vec<usize> = (0..=list.rows.len())
                    .flat_map(|first| list.cells(first))
                    .map(|(index, _)| index)
                    .collect();
                seen.sort_unstable();
                seen.dedup();
                assert_eq!(seen, (0..count).collect::<Vec<_>>(), "{}", case.name());
            }
        }
    }

    #[test]
    fn eight_seats_can_all_be_reached() {
        for case in cases() {
            let Some(people) = &case.layout.people else {
                continue;
            };
            let lines = match case.content.lobby {
                Some(count) => count,
                None => (case.content.seats + 1).min(MAX_SEATS),
            };
            let list = &people.list;
            let mut seen: Vec<usize> = (0..=list.rows.len())
                .flat_map(|first| list.cells(first))
                .map(|(index, _)| index)
                .collect();
            seen.sort_unstable();
            seen.dedup();
            assert_eq!(seen, (0..lines).collect::<Vec<_>>(), "{}", case.name());
            assert_eq!(list.bar.is_some(), list.rows.len() > list.visible);
            if case.layout.tabs.is_empty() {
                assert!(list.visible <= 4, "{}", case.name());
                assert_eq!(case.layout.scrolling(SetupTab::Map), Some(list));
            }
        }
    }

    #[test]
    fn the_wide_players_card_keeps_its_height_with_eight_seats() {
        let metrics = menu_metrics((1280, 720), false);
        let card = |seats| {
            let content = SetupContent {
                tab: SetupTab::Players,
                lobby: None,
                map_fields: GENERATED_FIELDS.len(),
                full_width_fields: 0,
                tabs: [28, 41, 33],
                seats,
            };
            let people = setup_layout((1280, 720), metrics, &content).people.unwrap();
            (people.card, people.list.visible)
        };
        assert_eq!(card(2), (card(8).0, 3));
        assert_eq!(card(8).1, 4);
    }

    #[test]
    fn the_waiting_room_scrolls_through_eight_names() {
        for (screen, coarse) in TEST_SCREENS {
            let metrics = menu_metrics(screen, coarse);
            let plan = MenuPlan::new(screen, &metrics, &client_items(8, false));
            let list = client_names(plan, &metrics, 8);
            assert_eq!((list.visible, list.rows.len()), (4, 8), "{screen:?}");
            assert!(list.bar.is_some(), "{screen:?}");
            let mut seen: Vec<usize> = (0..=8)
                .flat_map(|first| list.cells(first))
                .map(|(index, _)| index)
                .collect();
            seen.sort_unstable();
            seen.dedup();
            assert_eq!(seen, (0..8).collect::<Vec<_>>(), "{screen:?}");
            let window = Rect {
                x: 0,
                y: 0,
                w: screen.0,
                h: screen.1,
            };
            assert!(within(&list.area, &window), "{screen:?} {:?}", list.area);
        }
        let metrics = menu_metrics((667, 375), true);
        let few = MenuPlan::new((667, 375), &metrics, &client_items(3, false));
        let list = client_names(few, &metrics, 3);
        assert_eq!((list.visible, list.bar), (3, None));
    }

    #[test]
    fn a_nearby_room_gives_the_copy_link_room_to_the_looks_button() {
        for case in cases() {
            let layout = case.layout.clone().without_copy_link();
            let (Some(before), Some(after)) = (&case.layout.people, &layout.people) else {
                continue;
            };
            assert_eq!(after.copy, None, "{}", case.name());
            let (Some(copy), Some(skin)) = (before.copy, before.skin) else {
                assert_eq!(before, after, "{}", case.name());
                continue;
            };
            let merged = after.skin.unwrap();
            assert_eq!((merged.x, merged.y), (copy.x, copy.y), "{}", case.name());
            assert_eq!(
                merged.x + merged.w,
                skin.x.max(copy.x) + skin.w,
                "{}",
                case.name()
            );
        }
    }

    #[test]
    fn the_nearby_list_shows_four_games_and_scrolls_beyond() {
        for (screen, coarse) in TEST_SCREENS {
            let metrics = menu_metrics(screen, coarse);
            for (places, visible) in [(0, 1), (1, 1), (8, 4)] {
                let plan = MenuPlan::new(screen, &metrics, &nearby_items(places));
                let list = nearby_names(plan, &metrics, places);
                assert_eq!(list.rows.len(), places, "{screen:?}");
                if places > 0 {
                    assert_eq!(list.visible, visible, "{screen:?} {places}");
                }
                assert_eq!(list.bar.is_some(), places > 4, "{screen:?} {places}");
            }
        }
    }

    #[test]
    fn the_preview_stays_readable() {
        for case in cases() {
            let Some(map) = &case.layout.map else {
                continue;
            };
            let scale = case.metrics.scale;
            let (width, height) = match case.layout.tabs.is_empty() {
                true if case.content.full_width_fields > 0 => (300, MIN_PLACEHOLDER),
                true => (300, 139),
                false => (120, 56),
            };
            assert!(
                map.preview.w >= width * scale && map.preview.h >= height * scale,
                "{} {:?}",
                case.name(),
                map.preview
            );
        }
    }

    #[test]
    fn the_map_picture_fills_its_frame() {
        for case in cases()
            .iter()
            .filter(|case| case.content.map_fields == GENERATED_FIELDS.len())
        {
            let Some(map) = &case.layout.map else {
                continue;
            };
            let edge = 4 * case.metrics.scale;
            let room = (map.preview.w - edge, map.preview.h - edge);
            for size in [
                MapSize::Small,
                MapSize::Medium,
                MapSize::Large,
                MapSize::Huge,
            ] {
                let (island, height) = size.dimensions();
                let columns = shown_columns((island as u32, height as u32), room);
                let (shown_w, shown_h) = fitted((columns, height as u32), room);
                assert!(
                    shown_w as i32 * 100 >= room.0 * 99 && shown_h as i32 * 100 >= room.1 * 85,
                    "{} {size:?}: {shown_w}x{shown_h} in {room:?}",
                    case.name(),
                );
            }
        }
    }

    #[test]
    fn columns_end_on_the_same_line() {
        for case in cases() {
            if !case.layout.tabs.is_empty() {
                continue;
            }
            let map = case.layout.map.as_ref().and_then(|map| map.card);
            let people = case.layout.people.as_ref().and_then(|people| people.card);
            let rules = case.layout.rules.as_ref().and_then(|rules| rules.card);
            let (map, people, rules) = (map.unwrap(), people.unwrap(), rules.unwrap());
            assert_eq!(map.y, people.y, "{}", case.name());
            assert_eq!(map.y + map.h, rules.y + rules.h, "{}", case.name());
            let list = &case.layout.rules.as_ref().unwrap().list;
            assert!(within(&list.area, &rules), "{}", case.name());
        }
    }

    #[test]
    fn a_choice_list_stays_on_screen() {
        for case in cases() {
            let layout = &case.layout;
            let mut anchors: Vec<Rect> = case
                .lists()
                .into_iter()
                .flat_map(|(list, _)| list.cells(0))
                .map(|(_, rect)| rect)
                .collect();
            if case.content.lobby.is_none() {
                anchors.extend(
                    layout
                        .people
                        .iter()
                        .flat_map(|people| people.list.cells(0))
                        .map(|(_, rect)| rect),
                );
            }
            let widest = 100 * case.metrics.scale;
            for anchor in &anchors {
                for count in 2..=9 {
                    let popup = popup_layout(&layout.area, anchor, case.metrics, count, widest);
                    assert!(
                        within(&popup.frame, &layout.area),
                        "{} {count} {popup:?}",
                        case.name()
                    );
                    assert_eq!(popup.cells.len(), count);
                    for (index, cell) in popup.cells.iter().enumerate() {
                        assert!(within(cell, &popup.frame), "{} {count}", case.name());
                        assert!(
                            popup.cells[index + 1..]
                                .iter()
                                .all(|other| !cell.intersects(other)),
                            "{} {count}",
                            case.name()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn icons_give_way_before_text() {
        let both = adornments(100 + 10 + 21 + 20, 100, 1);
        assert_eq!((both.icon, both.mark), (true, true));
        let icon_only = adornments(100 + 10 + 21, 100, 1);
        assert_eq!((icon_only.icon, icon_only.mark), (true, false));
        let mark_only = adornments(100 + 10 + 20, 100, 1);
        assert_eq!((mark_only.icon, mark_only.mark), (false, true));
        let text_only = adornments(100 + 10, 100, 1);
        assert_eq!((text_only.icon, text_only.mark), (false, false));
        let rect = Rect {
            x: 0,
            y: 0,
            w: 110,
            h: 22,
        };
        let parts = row_parts(&rect, text_only, 40, 1);
        assert_eq!((parts.icon, parts.mark), (None, None));
        assert_eq!((parts.label.w, parts.value.w), (54, 40));
    }
}
