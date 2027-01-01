use crate::hud::{player_name, round_title};
use crate::layout::{Rect, TEXT_ROWS};
use crate::menu_plan::{EDGE, MENU_WIDTH, MenuMetrics};
use sf_lang::{fill, tr};

const BACK_WIDTH: i32 = 80;
const ACTION_WIDTH: i32 = 88;
const COMPACT_HEIGHT: i32 = 240;
const COMPACT_WIDTH: i32 = 360;

const ROOMY_HEIGHT: i32 = 360;

const LAST_PLAYER: u8 = 7;
const LONGEST_ROUND: u32 = 99;

const BAR_TITLES: [&str; 5] = [
    "Apparence",
    "Réglages",
    "Partie locale",
    "Salon",
    "Tutoriel",
];

const MENU_TITLES: [&str; 10] = [
    "Sand Fight",
    "Jouer",
    "En ligne",
    "Pause",
    "Développement",
    "Rejoindre",
    "À proximité",
    "Fin de la partie",
    "Erreur",
    "Bluetooth",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenTitles {
    pub bar: Vec<String>,
    pub menu: Vec<String>,
}

pub fn screen_titles() -> ScreenTitles {
    let named = |titles: &[&'static str]| -> Vec<String> {
        titles.iter().map(|&title| tr(title).to_string()).collect()
    };
    let turn = fill(tr("Tour de {0}"), &[&player_name(LAST_PLAYER)]);
    let mut menu = named(&MENU_TITLES);
    menu.extend([turn, round_title(LONGEST_ROUND)]);
    ScreenTitles {
        bar: named(&BAR_TITLES),
        menu,
    }
}

pub fn screen_title_scale(
    screen: (i32, i32),
    metrics: MenuMetrics,
    widest_bar: i32,
    widest_menu: i32,
) -> i32 {
    let scale = metrics.scale;
    let bar = compact_plan(screen, metrics, false, true).title;
    let menu = (MENU_WIDTH * scale).min(screen.0 - 2 * EDGE * scale);
    let double = 2 * scale;
    let fits = widest_bar * double <= bar.w
        && widest_menu * double <= menu
        && TEXT_ROWS * double <= bar.h + metrics.gap() * scale;
    if fits { double } else { scale }
}

pub fn compact_button(screen: (i32, i32), metrics: MenuMetrics) -> i32 {
    if screen.1 >= ROOMY_HEIGHT * metrics.scale {
        metrics.button()
    } else {
        metrics.compact_button()
    }
}

pub fn is_compact(screen: (i32, i32), metrics: MenuMetrics) -> bool {
    screen.1 < COMPACT_HEIGHT * metrics.scale || screen.0 < COMPACT_WIDTH * metrics.scale
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompactPlan {
    pub back: Rect,
    pub title: Rect,
    pub action: Option<Rect>,
    pub tabs: Option<[Rect; 2]>,
    pub body: Rect,
}

impl CompactPlan {
    pub fn shifted(self, dx: i32, dy: i32) -> CompactPlan {
        let moved = |rect: Rect| rect.shifted(dx, dy);
        CompactPlan {
            back: moved(self.back),
            title: moved(self.title),
            action: self.action.map(moved),
            tabs: self.tabs.map(|tabs| tabs.map(moved)),
            body: moved(self.body),
        }
    }
}

pub fn compact_plan(
    screen: (i32, i32),
    metrics: MenuMetrics,
    tabs: bool,
    action: bool,
) -> CompactPlan {
    let scale = metrics.scale;
    let edge = EDGE * scale;
    let button = compact_button(screen, metrics) * scale;
    let gap = metrics.gap() * scale;
    let back = Rect {
        x: edge,
        y: edge,
        w: BACK_WIDTH * scale,
        h: button,
    };
    let action_rect = Rect {
        x: screen.0 - edge - ACTION_WIDTH * scale,
        y: edge,
        w: ACTION_WIDTH * scale,
        h: button,
    };
    let title = Rect {
        x: back.x + back.w + gap,
        y: edge,
        w: (action_rect.x - gap - (back.x + back.w + gap)).max(0),
        h: button,
    };
    let bar_bottom = edge + button;
    let tab_rects = tabs.then(|| {
        let width = screen.0 - 2 * edge;
        let each = (width - gap) / 2;
        let y = bar_bottom + gap;
        [
            Rect {
                x: edge,
                y,
                w: each,
                h: button,
            },
            Rect {
                x: edge + each + gap,
                y,
                w: width - each - gap,
                h: button,
            },
        ]
    });
    let content_bottom = if tabs {
        bar_bottom + gap + button
    } else {
        bar_bottom
    };
    let body_top = content_bottom + 2 * gap;
    CompactPlan {
        back,
        title,
        action: action.then_some(action_rect),
        tabs: tab_rects,
        body: Rect {
            x: edge,
            y: body_top,
            w: screen.0 - 2 * edge,
            h: (screen.1 - edge - body_top).max(0),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PHONES: [(i32, i32); 3] = [(844, 390), (740, 360), (667, 375)];
    const DESKTOPS: [(i32, i32); 3] = [(640, 360), (800, 600), (1280, 720)];

    fn phone_metrics() -> MenuMetrics {
        MenuMetrics {
            scale: 2,
            coarse: true,
        }
    }

    #[test]
    fn a_screen_title_is_double_unless_the_widest_one_does_not_fit() {
        let phone = MenuMetrics {
            scale: 1,
            coarse: true,
        };
        assert_eq!(screen_title_scale((568, 320), phone, 70, 90), 2);
        assert_eq!(screen_title_scale((568, 320), phone, 10_000, 90), 1);
        assert_eq!(screen_title_scale((568, 320), phone, 70, 101), 1);
        assert_eq!(screen_title_scale((320, 568), phone, 70, 90), 1);
    }

    fn inside(rect: &Rect, screen: (i32, i32)) -> bool {
        rect.x >= 0 && rect.y >= 0 && rect.x + rect.w <= screen.0 && rect.y + rect.h <= screen.1
    }

    fn zones(plan: &CompactPlan) -> Vec<Rect> {
        let mut zones = vec![plan.back, plan.title, plan.body];
        zones.extend(plan.action);
        if let Some(tabs) = plan.tabs {
            zones.extend(tabs);
        }
        zones
    }

    #[test]
    fn compact_screens_are_phones_only() {
        for screen in PHONES {
            assert!(is_compact(screen, phone_metrics()), "{screen:?}");
        }
        for screen in DESKTOPS {
            let scale = crate::layout::ui_scale(screen, false);
            let metrics = MenuMetrics {
                scale,
                coarse: false,
            };
            assert!(!is_compact(screen, metrics), "{screen:?}");
        }
    }

    #[test]
    fn compact_plan_stays_on_screen() {
        for screen in PHONES {
            for tabs in [false, true] {
                for action in [false, true] {
                    let plan = compact_plan(screen, phone_metrics(), tabs, action);
                    let all = zones(&plan);
                    for zone in &all {
                        assert!(inside(zone, screen), "{screen:?} {zone:?}");
                    }
                    for (index, a) in all.iter().enumerate() {
                        for b in &all[index + 1..] {
                            assert!(!a.intersects(b), "{screen:?} {a:?} {b:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn top_bar_keeps_back_left_and_action_right() {
        for screen in PHONES {
            let plan = compact_plan(screen, phone_metrics(), true, true);
            let action = plan.action.expect("action");
            assert!(plan.back.x < screen.0 / 2);
            assert!(action.x > screen.0 / 2);
            assert_eq!(plan.back.y, action.y);
            assert!(plan.back.x + plan.back.w <= plan.title.x);
            assert!(plan.title.x + plan.title.w <= action.x);
            assert_eq!(plan.back.w, 80 * 2);
            assert_eq!(action.w, 88 * 2);
        }
    }
}
