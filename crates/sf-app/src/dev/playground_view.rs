use crate::camera::Camera;
use crate::dev::playground::{
    CRATES, MOODS, Overlays, Playground, SEASON_CHOICES, THEMES, Tab, Tool,
};
use crate::dev::sprite_view::{bounds, split_row, stepper};
use crate::layout::Rect;
use crate::ui::UiResources;
use crate::widget_style::Emphasis;
use raylib::prelude::*;
use sf_assets::Icon;
use sf_core::IRect;
use sf_game::Game;

const SPEED_LABELS: [&str; 5] = ["x0,25", "x0,5", "x1", "x2", "x4"];
const PANEL_WIDTH: i32 = 190;
const DIRTY_COLOR: Color = Color::new(255, 80, 80, 255);
const CHUNK_COLOR: Color = Color::new(80, 160, 255, 255);
const HITBOX_COLOR: Color = Color::new(80, 255, 120, 255);
const CRATE_COLOR: Color = Color::new(255, 220, 80, 255);

pub struct PlaygroundLayout {
    pub tab: Tab,
    pub panel: Rect,
    pub tabs: Vec<Rect>,
    pub cells: Vec<Rect>,
}

impl PlaygroundLayout {
    pub fn rects(&self) -> Vec<Rect> {
        let mut rects = vec![self.panel];
        rects.extend(&self.tabs);
        rects.extend(&self.cells);
        rects
    }
}

pub fn cell_count(tab: Tab) -> (usize, i32) {
    match tab {
        Tab::World => (9, 1),
        Tab::View => (6, 1),
        Tab::Moods => (MOODS.len(), 2),
    }
}

pub(crate) fn side_panel(
    screen: (i32, i32),
    scale: i32,
    text: i32,
    top: i32,
    tabs: usize,
    (count, columns): (usize, i32),
) -> (Rect, Vec<Rect>, Vec<Rect>) {
    let pad = 2 * scale;
    let lines = (count as i32 + columns - 1) / columns;
    let wanted = text + 8 * scale;
    let available = screen.1 - top - 2 * pad;
    let slots = lines + 1;
    let row = wanted.min((available - (slots + 1) * pad) / slots).max(1);
    let width = (PANEL_WIDTH * scale).min(screen.0 / 2);
    let height = (slots * row + (slots + 1) * pad).min(available);
    let panel = Rect {
        x: screen.0 - width - pad,
        y: top + pad,
        w: width,
        h: height,
    };
    let inner = Rect {
        x: panel.x + pad,
        y: panel.y + pad,
        w: panel.w - 2 * pad,
        h: row,
    };
    let tabs = split_row(inner, tabs as i32, pad);
    let cells = (0..count as i32)
        .map(|index| {
            let line = index / columns;
            let row_area = Rect {
                x: inner.x,
                y: inner.y + (line + 1) * (row + pad),
                w: inner.w,
                h: row,
            };
            split_row(row_area, columns, pad)[(index % columns) as usize]
        })
        .collect();
    (panel, tabs, cells)
}

pub fn playground_layout(
    screen: (i32, i32),
    scale: i32,
    text: i32,
    tab: Tab,
    top: i32,
) -> PlaygroundLayout {
    let (panel, tabs, cells) =
        side_panel(screen, scale, text, top, Tab::ALL.len(), cell_count(tab));
    PlaygroundLayout {
        tab,
        panel,
        tabs,
        cells,
    }
}

pub(crate) fn clipped(ui: &UiResources, text: &str, width: i32, scale: i32) -> String {
    let mut shown = text.to_string();
    while ui.text_width(&shown, scale) > width && shown.pop().is_some() {}
    shown
}

pub(crate) fn emphasis(active: bool) -> Emphasis {
    if active {
        Emphasis::Selected
    } else {
        Emphasis::Normal
    }
}

