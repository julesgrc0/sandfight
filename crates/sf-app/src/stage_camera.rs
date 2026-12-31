use crate::camera::{MAX_ZOOM, MIN_ZOOM};
use crate::layout::Rect;
use sf_core::IRect;
use sf_game::{UNIT_HEIGHT, UNIT_WIDTH};

const CORE_SIDE: i32 = 18;
const CORE_SKY: i32 = 18;
const CORE_GROUND: i32 = 6;
const PUPIL_MARGIN: i32 = 6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StageView {
    pub level: i32,
    pub center: (f32, f32),
    pub covered: i32,
}

impl StageView {
    pub fn reach(&self, grid: (i32, i32), zoom: f32) -> (i32, i32) {
        (grid.0, grid.1 + (self.covered as f32 / zoom).ceil() as i32)
    }
}

pub(crate) fn core_of(stage: IRect, pupil: (f32, f32)) -> IRect {
    let inner = IRect::new(
        stage.min_x + CORE_SIDE,
        stage.min_y + CORE_SKY,
        stage.max_x - CORE_SIDE,
        stage.max_y - CORE_GROUND,
    );
    let half = (
        UNIT_WIDTH / 2 + PUPIL_MARGIN,
        UNIT_HEIGHT / 2 + PUPIL_MARGIN,
    );
    let (x, y) = (pupil.0.floor() as i32, pupil.1.floor() as i32);
    inner.union(&IRect::new(
        x - half.0,
        y - half.1,
        x + half.0 + 1,
        y + half.1 + 1,
    ))
}

fn fitting_level(core: IRect, room: &Rect) -> i32 {
    (MIN_ZOOM..=MAX_ZOOM)
        .rev()
        .find(|level| core.width() * level <= room.w && core.height() * level <= room.h)
        .unwrap_or(0)
}

fn best_room(core: IRect, clear: &[Rect]) -> Option<(i32, Rect)> {
    let rank = |level: i32, room: &Rect| (level, if level == 0 { room.w * room.h } else { 0 });
    clear
        .iter()
        .map(|room| (fitting_level(core, room), *room))
        .reduce(|best, next| {
            if rank(next.0, &next.1) > rank(best.0, &best.1) {
                next
            } else {
                best
            }
        })
}

#[derive(Clone, Copy)]
enum Rest {
    Middle,
    Bottom,
}

fn aimed(core: (i32, i32), pupil: f32, room: i32, level: i32, rest: Rest) -> f32 {
    let (low, high) = (core.0 as f32, core.1 as f32 + 1.0);
    let half = room as f32 / level as f32 / 2.0;
    if high - low > 2.0 * half {
        return pupil.clamp(low + half, high - half);
    }
    match rest {
        Rest::Middle => (low + high) / 2.0,
        Rest::Bottom => high - half,
    }
}

pub(crate) fn chosen_room(core: IRect, clear: &[Rect], screen: (i32, i32)) -> (i32, Rect) {
    let whole = Rect {
        x: 0,
        y: 0,
        w: screen.0,
        h: screen.1,
    };
    best_room(core, clear).unwrap_or_else(|| (fitting_level(core, &whole), whole))
}

pub fn stage_view(
    stage: IRect,
    pupil: (f32, f32),
    screen: (i32, i32),
    clear: &[Rect],
    lowest: i32,
) -> StageView {
    let core = core_of(stage, pupil);
    let (fitting, _) = chosen_room(core, clear, screen);
    stage_view_at(stage, pupil, screen, clear, fitting.max(lowest))
}

