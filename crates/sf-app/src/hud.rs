use crate::layout::{PAD, ROW, Rect, TEXT_ROWS};
use crate::stack_text::StackText;
use crate::touch::{FACE_CONTROLS, PadPart, options_rect, pad_layout};
use sf_assets::Icon;
use sf_game::{
    Aiming, BORE_BITES, Behavior, Game, GameSettings, HELICOPTER_ROUNDS, Phase, Unit, VehicleKind,
    WIND_MAX, WeaponCategory, WeaponKind,
};
use sf_lang::{fill, tr};

const MENU_COLUMNS: usize = 6;
const MENU_LABEL_WIDTH: i32 = 47;
const MENU_ICON_WIDTH: i32 = 16;
const TIGHT_GAP: i32 = 1;
const SHORT_SCREEN_CELL: i32 = 20;
const MENU_SIZES: [MenuSize; 8] = [
    MenuSize {
        cell: 28,
        label: MENU_LABEL_WIDTH,
        icons: false,
        gap: PAD,
    },
    MenuSize {
        cell: 24,
        label: MENU_LABEL_WIDTH,
        icons: false,
        gap: PAD,
    },
    MenuSize {
        cell: 24,
        label: MENU_LABEL_WIDTH,
        icons: false,
        gap: TIGHT_GAP,
    },
    MenuSize {
        cell: SHORT_SCREEN_CELL,
        label: MENU_LABEL_WIDTH,
        icons: false,
        gap: 0,
    },
    MenuSize {
        cell: 24,
        label: MENU_ICON_WIDTH,
        icons: true,
        gap: PAD,
    },
    MenuSize {
        cell: 24,
        label: MENU_ICON_WIDTH,
        icons: true,
        gap: TIGHT_GAP,
    },
    MenuSize {
        cell: 24,
        label: MENU_ICON_WIDTH,
        icons: true,
        gap: 0,
    },
    MenuSize {
        cell: SHORT_SCREEN_CELL,
        label: MENU_ICON_WIDTH,
        icons: true,
        gap: 0,
    },
];
const WEAPON_CARD_BAND_WIDTHS: i32 = 5;
const CARD_LINE_CLEAR: i32 = 2;
pub const CARD_LINES: i32 = 3;
const BARS_PER_ROW: usize = 4;

pub(crate) const NO_PLANE_UNDERGROUND: &str = "Pas d'avion sous terre";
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
    pub weapon_labels: Vec<Rect>,
    pub weapon_label_icons: bool,
}

#[derive(Clone, Copy)]
struct MenuSize {
    cell: i32,
    label: i32,
    icons: bool,
    gap: i32,
}

struct WeaponMenu {
    panel: Rect,
    cells: Vec<Rect>,
    labels: Vec<Rect>,
    icons: bool,
}

fn menu_weapons() -> impl Iterator<Item = WeaponKind> {
    WeaponCategory::ALL
        .into_iter()
        .flat_map(|category| category.weapons().iter().copied())
}

pub fn menu_weapon(slot: usize) -> Option<WeaponKind> {
    menu_weapons().nth(slot)
}

