use crate::dev::playground_view::{clipped, draw_stepper, emphasis, side_panel};
use crate::dev::room::{LinkMeasures, SimulatedRoom};
use crate::dev::sprite_view::bounds;
use crate::layout::Rect;
use crate::net_backend::AppTransport;
use crate::online::OnlineMatch;
use crate::ui::UiResources;
use crate::widget_style::Emphasis;
use raylib::prelude::*;
use sf_net::LinkProfile;

const CELLS: usize = 9;
const FIRST_MEASURE: usize = 6;
const CUT_CELL: usize = 4;
const APPLY_CELL: usize = 5;
const LATENCY_STEP_MS: f64 = 10.0;
const MAX_LATENCY_MS: f64 = 500.0;
const JITTER_STEP_MS: f64 = 5.0;
const MAX_JITTER_MS: f64 = 200.0;
const MAX_LOSS_PERCENT: f64 = 50.0;
const MIN_BURST: f64 = 1.0;
const MAX_BURST: f64 = 10.0;
const BYTES_PER_KILOBYTE: f64 = 1000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    Latency,
    Jitter,
    Loss,
    Burst,
}

const SETTINGS: [Setting; 4] = [
    Setting::Latency,
    Setting::Jitter,
    Setting::Loss,
    Setting::Burst,
];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoomPanel {
    tab: usize,
    kept: Vec<Option<LinkProfile>>,
}

impl RoomPanel {
    pub fn new(links: usize) -> RoomPanel {
        RoomPanel {
            tab: 0,
            kept: vec![None; links],
        }
    }
}

pub fn stepped(profile: LinkProfile, setting: Setting, step: i32) -> LinkProfile {
    let step = f64::from(step);
    let mut next = profile;
    match setting {
        Setting::Latency => {
            next.latency_ms =
                (profile.latency_ms + step * LATENCY_STEP_MS).clamp(0.0, MAX_LATENCY_MS);
        }
        Setting::Jitter => {
            next.jitter_ms = (profile.jitter_ms + step * JITTER_STEP_MS).clamp(0.0, MAX_JITTER_MS);
        }
        Setting::Loss => {
            let percent = (loss_percent(profile) + step).clamp(0.0, MAX_LOSS_PERCENT);
            next.loss = percent / 100.0;
        }
        Setting::Burst => {
            next.burst = (profile.burst.max(MIN_BURST) + step).clamp(MIN_BURST, MAX_BURST);
        }
    }
    next
}

fn loss_percent(profile: LinkProfile) -> f64 {
    (profile.loss * 100.0).round()
}

fn setting_label(profile: LinkProfile, setting: Setting) -> String {
    match setting {
        Setting::Latency => format!("Latence : {:.0} ms", profile.latency_ms),
        Setting::Jitter => format!("Gigue : {:.0} ms", profile.jitter_ms),
        Setting::Loss => format!("Perte : {:.0} %", loss_percent(profile)),
        Setting::Burst => format!("Rafale : {:.0}", profile.burst.max(MIN_BURST)),
    }
}

fn tab_label(index: usize, local: Option<usize>) -> String {
    if local == Some(index) {
        "Moi".to_string()
    } else {
        format!("Pair {}", index + 1)
    }
}

fn measure_lines(measures: LinkMeasures) -> [String; 3] {
    let round_trip = measures
        .round_trip_ms
        .map_or_else(|| "-".to_string(), |ms| format!("{ms} ms"));
    let kilobytes = f64::from(measures.bytes_per_second) / BYTES_PER_KILOBYTE;
    let rate = format!("{kilobytes:.1}").replace('.', ",");
    [
        format!("Aller-retour : {round_trip}"),
        format!(
            "Retard : {}, tampon : {}",
            measures.behind, measures.buffered
        ),
        format!("Débit : {} p/s, {rate} ko/s", measures.packets_per_second),
    ]
}

impl SimulatedRoom {
    pub fn select(&mut self, tab: usize) {
        if tab < self.links() {
            self.panel.tab = tab;
        }
    }

    pub fn is_cut(&self) -> bool {
        self.panel
            .kept
            .get(self.panel.tab)
            .is_some_and(Option::is_some)
    }

    pub fn shown_link(&self) -> LinkProfile {
        let tab = self.panel.tab;
        self.panel
            .kept
            .get(tab)
            .copied()
            .flatten()
            .unwrap_or_else(|| self.link(tab))
    }

