use super::{APPROACH, PLAIN, THROW, area, entry, rock, spot, step, target};
use crate::tutorial::level::Subject;
use crate::tutorial::mission::Actor;
use crate::tutorial::mission::Goal;
use crate::tutorial::mission::Mission;
use crate::tutorial::mission::Role;
use crate::tutorial::mission::Signal;
use crate::tutorial::mission::Tip;
use crate::weapon::WeaponKind;

pub(super) static EXPLOSIVES: [(Subject, [Mission; 3]); 6] = [
    entry(Mission {
        subject: Subject::Weapon(WeaponKind::Grenade),
        title: "Au fond du trou",
        steps: &[step("Lancer la grenade dans le trou", Goal::Destroy, THROW)],
        others: &[target(371, 0, 20)],
        relief: &[(354, 130), (355, 158), (387, 158), (388, 130)],
        ..PLAIN
    }),
    entry(Mission {
        subject: Subject::Weapon(WeaponKind::FragGrenade),
        title: "Éclats",
        steps: &[step("Toucher les trois cibles", Goal::Destroy, THROW)],
        others: &[target(350, 0, 8), target(375, 0, 8), target(400, 0, 8)],
        ..PLAIN
    }),
    entry(Mission {
        subject: Subject::Weapon(WeaponKind::BlessedGrenade),
        title: "Bénédiction",
        steps: &[step("Balayer les trois cibles", Goal::Destroy, THROW)],
        others: &[target(372, 0, 30), target(390, 0, 30), target(408, 0, 30)],
        ..PLAIN
    }),
    entry(Mission {
        subject: Subject::Weapon(WeaponKind::Banana),
        title: "Le régime",
        steps: &[step("Toucher les deux cibles", Goal::Destroy, THROW)],
        others: &[target(372, 0, 10), target(408, 0, 10)],
        ..PLAIN
    }),
    entry(Mission {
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
        ..PLAIN
    }),
    entry(Mission {
        subject: Subject::Weapon(WeaponKind::Mine),
        title: "Le piège",
        steps: &[
            step(
                "Poser une mine sur son chemin",
                Goal::See(Signal::MinePlaced, Some(area(352, 120, 410, 131))),
                APPROACH,
            ),
            step("Laisser venir la cible", Goal::Destroy, &[Tip::Move]),
        ],
        start: spot(310, 0),
        others: &[Actor {
            spot: spot(420, 0),
            hp: 20,
            role: Role::Walker { ticks: 350 },
        }],
        ..PLAIN
    }),
];
