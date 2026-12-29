use crate::access::Access;
use crate::layout::{Insets, Rect, safe_area, ui_scale};
use crate::menu_plan::{Item, MenuMetrics, MenuPlan, join_items, titled_items};
use crate::platform::{LINK_LINE, READY_LINE, window_size};
use crate::screens::{MenuItem, menu_items, online_items, play_items};

const SCRIPT: &str = include_str!("../../../../mobile/android/smoke.sh");
const BASE_DENSITY: f32 = 160.0;
const CODE_FIELD_SLOT: usize = 2;
const LARGEST_BOTTOM_INSET: i32 = 48;
const FIELD_BORDER: i32 = 6;

fn setting(name: &str) -> String {
    SCRIPT
        .lines()
        .find_map(|line| line.strip_prefix(name)?.strip_prefix('='))
        .unwrap_or_else(|| panic!("smoke.sh ne définit pas {name}"))
        .trim_matches('"')
        .to_string()
}

struct Screen {
    size: (i32, i32),
    density: f32,
    metrics: MenuMetrics,
}

impl Screen {
    fn of_the_script() -> Screen {
        let size = setting("SCREEN_SIZE");
        let (width, height) = size.split_once('x').unwrap();
        let density = setting("SCREEN_DENSITY").parse::<f32>().unwrap() / BASE_DENSITY;
        let size = window_size((width.parse().unwrap(), height.parse().unwrap()), density);
        Screen {
            size,
            density,
            metrics: MenuMetrics {
                scale: ui_scale(size, true),
                coarse: true,
            },
        }
    }

    fn physical(&self, logical: i32) -> i32 {
        (logical as f32 * self.density) as i32
    }

    fn center(&self, plan: &MenuPlan, slot: usize) -> String {
        let cell = plan.slots()[slot].cell(&self.metrics, 1, 0, 1);
        format!(
            "{} {}",
            self.physical(cell.x + cell.w / 2),
            self.physical(cell.y + cell.h / 2)
        )
    }

    fn plan(&self, items: &[Item], bottom: i32) -> MenuPlan {
        let insets = Insets {
            bottom,
            ..Insets::default()
        };
        let area = safe_area(self.size, insets);
        MenuPlan::new((area.w, area.h), &self.metrics, items).shifted(area)
    }

    fn typical(&self, items: &[Item]) -> MenuPlan {
        self.plan(items, LARGEST_BOTTOM_INSET / 2)
    }
}

fn button_slot(items: &[(MenuItem, &str)], wanted: MenuItem) -> usize {
    1 + items.iter().position(|(item, _)| *item == wanted).unwrap()
}

#[test]
fn the_smoke_test_touches_the_buttons_where_the_game_draws_them() {
    let screen = Screen::of_the_script();
    let home = menu_items(false, true);
    let home_plan = screen.typical(&titled_items(home.len()));
    let play = screen.center(&home_plan, button_slot(&home, MenuItem::Play));
    let play_items = play_items(Access::Internet);
    let play_plan = screen.typical(&titled_items(play_items.len() + 1));
    let online = screen.center(&play_plan, button_slot(&play_items, MenuItem::Online));
    let online_items = online_items(Access::Internet, true);
    let online_plan = screen.typical(&titled_items(online_items.len() + 1));
    let join = screen.center(&online_plan, button_slot(&online_items, MenuItem::Join));
    let form = screen.typical(&join_items());
    let field = screen.center(&form, CODE_FIELD_SLOT);
    let title = home_plan.slots()[0].cell(&screen.metrics, 1, 0, 1);
    let title = [title.x, title.y, title.w, title.h]
        .map(|value| screen.physical(value).to_string())
        .join(" ");
    assert_eq!(
        [
            setting("TITLE_BOX"),
            setting("PLAY_BUTTON"),
            setting("ONLINE_BUTTON"),
            setting("JOIN_BUTTON"),
            setting("CODE_FIELD"),
        ],
        [title, play, online, join, field],
        "écran logique {:?}",
        screen.size
    );
}

fn contains(rect: Rect, screen: &Screen, point: &str) -> bool {
    let mut values = point
        .split(' ')
        .map(|value| value.parse::<f32>().unwrap() / screen.density);
    let (x, y) = (values.next().unwrap(), values.next().unwrap());
    x > rect.x as f32
        && x < (rect.x + rect.w) as f32
        && y > rect.y as f32
        && y < (rect.y + rect.h) as f32
}

#[test]
fn the_touches_reach_their_buttons_whatever_the_bottom_margin() {
    let screen = Screen::of_the_script();
    let home = menu_items(false, true);
    let targets = [
        (
            "PLAY_BUTTON",
            titled_items(home.len()),
            button_slot(&home, MenuItem::Play),
        ),
        (
            "ONLINE_BUTTON",
            titled_items(play_items(Access::Internet).len() + 1),
            button_slot(&play_items(Access::Internet), MenuItem::Online),
        ),
        (
            "JOIN_BUTTON",
            titled_items(online_items(Access::Internet, true).len() + 1),
            button_slot(&online_items(Access::Internet, true), MenuItem::Join),
        ),
        ("CODE_FIELD", join_items(), CODE_FIELD_SLOT),
    ];
    let mut missed = Vec::new();
    for bottom in 0..=LARGEST_BOTTOM_INSET {
        for (name, items, slot) in &targets {
            let plan = screen.plan(items, bottom);
            let cell = plan.slots()[*slot].cell(&screen.metrics, 1, 0, 1);
            if !contains(cell, &screen, &setting(name)) {
                missed.push(format!("{name} marge {bottom} cellule {cell:?}"));
            }
        }
    }
    assert!(missed.is_empty(), "{missed:#?}");
}

#[test]
fn the_typed_text_is_looked_for_inside_the_code_field() {
    let screen = Screen::of_the_script();
    let cells: Vec<Rect> = (0..=LARGEST_BOTTOM_INSET)
        .map(|bottom| {
            screen.plan(&join_items(), bottom).slots()[CODE_FIELD_SLOT].cell(
                &screen.metrics,
                1,
                0,
                1,
            )
        })
        .collect();
    let top = cells.iter().map(|cell| cell.y).min().unwrap();
    let bottom = cells.iter().map(|cell| cell.y + cell.h).max().unwrap();
    let left = cells[0].x + FIELD_BORDER;
    let expected = [left, top, cells[0].w / 3, bottom - top]
        .map(|value| screen.physical(value).to_string())
        .join(" ");
    assert_eq!(setting("FIELD_BOX"), expected);
    assert!(
        cells
            .iter()
            .all(|cell| !contains(*cell, &screen, &setting("OUTSIDE_FIELDS")))
    );
}

#[test]
fn the_smoke_test_waits_for_the_line_the_game_writes() {
    assert_eq!(setting("READY_LINE"), READY_LINE);
    assert_eq!(setting("LINK_LINE"), LINK_LINE);
}
