use super::target_marks::{Shot, shot, still, target_areas};
use crate::layout::Rect;
use crate::mission_framing::{mission_layout, mission_parts};
use crate::safe_layout::within;
use crate::setup_layout::TEST_SCREENS;
use crate::stage_camera::{chosen_room, core_of};
use crate::target_arrow::bobbed;
use crate::touch::{PadControl, PadPart, PadParts};
use crate::tutorial::subjects;
use sf_assets::Font;
use sf_core::IRect;
use sf_game::tutorial::{Course, Level};

fn every_mission(mut visit: impl FnMut((i32, i32), bool, &Course, &Shot)) {
    let font = Font::load();
    for subject in subjects() {
        for level in Level::ALL {
            let course = Course::new(subject, level);
            for (screen, coarse) in TEST_SCREENS {
                let shot = shot(&font, &course, screen, coarse);
                visit(screen, coarse, &course, &shot);
            }
        }
    }
}

#[test]
fn the_panel_keeps_one_width_per_screen() {
    let mut widths = std::collections::BTreeMap::new();
    every_mission(|screen, coarse, _, shot| {
        let frame = shot.framing.panel.frame;
        let kept = *widths.entry((screen, coarse)).or_insert((frame.x, frame.w));
        assert_eq!(kept, (frame.x, frame.w), "{screen:?}");
        assert!(frame.w <= 424 * shot.scale, "{screen:?} {frame:?}");
        let room = shot.framing.safe.area.w / shot.scale - 6;
        assert_eq!(frame.w, room.min(424) * shot.scale, "{screen:?}");
    });
    assert_eq!(widths.len(), TEST_SCREENS.len());
}

#[test]
fn the_title_is_always_shown() {
    every_mission(|screen, _, course, shot| {
        let panel = &shot.framing.panel;
        let title = panel.title.expect("title");
        let mission = course.mission().title;
        assert!(title.w > 0, "{screen:?} {mission}");
        assert!(within(&title, &panel.frame), "{screen:?} {mission}");
        assert!(
            within(&panel.objective, &panel.frame),
            "{screen:?} {mission}"
        );
    });
}

#[test]
fn the_pause_stays_in_the_panel() {
    let mut places = std::collections::BTreeMap::new();
    every_mission(|screen, coarse, course, shot| {
        let panel = &shot.framing.panel;
        let scale = shot.scale;
        let pause = panel.pause.expect("pause");
        let what = format!("{screen:?} {}", course.mission().title);
        assert!(within(&pause, &panel.frame), "{what}");
        assert!(
            panel.bulb.is_none_or(|bulb| !bulb.intersects(&pause)),
            "{what}"
        );
        assert!(panel.bulb.is_none_or(|bulb| bulb.x < pause.x), "{what}");
        if coarse {
            assert_eq!((pause.y, pause.h), (panel.frame.y, panel.frame.h), "{what}");
            assert!(pause.w >= 44, "{what} {pause:?}");
        }
        if let Some(wind) = shot.framing.wind {
            assert!(!wind.frame.intersects(&pause), "{what}");
            assert_eq!(wind.frame.y, panel.frame.y + panel.frame.h + 3 * scale);
        }
        let kept = *places.entry((screen, coarse)).or_insert((pause.x, pause.w));
        assert_eq!(kept, (pause.x, pause.w), "{what}");
        let mut shown = shot.framing.safe.pad();
        shown.shown = mission_parts(PadParts::ALL, course.mission().swaps_weapons());
        let options = PadPart::Button(PadControl::Options);
        assert!(!shown.shown.contains(options), "{what}");
    });
}

