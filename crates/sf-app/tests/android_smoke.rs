use sf_app::layout::ui_scale;
use sf_app::menu_plan::{MenuMetrics, MenuPlan, join_items, titled_items};
use sf_app::platform::{READY_LINE, window_size};
use sf_app::screens::{MenuItem, ONLINE_ITEMS, PLAY_ITEMS, menu_items};

const SCRIPT: &str = include_str!("../../../mobile/android/smoke.sh");
const BASE_DENSITY: f32 = 160.0;
const CODE_FIELD_SLOT: usize = 2;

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

    fn titled(&self, buttons: usize) -> MenuPlan {
        MenuPlan::new(self.size, &self.metrics, &titled_items(buttons), None)
    }
}

fn button_slot(items: &[(MenuItem, &str)], wanted: MenuItem) -> usize {
    1 + items.iter().position(|(item, _)| *item == wanted).unwrap()
}

#[test]
fn the_smoke_test_touches_the_buttons_where_the_game_draws_them() {
    let screen = Screen::of_the_script();
    let home = menu_items(false, true);
    let home_plan = screen.titled(home.len());
    let play = screen.center(&home_plan, button_slot(&home, MenuItem::Play));
    let play_plan = screen.titled(PLAY_ITEMS.len() + 1);
    let online = screen.center(&play_plan, button_slot(&PLAY_ITEMS, MenuItem::Online));
    let online_plan = screen.titled(ONLINE_ITEMS.len() + 1);
    let join = screen.center(&online_plan, button_slot(&ONLINE_ITEMS, MenuItem::Join));
    let form = MenuPlan::new(screen.size, &screen.metrics, &join_items(), None);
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

#[test]
fn the_smoke_test_waits_for_the_line_the_game_writes() {
    assert_eq!(setting("READY_LINE"), READY_LINE);
}
