use super::{PLAIN, area, bedrock, guide, hole, lava, rock, seconds, spot, step, target, water};
use crate::tutorial::level::Subject;
use crate::tutorial::mission::{Goal, Mission, Signal, Step, Tip};
use crate::vehicle::VehicleKind;

const BOARD: &[Tip] = &[Tip::Move, Tip::Board];
const ROLL: &[Tip] = &[Tip::Move, Tip::Board, Tip::Drive];
const SHELL: &[Tip] = &[Tip::Move, Tip::Board, Tip::Aim, Tip::Fire, Tip::Drive];
const FLY: &[Tip] = &[Tip::Move, Tip::Board, Tip::Fly];
const STRAFE: &[Tip] = &[Tip::Move, Tip::Board, Tip::Fly, Tip::Fire];
const LAND: &[Tip] = &[Tip::Move, Tip::Board, Tip::Fly, Tip::Leave];

const TUNNEL: &[Tip] = &[Tip::Move, Tip::Board, Tip::Drive, Tip::Fire];

const DIVE: &[Tip] = &[Tip::Move, Tip::Board, Tip::Fly, Tip::Point, Tip::Fire];
const ESCAPE: &[Tip] = &[Tip::Move, Tip::Board, Tip::Leave];

const fn board() -> Step {
    step(
        "Entrer dans le véhicule",
        Goal::See(Signal::Boarded, None),
        BOARD,
    )
}

const TANK: Mission = Mission {
    subject: Subject::Vehicle(VehicleKind::Tank),
    start: spot(290, 0),
    vehicle: Some((VehicleKind::Tank, spot(250, 0))),
    ..PLAIN
};

const HELICOPTER: Mission = Mission {
    subject: Subject::Vehicle(VehicleKind::Helicopter),
    start: spot(290, 0),
    vehicle: Some((VehicleKind::Helicopter, spot(244, 0))),
    ..PLAIN
};

const BORER: Mission = Mission {
    subject: Subject::Vehicle(VehicleKind::Borer),
    start: spot(290, 0),
    vehicle: Some((VehicleKind::Borer, spot(250, 0))),
    ..PLAIN
};

const SUBMARINE: Mission = Mission {
    subject: Subject::Vehicle(VehicleKind::Submarine),
    start: spot(284, 0),
    vehicle: Some((VehicleKind::Submarine, spot(230, 131))),
    ..PLAIN
};

