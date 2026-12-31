use super::lesson::{Effect, Lesson, Task};
use crate::mapgen::arena::Block;
use sf_core::IRect;
use sf_sim::Material::{
    self, Acid, Dirt, Empty, Gunpowder, Ice, Lava, Obsidian, Oil, Rock, Sand, Water, Wood,
};

const fn area(min_x: i32, min_y: i32, max_x: i32, max_y: i32) -> IRect {
    IRect::new(min_x, min_y, max_x, max_y)
}

const fn block(min_x: i32, min_y: i32, max_x: i32, max_y: i32, material: Material) -> Block {
    Block::new(area(min_x, min_y, max_x, max_y), material)
}

const fn task(
    text: &'static str,
    goal: Effect,
    brush: IRect,
    palette: &'static [Material],
) -> Task {
    Task {
        text,
        hint: "",
        goal,
        brush,
        palette,
        blast: false,
    }
}

const fn blasting(task: Task) -> Task {
    Task {
        blast: true,
        ..task
    }
}

const fn hinted(hint: &'static str, task: Task) -> Task {
    Task { hint, ..task }
}

pub static LESSONS: [Lesson; 10] = [
    Lesson {
        element: Rock,
        title: "Au-dessus de la lave",
        fact: "Solide, elle ne brûle pas",
        tasks: &[hinted(
            "Peindre un pont d'une rive à l'autre, au-dessus de la lave",
            task(
                "Relier les deux rives",
                Effect::Span(area(60, 78, 119, 90), Rock),
                area(48, 60, 131, 90),
                &[Rock],
            ),
        )],
        scene: &[
            block(60, 84, 119, 103, Empty),
            block(60, 92, 119, 103, Lava),
        ],
    },
    Lesson {
        element: Dirt,
        title: "Le remblai",
        fact: "Solide, mais facile à creuser",
        tasks: &[
            hinted(
                "Peindre de la terre dans le fossé jusqu'à le remplir à ras bord",
                task(
                    "Combler le fossé",
                    Effect::AtLeast(area(40, 84, 79, 99), Dirt, 544),
                    area(32, 60, 87, 99),
                    &[Dirt],
                ),
            ),
            hinted(
                "Toucher la butte à la base pour y poser des charges, jusqu'à la percer",
                blasting(task(
                    "Percer la butte à l'explosif",
                    Effect::AtMost(area(115, 56, 134, 83), Dirt, 84),
                    area(100, 40, 149, 90),
                    &[],
                )),
            ),
        ],
        scene: &[block(40, 84, 79, 99, Empty), block(115, 56, 134, 83, Dirt)],
    },
    Lesson {
        element: Sand,
        title: "L'entonnoir",
        fact: "Il coule et forme des talus",
        tasks: &[
            hinted(
                "Verser le sable au-dessus de l'entonnoir : il coule seul dans le bac",
                task(
                    "Remplir le bac par l'entonnoir",
                    Effect::AtLeast(area(20, 84, 59, 99), Sand, 384),
                    area(16, 20, 63, 57),
                    &[Sand],
                ),
            ),
            hinted(
                "Verser beaucoup de sable dans le bassin : il coule au fond et chasse l'eau",
                task(
                    "Combler le bassin",
                    Effect::AtLeast(area(110, 84, 149, 99), Sand, 448),
                    area(108, 40, 151, 99),
                    &[Sand],
                ),
            ),
        ],
        scene: &[
            block(20, 84, 59, 99, Empty),
            block(20, 58, 23, 59, Rock),
            block(22, 60, 25, 61, Rock),
            block(24, 62, 27, 63, Rock),
            block(26, 64, 29, 65, Rock),
            block(28, 66, 31, 67, Rock),
            block(30, 68, 33, 69, Rock),
            block(32, 70, 35, 71, Rock),
            block(56, 58, 59, 59, Rock),
            block(54, 60, 57, 61, Rock),
            block(52, 62, 55, 63, Rock),
            block(50, 64, 53, 65, Rock),
            block(48, 66, 51, 67, Rock),
            block(46, 68, 49, 69, Rock),
            block(44, 70, 47, 71, Rock),
            block(110, 84, 149, 99, Water),
        ],
    },
    Lesson {
        element: Gunpowder,
        title: "La brèche",
        fact: "Une étincelle et tout saute",
        tasks: &[
            hinted(
                "Peindre la poudre au pied du mur, en un tas bien épais",
                task(
                    "Tasser la poudre contre le mur",
                    Effect::AtLeast(area(88, 72, 99, 83), Gunpowder, 80),
                    area(70, 40, 99, 83),
                    &[Gunpowder],
                ),
            ),
            hinted(
                "Verser un peu de lave sur la poudre, puis regarder le mur sauter",
                task(
                    "L'allumer avec de la lave",
                    Effect::AtMost(area(100, 68, 111, 83), Dirt, 76),
                    area(60, 40, 111, 83),
                    &[Gunpowder, Lava],
                ),
            ),
        ],
        scene: &[block(100, 54, 111, 83, Dirt)],
    },
    Lesson {
        element: Wood,
        title: "La passerelle",
        fact: "Solide, mais il brûle",
        tasks: &[
            hinted(
                "Peindre une ligne de bois d'un bord à l'autre du trou",
                task(
                    "Construire une passerelle",
                    Effect::Span(area(65, 80, 114, 88), Wood),
                    area(55, 60, 124, 90),
                    &[Wood],
                ),
            ),
            hinted(
                "Verser la lave sur la passerelle et laisser le feu prendre",
                task(
                    "La brûler avec de la lave",
                    Effect::AtMost(area(55, 60, 124, 90), Wood, 30),
                    area(55, 40, 124, 90),
                    &[Lava],
                ),
            ),
        ],
        scene: &[block(65, 84, 114, 103, Empty)],
    },
    Lesson {
        element: Ice,
        title: "La fonte",
        fact: "Elle fond près de la chaleur",
        tasks: &[
            hinted(
                "Remplir de glace le cadre au-dessus de la pierre",
                task(
                    "Dresser un bloc de glace",
                    Effect::AtLeast(area(52, 46, 83, 65), Ice, 200),
                    area(52, 40, 83, 65),
                    &[Ice],
                ),
            ),
            hinted(
                "Verser de la lave sur le bloc de glace jusqu'à le faire fondre",
                task(
                    "Le faire fondre avec de la lave",
                    Effect::Fewer(area(52, 40, 83, 65), Ice, 40),
                    area(52, 30, 83, 65),
                    &[Lava],
                ),
            ),
        ],
        scene: &[
            block(50, 66, 83, 83, Rock),
            block(50, 60, 51, 65, Rock),
            block(84, 84, 129, 99, Empty),
        ],
    },
    Lesson {
        element: Water,
        title: "Le refroidissement",
        fact: "Elle éteint et refroidit",
        tasks: &[
            hinted(
                "Verser l'eau sur la plateforme de gauche : elle coule jusqu'au bassin",
                task(
                    "Remplir le bassin",
                    Effect::AtLeast(area(80, 84, 119, 99), Water, 448),
                    area(0, 10, 39, 39),
                    &[Water],
                ),
            ),
            hinted(
                "Verser de l'eau au-dessus de la lave pour la changer en obsidienne",
                task(
                    "Refroidir la lave",
                    Effect::AtLeast(area(130, 80, 169, 87), Obsidian, 14),
                    area(128, 20, 175, 83),
                    &[Water],
                ),
            ),
        ],
        scene: &[
            block(0, 40, 39, 83, Rock),
            block(40, 62, 79, 83, Rock),
            block(80, 84, 119, 99, Empty),
            block(122, 20, 127, 83, Rock),
            block(130, 84, 169, 95, Lava),
        ],
    },
    Lesson {
        element: Oil,
        title: "La nappe",
        fact: "Elle flotte et s'enflamme",
        tasks: &[
            hinted(
                "Verser de l'huile sur l'eau, d'un bord à l'autre",
                task(
                    "Couvrir l'eau d'huile",
                    Effect::Span(area(60, 80, 119, 91), Oil),
                    area(60, 60, 119, 87),
                    &[Oil],
                ),
            ),
            hinted(
                "Verser un peu de lave sur la nappe d'huile pour l'enflammer",
                task(
                    "L'enflammer avec de la lave",
                    Effect::AtMost(area(60, 60, 119, 99), Oil, 50),
                    area(60, 40, 119, 99),
                    &[Lava],
                ),
            ),
        ],
        scene: &[
            block(56, 72, 59, 83, Rock),
            block(120, 72, 123, 83, Rock),
            block(60, 84, 119, 91, Empty),
            block(60, 92, 119, 99, Water),
        ],
    },
    Lesson {
        element: Lava,
        title: "Feu et pierre",
        fact: "Elle brûle et devient obsidienne",
        tasks: &[
            hinted(
                "Verser de la lave sur le toit de la cabane, puis attendre",
                task(
                    "Brûler la cabane",
                    Effect::AtMost(area(76, 60, 103, 83), Wood, 40),
                    area(64, 30, 115, 83),
                    &[Lava],
                ),
            ),
            hinted(
                "Verser de la lave, puis de l'eau dessus, pour faire de l'obsidienne",
                task(
                    "La figer avec de l'eau",
                    Effect::AtLeast(area(40, 72, 139, 87), Obsidian, 40),
                    area(40, 30, 139, 83),
                    &[Lava, Water],
                ),
            ),
        ],
        scene: &[
            block(76, 60, 103, 63, Wood),
            block(78, 64, 81, 83, Wood),
            block(98, 64, 101, 83, Wood),
        ],
    },
    Lesson {
        element: Acid,
        title: "Le perçage",
        fact: "Il ronge tout, sauf le socle",
        tasks: &[hinted(
            "Verser beaucoup d'acide dans la zone, entre les murets, pour percer la dalle",
            task(
                "Ouvrir le sol à l'acide",
                Effect::AtLeast(area(80, 96, 99, 103), Acid, 8),
                area(80, 50, 99, 87),
                &[Acid],
            ),
        )],
        scene: &[
            block(76, 72, 79, 83, Rock),
            block(100, 72, 103, 83, Rock),
            block(80, 84, 99, 87, Empty),
            block(80, 96, 99, 103, Empty),
        ],
    },
];
