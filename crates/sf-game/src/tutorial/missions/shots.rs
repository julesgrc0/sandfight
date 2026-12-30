use super::{AIM_AND_FIRE, PLAIN, area, entry, hole, rock, step, target};
use crate::tutorial::level::Subject;
use crate::tutorial::mission::Goal;
use crate::tutorial::mission::Mission;
use crate::tutorial::mission::Tip;
use crate::weapon::WeaponKind;

pub(super) static SHOTS: [(Subject, [Mission; 3]); 5] = [
    entry(Mission {
        subject: Subject::Weapon(WeaponKind::Rocket),
        title: "Tir en cloche",
        steps: &[step("Toucher les deux cibles", Goal::Destroy, AIM_AND_FIRE)],
        others: &[target(340, 0, 15), target(435, 0, 15)],
        relief: &[(395, 130), (415, 108), (455, 108), (475, 130)],
        ..PLAIN
    }),
    entry(Mission {
        subject: Subject::Weapon(WeaponKind::Rifle),
        title: "Deux balles",
        steps: &[step("Abattre les deux cibles", Goal::Destroy, AIM_AND_FIRE)],
        others: &[target(347, 0, 8), target(397, 0, 8)],
        blocks: &[rock(345, 112, 353, 131), rock(395, 92, 403, 131)],
        ..PLAIN
    }),
    entry(Mission {
        subject: Subject::Weapon(WeaponKind::MachineGun),
        title: "Rafale",
        steps: &[step("Cribler la cible", Goal::Destroy, AIM_AND_FIRE)],
        others: &[target(330, 0, 20)],
        ..PLAIN
    }),
    entry(Mission {
        subject: Subject::Weapon(WeaponKind::HomingMissile),
        landmark: area(352, 76, 364, 130),
        title: "Tête chercheuse",
        steps: &[step(
            "Contourner le mur avec le missile",
            Goal::Destroy,
            &[Tip::Point, Tip::Aim, Tip::Fire],
        )],
        others: &[target(400, 0, 30)],
        blocks: &[rock(352, 76, 364, 130)],
        ..PLAIN
    }),
    entry(Mission {
        subject: Subject::Weapon(WeaponKind::XRay),
        title: "À travers la roche",
        steps: &[step(
            "Toucher les deux cibles cachées",
            Goal::Destroy,
            AIM_AND_FIRE,
        )],
        others: &[target(356, 150, 30), target(393, 165, 30)],
        blocks: &[hole(346, 148, 370, 160), hole(383, 163, 407, 175)],
        ..PLAIN
    }),
];
