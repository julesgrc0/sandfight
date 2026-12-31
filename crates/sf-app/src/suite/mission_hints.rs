use crate::bindings::Bindings;
use crate::gamepad::PadBindings;
use crate::hint_bulb::Hinting;
use crate::hints::{Cap, Controls, Device, Hint, hints_in_view, told_hints};
use crate::key_names::KeyNames;
use crate::layout::{Insets, Rect, mission_scale, ui_scale};
use crate::mission_framing::{
    MissionFraming, TextMetrics, chip_size, hint_sizes, mission_framing, mission_layout,
    mission_parts, row_width,
};
use crate::mission_layout::{ChipSize, HintChip, hint_chips, hint_zone};
use crate::safe_layout::SafeScreen;
use crate::setup_layout::TEST_SCREENS;
use crate::touch::{PadControl, PadPart, PadParts, pad_layout};
use crate::touch_view::beacon_parts;
use crate::tutorial::subjects;
use crate::widget_style::card_shadow;
use sf_assets::Font;
use sf_game::tutorial::{Course, Level, Subject, Tip};
use sf_game::{Buttons, Phase, TickInput, WeaponKind};
use sf_lang::tr;

struct Told {
    screen: (i32, i32),
    safe: SafeScreen,
    zone: Rect,
    shown: Option<PadParts>,
    every: Vec<Hint>,
    hints: Vec<Hint>,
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
                let shown = touch.map(|parts| mission_parts(parts, swaps));
                let weapon = course.game().selected_weapon();
                for step in course.mission().steps {
                    let every: Vec<Hint> = step
                        .tips
                        .iter()
                        .map(|tip| controls.hint(*tip, weapon))
                        .collect();
                    let hints = told_hints(every.clone(), shown);
                    let natural: Vec<ChipSize> = hints
                        .iter()
                        .map(|hint| chip_size(hint, None, &text))
                        .collect();
                    let wanted = if coarse {
                        row_width(&natural, scale)
                    } else {
                        let widths = natural.iter().map(|size| size.width(scale));
                        widths.max().unwrap_or(0)
                    };
                    let zone = hint_zone(&framing.safe, layout.as_ref(), wanted);
                    let sizes = hint_sizes(&hints, zone.w, coarse, &text);
                    let chips = hint_chips(&zone, scale, &sizes);
                    visit(
                        &course,
                        Told {
                            screen,
                            safe: framing.safe,
                            zone,
                            shown,
                            every,
                            hints,
                            chips,
                        },
                    );
                }
            }
        }
    }
}

fn on_the_pad(cap: &Cap, shown: PadParts) -> bool {
    match cap {
        Cap::Dpad(_) => shown.contains(PadPart::Dpad),
        Cap::Button(control) => shown.contains(PadPart::Button(*control)),
        Cap::Text(_) | Cap::Icon(_) => false,
    }
}

fn rows(chips: &[HintChip]) -> usize {
    let mut tops: Vec<i32> = chips.iter().map(|chip| chip.frame.y).collect();
    tops.dedup();
    tops.len()
}

#[test]
fn touch_hints_never_repeat_a_shown_button() {
    let mut kept = std::collections::BTreeSet::new();
    every_step(Device::Touch, |course, told| {
        let shown = told.shown.expect("pad");
        let what = format!("{:?} {}", told.screen, course.mission().title);
        let charge = tr("Maintenir puis lâcher");
        for hint in &told.hints {
            let repeated =
                !hint.caps.is_empty() && hint.caps.iter().all(|cap| on_the_pad(cap, shown));
            assert!(!repeated || hint.label == charge, "{what} {hint:?}");
            kept.insert(hint.label);
        }
        for hint in told.every.iter().filter(|hint| !told.hints.contains(hint)) {
            assert!(hint.caps.iter().all(|cap| on_the_pad(cap, shown)), "{what}");
        }
        assert!(rows(&told.chips) <= 1, "{what} {:?}", told.hints);
    });
    let expected = [
        "Choisir un futur",
        "Désigner un point",
        "Maintenir puis lâcher",
    ];
    for label in expected {
        assert!(kept.contains(tr(label)), "{label} {kept:?}");
    }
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
            if total <= told.zone.w {
                assert!(rows(&told.chips) <= 1, "{:?} {:?}", told.screen, told.chips);
            }
            let middle = told.zone.x * 2 + told.zone.w;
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
