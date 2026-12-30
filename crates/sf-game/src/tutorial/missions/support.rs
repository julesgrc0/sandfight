use super::{
    APPROACH, FLAT, PLAIN, POINT, TRAVEL, area, guide, hole, levels, rock, seconds, shots, spot,
    step, target,
};
use crate::tutorial::level::Subject;
use crate::tutorial::mission::{Goal, Mission, Signal, Step, Tip};
use crate::weapon::WeaponKind;

const SHEEP_STEPS: &[Step] = &[step(
    "Exploser près de la cible",
    Goal::Destroy,
    &[Tip::Fire],
)];
const CLONE_STEPS: &[Step] = &[step(
    "Envoyer le clone au bout du tunnel",
    Goal::Destroy,
    &[Tip::Fire],
)];

const AIRSTRIKE: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Airstrike),
    landmark: area(345, 62, 365, 130),
    title: "Derrière la montagne",
    steps: &[step("Désigner les trois cibles", Goal::Destroy, POINT)],
    start: spot(287, 0),
    others: &[target(418, 0, 15), target(434, 0, 15), target(450, 0, 15)],
    relief: &[(305, 130), (345, 62), (365, 62), (405, 130)],
    par: shots(1),
    ..PLAIN
};

const NAPALM: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Napalm),
    title: "Terre brûlée",
    steps: &[step("Arroser les trois cibles", Goal::Destroy, POINT)],
    others: &[target(368, 0, 8), target(380, 0, 8), target(392, 0, 8)],
    par: shots(1),
    ..PLAIN
};

const ATOMIC: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::AtomicBomb),
    title: "Grand ménage",
    steps: &[step("Raser la forteresse", Goal::Destroy, POINT)],
    start: spot(298, 0),
    others: &[
        target(424, 116, 25),
        target(442, 92, 25),
        target(460, 116, 25),
    ],
    blocks: &[
        rock(414, 90, 420, 131),
        rock(466, 90, 472, 131),
        rock(414, 106, 472, 109),
        rock(434, 82, 438, 109),
        rock(448, 82, 452, 109),
    ],
    par: shots(1),
    ..PLAIN
};

const SHEEP: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Sheep),
    landmark: area(322, 92, 460, 129),
    title: "Le mouton",
    steps: SHEEP_STEPS,
    start: spot(302, 0),
    others: &[target(382, 118, 30)],
    relief: &[(321, 130), (322, 92), (472, 92), (478, 130)],
    blocks: &[hole(322, 117, 460, 129)],
    par: shots(1),
    ..PLAIN
};

const CLONE: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Clone),
    landmark: area(322, 92, 391, 129),
    title: "Colis piégé",
    steps: CLONE_STEPS,
    start: spot(302, 0),
    others: &[target(382, 118, 30)],
    relief: &[(321, 130), (322, 92), (430, 92), (450, 130)],
    blocks: &[hole(322, 117, 391, 129)],
    par: shots(1),
    ..PLAIN
};

const BUBBLE: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Bubble),
    title: "À l'abri",
    steps: &[step(
        "Poser la bulle et marcher sur la mine",
        Goal::See(Signal::ShieldHeld, Some(area(326, 122, 340, 131))),
        APPROACH,
    )],
    unhurt: true,
    start: spot(300, 0),
    others: &[guide(440, 0)],
    mines: &[spot(332, 129)],
    par: seconds(15),
    ..PLAIN
};