    pub fn nudge(&mut self, setting: Setting, step: i32) {
        let tab = self.panel.tab;
        let next = stepped(self.shown_link(), setting, step);
        match self.panel.kept.get_mut(tab) {
            Some(Some(kept)) => *kept = next,
            _ => self.set_link(tab, next),
        }
    }

    pub fn toggle_cut(&mut self) {
        let tab = self.panel.tab;
        let link = self.link(tab);
        let Some(kept) = self.panel.kept.get_mut(tab) else {
            return;
        };
        let next = match kept.take() {
            Some(saved) => saved,
            None => {
                *kept = Some(link);
                link.cut()
            }
        };
        self.set_link(tab, next);
    }

    pub fn apply_to_all(&mut self) {
        let tab = self.panel.tab;
        let link = self.link(tab);
        let kept = self.panel.kept.get(tab).copied().flatten();
        self.panel.kept.fill(kept);
        for index in 0..self.links() {
            self.set_link(index, link);
        }
    }
}

pub struct RoomLayout {
    pub panel: Rect,
    pub tabs: Vec<Rect>,
    pub cells: Vec<Rect>,
}

pub fn room_layout(
    screen: (i32, i32),
    scale: i32,
    text: i32,
    links: usize,
    top: i32,
) -> RoomLayout {
    let (panel, tabs, cells) = side_panel(screen, scale, text, top, links, (CELLS, 1));
    RoomLayout { panel, tabs, cells }
}

