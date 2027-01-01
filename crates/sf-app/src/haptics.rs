use crate::touch::TouchFrame;
use sf_game::GameEvent;

const AUTO_FIRE_SECONDS: f64 = 0.12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Buzz {
    Press,
    Toggle,
    Shot,
    Hurt,
    Blast,
}

#[derive(Clone, Copy)]
pub struct Hearing {
    pub enabled: bool,
    pub pad_shown: bool,
    pub watching: bool,
    pub hurried: bool,
}

#[derive(Default)]
pub struct Haptics {
    pending: Option<Buzz>,
    playing: Option<(Buzz, f64)>,
    shot_at: Option<f64>,
}

impl Buzz {
    pub fn millis(self) -> u16 {
        match self {
            Buzz::Press => 10,
            Buzz::Toggle => 30,
            Buzz::Shot => 25,
            Buzz::Hurt => 60,
            Buzz::Blast => 120,
        }
    }
}

impl Hearing {
    pub fn allows(self) -> bool {
        self.enabled && self.pad_shown && !self.watching && !self.hurried
    }
}

pub fn event_buzz(event: &GameEvent, own_turn: bool, owns: impl Fn(u8) -> bool) -> Option<Buzz> {
    match *event {
        GameEvent::WeaponFired { .. } | GameEvent::VehicleFired { .. } => {
            own_turn.then_some(Buzz::Shot)
        }
        GameEvent::UnitDamaged { unit, amount, .. } => {
            (amount > 0 && owns(unit)).then_some(Buzz::Hurt)
        }
        GameEvent::UnitDied { unit, .. } => owns(unit).then_some(Buzz::Blast),
        GameEvent::AtomicImpact { .. } => Some(Buzz::Blast),
        _ => None,
    }
}

impl Haptics {
    pub fn note(&mut self, buzz: Option<Buzz>) {
        self.pending = self.pending.max(buzz);
    }

    pub fn note_touch(&mut self, frame: &TouchFrame) {
        self.note(frame.tapped.then_some(Buzz::Press));
        self.note(frame.toggled.then_some(Buzz::Toggle));
    }

