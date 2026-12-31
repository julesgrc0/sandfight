use super::{
    AIM_AND_FIRE, PLAIN, TRAVEL, area, guide, hole, lava, levels, rock, seconds, spot, step,
    target, wood,
};
use crate::tutorial::level::Subject;
use crate::tutorial::mission::Goal;
use crate::tutorial::mission::Mission;
use crate::tutorial::mission::Tip;
use crate::weapon::WeaponKind;
use sf_sim::Material;

pub(super) static MATERIALS: [(Subject, [Mission; 3]); 6] = [
    levels(
        Mission {
            subject: Subject::Weapon(WeaponKind::SandBomb),
            title: "Enseveli",
            steps: &[step(
                "Enterrer la cible dans le puits",
                Goal::Destroy,
                AIM_AND_FIRE,
            )],
            others: &[target(345, 0, 4)],
            relief: &[
                (327, 130),
                (341, 144),
                (342, 162),
                (348, 162),
                (349, 144),
                (363, 130),
            ],
            par: seconds(15),
            ..PLAIN
        },
        Mission {
            subject: Subject::Weapon(WeaponKind::SandBomb),
            title: "Enseveli",
            landmark: area(354, 108, 380, 129),
            steps: &[step(
                "Enterrer la cible dans le puits",
                Goal::Destroy,
                AIM_AND_FIRE,
            )],
            ammo: 3,
            others: &[target(365, 0, 4)],
            blocks: &[
                rock(354, 116, 380, 129),
                rock(354, 108, 357, 115),
                rock(377, 108, 380, 115),
            ],
            par: seconds(15),
            ..PLAIN
        },
        Mission {
            subject: Subject::Weapon(WeaponKind::SandBomb),
            title: "Enseveli",
            landmark: area(316, 130, 355, 145),
            steps: &[
                step(
                    "Combler le fossé",
                    Goal::AtLeast(area(316, 130, 355, 135), Material::Sand, 160),
                    AIM_AND_FIRE,
                ),
                step(
                    "Rejoindre l'instructeur",
                    Goal::Reach(area(372, 112, 396, 131)),
                    TRAVEL,
                ),
            ],
            ammo: 2,
            start: spot(290, 0),
            others: &[guide(382, 0)],
            relief: &[(315, 130), (316, 146), (355, 146), (356, 130)],
            blocks: &[rock(316, 146, 355, 160), lava(316, 140, 355, 145)],
            par: seconds(15),
            ..PLAIN
        },
    ),
    levels(
        Mission {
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
            par: seconds(25),
            ..PLAIN
        },
        Mission {
            subject: Subject::Weapon(WeaponKind::WaterBomb),
            title: "Sang-froid",
            steps: &[
                step(
                    "Refroidir la lave",
                    Goal::AtLeast(area(325, 112, 379, 124), Material::Obsidian, 45),
                    AIM_AND_FIRE,
                ),
                step(
                    "Rejoindre l'instructeur",
                    Goal::Reach(area(407, 112, 431, 131)),
                    TRAVEL,
                ),
            ],
            ammo: 3,
            others: &[guide(417, 0)],
            relief: &[(297, 130), (317, 114), (387, 114), (407, 130)],
            blocks: &[
                rock(320, 114, 384, 128),
                hole(325, 112, 379, 115),
                lava(325, 116, 379, 122),
            ],
            par: seconds(15),
            ..PLAIN
        },
        Mission {
            subject: Subject::Weapon(WeaponKind::WaterBomb),
            title: "Sang-froid",
            steps: &[
                step(
                    "Refroidir la lave",
                    Goal::AtLeast(area(322, 112, 348, 124), Material::Obsidian, 22),
                    AIM_AND_FIRE,
                ),
                step(
                    "Refroidir la lave",
                    Goal::AtLeast(area(392, 112, 418, 124), Material::Obsidian, 22),
                    AIM_AND_FIRE,
                ),
                step(
                    "Rejoindre l'instructeur",
                    Goal::Reach(area(436, 112, 460, 131)),
                    TRAVEL,
                ),
            ],
            ammo: 3,
            start: spot(296, 0),
            others: &[guide(446, 0)],
            relief: &[(302, 130), (318, 114), (422, 114), (440, 130)],
            blocks: &[
                rock(320, 114, 420, 128),
                hole(322, 112, 348, 115),
                lava(322, 116, 348, 122),
                rock(367, 104, 373, 113),
                hole(392, 112, 418, 115),
                lava(392, 116, 418, 122),
            ],
            par: seconds(15),
            ..PLAIN
        },
    ),
    levels(
        Mission {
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
            par: seconds(15),
            ..PLAIN
        },
        Mission {
            subject: Subject::Weapon(WeaponKind::LavaCocktail),
            title: "Au feu",
            landmark: area(360, 84, 400, 129),
            steps: &[step(
                "Brûler la cabane et son occupant",
                Goal::Destroy,
                AIM_AND_FIRE,
            )],
            ammo: 3,
            others: &[target(382, 118, 15)],
            blocks: &[
                rock(360, 84, 364, 129),
                wood(370, 112, 371, 129),
                wood(397, 112, 398, 129),
                wood(368, 109, 400, 111),
            ],
            par: seconds(15),
            ..PLAIN
        },
        Mission {
            subject: Subject::Weapon(WeaponKind::LavaCocktail),
            title: "Au feu",
            landmark: area(326, 109, 414, 129),
            steps: &[step("Brûler les deux cabanes", Goal::Destroy, AIM_AND_FIRE)],
            ammo: 2,
            wind: 5,
            others: &[target(338, 118, 15), target(398, 118, 15)],
            blocks: &[
                wood(326, 112, 327, 129),
                wood(353, 112, 354, 129),
                wood(324, 109, 356, 111),
                wood(384, 112, 385, 129),
                wood(413, 112, 414, 129),
                wood(382, 109, 416, 111),
            ],
            par: seconds(15),
            ..PLAIN
        },
    ),
    levels(
        Mission {
            subject: Subject::Weapon(WeaponKind::AcidFlask),
            landmark: area(364, 130, 388, 167),
            title: "Bain d'acide",
            steps: &[step(
                "Verser l'acide sur le pont",
                Goal::Destroy,
                AIM_AND_FIRE,
            )],
            start: spot(296, 0),
            others: &[target(376, 118, 6)],
            relief: &[(366, 130), (367, 170), (385, 170), (386, 130)],
            blocks: &[
                rock(367, 168, 385, 184),
                lava(367, 158, 385, 167),
                wood(364, 130, 388, 132),
            ],
            par: seconds(15),
            ..PLAIN
        },
        Mission {
            subject: Subject::Weapon(WeaponKind::AcidFlask),
            title: "Bain d'acide",
            landmark: area(388, 130, 412, 167),
            steps: &[step(
                "Verser l'acide sur le pont",
                Goal::Destroy,
                AIM_AND_FIRE,
            )],
            ammo: 3,
            start: spot(277, 0),
            others: &[target(400, 118, 6)],
            relief: &[(390, 130), (391, 170), (409, 170), (410, 130)],
            blocks: &[
                rock(391, 168, 409, 184),
                lava(391, 158, 409, 167),
                wood(388, 130, 412, 140),
            ],
            par: seconds(15),
            ..PLAIN
        },
        Mission {
            subject: Subject::Weapon(WeaponKind::AcidFlask),
            title: "Bain d'acide",
            landmark: area(362, 104, 390, 129),
            steps: &[step(
                "Percer le plafond à l'acide",
                Goal::Destroy,
                AIM_AND_FIRE,
            )],
            ammo: 1,
            others: &[target(374, 118, 6)],
            blocks: &[
                rock(362, 110, 365, 129),
                rock(387, 110, 390, 129),
                wood(362, 108, 390, 109),
            ],
            par: seconds(15),
            ..PLAIN
        },
    ),
    levels(
        Mission {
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
            par: seconds(15),
            ..PLAIN
        },
        Mission {
            subject: Subject::Weapon(WeaponKind::RockWall),
            title: "Le pont",
            landmark: area(322, 130, 355, 165),
            steps: &[
                step(
                    "Poser un mur au-dessus du vide",
                    Goal::AtLeast(area(322, 110, 355, 129), Material::Rock, 70),
                    &[Tip::Move, Tip::Aim, Tip::Fire],
                ),
                step(
                    "Rejoindre l'instructeur",
                    Goal::Reach(area(370, 112, 394, 131)),
                    TRAVEL,
                ),
            ],
            ammo: 3,
            start: spot(290, 0),
            others: &[guide(380, 0)],
            relief: &[(321, 130), (322, 166), (355, 166), (356, 130)],
            blocks: &[rock(322, 166, 355, 180), lava(322, 160, 355, 165)],
            par: seconds(15),
            ..PLAIN
        },
        Mission {
            subject: Subject::Weapon(WeaponKind::RockWall),
            title: "Le pont",
            landmark: area(300, 92, 372, 129),
            steps: &[
                step(
                    "Poser un mur pour monter",
                    Goal::AtLeast(area(300, 86, 339, 129), Material::Rock, 30),
                    &[Tip::Move, Tip::Aim, Tip::Fire],
                ),
                step(
                    "Rejoindre l'instructeur",
                    Goal::Reach(area(346, 72, 372, 93)),
                    TRAVEL,
                ),
            ],
            ammo: 2,
            start: spot(290, 0),
            others: &[guide(360, 0)],
            relief: &[(339, 130), (340, 92)],
            blocks: &[rock(340, 92, 344, 129)],
            par: seconds(15),
            ..PLAIN
        },
    ),
    levels(
        Mission {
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
            par: seconds(15),
            ..PLAIN
        },
        Mission {
            subject: Subject::Weapon(WeaponKind::Girder),
            title: "La poutre",
            landmark: area(322, 112, 347, 165),
            steps: &[
                step(
                    "Poser une poutre au-dessus du vide",
                    Goal::AtLeast(area(322, 108, 347, 135), Material::Rock, 60),
                    &[Tip::Point, Tip::Aim, Tip::Fire],
                ),
                step(
                    "Rejoindre l'instructeur",
                    Goal::Reach(area(362, 94, 386, 115)),
                    TRAVEL,
                ),
            ],
            ammo: 3,
            start: spot(290, 0),
            others: &[guide(372, 0)],
            relief: &[(321, 130), (322, 166), (347, 166), (348, 112)],
            blocks: &[rock(322, 166, 347, 180), lava(322, 160, 347, 165)],
            par: seconds(15),
            ..PLAIN
        },
        Mission {
            subject: Subject::Weapon(WeaponKind::Girder),
            title: "La poutre",
            landmark: area(322, 130, 371, 165),
            steps: &[
                step(
                    "Poser une poutre au-dessus du vide",
                    Goal::AtLeast(area(322, 128, 371, 135), Material::Rock, 180),
                    &[Tip::Point, Tip::Aim, Tip::Fire],
                ),
                step(
                    "Rejoindre l'instructeur",
                    Goal::Reach(area(386, 112, 410, 131)),
                    TRAVEL,
                ),
            ],
            ammo: 2,
            start: spot(290, 0),
            others: &[guide(396, 0)],
            relief: &[(321, 130), (322, 166), (371, 166), (372, 130)],
            blocks: &[rock(322, 166, 371, 180), lava(322, 160, 371, 165)],
            par: seconds(15),
            ..PLAIN
        },
    ),
];
