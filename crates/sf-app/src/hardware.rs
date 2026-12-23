const KEYBOARD_MEMORY_SECONDS: f64 = 60.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hardware {
    pub gamepad: bool,
    pub keyboard: bool,
}

impl Hardware {
    pub fn replaces_the_pad(self) -> bool {
        self.gamepad || self.keyboard
    }
}

#[derive(Default)]
pub struct KeyboardPresence {
    last_key: Option<f64>,
}

impl KeyboardPresence {
    pub fn update(&mut self, declared: bool, key_used: bool, now: f64) -> bool {
        if key_used {
            self.last_key = Some(now);
        }
        declared
            || self
                .last_key
                .is_some_and(|last| now - last <= KEYBOARD_MEMORY_SECONDS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pressed_key_is_remembered_for_a_minute() {
        let mut presence = KeyboardPresence::default();
        assert!(!presence.update(false, false, 0.0));
        assert!(presence.update(false, true, 1.0));
        assert!(presence.update(false, false, 61.0));
        assert!(!presence.update(false, false, 61.1));
        assert!(presence.update(false, true, 70.0));
    }

    #[test]
    fn a_declared_keyboard_needs_no_key() {
        let mut presence = KeyboardPresence::default();
        assert!(presence.update(true, false, 0.0));
        assert!(!presence.update(false, false, 1.0));
    }
}
