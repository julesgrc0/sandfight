use super::{APPROACH, PLAIN, THROW, area, hole, levels, rock, seconds, shots, spot, step, target};
use crate::tutorial::level::Subject;
use crate::tutorial::mission::{Actor, Goal, Mission, Role, Signal, Tip};
use crate::weapon::WeaponKind;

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
    hint: "Mèche à 3 secondes, viser à 50 degrés et lâcher à la moitié de la jauge",
    steps: &[step(
        "Lancer la grenade dans la fosse, sur la cible",
        Goal::Destroy,
        THROW,
    )],
    others: &[target(362, 0, 20)],
    relief: &[(345, 130), (346, 158), (378, 158), (379, 130)],
    par: shots(1),
    ..PLAIN
};

const FRAG: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::FragGrenade),
    title: "Éclats",
    hint: "Mèche à 1 seconde, viser à 15 degrés et lâcher aux deux tiers de la jauge",
    steps: &[step(
        "Toucher les trois cibles d'un seul éclatement",
        Goal::Destroy,
        THROW,
    )],
    others: &[target(350, 0, 8), target(375, 0, 8), target(400, 0, 8)],
    par: shots(1),
    ..PLAIN
};

const BLESSED: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::BlessedGrenade),
    title: "Bénédiction",
    hint: "Mèche à 3 secondes, viser à 15 degrés et lâcher aux deux tiers de la jauge",
    steps: &[step(
        "Balayer les trois cibles d'un seul coup",
        Goal::Destroy,
        THROW,
    )],
    others: &[target(364, 0, 8), target(380, 0, 8), target(396, 0, 8)],
    par: shots(1),
    ..PLAIN
};

const BANANA: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Banana),
    title: "Le régime",
    hint: "Mèche à 3 secondes, viser à 50 degrés et lâcher à la moitié de la jauge",
    steps: &[step(
        "Toucher les deux cibles avec un seul régime",
        Goal::Destroy,
        THROW,
    )],
    start: spot(292, 0),
    others: &[target(372, 0, 10), target(408, 0, 10)],
    par: shots(1),
    ..PLAIN
};

