use crate::aim_readout::{
    RING_HALF_CELLS, Readout, ReadoutPlaces, ReadoutView, Sight, readout_places, ring_centre,
    ring_sky, sight_of,
};
use crate::battle_view::{outlined, place_near};
use crate::layout::Rect as ViewRect;
use sf_game::{Facing, Game};

pub const NOTE_SECONDS: f32 = 2.0;
pub const RULER_BARS: usize = 11;
const RULER_LENGTH: i32 = 3;
const NOTE_MARGIN: i32 = 4;
const NOTE_REACH: i32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FineMarks {
    pub sight: Sight,
    pub ruler: bool,
    pub note: Option<FineNote>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FineNote {
    Slower,
    Hold,
}

#[derive(Default)]
pub struct FineAim {
    held: bool,
    noted: Option<f32>,
    hinted: Option<f32>,
}

impl FineAim {
    pub fn observe(&mut self, held: bool, aimed: bool, clock: f32) {
        self.held = held && aimed;
        if self.held && self.noted.is_none() {
            self.noted = Some(clock);
        }
    }

    pub fn hint(&mut self, clock: f32) {
        self.hinted = Some(clock);
    }

    fn note(&self, clock: f32) -> Option<FineNote> {
        let fresh = |at: Option<f32>| at.filter(|at| clock - at < NOTE_SECONDS);
        let noted = fresh(self.noted).filter(|_| self.held);
        match (noted, fresh(self.hinted)) {
            (Some(noted), Some(hinted)) if noted >= hinted => Some(FineNote::Slower),
            (_, Some(_)) => Some(FineNote::Hold),
            (Some(_), None) => Some(FineNote::Slower),
            (None, None) => None,
        }
    }

    pub fn marks(&self, game: &Game, local_turn: bool, clock: f32) -> Option<FineMarks> {
        let note = self.note(clock);
        if !local_turn || !(self.held || note.is_some()) {
            return None;
        }
        Some(FineMarks {
            sight: sight_of(game)?,
            ruler: self.held,
            note,
        })
    }
}

pub fn ruler(
    sight: &Sight,
    centre: (f32, f32),
    reach: f32,
    cell: f32,
    scale: i32,
) -> [[(f32, f32); 2]; RULER_BARS] {
    let angle = (sight.degrees as f32).to_radians();
    let side = match sight.facing {
        Facing::Right => 1.0,
        Facing::Left => -1.0,
    };
    let out = (side * angle.cos(), -angle.sin());
    let along = (-out.1, out.0);
    let base = (centre.0 + out.0 * reach, centre.1 + out.1 * reach);
    let middle = RULER_BARS / 2;
    std::array::from_fn(|index| {
        let step = (index as i32 - middle as i32) as f32 * cell;
        let start = (base.0 + along.0 * step, base.1 + along.1 * step);
        let long = 1 + i32::from(index == middle);
        let length = (long * RULER_LENGTH * scale) as f32;
        [start, (start.0 + out.0 * length, start.1 + out.1 * length)]
    })
}

pub fn fine_ruler(sight: &Sight, view: &ReadoutView) -> [[(f32, f32); 2]; RULER_BARS] {
    let centre = ring_centre(sight, view);
    let reach = RING_HALF_CELLS * view.zoom;
    ruler(sight, centre, reach, view.zoom, view.scale)
}

pub fn ruler_bounds(bars: &[[(f32, f32); 2]]) -> ViewRect {
    let ends = bars.iter().flatten();
    let (left, top, right, bottom) = ends.fold(
        (f32::MAX, f32::MAX, f32::MIN, f32::MIN),
        |(left, top, right, bottom), &(x, y)| {
            (left.min(x), top.min(y), right.max(x), bottom.max(y))
        },
    );
    ViewRect {
        x: left.floor() as i32,
        y: top.floor() as i32,
        w: (right.ceil() - left.floor()) as i32,
        h: (bottom.ceil() - top.floor()) as i32,
    }
}

#[derive(Clone, Copy)]
pub struct NoteSize {
    pub size: (i32, i32),
    pub scale: i32,
}

pub struct FinePlaces {
    pub bars: Option<[[(f32, f32); 2]; RULER_BARS]>,
    pub numbers: ReadoutPlaces,
    pub note: Option<ViewRect>,
}

pub fn fine_places(
    readout: &Readout,
    sizes: ((i32, i32), (i32, i32)),
    (marks, note): (Option<FineMarks>, Option<NoteSize>),
    (covers, pad, bodies): (&[ViewRect], &[ViewRect], &[ViewRect]),
    view: &ReadoutView,
    placed: &mut Vec<ViewRect>,
) -> FinePlaces {
    placed.extend_from_slice(covers);
    let bars = marks
        .filter(|marks| marks.ruler)
        .map(|marks| fine_ruler(&marks.sight, view));
    if let Some(bars) = &bars {
        placed.push(ruler_bounds(bars));
    }
    let labels = placed.len();
    let numbers = readout_places(readout, sizes, view, placed.clone());
    for rect in &mut placed[..labels] {
        *rect = outlined(*rect, NOTE_MARGIN);
    }
    for at in [numbers.power, numbers.angle].into_iter().flatten() {
        placed.push(outlined(at, view.scale + NOTE_MARGIN));
    }
    placed.extend_from_slice(pad);
    let note = marks
        .filter(|marks| marks.note.is_some())
        .zip(note)
        .map(|(marks, note)| {
            let (w, h) = note.size;
            let (x, y) = ring_centre(&marks.sight, view);
            let lift = ((RING_HALF_CELLS * view.zoom) as i32) + 2 * h;
            let wanted = ViewRect {
                x: x as i32 - w / 2,
                y: y as i32 - lift,
                w,
                h,
            };
            let solid: Vec<ViewRect> = std::iter::once(ring_sky(&marks.sight, view))
                .chain(bodies.iter().copied())
                .collect();
            let near = place_near(
                &mut placed.clone(),
                &solid,
                wanted,
                note.scale,
                &view.screen,
            );
            let free = !placed
                .iter()
                .chain(&solid)
                .any(|taken| taken.intersects(&near));
            if free && (near.y - wanted.y).abs() <= NOTE_REACH * h {
                return near;
            }
            let panel_bottom = covers
                .first()
                .map_or(view.screen.y, |panel| panel.y + panel.h);
            let under = ViewRect {
                x: view.screen.x + (view.screen.w - w) / 2,
                y: panel_bottom + NOTE_MARGIN + note.scale,
                w,
                h,
            };
            place_near(placed, &solid, under, note.scale, &view.screen)
        });
    FinePlaces {
        bars,
        numbers,
        note,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_game::game_in_action;
    use sf_game::UNIT_HEIGHT;

    fn noted(fine: &FineAim, game: &Game, clock: f32) -> bool {
        fine.marks(game, true, clock)
            .is_some_and(|marks| marks.note == Some(FineNote::Slower))
    }

    #[test]
    fn fine_aim_says_what_it_does_once() {
        let game = game_in_action();
        let mut fine = FineAim::default();
        fine.observe(true, false, 1.0);
        assert!(!noted(&fine, &game, 1.0));
        fine.observe(true, true, 10.0);
        assert!(noted(&fine, &game, 10.0));
        assert!(noted(&fine, &game, 11.9));
        assert!(!noted(&fine, &game, 10.0 + NOTE_SECONDS));
        fine.observe(true, true, 20.0);
        assert!(!noted(&fine, &game, 20.0));
    }

    #[test]
    fn the_note_leaves_with_fine_aim() {
        let game = game_in_action();
        let mut fine = FineAim::default();
        fine.observe(true, true, 1.0);
        assert!(noted(&fine, &game, 1.0));
        fine.observe(false, true, 1.2);
        assert_eq!(fine.marks(&game, true, 1.2), None);
    }

    #[test]
    fn a_short_tap_asks_to_hold_for_a_moment() {
        let game = game_in_action();
        let mut fine = FineAim::default();
        fine.hint(5.0);
        let marks = fine.marks(&game, true, 6.0).expect("marks");
        assert_eq!((marks.note, marks.ruler), (Some(FineNote::Hold), false));
        assert_eq!(fine.marks(&game, true, 5.0 + NOTE_SECONDS), None);
        fine.observe(true, true, 5.5);
        assert!(noted(&fine, &game, 5.6));
        fine.hint(6.0);
        assert!(!noted(&fine, &game, 6.1));
    }

    #[test]
    fn fine_aim_keeps_the_angle_in_sight() {
        let game = game_in_action();
        let mut fine = FineAim::default();
        assert_eq!(fine.marks(&game, true, 0.0), None);
        fine.observe(true, true, 0.0);
        let marks = fine.marks(&game, true, 100.0).expect("marks");
        let unit = game.active_unit().expect("unit");
        assert!(marks.ruler);
        assert_eq!(
            marks.sight.degrees,
            game.units()[usize::from(unit)].aim_degrees
        );
        assert_eq!(fine.marks(&game, false, 100.0), None);
        fine.observe(false, true, 100.0);
        assert_eq!(fine.marks(&game, true, 100.0), None);
    }

    #[test]
    fn the_fine_ruler_stays_short_with_a_cell_between_its_bars() {
        let sight = Sight {
            from: sf_core::IVec2 { x: 0, y: 0 },
            degrees: 0,
            facing: sf_game::Facing::Right,
        };
        let length = |[a, b]: [(f32, f32); 2]| (b.0 - a.0).hypot(b.1 - a.1);
        for zoom in 2..=12 {
            let cell = zoom as f32;
            let bars = ruler(&sight, (100.0, 100.0), 20.0, cell, 2);
            assert_eq!(bars.len(), 11);
            for (index, bar) in bars.into_iter().enumerate() {
                let wanted = if index == 5 { 12.0 } else { 6.0 };
                assert_eq!(length(bar), wanted, "{index}");
                let height = 100.0 + (index as f32 - 5.0) * cell;
                assert_eq!(bar[0], (120.0, height), "{zoom} {index}");
            }
            let tall = ruler_bounds(&bars).h;
            assert!(tall <= 2 * UNIT_HEIGHT * zoom, "{zoom} {tall}");
        }
    }

    #[test]
    fn the_angle_and_the_note_stay_readable_in_a_mission() {
        let screen = ViewRect {
            x: 0,
            y: 0,
            w: 844,
            h: 390,
        };
        let covers = [
            ViewRect {
                x: 210,
                y: 3,
                w: 424,
                h: 96,
            },
            ViewRect {
                x: 320,
                y: 352,
                w: 204,
                h: 32,
            },
        ];
        for zoom in [3, 4, 6] {
            for at in [(300, 150), (420, 130), (420, 200), (500, 300)] {
                for degrees in (-90..=90).step_by(5) {
                    for facing in [Facing::Left, Facing::Right] {
                        check_fine(&screen, &covers, (zoom, at), (degrees, facing));
                    }
                }
            }
        }
    }

    #[test]
    fn the_note_keeps_off_the_shown_pad_without_moving_the_angle() {
        let screen = ViewRect {
            x: 0,
            y: 0,
            w: 844,
            h: 390,
        };
        let sight = Sight {
            from: sf_core::IVec2 { x: 0, y: 0 },
            degrees: 30,
            facing: Facing::Right,
        };
        let to_screen = |cell: (i32, i32)| (420 + cell.0 * 4, 200 + cell.1 * 4);
        let view = ReadoutView {
            screen,
            zoom: 4.0,
            scale: 2,
            body: ViewRect {
                x: 408,
                y: 184,
                w: 24,
                h: UNIT_HEIGHT * 4,
            },
            to_screen: &to_screen,
        };
        let readout = Readout {
            sight: Some(sight),
            charge: None,
        };
        let marks = FineMarks {
            sight,
            ruler: true,
            note: Some(FineNote::Slower),
        };
        let note = NoteSize {
            size: (170, 11),
            scale: 1,
        };
        let place = |pad: &[ViewRect]| {
            fine_places(
                &readout,
                ((36, 22), (0, 0)),
                (Some(marks), Some(note)),
                (&[], pad, &[]),
                &view,
                &mut Vec::new(),
            )
        };
        let free = place(&[]);
        let taken = [free.note.expect("note")];
        let moved = place(&taken);
        assert!(!moved.note.expect("note").intersects(&taken[0]));
        assert_eq!(moved.numbers.angle, free.numbers.angle);
    }

    fn crowded_note(covers: &[ViewRect], bodies: &[ViewRect]) -> ViewRect {
        let screen = ViewRect {
            x: 0,
            y: 0,
            w: 844,
            h: 390,
        };
        let sight = Sight {
            from: sf_core::IVec2 { x: 0, y: 0 },
            degrees: 0,
            facing: Facing::Right,
        };
        let to_screen = |cell: (i32, i32)| (100 + cell.0 * 4, 200 + cell.1 * 4);
        let view = ReadoutView {
            screen,
            zoom: 4.0,
            scale: 2,
            body: ViewRect {
                x: 88,
                y: 184,
                w: 24,
                h: UNIT_HEIGHT * 4,
            },
            to_screen: &to_screen,
        };
        let readout = Readout {
            sight: Some(sight),
            charge: None,
        };
        let marks = FineMarks {
            sight,
            ruler: true,
            note: Some(FineNote::Slower),
        };
        let note = NoteSize {
            size: (286, 22),
            scale: 2,
        };
        fine_places(
            &readout,
            ((36, 22), (0, 0)),
            (Some(marks), Some(note)),
            (covers, &[], bodies),
            &view,
            &mut Vec::new(),
        )
        .note
        .expect("note")
    }

    #[test]
    fn the_note_keeps_off_units_and_engines() {
        let free = crowded_note(&[], &[]);
        let moved = crowded_note(&[], &[free]);
        assert!(!moved.intersects(&free), "{free:?} {moved:?}");
    }

    #[test]
    fn the_note_goes_under_the_panel_when_nothing_is_free_near_the_sight() {
        let panel = ViewRect {
            x: 4,
            y: 6,
            w: 836,
            h: 72,
        };
        let crowd = ViewRect {
            x: 0,
            y: 90,
            w: 260,
            h: 300,
        };
        let note = crowded_note(&[panel], &[crowd]);
        assert_eq!(note.x, (844 - 286) / 2);
        assert!(note.y > panel.y + panel.h, "{note:?}");
        assert!(note.y < 100, "{note:?}");
        assert!(!note.intersects(&crowd));
    }

    fn check_fine(
        screen: &ViewRect,
        covers: &[ViewRect],
        (zoom, at): (i32, (i32, i32)),
        (degrees, facing): (i32, Facing),
    ) {
        let to_screen = |cell: (i32, i32)| (at.0 + cell.0 * zoom, at.1 + cell.1 * zoom);
        let body = ViewRect {
            x: at.0 - 3 * zoom,
            y: at.1 - 4 * zoom,
            w: 6 * zoom,
            h: UNIT_HEIGHT * zoom,
        };
        let sight = Sight {
            from: sf_core::IVec2 { x: 0, y: 0 },
            degrees,
            facing,
        };
        let view = ReadoutView {
            screen: *screen,
            zoom: zoom as f32,
            scale: 2,
            body,
            to_screen: &to_screen,
        };
        let readout = Readout {
            sight: Some(sight),
            charge: None,
        };
        let marks = FineMarks {
            sight,
            ruler: true,
            note: Some(FineNote::Slower),
        };
        let note = NoteSize {
            size: (170, 11),
            scale: 1,
        };
        let places = fine_places(
            &readout,
            ((36, 22), (0, 0)),
            (Some(marks), Some(note)),
            (covers, &[], &[]),
            &view,
            &mut Vec::new(),
        );
        let case = (zoom, at, degrees, facing);
        let bars = ruler_bounds(&places.bars.expect("ruler"));
        let angle = outlined(places.numbers.angle.expect("angle"), 2);
        let note = outlined(places.note.expect("note"), 1);
        for rect in [angle, note] {
            let inside = rect.x >= 0
                && rect.y >= 0
                && rect.x + rect.w <= screen.w
                && rect.y + rect.h <= screen.h;
            assert!(inside, "{case:?} {rect:?}");
            for cover in covers {
                assert!(!rect.intersects(cover), "{case:?} {rect:?} {cover:?}");
            }
        }
        assert!(!angle.intersects(&bars), "{case:?} {angle:?} {bars:?}");
        let room = outlined(note, 4);
        assert!(!room.intersects(&angle), "{case:?} {note:?} {angle:?}");
        assert!(!room.intersects(&bars), "{case:?} {note:?} {bars:?}");
    }
}
