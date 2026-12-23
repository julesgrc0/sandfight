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
    seen: bool,
}

impl KeyboardPresence {
    pub fn update(&mut self, declared: bool, key_used: bool, touched: bool) -> bool {
        if key_used {
            self.seen = true;
        } else if touched {
            self.seen = false;
        }
        declared || self.seen
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pressed_key_is_remembered_until_the_screen_is_touched() {
        let mut presence = KeyboardPresence::default();
        assert!(!presence.update(false, false, false));
        assert!(presence.update(false, true, false));
        for _ in 0..100_000 {
            assert!(presence.update(false, false, false));
        }
        assert!(!presence.update(false, false, true));
        assert!(!presence.update(false, false, false));
        assert!(presence.update(false, true, false));
    }

    #[test]
    fn a_declared_keyboard_needs_no_key_and_ignores_touches() {
        let mut presence = KeyboardPresence::default();
        assert!(presence.update(true, false, false));
        assert!(presence.update(true, false, true));
        assert!(!presence.update(false, false, false));
    }
}
