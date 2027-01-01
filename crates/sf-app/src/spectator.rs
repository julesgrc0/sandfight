use crate::fast_forward::RATES;
use crate::hud::player_name;
use crate::layout::{DRAG_THRESHOLD, PAD, Rect};
use crate::touch_settings::PadOpacity;
use crate::touch_view::BarPresses;
use sf_game::{Game, Phase};
use sf_lang::tr;

const TARGET: i32 = 22;
const LABEL_TARGETS: i32 = 4;

pub fn watching(
    local_human_turn: bool,
    has_active_player: bool,
    local_has_units: bool,
    previous: bool,
) -> bool {
    if !local_has_units {
        return true;
    }
    if has_active_player {
        return !local_human_turn;
    }
    previous
}

pub fn local_has_units(game: &Game, players: &[u8]) -> bool {
    game.units()
        .iter()
        .any(|unit| unit.alive && players.contains(&unit.player))
}

pub fn local_can_act(game: &Game, players: &[u8]) -> bool {
    game.phase() == Phase::TimeChoice || local_has_units(game, players)
}

pub fn living_players(game: &Game) -> Vec<u8> {
    let mut players: Vec<u8> = game
        .units()
        .iter()
        .filter(|unit| unit.alive)
        .map(|unit| unit.player)
        .collect();
    players.sort_unstable();
    players.dedup();
    players
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CameraMode {
    Auto,
    Player(u8),
    Free,
}

#[derive(Clone, Debug)]
pub struct Spectator {
    mode: CameraMode,
    watching: bool,
}

impl Default for Spectator {
    fn default() -> Spectator {
        Spectator::new()
    }
}

impl Spectator {
    pub fn new() -> Spectator {
        Spectator {
            mode: CameraMode::Auto,
            watching: false,
        }
    }

    pub fn mode(&self) -> CameraMode {
        self.mode
    }

    pub fn is_watching(&self) -> bool {
        self.watching
    }

    pub fn auto(&mut self) {
        self.mode = CameraMode::Auto;
    }

    pub fn free(&mut self) {
        self.mode = CameraMode::Free;
    }

    pub fn update_watching(&mut self, watching: bool) {
        if self.watching && !watching {
            self.mode = CameraMode::Auto;
        }
        self.watching = watching;
    }

    pub fn drop_dead(&mut self, living_players: &[u8]) {
        if let CameraMode::Player(player) = self.mode
            && !living_players.contains(&player)
        {
            self.mode = CameraMode::Auto;
        }
    }

    pub fn cycle(&mut self, living_players: &[u8], active: Option<u8>, step: i32) {
        self.drop_dead(living_players);
        if living_players.is_empty() {
            self.mode = CameraMode::Auto;
            return;
        }
        let start = match self.mode {
            CameraMode::Player(player) => Some(player),
            CameraMode::Auto | CameraMode::Free => active,
        };
        let position = start
            .and_then(|player| living_players.iter().position(|&living| living == player))
            .unwrap_or(0);
        let count = living_players.len() as i32;
        let next = (position as i32 + step).rem_euclid(count) as usize;
        self.mode = CameraMode::Player(living_players[next]);
    }

    pub fn focus(&self, game: &Game) -> Option<(f32, f32)> {
        let CameraMode::Player(player) = self.mode else {
            return None;
        };
        let units = game.units();
        let active = game
            .active_unit()
            .and_then(|id| units.get(usize::from(id)))
            .filter(|unit| unit.alive && unit.player == player);
        let unit = active.or_else(|| {
            units
                .iter()
                .find(|unit| unit.alive && unit.player == player)
        })?;
        let center = unit.center();
        Some((center.x as f32, center.y as f32))
    }
}

pub fn camera_label(mode: CameraMode) -> String {
    match mode {
        CameraMode::Auto => tr("Caméra auto").to_string(),
        CameraMode::Player(player) => player_name(player),
        CameraMode::Free => tr("Caméra libre").to_string(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarHit {
    Previous,
    Next,
    Auto,
    Speed(u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarLayout {
    pub previous: Rect,
    pub label: Rect,
    pub next: Rect,
    pub eye: Rect,
    pub speeds: Option<[Rect; RATES.len()]>,
    pub cycles: bool,
    pub recenters: bool,
}

#[derive(Clone, Copy)]
pub struct BarView {
    pub layout: BarLayout,
    pub mode: CameraMode,
    pub speed: u32,
    pub presses: BarPresses,
    pub opacity: PadOpacity,
}

pub fn bar_layout(screen: (i32, i32), scale: i32) -> BarLayout {
    let side = TARGET * scale;
    let gap = PAD * scale;
    let label_w = side * LABEL_TARGETS;
    let total = side * 3 + label_w + gap * 3;
    let x = (screen.0 - total) / 2;
    let y = screen.1 - side - gap;
    let previous = Rect {
        x,
        y,
        w: side,
        h: side,
    };
    let label = Rect {
        x: previous.x + side + gap,
        y,
        w: label_w,
        h: side,
    };
    let next = Rect {
        x: label.x + label_w + gap,
        y,
        w: side,
        h: side,
    };
    let eye = Rect {
        x: next.x + side + gap,
        y,
        w: side,
        h: side,
    };
    BarLayout {
        previous,
        label,
        next,
        eye,
        speeds: None,
        cycles: true,
        recenters: true,
    }
}

pub fn speed_bar_layout(screen: (i32, i32), scale: i32) -> BarLayout {
    let mut bar = bar_layout(screen, scale);
    let side = bar.eye.w;
    let gap = PAD * scale;
    let count = RATES.len() as i32;
    let speeds_w = side * count + gap * (count - 1);
    let bar_w = bar.eye.x + bar.eye.w - bar.previous.x;
    let row_w = bar_w + gap + speeds_w;
    let (x, y) = if row_w + gap * 2 <= screen.0 {
        let shift = bar.previous.x - (screen.0 - row_w) / 2;
        for rect in [
            &mut bar.previous,
            &mut bar.label,
            &mut bar.next,
            &mut bar.eye,
        ] {
            rect.x -= shift;
        }
        (bar.eye.x + side + gap, bar.eye.y)
    } else {
        ((screen.0 - speeds_w) / 2, bar.eye.y - side - gap)
    };
    bar.speeds = Some(std::array::from_fn(|index| Rect {
        x: x + index as i32 * (side + gap),
        y,
        w: side,
        h: side,
    }));
    bar
}

impl BarLayout {
    pub fn shifted(self, dx: i32, dy: i32) -> BarLayout {
        let moved = |rect: Rect| rect.shifted(dx, dy);
        BarLayout {
            previous: moved(self.previous),
            label: moved(self.label),
            next: moved(self.next),
            eye: moved(self.eye),
            speeds: self.speeds.map(|speeds| speeds.map(moved)),
            ..self
        }
    }

    fn speed_at(&self, point: (f32, f32)) -> Option<u32> {
        self.speeds?
            .iter()
            .zip(RATES)
            .find(|(rect, _)| rect.contains(point))
            .map(|(_, rate)| rate)
    }

    pub fn offering(self, living_players: usize, mode: CameraMode) -> BarLayout {
        BarLayout {
            cycles: living_players >= 2,
            recenters: mode != CameraMode::Auto,
            ..self
        }
        .centered()
    }

    fn centered(self) -> BarLayout {
        if self.speeds.is_some() {
            return self;
        }
        let left = if self.cycles {
            self.previous
        } else {
            self.label
        };
        let right = if self.recenters {
            self.eye
        } else if self.cycles {
            self.next
        } else {
            self.label
        };
        let full = self.previous.x + self.eye.x + self.eye.w;
        self.shifted((full - left.x - right.x - right.w) / 2, 0)
    }

    pub fn hit(&self, point: (f32, f32)) -> Option<BarHit> {
        if self.cycles && self.previous.contains(point) {
            Some(BarHit::Previous)
        } else if self.cycles && self.next.contains(point) {
            Some(BarHit::Next)
        } else if self.recenters && self.eye.contains(point) {
            Some(BarHit::Auto)
        } else {
            self.speed_at(point).map(BarHit::Speed)
        }
    }

    pub fn contains(&self, point: (f32, f32)) -> bool {
        [self.previous, self.label, self.next, self.eye]
            .iter()
            .any(|rect| rect.contains(point))
            || self.speed_at(point).is_some()
    }
}

#[derive(Default)]
pub struct DragTracker {
    origin: Option<(f32, f32)>,
    last: (f32, f32),
    dragging: bool,
    blocked: bool,
}

impl DragTracker {
    pub fn update(
        &mut self,
        pressed: bool,
        down: bool,
        mouse: (f32, f32),
        over_bar: bool,
    ) -> Option<(f32, f32)> {
        if !down {
            self.origin = None;
            self.dragging = false;
            return None;
        }
        if pressed || self.origin.is_none() {
            self.origin = Some(mouse);
            self.last = mouse;
            self.dragging = false;
            self.blocked = over_bar;
            return None;
        }
        if self.blocked {
            return None;
        }
        let origin = self.origin?;
        if !self.dragging {
            let distance = (mouse.0 - origin.0).hypot(mouse.1 - origin.1);
            if distance < DRAG_THRESHOLD {
                return None;
            }
            self.dragging = true;
        }
        let delta = (mouse.0 - self.last.0, mouse.1 - self.last.1);
        self.last = mouse;
        (delta != (0.0, 0.0)).then_some(delta)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::ui_scale;
    use crate::test_game::{game_in_action, game_in_time_choice};

    #[test]
    fn a_player_without_units_can_still_choose_a_future() {
        let choice = game_in_time_choice();
        assert!(local_can_act(&choice, &[]));
        assert!(!watching(true, true, local_can_act(&choice, &[]), true));
        assert!(watching(false, true, local_can_act(&choice, &[]), false));
        assert!(!local_can_act(&game_in_action(), &[]));
    }

    #[test]
    fn spectator_bar_is_hidden_during_own_turn() {
        for previous in [false, true] {
            assert!(!watching(true, true, true, previous));
        }
        assert!(watching(false, true, true, false));
    }

    #[test]
    fn watching_is_false_on_a_local_human_turn() {
        assert!(!watching(true, true, true, true));
        assert!(!watching(true, true, true, false));
    }

    #[test]
    fn watching_is_true_on_a_bot_or_remote_turn() {
        assert!(watching(false, true, true, false));
        assert!(watching(false, true, true, true));
    }

    #[test]
    fn watching_keeps_its_state_without_active_player() {
        assert!(watching(false, false, true, true));
        assert!(!watching(false, false, true, false));
    }

    #[test]
    fn a_local_player_without_units_watches() {
        assert!(watching(false, true, false, false));
        assert!(watching(true, true, false, false));
        assert!(watching(false, false, false, false));
    }

    #[test]
    fn units_of_local_players_are_counted_alive_only() {
        let game = game_in_action();
        assert!(local_has_units(&game, &[0]));
        assert!(!local_has_units(&game, &[]));
        assert!(!local_has_units(&game, &[9]));
        let living = living_players(&game);
        assert_eq!(living, vec![0, 1]);
    }

    #[test]
    fn cycling_players_wraps_and_skips_the_dead() {
        let living = [0, 2, 3];
        let mut spectator = Spectator::new();
        spectator.cycle(&living, Some(0), 1);
        assert_eq!(spectator.mode(), CameraMode::Player(2));
        spectator.cycle(&living, Some(0), 1);
        assert_eq!(spectator.mode(), CameraMode::Player(3));
        spectator.cycle(&living, Some(0), 1);
        assert_eq!(spectator.mode(), CameraMode::Player(0));
        spectator.cycle(&living, Some(0), -1);
        assert_eq!(spectator.mode(), CameraMode::Player(3));
        spectator.cycle(&living, Some(0), -1);
        assert_eq!(spectator.mode(), CameraMode::Player(2));
    }

    #[test]
    fn cycling_starts_from_the_active_player_or_the_first_living() {
        let living = [0, 2, 3];
        let mut from_active = Spectator::new();
        from_active.cycle(&living, Some(2), 1);
        assert_eq!(from_active.mode(), CameraMode::Player(3));
        let mut from_free = Spectator::new();
        from_free.free();
        from_free.cycle(&living, Some(3), -1);
        assert_eq!(from_free.mode(), CameraMode::Player(2));
        let mut without_active = Spectator::new();
        without_active.cycle(&living, None, 1);
        assert_eq!(without_active.mode(), CameraMode::Player(2));
        let mut nobody = Spectator::new();
        nobody.cycle(&[], Some(0), 1);
        assert_eq!(nobody.mode(), CameraMode::Auto);
    }

    #[test]
    fn a_followed_player_without_units_returns_to_auto() {
        let mut spectator = Spectator::new();
        spectator.cycle(&[0, 1, 2], Some(0), 1);
        assert_eq!(spectator.mode(), CameraMode::Player(1));
        spectator.drop_dead(&[0, 1, 2]);
        assert_eq!(spectator.mode(), CameraMode::Player(1));
        spectator.drop_dead(&[0, 2]);
        assert_eq!(spectator.mode(), CameraMode::Auto);
    }

    #[test]
    fn auto_is_the_default_and_comes_back_on_fire() {
        let mut spectator = Spectator::new();
        assert_eq!(spectator.mode(), CameraMode::Auto);
        assert!(!spectator.is_watching());
        spectator.free();
        assert_eq!(spectator.mode(), CameraMode::Free);
        spectator.auto();
        assert_eq!(spectator.mode(), CameraMode::Auto);
    }

    #[test]
    fn dragging_switches_to_free_and_stays() {
        let mut spectator = Spectator::new();
        spectator.update_watching(true);
        assert!(spectator.is_watching());
        spectator.free();
        spectator.update_watching(true);
        assert_eq!(spectator.mode(), CameraMode::Free);
        assert_eq!(spectator.focus(&game_in_action()), None);
    }

    #[test]
    fn player_mode_focuses_that_player_unit() {
        let game = game_in_action();
        let active = game.active_player().unwrap();
        let other = 1 - active;
        let mut spectator = Spectator::new();
        spectator.cycle(&[0, 1], Some(active), 1);
        assert_eq!(spectator.mode(), CameraMode::Player(other));
        let first = game
            .units()
            .iter()
            .find(|unit| unit.alive && unit.player == other)
            .unwrap()
            .center();
        assert_eq!(
            spectator.focus(&game),
            Some((first.x as f32, first.y as f32))
        );
        spectator.cycle(&[0, 1], Some(active), 1);
        assert_eq!(spectator.mode(), CameraMode::Player(active));
        let current = game.units()[usize::from(game.active_unit().unwrap())].center();
        assert_eq!(
            spectator.focus(&game),
            Some((current.x as f32, current.y as f32))
        );
    }

    #[test]
    fn auto_mode_has_no_focus_of_its_own() {
        assert_eq!(Spectator::new().focus(&game_in_action()), None);
    }

    #[test]
    fn turn_start_returns_to_auto() {
        let mut spectator = Spectator::new();
        spectator.update_watching(true);
        spectator.free();
        spectator.update_watching(false);
        assert_eq!(spectator.mode(), CameraMode::Auto);
        spectator.update_watching(true);
        spectator.cycle(&[0, 1], Some(0), 1);
        spectator.update_watching(false);
        assert_eq!(spectator.mode(), CameraMode::Auto);
    }

    #[test]
    fn labels_name_the_camera() {
        assert_eq!(camera_label(CameraMode::Auto), "Caméra auto");
        assert_eq!(camera_label(CameraMode::Free), "Caméra libre");
        assert_eq!(camera_label(CameraMode::Player(2)), "Joueur 3");
    }

    #[test]
    fn a_short_press_is_not_a_drag() {
        let mut drag = DragTracker::default();
        assert_eq!(drag.update(true, true, (100.0, 100.0), false), None);
        assert_eq!(drag.update(false, true, (102.0, 101.0), false), None);
        assert_eq!(drag.update(false, false, (102.0, 101.0), false), None);
    }

    #[test]
    fn a_long_press_moves_the_camera_by_the_pointer_delta() {
        let mut drag = DragTracker::default();
        drag.update(true, true, (100.0, 100.0), false);
        let first = drag.update(false, true, (110.0, 100.0), false);
        assert_eq!(first, Some((10.0, 0.0)));
        let next = drag.update(false, true, (114.0, 97.0), false);
        assert_eq!(next, Some((4.0, -3.0)));
        assert_eq!(drag.update(false, false, (114.0, 97.0), false), None);
        assert_eq!(drag.update(false, true, (150.0, 97.0), false), None);
    }

    #[test]
    fn a_press_on_the_bar_never_drags() {
        let mut drag = DragTracker::default();
        drag.update(true, true, (100.0, 100.0), true);
        assert_eq!(drag.update(false, true, (160.0, 100.0), false), None);
    }

    #[test]
    fn spectator_bar_targets_are_large_enough() {
        for screen in [(844, 390), (740, 360), (667, 375), (1280, 720)] {
            let scale = ui_scale(screen, true);
            assert_eq!(scale, 2, "{screen:?}");
            let bar = bar_layout(screen, scale);
            for target in [bar.previous, bar.next, bar.eye] {
                assert!(target.w >= 22 * scale, "{screen:?} {target:?}");
                assert!(target.h >= 22 * scale, "{screen:?} {target:?}");
            }
            assert!(bar.label.h >= 22 * scale, "{screen:?}");
            let rects = [bar.previous, bar.label, bar.next, bar.eye];
            for (index, rect) in rects.iter().enumerate() {
                assert!(rect.x >= 0 && rect.x + rect.w <= screen.0, "{screen:?}");
                assert!(rect.y >= 0 && rect.y + rect.h <= screen.1, "{screen:?}");
                for other in &rects[index + 1..] {
                    assert!(!rect.intersects(other), "{screen:?}");
                }
            }
        }
    }

    #[test]
    fn spectator_bar_hits_its_buttons_only() {
        let bar = bar_layout((844, 390), 2);
        let center = |rect: Rect| ((rect.x + rect.w / 2) as f32, (rect.y + rect.h / 2) as f32);
        assert_eq!(bar.hit(center(bar.previous)), Some(BarHit::Previous));
        assert_eq!(bar.hit(center(bar.next)), Some(BarHit::Next));
        assert_eq!(bar.hit(center(bar.eye)), Some(BarHit::Auto));
        assert_eq!(bar.hit(center(bar.label)), None);
        assert!(bar.contains(center(bar.label)));
        assert!(!bar.contains((10.0, 10.0)));
    }

    fn every_rect(bar: &BarLayout) -> Vec<Rect> {
        let mut rects = vec![bar.previous, bar.label, bar.next, bar.eye];
        rects.extend(bar.speeds.into_iter().flatten());
        rects
    }

    fn assert_fits(bar: &BarLayout, screen: (i32, i32)) {
        let rects = every_rect(bar);
        assert_eq!(rects.len(), 8, "{screen:?}");
        for (index, rect) in rects.iter().enumerate() {
            assert!(
                rect.x >= 0 && rect.x + rect.w <= screen.0,
                "{screen:?} {rect:?}"
            );
            assert!(rect.y >= 0 && rect.y + rect.h <= screen.1, "{screen:?}");
            for other in &rects[index + 1..] {
                assert!(!rect.intersects(other), "{screen:?}");
            }
        }
    }

    #[test]
    fn the_bar_fits_a_phone_with_its_speed_buttons() {
        for screen in [(844, 390), (640, 360)] {
            let scale = ui_scale(screen, true);
            let bar = speed_bar_layout(screen, scale);
            assert_fits(&bar, screen);
            for speed in bar.speeds.unwrap() {
                assert!(speed.w >= 22 * scale && speed.h >= 22 * scale);
                assert!(speed.x > bar.eye.x);
                assert_eq!(speed.y, bar.eye.y);
            }
        }
    }

    #[test]
    fn a_narrow_screen_stacks_the_speed_buttons_above_the_bar() {
        let screen = (390, 844);
        let scale = ui_scale(screen, true);
        let bar = speed_bar_layout(screen, scale);
        assert_fits(&bar, screen);
        for speed in bar.speeds.unwrap() {
            assert!(speed.y + speed.h <= bar.eye.y);
        }
        assert_eq!(bar.eye, bar_layout(screen, scale).eye);
    }

    #[test]
    fn a_bar_button_without_a_use_ignores_clicks_but_keeps_the_field_still() {
        let center = |rect: Rect| ((rect.x + rect.w / 2) as f32, (rect.y + rect.h / 2) as f32);
        let full = speed_bar_layout((844, 390), 2);
        assert!(full.speeds.is_some());
        let cases = [
            (2, CameraMode::Auto, true, false),
            (2, CameraMode::Free, true, true),
            (4, CameraMode::Player(1), true, true),
            (1, CameraMode::Auto, false, false),
            (0, CameraMode::Free, false, true),
        ];
        for (living, mode, cycles, recenters) in cases {
            let bar = full.offering(living, mode);
            let context = format!("{living} {mode:?}");
            assert_eq!(
                bar.hit(center(bar.previous)),
                cycles.then_some(BarHit::Previous),
                "{context}"
            );
            assert_eq!(
                bar.hit(center(bar.next)),
                cycles.then_some(BarHit::Next),
                "{context}"
            );
            assert_eq!(
                bar.hit(center(bar.eye)),
                recenters.then_some(BarHit::Auto),
                "{context}"
            );
            for rect in [bar.previous, bar.label, bar.next, bar.eye] {
                assert!(bar.contains(center(rect)), "{context}");
            }
            assert_eq!((bar.previous, bar.eye), (full.previous, full.eye));
            assert_eq!(bar.speeds, full.speeds);
        }
    }

    #[test]
    fn a_bar_without_speeds_centers_the_buttons_it_shows() {
        let full = bar_layout((568, 320), 1);
        for (living, mode) in [
            (2, CameraMode::Auto),
            (2, CameraMode::Free),
            (1, CameraMode::Auto),
            (1, CameraMode::Free),
        ] {
            let bar = full.offering(living, mode);
            let left = if bar.cycles { bar.previous } else { bar.label };
            let right = if bar.recenters {
                bar.eye
            } else if bar.cycles {
                bar.next
            } else {
                bar.label
            };
            let off = left.x + right.x + right.w - 568;
            assert!(off.abs() <= 1, "{living} {mode:?} {off}");
        }
    }

    #[test]
    fn speed_buttons_answer_to_their_own_rect() {
        let center = |rect: Rect| ((rect.x + rect.w / 2) as f32, (rect.y + rect.h / 2) as f32);
        for screen in [(844, 390), (390, 844)] {
            let bar = speed_bar_layout(screen, 2);
            for (index, rect) in bar.speeds.unwrap().into_iter().enumerate() {
                let rate = index as u32 + 1;
                assert_eq!(bar.hit(center(rect)), Some(BarHit::Speed(rate)));
                assert!(bar.contains(center(rect)));
                assert_eq!(
                    bar_layout(screen, 2)
                        .hit(center(rect))
                        .filter(|hit| matches!(hit, BarHit::Speed(_))),
                    None
                );
            }
            assert_eq!(bar.hit(center(bar.eye)), Some(BarHit::Auto));
        }
        assert!(bar_layout((844, 390), 2).speeds.is_none());
    }
}
