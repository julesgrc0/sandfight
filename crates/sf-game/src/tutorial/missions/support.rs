use super::{APPROACH, PLAIN, POINT, area, entry, guide, hole, rock, spot, step, target};
use crate::tutorial::level::Subject;
use crate::tutorial::mission::Goal;
use crate::tutorial::mission::Mission;
use crate::tutorial::mission::Signal;
use crate::tutorial::mission::Tip;
use crate::weapon::WeaponKind;

pub(super) static SUPPORT: [(Subject, [Mission; 3]); 6] = [
    entry(Mission {
        subject: Subject::Weapon(WeaponKind::Airstrike),
        landmark: area(345, 62, 365, 130),
        title: "Derrière la montagne",
        steps: &[step("Désigner les trois cibles", Goal::Destroy, POINT)],
        start: spot(287, 0),
        others: &[target(418, 0, 15), target(434, 0, 15), target(450, 0, 15)],
        relief: &[(305, 130), (345, 62), (365, 62), (405, 130)],
        ..PLAIN
    }),
    entry(Mission {
        subject: Subject::Weapon(WeaponKind::Napalm),
        title: "Terre brûlée",
        steps: &[step("Arroser les trois cibles", Goal::Destroy, POINT)],
        others: &[target(368, 0, 8), target(380, 0, 8), target(392, 0, 8)],
        ..PLAIN
    }),
    entry(Mission {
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
        ..PLAIN
    }),
    entry(Mission {
        subject: Subject::Weapon(WeaponKind::Sheep),
        landmark: area(322, 92, 460, 129),
        title: "Le mouton",
        steps: &[step(
            "Exploser près de la cible",
            Goal::Destroy,
            &[Tip::Fire],
        )],
        start: spot(302, 0),
        others: &[target(382, 118, 30)],
        relief: &[(321, 130), (322, 92), (472, 92), (478, 130)],
        blocks: &[hole(322, 117, 460, 129)],
        ..PLAIN
    }),
    entry(Mission {
        subject: Subject::Weapon(WeaponKind::Clone),
        landmark: area(322, 92, 391, 129),
        title: "Colis piégé",
        steps: &[step(
            "Envoyer le clone au bout du tunnel",
            Goal::Destroy,
            &[Tip::Fire],
        )],
        start: spot(302, 0),
        others: &[target(382, 118, 30)],
        relief: &[(321, 130), (322, 92), (430, 92), (450, 130)],
        blocks: &[hole(322, 117, 391, 129)],
        ..PLAIN
    }),
    entry(Mission {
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
        ..PLAIN
    }),
];
