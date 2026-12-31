use crate::bindings::{ALL_ACTIONS, Action, Bindings, SLOTS};
use crate::fit::fit_text;
use crate::gamepad::{ALL_BUTTONS, Button, PadBindings, PadState};
use crate::hints::{Cap, Controls, Device, face};
use crate::input::{FrameInput, Key};
use crate::layout::Rect;
use crate::mission_framing::TextMetrics;
use crate::mission_layout::{cap_width, union};

pub const HINT_TITLE: &str = "Indice";
pub const HINT_KEY: Key = Key::H;
pub const HINT_LINES: usize = 3;
pub const HINT_PORTRAIT_LINES: usize = 5;
const BUBBLE_WIDTH: i32 = 224;
const MARGIN: i32 = 3;
const PAD: i32 = 5;
const LINE: i32 = 11;
const GAP: i32 = 2;

#[derive(Clone, Copy, Debug, Default)]
pub struct Hinting<'a> {
    pub text: &'a str,
    pub open: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HintBubble {
    pub frame: Rect,
    pub title: Rect,
    pub text: Rect,
    pub lines: Vec<String>,
}

pub fn hint_key(keys: &Bindings) -> Option<Key> {
    let taken = ALL_ACTIONS
        .into_iter()
        .any(|action| (0..SLOTS).any(|slot| keys.slot(action, slot).key == Some(HINT_KEY)));
    (!taken).then_some(HINT_KEY)
}

fn idle_in_tutorial(action: Action) -> bool {
    matches!(action, Action::WeaponMenu | Action::QuickChat)
}

pub fn hint_button(pad: &PadBindings) -> Option<Button> {
    ALL_BUTTONS.iter().copied().find(|&button| {
        let cycles_the_fuse = button == Button::Share && !pad.uses(Button::Share);
        button != Button::Options
            && !cycles_the_fuse
            && ALL_ACTIONS.into_iter().all(|action| {
                idle_in_tutorial(action) || pad.buttons(action).all(|bound| bound != button)
            })
    })
}

pub fn hint_toggled(keys: &Bindings, pad: &PadBindings, pressed: &[Key], state: &PadState) -> bool {
    hint_key(keys).is_some_and(|key| pressed.contains(&key))
        || hint_button(pad).is_some_and(|button| state.pressed.contains(&button))
}

pub fn keep_press_off_the_field(input: &mut FrameInput, bulb: Option<Rect>) {
    if bulb.is_some_and(|bulb| bulb.contains(input.mouse)) {
        input.left_pressed = false;
        input.left_down = false;
    }
}

pub fn hint_cap(controls: &Controls) -> Option<Cap> {
    match controls.device {
        Device::Touch => None,
        Device::Keyboard => {
            let key = hint_key(controls.keys)?;
            let name = controls.names.glyph(key).map(|glyph| glyph.to_string());
            Some(Cap::Text(name.unwrap_or_else(|| key.label().to_string())))
        }
        Device::Gamepad => hint_button(controls.pad).map(face),
    }
}

pub fn hint_cap_width(cap: Option<&Cap>, text: &TextMetrics) -> i32 {
    match cap {
        Some(Cap::Text(name)) => cap_width((text.measure)(name), text.scale),
        Some(Cap::Icon(_) | Cap::Dpad(_) | Cap::Button(_)) => cap_width(0, text.scale),
        None => 0,
    }
}

pub fn most_hint_lines(area: &Rect) -> usize {
    if area.h > area.w {
        HINT_PORTRAIT_LINES
    } else {
        HINT_LINES
    }
}

pub fn hint_lines(
    hint: &str,
    width: i32,
    most: usize,
    measure: &dyn Fn(&str) -> i32,
) -> Vec<String> {
    let mut lines = Vec::new();
    let mut rest = hint.trim();
    while lines.len() + 1 < most && measure(rest) > width {
        let Some(end) = rest
            .match_indices(' ')
            .map(|(index, _)| index)
            .take_while(|&index| measure(&rest[..index]) <= width)
            .last()
        else {
            break;
        };
        lines.push(rest[..end].to_string());
        rest = rest[end..].trim_start();
    }
    lines.extend(
        fit_text(rest, width, 1, measure)
            .lines()
            .map(str::to_string),
    );
    lines
}

pub fn covered_by(panel: Rect, bubble: Option<&HintBubble>) -> Rect {
    bubble.map_or(panel, |bubble| union(&panel, &bubble.frame))
}

