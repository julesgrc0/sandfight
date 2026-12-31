use super::{
    AIM_AND_FIRE, APPROACH, PLAIN, POINT, area, bedrock, guide, hole, lava, levels, rock, seconds,
    shots, spot, step, target,
};
use crate::tutorial::level::Subject;
use crate::tutorial::mission::{Goal, Mission, Signal, Tip};
use crate::weapon::WeaponKind;

const LAVA_EDGE: &[(i32, i32)] = &[
    (349, 130),
    (350, 168),
    (400, 168),
    (401, 96),
    (440, 96),
    (470, 130),
];
const LAVA_PIT: &[crate::mapgen::arena::Block] =
    &[rock(350, 168, 400, 184), lava(350, 161, 400, 167)];

const FIST: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Fist),
    landmark: area(350, 130, 400, 167),
    title: "Du balai",
    hint: "Avancer au contact de la cible et frapper",
    steps: &[step(
        "Frapper la cible pour la jeter dans la lave",
        Goal::Destroy,
        APPROACH,
    )],
    start: spot(300, 0),
    others: &[target(344, 0, 60)],
    relief: LAVA_EDGE,
    blocks: LAVA_PIT,
    par: shots(1),
    ..PLAIN
};

const BAT: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Bat),
    landmark: area(350, 130, 400, 167),
    title: "Coup de circuit",
    hint: "Avancer au contact, viser à 5 degrés et frapper",
    steps: &[step(
        "Envoyer la cible dans la lave à la batte",
        Goal::Destroy,
        &[Tip::Move, Tip::Aim, Tip::Fire],
    )],
    start: spot(300, 0),
    others: &[target(344, 0, 60)],
    relief: LAVA_EDGE,
    blocks: LAVA_PIT,
    par: shots(1),
    ..PLAIN
};

const DRILL: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Drill),
    title: "Galerie",
    hint: "Avancer à l'aplomb de la grotte, puis creuser droit vers le bas",
    steps: &[step(
        "Creuser jusqu'à la grotte marquée",
        Goal::Reach(area(330, 158, 376, 174)),
        &[Tip::Fire, Tip::Dig],
    )],
    start: spot(300, 0),
    others: &[guide(360, 162)],
    blocks: &[hole(330, 158, 376, 174)],
    par: seconds(15),
    ..PLAIN
};

const GRAPPLE: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Grapple),
    landmark: area(300, 84, 440, 166),
    title: "Balancier",
    hint: "Avancer au bord, tirer la corde à 55 degrés, se balancer et sauter en face",
    steps: &[step(
        "S'accrocher au plafond pour franchir la lave",
        Goal::Reach(area(394, 116, 440, 139)),
        &[Tip::Aim, Tip::Fire, Tip::Swing, Tip::Reel, Tip::Release],
    )],
    start: spot(300, 0),
    others: &[guide(425, 110)],
    relief: &[(296, 130), (318, 62), (446, 62), (468, 130)],
    blocks: &[
        hole(280, 84, 440, 129),
        hole(330, 130, 391, 166),
        hole(392, 130, 440, 137),
        rock(330, 167, 391, 180),
        lava(330, 160, 391, 166),
    ],
    par: seconds(15),
    ..PLAIN
};

const TELEPORTER: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Teleporter),
    landmark: area(385, 80, 440, 126),
    title: "Passe-muraille",
    hint: "Désigner le sol de la salle, à gauche de l'instructeur, puis tirer",
    steps: &[step(
        "Rejoindre l'instructeur dans la salle close",
        Goal::Reach(area(394, 106, 430, 126)),
        POINT,
    )],
    others: &[guide(418, 110)],
    relief: &[(340, 130), (385, 80), (440, 80), (470, 130)],
    blocks: &[hole(394, 106, 430, 126)],
    par: seconds(15),
    ..PLAIN
};

const TIME_PILL: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::TimePill),
    title: "Deux futurs",
    hint: "Tirer à 20 degrés et 75 %, puis choisir le futur qui touche",
    steps: &[
        step(
            "Avaler la pilule des deux essais",
            Goal::See(Signal::PillTaken, None),
            &[Tip::Fire],
        ),
        step(
            "Tirer une première roquette d'essai",
            Goal::See(Signal::FirstFutureSeen, None),
            AIM_AND_FIRE,
        ),
        step(
            "Rejouer le tour avec un autre tir",
            Goal::See(Signal::SecondFutureSeen, None),
            AIM_AND_FIRE,
        ),
        step(
            "Choisir le futur qui touche la cible",
            Goal::Destroy,
            &[Tip::Compare],
        ),
    ],
    also: Some(WeaponKind::Rocket),
    others: &[target(375, 0, 25)],
    par: shots(2),
    ..PLAIN
};