pub(crate) fn draw_stepper(
    d: &mut impl RaylibDraw,
    ui: &UiResources,
    area: &Rect,
    label: &str,
    scale: i32,
) -> i32 {
    let [less, middle, more] = stepper(*area, 2 * scale);
    let mut step = 0;
    if ui.press(
        d,
        bounds(&less),
        ("", Some(Icon::Minus)),
        Emphasis::Normal,
        true,
    ) {
        step = -1;
    }
    if ui.press(
        d,
        bounds(&more),
        ("", Some(Icon::Plus)),
        Emphasis::Normal,
        true,
    ) {
        step = 1;
    }
    let shown = clipped(ui, label, middle.w, scale);
    ui.draw_centered(d, &shown, &middle, scale, crate::theme::theme().text);
    step
}

pub fn draw_panel(
    d: &mut impl RaylibDraw,
    ui: &UiResources,
    play: &mut Playground,
    layout: &PlaygroundLayout,
    scale: i32,
) {
    ui.draw_card(d, &layout.panel);
    for (tab, rect) in Tab::ALL.into_iter().zip(&layout.tabs) {
        let shown = clipped(ui, tab.label(), rect.w - 4 * scale, scale);
        if ui.press(
            d,
            bounds(rect),
            (&shown, None),
            emphasis(play.tab == tab),
            true,
        ) {
            play.tab = tab;
        }
    }
    match layout.tab {
        Tab::World => draw_world_tab(d, ui, play, &layout.cells, scale),
        Tab::View => draw_view_tab(d, ui, play, &layout.cells, scale),
        Tab::Moods => draw_moods_tab(d, ui, play, &layout.cells, scale),
    }
}

fn draw_world_tab(
    d: &mut impl RaylibDraw,
    ui: &UiResources,
    play: &mut Playground,
    cells: &[Rect],
    scale: i32,
) {
    for (tool, rect) in Tool::ALL.into_iter().zip(cells) {
        let shown = clipped(ui, tool.label(), rect.w - 4 * scale, scale);
        let active = play.tool == Some(tool);
        if ui.press(d, bounds(rect), (&shown, None), emphasis(active), true) {
            play.select(tool);
        }
    }
    let radius = format!("Rayon : {}", play.radius);
    let step = draw_stepper(d, ui, &cells[7], &radius, scale);
    if step != 0 {
        play.adjust_radius(step);
    }
    let kind = format!("Caisse : {}", CRATES[play.crate_index].1);
    let step = draw_stepper(d, ui, &cells[8], &kind, scale);
    if step != 0 {
        play.cycle_crate(step);
    }
}

fn draw_view_tab(
    d: &mut impl RaylibDraw,
    ui: &UiResources,
    play: &mut Playground,
    cells: &[Rect],
    scale: i32,
) {
    let season = SEASON_CHOICES[play.season_index].map_or("Aucune", |season| season.name_fr());
    let step = draw_stepper(d, ui, &cells[0], &format!("Saison : {season}"), scale);
    if step != 0 {
        play.cycle_season(step);
    }
    let theme = play.theme_index.map_or("Actuel", |index| THEMES[index].1);
    let step = draw_stepper(d, ui, &cells[1], &format!("Thème : {theme}"), scale);
    if step != 0 {
        play.cycle_theme(step);
    }
    let speed = format!("Vitesse : {}", SPEED_LABELS[play.speed_index]);
    let step = draw_stepper(d, ui, &cells[2], &speed, scale);
    if step != 0 {
        play.cycle_speed(step);
    }
    let toggles = [
        ("Rectangles sales", play.overlays.dirty_rects),
        ("Chunks actifs", play.overlays.active_chunks),
        ("Hitbox des unités", play.overlays.hitboxes),
    ];
    for (index, (label, active)) in toggles.into_iter().enumerate() {
        let rect = &cells[3 + index];
        let shown = clipped(ui, label, rect.w - 4 * scale, scale);
        if ui.press(d, bounds(rect), (&shown, None), emphasis(active), true) {
            match index {
                0 => play.overlays.dirty_rects = !active,
                1 => play.overlays.active_chunks = !active,
                _ => play.overlays.hitboxes = !active,
            }
        }
    }
}