pub fn hint_bubble(area: &Rect, panel: &Rect, hint: &str, text: &TextMetrics) -> HintBubble {
    let scale = text.scale;
    let margin = MARGIN * scale;
    let wide = panel.w.max(BUBBLE_WIDTH * scale).min(area.w - 2 * margin);
    let left = (panel.x + (panel.w - wide) / 2)
        .min(area.x + area.w - margin - wide)
        .max(area.x + margin);
    let top = panel.y + panel.h + GAP * scale;
    let width = (wide - 2 * PAD * scale).max(1);
    let lines = hint_lines(hint, width, most_hint_lines(area), text.measure);
    let row = LINE * scale;
    let title = Rect {
        x: left + PAD * scale,
        y: top + PAD * scale,
        w: width,
        h: row,
    };
    let body = Rect {
        y: title.y + title.h + GAP * scale,
        h: lines.len() as i32 * row,
        ..title
    };
    HintBubble {
        frame: Rect {
            x: left,
            y: top,
            w: wide,
            h: body.y + body.h + PAD * scale - top,
        },
        title,
        text: body,
        lines,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key_names::KeyNames;

    #[test]
    fn the_hint_takes_a_key_and_a_button_the_tutorial_leaves_free() {
        let (keys, pad) = (Bindings::default(), PadBindings::default());
        assert_eq!(hint_key(&keys), Some(Key::H));
        assert_eq!(hint_button(&pad), Some(Button::Triangle));
        let mut taken = Bindings::default();
        taken.assign(Action::Jump, 1, Key::H, None);
        assert_eq!(hint_key(&taken), None);
        let mut moved = PadBindings::default();
        moved.assign(Action::Jump, 1, Button::Triangle);
        assert_eq!(hint_button(&moved), Some(Button::R3));
    }

    #[test]
    fn the_key_and_the_button_toggle_the_hint() {
        let (keys, pad) = (Bindings::default(), PadBindings::default());
        let idle = PadState::default();
        let pressed = PadState {
            connected: true,
            pressed: vec![Button::Triangle],
            ..PadState::default()
        };
        assert!(hint_toggled(&keys, &pad, &[Key::H], &idle));
        assert!(hint_toggled(&keys, &pad, &[], &pressed));
        assert!(!hint_toggled(&keys, &pad, &[Key::Space], &idle));
    }

    #[test]
    fn a_press_on_the_bulb_never_reaches_the_field() {
        let bulb = Rect {
            x: 700,
            y: 10,
            w: 32,
            h: 32,
        };
        let press = |mouse| FrameInput {
            mouse,
            left_down: true,
            left_pressed: true,
            ..FrameInput::default()
        };
        let mut on_bulb = press((716.0, 26.0));
        keep_press_off_the_field(&mut on_bulb, Some(bulb));
        assert!(!on_bulb.left_pressed && !on_bulb.left_down);
        for (mouse, bulb) in [((600.0, 26.0), Some(bulb)), ((716.0, 26.0), None)] {
            let mut aside = press(mouse);
            keep_press_off_the_field(&mut aside, bulb);
            assert!(aside.left_pressed && aside.left_down);
        }
    }

    #[test]
    fn each_device_shows_its_own_cap() {
        let (keys, names, pad) = (
            Bindings::default(),
            KeyNames::default(),
            PadBindings::default(),
        );
        let cap = |device| {
            hint_cap(&Controls {
                device,
                keys: &keys,
                names: &names,
                pad: &pad,
            })
        };
        assert_eq!(cap(Device::Keyboard), Some(Cap::Text("H".to_string())));
        assert_eq!(
            cap(Device::Gamepad),
            Some(Cap::Button(crate::touch::PadControl::Triangle))
        );
        assert_eq!(cap(Device::Touch), None);
    }

    #[test]
    fn a_long_hint_takes_the_lines_it_is_given_at_most() {
        let measure = |line: &str| line.len() as i32 * 6;
        assert_eq!(hint_lines("Viser haut", 120, 3, &measure), ["Viser haut"]);
        let lines = hint_lines(&"mot ".repeat(40), 120, 3, &measure);
        assert_eq!(lines.len(), 3);
        assert!(lines.iter().all(|line| measure(line) <= 120), "{lines:?}");
        assert!(lines[2].ends_with("..."));
        assert_eq!(hint_lines(&"mot ".repeat(40), 120, 5, &measure).len(), 5);
    }

    #[test]
    fn the_covered_zone_takes_in_the_panel_and_a_wider_bubble() {
        let panel = Rect {
            x: 270,
            y: 3,
            w: 100,
            h: 30,
        };
        assert_eq!(covered_by(panel, None), panel);
        let bubble = HintBubble {
            frame: Rect {
                x: 208,
                y: 35,
                w: 224,
                h: 40,
            },
            title: panel,
            text: panel,
            lines: Vec::new(),
        };
        assert_eq!(
            covered_by(panel, Some(&bubble)),
            Rect {
                x: 208,
                y: 3,
                w: 224,
                h: 72,
            }
        );
    }

    #[test]
    fn a_narrow_portrait_screen_allows_two_more_lines() {
        let area = |w, h| Rect { x: 0, y: 0, w, h };
        assert_eq!(most_hint_lines(&area(360, 800)), 5);
        assert_eq!(most_hint_lines(&area(844, 390)), 3);
    }

    #[test]
    fn the_bubble_is_wider_than_a_short_panel_and_stays_on_screen() {
        let measure = |line: &str| line.len() as i32 * 6;
        let text = TextMetrics {
            scale: 1,
            line: 8,
            measure: &measure,
        };
        let area = Rect {
            x: 0,
            y: 0,
            w: 640,
            h: 360,
        };
        let short = Rect {
            x: 270,
            y: 3,
            w: 100,
            h: 30,
        };
        let bubble = hint_bubble(&area, &short, "Viser haut", &text);
        assert_eq!((bubble.frame.x, bubble.frame.w), (208, 224));
        assert_eq!(bubble.frame.y, 35);
        let corner = Rect { x: 3, ..short };
        assert_eq!(hint_bubble(&area, &corner, "Viser haut", &text).frame.x, 3);
    }
}
