use crate::layout::Rect;
use crate::menu_plan::{EDGE, MenuMetrics};

const BACK_WIDTH: i32 = 80;
const ACTION_WIDTH: i32 = 88;
const COMPACT_HEIGHT: i32 = 240;
const COMPACT_WIDTH: i32 = 360;

const ROOMY_HEIGHT: i32 = 360;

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

pub fn grid(body: Rect, metrics: MenuMetrics, columns: i32, rows: i32) -> Vec<Rect> {
    let scale = metrics.scale;
    let gap = metrics.gap() * scale;
    let rows_height = (body.h - gap * (rows - 1).max(0)) / rows.max(1);
    let button = rows_height.clamp(metrics.compact_button() * scale, metrics.button() * scale);
    let width = (body.w - gap * (columns - 1)) / columns;
    (0..rows)
        .flat_map(|row| {
            (0..columns).map(move |column| Rect {
                x: body.x + column * (width + gap),
                y: body.y + row * (button + gap),
                w: width,
                h: button,
            })
        })
        .collect()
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

    #[test]
    fn compact_rules_grid_fits_phones() {
        for screen in PHONES {
            let plan = compact_plan(screen, phone_metrics(), true, true);
            let cells = grid(plan.body, phone_metrics(), 2, 4);
            assert_eq!(cells.len(), 8);
            for cell in &cells {
                assert!(plan.body.x <= cell.x && cell.x + cell.w <= plan.body.x + plan.body.w);
                assert!(plan.body.y <= cell.y && cell.y + cell.h <= plan.body.y + plan.body.h);
                assert!(cell.h >= 22 * 2, "{screen:?} {cell:?}");
            }
            assert_gaps(&cells, 4 * 2);
        }
    }

    #[test]
    fn compact_players_grid_fits_phones() {
        for screen in PHONES {
            let plan = compact_plan(screen, phone_metrics(), true, true);
            let cells = grid(plan.body, phone_metrics(), 2, 3);
            assert_eq!(cells.len(), 6);
            for cell in &cells {
                assert!(inside(cell, screen));
                assert!(plan.body.y + plan.body.h >= cell.y + cell.h);
                assert!(cell.h >= 22 * 2);
            }
            assert_gaps(&cells, 4 * 2);
        }
    }

    #[test]
    fn rule_labels_fit_their_cells_on_phones() {
        use sf_game::{AimGuide, GameSettings, MapSize, SeasonMode, TerrainMode};
        let font = sf_assets::Font::load();
        let mut settings = GameSettings::default();
        for screen in PHONES {
            let plan = compact_plan(screen, phone_metrics(), true, true);
            let cells = grid(plan.body, phone_metrics(), 2, 4);
            for size in MapSize::ALL {
                for mode in TerrainMode::ALL {
                    for seasons in SeasonMode::ALL {
                        for guide in AimGuide::ALL {
                            settings.map_size = size;
                            settings.terrain = mode;
                            settings.seasons = seasons;
                            settings.aim_guide = guide;
                            for (index, label) in
                                crate::setup::rule_labels(&settings).iter().enumerate()
                            {
                                let (width, _) = font.measure(label);
                                assert!(
                                    width as i32 * 2 + 4 * 2 * 2 <= cells[index].w,
                                    "{label} {width} {}",
                                    cells[index].w
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    fn assert_gaps(cells: &[Rect], minimum: i32) {
        for (index, a) in cells.iter().enumerate() {
            for b in &cells[index + 1..] {
                assert!(!a.intersects(b));
                let horizontal = (b.x - (a.x + a.w)).max(a.x - (b.x + b.w));
                let vertical = (b.y - (a.y + a.h)).max(a.y - (b.y + b.h));
                assert!(horizontal.max(vertical) >= minimum, "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn grid_reads_row_by_row() {
        let plan = compact_plan((844, 390), phone_metrics(), true, true);
        let cells = grid(plan.body, phone_metrics(), 2, 3);
        assert!(cells[0].x < cells[1].x);
        assert_eq!(cells[0].y, cells[1].y);
        assert_eq!(cells[0].x, cells[2].x);
        assert!(cells[2].y > cells[0].y);
    }
}
