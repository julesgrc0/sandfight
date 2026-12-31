use crate::aim_readout::{Sight, sight_of};
use crate::touch::{PadControl, PadLayout, PadPart};
use sf_game::tutorial::{Mission, Subject};
use sf_game::{Aiming, Facing, Game, VehicleKind};

pub const NOTE_SECONDS: f32 = 2.0;
pub const RULER_BARS: usize = 11;
const RULER_PITCH: i32 = 3;
const RULER_LENGTH: i32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FineMarks {
    pub sight: Sight,
    pub ruler: bool,
    pub note: bool,
}

#[derive(Default)]
pub struct FineAim {
    held: bool,
    noted: Option<f32>,
}

impl FineAim {
    pub fn observe(&mut self, held: bool, aimed: bool, clock: f32) {
        self.held = held && aimed;
        if self.held && self.noted.is_none() {
            self.noted = Some(clock);
        }
    }

    pub fn marks(&self, game: &Game, local_turn: bool, clock: f32) -> Option<FineMarks> {
        let note = self.noted.is_some_and(|at| clock - at < NOTE_SECONDS);
        if !local_turn || !(self.held || note) {
            return None;
        }
        Some(FineMarks {
            sight: sight_of(game)?,
            ruler: self.held,
            note,
        })
    }
}

pub fn ruler(
    sight: &Sight,
    centre: (f32, f32),
    reach: f32,
    scale: i32,
) -> [[(f32, f32); 2]; RULER_BARS] {
    let angle = (sight.degrees as f32).to_radians();
    let side = match sight.facing {
        Facing::Right => 1.0,
        Facing::Left => -1.0,
    };
    let out = (side * angle.cos(), -angle.sin());
    let along = (-out.1, out.0);
    let base = (centre.0 + out.0 * reach, centre.1 + out.1 * reach);
    let middle = RULER_BARS / 2;
    std::array::from_fn(|index| {
        let step = (index as i32 - middle as i32) * RULER_PITCH * scale;
        let start = (
            base.0 + along.0 * step as f32,
            base.1 + along.1 * step as f32,
        );
        let long = 1 + i32::from(index == middle);
        let length = (long * RULER_LENGTH * scale) as f32;
        [start, (start.0 + out.0 * length, start.1 + out.1 * length)]
    })
}

pub fn hide_unaimed_fine_aim(pad: &mut PadLayout, mission: &Mission) {
    let weapon_aims = matches!(
        mission.weapon().spec().aiming,
        Aiming::Angle | Aiming::AngleAndPower | Aiming::TargetAndPower
    );
    let aims = match mission.subject {
        Subject::Vehicle(kind) => kind == VehicleKind::Tank,
        Subject::Weapon(_) => weapon_aims || mission.swaps_weapons(),
    };
    if !aims {
        let precise = PadPart::Button(PadControl::L2);
        pad.shown = pad.shown.without(precise);
        pad.idle = pad.idle.without(precise);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_game::game_in_action;
    use crate::touch::{PadParts, pad_layout};
    use sf_game::tutorial::{Level, Subject};
    use sf_game::{VehicleKind, WeaponKind};

    const PRECISE: PadPart = PadPart::Button(PadControl::L2);

    fn noted(fine: &FineAim, game: &Game, clock: f32) -> bool {
        fine.marks(game, true, clock)
            .is_some_and(|marks| marks.note)
    }

    #[test]
    fn fine_aim_says_what_it_does_once() {
        let game = game_in_action();
        let mut fine = FineAim::default();
        fine.observe(true, false, 1.0);
        assert!(!noted(&fine, &game, 1.0));
        fine.observe(true, true, 10.0);
        assert!(noted(&fine, &game, 10.0));
        fine.observe(false, true, 10.5);
        assert!(noted(&fine, &game, 11.9));
        assert!(!noted(&fine, &game, 10.0 + NOTE_SECONDS));
        fine.observe(true, true, 20.0);
        assert!(!noted(&fine, &game, 20.0));
    }

    #[test]
    fn fine_aim_keeps_the_angle_in_sight() {
        let game = game_in_action();
        let mut fine = FineAim::default();
        assert_eq!(fine.marks(&game, true, 0.0), None);
        fine.observe(true, true, 0.0);
        let marks = fine.marks(&game, true, 100.0).expect("marks");
        let unit = game.active_unit().expect("unit");
        assert!(marks.ruler);
        assert_eq!(
            marks.sight.degrees,
            game.units()[usize::from(unit)].aim_degrees
        );
        assert_eq!(fine.marks(&game, false, 100.0), None);
        fine.observe(false, true, 100.0);
        assert_eq!(fine.marks(&game, true, 100.0), None);
    }

    #[test]
    fn the_fine_ruler_has_five_degrees_a_side_and_a_long_middle() {
        let sight = Sight {
            from: sf_core::IVec2 { x: 0, y: 0 },
            degrees: 0,
            facing: sf_game::Facing::Right,
        };
        let length = |[a, b]: [(f32, f32); 2]| (b.0 - a.0).hypot(b.1 - a.1);
        let bars = ruler(&sight, (100.0, 100.0), 20.0, 2);
        assert_eq!(bars.len(), 11);
        for (index, bar) in bars.into_iter().enumerate() {
            let wanted = if index == 5 { 12.0 } else { 6.0 };
            assert_eq!(length(bar), wanted, "{index}");
            assert_eq!(bar[0], (120.0, 70.0 + 6.0 * index as f32), "{index}");
        }
    }

    #[test]
    fn fine_aim_is_hidden_when_nothing_is_aimed() {
        let shown = |subject| {
            let mut pad = pad_layout((844, 390), 0, 0);
            pad.shown.insert(PRECISE);
            pad.idle = PadParts::default();
            pad.idle.insert(PRECISE);
            hide_unaimed_fine_aim(&mut pad, Mission::of(subject, Level::Easy));
            (pad.shown.contains(PRECISE), pad.idle.contains(PRECISE))
        };
        for weapon in [WeaponKind::Fist, WeaponKind::TimePill, WeaponKind::Turret] {
            assert_eq!(shown(Subject::Weapon(weapon)), (false, false), "{weapon:?}");
        }
        for subject in [
            Subject::Weapon(WeaponKind::Rocket),
            Subject::Vehicle(VehicleKind::Tank),
        ] {
            assert_eq!(shown(subject), (true, true), "{subject:?}");
        }
    }
}
