use crate::layout::{PAD, ROW, Rect};
use crate::touch::options_rect;
use sf_game::{Unit, WIND_MAX, WeaponKind};

const MENU_COLUMNS: usize = 5;
const WEAPON_CARD_BAND_WIDTHS: i32 = 5;

#[derive(Clone, Debug)]
pub struct HudLayout {
    pub top_bar: Rect,
    pub wind: Rect,
    pub season: Rect,
    pub timer: Rect,
    pub teams: Rect,
    pub weapon_card: Rect,
    pub weapon_menu: Rect,
    pub weapon_cells: Vec<Rect>,
}

impl HudLayout {
    pub fn shifted(self, dx: i32, dy: i32) -> HudLayout {
        let moved = |rect: Rect| rect.shifted(dx, dy);
        HudLayout {
            top_bar: moved(self.top_bar),
            wind: moved(self.wind),
            season: moved(self.season),
            timer: moved(self.timer),
            teams: moved(self.teams),
            weapon_card: moved(self.weapon_card),
            weapon_menu: moved(self.weapon_menu),
            weapon_cells: self.weapon_cells.into_iter().map(moved).collect(),
        }
    }

    pub fn spanning(self, width: i32) -> HudLayout {
        HudLayout {
            top_bar: Rect {
                x: 0,
                y: 0,
                w: width,
                h: self.top_bar.y + self.top_bar.h,
            },
            ..self
        }
    }
}

pub fn weapon_card_band(scale: i32) -> i32 {
    (ROW * 2 + PAD * 2) * scale
}

pub fn hud_layout(screen: (i32, i32), scale: i32) -> HudLayout {
    let pad = PAD * scale;
    let row = ROW * scale;
    let top_bar = Rect {
        x: 0,
        y: 0,
        w: screen.0,
        h: row + 2 * pad,
    };
    let wind = Rect {
        x: screen.0 - pad - row * 8,
        y: pad,
        w: row * 8,
        h: row,
    };
    let season = Rect {
        x: wind.x - pad - row * 6,
        y: pad,
        w: row * 6,
        h: row,
    };
    let timer = Rect {
        x: season.x - pad - row * 4,
        y: pad,
        w: row * 4,
        h: row,
    };
    let teams = Rect {
        x: pad,
        y: pad,
        w: (screen.0 / 2 - pad).min(timer.x - 2 * pad).max(1),
        h: row,
    };
    let side = row * 2;
    let band = weapon_card_band(scale);
    let weapon_card = Rect {
        x: 0,
        y: screen.1 - band,
        w: band * WEAPON_CARD_BAND_WIDTHS,
        h: band,
    };
    let rows = WeaponKind::COUNT.div_ceil(MENU_COLUMNS) as i32;
    let columns = MENU_COLUMNS as i32;
    let menu_w = columns * side + (columns + 1) * pad;
    let menu_h = rows * side + (rows + 1) * pad;
    let clear_of_options =
        options_rect(screen, top_bar.h).y + options_rect(screen, top_bar.h).h + pad;
    let weapon_menu = Rect {
        x: (screen.0 - menu_w) / 2,
        y: ((screen.1 - menu_h) / 2)
            .max(clear_of_options)
            .min((screen.1 - menu_h).max(0)),
        w: menu_w,
        h: menu_h,
    };
    let weapon_cells = (0..WeaponKind::COUNT as i32)
        .map(|i| Rect {
            x: weapon_menu.x + pad + (i % columns) * (side + pad),
            y: weapon_menu.y + pad + (i / columns) * (side + pad),
            w: side,
            h: side,
        })
        .collect();
    HudLayout {
        top_bar,
        wind,
        season,
        timer,
        teams,
        weapon_card,
        weapon_menu,
        weapon_cells,
    }
}

const TICKS_PER_SECOND: u32 = 60;
const URGENT_SECONDS: u32 = 5;

pub fn timer_seconds(ticks_left: u32) -> u32 {
    ticks_left / TICKS_PER_SECOND
}

pub fn timer_is_urgent(ticks_left: u32) -> bool {
    timer_seconds(ticks_left) < URGENT_SECONDS
}

pub fn wind_bar(wind: f32, gauge: &Rect) -> Rect {
    let half = gauge.w / 2;
    let wind = wind.clamp(-WIND_MAX as f32, WIND_MAX as f32);
    let length = (half as f32 * wind.abs() / WIND_MAX as f32).round() as i32;
    let x = if wind >= 0.0 {
        gauge.x + half
    } else {
        gauge.x + half - length
    };
    Rect {
        x,
        y: gauge.y,
        w: length,
        h: gauge.h,
    }
}

pub fn ammo_label(ammo: i8) -> String {
    if ammo < 0 {
        "illimité".to_string()
    } else {
        ammo.to_string()
    }
}

pub fn team_totals(units: &[Unit], players: usize) -> Vec<i32> {
    let mut totals = vec![0; players];
    for unit in units.iter().filter(|unit| unit.alive) {
        if let Some(total) = totals.get_mut(usize::from(unit.player)) {
            *total += unit.hp.max(0);
        }
    }
    totals
}

pub fn bar_width(total: f32, maximum: i32, full: i32) -> i32 {
    if maximum <= 0 {
        return 0;
    }
    (full as f32 * total.clamp(0.0, maximum as f32) / maximum as f32).round() as i32
}

pub fn player_name(player: u8) -> String {
    format!("Joueur {}", u32::from(player) + 1)
}

pub fn winner_label(winner: Option<u8>) -> String {
    winner.map_or_else(|| "Égalité".to_string(), player_name)
}

