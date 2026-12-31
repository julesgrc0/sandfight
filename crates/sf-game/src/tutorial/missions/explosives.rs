use super::{APPROACH, PLAIN, THROW, area, hole, levels, rock, seconds, shots, spot, step, target};
use crate::tutorial::level::Subject;
use crate::tutorial::mission::{Actor, Goal, Mission, Role, Signal, Step, Tip};
use crate::weapon::WeaponKind;

const TRAP: &[Step] = &[
    step(
        "Poser une mine sur son chemin",
        Goal::See(Signal::MinePlaced, Some(area(352, 120, 410, 131))),
        APPROACH,
    ),
    step("Laisser venir la cible", Goal::Destroy, &[Tip::Move]),
];

const fn walker(x: i32, hp: i32, ticks: u32) -> Actor {
    Actor {
        spot: spot(x, 0),
        hp,
        role: Role::Walker { ticks },
    }
}

const GRENADE: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Grenade),
    title: "Au fond du trou",
    steps: &[step("Lancer la grenade dans le trou", Goal::Destroy, THROW)],
    others: &[target(362, 0, 20)],
    relief: &[(345, 130), (346, 158), (378, 158), (379, 130)],
    par: shots(1),
    ..PLAIN
};

const FRAG: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::FragGrenade),
    title: "Éclats",
    steps: &[step("Toucher les trois cibles", Goal::Destroy, THROW)],
    others: &[target(350, 0, 8), target(375, 0, 8), target(400, 0, 8)],
    par: shots(1),
    ..PLAIN
};

const BLESSED: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::BlessedGrenade),
    title: "Bénédiction",
    steps: &[step("Balayer les trois cibles", Goal::Destroy, THROW)],
    others: &[target(364, 0, 8), target(380, 0, 8), target(396, 0, 8)],
    par: shots(1),
    ..PLAIN
};

const BANANA: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Banana),
    title: "Le régime",
    steps: &[step("Toucher les deux cibles", Goal::Destroy, THROW)],
    start: spot(292, 0),
    others: &[target(372, 0, 10), target(408, 0, 10)],
    par: shots(1),
    ..PLAIN
};

const DYNAMITE: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Dynamite),
    title: "Pose et cours",
    steps: &[step(
        "Détruire la cible sans se blesser",
        Goal::Destroy,
        APPROACH,
    )],
    unhurt: true,
    others: &[target(337, 0, 40)],
    blocks: &[rock(346, 112, 353, 131)],
    par: shots(1),
    ..PLAIN
};

const MINE: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Mine),
    title: "Le piège",
    steps: TRAP,
    start: spot(310, 0),
    others: &[walker(420, 20, 350)],
    par: shots(1),
    ..PLAIN
};

pub(super) static EXPLOSIVES: [(Subject, [Mission; 3]); 6] = [
    levels(
        GRENADE,
        Mission {
            relief: &[(356, 130), (357, 158), (381, 158), (382, 130)],
            others: &[target(369, 0, 20)],
            par: shots(1),
            ..GRENADE
        },
        Mission {
            ammo: 2,
            relief: &[(0, 130)],
            landmark: area(350, 60, 398, 130),
            others: &[target(366, 0, 20)],
            blocks: &[rock(350, 104, 380, 108), rock(392, 60, 398, 131)],
            par: shots(1),
            ..GRENADE
        },
    ),
    levels(
        FRAG,
        Mission {
            start: spot(310, 0),
            others: &[target(350, 0, 8), target(374, 90, 8), target(400, 0, 8)],
            blocks: &[rock(366, 104, 384, 107)],
            par: shots(1),
            ..FRAG
        },
        Mission {
            ammo: 1,
            landmark: area(340, 100, 410, 130),
            blocks: &[rock(340, 106, 410, 110)],
            par: seconds(15),
            ..FRAG
        },
    ),
    levels(
        BLESSED,
        Mission {
            unhurt: true,
            steps: &[step(
                "Détruire la cible sans se blesser",
                Goal::Destroy,
                THROW,
            )],
            landmark: area(350, 100, 356, 130),
            others: &[target(392, 0, 40)],
            blocks: &[rock(350, 100, 356, 131)],
            par: shots(1),
            ..BLESSED
        },
        Mission {
            unhurt: true,
            ammo: 1,
            landmark: area(360, 130, 430, 168),
            others: &[
                target(368, 150, 15),
                target(384, 150, 15),
                target(400, 150, 15),
            ],
            blocks: &[hole(354, 144, 428, 164), hole(354, 130, 372, 144)],
            par: seconds(15),
            ..BLESSED
        },
    ),
    levels(
        BANANA,
        Mission {
            steps: &[step("Toucher les trois cibles", Goal::Destroy, THROW)],
            start: spot(300, 0),
            others: &[target(352, 0, 10), target(380, 0, 10), target(410, 0, 10)],
            relief: &[
                (366, 130),
                (367, 118),
                (394, 118),
                (395, 106),
                (430, 106),
                (431, 130),
            ],
            par: shots(1),
            ..BANANA
        },
        Mission {
            ammo: 1,
            landmark: area(385, 96, 390, 130),
            start: spot(280, 0),
            others: &[target(358, 0, 10), target(400, 0, 10)],
            blocks: &[rock(385, 96, 390, 131)],
            par: seconds(15),
            ..BANANA
        },
    ),
    levels(
        DYNAMITE,
        Mission {
            others: &[target(345, 0, 40)],
            relief: &[(318, 130), (319, 138), (362, 138), (363, 130)],
            blocks: &[],
            start: spot(300, 0),
            par: shots(1),
            ..DYNAMITE
        },
        Mission {
            ammo: 1,
            landmark: area(262, 104, 362, 130),
            others: &[target(346, 0, 40)],
            blocks: &[rock(262, 104, 362, 108), rock(356, 108, 362, 131)],
            par: seconds(15),
            ..DYNAMITE
        },
    ),
    levels(
        MINE,
        Mission {
            others: &[walker(410, 20, 350), walker(436, 20, 350)],
            par: shots(2),
            ..MINE
        },
        Mission {
            ammo: 1,
            others: &[walker(420, 26, 600)],
            par: seconds(15),
            ..MINE
        },
    ),
];
