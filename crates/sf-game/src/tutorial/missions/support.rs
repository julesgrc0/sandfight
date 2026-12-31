use super::{
    APPROACH, FLAT, PLAIN, POINT, TRAVEL, area, guide, hole, levels, rock, seconds, shots, spot,
    step, target,
};
use crate::tutorial::level::Subject;
use crate::tutorial::mission::{Goal, Mission, Signal, Tip};
use crate::weapon::WeaponKind;

const AIRSTRIKE: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Airstrike),
    landmark: area(345, 62, 365, 130),
    title: "Derrière la montagne",
    hint: "Désigner la cible du milieu : une frappe couvre les trois",
    steps: &[step(
        "Désigner les trois cibles derrière la montagne",
        Goal::Destroy,
        POINT,
    )],
    start: spot(287, 0),
    others: &[target(414, 0, 8), target(430, 0, 8), target(446, 0, 8)],
    relief: &[(305, 130), (345, 62), (365, 62), (405, 130)],
    par: shots(1),
    ..PLAIN
};

const NAPALM: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Napalm),
    title: "Terre brûlée",
    hint: "Désigner la cible du milieu : le feu couvre les trois",
    steps: &[step(
        "Arroser les trois cibles de napalm",
        Goal::Destroy,
        POINT,
    )],
    others: &[target(368, 0, 8), target(380, 0, 8), target(392, 0, 8)],
    par: shots(1),
    ..PLAIN
};

