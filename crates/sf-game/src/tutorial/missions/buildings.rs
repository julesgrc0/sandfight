use super::{PLAIN, POINT, area, spot, step, target};
use crate::building::BuildingKind;
use crate::tutorial::level::Subject;
use crate::tutorial::mission::{Actor, Goal, Mission, Role, Signal, Tip};
use crate::weapon::WeaponKind;

const fn walker(x: i32, hp: i32) -> Actor {
    Actor {
        spot: spot(x, 0),
        hp,
        role: Role::Walker { ticks: 120 },
    }
}

const SENTRY: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Turret),
    title: "La sentinelle",
    ..PLAIN
};

pub(super) static BUILDINGS: [(Subject, [Mission; 3]); 1] = [(
    Subject::Weapon(WeaponKind::Turret),
    [
        Mission {
            steps: &[step(
                "Poser la tourelle à portée du marcheur",
                Goal::Destroy,
                POINT,
            )],
            others: &[walker(370, 30)],
            ..SENTRY
        },
        Mission {
            steps: &[step(
                "Couvrir les deux marcheurs avec une tourelle",
                Goal::Destroy,
                POINT,
            )],
            ammo: 3,
            others: &[walker(360, 30), walker(250, 30)],
            ..SENTRY
        },
        Mission {
            steps: &[step(
                "Détruire la tourelle ennemie sans tomber",
                Goal::See(Signal::BuildingWrecked, Some(area(372, 118, 382, 129))),
                &[Tip::Aim, Tip::Fire],
            )],
            ammo: 2,
            also: Some(WeaponKind::Rocket),
            others: &[target(440, 0, 100)],
            relief: &[(0, 130), (310, 130), (322, 104), (334, 104), (346, 130)],
            buildings: &[(BuildingKind::Turret, spot(372, 0))],
            ..SENTRY
        },
    ],
)];
