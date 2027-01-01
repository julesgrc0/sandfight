pub const ARM_HOLD_SECONDS: f32 = 0.5;
pub const ARM_RING_SHOWN_SECONDS: f32 = 0.12;
const ARM_HOLD_SLACK: f32 = 1e-4;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum ArmPress {
    #[default]
    Free,
    Touching,
    Holding {
        finger: i32,
        seconds: f32,
    },
    Spent,
}

#[derive(Clone, Copy, Debug)]
pub struct ArmSample {
    pub shown: bool,
    pub fine: bool,
    pub sights_only: bool,
    pub finger: Option<i32>,
    pub seconds: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ArmOutcome {
    pub weapon: bool,
    pub hint: bool,
    pub fine: bool,
    pub ring: Option<f32>,
    pub dark: bool,
    pub toggled: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ArmHold {
    press: ArmPress,
    fine: bool,
}

impl ArmHold {
    pub fn step(&mut self, sample: ArmSample, present: impl Fn(i32) -> bool) -> ArmOutcome {
        if !sample.shown {
            *self = ArmHold::default();
            return ArmOutcome::default();
        }
        let mut outcome = ArmOutcome::default();
        self.press = match (self.press, sample.finger) {
            (ArmPress::Free, Some(finger)) if sample.fine => ArmPress::Holding {
                finger,
                seconds: 0.0,
            },
            (ArmPress::Free | ArmPress::Touching, Some(_)) => {
                outcome.weapon = true;
                ArmPress::Touching
            }
            (ArmPress::Holding { finger, seconds }, Some(_)) => {
                let seconds = seconds + sample.seconds;
                if sample.fine && seconds >= ARM_HOLD_SECONDS - ARM_HOLD_SLACK {
                    self.fine = !self.fine;
                    outcome.toggled = true;
                    ArmPress::Spent
                } else {
                    ArmPress::Holding { finger, seconds }
                }
            }
            (ArmPress::Holding { finger, .. }, None) => {
                if !present(finger) {
                    outcome.hint = sample.sights_only;
                    outcome.weapon = !sample.sights_only;
                }
                ArmPress::Free
            }
            (ArmPress::Spent, Some(_)) => ArmPress::Spent,
            (ArmPress::Free | ArmPress::Touching | ArmPress::Spent, None) => ArmPress::Free,
        };
        outcome.fine = self.fine;
        outcome.ring = self.ring(sample.fine);
        outcome.dark = match self.press {
            ArmPress::Holding { .. } => true,
            ArmPress::Spent => !self.fine,
            ArmPress::Free | ArmPress::Touching => false,
        };
        outcome
    }

    fn ring(&self, possible: bool) -> Option<f32> {
        match self.press {
            ArmPress::Holding { seconds, .. } if possible && seconds >= ARM_RING_SHOWN_SECONDS => {
                let filled = (seconds / ARM_HOLD_SECONDS).min(1.0);
                Some(if self.fine { 1.0 - filled } else { filled })
            }
            _ => self.fine.then_some(1.0),
        }
    }
}
