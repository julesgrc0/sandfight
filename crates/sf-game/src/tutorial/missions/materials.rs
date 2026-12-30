use super::{
    AIM_AND_FIRE, PLAIN, TRAVEL, area, entry, guide, hole, lava, rock, spot, step, target, wood,
};
use crate::tutorial::level::Subject;
use crate::tutorial::mission::Goal;
use crate::tutorial::mission::Mission;
use crate::tutorial::mission::Tip;
use crate::weapon::WeaponKind;
use sf_sim::Material;

pub(super) static MATERIALS: [(Subject, [Mission; 3]); 6] = [
    entry(Mission {
        subject: Subject::Weapon(WeaponKind::SandBomb),
        title: "Enseveli",
        steps: &[step(
            "Enterrer la cible dans le puits",
            Goal::Destroy,
            AIM_AND_FIRE,
        )],
        others: &[target(375, 0, 8)],
        relief: &[
            (358, 130),
            (372, 144),
            (373, 162),
            (381, 162),
            (382, 144),
            (396, 130),
        ],
        ..PLAIN
    }),
    entry(Mission {
        subject: Subject::Weapon(WeaponKind::WaterBomb),
        title: "Sang-froid",
        steps: &[
            step(
                "Refroidir la lave",
                Goal::AtLeast(area(330, 112, 374, 124), Material::Obsidian, 30),
                AIM_AND_FIRE,
            ),
            step(
                "Rejoindre l'instructeur",
                Goal::Reach(area(402, 112, 426, 131)),
                TRAVEL,
            ),
        ],
        others: &[guide(412, 0)],
        relief: &[(302, 130), (322, 114), (382, 114), (402, 130)],
        blocks: &[
            rock(325, 114, 379, 128),
            hole(330, 112, 374, 115),
            lava(330, 116, 374, 122),
        ],
        ..PLAIN
    }),
    entry(Mission {
        subject: Subject::Weapon(WeaponKind::LavaCocktail),
        landmark: area(368, 109, 400, 129),
        title: "Au feu",
        steps: &[step(
            "Brûler la cabane et son occupant",
            Goal::Destroy,
            AIM_AND_FIRE,
        )],
        others: &[target(382, 118, 15)],
        blocks: &[
            wood(370, 112, 371, 129),
            wood(397, 112, 398, 129),
            wood(368, 109, 400, 111),
        ],
        ..PLAIN
    }),
    entry(Mission {
        subject: Subject::Weapon(WeaponKind::AcidFlask),
        landmark: area(364, 130, 388, 167),
        title: "Bain d'acide",
        steps: &[step(
            "Verser l'acide sur le pont",
            Goal::Destroy,
            AIM_AND_FIRE,
        )],
        others: &[target(376, 118, 6)],
        relief: &[(366, 130), (367, 170), (385, 170), (386, 130)],
        blocks: &[
            rock(367, 168, 385, 184),
            lava(367, 158, 385, 167),
            wood(364, 130, 388, 132),
        ],
        ..PLAIN
    }),
    entry(Mission {
        subject: Subject::Weapon(WeaponKind::RockWall),
        landmark: area(322, 130, 347, 165),
        title: "Le pont",
        steps: &[
            step(
                "Poser un mur au-dessus du vide",
                Goal::AtLeast(area(322, 118, 347, 129), Material::Rock, 24),
                &[Tip::Move, Tip::Aim, Tip::Fire],
            ),
            step(
                "Rejoindre l'instructeur",
                Goal::Reach(area(362, 112, 386, 131)),
                TRAVEL,
            ),
        ],
        start: spot(290, 0),
        others: &[guide(372, 0)],
        relief: &[(321, 130), (322, 166), (347, 166), (348, 130)],
        blocks: &[rock(322, 166, 347, 180), lava(322, 160, 347, 165)],
        ..PLAIN
    }),
    entry(Mission {
        subject: Subject::Weapon(WeaponKind::Girder),
        landmark: area(322, 130, 347, 165),
        title: "La poutre",
        steps: &[
            step(
                "Poser une poutre au-dessus du vide",
                Goal::AtLeast(area(322, 128, 347, 135), Material::Rock, 60),
                &[Tip::Point, Tip::Aim, Tip::Fire],
            ),
            step(
                "Rejoindre l'instructeur",
                Goal::Reach(area(362, 112, 386, 131)),
                TRAVEL,
            ),
        ],
        start: spot(290, 0),
        others: &[guide(372, 0)],
        relief: &[(321, 130), (322, 166), (347, 166), (348, 130)],
        blocks: &[rock(322, 166, 347, 180), lava(322, 160, 347, 165)],
        ..PLAIN
    }),
];