pub fn draw_room_panel(
    d: &mut impl RaylibDraw,
    ui: &UiResources,
    room: &mut SimulatedRoom,
    local: &OnlineMatch<AppTransport>,
    layout: &RoomLayout,
    scale: i32,
) {
    ui.draw_card(d, &layout.panel);
    for (index, rect) in layout.tabs.iter().enumerate() {
        let label = tab_label(index, room.local_link());
        let shown = clipped(ui, &label, rect.w - 4 * scale, scale);
        let selected = emphasis(room.panel.tab == index);
        if ui.press(d, bounds(rect), (&shown, None), selected, true) {
            room.select(index);
        }
    }
    for (setting, rect) in SETTINGS.into_iter().zip(&layout.cells) {
        let label = setting_label(room.shown_link(), setting);
        let step = draw_stepper(d, ui, rect, &label, scale);
        if step != 0 {
            room.nudge(setting, step);
        }
    }
    let cut = if room.is_cut() { "Rétablir" } else { "Couper" };
    let rect = &layout.cells[CUT_CELL];
    if ui.press(d, bounds(rect), (cut, None), emphasis(room.is_cut()), true) {
        room.toggle_cut();
    }
    let rect = &layout.cells[APPLY_CELL];
    let shown = clipped(ui, "Appliquer à tous", rect.w - 4 * scale, scale);
    if ui.press(d, bounds(rect), (&shown, None), Emphasis::Normal, true) {
        room.apply_to_all();
    }
    let lines = measure_lines(room.measures(room.panel.tab, local));
    for (line, rect) in lines.iter().zip(&layout.cells[FIRST_MEASURE..]) {
        let shown = clipped(ui, line, rect.w, scale);
        ui.draw_centered(d, &shown, rect, scale, crate::theme::theme().text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dev::room::{LocalRole, RoomPlan};
    use sf_game::MapSize;

    const SCREENS: [((i32, i32), i32); 3] = [((640, 360), 1), ((800, 600), 1), ((1280, 720), 2)];
    const FONT_HEIGHT: i32 = 11;
    const TOP_BAR: i32 = 24;

    fn room() -> SimulatedRoom {
        let plan = RoomPlan {
            role: LocalRole::Guest,
            players: 4,
            size: MapSize::Small,
            seed: 7,
            link: LinkProfile::named("bon").unwrap(),
        };
        SimulatedRoom::open(&plan, 0).unwrap().0
    }

    #[test]
    fn the_room_panel_fits_every_screen_without_overlap() {
        for (screen, scale) in SCREENS {
            for links in [1, 3] {
                let layout =
                    room_layout(screen, scale, FONT_HEIGHT * scale, links, TOP_BAR * scale);
                assert_eq!(layout.tabs.len(), links);
                assert_eq!(layout.cells.len(), CELLS);
                let inner: Vec<&Rect> = layout.tabs.iter().chain(&layout.cells).collect();
                let panel = layout.panel;
                assert!(panel.x >= 0 && panel.y >= TOP_BAR * scale);
                assert!(panel.x + panel.w <= screen.0 && panel.y + panel.h <= screen.1);
                for (index, rect) in inner.iter().enumerate() {
                    assert!(rect.w > 0 && rect.h > 0, "{screen:?} {links} {rect:?}");
                    assert!(
                        rect.x >= panel.x
                            && rect.y >= panel.y
                            && rect.x + rect.w <= panel.x + panel.w
                            && rect.y + rect.h <= panel.y + panel.h,
                        "{screen:?} {links} {rect:?} outside the panel"
                    );
                    for other in &inner[index + 1..] {
                        assert!(!rect.intersects(other), "{screen:?} {rect:?} {other:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn settings_move_by_steps_and_stay_in_range() {
        let start = LinkProfile::named("moyen").unwrap();
        let cases = [
            (Setting::Latency, 10.0, 500.0),
            (Setting::Jitter, 5.0, 200.0),
            (Setting::Loss, 1.0, 50.0),
            (Setting::Burst, 1.0, 10.0),
        ];
        let read = |profile: LinkProfile, setting| match setting {
            Setting::Latency => profile.latency_ms,
            Setting::Jitter => profile.jitter_ms,
            Setting::Loss => (profile.loss * 100.0).round(),
            Setting::Burst => profile.burst,
        };
        for (setting, step, highest) in cases {
            let lowest = if setting == Setting::Burst { 1.0 } else { 0.0 };
            let before = read(start, setting).max(lowest);
            assert_eq!(read(stepped(start, setting, 1), setting), before + step);
            let mut profile = start;
            for _ in 0..200 {
                profile = stepped(profile, setting, 1);
            }
            assert_eq!(read(profile, setting), highest, "{setting:?}");
            for _ in 0..200 {
                profile = stepped(profile, setting, -1);
            }
            assert_eq!(read(profile, setting), lowest, "{setting:?}");
        }
        let labels = [
            (Setting::Latency, "Latence : 50 ms"),
            (Setting::Jitter, "Gigue : 10 ms"),
            (Setting::Loss, "Perte : 2 %"),
            (Setting::Burst, "Rafale : 1"),
        ];
        for (setting, label) in labels {
            assert_eq!(setting_label(start, setting), label);
        }
        assert_eq!(tab_label(0, Some(0)), "Moi");
        assert_eq!(tab_label(1, Some(0)), "Pair 2");
        assert_eq!(tab_label(0, None), "Pair 1");
    }

    #[test]
    fn a_cut_link_gets_its_setting_back() {
        let mut room = room();
        room.select(1);
        let before = room.link(1);
        room.toggle_cut();
        assert!(room.is_cut());
        assert_eq!(room.link(1), before.cut());
        assert_eq!(room.shown_link(), before);
        room.nudge(Setting::Latency, 1);
        assert_eq!(room.link(1), before.cut());
        assert_eq!(room.link(0), before);
        room.toggle_cut();
        assert!(!room.is_cut());
        assert_eq!(room.link(1), stepped(before, Setting::Latency, 1));
    }

    #[test]
    fn applying_to_all_copies_the_shown_link() {
        let mut room = room();
        room.select(2);
        room.nudge(Setting::Jitter, 1);
        let shown = room.shown_link();
        room.apply_to_all();
        for index in 0..room.links() {
            assert_eq!(room.link(index), shown);
        }
        room.toggle_cut();
        room.apply_to_all();
        for index in 0..room.links() {
            assert_eq!(room.link(index), shown.cut());
            room.select(index);
            assert!(room.is_cut());
        }
        room.toggle_cut();
        room.apply_to_all();
        for index in 0..room.links() {
            assert_eq!(room.link(index), shown);
            room.select(index);
            assert!(!room.is_cut());
        }
    }

    #[test]
    fn measures_are_written_in_french() {
        let measures = LinkMeasures {
            round_trip_ms: Some(112),
            behind: 3,
            buffered: 1,
            packets_per_second: 122,
            bytes_per_second: 9_400,
        };
        assert_eq!(
            measure_lines(measures),
            [
                "Aller-retour : 112 ms",
                "Retard : 3, tampon : 1",
                "Débit : 122 p/s, 9,4 ko/s",
            ]
        );
        assert_eq!(
            measure_lines(LinkMeasures::default())[0],
            "Aller-retour : -"
        );
    }
}
