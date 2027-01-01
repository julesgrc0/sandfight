use super::target_marks::{Shot, shot, still, target_areas};
use crate::bindings::Bindings;
use crate::fit::fit_text;
use crate::gamepad::PadBindings;
use crate::hint_bulb::Hinting;
use crate::hints::{Controls, Device, Hatch, Hint, hints_in_view};
use crate::key_names::KeyNames;
use crate::layout::{Insets, Rect, mission_scale, ui_scale};
use crate::mission_framing::{
    LessonZone, MissionFraming, TextMetrics, lesson_chips, lesson_hints, lesson_zone,
    mission_framing, mission_layout, mission_offers_weapons,
};
use crate::mission_layout::HintChip;
use crate::safe_layout::{SafeScreen, within};
use crate::setup_layout::TEST_SCREENS;
use crate::touch::{PadControl, PadPart, PadParts, pad_layout};
use crate::touch_view::beacon_parts;
use crate::tutorial::subjects;
use crate::widget_style::card_shadow;
use sf_assets::Font;
use sf_game::tutorial::{Course, Level, Subject, Tip};
use sf_game::{Buttons, Phase, TickInput, WeaponKind};
use sf_lang::{Lang, set};

struct Told {
    screen: (i32, i32),
    safe: SafeScreen,
    zone: LessonZone,
    chips: Vec<HintChip>,
}

fn every_step(device: Device, mut visit: impl FnMut(&Course, Told)) {
    let font = Font::load();
    let (keys, names, pad) = (
        Bindings::default(),
        KeyNames::default(),
        PadBindings::default(),
    );
    let controls = Controls {
        device,
        keys: &keys,
        names: &names,
        pad: &pad,
    };
    for subject in subjects() {
        for level in Level::ALL {
            let course = Course::new(subject, level);
            for (screen, coarse) in TEST_SCREENS {
                if coarse != (device == Device::Touch) {
                    continue;
                }
                let scale = mission_scale(screen, coarse);
                let measure = |line: &str| {
                    line.chars().map(|ch| font.advance(ch) as i32).sum::<i32>() * scale
                };
                let text = TextMetrics {
                    scale,
                    line: font.height() as i32 * scale,
                    measure: &measure,
                };
                let touch = coarse.then_some(PadParts::ALL);
                let base = SafeScreen::new(screen, Insets::default(), scale)
                    .with_world_scale(ui_scale(screen, coarse));
                let framing: MissionFraming = mission_framing(
                    base,
                    &course,
                    touch,
                    &controls,
                    &text,
                    Hinting::default(),
                    None,
                );
                let swaps = course.mission().swaps_weapons();
                let layout = touch.map(|parts| {
                    let mut layout = framing.safe.pad();
                    layout.shown = parts;
                    mission_layout(&mut layout, swaps);
                    layout
                });
                let weapon = course.game().selected_weapon();
                for step in course.mission().steps {
                    let every: Vec<Hint> = step
                        .tips
                        .iter()
                        .map(|tip| controls.hint(*tip, weapon))
                        .collect();
                    let hints = every.clone();
                    let zone = lesson_zone(
                        std::slice::from_ref(&hints),
                        &framing.safe,
                        layout.as_ref(),
                        &text,
                    );
                    let chips = lesson_chips(&hints, &zone, coarse, &text).1;
                    visit(
                        &course,
                        Told {
                            screen,
                            safe: framing.safe,
                            zone,
                            chips,
                        },
                    );
                }
            }
        }
    }
}

fn rows(chips: &[HintChip]) -> usize {
    let mut tops: Vec<i32> = chips.iter().map(|chip| chip.frame.y).collect();
    tops.dedup();
    tops.len()
}

fn spoken_cases(controls: &Controls, subject: Subject, tips: &[Tip]) -> Vec<Vec<Hint>> {
    let mut spoken = vec![Vec::new()];
    if tips
        .iter()
        .any(|tip| matches!(tip, Tip::Board | Tip::Leave))
    {
        spoken.push(vec![controls.hatch_sentence(Hatch::Board)]);
        spoken.push(vec![controls.hatch_sentence(Hatch::Leave)]);
    }
    if subject == Subject::Weapon(WeaponKind::Sheep) {
        spoken.push(vec![controls.hatch_sentence(Hatch::Detonate)]);
    }
    spoken
}

