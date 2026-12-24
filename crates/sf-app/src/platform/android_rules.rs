pub const EVENT_KEY: i32 = 1;
pub const EVENT_MOTION: i32 = 2;
const MOTION_ACTION_MASK: i32 = 0xff;
const MOTION_POINTER_SHIFT: i32 = 8;
const MOTION_DOWN: i32 = 0;
const MOTION_POINTER_DOWN: i32 = 5;
pub const KEY_BACK: i32 = 4;
pub const ACTION_UP: i32 = 1;
pub const FLAG_CANCELED: i32 = 0x20;
pub const CMD_RESUME: i32 = 11;
pub const CMD_PAUSE: i32 = 13;
const SOURCE_KEYBOARD: i32 = 0x0000_0101;
const SOURCE_GAMEPAD: i32 = 0x0000_0401;
const SOURCE_JOYSTICK: i32 = 0x0100_0010;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Raylib,
    Views,
    Back,
}

fn has_source(source: i32, wanted: i32) -> bool {
    source & wanted == wanted
}

fn from_gamepad(source: i32) -> bool {
    (has_source(source, SOURCE_JOYSTICK) || has_source(source, SOURCE_GAMEPAD))
        && !has_source(source, SOURCE_KEYBOARD)
}

pub fn route(event: i32, source: i32, keycode: i32, field_focused: bool) -> Route {
    if event != EVENT_KEY || from_gamepad(source) {
        Route::Raylib
    } else if field_focused {
        Route::Views
    } else if keycode == KEY_BACK {
        Route::Back
    } else {
        Route::Raylib
    }
}

pub fn releases_back(action: i32, flags: i32) -> bool {
    action == ACTION_UP && flags & FLAG_CANCELED == 0
}

pub fn pressed_pointer(action: i32) -> Option<usize> {
    matches!(
        action & MOTION_ACTION_MASK,
        MOTION_DOWN | MOTION_POINTER_DOWN
    )
    .then_some(((action >> MOTION_POINTER_SHIFT) & MOTION_ACTION_MASK) as usize)
}

#[derive(Debug, Default)]
pub struct Muting {
    saved: Option<f32>,
}

impl Muting {
    pub fn volume_after(&mut self, command: i32, current: f32) -> Option<f32> {
        match command {
            CMD_PAUSE if self.saved.is_none() => {
                self.saved = Some(current);
                Some(0.0)
            }
            CMD_RESUME => self.saved.take(),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HARDWARE_KEY_A: i32 = 29;
    const BUTTON_A: i32 = 96;

    #[test]
    fn keys_go_to_the_game_without_a_focused_field() {
        assert_eq!(
            route(EVENT_KEY, SOURCE_KEYBOARD, HARDWARE_KEY_A, false),
            Route::Raylib
        );
    }

    #[test]
    fn a_focused_field_keeps_the_keyboard() {
        assert_eq!(
            route(EVENT_KEY, SOURCE_KEYBOARD, HARDWARE_KEY_A, true),
            Route::Views
        );
        assert_eq!(
            route(EVENT_KEY, SOURCE_KEYBOARD, KEY_BACK, true),
            Route::Views
        );
    }

    #[test]
    fn a_gamepad_stays_with_the_game() {
        assert_eq!(
            route(EVENT_KEY, SOURCE_GAMEPAD, BUTTON_A, true),
            Route::Raylib
        );
        assert_eq!(
            route(EVENT_KEY, SOURCE_JOYSTICK, KEY_BACK, false),
            Route::Raylib
        );
        assert_eq!(
            route(EVENT_KEY, SOURCE_GAMEPAD | SOURCE_KEYBOARD, KEY_BACK, false),
            Route::Back
        );
    }

    #[test]
    fn back_is_taken_from_raylib() {
        assert_eq!(
            route(EVENT_KEY, SOURCE_KEYBOARD, KEY_BACK, false),
            Route::Back
        );
    }

    #[test]
    fn touches_are_never_filtered() {
        assert_eq!(route(EVENT_MOTION, 0x1002, 0, true), Route::Raylib);
    }

    #[test]
    fn only_a_finger_going_down_names_its_pointer() {
        assert_eq!(pressed_pointer(0), Some(0));
        assert_eq!(pressed_pointer(5), Some(0));
        assert_eq!(pressed_pointer(0x0105), Some(1));
        assert_eq!(pressed_pointer(0x0305), Some(3));
        for action in [1, 2, 3, 6, 0x0106, 7, 9] {
            assert_eq!(pressed_pointer(action), None, "{action}");
        }
    }

    #[test]
    fn back_counts_once_and_not_when_cancelled() {
        assert!(releases_back(ACTION_UP, 0));
        assert!(!releases_back(0, 0));
        assert!(!releases_back(ACTION_UP, FLAG_CANCELED));
    }

    #[test]
    fn the_sound_is_cut_in_the_background_and_restored() {
        let mut muting = Muting::default();
        assert_eq!(muting.volume_after(CMD_RESUME, 0.8), None);
        assert_eq!(muting.volume_after(CMD_PAUSE, 0.8), Some(0.0));
        assert_eq!(muting.volume_after(CMD_PAUSE, 0.0), None);
        assert_eq!(muting.volume_after(CMD_RESUME, 0.0), Some(0.8));
        assert_eq!(muting.volume_after(CMD_RESUME, 0.8), None);
    }
}
