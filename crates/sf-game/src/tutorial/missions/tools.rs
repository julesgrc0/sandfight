use super::{
    AIM_AND_FIRE, APPROACH, PLAIN, POINT, area, bedrock, guide, hole, lava, levels, rock, seconds,
    shots, spot, step, target,
};
use crate::tutorial::level::Subject;
use crate::tutorial::mission::{Goal, Mission, Signal, Step, Tip};
use crate::weapon::WeaponKind;

const PUSH: &[Step] = &[step(
    "Pousser la cible dans la lave",
    Goal::Destroy,
    APPROACH,
)];
const BATTED: &[Step] = &[step(
    "Envoyer la cible dans la lave",
    Goal::Destroy,
    &[Tip::Move, Tip::Aim, Tip::Fire],
)];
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
    steps: PUSH,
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
    steps: BATTED,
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
    steps: &[step(
        "Creuser jusqu'à la grotte",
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
    steps: &[step(
        "Rejoindre l'autre bord",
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
    steps: &[step(
        "Rejoindre l'instructeur enfermé",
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
    steps: &[
        step(
            "Avaler la pilule",
            Goal::See(Signal::PillTaken, None),
            &[Tip::Fire],
        ),
        step(
            "Tirer une première roquette",
            Goal::See(Signal::FirstFutureSeen, None),
            AIM_AND_FIRE,
        ),
        step(
            "Rejouer le même tour",
            Goal::See(Signal::SecondFutureSeen, None),
            AIM_AND_FIRE,
        ),
        step("Choisir le futur gagnant", Goal::Destroy, &[Tip::Compare]),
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
            ..FIST
        },
        Mission {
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
            ..FIST
        },
    ),
    levels(
        BAT,
        Mission {
            landmark: area(330, 100, 400, 167),
            others: &[target(324, 0, 60)],
            blocks: &[
                rock(350, 168, 400, 184),
                lava(350, 161, 400, 167),
                rock(336, 114, 339, 131),
            ],
            par: shots(1),
            ..BAT
        },
        Mission {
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
            ..BAT
        },
    ),
    levels(
        DRILL,
        Mission {
            landmark: area(300, 130, 400, 186),
            steps: &[step(
                "Creuser jusqu'à la grotte",
                Goal::Reach(area(330, 164, 376, 180)),
                &[Tip::Fire, Tip::Dig],
            )],
            others: &[guide(360, 168)],
            blocks: &[hole(330, 164, 376, 180), bedrock(318, 148, 400, 151)],
            par: seconds(15),
            ..DRILL
        },
        Mission {
            seconds: 90,
            unhurt: true,
            landmark: area(300, 130, 420, 186),
            steps: &[step(
                "Creuser jusqu'à la grotte",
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
            landmark: area(300, 84, 466, 166),
            steps: &[step(
                "Rejoindre l'autre bord",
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
            ..GRAPPLE
        },
    ),
    levels(
        TELEPORTER,
        Mission {
            steps: &[step(
                "Rejoindre l'instructeur enfermé",
                Goal::Reach(area(406, 110, 420, 122)),
                POINT,
            )],
            others: &[guide(414, 110)],
            blocks: &[hole(406, 110, 420, 122)],
            par: seconds(15),
            ..TELEPORTER
        },
        Mission {
            ammo: 2,
            landmark: area(336, 80, 440, 160),
            steps: &[
                step(
                    "Rejoindre l'instructeur enfermé",
                    Goal::Reach(area(406, 110, 420, 122)),
                    POINT,
                ),
                step(
                    "Rejoindre l'instructeur",
                    Goal::Reach(area(338, 146, 352, 158)),
                    POINT,
                ),
            ],
            others: &[guide(414, 110), guide(346, 148)],
            blocks: &[hole(406, 110, 420, 122), hole(338, 146, 352, 158)],
            par: seconds(15),
            ..TELEPORTER
        },
    ),
    levels(
        TIME_PILL,
        Mission {
            landmark: area(330, 100, 370, 130),
            others: &[target(400, 0, 25)],
            relief: &[(322, 130), (340, 100), (352, 100), (370, 130)],
            par: shots(2),
            ..TIME_PILL
        },
        Mission {
            ammo: 1,
            wind: 5,
            others: &[target(400, 0, 25)],
            par: seconds(15),
            ..TIME_PILL
        },
    ),
];
