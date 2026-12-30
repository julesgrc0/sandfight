use super::{
    AIM_AND_FIRE, APPROACH, PLAIN, POINT, area, entry, guide, hole, lava, rock, spot, step, target,
};
use crate::tutorial::level::Subject;
use crate::tutorial::mission::Goal;
use crate::tutorial::mission::Mission;
use crate::tutorial::mission::Signal;
use crate::tutorial::mission::Tip;
use crate::weapon::WeaponKind;

pub(super) static TOOLS: [(Subject, [Mission; 3]); 6] = [
    entry(Mission {
        subject: Subject::Weapon(WeaponKind::Fist),
        landmark: area(350, 130, 400, 167),
        title: "Du balai",
        steps: &[step(
            "Pousser la cible dans la lave",
            Goal::Destroy,
            APPROACH,
        )],
        start: spot(300, 0),
        others: &[target(344, 0, 60)],
        relief: &[
            (349, 130),
            (350, 168),
            (400, 168),
            (401, 96),
            (440, 96),
            (470, 130),
        ],
        blocks: &[rock(350, 168, 400, 184), lava(350, 161, 400, 167)],
        ..PLAIN
    }),
    entry(Mission {
        subject: Subject::Weapon(WeaponKind::Bat),
        landmark: area(350, 130, 400, 167),
        title: "Coup de circuit",
        steps: &[step(
            "Envoyer la cible dans la lave",
            Goal::Destroy,
            &[Tip::Move, Tip::Aim, Tip::Fire],
        )],
        start: spot(300, 0),
        others: &[target(344, 0, 60)],
        relief: &[
            (349, 130),
            (350, 168),
            (400, 168),
            (401, 96),
            (440, 96),
            (470, 130),
        ],
        blocks: &[rock(350, 168, 400, 184), lava(350, 161, 400, 167)],
        ..PLAIN
    }),
    entry(Mission {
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
        ..PLAIN
    }),
    entry(Mission {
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
        ..PLAIN
    }),
    entry(Mission {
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
        ..PLAIN
    }),
    entry(Mission {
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
        ..PLAIN
    }),
];