fn draw_moods_tab(
    d: &mut impl RaylibDraw,
    ui: &UiResources,
    play: &mut Playground,
    cells: &[Rect],
    scale: i32,
) {
    for ((mood, label), rect) in MOODS.into_iter().zip(cells) {
        let shown = clipped(ui, label, rect.w - 4 * scale, scale);
        if ui.press(d, bounds(rect), (&shown, None), Emphasis::Normal, true) {
            play.request_mood(mood);
        }
    }
}

pub struct OverlayFrame<'a> {
    pub game: &'a Game,
    pub camera: &'a Camera,
    pub viewport: (i32, i32),
    pub origin: (i32, i32),
    pub dirty: &'a [IRect],
}

fn outline(d: &mut impl RaylibDraw, frame: &OverlayFrame, area: &IRect, tint: Color) {
    let first = frame
        .camera
        .cell_to_screen((area.min_x, area.min_y), frame.viewport);
    let last = frame
        .camera
        .cell_to_screen((area.max_x + 1, area.max_y + 1), frame.viewport);
    d.draw_rectangle_lines(
        first.0 + frame.origin.0,
        first.1 + frame.origin.1,
        (last.0 - first.0).max(1),
        (last.1 - first.1).max(1),
        tint,
    );
}

pub fn draw_overlays(d: &mut impl RaylibDraw, overlays: Overlays, frame: &OverlayFrame) {
    if overlays.active_chunks {
        for area in frame.game.world().active_chunk_areas() {
            outline(d, frame, &area, CHUNK_COLOR);
        }
    }
    if overlays.dirty_rects {
        for area in frame.dirty {
            outline(d, frame, area, DIRTY_COLOR);
        }
    }
    if overlays.hitboxes {
        for unit in frame.game.units().iter().filter(|unit| unit.alive) {
            outline(d, frame, &unit.rect(), HITBOX_COLOR);
        }
        for supply in frame.game.crates() {
            outline(d, frame, &supply.rect(), CRATE_COLOR);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREENS: [((i32, i32), i32); 3] = [((640, 360), 1), ((800, 600), 1), ((1280, 720), 2)];
    const FONT_HEIGHT: i32 = 11;
    const TOP_BAR: i32 = 24;

    #[test]
    fn layout_cells_match_the_tab_it_was_built_for() {
        for tab in Tab::ALL {
            let layout = playground_layout((1280, 720), 1, 11, tab, 0);
            assert_eq!(layout.tab, tab);
            assert_eq!(layout.cells.len(), cell_count(tab).0);
        }
        assert!(cell_count(Tab::World).0 >= Tool::ALL.len() + 2);
    }

    #[test]
    fn playground_panel_fits_every_tab_without_overlap() {
        for (screen, scale) in SCREENS {
            for tab in Tab::ALL {
                let layout =
                    playground_layout(screen, scale, FONT_HEIGHT * scale, tab, TOP_BAR * scale);
                let rects = layout.rects();
                assert_eq!(layout.cells.len(), cell_count(tab).0);
                for (index, rect) in rects.iter().enumerate() {
                    assert!(
                        rect.w > 0
                            && rect.h > 0
                            && rect.x >= 0
                            && rect.y >= 0
                            && rect.x + rect.w <= screen.0
                            && rect.y + rect.h <= screen.1,
                        "{screen:?} {tab:?} {index} {rect:?}"
                    );
                    if index > 0 {
                        assert!(
                            rect.x >= layout.panel.x
                                && rect.x + rect.w <= layout.panel.x + layout.panel.w
                                && rect.y + rect.h <= layout.panel.y + layout.panel.h,
                            "{screen:?} {tab:?} {index} {rect:?} outside the panel"
                        );
                    }
                    for other in &rects[(index + 1).max(1)..] {
                        if index > 0 {
                            assert!(
                                !rect.intersects(other),
                                "{screen:?} {tab:?} {rect:?} {other:?}"
                            );
                        }
                    }
                }
            }
        }
    }
}