struct Sighted {
    pieces: Vec<(&'static str, u8, Rect)>,
}

fn sighted(font: &Font, course: &Course, shot: &Shot) -> Sighted {
    let targets = target_areas(course);
    let sight = shot.sight(&targets);
    let drawn = shot.drawn(font, course, &sight, still);
    let pupil = course.pupil().id;
    let watched: Vec<(u8, IRect)> = course
        .game()
        .units()
        .iter()
        .filter(|unit| unit.alive && unit.exposed())
        .filter(|unit| unit.id == pupil || targets.contains(&unit.rect()))
        .map(|unit| (unit.id, unit.rect()))
        .collect();
    let mut pieces = Vec::new();
    for &(id, rect) in &watched {
        let center = (rect.min_x + rect.max_x + 1) / 2;
        let from = shot.on_screen((center - 4, rect.max_y + 1 - 10));
        let to = shot.on_screen((center + 4, rect.max_y + 1));
        let body = Rect {
            x: from.0,
            y: from.1,
            w: to.0 - from.0,
            h: to.1 - from.1,
        };
        pieces.push(("body", id, body));
        for (_, number) in drawn.numbers.iter().filter(|(owner, _)| *owner == id) {
            pieces.push(("number", id, *number));
        }
        for (_, arrow) in drawn.arrows.iter().filter(|(owner, _)| *owner == id) {
            pieces.push(("arrow", id, bobbed(&arrow.frame, shot.scale)));
        }
        if id == pupil {
            for marker in &drawn.markers {
                pieces.push(("marker", id, *marker));
            }
        }
    }
    Sighted { pieces }
}

fn obstacles(coarse: bool, course: &Course, shot: &Shot) -> Vec<Rect> {
    let framing = &shot.framing;
    let mut taken = vec![framing.panel.frame];
    taken.extend(framing.wind.map(|wind| wind.frame));
    if coarse {
        let mut pad = framing.safe.pad();
        pad.shown = PadParts::ALL;
        mission_layout(&mut pad, course.mission().swaps_weapons());
        let fused = course.game().selected_weapon().spec().uses_fuse;
        let fuse = PadPart::Button(PadControl::Fuse);
        taken.extend(
            pad.parts()
                .into_iter()
                .filter(|(part, _)| fused || *part != fuse)
                .map(|(_, rect)| rect),
        );
    }
    taken
}

fn core_bounds(course: &Course, shot: &Shot) -> Option<(Rect, Rect)> {
    let pupil = course.pupil().center();
    let core = core_of(course.stage(), (pupil.x as f32, pupil.y as f32));
    let (fitting, room) = chosen_room(core, &shot.framing.clear, shot.screen);
    let from = shot.on_screen((core.min_x, core.min_y));
    let to = shot.on_screen((core.max_x + 1, core.max_y + 1));
    let seen = Rect {
        x: from.0,
        y: from.1,
        w: to.0 - from.0,
        h: to.1 - from.1,
    };
    let slack = shot.framing.view.level;
    let loose = Rect {
        x: room.x - slack,
        y: room.y - slack,
        w: room.w + 2 * slack,
        h: room.h + 2 * slack,
    };
    (fitting >= shot.framing.staged.level).then_some((seen, loose))
}

fn too_wide(
    sighted: &Sighted,
    taken: &[Rect],
    screen: (i32, i32),
    core: Option<(Rect, Rect)>,
) -> bool {
    let pieces: Vec<Rect> = sighted.pieces.iter().map(|(.., rect)| *rect).collect();
    let mut across = vec![0];
    let mut down = vec![0];
    for piece in &pieces {
        across.extend([-piece.x, screen.0 - piece.x - piece.w]);
        down.extend([-piece.y, screen.1 - piece.y - piece.h]);
        for rect in taken {
            across.extend([rect.x - piece.x - piece.w, rect.x + rect.w - piece.x]);
            down.extend([rect.y - piece.y - piece.h, rect.y + rect.h - piece.y]);
        }
    }
    if let Some((seen, room)) = core {
        across.extend([room.x - seen.x, room.x + room.w - seen.x - seen.w]);
        down.extend([room.y - seen.y, room.y + room.h - seen.y - seen.h]);
    }
    let clear = |dx: i32, dy: i32| {
        core.is_none_or(|(seen, room)| within(&seen.shifted(dx, dy), &room))
            && pieces.iter().all(|piece| {
                let piece = piece.shifted(dx, dy);
                piece.x >= 0
                    && piece.y >= 0
                    && piece.x + piece.w <= screen.0
                    && piece.y + piece.h <= screen.1
                    && !taken.iter().any(|rect| piece.intersects(rect))
            })
    };
    !across
        .iter()
        .any(|&dx| down.iter().any(|&dy| clear(dx, dy)))
}

#[test]
fn no_mission_hides_an_arrow() {
    let font = Font::load();
    let mut hidden = Vec::new();
    let mut wide = Vec::new();
    every_mission(|screen, coarse, course, shot| {
        let seen = sighted(&font, course, shot);
        let taken = obstacles(coarse, course, shot);
        let screen_rect = Rect {
            x: 0,
            y: 0,
            w: screen.0,
            h: screen.1,
        };
        let pupil = course.pupil().id;
        let mission = course.mission();
        for &(piece, owner, rect) in &seen.pieces {
            let covered =
                !within(&rect, &screen_rect) || taken.iter().any(|other| other.intersects(&rect));
            if !covered {
                continue;
            }
            let case = (
                screen,
                mission.subject,
                course.level(),
                piece,
                owner != pupil,
            );
            if owner != pupil && too_wide(&seen, &taken, screen, core_bounds(course, shot)) {
                wide.push(case);
            } else {
                hidden.push(case);
            }
        }
    });
    assert!(wide.len() <= 4, "{}: {wide:?}", wide.len());
    assert!(
        hidden.is_empty(),
        "{}: {:?}",
        hidden.len(),
        &hidden[..hidden.len().min(40)]
    );
}