pub(super) static TOOLS: [(Subject, [Mission; 3]); 6] = [
    levels(
        FIST,
        Mission {
            title: "Depuis la corniche",
            hint: "Avancer vers la droite en sautant jusqu'à la cible, puis frapper",
            landmark: area(300, 100, 400, 167),
            relief: &[
                (317, 130),
                (318, 122),
                (349, 122),
                (350, 168),
                (400, 168),
                (401, 96),
                (440, 96),
                (470, 130),
            ],
            par: shots(1),
            steps: &[step(
                "Gagner la corniche et frapper la cible",
                Goal::Destroy,
                APPROACH,
            )],
            ..FIST
        },
        Mission {
            title: "Un de chaque côté",
            hint: "Frapper la cible de gauche en allant vers elle, puis au tour suivant celle de droite",
            seconds: 60,
            start: spot(330, 0),
            landmark: area(254, 130, 416, 167),
            others: &[target(316, 0, 60), target(346, 0, 60)],
            relief: &[(0, 130)],
            blocks: &[
                hole(254, 130, 311, 166),
                rock(254, 167, 311, 180),
                lava(254, 160, 311, 166),
                hole(352, 130, 416, 166),
                rock(352, 167, 416, 180),
                lava(352, 160, 416, 166),
            ],
            par: shots(2),
            steps: &[step(
                "Pousser une cible dans chaque fosse",
                Goal::Destroy,
                APPROACH,
            )],
            ..FIST
        },
    ),
    levels(
        BAT,
        Mission {
            title: "Par-dessus le mur",
            hint: "Avancer au contact face à la cible, viser à 55 degrés et frapper",
            landmark: area(330, 100, 400, 167),
            others: &[target(324, 0, 60)],
            blocks: &[
                rock(350, 168, 400, 184),
                lava(350, 161, 400, 167),
                rock(336, 114, 339, 131),
            ],
            par: shots(1),
            steps: &[step(
                "Faire passer la cible par-dessus le mur",
                Goal::Destroy,
                &[Tip::Move, Tip::Aim, Tip::Fire],
            )],
            ..BAT
        },
        Mission {
            title: "Dans le mille",
            hint: "Avancer au contact face à la cible, viser à 75 degrés et frapper",
            ammo: 1,
            landmark: area(350, 130, 372, 167),
            others: &[target(324, 0, 60)],
            relief: &[(0, 130)],
            blocks: &[
                hole(356, 130, 368, 166),
                rock(356, 167, 368, 180),
                lava(356, 160, 368, 166),
            ],
            par: seconds(15),
            steps: &[step(
                "Envoyer la cible dans le trou étroit",
                Goal::Destroy,
                &[Tip::Move, Tip::Aim, Tip::Fire],
            )],
            ..BAT
        },
    ),
    levels(
        DRILL,
        Mission {
            title: "Le détour",
            hint: "Descendre à gauche du socle, puis creuser vers la droite jusqu'à la grotte",
            landmark: area(300, 130, 400, 186),
            steps: &[step(
                "Contourner la roche noire vers la grotte",
                Goal::Reach(area(330, 164, 376, 180)),
                &[Tip::Fire, Tip::Dig],
            )],
            others: &[guide(360, 168)],
            blocks: &[hole(330, 164, 376, 180), bedrock(318, 148, 400, 151)],
            par: seconds(15),
            ..DRILL
        },
        Mission {
            title: "Sous la lave",
            hint: "Descendre profond avant la lave, puis creuser vers la droite",
            seconds: 90,
            unhurt: true,
            landmark: area(300, 130, 420, 186),
            steps: &[step(
                "Passer sous la lave sans se blesser",
                Goal::Reach(area(360, 164, 406, 180)),
                &[Tip::Fire, Tip::Dig],
            )],
            others: &[guide(390, 168)],
            blocks: &[
                hole(360, 164, 406, 180),
                rock(354, 142, 412, 158),
                lava(357, 145, 409, 155),
            ],
            par: seconds(15),
            ..DRILL
        },
    ),
    levels(
        GRAPPLE,
        Mission {
            title: "Deux cordes",
            hint: "Tirer à 50 degrés, lâcher en vol, tirer de nouveau à 60 degrés, puis lâcher",
            landmark: area(300, 84, 466, 166),
            steps: &[step(
                "Enchaîner deux cordes au-dessus du grand vide",
                Goal::Reach(area(430, 116, 464, 139)),
                &[Tip::Aim, Tip::Fire, Tip::Swing, Tip::Reel, Tip::Release],
            )],
            others: &[guide(452, 110)],
            relief: &[(296, 130), (318, 62), (472, 62), (494, 130)],
            blocks: &[
                hole(280, 84, 466, 129),
                hole(330, 130, 429, 166),
                hole(430, 130, 466, 137),
                rock(330, 167, 429, 180),
                lava(330, 160, 429, 166),
            ],
            par: seconds(15),
            ..GRAPPLE
        },
        Mission {
            title: "Haut plafond",
            hint: "Avancer au bord, tirer à 60 degrés, prendre un long élan, puis sauter",
            ammo: 2,
            landmark: area(300, 60, 440, 166),
            relief: &[(296, 130), (318, 40), (446, 40), (468, 130)],
            blocks: &[
                hole(280, 60, 440, 129),
                hole(330, 130, 391, 166),
                hole(392, 130, 440, 137),
                rock(330, 167, 391, 180),
                lava(330, 160, 391, 166),
            ],
            par: seconds(15),
            steps: &[step(
                "Franchir le vide d'un grand élan",
                Goal::Reach(area(394, 116, 440, 139)),
                &[Tip::Aim, Tip::Fire, Tip::Swing, Tip::Reel, Tip::Release],
            )],
            ..GRAPPLE
        },
    ),
    levels(
        TELEPORTER,
        Mission {
            title: "Petite chambre",
            hint: "Désigner le milieu de la petite salle, puis tirer",
            steps: &[step(
                "Viser juste dans la petite salle close",
                Goal::Reach(area(400, 106, 428, 122)),
                POINT,
            )],
            others: &[guide(420, 110)],
            blocks: &[hole(400, 106, 428, 122)],
            par: seconds(15),
            ..TELEPORTER
        },
        Mission {
            title: "Deux sauts",
            hint: "Désigner la salle du haut, puis au tour suivant le sol de la salle basse",
            ammo: 2,
            landmark: area(336, 80, 440, 160),
            steps: &[
                step(
                    "Gagner la première salle, celle du haut",
                    Goal::Reach(area(400, 106, 428, 122)),
                    POINT,
                ),
                step(
                    "Gagner la seconde salle, en contrebas",
                    Goal::Reach(area(330, 142, 358, 158)),
                    POINT,
                ),
            ],
            others: &[guide(420, 110), guide(350, 148)],
            blocks: &[hole(400, 106, 428, 122), hole(330, 142, 358, 158)],
            par: seconds(15),
            ..TELEPORTER
        },
    ),
    levels(
        TIME_PILL,
        Mission {
            title: "Le bon choix",
            hint: "Tirer à 30 degrés et 75 % à chaque essai, puis choisir",
            landmark: area(330, 112, 370, 130),
            others: &[target(412, 0, 8)],
            relief: &[(322, 130), (340, 112), (352, 112), (370, 130)],
            par: shots(2),
            steps: &[
                step(
                    "Avaler la pilule des deux essais",
                    Goal::See(Signal::PillTaken, None),
                    &[Tip::Fire],
                ),
                step(
                    "Tirer une première roquette d'essai",
                    Goal::See(Signal::FirstFutureSeen, None),
                    AIM_AND_FIRE,
                ),
                step(
                    "Rejouer le tour avec un autre tir",
                    Goal::See(Signal::SecondFutureSeen, None),
                    AIM_AND_FIRE,
                ),
                step(
                    "Choisir le futur qui touche la cible",
                    Goal::Destroy,
                    &[Tip::Compare],
                ),
            ],
            ..TIME_PILL
        },
        Mission {
            title: "Dernière pilule",
            hint: "Tirer à 15 degrés et 100 % à chaque essai, puis choisir le futur gagnant",
            ammo: 1,
            wind: 5,
            others: &[target(400, 0, 25)],
            par: seconds(15),
            steps: &[
                step(
                    "Avaler la pilule des deux essais",
                    Goal::See(Signal::PillTaken, None),
                    &[Tip::Fire],
                ),
                step(
                    "Tirer une première roquette d'essai",
                    Goal::See(Signal::FirstFutureSeen, None),
                    AIM_AND_FIRE,
                ),
                step(
                    "Rejouer le tour avec un autre tir",
                    Goal::See(Signal::SecondFutureSeen, None),
                    AIM_AND_FIRE,
                ),
                step(
                    "Choisir le futur qui touche la cible",
                    Goal::Destroy,
                    &[Tip::Compare],
                ),
            ],
            ..TIME_PILL
        },
    ),
];