pub fn stage_view_at(
    stage: IRect,
    pupil: (f32, f32),
    screen: (i32, i32),
    clear: &[Rect],
    level: i32,
) -> StageView {
    let core = core_of(stage, pupil);
    let (_, room) = chosen_room(core, clear, screen);
    let level = level.clamp(MIN_ZOOM, MAX_ZOOM);
    let axis = |core, pupil, (start, length): (i32, i32), screen: i32, rest| {
        let middle = start as f32 + length as f32 / 2.0;
        aimed(core, pupil, length, level, rest) - (middle - screen as f32 / 2.0) / level as f32
    };
    StageView {
        level,
        center: (
            axis(
                (core.min_x, core.max_x),
                pupil.0,
                (room.x, room.w),
                screen.0,
                Rest::Middle,
            ),
            axis(
                (core.min_y, core.max_y),
                pupil.1,
                (room.y, room.h),
                screen.1,
                Rest::Bottom,
            ),
        ),
        covered: screen.1 - room.y - room.h,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StageMode {
    #[default]
    Stage,
    Chase,
    Free,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct StageFacts {
    pub step: usize,
    pub own_turn: bool,
    pub by_hand: bool,
    pub recenter: bool,
    pub shot: bool,
    pub shot_outside: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct StageCamera {
    mode: StageMode,
    step: usize,
    own_turn: bool,
}

impl StageCamera {
    pub fn update(&mut self, facts: StageFacts) -> StageMode {
        let new_turn = facts.own_turn && !self.own_turn;
        if facts.recenter || new_turn || facts.step != self.step {
            self.mode = StageMode::Stage;
        }
        self.step = facts.step;
        self.own_turn = facts.own_turn;
        self.mode = match self.mode {
            _ if facts.by_hand => StageMode::Free,
            StageMode::Stage if facts.shot && facts.shot_outside => StageMode::Chase,
            StageMode::Chase if !facts.shot => StageMode::Stage,
            mode => mode,
        };
        self.mode
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{Insets, ui_scale};
    use crate::mission_layout::clear_rects;
    use crate::safe_layout::SafeScreen;

    const PANEL: i32 = 40;

    fn bottom_middle(room: &Rect) -> (f32, f32) {
        (
            room.x as f32 + room.w as f32 / 2.0,
            (room.y + room.h) as f32,
        )
    }

    fn shown_at(view: StageView, screen: (i32, i32), point: (f32, f32)) -> (f32, f32) {
        let level = view.level as f32;
        (
            screen.0 as f32 / 2.0 + (point.0 - view.center.0) * level,
            screen.1 as f32 / 2.0 + (point.1 - view.center.1) * level,
        )
    }

    fn touch_rooms(screen: (i32, i32)) -> Vec<Rect> {
        let scale = ui_scale(screen, true);
        let safe = SafeScreen::new(screen, Insets::default(), scale).under_panel(PANEL * scale);
        clear_rects(
            &safe,
            Some(&safe.pad()),
            PANEL * scale,
            screen.1 - 30 * scale,
        )
    }

    #[test]
    fn a_wide_stage_fills_a_desktop_screen() {
        let stage = IRect::new(100, 40, 300, 150);
        let room = Rect {
            x: 0,
            y: 90,
            w: 1280,
            h: 560,
        };
        let view = stage_view(stage, (150.0, 120.0), (1280, 720), &[room], 2);
        assert_eq!(view.level, 6);
        assert_eq!(view.covered, 70);
        assert_eq!(
            shown_at(view, (1280, 720), (200.5, 145.0)),
            bottom_middle(&room)
        );
    }

    #[test]
    fn a_phone_in_landscape_uses_the_space_between_the_pads() {
        let screen = (844, 390);
        let rooms = touch_rooms(screen);
        assert_eq!(rooms.len(), 2);
        assert!(rooms[0].w < rooms[1].w);
        let stage = IRect::new(100, 40, 256, 150);
        let view = stage_view(stage, (150.0, 120.0), screen, &rooms, 2);
        assert_eq!(view.level, 2);
        assert_eq!(
            shown_at(view, screen, (178.5, 145.0)),
            bottom_middle(&rooms[0])
        );
    }

    #[test]
    fn a_phone_held_upright_uses_the_space_above_the_pads() {
        let screen = (390, 844);
        let rooms = touch_rooms(screen);
        let above = *rooms.last().unwrap();
        let stage = IRect::new(100, 40, 256, 150);
        let view = stage_view(stage, (150.0, 120.0), screen, &rooms, 2);
        assert_eq!(
            shown_at(view, screen, (178.5, 145.0)),
            bottom_middle(&above)
        );
    }

    #[test]
    fn a_core_too_wide_follows_the_pupil_without_leaving_it() {
        let room = Rect {
            x: 0,
            y: 0,
            w: 200,
            h: 600,
        };
        let stage = IRect::new(0, 0, 300, 120);
        let core = core_of(stage, (30.0, 90.0));
        let near_left = stage_view(stage, (30.0, 90.0), (200, 600), &[room], 2);
        assert_eq!(near_left.level, 2);
        assert_eq!(near_left.center.0, core.min_x as f32 + 50.0);
        let inside = stage_view(stage, (150.0, 90.0), (200, 600), &[room], 2);
        assert_eq!(inside.center.0, 150.0);
        let near_right = stage_view(stage, (290.0, 90.0), (200, 600), &[room], 2);
        assert_eq!(
            near_right.center.0,
            core_of(stage, (290.0, 90.0)).max_x as f32 - 49.0
        );
    }

    #[test]
    fn the_reach_adds_the_covered_rows_under_the_world() {
        let view = StageView {
            level: 3,
            center: (0.0, 0.0),
            covered: 100,
        };
        assert_eq!(view.reach((480, 180), 3.0), (480, 214));
        let bare = StageView { covered: 0, ..view };
        assert_eq!(bare.reach((480, 180), 3.0), (480, 180));
    }

    fn facts() -> StageFacts {
        StageFacts {
            own_turn: true,
            ..StageFacts::default()
        }
    }

    #[test]
    fn a_hand_on_the_camera_frees_it_until_recentered() {
        let mut camera = StageCamera::default();
        assert_eq!(camera.update(facts()), StageMode::Stage);
        let hand = StageFacts {
            by_hand: true,
            ..facts()
        };
        assert_eq!(camera.update(hand), StageMode::Free);
        assert_eq!(camera.update(facts()), StageMode::Free);
        let recenter = StageFacts {
            recenter: true,
            ..facts()
        };
        assert_eq!(camera.update(recenter), StageMode::Stage);
    }

    #[test]
    fn a_new_step_or_turn_brings_the_stage_back() {
        let mut camera = StageCamera::default();
        let hand = StageFacts {
            by_hand: true,
            ..facts()
        };
        camera.update(hand);
        let next = StageFacts { step: 1, ..facts() };
        assert_eq!(camera.update(next), StageMode::Stage);
        camera.update(StageFacts { step: 1, ..hand });
        let waiting = StageFacts {
            own_turn: false,
            ..next
        };
        assert_eq!(camera.update(waiting), StageMode::Free);
        assert_eq!(camera.update(next), StageMode::Stage);
    }

    #[test]
    fn a_shot_leaving_the_screen_is_chased_until_it_ends() {
        let mut camera = StageCamera::default();
        let flying = StageFacts {
            shot: true,
            ..facts()
        };
        assert_eq!(camera.update(flying), StageMode::Stage);
        let out = StageFacts {
            shot_outside: true,
            ..flying
        };
        assert_eq!(camera.update(out), StageMode::Chase);
        assert_eq!(camera.update(flying), StageMode::Chase);
        assert_eq!(camera.update(facts()), StageMode::Stage);
    }
}
