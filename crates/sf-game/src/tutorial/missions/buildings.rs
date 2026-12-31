use super::{
    PLAIN, POINT, TRAVEL, area, guide, lava, levels, rock, seconds, shots, spot, step, target,
    water,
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
    ..PLAIN
};

const STAIRS: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Stairs),
    ..PLAIN
};

const FORT: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Fort),
    ..PLAIN
};

const DEFENCE: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Interceptor),
    ..PLAIN
};

const TESLA: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Tesla),
    ..PLAIN
};

const FAN: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Fan),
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
const SWITCH_AND_FIRE: &[Tip] = &[Tip::Switch, Tip::Aim, Tip::Fire];

pub(super) static BUILDINGS: [(Subject, [Mission; 3]); 6] = [
    (
        Subject::Weapon(WeaponKind::Turret),
        [
            Mission {
                title: "La sentinelle",
                hint: "Désigner le sol à mi-chemin du marcheur : la tourelle tire toute seule",
                steps: &[step(
                    "Poser la tourelle entre soi et le marcheur",
                    Goal::Destroy,
                    POINT,
                )],
                others: &[walker(370, 30)],
                par: seconds(15),
                ..SENTRY
            },
            Mission {
                title: "Tir croisé",
                hint: "La poser un peu à droite de soi, entre les deux marcheurs",
                steps: &[step(
                    "Poser la tourelle à portée des deux marcheurs",
                    Goal::Destroy,
                    POINT,
                )],
                ammo: 3,
                others: &[walker(360, 24), walker(250, 24)],
                par: seconds(15),
                ..SENTRY
            },
            Mission {
                title: "Tourelle ennemie",
                hint: "Prendre la roquette, puis tirer deux fois à 40 degrés, lâché à 67 %",
                steps: &[step(
                    "Détruire la tourelle ennemie à la roquette",
                    Goal::See(Signal::BuildingWrecked, Some(area(388, 118, 398, 129))),
                    SWITCH_AND_FIRE,
                )],
                ammo: 2,
                also: Some(WeaponKind::Rocket),
                others: &[target(440, 0, 100)],
                relief: &[(0, 130), (310, 130), (322, 104), (334, 104), (346, 130)],
                buildings: &[(BuildingKind::Turret, spot(388, 0))],
                par: shots(2),
                ..SENTRY
            },
        ],
    ),
    levels(
        Mission {
            title: "L'escalier",
            hint: "Désigner le sol juste avant la corniche, puis monter en sautant",
            landmark: area(304, 90, 372, 129),
            steps: &[
                step(
                    "Poser un escalier de bois contre la corniche",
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
            title: "Pas à pas",
            hint: "Désigner le bord de la fosse de lave, puis monter les marches",
            landmark: area(304, 90, 372, 159),
            steps: &[
                step(
                    "Poser un escalier par-dessus la lave",
                    Goal::AtLeast(area(304, 104, 339, 129), Material::Wood, 150),
                    POINT,
                ),
                step(
                    "Monter sur la corniche d'en face",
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
            title: "Deux volées",
            hint: "Un escalier au pied, un second depuis son sommet contre la corniche, puis grimper",
            landmark: area(292, 66, 396, 129),
            steps: &[
                step(
                    "Empiler deux escaliers",
                    Goal::AtLeast(area(292, 80, 363, 129), Material::Wood, 320),
                    POINT,
                ),
                step(
                    "Monter sur la haute corniche",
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
            title: "Le fort",
            hint: "Dresser le fort sur place, puis grimper dessus vers la droite",
            landmark: area(269, 92, 326, 129),
            steps: &[
                step(
                    "Dresser un fort pour se cacher de la tourelle",
                    Goal::Reach(area(270, 101, 296, 111)),
                    RAISE_FORT,
                ),
                step(
                    "Grimper rejoindre l'instructeur",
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
            title: "Sur la butte",
            hint: "Aller sur la petite butte, dresser le fort, puis continuer à droite jusqu'en haut",
            landmark: area(294, 80, 360, 129),
            steps: &[
                step(
                    "Monter sur la petite butte et y dresser un fort",
                    Goal::Reach(area(298, 86, 326, 100)),
                    &[Tip::Move, Tip::Fire],
                ),
                step(
                    "Gagner les hauteurs par les créneaux",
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
            title: "Depuis les créneaux",
            hint: "Dresser le fort, avancer en haut, prendre le fusil et viser 20 degrés vers le bas",
            landmark: area(269, 101, 370, 129),
            steps: &[
                step(
                    "Dresser un fort face au muret",
                    Goal::Reach(area(268, 98, 298, 111)),
                    RAISE_FORT,
                ),
                step(
                    "Abattre la cible au fusil depuis le haut",
                    Goal::Destroy,
                    SWITCH_AND_FIRE,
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
            title: "La défense",
            hint: "Désigner le sol un peu à droite de soi, puis attendre la roquette",
            landmark: area(262, 100, 326, 129),
            steps: &[step(
                "Poser la défense : une roquette arrive en fin de tour",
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
            title: "Pluie de bombes",
            hint: "Désigner le sol un peu à droite de soi, puis laisser tomber les bombes",
            landmark: area(262, 100, 326, 129),
            steps: &[step(
                "Poser la défense : une frappe aérienne approche",
                Goal::Outlast,
                POINT,
            )],
            unhurt: true,
            others: &[gunner(420, Salvo::Strike)],
            par: seconds(15),
            ..DEFENCE
        },
        Mission {
            title: "Double attaque",
            hint: "Poser la défense un peu à gauche de soi, puis laisser venir les deux attaques",
            landmark: area(262, 100, 326, 129),
            steps: &[step(
                "Défendre : deux attaques arrivent",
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
            title: "La tesla",
            hint: "Désigner le sol sur la route du marcheur, puis passer son tour jusqu'à sa venue",
            landmark: area(286, 100, 396, 129),
            steps: &[step(
                "Poser la tesla et y attirer le marcheur",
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
            title: "Courant dans l'eau",
            hint: "Désigner le sol tout au bord de l'eau : le courant atteint la cible au loin",
            landmark: area(286, 100, 420, 133),
            steps: &[step(
                "Poser la tesla au bord de l'eau pour toucher la cible",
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
            title: "Les pieds au sec",
            hint: "Gagner la berge à gauche en sautant, puis poser la tesla tout au bord de l'eau",
            landmark: area(225, 100, 420, 133),
            steps: &[
                step(
                    "Sortir de l'eau par la berge de gauche",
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
            title: "La soufflerie",
            hint: "Poser la soufflerie derrière soi, prendre la roquette, puis tirer à 30 degrés et 67 %",
            landmark: area(272, 90, 436, 129),
            steps: &[
                step(
                    "Poser la soufflerie derrière soi",
                    Goal::See(Signal::BuildingRaised, None),
                    POINT,
                ),
                step(
                    "Toucher la cible hors de portée grâce au souffle",
                    Goal::Destroy,
                    SWITCH_AND_FIRE,
                ),
            ],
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
            title: "Saut porté",
            hint: "Poser la soufflerie derrière soi, avancer au bord, puis sauter vers la droite",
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
            title: "Retour à l'envoyeur",
            hint: "Se tourner à gauche, poser la soufflerie de ce côté, puis attendre",
            landmark: area(260, 100, 400, 129),
            steps: &[step(
                "Renvoyer la roquette avec la soufflerie",
                Goal::Outlast,
                POINT,
            )],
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