const DYNAMITE: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Dynamite),
    title: "Pose et cours",
    hint: "Avancer près de la cible, poser, puis reculer vers la gauche avant l'explosion",
    steps: &[step(
        "Poser la dynamite près de la cible, puis fuir",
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
    hint: "Poser la mine au début de la zone pointillée, puis reculer vers la gauche",
    steps: &[
        step(
            "Poser la mine dans la zone, sur la route du marcheur",
            Goal::See(Signal::MinePlaced, Some(area(352, 120, 410, 131))),
            APPROACH,
        ),
        step(
            "Reculer et attendre que le marcheur passe",
            Goal::Destroy,
            &[Tip::Move],
        ),
    ],
    start: spot(310, 0),
    others: &[walker(420, 20, 350)],
    par: shots(1),
    ..PLAIN
};

pub(super) static EXPLOSIVES: [(Subject, [Mission; 3]); 6] = [
    levels(
        GRENADE,
        Mission {
            title: "Trou étroit",
            hint: "Mèche à 3 secondes, viser à 35 degrés et lâcher à la moitié de la jauge",
            relief: &[(356, 130), (357, 158), (381, 158), (382, 130)],
            others: &[target(369, 0, 20)],
            par: shots(1),
            steps: &[step(
                "Glisser la grenade dans la fosse étroite",
                Goal::Destroy,
                THROW,
            )],
            ..GRENADE
        },
        Mission {
            title: "Sous le toit",
            hint: "Mèche à 3 secondes, viser à 65 degrés et lâcher aux trois quarts de la jauge",
            ammo: 2,
            relief: &[(0, 130)],
            landmark: area(350, 60, 398, 130),
            others: &[target(378, 112, 20)],
            blocks: &[rock(350, 104, 380, 108), rock(392, 60, 398, 131)],
            par: shots(1),
            steps: &[step("Rebondir sous le toit", Goal::Destroy, THROW)],
            ..GRENADE
        },
    ),
    levels(
        FRAG,
        Mission {
            title: "Deux étages",
            hint: "Mèche à 3 secondes, viser 5 degrés vers le bas et lâcher aux deux tiers de la jauge",
            start: spot(310, 0),
            others: &[target(350, 0, 8), target(374, 90, 8), target(400, 0, 8)],
            blocks: &[rock(366, 104, 384, 107)],
            par: shots(1),
            steps: &[step(
                "Toucher les cibles au sol et celle de l'étage",
                Goal::Destroy,
                THROW,
            )],
            ..FRAG
        },
        Mission {
            title: "Sous l'abri",
            hint: "Mèche à 1 seconde, viser à 10 degrés et lâcher aux deux tiers de la jauge",
            ammo: 1,
            landmark: area(350, 98, 400, 130),
            others: &[
                target(356, 112, 8),
                target(375, 112, 8),
                target(394, 112, 8),
            ],
            blocks: &[rock(350, 104, 400, 108)],
            par: seconds(15),
            steps: &[step("Glisser la grenade sous l'abri", Goal::Destroy, THROW)],
            ..FRAG
        },
    ),
    levels(
        BLESSED,
        Mission {
            title: "À bonne distance",
            hint: "Mèche à 1 seconde, viser à 65 degrés et lâcher aux trois quarts de la jauge",
            unhurt: true,
            steps: &[step(
                "Lancer par-dessus le mur sans se blesser",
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
            title: "La crypte",
            hint: "Mèche à 3 secondes, viser à 5 degrés et lâcher à pleine jauge",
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
            steps: &[step(
                "Remplir la crypte sans se blesser",
                Goal::Destroy,
                THROW,
            )],
            ..BLESSED
        },
    ),
    levels(
        BANANA,
        Mission {
            title: "Les marches",
            hint: "Mèche à 3 secondes, viser à 30 degrés et lâcher aux deux tiers de la jauge",
            steps: &[step(
                "Arroser les trois cibles étagées sur les marches",
                Goal::Destroy,
                THROW,
            )],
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
            title: "Des deux côtés",
            hint: "Mèche à 2 secondes, viser à 10 degrés et lâcher aux deux tiers de la jauge",
            ammo: 1,
            landmark: area(385, 96, 390, 130),
            start: spot(280, 0),
            others: &[target(358, 0, 10), target(400, 0, 10)],
            blocks: &[rock(385, 96, 390, 131)],
            par: seconds(15),
            steps: &[step(
                "Toucher les cibles des deux côtés du mur",
                Goal::Destroy,
                THROW,
            )],
            ..BANANA
        },
    ),
    levels(
        DYNAMITE,
        Mission {
            title: "Hors de la fosse",
            hint: "Descendre près de la cible, poser, puis fuir vers la gauche en sautant",
            others: &[target(345, 0, 40)],
            relief: &[(318, 130), (319, 138), (362, 138), (363, 130)],
            blocks: &[],
            start: spot(300, 0),
            par: shots(1),
            steps: &[step(
                "Poser la dynamite dans la fosse, puis sauter dehors",
                Goal::Destroy,
                APPROACH,
            )],
            ..DYNAMITE
        },
        Mission {
            title: "Au bout du couloir",
            hint: "Entrer dans le couloir, poser juste avant la cible, puis ressortir vers la gauche",
            ammo: 1,
            landmark: area(262, 104, 362, 130),
            others: &[target(346, 112, 40)],
            start: spot(280, 112),
            blocks: &[rock(262, 104, 362, 108), rock(356, 108, 362, 131)],
            par: seconds(15),
            steps: &[step(
                "Miner le couloir, puis ressortir",
                Goal::Destroy,
                APPROACH,
            )],
            ..DYNAMITE
        },
    ),
    levels(
        MINE,
        Mission {
            title: "Deux marcheurs",
            hint: "Miner le début de la zone, reculer, puis poser la seconde mine un peu plus loin",
            others: &[walker(410, 20, 350), walker(436, 20, 350)],
            par: shots(2),
            steps: &[
                step(
                    "Miner la zone, sur la route des marcheurs",
                    Goal::See(Signal::MinePlaced, Some(area(352, 120, 410, 131))),
                    APPROACH,
                ),
                step(
                    "Poser la seconde mine plus loin, puis reculer",
                    Goal::Destroy,
                    &[Tip::Move],
                ),
            ],
            ..MINE
        },
        Mission {
            title: "Une seule mine",
            hint: "Poser la mine un peu après le début de la zone, puis reculer vers la gauche",
            ammo: 1,
            others: &[walker(420, 26, 600)],
            par: seconds(15),
            steps: &[
                step(
                    "Placer l'unique mine dans la zone",
                    Goal::See(Signal::MinePlaced, Some(area(352, 120, 410, 131))),
                    APPROACH,
                ),
                step(
                    "Reculer et laisser venir le marcheur",
                    Goal::Destroy,
                    &[Tip::Move],
                ),
            ],
            ..MINE
        },
    ),
];
