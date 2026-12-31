use super::{
    AIM_AND_FIRE, PLAIN, POINT, TRAVEL, area, guide, lava, levels, rock, seconds, shots, spot,
    step, target, water,
};
use crate::building::BuildingKind;
use crate::tutorial::level::Subject;
use crate::tutorial::mission::{Actor, Goal, Mission, Role, Salvo, Signal, Tip};
use crate::weapon::WeaponKind;
use sf_sim::Material;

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

const STAIRS: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Stairs),
    title: "L'escalier",
    ..PLAIN
};

const FORT: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Fort),
    title: "Le fort",
    ..PLAIN
};

const DEFENCE: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Interceptor),
    title: "La défense",
    ..PLAIN
};

const TESLA: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Tesla),
    title: "La tesla",
    ..PLAIN
};

const FAN: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Fan),
    title: "La soufflerie",
    ..PLAIN
};

const fn gunner(x: i32, salvo: Salvo) -> Actor {
    Actor {
        spot: spot(x, 0),
        hp: 100,
        role: Role::Gunner(salvo),
    }
}

const RAISE_FORT: &[Tip] = &[Tip::Fire];

pub(super) static BUILDINGS: [(Subject, [Mission; 3]); 6] = [
    (
        Subject::Weapon(WeaponKind::Turret),
        [
            Mission {
                steps: &[step(
                    "Poser la tourelle à portée du marcheur",
                    Goal::Destroy,
                    POINT,
                )],
                others: &[walker(370, 30)],
                par: seconds(15),
                ..SENTRY
            },
            Mission {
                steps: &[step(
                    "Couvrir les deux marcheurs avec une tourelle",
                    Goal::Destroy,
                    POINT,
                )],
                ammo: 3,
                others: &[walker(360, 24), walker(250, 24)],
                par: seconds(15),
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
                par: shots(2),
                ..SENTRY
            },
        ],
    ),
    levels(
        Mission {
            landmark: area(304, 90, 372, 129),
            steps: &[
                step(
                    "Poser un escalier de bois",
                    Goal::AtLeast(area(304, 104, 339, 129), Material::Wood, 150),
                    POINT,
                ),
                step(
                    "Monter sur la corniche",
                    Goal::Reach(area(346, 90, 372, 105)),
                    TRAVEL,
                ),
            ],
            others: &[guide(364, 0)],
            relief: &[(0, 130), (339, 130), (340, 106)],
            blocks: &[rock(340, 106, 372, 129)],
            par: seconds(15),
            ..STAIRS
        },
        Mission {
            landmark: area(304, 90, 372, 159),
            steps: &[
                step(
                    "Poser un escalier au-dessus de la lave",
                    Goal::AtLeast(area(304, 104, 339, 129), Material::Wood, 150),
                    POINT,
                ),
                step(
                    "Monter sur la corniche",
                    Goal::Reach(area(346, 90, 372, 105)),
                    TRAVEL,
                ),
            ],
            ammo: 2,
            others: &[guide(364, 0)],
            relief: &[(0, 130), (309, 130), (310, 160), (339, 160), (340, 106)],
            blocks: &[
                rock(340, 106, 372, 129),
                rock(310, 160, 339, 175),
                lava(310, 150, 339, 159),
            ],
            par: seconds(15),
            ..STAIRS
        },
        Mission {
            landmark: area(292, 66, 396, 129),
            steps: &[
                step(
                    "Enchaîner deux escaliers",
                    Goal::AtLeast(area(292, 80, 363, 129), Material::Wood, 320),
                    POINT,
                ),
                step(
                    "Monter sur la corniche",
                    Goal::Reach(area(370, 66, 396, 81)),
                    TRAVEL,
                ),
            ],
            ammo: 2,
            others: &[guide(388, 0)],
            relief: &[(0, 130), (363, 130), (364, 82)],
            blocks: &[rock(364, 82, 396, 129)],
            par: seconds(15),
            ..STAIRS
        },
    ),
    levels(
        Mission {
            landmark: area(269, 92, 326, 129),
            steps: &[
                step(
                    "Dresser un fort face à la tourelle",
                    Goal::Reach(area(270, 101, 296, 111)),
                    RAISE_FORT,
                ),
                step(
                    "Rejoindre l'instructeur",
                    Goal::Reach(area(302, 92, 330, 107)),
                    TRAVEL,
                ),
            ],
            others: &[guide(322, 0)],
            relief: &[(0, 130), (295, 130), (296, 108)],
            blocks: &[rock(296, 108, 330, 129)],
            buildings: &[(BuildingKind::Turret, spot(236, 0))],
            par: seconds(15),
            ..FORT
        },
        Mission {
            landmark: area(294, 80, 360, 129),
            steps: &[
                step(
                    "Monter sur la butte et dresser le fort",
                    Goal::Reach(area(298, 86, 326, 100)),
                    &[Tip::Move, Tip::Fire],
                ),
                step(
                    "Rejoindre l'instructeur sur les hauteurs",
                    Goal::Reach(area(334, 80, 360, 95)),
                    TRAVEL,
                ),
            ],
            ammo: 1,
            others: &[guide(352, 0)],
            relief: &[
                (0, 130),
                (294, 130),
                (306, 118),
                (322, 118),
                (323, 130),
                (325, 130),
                (326, 96),
            ],
            blocks: &[rock(326, 96, 360, 129)],
            par: seconds(15),
            ..FORT
        },
        Mission {
            landmark: area(269, 101, 370, 129),
            steps: &[
                step(
                    "Dresser le fort",
                    Goal::Reach(area(268, 98, 298, 111)),
                    RAISE_FORT,
                ),
                step(
                    "Atteindre la cible cachée depuis le haut",
                    Goal::Destroy,
                    AIM_AND_FIRE,
                ),
            ],
            ammo: 1,
            also: Some(WeaponKind::Rifle),
            others: &[target(360, 0, 10)],
            blocks: &[rock(320, 119, 323, 129)],
            par: seconds(15),
            ..FORT
        },
    ),
    levels(
        Mission {
            landmark: area(262, 100, 326, 129),
            steps: &[step(
                "Arrêter la roquette avec la défense",
                Goal::Outlast,
                POINT,
            )],
            unhurt: true,
            others: &[gunner(
                420,
                Salvo::Rocket {
                    degrees: 45,
                    charge: 66,
                },
            )],
            par: seconds(15),
            ..DEFENCE
        },
        Mission {
            landmark: area(262, 100, 326, 129),
            steps: &[step("Arrêter la frappe aérienne", Goal::Outlast, POINT)],
            unhurt: true,
            others: &[gunner(420, Salvo::Strike)],
            par: seconds(15),
            ..DEFENCE
        },
        Mission {
            landmark: area(262, 100, 326, 129),
            steps: &[step(
                "Survivre à la roquette et à la frappe",
                Goal::Outlast,
                POINT,
            )],
            ammo: 1,
            health: Some(35),
            blocks: &[rock(294, 122, 310, 129)],
            others: &[
                gunner(
                    420,
                    Salvo::Rocket {
                        degrees: 45,
                        charge: 66,
                    },
                ),
                gunner(372, Salvo::Strike),
            ],
            par: seconds(15),
            ..DEFENCE
        },
    ),
    levels(
        Mission {
            landmark: area(286, 100, 396, 129),
            steps: &[step(
                "Attirer le marcheur près de la tesla",
                Goal::Destroy,
                POINT,
            )],
            others: &[Actor {
                role: Role::Walker { ticks: 180 },
                ..walker(390, 12)
            }],
            par: seconds(15),
            ..TESLA
        },
        Mission {
            landmark: area(286, 100, 420, 133),
            steps: &[step(
                "Électrocuter la cible par l'eau",
                Goal::Destroy,
                POINT,
            )],
            others: &[target(400, 0, 12)],
            relief: &[(0, 130), (299, 130), (300, 134), (420, 134), (421, 130)],
            blocks: &[water(300, 130, 420, 133)],
            par: seconds(15),
            ..TESLA
        },
        Mission {
            landmark: area(225, 100, 420, 133),
            steps: &[
                step(
                    "Sortir de l'eau",
                    Goal::Reach(area(225, 110, 250, 129)),
                    TRAVEL,
                ),
                step(
                    "Électrocuter la cible sans se mouiller",
                    Goal::Destroy,
                    POINT,
                ),
            ],
            unhurt: true,
            ammo: 1,
            others: &[target(400, 0, 12)],
            relief: &[(0, 130), (259, 130), (260, 132), (420, 132), (421, 130)],
            blocks: &[water(260, 130, 420, 131)],
            par: seconds(15),
            ..TESLA
        },
    ),
    levels(
        Mission {
            landmark: area(272, 90, 436, 129),
            steps: &[step(
                "Toucher la cible hors de portée grâce au souffle",
                Goal::Destroy,
                AIM_AND_FIRE,
            )],
            also: Some(WeaponKind::Rocket),
            start: spot(272, 0),
            others: &[target(420, 0, 20)],
            relief: &[(0, 130), (283, 130), (284, 160), (347, 160), (348, 130)],
            blocks: &[
                rock(284, 160, 347, 175),
                lava(284, 150, 347, 159),
                rock(286, 90, 414, 102),
                rock(428, 80, 434, 131),
            ],
            par: seconds(15),
            ..FAN
        },
        Mission {
            landmark: area(250, 100, 400, 129),
            steps: &[step(
                "Franchir la fosse grâce au souffle",
                Goal::Reach(area(340, 100, 400, 129)),
                &[Tip::Point, Tip::Jump],
            )],
            ammo: 1,
            start: spot(280, 0),
            others: &[guide(390, 0)],
            relief: &[(0, 130), (294, 130), (295, 160), (339, 160), (340, 130)],
            blocks: &[rock(295, 160, 339, 175), lava(295, 150, 339, 159)],
            par: seconds(15),
            ..FAN
        },
        Mission {
            landmark: area(260, 100, 400, 129),
            steps: &[step("Détourner la roquette", Goal::Outlast, POINT)],
            unhurt: true,
            ammo: 1,
            start: spot(380, 0),
            others: &[gunner(
                260,
                Salvo::Rocket {
                    degrees: 20,
                    charge: 80,
                },
            )],
            par: seconds(15),
            ..FAN
        },
    ),
];