pub fn menu_slot(weapon: WeaponKind) -> usize {
    menu_weapons()
        .position(|listed| listed == weapon)
        .unwrap_or(0)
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
            weapon_labels: self.weapon_labels.into_iter().map(moved).collect(),
            weapon_label_icons: self.weapon_label_icons,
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

pub fn weapon_card_icon(band: &Rect, scale: i32) -> Rect {
    let side = ROW * 2 * scale;
    let pad = PAD * scale;
    Rect {
        x: band.x + pad,
        y: band.y + band.h - side - pad,
        w: side,
        h: side,
    }
}

pub fn weapon_card_line(band: &Rect, scale: i32, line: i32, count: i32) -> i32 {
    let text = weapon_card_text(band, scale);
    let pitch = (TEXT_ROWS + CARD_LINE_CLEAR) * scale;
    let block = count * pitch - CARD_LINE_CLEAR * scale;
    let centered = text.y + (text.h - block) / 2;
    let lowest = band.y + band.h - PAD * scale - block;
    centered.min(lowest) + line * pitch
}

pub fn weapon_card_top(band: &Rect, scale: i32) -> i32 {
    weapon_card_line(band, scale, 0, CARD_LINES)
}

pub fn weapon_card_text(band: &Rect, scale: i32) -> Rect {
    let icon = weapon_card_icon(band, scale);
    let pad = PAD * scale;
    let x = icon.x + icon.w + pad;
    Rect {
        x,
        y: icon.y,
        w: band.x + band.w - pad - x,
        h: icon.h,
    }
}

fn bar_rows(players: usize) -> i32 {
    if players > BARS_PER_ROW { 2 } else { 1 }
}

pub fn team_bars(teams: &Rect, players: usize, scale: i32) -> Vec<Rect> {
    let players = players.max(1);
    let rows = bar_rows(players);
    let columns = if rows == 1 { players } else { BARS_PER_ROW };
    let gap = PAD * scale;
    let width = (teams.w - gap * (columns as i32 - 1)) / columns as i32;
    let height = (teams.h - gap * (rows - 1)) / rows;
    (0..players)
        .map(|player| Rect {
            x: teams.x + (player % columns) as i32 * (width + gap),
            y: teams.y + (player / columns) as i32 * (height + gap),
            w: width,
            h: height,
        })
        .collect()
}

pub fn wind_size(scale: i32) -> (i32, i32) {
    (ROW * scale * 8, ROW * scale)
}

pub fn hud_layout(screen: (i32, i32), scale: i32) -> HudLayout {
    hud_layout_for(screen, scale, BARS_PER_ROW)
}

pub fn hud_layout_for(screen: (i32, i32), scale: i32, players: usize) -> HudLayout {
    let pad = PAD * scale;
    let row = ROW * scale;
    let teams_height = bar_rows(players) * (row + pad) - pad;
    let top_bar = Rect {
        x: 0,
        y: 0,
        w: screen.0,
        h: teams_height + 2 * pad,
    };
    let (wind_width, wind_height) = wind_size(scale);
    let wind = Rect {
        x: screen.0 - pad - wind_width,
        y: pad,
        w: wind_width,
        h: wind_height,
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
        h: teams_height,
    };
    let band = weapon_card_band(scale);
    let weapon_card = Rect {
        x: 0,
        y: screen.1 - band,
        w: band * WEAPON_CARD_BAND_WIDTHS,
        h: band,
    };
    let menu = weapon_menu(screen, scale, top_bar.h);
    HudLayout {
        top_bar,
        wind,
        season,
        timer,
        teams,
        weapon_card,
        weapon_menu: menu.panel,
        weapon_cells: menu.cells,
        weapon_labels: menu.labels,
        weapon_label_icons: menu.icons,
    }
}

fn weapon_menu(screen: (i32, i32), scale: i32, top: i32) -> WeaponMenu {
    let pad = pad_layout(screen, top, weapon_card_band(scale));
    let thumbs: Vec<Rect> = pad
        .parts()
        .into_iter()
        .filter(|(part, _)| match part {
            PadPart::Dpad => true,
            PadPart::Button(control) => FACE_CONTROLS.contains(control),
        })
        .map(|(_, rect)| rect)
        .collect();
    let options = options_rect(screen, top);
    let [.., smallest] = MENU_SIZES;
    MENU_SIZES
        .into_iter()
        .map(|size| sized_menu(screen, scale, top, size))
        .find(|menu| {
            menu.panel.x >= 0
                && menu.panel.x + menu.panel.w <= screen.0
                && menu.panel.y >= options.y + options.h
                && thumbs.iter().all(|thumb| !menu.panel.intersects(thumb))
        })
        .unwrap_or_else(|| {
            between_thumbs(sized_menu(screen, scale, top, smallest), &thumbs, screen)
        })
}

fn between_thumbs(menu: WeaponMenu, thumbs: &[Rect], screen: (i32, i32)) -> WeaponMenu {
    let middle = screen.0 / 2;
    let left = thumbs
        .iter()
        .filter(|thumb| thumb.x + thumb.w <= middle)
        .map(|thumb| thumb.x + thumb.w)
        .max()
        .unwrap_or(0);
    let right = thumbs
        .iter()
        .filter(|thumb| thumb.x >= middle)
        .map(|thumb| thumb.x)
        .min()
        .unwrap_or(screen.0);
    let shift = menu.panel.x.min(right - menu.panel.w).max(left) - menu.panel.x;
    let moved = |rect: Rect| rect.shifted(shift, 0);
    WeaponMenu {
        panel: moved(menu.panel),
        cells: menu.cells.into_iter().map(moved).collect(),
        labels: menu.labels.into_iter().map(moved).collect(),
        ..menu
    }
}

fn sized_menu(screen: (i32, i32), scale: i32, top: i32, size: MenuSize) -> WeaponMenu {
    let pad = size.gap * scale;
    let side = size.cell * scale;
    let column_width = size.label * scale;
    let rows = WeaponCategory::ALL.len() as i32;
    let columns = MENU_COLUMNS as i32;
    let width = column_width + columns * side + (columns + 2) * pad;
    let height = rows * side + (rows + 1) * pad;
    let options = options_rect(screen, top);
    let clear_of_options = options.y + options.h + pad;
    let panel = Rect {
        x: (screen.0 - width) / 2,
        y: ((screen.1 - height) / 2)
            .max(clear_of_options)
            .min((screen.1 - height).max(0)),
        w: width,
        h: height,
    };
    let row_y = |row: i32| panel.y + pad + row * (side + pad);
    let cells = WeaponCategory::ALL
        .into_iter()
        .zip(0..)
        .flat_map(|(category, row)| {
            (0..category.weapons().len() as i32).map(move |column| (row, column))
        })
        .map(|(row, column)| Rect {
            x: panel.x + 2 * pad + column_width + column * (side + pad),
            y: row_y(row),
            w: side,
            h: side,
        })
        .collect();
    let labels = (0..rows)
        .map(|row| Rect {
            x: panel.x + pad,
            y: row_y(row),
            w: column_width,
            h: side,
        })
        .collect();
    WeaponMenu {
        panel,
        cells,
        labels,
        icons: size.icons,
    }
}

const TICKS_PER_SECOND: u32 = 60;
const URGENT_SECONDS: u32 = 5;

pub fn asks_for_target(game: &Game) -> bool {
    game.phase() == Phase::Action
        && game.selected_weapon().spec().aiming == Aiming::TargetAndPower
        && game.target().is_none()
}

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

pub fn locked_label(settings: &GameSettings, weapon: WeaponKind) -> Option<&'static str> {
    (!settings.allows(weapon)).then_some(tr(NO_PLANE_UNDERGROUND))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VehicleReadout {
    pub name: &'static str,
    pub stock: String,
}

pub fn vehicle_readout(kind: VehicleKind, shot_fired: bool, rounds: u8) -> VehicleReadout {
    match kind {
        VehicleKind::Tank => VehicleReadout {
            name: tr("Char"),
            stock: fill(tr("Obus : {0}"), &[&u8::from(!shot_fired)]),
        },
        VehicleKind::Borer => {
            let bites = if shot_fired { rounds } else { BORE_BITES };
            VehicleReadout {
                name: tr("Foreuse"),
                stock: fill(tr("Morsures : {0}"), &[&bites]),
            }
        }
        VehicleKind::Helicopter => {
            let bullets = if shot_fired {
                rounds
            } else {
                HELICOPTER_ROUNDS
            };
            VehicleReadout {
                name: tr("Hélicoptère"),
                stock: fill(tr("Balles : {0}"), &[&bullets]),
            }
        }
        VehicleKind::Submarine => VehicleReadout {
            name: tr("Sous-marin"),
            stock: fill(tr("Missiles : {0}"), &[&rounds]),
        },
    }
}

pub const EMPTY_SHADE: u8 = 150;
pub const LOCKED_SHADE: u8 = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellCover {
    pub shade: Option<u8>,
    pub icon: Option<Icon>,
}

pub fn cell_cover(empty: bool, locked: bool) -> CellCover {
    if locked {
        return CellCover {
            shade: Some(LOCKED_SHADE),
            icon: Some(Icon::Lock),
        };
    }
    CellCover {
        shade: empty.then_some(EMPTY_SHADE),
        icon: None,
    }
}

pub struct AmmoLabel(pub i8);

impl std::fmt::Display for AmmoLabel {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.0 < 0 {
            out.write_str(tr("illimité"))
        } else {
            write!(out, "{}", self.0)
        }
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

pub const HUD_TEXT_CAPACITY: usize = 96;

pub type HudText = StackText<HUD_TEXT_CAPACITY>;

pub fn health_label(player: usize, total: i32) -> HudText {
    StackText::filled(tr("J{0} {1}"), &[&(player + 1), &total])
}

pub fn ammo_label(ammo: i8) -> HudText {
    StackText::filled(tr("Munitions : {0}"), &[&AmmoLabel(ammo)])
}

pub fn clip_label(weapon: WeaponKind, shots_left: u8) -> Option<HudText> {
    (weapon.behavior() == Behavior::Burst)
        .then(|| StackText::filled(tr("Balles : {0}"), &[&shots_left]))
}

pub fn power_label(percent: u32) -> HudText {
    StackText::filled(tr("Puissance : {0} %"), &[&percent])
}

pub fn player_name(player: u8) -> String {
    fill(tr("Joueur {0}"), &[&(u32::from(player) + 1)])
}

pub fn winner_label(winner: Option<u8>) -> String {
    winner.map_or_else(|| tr("Égalité").to_string(), player_name)
}

pub fn round_title(round: u32) -> String {
    fill(tr("Manche {0}"), &[&round])
}

pub fn score_lines(scores: &[u8]) -> Vec<String> {
    scores
        .iter()
        .enumerate()
        .map(|(player, score)| fill(tr("{0} : {1}"), &[&player_name(player as u8), score]))
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn hud_labels_hold_every_translation() {
        use sf_lang::{Lang, set};

        for lang in Lang::ALL.into_iter().filter(|lang| lang.drawable()) {
            set(lang);
            assert_eq!(
                health_label(7, 99_999).as_str(),
                fill(tr("J{0} {1}"), &[&8, &99_999])
            );
            for ammo in [-1, i8::MAX] {
                assert_eq!(
                    ammo_label(ammo).as_str(),
                    fill(tr("Munitions : {0}"), &[&AmmoLabel(ammo)])
                );
            }
            assert_eq!(
                power_label(100).as_str(),
                fill(tr("Puissance : {0} %"), &[&100])
            );
        }
        set(Lang::Fr);
    }
    use super::*;
    use crate::layout::{Insets, ui_scale};
    use crate::safe_layout::within;
    use crate::safe_layout::{NOTCHES, SAFE_SCREENS, SafeScreen};
    use crate::touch::{PadControl, PadPart};
    use sf_core::IVec2;
    use sf_game::{Landform, TerrainMode};

    #[test]
    fn aboard_a_tank_the_card_counts_its_only_shell() {
        let ready = vehicle_readout(VehicleKind::Tank, false, 0);
        assert_eq!((ready.name, ready.stock.as_str()), ("Char", "Obus : 1"));
        let spent = vehicle_readout(VehicleKind::Tank, true, 0);
        assert_eq!(spent.stock, "Obus : 0");
    }

    #[test]
    fn aboard_a_helicopter_the_card_counts_its_bullets() {
        let flying = vehicle_readout(VehicleKind::Helicopter, true, 7);
        assert_eq!(
            (flying.name, flying.stock.as_str()),
            ("Hélicoptère", "Balles : 7")
        );
        let waiting = vehicle_readout(VehicleKind::Helicopter, false, 0);
        assert_eq!(
            waiting.stock,
            format!("Balles : {}", sf_game::HELICOPTER_ROUNDS)
        );
    }

    #[test]
    fn a_forbidden_weapon_stays_readable_under_a_lock() {
        let locked = cell_cover(true, true);
        assert_eq!(locked.icon, Some(Icon::Lock));
        assert!(locked.shade.is_some_and(|shade| shade < EMPTY_SHADE / 2));
        let empty = cell_cover(true, false);
        assert_eq!((empty.shade, empty.icon), (Some(EMPTY_SHADE), None));
        assert_eq!(cell_cover(false, false).shade, None);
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
            for players in [4, 8] {
                fits(screen, ui_scale(screen, coarse), players);
            }
        }
    }

    fn fits(screen: (i32, i32), scale: i32, players: usize) {
        let hud = hud_layout_for(screen, scale, players);
        let window = Rect {
            x: 0,
            y: 0,
            w: screen.0,
            h: screen.1,
        };
        assert!(within(&hud.top_bar, &window));
        for part in [&hud.teams, &hud.timer, &hud.season, &hud.wind] {
            assert!(within(part, &hud.top_bar), "{part:?} {screen:?}");
        }
        assert!(!hud.teams.intersects(&hud.timer));
        assert!(!hud.timer.intersects(&hud.season));
        assert!(!hud.season.intersects(&hud.wind));
        assert!(within(&hud.weapon_menu, &window));
        assert_eq!(hud.weapon_cells.len(), WeaponKind::COUNT);
        for (i, a) in hud.weapon_cells.iter().enumerate() {
            assert!(within(a, &hud.weapon_menu));
            for b in &hud.weapon_cells[i + 1..] {
                assert!(!a.intersects(b), "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn eight_team_bars_stay_on_screen_and_readable() {
        let screen = (568, 320);
        let scale = ui_scale(screen, true);
        let hud = hud_layout_for(screen, scale, 8);
        let bars = team_bars(&hud.teams, 8, scale);
        assert_eq!(bars.len(), 8);
        for (index, bar) in bars.iter().enumerate() {
            assert!(within(bar, &hud.teams), "{bar:?}");
            assert!(within(bar, &hud.top_bar), "{bar:?}");
            assert!(bar.w >= 28 * scale, "{bar:?}");
            assert_eq!(bar.h, ROW * scale);
            for other in &bars[index + 1..] {
                assert!(!bar.intersects(other), "{bar:?} {other:?}");
            }
        }
    }

    #[test]
    fn four_players_keep_the_single_row_and_more_push_the_menus_down() {
        let screen = (844, 390);
        let scale = ui_scale(screen, true);
        let few = hud_layout(screen, scale);
        for players in 2..=4 {
            let hud = hud_layout_for(screen, scale, players);
            assert_eq!((hud.top_bar, hud.teams), (few.top_bar, few.teams));
            assert_eq!(team_bars(&hud.teams, players, scale).len(), players);
        }
        let many = hud_layout_for(screen, scale, 5);
        assert_eq!(many.teams.h, 2 * few.teams.h + PAD * scale);
        assert_eq!(many.top_bar.h, few.top_bar.h + few.teams.h + PAD * scale);
        assert_eq!((many.wind, many.timer), (few.wind, few.timer));
        assert_eq!(
            team_bars(&many.teams, 5, scale)[4].y,
            few.teams.y + few.teams.h + PAD * scale
        );
    }

    #[test]
    fn only_locked_weapons_say_there_is_no_plane_underground() {
        let mut settings = GameSettings {
            terrain: TerrainMode::Generated,
            ..GameSettings::default()
        };
        assert!(
            WeaponKind::ALL
                .into_iter()
                .all(|weapon| locked_label(&settings, weapon).is_none())
        );
        settings.map.landform = Landform::Cavern;
        for weapon in WeaponKind::ALL {
            let plane = matches!(
                weapon,
                WeaponKind::Airstrike | WeaponKind::AtomicBomb | WeaponKind::Napalm
            );
            assert_eq!(
                locked_label(&settings, weapon),
                plane.then_some("Pas d'avion sous terre"),
                "{weapon:?}"
            );
        }
    }

    #[test]
    fn the_card_asks_for_a_target_until_one_is_set() {
        let mut game = crate::test_game::game_in_action();
        let order = |game: &mut Game, command| {
            game.step(&sf_game::TickInput {
                buttons: sf_game::Buttons::empty(),
                commands: vec![command],
            });
        };
        let select = sf_game::Command::SelectWeapon(WeaponKind::HomingMissile);
        order(&mut game, select);
        assert!(asks_for_target(&game));
        order(
            &mut game,
            sf_game::Command::SetTarget(IVec2 { x: 20, y: 20 }),
        );
        assert!(!asks_for_target(&game));
        order(
            &mut game,
            sf_game::Command::SelectWeapon(WeaponKind::Rocket),
        );
        assert!(!asks_for_target(&game));
    }

    #[test]
    fn menu_slots_group_weapons_by_category_and_round_trip() {
        for weapon in WeaponKind::ALL {
            let slot = menu_slot(weapon);
            assert_eq!(menu_weapon(slot), Some(weapon));
        }
        assert!(
            WeaponKind::ALL
                .into_iter()
                .all(|weapon| menu_slot(weapon) < WeaponKind::COUNT)
        );
        assert_eq!(menu_slot(WeaponKind::Rifle), 1);
        assert_eq!(menu_weapon(WeaponKind::COUNT), None);
    }

    #[test]
    fn the_label_column_holds_the_longest_category_name() {
        let font = sf_assets::Font::load();
        let longest = WeaponCategory::ALL
            .into_iter()
            .map(|category| font.measure(tr(category.name_fr())).0 as i32)
            .max();
        assert_eq!(longest, Some(MENU_LABEL_WIDTH));
    }

    fn assert_menu_is_tidy(hud: &HudLayout, scale: i32, context: &str) {
        assert_eq!(hud.weapon_cells.len(), WeaponKind::COUNT, "{context}");
        assert_eq!(
            hud.weapon_labels.len(),
            WeaponCategory::ALL.len(),
            "{context}"
        );
        let parts: Vec<Rect> = hud
            .weapon_cells
            .iter()
            .chain(&hud.weapon_labels)
            .copied()
            .collect();
        for (i, a) in parts.iter().enumerate() {
            assert!(within(a, &hud.weapon_menu), "{context} {a:?}");
            for b in &parts[i + 1..] {
                assert!(!a.intersects(b), "{context} {a:?} {b:?}");
            }
        }
        for cell in &hud.weapon_cells {
            let smallest = SHORT_SCREEN_CELL * scale;
            assert!(cell.w >= smallest && cell.h >= smallest, "{context}");
        }
        for (category, label) in WeaponCategory::ALL.into_iter().zip(&hud.weapon_labels) {
            let first = hud.weapon_cells[menu_slot(category.weapons()[0])];
            assert!(label.x + label.w <= first.x, "{context}");
            assert_eq!((label.y, label.h), (first.y, first.h), "{context}");
        }
    }

    #[test]
    fn the_weapon_menu_fits_every_safe_screen() {
        for screen in SAFE_SCREENS {
            for insets in NOTCHES {
                let scale = ui_scale(screen, true);
                let safe = SafeScreen::new(screen, insets, scale);
                let hud = safe.hud();
                let context = format!("{screen:?} {insets:?}");
                assert!(within(&hud.weapon_menu, &safe.area), "{context}");
                assert_menu_is_tidy(&hud, scale, &context);
            }
        }
        let scale = ui_scale((1280, 720), false);
        let hud = hud_layout((1280, 720), scale);
        assert_menu_is_tidy(&hud, scale, "desktop");
        assert_eq!(hud.weapon_cells[0].w, 28 * scale);
        assert!(!hud.weapon_label_icons);
    }

    #[test]
    fn large_phones_keep_text_labels_clear_of_the_pad() {
        let sides = |left, right, bottom| Insets {
            left,
            top: 0,
            right,
            bottom,
        };
        let cases = NOTCHES
            .into_iter()
            .filter(|insets| insets.left == 59 || insets.right == 59)
            .map(|insets| ((844, 390), insets))
            .chain([((852, 393), sides(59, 59, 21))]);
        let mut checked = 0;
        for (screen, insets) in cases {
            checked += 1;
            let safe = SafeScreen::new(screen, insets, ui_scale(screen, true));
            let hud = safe.hud();
            assert!(!hud.weapon_label_icons, "{screen:?} {insets:?}");
            let covered: Vec<_> = safe
                .pad()
                .parts()
                .into_iter()
                .filter(|(_, rect)| rect.intersects(&hud.weapon_menu))
                .collect();
            let allowed = |part: &PadPart| {
                [PadControl::Chat, PadControl::Fuse]
                    .map(PadPart::Button)
                    .contains(part)
            };
            assert!(
                covered.iter().all(|(part, _)| allowed(part)),
                "{screen:?} {insets:?} {:?} {covered:?}",
                hud.weapon_menu
            );
        }
        assert_eq!(checked, 3);
    }

    #[test]
    fn the_weapon_menu_has_six_rows() {
        let hud = hud_layout((1280, 720), ui_scale((1280, 720), false));
        let rows: std::collections::HashSet<i32> =
            hud.weapon_cells.iter().map(|cell| cell.y).collect();
        assert_eq!(rows.len(), 6);
    }

    #[test]
    fn the_pad_reaches_every_weapon_cell() {
        use crate::nav::{Dir, Zone, move_focus};
        let hud = hud_layout((1280, 720), ui_scale((1280, 720), false));
        let zones: Vec<Zone> = hud.weapon_cells.iter().map(Zone::from).collect();
        for (row, category) in WeaponCategory::ALL.into_iter().enumerate() {
            let weapons = category.weapons();
            for (column, &weapon) in weapons.iter().enumerate() {
                let index = menu_slot(weapon);
                if let Some(&next) = weapons.get(column + 1) {
                    let right = menu_slot(next);
                    assert_eq!(move_focus(&zones, index, Dir::Right), right, "{weapon:?}");
                }
                let under = WeaponCategory::ALL
                    .get(row + 1)
                    .and_then(|below| below.weapons().get(column));
                if let Some(&below) = under {
                    let down = menu_slot(below);
                    assert_eq!(move_focus(&zones, index, Dir::Down), down, "{weapon:?}");
                }
            }
        }
    }

    #[test]
    fn the_tools_row_holds_every_tool() {
        let hud = hud_layout((1280, 720), ui_scale((1280, 720), false));
        let bottom = hud.weapon_cells[menu_slot(WeaponKind::Fist)].y;
        let row = hud.weapon_cells.iter().filter(|cell| cell.y == bottom);
        assert_eq!(row.count(), WeaponCategory::Tools.weapons().len());
    }

    #[test]
    fn six_rows_stay_clear_of_the_controls_on_touch_phones() {
        for screen in [(667, 375), (844, 390)] {
            let scale = ui_scale(screen, true);
            let hud = hud_layout(screen, scale);
            assert_menu_is_tidy(&hud, scale, "touch phone");
            let menu = hud.weapon_menu;
            assert!(menu.x >= 0 && menu.y >= 0, "{screen:?} {menu:?}");
            assert!(menu.x + menu.w <= screen.0, "{screen:?} {menu:?}");
            assert!(menu.y + menu.h <= screen.1, "{screen:?} {menu:?}");
            let options = options_rect(screen, hud.top_bar.h);
            assert!(!menu.intersects(&options), "{screen:?} {menu:?}");
            let pad = pad_layout(screen, hud.top_bar.h, hud.weapon_card.h);
            for (part, rect) in pad.parts() {
                let held = match part {
                    PadPart::Dpad => true,
                    PadPart::Button(control) => FACE_CONTROLS.contains(&control),
                };
                assert!(!held || !menu.intersects(&rect), "{screen:?} {part:?}");
            }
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
    fn only_an_automatic_weapon_counts_its_clip() {
        let left = clip_label(WeaponKind::MachineGun, 27).expect("clip");
        assert_eq!(left.as_str(), "Balles : 27");
        assert!(clip_label(WeaponKind::Rifle, 1).is_none());
        assert!(clip_label(WeaponKind::Rocket, 1).is_none());
    }

    #[test]
    fn unlimited_ammo_reads_illimite() {
        assert_eq!(AmmoLabel(-1).to_string(), "illimité");
        assert_eq!(AmmoLabel(0).to_string(), "0");
        assert_eq!(AmmoLabel(3).to_string(), "3");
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
