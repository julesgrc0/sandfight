use super::{AIM_AND_FIRE, PLAIN, area, entry, hole, rock, step, target};
use crate::tutorial::level::Subject;
use crate::tutorial::mission::Goal;
use crate::tutorial::mission::Mission;
use crate::tutorial::mission::Tip;
use crate::weapon::WeaponKind;

const SALVO: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::GrenadeLauncher),
    ..PLAIN
};

pub(super) static SHOTS: [(Subject, [Mission; 3]); 6] = [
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
        steps: &[step(
            "Maintenir le tir pour cribler la cible",
            Goal::Destroy,
            AIM_AND_FIRE,
        )],
        others: &[target(330, 0, 20)],
        ..PLAIN
    }),
    (
        Subject::Weapon(WeaponKind::GrenadeLauncher),
        [
            Mission {
                title: "Grêle",
                steps: &[step(
                    "Toucher les trois cibles groupées",
                    Goal::Destroy,
                    AIM_AND_FIRE,
                )],
                others: &[target(365, 0, 10), target(385, 0, 10), target(405, 0, 10)],
                ..SALVO
            },
            Mission {
                title: "Derrière la butte",
                steps: &[step(
                    "Arroser les cibles derrière la butte",
                    Goal::Destroy,
                    AIM_AND_FIRE,
                )],
                ammo: 3,
                others: &[target(375, 0, 10), target(395, 0, 10), target(415, 0, 10)],
                relief: &[(0, 130), (320, 130), (335, 106), (350, 106), (365, 130)],
                ..SALVO
            },
            Mission {
                title: "Averse dispersée",
                steps: &[step(
                    "Abattre les trois cibles dispersées",
                    Goal::Destroy,
                    AIM_AND_FIRE,
                )],
                ammo: 2,
                wind: -6,
                others: &[target(345, 0, 10), target(385, 0, 10), target(425, 0, 10)],
                ..SALVO
            },
        ],
    ),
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
