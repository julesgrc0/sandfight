pub const REMINDER_SECONDS: f32 = 6.0;

#[derive(Debug, Default)]
pub struct ButtonReminder {
    since: Option<f32>,
    done: bool,
    shown: bool,
}

impl ButtonReminder {
    pub fn step(&mut self, eligible: bool, acted: bool, clock: f32) -> bool {
        let since = match self.since {
            Some(since) => since,
            None if eligible => *self.since.insert(clock),
            None => return false,
        };
        self.done |= !eligible || acted || clock - since >= REMINDER_SECONDS;
        self.shown = !self.done;
        self.shown
    }

    pub fn shown(&self) -> bool {
        self.shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reminder_shows_once_until_the_first_action_or_six_seconds() {
        let mut reminder = ButtonReminder::default();
        assert!(!reminder.step(false, false, 1.0));
        assert!(reminder.step(true, false, 2.0));
        assert!(reminder.step(true, false, 7.9));
        assert!(!reminder.step(true, false, 8.0));
        assert!(!reminder.step(true, false, 9.0));

        let mut acting = ButtonReminder::default();
        assert!(acting.step(true, false, 0.0));
        assert!(!acting.step(true, true, 1.0));
        assert!(!acting.step(true, false, 1.1));

        let mut passed = ButtonReminder::default();
        assert!(passed.step(true, false, 0.0));
        assert!(!passed.step(false, false, 1.0));
        assert!(!passed.step(true, false, 2.0));
    }
}
