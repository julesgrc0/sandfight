use super::mission::{Actor, Goal, Mission, Role, Signal, Spot, Step, Tip};
use crate::mapgen::arena::Block;
use crate::weapon::WeaponKind;
use sf_core::IRect;
use sf_sim::Material;

const FLAT: &[(i32, i32)] = &[(0, 130)];

const fn spot(x: i32, y: i32) -> Spot {
    Spot { x, y }
}

const fn target(x: i32, y: i32, hp: i32) -> Actor {
    Actor {
        spot: spot(x, y),
        hp,
        role: Role::Target,
    }
}

const fn guide(x: i32, y: i32) -> Actor {
    Actor {
        spot: spot(x, y),
        hp: 100,
        role: Role::Guide,
    }
}

const AIM_AND_FIRE: &[Tip] = &[Tip::Aim, Tip::Fire];
const THROW: &[Tip] = &[Tip::Aim, Tip::Fire, Tip::Fuse];
const POINT: &[Tip] = &[Tip::Point, Tip::Fire];
const APPROACH: &[Tip] = &[Tip::Move, Tip::Fire];
const TRAVEL: &[Tip] = &[Tip::Move, Tip::Jump];

const fn step(text: &'static str, goal: Goal, tips: &'static [Tip]) -> Step {
    Step { text, goal, tips }
}

const fn area(min_x: i32, min_y: i32, max_x: i32, max_y: i32) -> IRect {
    IRect::new(min_x, min_y, max_x, max_y)
}

const fn hole(min_x: i32, min_y: i32, max_x: i32, max_y: i32) -> Block {
    Block::new(area(min_x, min_y, max_x, max_y), Material::Empty)
}

const fn rock(min_x: i32, min_y: i32, max_x: i32, max_y: i32) -> Block {
    Block::new(area(min_x, min_y, max_x, max_y), Material::Rock)
}

const fn wood(min_x: i32, min_y: i32, max_x: i32, max_y: i32) -> Block {
    Block::new(area(min_x, min_y, max_x, max_y), Material::Wood)
}

const fn lava(min_x: i32, min_y: i32, max_x: i32, max_y: i32) -> Block {
    Block::new(area(min_x, min_y, max_x, max_y), Material::Lava)
}

const PLAIN: Mission = Mission {
    weapon: WeaponKind::Rocket,
    title: "",
    steps: &[],
    unhurt: false,
    landmark: IRect::EMPTY,
    also: None,
    start: spot(280, 0),
    others: &[],
    relief: FLAT,
    blocks: &[],
    mines: &[],
};