const SPREAD_TARGETS: [(Subject, Level, (i32, i32)); 3] = [
    (Subject::Weapon(WeaponKind::Napalm), Level::Hard, (667, 375)),
    (Subject::Weapon(WeaponKind::Napalm), Level::Hard, (740, 360)),
    (
        Subject::Weapon(WeaponKind::BlessedGrenade),
        Level::Hard,
        (740, 360),
    ),
];

#[test]
fn the_touch_lesson_tells_every_step_in_two_rows_clear_of_everything() {
    let font = Font::load();
    let (keys, names, pad) = (
        Bindings::default(),
        KeyNames::default(),
        PadBindings::default(),
    );
    let controls = Controls {
        device: Device::Touch,
        keys: &keys,
        names: &names,
        pad: &pad,
    };
    let mut faults = Vec::new();
    for lang in Lang::ALL.into_iter().filter(|lang| lang.drawable()) {
        set(lang);
        for subject in subjects() {
            for level in Level::ALL {
                let course = Course::new(subject, level);
                for (screen, coarse) in TEST_SCREENS {
                    if !coarse {
                        continue;
                    }
                    let shot = shot(&font, &course, screen, coarse);
                    let scale = shot.scale;
                    let measure = |line: &str| {
                        line.chars().map(|ch| font.advance(ch) as i32).sum::<i32>() * scale
                    };
                    let text = TextMetrics {
                        scale,
                        line: font.height() as i32 * scale,
                        measure: &measure,
                    };
                    let safe = shot.framing.safe;
                    let mut layout = safe.pad();
                    layout.shown = PadParts::ALL;
                    mission_layout(&mut layout, mission_offers_weapons(course.mission()));
                    layout.sights_only = !course.mission().swaps_weapons();
                    let weapon = course.game().selected_weapon();
                    let fuse = PadPart::Button(PadControl::Fuse);
                    let mut taken: Vec<Rect> = layout
                        .parts()
                        .into_iter()
                        .filter(|(part, _)| weapon.spec().uses_fuse || *part != fuse)
                        .map(|(_, rect)| rect)
                        .collect();
                    taken.push(shot.framing.panel.frame);
                    let actors = sighted_actors(&font, &course, &shot);
                    for (number, step) in course.mission().steps.iter().enumerate() {
                        let every: Vec<Hint> = step
                            .tips
                            .iter()
                            .map(|tip| controls.hint(*tip, weapon))
                            .collect();
                        let cases = spoken_cases(&controls, subject, step.tips);
                        let told: Vec<Vec<Hint>> = cases
                            .iter()
                            .map(|spoken| lesson_hints(step.tips, every.clone(), spoken.clone()))
                            .collect();
                        let zone = if number == 0 {
                            shot.framing.zone
                        } else {
                            lesson_zone(&told, &safe, Some(&layout), &text)
                        };
                        for (spoken, hints) in cases.iter().zip(&told) {
                            let what = format!(
                                "{} {screen:?} {subject:?} {level:?} {number} {spoken:?}",
                                lang.code()
                            );
                            if spoken.is_empty() {
                                assert_eq!(hints, &every, "{what}");
                            } else {
                                assert_eq!(hints[0], spoken[0], "{what}");
                                for tip in [Tip::Board, Tip::Leave] {
                                    let label = controls.hint(tip, weapon).label;
                                    assert!(hints.iter().all(|hint| hint.label != label), "{what}");
                                }
                            }
                            let (said, chips) = lesson_chips(hints, &zone, true, &text);
                            assert_eq!(said.is_some(), !spoken.is_empty(), "{what}");
                            assert_eq!(chips.len(), hints.len(), "{what}");
                            if rows(&chips) > 2 {
                                faults.push(format!("{what}: {} rows", rows(&chips)));
                            }
                            if said.is_some_and(|said| said.lines > 2) {
                                faults.push(format!("{what}: long sentence"));
                            }
                            for (place, (hint, chip)) in hints.iter().zip(&chips).enumerate() {
                                let cut = screen.0 > screen.1
                                    && !hint.label.contains("{}")
                                    && fit_text(hint.label, chip.label.w, 2, measure).truncated;
                                if cut {
                                    faults.push(format!("{what}: cut {}", hint.label));
                                }
                                if !within(&chip.frame, &safe.area) {
                                    faults.push(format!("{what}: out {:?}", chip.frame));
                                }
                                if chips[place + 1..]
                                    .iter()
                                    .any(|other| other.frame.intersects(&chip.frame))
                                {
                                    faults.push(format!("{what}: chips collide"));
                                }
                                if taken.iter().any(|rect| rect.intersects(&chip.frame)) {
                                    faults.push(format!("{what}: covers the controls"));
                                }
                                let crowded = SPREAD_TARGETS.contains(&(subject, level, screen));
                                let seen = if crowded { &actors[..1] } else { &actors[..] };
                                if number == 0
                                    && seen.iter().any(|actor| actor.intersects(&chip.frame))
                                {
                                    faults.push(format!("{what}: covers an actor"));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    set(Lang::Fr);
    assert!(
        faults.is_empty(),
        "{}: {:#?}",
        faults.len(),
        &faults[..faults.len().min(20)]
    );
}

fn sighted_actors(font: &Font, course: &Course, shot: &Shot) -> Vec<Rect> {
    let targets = target_areas(course);
    let drawn = shot.drawn(font, course, &shot.sight(&targets), still);
    let pupil = course.pupil().id;
    let watched: Vec<u8> = course
        .game()
        .units()
        .iter()
        .filter(|unit| unit.alive && unit.exposed())
        .filter(|unit| unit.id == pupil || targets.contains(&unit.rect()))
        .map(|unit| unit.id)
        .collect();
    let bodies = course
        .game()
        .units()
        .iter()
        .filter(|unit| watched.contains(&unit.id))
        .map(|unit| {
            let area = unit.rect();
            let center = (area.min_x + area.max_x + 1) / 2;
            let from = shot.on_screen((center - 4, area.max_y + 1 - 10));
            let to = shot.on_screen((center + 4, area.max_y + 1));
            Rect {
                x: from.0,
                y: from.1,
                w: to.0 - from.0,
                h: to.1 - from.1,
            }
        });
    let numbers = drawn
        .numbers
        .iter()
        .filter(|(owner, _)| watched.contains(owner))
        .map(|(_, number)| *number);
    let arrows = drawn
        .arrows
        .iter()
        .filter(|(owner, _)| watched.contains(owner))
        .map(|(_, arrow)| arrow.frame);
    bodies
        .chain(numbers)
        .chain(arrows)
        .chain(drawn.markers.iter().copied())
        .collect()
}

#[test]
fn the_lesson_keeps_its_place_from_one_frame_to_the_next() {
    let font = Font::load();
    let (keys, names, pad) = (
        Bindings::default(),
        KeyNames::default(),
        PadBindings::default(),
    );
    let controls = Controls {
        device: Device::Touch,
        keys: &keys,
        names: &names,
        pad: &pad,
    };
    let mut moved = Vec::new();
    for subject in subjects() {
        for level in Level::ALL {
            let course = Course::new(subject, level);
            for (screen, coarse) in TEST_SCREENS {
                if !coarse {
                    continue;
                }
                let scale = mission_scale(screen, coarse);
                let measure = |line: &str| {
                    line.chars().map(|ch| font.advance(ch) as i32).sum::<i32>() * scale
                };
                let text = TextMetrics {
                    scale,
                    line: font.height() as i32 * scale,
                    measure: &measure,
                };
                let base = SafeScreen::new(screen, Insets::default(), scale)
                    .with_world_scale(ui_scale(screen, coarse));
                let frame = |held| {
                    mission_framing(
                        base,
                        &course,
                        Some(PadParts::ALL),
                        &controls,
                        &text,
                        Hinting::default(),
                        held,
                    )
                };
                let first = frame(None);
                let second = frame(first.held.as_ref());
                if (first.zone, first.view) != (second.zone, second.view) {
                    moved.push((screen, subject, level));
                }
            }
        }
    }
    assert!(moved.is_empty(), "{}: {moved:?}", moved.len());
}

#[test]
fn a_greyed_button_wears_no_beacon() {
    let mut layout = pad_layout((844, 390), 60, 0);
    let fire = PadPart::Button(PadControl::Cross);
    let jump = PadPart::Button(PadControl::Circle);
    let parts = crate::hints::touch_parts(&[Tip::Fire, Tip::Jump]);
    let worn = |layout: &crate::touch::PadLayout, blocked: Option<&Rect>| -> Vec<PadPart> {
        beacon_parts(layout, blocked, parts)
            .into_iter()
            .map(|(part, _)| part)
            .collect()
    };
    assert_eq!(worn(&layout, None), [jump, fire]);
    layout.idle.insert(fire);
    assert_eq!(worn(&layout, None), [jump]);
    let over_jump = layout.face.button_bounds(PadControl::Circle);
    assert_eq!(worn(&layout, over_jump.as_ref()), []);
}

#[test]
fn hints_keep_their_distance_from_the_edge() {
    let mut close = Vec::new();
    for device in [Device::Keyboard, Device::Gamepad, Device::Touch] {
        every_step(device, |course, told| {
            let scale = told.safe.scale;
            let area = told.safe.area;
            let bottom = area.y + area.h - 6 * scale;
            for chip in &told.chips {
                let low = chip.frame.y + chip.frame.h + card_shadow(scale);
                let inside =
                    chip.frame.x >= area.x && chip.frame.x + chip.frame.w <= area.x + area.w;
                if low > bottom || !inside {
                    close.push((device, told.screen, course.mission().title, chip.frame));
                }
            }
            let gap = crate::mission_layout::CHIP_GAP * scale;
            let total: i32 = told
                .chips
                .iter()
                .map(|chip| chip.frame.w + gap)
                .sum::<i32>()
                - gap;
            if total <= told.zone.rows.w {
                assert!(rows(&told.chips) <= 1, "{:?} {:?}", told.screen, told.chips);
            }
            let middle = told.zone.rows.x * 2 + told.zone.rows.w;
            let mut tops: Vec<i32> = told.chips.iter().map(|chip| chip.frame.y).collect();
            tops.dedup();
            for top in tops {
                let row = told.chips.iter().filter(|chip| chip.frame.y == top);
                let left = row.clone().map(|chip| chip.frame.x).min().unwrap_or(0);
                let right = row
                    .map(|chip| chip.frame.x + chip.frame.w)
                    .max()
                    .unwrap_or(0);
                assert!((left + right - middle).abs() <= 1, "{:?}", told.screen);
            }
        });
    }
    assert!(
        close.is_empty(),
        "{}: {:?}",
        close.len(),
        &close[..close.len().min(6)]
    );
}

#[test]
fn the_hints_step_aside_while_a_shot_charges() {
    let mut course = Course::new(Subject::Weapon(WeaponKind::Rocket), Level::Easy);
    for _ in 0..1200 {
        if course.game().phase() == Phase::Action {
            break;
        }
        course.tick(TickInput::default());
    }
    let hint = Hint {
        caps: Vec::new(),
        label: "Maintenir puis lâcher",
    };
    let seen = |course: &Course| hints_in_view(course.game(), vec![hint.clone()]);
    let play = |course: &mut Course, buttons: Buttons| {
        course.tick(TickInput {
            buttons,
            commands: Vec::new(),
        });
    };
    assert_eq!(seen(&course), std::slice::from_ref(&hint));
    for _ in 0..20 {
        play(&mut course, Buttons::FIRE);
    }
    assert!(course.game().charging());
    assert_eq!(seen(&course), []);
    play(&mut course, Buttons::empty());
    assert!(!course.game().charging());
    assert_eq!(seen(&course), std::slice::from_ref(&hint));
}
