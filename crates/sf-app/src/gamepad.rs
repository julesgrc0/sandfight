use crate::bindings::{ALL_ACTIONS, Action, SLOTS};
use crate::nav::{Dir, Repeater, stick_direction};
use raylib::prelude::{GamepadAxis, GamepadButton, RaylibHandle};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sf_lang::tr;
use std::collections::BTreeMap;

pub const DEADZONE: f32 = 0.25;
pub const NAV_THRESHOLD: f32 = 0.5;
pub const STICK_HINT: &str = "Stick gauche : se déplacer et viser";
pub const NO_PAD_HINT: &str = "Aucune manette détectée";
const MAX_PADS: i32 = 4;
const FUSE_COUNT: u8 = 5;

macro_rules! buttons {
    ($($variant:ident => ($label:expr, $short:expr)),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Button {
            $($variant),+
        }

        pub const ALL_BUTTONS: &[Button] = &[$(Button::$variant),+];

        impl Button {
            pub fn name(self) -> &'static str {
                match self {
                    $(Button::$variant => stringify!($variant)),+
                }
            }

            pub fn label(self) -> &'static str {
                match self {
                    $(Button::$variant => $label),+
                }
            }

            pub fn short_label(self) -> &'static str {
                match self {
                    $(Button::$variant => $short),+
                }
            }

            pub fn from_name(name: &str) -> Option<Button> {
                match name {
                    $(stringify!($variant) => Some(Button::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

buttons! {
    Cross => ("Croix", "Croix"),
    Circle => ("Rond", "Rond"),
    Square => ("Carré", "Carré"),
    Triangle => ("Triangle", "Triangle"),
    L1 => ("L1", "L1"),
    R1 => ("R1", "R1"),
    L2 => ("L2", "L2"),
    R2 => ("R2", "R2"),
    Share => ("Share", "Share"),
    Options => ("Options", "Options"),
    L3 => ("Stick gauche (clic)", "L3"),
    R3 => ("Stick droit (clic)", "R3"),
    DpadUp => ("Croix directionnelle haut", "Pad haut"),
    DpadDown => ("Croix directionnelle bas", "Pad bas"),
    DpadLeft => ("Croix directionnelle gauche", "Pad gauche"),
    DpadRight => ("Croix directionnelle droite", "Pad droite"),
}

impl Serialize for Button {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name())
    }
}

impl<'de> Deserialize<'de> for Button {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Button, D::Error> {
        let name = String::deserialize(deserializer)?;
        Button::from_name(&name).ok_or_else(|| serde::de::Error::custom("unknown button"))
    }
}

pub fn raylib_button(button: Button) -> GamepadButton {
    match button {
        Button::Cross => GamepadButton::GAMEPAD_BUTTON_RIGHT_FACE_DOWN,
        Button::Circle => GamepadButton::GAMEPAD_BUTTON_RIGHT_FACE_RIGHT,
        Button::Square => GamepadButton::GAMEPAD_BUTTON_RIGHT_FACE_LEFT,
        Button::Triangle => GamepadButton::GAMEPAD_BUTTON_RIGHT_FACE_UP,
        Button::L1 => GamepadButton::GAMEPAD_BUTTON_LEFT_TRIGGER_1,
        Button::R1 => GamepadButton::GAMEPAD_BUTTON_RIGHT_TRIGGER_1,
        Button::L2 => GamepadButton::GAMEPAD_BUTTON_LEFT_TRIGGER_2,
        Button::R2 => GamepadButton::GAMEPAD_BUTTON_RIGHT_TRIGGER_2,
        Button::Share => GamepadButton::GAMEPAD_BUTTON_MIDDLE_LEFT,
        Button::Options => GamepadButton::GAMEPAD_BUTTON_MIDDLE_RIGHT,
        Button::L3 => GamepadButton::GAMEPAD_BUTTON_LEFT_THUMB,
        Button::R3 => GamepadButton::GAMEPAD_BUTTON_RIGHT_THUMB,
        Button::DpadUp => GamepadButton::GAMEPAD_BUTTON_LEFT_FACE_UP,
        Button::DpadDown => GamepadButton::GAMEPAD_BUTTON_LEFT_FACE_DOWN,
        Button::DpadLeft => GamepadButton::GAMEPAD_BUTTON_LEFT_FACE_LEFT,
        Button::DpadRight => GamepadButton::GAMEPAD_BUTTON_LEFT_FACE_RIGHT,
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PadState {
    pub connected: bool,
    pub down: Vec<Button>,
    pub pressed: Vec<Button>,
    pub stick: (f32, f32),
}

#[derive(Default)]
pub struct Gamepad;

impl Gamepad {
    pub fn poll(&mut self, rl: &RaylibHandle) -> PadState {
        let Some(index) = (0..MAX_PADS).find(|index| rl.is_gamepad_available(*index)) else {
            return PadState::default();
        };
        let collect = |test: &dyn Fn(Button) -> bool| -> Vec<Button> {
            ALL_BUTTONS
                .iter()
                .copied()
                .filter(|button| test(*button))
                .collect()
        };
        PadState {
            connected: true,
            down: collect(&|button| rl.is_gamepad_button_down(index, raylib_button(button))),
            pressed: collect(&|button| rl.is_gamepad_button_pressed(index, raylib_button(button))),
            stick: (
                rl.get_gamepad_axis_movement(index, GamepadAxis::GAMEPAD_AXIS_LEFT_X),
                rl.get_gamepad_axis_movement(index, GamepadAxis::GAMEPAD_AXIS_LEFT_Y),
            ),
        }
    }
}

type PadSlots = [Option<Button>; SLOTS];

fn defaults(action: Action) -> PadSlots {
    match action {
        Action::Left => [Some(Button::DpadLeft), None],
        Action::Right => [Some(Button::DpadRight), None],
        Action::AimUp => [Some(Button::DpadUp), None],
        Action::AimDown => [Some(Button::DpadDown), None],
        Action::Jump => [Some(Button::Circle), None],
        Action::Backflip => [Some(Button::Square), None],
        Action::Fire => [Some(Button::Cross), None],
        Action::Precise => [Some(Button::L2), Some(Button::R2)],
        Action::WeaponMenu => [Some(Button::Triangle), None],
        Action::ZoomIn => [Some(Button::R1), None],
        Action::ZoomOut => [Some(Button::L1), None],
        Action::QuickChat => [Some(Button::R3), None],
        Action::CenterOnUnit => [Some(Button::L3), None],
        Action::Fuse1 | Action::Fuse2 | Action::Fuse3 | Action::Fuse4 | Action::Fuse5 => {
            [None, None]
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PadBindings {
    slots: [PadSlots; ALL_ACTIONS.len()],
}

impl Default for PadBindings {
    fn default() -> Self {
        let mut slots = [[None; SLOTS]; ALL_ACTIONS.len()];
        for (row, action) in slots.iter_mut().zip(ALL_ACTIONS) {
            *row = defaults(action);
        }
        PadBindings { slots }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PadActions {
    pub down: Vec<Action>,
    pub pressed: Vec<Action>,
}

impl PadBindings {
    pub fn slot(&self, action: Action, slot: usize) -> Option<Button> {
        self.slots[action.index()][slot.min(SLOTS - 1)]
    }

    pub fn buttons(&self, action: Action) -> impl Iterator<Item = Button> + '_ {
        self.slots[action.index()].iter().flatten().copied()
    }

    pub fn uses(&self, button: Button) -> bool {
        ALL_ACTIONS
            .into_iter()
            .any(|action| self.buttons(action).any(|bound| bound == button))
    }

    pub fn slot_label(&self, action: Action, slot: usize) -> String {
        tr(self
            .slot(action, slot)
            .map_or("Aucune", Button::short_label))
        .to_string()
    }

    pub fn label(&self, action: Action) -> String {
        let labels: Vec<&str> = self
            .buttons(action)
            .map(|button| tr(button.label()))
            .collect();
        if labels.is_empty() {
            tr("Aucune").to_string()
        } else {
            labels.join(" / ")
        }
    }

    pub fn assign(&mut self, action: Action, slot: usize, button: Button) -> Vec<Action> {
        let slot = slot.min(SLOTS - 1);
        let mut released = Vec::new();
        for other in ALL_ACTIONS {
            for (index, entry) in self.slots[other.index()].iter_mut().enumerate() {
                if (other, index) != (action, slot) && *entry == Some(button) {
                    *entry = None;
                    if other != action && !released.contains(&other) {
                        released.push(other);
                    }
                }
            }
        }
        self.slots[action.index()][slot] = Some(button);
        released
    }

    pub fn clear(&mut self, action: Action, slot: usize) {
        self.slots[action.index()][slot.min(SLOTS - 1)] = None;
    }

    pub fn reset(&mut self) {
        *self = PadBindings::default();
    }

    pub fn actions(&self, state: &PadState) -> PadActions {
        let mut actions = PadActions::default();
        for action in ALL_ACTIONS {
            if self
                .buttons(action)
                .any(|button| state.down.contains(&button))
            {
                actions.down.push(action);
            }
            if self
                .buttons(action)
                .any(|button| state.pressed.contains(&button))
            {
                actions.pressed.push(action);
            }
        }
        for (action, active) in stick_actions(state.stick) {
            if active && !actions.down.contains(&action) {
                actions.down.push(action);
            }
        }
        actions
    }
}

pub fn stick_actions(stick: (f32, f32)) -> [(Action, bool); 4] {
    [
        (Action::Left, stick.0 < -DEADZONE),
        (Action::Right, stick.0 > DEADZONE),
        (Action::AimUp, stick.1 < -DEADZONE),
        (Action::AimDown, stick.1 > DEADZONE),
    ]
}

#[derive(Serialize, Deserialize)]
struct PadFile(BTreeMap<String, Vec<Option<String>>>);

impl Serialize for PadBindings {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let table = ALL_ACTIONS
            .into_iter()
            .map(|action| {
                let names = self.slots[action.index()]
                    .iter()
                    .map(|slot| slot.map(|button| button.name().to_string()))
                    .collect();
                (action.name().to_string(), names)
            })
            .collect();
        PadFile(table).serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for PadBindings {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<PadBindings, D::Error> {
        let PadFile(table) = PadFile::deserialize(deserializer)?;
        let mut bindings = PadBindings::default();
        for (name, entries) in table {
            let Some(action) = Action::from_name(&name) else {
                continue;
            };
            let mut loaded: PadSlots = [None; SLOTS];
            for (target, source) in loaded.iter_mut().zip(entries) {
                *target = source.and_then(|name| Button::from_name(&name));
            }
            bindings.slots[action.index()] = loaded;
        }
        Ok(bindings)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capture {
    Nothing,
    Cancel,
    Bind(Button),
}

pub fn captured_button(pressed: &[Button]) -> Capture {
    if pressed.contains(&Button::Options) {
        return Capture::Cancel;
    }
    pressed
        .first()
        .copied()
        .map_or(Capture::Nothing, Capture::Bind)
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FuseCycle {
    current: u8,
}

impl FuseCycle {
    pub fn advance(&mut self) -> Action {
        self.current = self.current % FUSE_COUNT + 1;
        match self.current {
            1 => Action::Fuse1,
            2 => Action::Fuse2,
            3 => Action::Fuse3,
            4 => Action::Fuse4,
            _ => Action::Fuse5,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PadFrame {
    pub actions_down: Vec<Action>,
    pub actions_pressed: Vec<Action>,
    pub step: Option<Dir>,
    pub confirm: bool,
    pub cancel: bool,
    pub options: bool,
    pub pressed: Vec<Button>,
    pub stick: (f32, f32),
}

#[derive(Default)]
pub struct PadTracker {
    repeater: Repeater,
    fuse: FuseCycle,
    menu_guard: bool,
}

fn dpad_direction(down: &[Button]) -> Option<Dir> {
    [
        (Button::DpadUp, Dir::Up),
        (Button::DpadDown, Dir::Down),
        (Button::DpadLeft, Dir::Left),
        (Button::DpadRight, Dir::Right),
    ]
    .into_iter()
    .find(|(button, _)| down.contains(button))
    .map(|(_, direction)| direction)
}

impl PadTracker {
    pub fn frame(
        &mut self,
        state: &PadState,
        bindings: &PadBindings,
        menu_open: bool,
        stick_navigates: bool,
        dt: f32,
    ) -> PadFrame {
        if !state.connected {
            self.repeater.update(None, dt);
            self.menu_guard = false;
            return PadFrame::default();
        }
        let raw = dpad_direction(&state.down).or_else(|| {
            stick_navigates
                .then(|| stick_direction(state.stick, NAV_THRESHOLD))
                .flatten()
        });
        let step = self.repeater.update(raw, dt);
        let mut actions = bindings.actions(state);
        if !bindings.uses(Button::Share) && state.pressed.contains(&Button::Share) && !menu_open {
            actions.pressed.push(self.fuse.advance());
        }
        let confirm = state.pressed.contains(&Button::Cross);
        if menu_open {
            self.menu_guard = true;
            let leave = actions.pressed.contains(&Action::Jump);
            let fire = actions.pressed.contains(&Action::Fire);
            actions.down.clear();
            actions
                .pressed
                .retain(|action| matches!(action, Action::WeaponMenu | Action::QuickChat));
            if leave && !actions.pressed.contains(&Action::WeaponMenu) {
                actions.pressed.push(Action::WeaponMenu);
            }
            if fire {
                actions.pressed.push(Action::Fire);
            }
        } else if self.menu_guard {
            if state.down.is_empty() {
                self.menu_guard = false;
            } else {
                actions.down.clear();
            }
        }
        PadFrame {
            actions_down: actions.down,
            actions_pressed: actions.pressed,
            step,
            confirm,
            cancel: state.pressed.contains(&Button::Circle),
            options: state.pressed.contains(&Button::Options),
            pressed: state.pressed.clone(),
            stick: state.stick,
        }
    }
}

impl PadFrame {
    pub fn release_stick(&mut self, state: &PadState, bindings: &PadBindings) {
        let pushed = stick_actions(state.stick);
        self.actions_down.retain(|action| {
            !pushed
                .into_iter()
                .any(|(stick, active)| active && stick == *action)
                || bindings
                    .buttons(*action)
                    .any(|button| state.down.contains(&button))
        });
    }
}

pub fn pause_requested(frame: &PadFrame) -> bool {
    frame.options
}

pub fn cursor_step(
    position: (f32, f32),
    stick: (f32, f32),
    dt: f32,
    speed: f32,
    bounds: (f32, f32),
) -> (f32, f32) {
    let axis = |value: f32| {
        if value.abs() <= DEADZONE {
            0.0
        } else {
            (value.abs() - DEADZONE) / (1.0 - DEADZONE) * value.signum()
        }
    };
    (
        (position.0 + axis(stick.0) * speed * dt).clamp(0.0, bounds.0),
        (position.1 + axis(stick.1) * speed * dt).clamp(0.0, bounds.1),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(down: &[Button], pressed: &[Button], stick: (f32, f32)) -> PadState {
        PadState {
            connected: true,
            down: down.to_vec(),
            pressed: pressed.to_vec(),
            stick,
        }
    }

    fn frame(tracker: &mut PadTracker, state: &PadState, menu_open: bool) -> PadFrame {
        tracker.frame(state, &PadBindings::default(), menu_open, true, 0.016)
    }

    #[test]
    fn labels_are_ascii_or_french() {
        let allowed = "éèêëàâäùûüîïôöçÉÈÊËÀÂÄÙÛÜÎÏÔÖÇ";
        for button in ALL_BUTTONS {
            for label in [button.label(), button.short_label()] {
                assert!(!label.is_empty());
                assert!(label.chars().all(|c| c.is_ascii() || allowed.contains(c)));
            }
            assert_eq!(Button::from_name(button.name()), Some(*button));
        }
        assert_eq!(Button::Square.label(), "Carré");
        assert_eq!(Button::DpadLeft.label(), "Croix directionnelle gauche");
        assert_eq!(Button::from_name("Nothing"), None);
    }

    #[test]
    fn defaults_follow_the_playstation_layout() {
        let bindings = PadBindings::default();
        let buttons = |action| bindings.buttons(action).collect::<Vec<_>>();
        assert_eq!(buttons(Action::Left), [Button::DpadLeft]);
        assert_eq!(buttons(Action::AimUp), [Button::DpadUp]);
        assert_eq!(buttons(Action::Fire), [Button::Cross]);
        assert_eq!(buttons(Action::Jump), [Button::Circle]);
        assert_eq!(buttons(Action::Backflip), [Button::Square]);
        assert_eq!(buttons(Action::WeaponMenu), [Button::Triangle]);
        assert_eq!(buttons(Action::Precise), [Button::L2, Button::R2]);
        assert_eq!(buttons(Action::ZoomIn), [Button::R1]);
        assert_eq!(buttons(Action::ZoomOut), [Button::L1]);
        assert!(buttons(Action::Fuse1).is_empty());
    }

    #[test]
    fn buttons_convert_to_down_and_pressed_actions() {
        let bindings = PadBindings::default();
        let actions = bindings.actions(&state(
            &[Button::Cross, Button::R2],
            &[Button::Cross],
            (0.0, 0.0),
        ));
        assert_eq!(actions.down, [Action::Fire, Action::Precise]);
        assert_eq!(actions.pressed, [Action::Fire]);
    }

    #[test]
    fn stick_acts_like_the_directional_pad_beyond_the_deadzone() {
        let bindings = PadBindings::default();
        let held = |stick| bindings.actions(&state(&[], &[], stick)).down;
        assert!(held((0.2, 0.2)).is_empty());
        assert_eq!(held((-0.6, 0.0)), [Action::Left]);
        assert_eq!(held((0.6, 0.0)), [Action::Right]);
        assert_eq!(held((0.0, -0.9)), [Action::AimUp]);
        assert_eq!(held((0.0, 0.9)), [Action::AimDown]);
        assert_eq!(held((0.5, -0.5)), [Action::Right, Action::AimUp]);
    }

    #[test]
    fn a_released_stick_leaves_only_what_the_buttons_hold() {
        let bindings = PadBindings::default();
        let held = state(&[Button::DpadLeft, Button::Cross], &[], (0.0, -0.9));
        let mut pad = frame(&mut PadTracker::default(), &held, false);
        assert!(pad.actions_down.contains(&Action::AimUp));
        pad.release_stick(&held, &bindings);
        assert_eq!(pad.actions_down, [Action::Left, Action::Fire]);
        let both = state(&[Button::DpadUp], &[], (0.0, -0.9));
        let mut pad = frame(&mut PadTracker::default(), &both, false);
        pad.release_stick(&both, &bindings);
        assert_eq!(pad.actions_down, [Action::AimUp]);
    }

    #[test]
    fn stick_and_pad_together_do_not_duplicate_actions() {
        let bindings = PadBindings::default();
        let actions = bindings.actions(&state(&[Button::DpadLeft], &[], (-0.9, 0.0)));
        assert_eq!(actions.down, [Action::Left]);
    }

    #[test]
    fn share_cycles_through_the_five_fuses() {
        let mut tracker = PadTracker::default();
        let share = state(&[Button::Share], &[Button::Share], (0.0, 0.0));
        let picked: Vec<Action> = (0..6)
            .map(|_| frame(&mut tracker, &share, false).actions_pressed[0])
            .collect();
        assert_eq!(
            picked,
            [
                Action::Fuse1,
                Action::Fuse2,
                Action::Fuse3,
                Action::Fuse4,
                Action::Fuse5,
                Action::Fuse1
            ]
        );
    }

    #[test]
    fn share_bound_to_an_action_no_longer_cycles() {
        let mut bindings = PadBindings::default();
        bindings.assign(Action::Backflip, 1, Button::Share);
        let mut tracker = PadTracker::default();
        let share = state(&[Button::Share], &[Button::Share], (0.0, 0.0));
        let result = tracker.frame(&share, &bindings, false, true, 0.016);
        assert_eq!(result.actions_pressed, [Action::Backflip]);
    }

    #[test]
    fn disconnected_pad_yields_nothing() {
        let mut tracker = PadTracker::default();
        assert_eq!(
            frame(&mut tracker, &PadState::default(), false),
            PadFrame::default()
        );
    }

    #[test]
    fn open_menu_keeps_only_menu_actions_and_confirmation() {
        let mut tracker = PadTracker::default();
        let pressed = state(&[Button::Cross], &[Button::Cross], (0.0, 0.0));
        let result = frame(&mut tracker, &pressed, true);
        assert!(result.actions_down.is_empty());
        assert_eq!(result.actions_pressed, [Action::Fire]);
        let circle = state(&[Button::Circle], &[Button::Circle], (0.0, 0.0));
        let result = frame(&mut tracker, &circle, true);
        assert_eq!(result.actions_pressed, [Action::WeaponMenu]);
    }

    #[test]
    fn open_menu_keeps_the_quick_chat_press() {
        let mut tracker = PadTracker::default();
        let stick = state(&[Button::R3], &[Button::R3], (0.0, 0.0));
        let result = frame(&mut tracker, &stick, true);
        assert_eq!(result.actions_pressed, [Action::QuickChat]);
        let closed = frame(&mut tracker, &stick, false);
        assert_eq!(closed.actions_pressed, [Action::QuickChat]);
    }

    #[test]
    fn fire_stays_silent_after_the_menu_closes_until_release() {
        let mut tracker = PadTracker::default();
        let held = state(&[Button::Cross], &[Button::Cross], (0.0, 0.0));
        frame(&mut tracker, &held, true);
        let still = state(&[Button::Cross], &[], (0.0, 0.0));
        assert!(frame(&mut tracker, &still, false).actions_down.is_empty());
        frame(&mut tracker, &state(&[], &[], (0.0, 0.0)), false);
        assert_eq!(
            frame(&mut tracker, &still, false).actions_down,
            [Action::Fire]
        );
    }

    #[test]
    fn navigation_steps_repeat_while_held() {
        let mut tracker = PadTracker::default();
        let held = state(&[Button::DpadDown], &[Button::DpadDown], (0.0, 0.0));
        assert_eq!(frame(&mut tracker, &held, false).step, Some(Dir::Down));
        assert_eq!(frame(&mut tracker, &held, false).step, None);
        let stick = state(&[], &[], (0.0, -0.9));
        assert_eq!(frame(&mut tracker, &stick, false).step, Some(Dir::Up));
    }

    #[test]
    fn stick_navigation_can_be_turned_off() {
        let mut tracker = PadTracker::default();
        let stick = state(&[], &[], (0.0, 0.9));
        let result = tracker.frame(&stick, &PadBindings::default(), false, false, 0.016);
        assert_eq!(result.step, None);
        assert_eq!(result.actions_down, [Action::AimDown]);
    }

    #[test]
    fn cross_confirms_and_circle_cancels() {
        let mut tracker = PadTracker::default();
        let both = state(
            &[Button::Cross, Button::Circle],
            &[Button::Cross, Button::Circle, Button::Options],
            (0.0, 0.0),
        );
        let result = frame(&mut tracker, &both, false);
        assert!(result.confirm && result.cancel && result.options);
    }

    #[test]
    fn capture_binds_the_pressed_button_and_options_cancels() {
        assert_eq!(captured_button(&[]), Capture::Nothing);
        assert_eq!(
            captured_button(&[Button::Square]),
            Capture::Bind(Button::Square)
        );
        assert_eq!(
            captured_button(&[Button::Square, Button::Options]),
            Capture::Cancel
        );
    }

    #[test]
    fn assigning_a_used_button_takes_it_from_the_other_action() {
        let mut bindings = PadBindings::default();
        let released = bindings.assign(Action::Jump, 1, Button::Cross);
        assert_eq!(released, [Action::Fire]);
        assert_eq!(bindings.buttons(Action::Fire).count(), 0);
        assert_eq!(
            bindings.buttons(Action::Jump).collect::<Vec<_>>(),
            [Button::Circle, Button::Cross]
        );
    }

    #[test]
    fn clear_reset_and_labels() {
        let mut bindings = PadBindings::default();
        assert_eq!(bindings.label(Action::Precise), "L2 / R2");
        assert_eq!(bindings.slot_label(Action::Left, 0), "Pad gauche");
        assert_eq!(bindings.slot_label(Action::Left, 1), "Aucune");
        bindings.clear(Action::Fire, 0);
        assert_eq!(bindings.label(Action::Fire), "Aucune");
        bindings.reset();
        assert_eq!(bindings, PadBindings::default());
    }

    #[test]
    fn json_round_trip_keeps_custom_bindings() {
        let mut bindings = PadBindings::default();
        bindings.assign(Action::Fire, 1, Button::R1);
        bindings.clear(Action::Jump, 0);
        let text = serde_json::to_string(&bindings).unwrap();
        let loaded: PadBindings = serde_json::from_str(&text).unwrap();
        assert_eq!(loaded, bindings);
    }

    #[test]
    fn partial_and_unknown_entries_fall_back_to_defaults() {
        let text = r#"{"Fire":["Square",null],"Nothing":[],"Left":["Bogus","L1"]}"#;
        let loaded: PadBindings = serde_json::from_str(text).unwrap();
        assert_eq!(
            loaded.buttons(Action::Fire).collect::<Vec<_>>(),
            [Button::Square]
        );
        assert_eq!(
            loaded.buttons(Action::Left).collect::<Vec<_>>(),
            [Button::L1]
        );
        assert_eq!(
            loaded.buttons(Action::Jump).collect::<Vec<_>>(),
            [Button::Circle]
        );
    }

    #[test]
    fn options_requests_the_pause() {
        let mut tracker = PadTracker::default();
        let options = state(&[Button::Options], &[Button::Options], (0.0, 0.0));
        assert!(pause_requested(&frame(&mut tracker, &options, false)));
        assert!(!pause_requested(&PadFrame::default()));
    }

    #[test]
    fn cursor_ignores_the_deadzone_and_stays_on_screen() {
        let bounds = (100.0, 50.0);
        assert_eq!(
            cursor_step((10.0, 10.0), (0.2, -0.2), 1.0, 100.0, bounds),
            (10.0, 10.0)
        );
        let moved = cursor_step((10.0, 10.0), (1.0, 0.0), 0.1, 100.0, bounds);
        assert_eq!(moved, (20.0, 10.0));
        let clamped = cursor_step((95.0, 5.0), (1.0, -1.0), 1.0, 100.0, bounds);
        assert_eq!(clamped, (100.0, 0.0));
    }
}