pub(super) static SUPPORT: [(Subject, [Mission; 3]); 6] = [
    levels(
        AIRSTRIKE,
        Mission {
            landmark: area(350, 104, 450, 140),
            others: &[target(388, 0, 25), target(408, 0, 25), target(428, 0, 25)],
            relief: &[
                (330, 130),
                (350, 104),
                (364, 104),
                (384, 140),
                (432, 140),
                (452, 104),
                (466, 104),
                (486, 130),
            ],
            par: shots(2),
            ..AIRSTRIKE
        },
        Mission {
            wind: 6,
            ammo: 1,
            others: &[target(412, 0, 15), target(424, 0, 15), target(436, 0, 15)],
            par: seconds(15),
            ..AIRSTRIKE
        },
    ),
    levels(
        NAPALM,
        Mission {
            landmark: area(330, 92, 420, 130),
            others: &[target(350, 0, 8), target(372, 0, 8), target(394, 0, 8)],
            relief: &[(330, 130), (415, 92), (460, 92)],
            par: shots(2),
            ..NAPALM
        },
        Mission {
            wind: -6,
            ammo: 1,
            landmark: area(330, 92, 420, 130),
            others: &[target(350, 0, 8), target(364, 0, 8), target(378, 0, 8)],
            relief: &[(330, 130), (415, 92), (460, 92)],
            par: seconds(15),
            ..NAPALM
        },
    ),
    levels(
        ATOMIC,
        Mission {
            start: spot(306, 0),
            others: &[
                target(424, 156, 25),
                target(442, 92, 25),
                target(460, 156, 25),
            ],
            landmark: area(414, 82, 472, 170),
            blocks: &[
                rock(414, 90, 420, 170),
                rock(466, 90, 472, 170),
                rock(414, 106, 472, 112),
                rock(414, 166, 472, 170),
                hole(421, 140, 465, 165),
                rock(414, 136, 472, 139),
                rock(434, 82, 438, 109),
                rock(448, 82, 452, 109),
            ],
            par: shots(2),
            ..ATOMIC
        },
        Mission {
            ammo: 1,
            unhurt: true,
            others: &[
                target(424, 116, 80),
                target(442, 92, 80),
                target(460, 116, 80),
            ],
            start: spot(394, 0),
            landmark: area(344, 90, 472, 130),
            blocks: &[
                rock(414, 90, 420, 131),
                rock(466, 90, 472, 131),
                rock(414, 106, 472, 109),
                rock(434, 82, 438, 109),
                rock(448, 82, 452, 109),
                rock(344, 104, 366, 112),
                rock(367, 104, 370, 118),
            ],
            par: seconds(15),
            ..ATOMIC
        },
    ),
    levels(
        SHEEP,
        Mission {
            landmark: area(322, 92, 430, 130),
            start: spot(302, 0),
            others: &[target(384, 0, 30)],
            relief: FLAT,
            blocks: &[rock(344, 122, 348, 131), rock(366, 122, 370, 131)],
            par: shots(1),
            ..SHEEP
        },
        Mission {
            ammo: 1,
            others: &[target(391, 118, 25), target(407, 118, 25)],
            par: seconds(15),
            ..SHEEP
        },
    ),
    levels(
        CLONE,
        Mission {
            landmark: area(322, 92, 440, 129),
            others: &[target(368, 118, 30)],
            relief: &[(321, 130), (322, 92), (442, 92), (450, 130)],
            blocks: &[hole(322, 117, 440, 129)],
            par: shots(1),
            ..CLONE
        },
        Mission {
            ammo: 1,
            landmark: area(300, 118, 430, 154),
            others: &[target(372, 142, 30)],
            relief: FLAT,
            blocks: &[hole(286, 130, 295, 153), hole(296, 142, 430, 153)],
            par: seconds(15),
            ..CLONE
        },
    ),
    levels(
        BUBBLE,
        Mission {
            steps: &[
                step(
                    "Poser la bulle et marcher sur la mine",
                    Goal::See(Signal::ShieldHeld, Some(area(312, 122, 326, 131))),
                    APPROACH,
                ),
                step(
                    "Rejoindre l'autre bord",
                    Goal::Reach(area(342, 112, 360, 131)),
                    TRAVEL,
                ),
            ],
            mines: &[spot(318, 129), spot(334, 129)],
            par: seconds(15),
            ..BUBBLE
        },
        Mission {
            ammo: 1,
            steps: &[
                step(
                    "Poser la bulle et marcher sur la mine",
                    Goal::See(Signal::ShieldHeld, Some(area(324, 122, 338, 131))),
                    APPROACH,
                ),
                step(
                    "Rejoindre l'autre bord",
                    Goal::Reach(area(378, 100, 396, 119)),
                    TRAVEL,
                ),
            ],
            landmark: area(300, 100, 396, 130),
            mines: &[spot(330, 129), spot(352, 129)],
            relief: &[(367, 130), (368, 120), (460, 120)],
            par: seconds(15),
            ..BUBBLE
        },
    ),
];
