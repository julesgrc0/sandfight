use super::{AIM_AND_FIRE, PLAIN, entry, spot, step, target};
use crate::tutorial::level::Subject;
use crate::tutorial::mission::Goal;
use crate::tutorial::mission::Mission;
use crate::vehicle::VehicleKind;

pub(super) static VEHICLES: [(Subject, [Mission; 3]); 2] = [
    entry(Mission {
        subject: Subject::Vehicle(VehicleKind::Tank),
        title: "Char",
        steps: &[step("Cribler la cible", Goal::Destroy, AIM_AND_FIRE)],
        others: &[target(340, 0, 15)],
        vehicle: Some((VehicleKind::Tank, spot(240, 0))),
        ..PLAIN
    }),
    entry(Mission {
        subject: Subject::Vehicle(VehicleKind::Helicopter),
        title: "Hélicoptère",
        steps: &[step("Cribler la cible", Goal::Destroy, AIM_AND_FIRE)],
        others: &[target(340, 0, 15)],
        vehicle: Some((VehicleKind::Helicopter, spot(225, 0))),
        ..PLAIN
    }),
];