pub static MISSIONS: [Mission; WeaponKind::COUNT] = [
    Mission {
        weapon: WeaponKind::Rocket,
        title: "Tir en cloche",
        steps: &[step("Toucher les deux cibles", Goal::Destroy, AIM_AND_FIRE)],
        others: &[target(340, 0, 15), target(435, 0, 15)],
        relief: &[(395, 130), (415, 108), (455, 108), (475, 130)],
        ..PLAIN
    },
    Mission {
        weapon: WeaponKind::Grenade,
        title: "Au fond du trou",
        steps: &[step("Lancer la grenade dans le trou", Goal::Destroy, THROW)],
        others: &[target(371, 0, 20)],
        relief: &[(354, 130), (355, 158), (387, 158), (388, 130)],
        ..PLAIN
    },
    Mission {
        weapon: WeaponKind::Rifle,
        title: "Deux balles",
        steps: &[step("Abattre les deux cibles", Goal::Destroy, AIM_AND_FIRE)],
        others: &[target(347, 0, 8), target(397, 0, 8)],
        blocks: &[rock(345, 112, 353, 131), rock(395, 92, 403, 131)],
        ..PLAIN
    },
    Mission {
        weapon: WeaponKind::Dynamite,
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
    },
    Mission {
        weapon: WeaponKind::Drill,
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
    },
    Mission {
        weapon: WeaponKind::Airstrike,
        landmark: area(345, 62, 365, 130),
        title: "Derrière la montagne",
        steps: &[step("Désigner les trois cibles", Goal::Destroy, POINT)],
        start: spot(287, 0),
        others: &[target(418, 0, 15), target(434, 0, 15), target(450, 0, 15)],
        relief: &[(305, 130), (345, 62), (365, 62), (405, 130)],
        ..PLAIN
    },
    Mission {
        weapon: WeaponKind::SandBomb,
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
    },
    Mission {
        weapon: WeaponKind::WaterBomb,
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
    },
    Mission {
        weapon: WeaponKind::LavaCocktail,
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
    },
    Mission {
        weapon: WeaponKind::AcidFlask,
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
    },
    Mission {
        weapon: WeaponKind::Teleporter,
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
    },
    Mission {
        weapon: WeaponKind::Mine,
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
    },
    Mission {
        weapon: WeaponKind::RockWall,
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
    },
    Mission {
        weapon: WeaponKind::Fist,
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
    },
    Mission {
        weapon: WeaponKind::Grapple,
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
    },
    Mission {
        weapon: WeaponKind::TimePill,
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
    },
    Mission {
        weapon: WeaponKind::AtomicBomb,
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
    },
    Mission {
        weapon: WeaponKind::XRay,
        title: "À travers la roche",
        steps: &[step(
            "Toucher les deux cibles cachées",
            Goal::Destroy,
            AIM_AND_FIRE,
        )],
        others: &[target(356, 150, 30), target(393, 165, 30)],
        blocks: &[hole(346, 148, 370, 160), hole(383, 163, 407, 175)],
        ..PLAIN
    },
    Mission {
        weapon: WeaponKind::Clone,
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
    },
    Mission {
        weapon: WeaponKind::FragGrenade,
        title: "Éclats",
        steps: &[step("Toucher les trois cibles", Goal::Destroy, THROW)],
        others: &[target(350, 0, 8), target(375, 0, 8), target(400, 0, 8)],
        ..PLAIN
    },
    Mission {
        weapon: WeaponKind::Bubble,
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
    },
    Mission {
        weapon: WeaponKind::Bat,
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
    },
    Mission {
        weapon: WeaponKind::MachineGun,
        title: "Rafale",
        steps: &[step("Cribler la cible", Goal::Destroy, AIM_AND_FIRE)],
        others: &[target(330, 0, 20)],
        ..PLAIN
    },
    Mission {
        weapon: WeaponKind::Girder,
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
    },
    Mission {
        weapon: WeaponKind::BlessedGrenade,
        title: "Bénédiction",
        steps: &[step("Balayer les trois cibles", Goal::Destroy, THROW)],
        others: &[target(372, 0, 30), target(390, 0, 30), target(408, 0, 30)],
        ..PLAIN
    },
    Mission {
        weapon: WeaponKind::Banana,
        title: "Le régime",
        steps: &[step("Toucher les deux cibles", Goal::Destroy, THROW)],
        others: &[target(372, 0, 10), target(408, 0, 10)],
        ..PLAIN
    },
    Mission {
        weapon: WeaponKind::Napalm,
        title: "Terre brûlée",
        steps: &[step("Arroser les trois cibles", Goal::Destroy, POINT)],
        others: &[target(368, 0, 8), target(380, 0, 8), target(392, 0, 8)],
        ..PLAIN
    },
    Mission {
        weapon: WeaponKind::Sheep,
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
    },
    Mission {
        weapon: WeaponKind::HomingMissile,
        landmark: area(352, 76, 364, 130),
        title: "Tête chercheuse",
        steps: &[step(
            "Contourner le mur avec le missile",
            Goal::Destroy,
            &[Tip::Point, Tip::Aim, Tip::Fire],
        )],
        others: &[target(400, 0, 30)],
        blocks: &[rock(352, 76, 364, 130)],
        ..PLAIN
    },
];
