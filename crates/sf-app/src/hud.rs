use crate::layout::{PAD, ROW, Rect};
use sf_game::WeaponKind;

const MENU_COLUMNS: usize = 4;

#[derive(Clone, Debug)]
pub struct HudLayout {
    pub top_bar: Rect,
    pub wind: Rect,
    pub timer: Rect,
    pub teams: Rect,
    pub weapon_menu: Rect,
    pub weapon_cells: Vec<Rect>,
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
    let timer = Rect {
        x: wind.x - pad - row * 4,
        y: pad,
        w: row * 4,
        h: row,
    };
    let teams = Rect {
        x: pad,
        y: pad,
        w: screen.0 / 2 - pad,
        h: row,
    };
    let side = row * 2;
    let rows = WeaponKind::COUNT.div_ceil(MENU_COLUMNS) as i32;
    let columns = MENU_COLUMNS as i32;
    let menu_w = columns * side + (columns + 1) * pad;
    let menu_h = rows * side + (rows + 1) * pad;
    let weapon_menu = Rect {
        x: (screen.0 - menu_w) / 2,
        y: (screen.1 - menu_h) / 2,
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
        timer,
        teams,
        weapon_menu,
        weapon_cells,
    }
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
        for screen in [(640, 360), (1280, 720), (2560, 1440)] {
            let hud = hud_layout(screen, ui_scale(screen));
            let window = Rect {
                x: 0,
                y: 0,
                w: screen.0,
                h: screen.1,
            };
            assert!(inside(&hud.top_bar, &window));
            for part in [&hud.teams, &hud.timer, &hud.wind] {
                assert!(inside(part, &hud.top_bar), "{part:?} {screen:?}");
            }
            assert!(!hud.teams.intersects(&hud.timer));
            assert!(!hud.timer.intersects(&hud.wind));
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
}