pub(super) static VEHICLES: [(Subject, [Mission; 3]); 4] = [
    (
        TANK.subject,
        [
            Mission {
                title: "Premier obus",
                hint: "Entrer, baisser le canon de 5 degrés et tirer",
                steps: &[
                    board(),
                    step("Détruire la cible au canon", Goal::Destroy, SHELL),
                ],
                others: &[target(348, 0, 15)],
                par: seconds(15),
                ..TANK
            },
            Mission {
                title: "Deux obus",
                hint: "Rouler dans la zone, puis tirer deux obus, canon baissé de 5 degrés",
                steps: &[
                    board(),
                    step(
                        "Rouler jusqu'à la zone en franchissant le muret",
                        Goal::Reach(area(318, 104, 348, 132)),
                        ROLL,
                    ),
                    step("Détruire les deux cibles au canon", Goal::Destroy, SHELL),
                ],
                others: &[target(388, 0, 15), target(408, 0, 15)],
                blocks: &[rock(290, 126, 295, 129)],
                landmark: area(290, 126, 295, 129),
                par: seconds(15),
                ..TANK
            },
            Mission {
                title: "Derrière la colline",
                hint: "Rouler au pied de la colline, baisser le canon de 10 degrés et tirer",
                steps: &[
                    board(),
                    step("Toucher la cible cachée", Goal::Destroy, SHELL),
                ],
                others: &[target(400, 0, 8)],
                relief: &[(0, 130), (290, 130), (312, 116), (328, 116), (350, 130)],
                landmark: area(290, 108, 362, 130),
                wind: -5,
                turns: Some(3),
                unhurt: true,
                par: seconds(15),
                ..TANK
            },
        ],
    ),
    (
        HELICOPTER.subject,
        [
            Mission {
                title: "Premier vol",
                hint: "Monter haut, puis voler droit vers la droite jusqu'à la zone",
                steps: &[
                    board(),
                    step(
                        "Voler jusqu'à la zone, au-dessus de la lave",
                        Goal::Reach(area(340, 60, 372, 92)),
                        FLY,
                    ),
                ],
                others: &[guide(390, 0)],
                blocks: &[rock(300, 130, 336, 140), lava(304, 130, 332, 136)],
                landmark: area(304, 130, 332, 136),
                par: seconds(15),
                ..HELICOPTER
            },
            Mission {
                title: "Le défilé",
                hint: "Monter face au passage, le traverser, puis tirer au-dessus de la cible",
                steps: &[
                    board(),
                    step(
                        "Passer entre les deux rochers",
                        Goal::Reach(area(336, 68, 362, 106)),
                        FLY,
                    ),
                    step("Cribler la cible au-delà du défilé", Goal::Destroy, STRAFE),
                ],
                others: &[target(376, 0, 15)],
                blocks: &[rock(308, 48, 320, 72), rock(308, 108, 320, 129)],
                landmark: area(308, 48, 320, 129),
                par: seconds(15),
                ..HELICOPTER
            },
            Mission {
                title: "Aller et retour",
                hint: "Cribler à gauche du pic, le survoler pour l'autre cible, puis se poser",
                steps: &[
                    board(),
                    step("Cribler de chaque côté du pic", Goal::Destroy, STRAFE),
                    step(
                        "Se poser dans la zone",
                        Goal::See(Signal::Landed, Some(area(354, 108, 394, 132))),
                        LAND,
                    ),
                ],
                start: spot(232, 0),
                others: &[target(286, 0, 15), target(336, 0, 15)],
                blocks: &[rock(304, 80, 316, 129)],
                landmark: area(304, 80, 316, 129),
                turns: Some(1),
                par: seconds(15),
                ..HELICOPTER
            },
        ],
    ),
    (
        BORER.subject,
        [
            Mission {
                title: "Percer la butte",
                hint: "Entrer, lancer le forage et garder le cap vers la droite",
                steps: &[
                    board(),
                    step(
                        "Forer la butte jusqu'à la zone",
                        Goal::Reach(area(348, 104, 384, 132)),
                        TUNNEL,
                    ),
                ],
                others: &[guide(396, 0)],
                blocks: &[rock(300, 100, 336, 129)],
                landmark: area(300, 100, 336, 129),
                par: seconds(15),
                ..BORER
            },
            Mission {
                title: "Droit au but",
                hint: "Forer en descendant vers la droite, puis avancer à plat jusqu'à la cible",
                steps: &[
                    board(),
                    step(
                        "Creuser vers le bas pour broyer la cible",
                        Goal::Destroy,
                        TUNNEL,
                    ),
                ],
                others: &[target(362, 142, 30)],
                blocks: &[rock(310, 96, 390, 129), hole(334, 140, 380, 159)],
                landmark: area(334, 140, 380, 159),
                par: seconds(15),
                ..BORER
            },
            Mission {
                title: "Le bunker",
                hint: "Forer en descendant jusque sous le mur, puis avancer tout droit sur la cible",
                steps: &[
                    board(),
                    step("Entrer par-dessous et broyer", Goal::Destroy, TUNNEL),
                ],
                others: &[target(360, 138, 30)],
                blocks: &[
                    bedrock(330, 100, 335, 134),
                    bedrock(372, 100, 377, 157),
                    bedrock(330, 96, 377, 101),
                    bedrock(345, 154, 377, 157),
                    hole(350, 138, 372, 153),
                ],
                start: spot(302, 0),
                vehicle: Some((VehicleKind::Borer, spot(262, 0))),
                landmark: area(330, 96, 377, 157),
                turns: Some(1),
                par: seconds(15),
                ..BORER
            },
        ],
    ),
    (
        SUBMARINE.subject,
        [
            Mission {
                title: "Trois coups",
                hint: "Embarquer, puis désigner chaque cible et tirer",
                steps: &[
                    board(),
                    step(
                        "Plonger, puis tirer sur les trois cibles",
                        Goal::Destroy,
                        DIVE,
                    ),
                ],
                others: &[target(296, 0, 15), target(320, 0, 15), target(344, 0, 15)],
                blocks: &[
                    rock(194, 130, 265, 169),
                    hole(198, 130, 261, 130),
                    water(198, 131, 261, 165),
                ],
                landmark: area(198, 131, 261, 165),
                par: seconds(15),
                ..SUBMARINE
            },
            Mission {
                title: "Derrière la falaise",
                hint: "Désigner chaque cible derrière la falaise et tirer : les missiles passent au-dessus",
                steps: &[
                    board(),
                    step(
                        "Tirer par-dessus la falaise depuis le bassin",
                        Goal::Destroy,
                        DIVE,
                    ),
                ],
                others: &[target(322, 0, 15), target(346, 0, 15)],
                blocks: &[
                    rock(194, 130, 265, 169),
                    hole(198, 130, 261, 130),
                    water(198, 131, 261, 165),
                    rock(292, 60, 304, 129),
                ],
                landmark: area(292, 60, 304, 129),
                wind: 8,
                par: seconds(15),
                ..SUBMARINE
            },
            Mission {
                title: "Passer le tunnel",
                hint: "Plonger sous le mur, remonter, frapper chaque cible, puis sortir et courir à droite",
                steps: &[
                    board(),
                    step(
                        "Passer sous le mur par le tunnel",
                        Goal::Reach(area(284, 108, 318, 150)),
                        DIVE,
                    ),
                    step("Frapper les cibles du bassin", Goal::Destroy, DIVE),
                    step(
                        "Sortir du navire et courir à l'abri",
                        Goal::See(Signal::Scuttled, Some(area(340, 108, 392, 132))),
                        ESCAPE,
                    ),
                ],
                start: spot(230, 0),
                vehicle: Some((VehicleKind::Submarine, spot(238, 131))),
                others: &[
                    target(340, 0, 15),
                    target(364, 0, 15),
                    target(388, 0, 15),
                    guide(274, 0),
                ],
                blocks: &[
                    rock(224, 130, 396, 169),
                    hole(236, 130, 316, 130),
                    water(236, 131, 316, 165),
                    rock(270, 96, 280, 150),
                ],
                landmark: area(270, 96, 280, 150),
                unhurt: true,
                par: seconds(40),
                ..SUBMARINE
            },
        ],
    ),
];