const ATOMIC: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::AtomicBomb),
    title: "Grand ménage",
    hint: "Désigner la cible de gauche : le souffle emporte toute la forteresse",
    steps: &[step(
        "Raser la forteresse d'une seule bombe",
        Goal::Destroy,
        POINT,
    )],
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
    hint: "Lâcher le mouton, puis le faire exploser quand il arrive à hauteur de la cible",
    steps: &[step(
        "Faire exploser le mouton près de la cible",
        Goal::Destroy,
        &[Tip::Fire],
    )],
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
    hint: "Maintenir le tir jusqu'à 95 % de la jauge, puis relâcher",
    steps: &[step(
        "Envoyer le clone au bout du tunnel, sur la cible",
        Goal::Destroy,
        &[Tip::Fire],
    )],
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
    hint: "Activer la bulle sur place, puis avancer vers la droite jusqu'à la mine",
    steps: &[step(
        "Se protéger d'une bulle, puis marcher sur la mine",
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
            title: "Dans la cuvette",
            hint: "Appeler sur la cible de gauche, puis au tour suivant un peu avant celle de droite",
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
            steps: &[step(
                "Désigner les cibles au fond de la cuvette",
                Goal::Destroy,
                POINT,
            )],
            ..AIRSTRIKE
        },
        Mission {
            title: "Un seul passage",
            hint: "Appeler entre les deux premières cibles : le vent pousse les bombes à droite",
            wind: 6,
            ammo: 1,
            others: &[target(412, 0, 15), target(424, 0, 15), target(436, 0, 15)],
            par: seconds(15),
            steps: &[step(
                "Frapper les trois cibles malgré le vent",
                Goal::Destroy,
                POINT,
            )],
            ..AIRSTRIKE
        },
    ),
    levels(
        NAPALM,
        Mission {
            title: "La pente",
            hint: "Appeler un peu avant la première cible, puis entre les deux cibles les plus hautes",
            landmark: area(330, 92, 420, 130),
            others: &[target(350, 0, 8), target(372, 0, 8), target(394, 0, 8)],
            relief: &[(330, 130), (415, 92), (460, 92)],
            par: shots(2),
            steps: &[step(
                "Arroser les cibles de la pente en deux appels",
                Goal::Destroy,
                POINT,
            )],
            ..NAPALM
        },
        Mission {
            title: "Face au vent",
            hint: "Appeler entre les deux dernières cibles : le vent ramène le feu vers la gauche",
            wind: -6,
            ammo: 1,
            landmark: area(330, 92, 420, 130),
            others: &[target(350, 0, 8), target(364, 0, 8), target(378, 0, 8)],
            relief: &[(330, 130), (415, 92), (460, 92)],
            par: seconds(15),
            steps: &[step(
                "Arroser la pente en comptant le vent",
                Goal::Destroy,
                POINT,
            )],
            ..NAPALM
        },
    ),
    levels(
        ATOMIC,
        Mission {
            title: "Forteresse enterrée",
            hint: "Désigner le mur de gauche, puis au tour suivant le milieu de la forteresse",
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
            steps: &[step(
                "Raser les étages enterrés avec deux bombes",
                Goal::Destroy,
                POINT,
            )],
            ..ATOMIC
        },
        Mission {
            title: "Aux abris",
            hint: "Désigner le centre de la forteresse, puis courir à gauche sous l'abri",
            ammo: 1,
            unhurt: true,
            others: &[
                target(424, 116, 60),
                target(442, 92, 60),
                target(460, 116, 60),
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
            steps: &[step(
                "Appeler la bombe, puis se mettre à l'abri",
                Goal::Destroy,
                POINT,
            )],
            ..ATOMIC
        },
    ),
    levels(
        SHEEP,
        Mission {
            title: "Saute-mouton",
            hint: "Lâcher le mouton et le faire exploser près de la cible, après environ 8 secondes",
            landmark: area(322, 92, 430, 130),
            start: spot(302, 0),
            others: &[target(384, 0, 30)],
            relief: FLAT,
            blocks: &[rock(344, 122, 348, 131), rock(366, 122, 370, 131)],
            par: shots(1),
            steps: &[step(
                "Faire sauter le mouton au-delà des deux blocs",
                Goal::Destroy,
                &[Tip::Fire],
            )],
            ..SHEEP
        },
        Mission {
            title: "Entre les deux",
            hint: "Lâcher le mouton et le faire exploser entre les cibles, après environ 8 secondes",
            ammo: 1,
            others: &[target(391, 118, 25), target(407, 118, 25)],
            par: seconds(15),
            steps: &[step(
                "Exploser entre les deux cibles",
                Goal::Destroy,
                &[Tip::Fire],
            )],
            ..SHEEP
        },
    ),
    levels(
        CLONE,
        Mission {
            title: "Bien compté",
            hint: "Relâcher à 67 % : le clone s'arrête contre la cible",
            landmark: area(322, 92, 440, 129),
            others: &[target(368, 118, 8)],
            relief: &[(321, 130), (322, 92), (442, 92), (450, 130)],
            blocks: &[hole(322, 117, 440, 129)],
            par: shots(1),
            steps: &[step(
                "Arrêter le clone contre la cible, au milieu",
                Goal::Destroy,
                &[Tip::Fire],
            )],
            ..CLONE
        },
        Mission {
            title: "Par le bas",
            hint: "Revenir au puits de gauche, se tourner à droite, puis relâcher à 90 %",
            ammo: 1,
            landmark: area(300, 118, 430, 154),
            others: &[target(372, 142, 8)],
            relief: FLAT,
            blocks: &[hole(286, 130, 295, 153), hole(296, 142, 430, 153)],
            par: seconds(15),
            steps: &[step(
                "Envoyer le clone par le passage du bas",
                Goal::Destroy,
                &[Tip::Fire],
            )],
            ..CLONE
        },
    ),
    levels(
        BUBBLE,
        Mission {
            title: "Deux mines",
            hint: "Avancer près de la première mine, activer la bulle, puis courir vers la droite",
            steps: &[
                step(
                    "Gonfler la bulle et marcher sur les mines",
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
            title: "Le grand saut",
            hint: "Activer la bulle près de la première mine, puis courir à droite en sautant",
            ammo: 1,
            steps: &[
                step(
                    "Gonfler la bulle juste avant les mines",
                    Goal::See(Signal::ShieldHeld, Some(area(324, 122, 338, 131))),
                    APPROACH,
                ),
                step(
                    "Sauter jusqu'à la corniche d'en face",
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
