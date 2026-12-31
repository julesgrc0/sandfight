use super::{AIM_AND_FIRE, PLAIN, area, bedrock, hole, levels, rock, seconds, shots, step, target};
use crate::tutorial::level::Subject;
use crate::tutorial::mission::{Goal, Mission, Step, Tip};
use crate::weapon::WeaponKind;

const GUIDED: &[Tip] = &[Tip::Point, Tip::Aim, Tip::Fire];
const HIDDEN: &[Step] = &[step(
    "Toucher les deux cibles cachées",
    Goal::Destroy,
    AIM_AND_FIRE,
)];
const THREE: &[Step] = &[step(
    "Toucher les trois cibles",
    Goal::Destroy,
    AIM_AND_FIRE,
)];

const ROCKET: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Rocket),
    title: "Tir en cloche",
    steps: &[step("Toucher les deux cibles", Goal::Destroy, AIM_AND_FIRE)],
    others: &[target(338, 0, 15), target(416, 0, 15)],
    relief: &[(395, 130), (415, 108), (455, 108), (475, 130)],
    par: shots(2),
    ..PLAIN
};

const RIFLE: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Rifle),
    title: "Deux balles",
    steps: &[step("Abattre les deux cibles", Goal::Destroy, AIM_AND_FIRE)],
    others: &[target(322, 0, 8), target(340, 0, 8)],
    blocks: &[rock(338, 120, 346, 131)],
    par: shots(2),
    ..PLAIN
};

const MACHINE_GUN: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::MachineGun),
    title: "Rafale",
    steps: &[step(
        "Maintenir le tir pour cribler la cible",
        Goal::Destroy,
        AIM_AND_FIRE,
    )],
    others: &[target(330, 0, 20)],
    par: shots(1),
    ..PLAIN
};

const SALVO: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::GrenadeLauncher),
    ..PLAIN
};

const HOMING: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::HomingMissile),
    title: "Tête chercheuse",
    steps: &[step(
        "Contourner le mur avec le missile",
        Goal::Destroy,
        GUIDED,
    )],
    landmark: area(352, 76, 364, 130),
    others: &[target(400, 0, 30)],
    blocks: &[rock(352, 76, 364, 130)],
    par: shots(1),
    ..PLAIN
};

const XRAY: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::XRay),
    title: "À travers la roche",
    steps: HIDDEN,
    others: &[target(322, 134, 30), target(356, 146, 30)],
    blocks: &[hole(315, 132, 335, 144), hole(349, 144, 369, 156)],
    par: shots(1),
    ..PLAIN
};

pub(super) static SHOTS: [(Subject, [Mission; 3]); 6] = [
    levels(
        ROCKET,
        Mission {
            landmark: area(315, 70, 434, 130),
            others: &[target(420, 0, 5)],
            relief: &[(0, 130), (315, 130), (330, 112), (345, 112), (360, 130)],
            blocks: &[rock(428, 70, 434, 131)],
            steps: &[step("Cribler la cible", Goal::Destroy, AIM_AND_FIRE)],
            par: shots(1),
            ..ROCKET
        },
        Mission {
            wind: 6,
            ammo: 3,
            others: &[target(370, 0, 20), target(420, 0, 20)],
            relief: &[(0, 130)],
            par: shots(2),
            ..ROCKET
        },
    ),
    levels(
        RIFLE,
        Mission {
            others: &[target(345, 0, 8), target(320, 0, 8)],
            blocks: &[rock(343, 112, 351, 131), rock(318, 92, 326, 95)],
            par: shots(2),
            ..RIFLE
        },
        Mission {
            ammo: 2,
            steps: THREE,
            landmark: area(352, 72, 430, 130),
            others: &[target(330, 0, 8), target(358, 70, 8), target(416, 0, 8)],
            blocks: &[
                rock(357, 86, 368, 89),
                rock(396, 72, 401, 131),
                hole(396, 101, 401, 109),
                rock(410, 106, 430, 131),
            ],
            par: shots(3),
            ..RIFLE
        },
    ),
    levels(
        MACHINE_GUN,
        Mission {
            ammo: 2,
            others: &[target(360, 0, 24)],
            blocks: &[bedrock(354, 126, 358, 131)],
            par: shots(2),
            ..MACHINE_GUN
        },
        Mission {
            ammo: 1,
            steps: &[step("Abattre les deux cibles", Goal::Destroy, AIM_AND_FIRE)],
            others: &[target(372, 0, 12), target(344, 70, 12)],
            blocks: &[rock(338, 80, 354, 83)],
            par: seconds(15),
            ..MACHINE_GUN
        },
    ),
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
                others: &[target(339, 0, 10), target(355, 0, 10), target(371, 0, 10)],
                par: shots(1),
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
                others: &[target(381, 0, 5), target(389, 0, 5)],
                relief: &[(0, 130), (320, 130), (335, 106), (350, 106), (365, 130)],
                par: shots(1),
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
                par: shots(2),
                ..SALVO
            },
        ],
    ),
    levels(
        HOMING,
        Mission {
            landmark: area(330, 52, 392, 130),
            others: &[target(420, 0, 30)],
            blocks: &[rock(330, 92, 340, 131), rock(380, 52, 392, 108)],
            par: shots(1),
            ..HOMING
        },
        Mission {
            ammo: 2,
            landmark: area(366, 110, 436, 166),
            others: &[target(420, 150, 30)],
            blocks: &[hole(366, 140, 432, 162), hole(366, 130, 396, 140)],
            par: shots(1),
            ..HOMING
        },
    ),
    levels(
        XRAY,
        Mission {
            steps: THREE,
            others: &[
                target(335, 139, 30),
                target(364, 150, 30),
                target(394, 161, 30),
            ],
            blocks: &[
                hole(328, 136, 348, 148),
                hole(357, 147, 377, 159),
                hole(387, 158, 407, 170),
            ],
            par: shots(1),
            ..XRAY
        },
        Mission {
            ammo: 1,
            others: &[target(368, 146, 30), target(398, 171, 30)],
            blocks: &[hole(362, 144, 380, 155), hole(392, 169, 410, 180)],
            par: seconds(15),
            ..XRAY
        },
    ),
];