    pub fn emit(&mut self, now: f64, allowed: bool) -> Option<Buzz> {
        let buzz = self.pending.take().filter(|_| allowed)?;
        let outweighed = self
            .playing
            .is_some_and(|(playing, until)| now < until && buzz < playing);
        let rattling = buzz == Buzz::Shot
            && self
                .shot_at
                .is_some_and(|fired| now - fired < AUTO_FIRE_SECONDS);
        if outweighed || rattling {
            return None;
        }
        if buzz == Buzz::Shot {
            self.shot_at = Some(now);
        }
        self.playing = Some((buzz, now + f64::from(buzz.millis()) / 1000.0));
        Some(buzz)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_game::WeaponKind;

    const LOUD: Hearing = Hearing {
        enabled: true,
        pad_shown: true,
        watching: false,
        hurried: false,
    };

    fn fired() -> GameEvent {
        GameEvent::WeaponFired {
            unit: 0,
            weapon: WeaponKind::MachineGun,
        }
    }

    fn emitted(haptics: &mut Haptics, buzz: Buzz, now: f64) -> Option<Buzz> {
        haptics.note(Some(buzz));
        haptics.emit(now, true)
    }

    #[test]
    fn each_buzz_has_its_length_and_rank() {
        let table = [
            (Buzz::Press, 10),
            (Buzz::Toggle, 30),
            (Buzz::Shot, 25),
            (Buzz::Hurt, 60),
            (Buzz::Blast, 120),
        ];
        for (buzz, millis) in table {
            assert_eq!(buzz.millis(), millis, "{buzz:?}");
        }
        assert!(table.windows(2).all(|pair| pair[0].0 < pair[1].0));
    }

    #[test]
    fn a_frame_gives_only_its_strongest_buzz() {
        let mut haptics = Haptics::default();
        haptics.note(Some(Buzz::Press));
        haptics.note(Some(Buzz::Hurt));
        haptics.note(None);
        haptics.note(Some(Buzz::Shot));
        assert_eq!(haptics.emit(1.0, true), Some(Buzz::Hurt));
        assert_eq!(haptics.emit(1.0, true), None);
    }

    #[test]
    fn a_weaker_buzz_waits_for_the_playing_one_to_end() {
        let mut haptics = Haptics::default();
        assert_eq!(emitted(&mut haptics, Buzz::Hurt, 1.0), Some(Buzz::Hurt));
        assert_eq!(emitted(&mut haptics, Buzz::Press, 1.05), None);
        assert_eq!(emitted(&mut haptics, Buzz::Blast, 1.05), Some(Buzz::Blast));
        assert_eq!(emitted(&mut haptics, Buzz::Press, 1.16), None);
        assert_eq!(emitted(&mut haptics, Buzz::Press, 1.18), Some(Buzz::Press));
    }

    #[test]
    fn automatic_fire_buzzes_once_per_cadence() {
        let mut haptics = Haptics::default();
        let heard: Vec<u32> = (0..30)
            .filter(|frame| {
                let now = f64::from(*frame) / 60.0;
                emitted(&mut haptics, Buzz::Shot, now).is_some()
            })
            .collect();
        assert_eq!(heard, [0, 8, 16, 24]);
    }

    #[test]
    fn silence_drops_the_buzz_for_good() {
        let silent = [
            Hearing {
                enabled: false,
                ..LOUD
            },
            Hearing {
                pad_shown: false,
                ..LOUD
            },
            Hearing {
                watching: true,
                ..LOUD
            },
            Hearing {
                hurried: true,
                ..LOUD
            },
        ];
        assert!(LOUD.allows());
        for hearing in silent {
            let mut haptics = Haptics::default();
            haptics.note(Some(Buzz::Blast));
            assert_eq!(haptics.emit(1.0, hearing.allows()), None);
            assert_eq!(haptics.emit(1.1, true), None);
        }
    }

    #[test]
    fn bots_neither_shoot_nor_suffer_in_the_hand() {
        let mine = |unit| unit == 0;
        let hurt = |unit, amount| GameEvent::UnitDamaged {
            unit,
            amount,
            by: None,
        };
        let died = |unit| GameEvent::UnitDied { unit, by: None };
        let vehicle = GameEvent::VehicleFired {
            vehicle: 0,
            unit: 0,
        };
        assert_eq!(event_buzz(&fired(), true, mine), Some(Buzz::Shot));
        assert_eq!(event_buzz(&vehicle, true, mine), Some(Buzz::Shot));
        assert_eq!(event_buzz(&fired(), false, mine), None);
        assert_eq!(event_buzz(&hurt(0, 4), false, mine), Some(Buzz::Hurt));
        assert_eq!(event_buzz(&hurt(1, 4), true, mine), None);
        assert_eq!(event_buzz(&hurt(0, 0), true, mine), None);
        assert_eq!(event_buzz(&died(0), false, mine), Some(Buzz::Blast));
        assert_eq!(event_buzz(&died(1), true, mine), None);
        let atomic = GameEvent::AtomicImpact { x: 1, y: 1 };
        assert_eq!(event_buzz(&atomic, false, mine), Some(Buzz::Blast));
    }

    #[test]
    fn a_touch_buzzes_for_a_press_and_for_a_toggle() {
        let frame = |tapped, toggled| TouchFrame {
            tapped,
            toggled,
            ..TouchFrame::default()
        };
        for (touch, expected) in [
            (frame(false, false), None),
            (frame(true, false), Some(Buzz::Press)),
            (frame(false, true), Some(Buzz::Toggle)),
            (frame(true, true), Some(Buzz::Toggle)),
        ] {
            let mut haptics = Haptics::default();
            haptics.note_touch(&touch);
            assert_eq!(haptics.emit(1.0, true), expected);
        }
    }
}