pub fn round_title(round: u32) -> String {
    format!("Manche {round}")
}

pub fn score_lines(scores: &[u8]) -> Vec<String> {
    scores
        .iter()
        .enumerate()
        .map(|(player, score)| format!("{} : {score}", player_name(player as u8)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::ui_scale;

    fn inside(inner: &Rect, outer: &Rect) -> bool {
        inner.x >= outer.x
            && inner.y >= outer.y
            && inner.x + inner.w <= outer.x + outer.w
            && inner.y + inner.h <= outer.y + outer.h
    }

    #[test]
    fn hud_fits_every_screen() {
        for (screen, coarse) in [
            ((640, 360), false),
            ((1280, 720), false),
            ((2560, 1440), false),
            ((844, 390), true),
            ((740, 360), true),
            ((667, 375), true),
        ] {
            let hud = hud_layout(screen, ui_scale(screen, coarse));
            let window = Rect {
                x: 0,
                y: 0,
                w: screen.0,
                h: screen.1,
            };
            assert!(inside(&hud.top_bar, &window));
            for part in [&hud.teams, &hud.timer, &hud.season, &hud.wind] {
                assert!(inside(part, &hud.top_bar), "{part:?} {screen:?}");
            }
            assert!(!hud.teams.intersects(&hud.timer));
            assert!(!hud.timer.intersects(&hud.season));
            assert!(!hud.season.intersects(&hud.wind));
            assert!(inside(&hud.weapon_menu, &window));
            assert_eq!(hud.weapon_cells.len(), WeaponKind::COUNT);
            for (i, a) in hud.weapon_cells.iter().enumerate() {
                assert!(inside(a, &hud.weapon_menu));
                for b in &hud.weapon_cells[i + 1..] {
                    assert!(!a.intersects(b), "{a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn the_weapon_menu_has_four_rows() {
        let hud = hud_layout((1280, 720), ui_scale((1280, 720), false));
        let rows: std::collections::HashSet<i32> =
            hud.weapon_cells.iter().map(|cell| cell.y).collect();
        assert_eq!(rows.len(), 4);
    }

    #[test]
    fn the_pad_reaches_every_weapon_cell() {
        use crate::nav::{Dir, Zone, move_focus};
        let hud = hud_layout((1280, 720), ui_scale((1280, 720), false));
        let zones: Vec<Zone> = hud.weapon_cells.iter().map(Zone::from).collect();
        for index in 0..WeaponKind::COUNT {
            let (row, column) = (index / MENU_COLUMNS, index % MENU_COLUMNS);
            let right = if column + 1 < MENU_COLUMNS {
                index + 1
            } else {
                index
            };
            let down = if row < 3 { index + MENU_COLUMNS } else { index };
            assert_eq!(move_focus(&zones, index, Dir::Right), right);
            assert_eq!(move_focus(&zones, index, Dir::Down), down);
        }
    }

    #[test]
    fn timer_counts_whole_seconds_and_turns_urgent_under_five() {
        assert_eq!(timer_seconds(2700), 45);
        assert_eq!(timer_seconds(59), 0);
        assert!(!timer_is_urgent(300));
        assert!(timer_is_urgent(299));
        assert!(timer_is_urgent(0));
    }

    #[test]
    fn wind_bar_grows_from_the_middle() {
        let gauge = Rect {
            x: 100,
            y: 4,
            w: 80,
            h: 12,
        };
        let max = WIND_MAX as f32;
        assert_eq!(wind_bar(0.0, &gauge).w, 0);
        let right = wind_bar(max, &gauge);
        assert_eq!((right.x, right.w), (140, 40));
        let left = wind_bar(-max, &gauge);
        assert_eq!((left.x, left.w), (100, 40));
        assert_eq!(wind_bar(max / 2.0, &gauge).w, 20);
        assert_eq!(wind_bar(max * 3.0, &gauge).w, 40);
        assert_eq!(wind_bar(max / 4.0, &gauge).w, 10);
        assert_eq!((right.y, right.h), (4, 12));
    }

    #[test]
    fn unlimited_ammo_reads_illimite() {
        assert_eq!(ammo_label(-1), "illimité");
        assert_eq!(ammo_label(0), "0");
        assert_eq!(ammo_label(3), "3");
    }

    #[test]
    fn team_totals_sum_living_units_only() {
        let mut units = vec![
            Unit::new(0, 0, sf_core::IVec2 { x: 0, y: 0 }, 100),
            Unit::new(1, 0, sf_core::IVec2 { x: 10, y: 0 }, 60),
            Unit::new(2, 1, sf_core::IVec2 { x: 20, y: 0 }, 80),
        ];
        units[1].alive = false;
        assert_eq!(team_totals(&units, 3), vec![100, 80, 0]);
    }

    #[test]
    fn bar_width_is_proportional_and_clamped() {
        assert_eq!(bar_width(50.0, 200, 100), 25);
        assert_eq!(bar_width(300.0, 200, 100), 100);
        assert_eq!(bar_width(-5.0, 200, 100), 0);
        assert_eq!(bar_width(10.0, 0, 100), 0);
        assert_eq!(bar_width(50.4, 200, 100), 25);
    }

    #[test]
    fn end_screen_texts_are_french() {
        assert_eq!(player_name(0), "Joueur 1");
        assert_eq!(winner_label(Some(2)), "Joueur 3");
        assert_eq!(winner_label(None), "Égalité");
        assert_eq!(round_title(2), "Manche 2");
        assert_eq!(score_lines(&[2, 1]), vec!["Joueur 1 : 2", "Joueur 2 : 1"]);
    }
}
