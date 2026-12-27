use serde::{Deserialize, Serialize};

#[repr(u8)]
#[derive(
    Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
pub enum Material {
    #[default]
    Empty = 0,
    Bedrock = 1,
    Rock = 2,
    Dirt = 3,
    Sand = 4,
    Gunpowder = 5,
    Wood = 6,
    Ice = 7,
    Water = 8,
    Oil = 9,
    Lava = 10,
    Acid = 11,
    Fire = 12,
    Smoke = 13,
    Steam = 14,
    Obsidian = 15,
    Body = 16,
    Grass = 17,
    Leaves = 18,
    Snow = 19,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MaterialKind {
    Empty,
    Static,
    Powder,
    Liquid,
    Gas,
    Fire,
}

pub struct MaterialProps {
    pub kind: MaterialKind,
    pub density: u8,
    pub hardness: u8,
    pub flammability: u8,
    pub dispersion: u8,
    pub base_life: u8,
    pub paintable: bool,
    pub name_fr: &'static str,
    pub colors: [[u8; 4]; 4],
}

const TABLE: [MaterialProps; Material::COUNT] = [
    MaterialProps {
        kind: MaterialKind::Empty,
        density: 0,
        hardness: 0,
        flammability: 0,
        dispersion: 0,
        base_life: 0,
        paintable: false,
        name_fr: "Vide",
        colors: [[0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0]],
    },
    MaterialProps {
        kind: MaterialKind::Static,
        density: 255,
        hardness: 255,
        flammability: 0,
        dispersion: 0,
        base_life: 0,
        paintable: false,
        name_fr: "Socle",
        colors: [
            [38, 32, 48, 255],
            [46, 40, 58, 255],
            [54, 48, 66, 255],
            [32, 27, 42, 255],
        ],
    },
    MaterialProps {
        kind: MaterialKind::Static,
        density: 255,
        hardness: 200,
        flammability: 0,
        dispersion: 0,
        base_life: 0,
        paintable: true,
        name_fr: "Roche",
        colors: [
            [96, 102, 116, 255],
            [108, 114, 128, 255],
            [84, 90, 104, 255],
            [120, 126, 140, 255],
        ],
    },
    MaterialProps {
        kind: MaterialKind::Static,
        density: 255,
        hardness: 60,
        flammability: 0,
        dispersion: 0,
        base_life: 0,
        paintable: true,
        name_fr: "Terre",
        colors: [
            [110, 74, 48, 255],
            [122, 84, 54, 255],
            [98, 64, 42, 255],
            [132, 92, 60, 255],
        ],
    },
    MaterialProps {
        kind: MaterialKind::Powder,
        density: 150,
        hardness: 20,
        flammability: 0,
        dispersion: 0,
        base_life: 0,
        paintable: true,
        name_fr: "Sable",
        colors: [
            [226, 184, 106, 255],
            [236, 196, 120, 255],
            [214, 172, 94, 255],
            [244, 206, 134, 255],
        ],
    },
    MaterialProps {
        kind: MaterialKind::Powder,
        density: 140,
        hardness: 20,
        flammability: 255,
        dispersion: 0,
        base_life: 0,
        paintable: true,
        name_fr: "Poudre noire",
        colors: [
            [60, 56, 62, 255],
            [72, 66, 74, 255],
            [52, 48, 54, 255],
            [84, 78, 86, 255],
        ],
    },
    MaterialProps {
        kind: MaterialKind::Static,
        density: 255,
        hardness: 90,
        flammability: 12,
        dispersion: 0,
        base_life: 0,
        paintable: true,
        name_fr: "Bois",
        colors: [
            [140, 92, 52, 255],
            [152, 102, 58, 255],
            [126, 82, 46, 255],
            [164, 112, 66, 255],
        ],
    },
    MaterialProps {
        kind: MaterialKind::Static,
        density: 255,
        hardness: 70,
        flammability: 0,
        dispersion: 0,
        base_life: 0,
        paintable: true,
        name_fr: "Glace",
        colors: [
            [170, 214, 226, 255],
            [184, 226, 236, 255],
            [156, 202, 216, 255],
            [198, 236, 244, 255],
        ],
    },
    MaterialProps {
        kind: MaterialKind::Liquid,
        density: 100,
        hardness: 0,
        flammability: 0,
        dispersion: 5,
        base_life: 0,
        paintable: true,
        name_fr: "Eau",
        colors: [
            [44, 138, 150, 255],
            [52, 150, 162, 255],
            [38, 124, 138, 255],
            [62, 162, 172, 255],
        ],
    },
    MaterialProps {
        kind: MaterialKind::Liquid,
        density: 80,
        hardness: 0,
        flammability: 40,
        dispersion: 4,
        base_life: 0,
        paintable: true,
        name_fr: "Huile",
        colors: [
            [58, 44, 34, 255],
            [68, 52, 40, 255],
            [50, 38, 30, 255],
            [78, 60, 46, 255],
        ],
    },
    MaterialProps {
        kind: MaterialKind::Liquid,
        density: 200,
        hardness: 0,
        flammability: 0,
        dispersion: 1,
        base_life: 0,
        paintable: true,
        name_fr: "Lave",
        colors: [
            [236, 104, 32, 255],
            [248, 126, 44, 255],
            [222, 86, 26, 255],
            [255, 152, 60, 255],
        ],
    },
    MaterialProps {
        kind: MaterialKind::Liquid,
        density: 110,
        hardness: 0,
        flammability: 0,
        dispersion: 4,
        base_life: 0,
        paintable: true,
        name_fr: "Acide",
        colors: [
            [120, 200, 60, 255],
            [136, 214, 72, 255],
            [104, 184, 52, 255],
            [152, 226, 90, 255],
        ],
    },
    MaterialProps {
        kind: MaterialKind::Fire,
        density: 1,
        hardness: 0,
        flammability: 0,
        dispersion: 0,
        base_life: 40,
        paintable: false,
        name_fr: "Feu",
        colors: [
            [255, 170, 40, 255],
            [255, 120, 30, 255],
            [240, 80, 24, 255],
            [255, 214, 90, 255],
        ],
    },
    MaterialProps {
        kind: MaterialKind::Gas,
        density: 2,
        hardness: 0,
        flammability: 0,
        dispersion: 2,
        base_life: 90,
        paintable: false,
        name_fr: "Fum\u{e9}e",
        colors: [
            [90, 84, 92, 150],
            [100, 94, 102, 140],
            [80, 74, 82, 160],
            [110, 104, 112, 130],
        ],
    },
    MaterialProps {
        kind: MaterialKind::Gas,
        density: 3,
        hardness: 0,
        flammability: 0,
        dispersion: 2,
        base_life: 120,
        paintable: false,
        name_fr: "Vapeur",
        colors: [
            [226, 232, 240, 170],
            [214, 222, 232, 160],
            [236, 240, 248, 180],
            [204, 212, 224, 150],
        ],
    },
    MaterialProps {
        kind: MaterialKind::Static,
        density: 255,
        hardness: 230,
        flammability: 0,
        dispersion: 0,
        base_life: 0,
        paintable: false,
        name_fr: "Obsidienne",
        colors: [
            [34, 28, 46, 255],
            [44, 36, 60, 255],
            [28, 22, 38, 255],
            [56, 46, 76, 255],
        ],
    },
    MaterialProps {
        kind: MaterialKind::Static,
        density: 255,
        hardness: 255,
        flammability: 0,
        dispersion: 0,
        base_life: 0,
        paintable: false,
        name_fr: "Corps",
        colors: [[0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0]],
    },
    MaterialProps {
        kind: MaterialKind::Static,
        density: 255,
        hardness: 30,
        flammability: 60,
        dispersion: 0,
        base_life: 0,
        paintable: false,
        name_fr: "Herbe",
        colors: [
            [74, 160, 58, 255],
            [86, 174, 66, 255],
            [62, 144, 50, 255],
            [98, 188, 78, 255],
        ],
    },
    MaterialProps {
        kind: MaterialKind::Static,
        density: 255,
        hardness: 10,
        flammability: 120,
        dispersion: 0,
        base_life: 0,
        paintable: false,
        name_fr: "Feuillage",
        colors: [
            [44, 116, 52, 255],
            [52, 130, 60, 255],
            [36, 100, 44, 255],
            [62, 144, 68, 255],
        ],
    },
    MaterialProps {
        kind: MaterialKind::Powder,
        density: 60,
        hardness: 5,
        flammability: 0,
        dispersion: 0,
        base_life: 0,
        paintable: false,
        name_fr: "Neige",
        colors: [
            [240, 244, 250, 255],
            [230, 236, 246, 255],
            [250, 252, 255, 255],
            [220, 228, 240, 255],
        ],
    },
];

impl Material {
    pub const COUNT: usize = 20;

    pub const ALL: [Material; Material::COUNT] = [
        Material::Empty,
        Material::Bedrock,
        Material::Rock,
        Material::Dirt,
        Material::Sand,
        Material::Gunpowder,
        Material::Wood,
        Material::Ice,
        Material::Water,
        Material::Oil,
        Material::Lava,
        Material::Acid,
        Material::Fire,
        Material::Smoke,
        Material::Steam,
        Material::Obsidian,
        Material::Body,
        Material::Grass,
        Material::Leaves,
        Material::Snow,
    ];

    pub fn props(self) -> &'static MaterialProps {
        &PROPS[self as usize]
    }

    pub fn from_u8(v: u8) -> Option<Material> {
        Material::ALL.get(v as usize).copied()
    }

    pub fn kind(self) -> MaterialKind {
        KINDS[self as usize]
    }

    pub fn is_see_through(self) -> bool {
        matches!(self, Material::Empty | Material::Body)
    }

    pub fn is_paintable(self) -> bool {
        self.props().paintable
    }

    pub fn paintable() -> impl Iterator<Item = Material> {
        Material::ALL.into_iter().filter(|m| m.is_paintable())
    }
}

static PROPS: [MaterialProps; Material::COUNT] = TABLE;
static KINDS: [MaterialKind; Material::COUNT] = kinds();
static DISPLACED: [u32; Material::COUNT] = displaced();
static DISPERSIONS: [u8; Material::COUNT] = dispersions();
const IDLE: u32 = idle();
const SOLID: u32 = solid();
const FIXED: u32 = fixed();
pub(crate) const EMPTY_ONLY: u32 = 1 << Material::Empty as u32;
pub(crate) const UNBREAKABLE: u8 = 255;

const fn kinds() -> [MaterialKind; Material::COUNT] {
    let mut kinds = [MaterialKind::Empty; Material::COUNT];
    let mut index = 0;
    while index < Material::COUNT {
        kinds[index] = TABLE[index].kind;
        index += 1;
    }
    kinds
}

const fn dispersions() -> [u8; Material::COUNT] {
    let mut values = [0; Material::COUNT];
    let mut index = 0;
    while index < Material::COUNT {
        values[index] = TABLE[index].dispersion;
        index += 1;
    }
    values
}

const fn idle() -> u32 {
    let mut mask = 0;
    let mut index = 0;
    while index < Material::COUNT {
        if matches!(
            TABLE[index].kind,
            MaterialKind::Empty | MaterialKind::Static
        ) && index != Material::Ice as usize
        {
            mask |= 1 << index;
        }
        index += 1;
    }
    mask
}

const fn solid() -> u32 {
    let mut mask = 0;
    let mut index = 0;
    while index < Material::COUNT {
        if matches!(
            TABLE[index].kind,
            MaterialKind::Static | MaterialKind::Powder
        ) && index != Material::Body as usize
        {
            mask |= 1 << index;
        }
        index += 1;
    }
    mask
}

const fn fixed() -> u32 {
    let mut mask = 0;
    let mut index = 0;
    while index < Material::COUNT {
        if TABLE[index].hardness == UNBREAKABLE {
            mask |= 1 << index;
        }
        index += 1;
    }
    mask & SOLID
}

const fn displaced() -> [u32; Material::COUNT] {
    let mut masks = [0; Material::COUNT];
    let mut mover = 0;
    while mover < Material::COUNT {
        let mut target = 0;
        while target < Material::COUNT {
            let enters = match TABLE[target].kind {
                MaterialKind::Empty | MaterialKind::Gas | MaterialKind::Fire => true,
                MaterialKind::Liquid => TABLE[target].density < TABLE[mover].density,
                MaterialKind::Static | MaterialKind::Powder => false,
            };
            if enters {
                masks[mover] |= 1 << target;
            }
            target += 1;
        }
        mover += 1;
    }
    masks
}

impl Material {
    pub(crate) fn displaced(self) -> u32 {
        DISPLACED[self as usize]
    }

    pub(crate) fn dispersion(self) -> i32 {
        i32::from(DISPERSIONS[self as usize])
    }

    pub(crate) fn within(self, mask: u32) -> bool {
        mask >> (self as u32) & 1 != 0
    }

    pub(crate) fn solid_bit(self) -> u32 {
        SOLID >> (self as u32) & 1
    }

    pub(crate) fn fixed_bit(self) -> u32 {
        FIXED >> (self as u32) & 1
    }

    pub(crate) fn is_idle(self) -> bool {
        self.within(IDLE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn material_ids_are_stable() {
        let expected = [
            (Material::Empty, 0),
            (Material::Bedrock, 1),
            (Material::Rock, 2),
            (Material::Dirt, 3),
            (Material::Sand, 4),
            (Material::Gunpowder, 5),
            (Material::Wood, 6),
            (Material::Ice, 7),
            (Material::Water, 8),
            (Material::Oil, 9),
            (Material::Lava, 10),
            (Material::Acid, 11),
            (Material::Fire, 12),
            (Material::Smoke, 13),
            (Material::Steam, 14),
            (Material::Obsidian, 15),
            (Material::Body, 16),
            (Material::Grass, 17),
            (Material::Leaves, 18),
            (Material::Snow, 19),
        ];
        assert_eq!(expected.len(), Material::ALL.len());
        for (index, (material, id)) in expected.into_iter().enumerate() {
            assert_eq!(material as u8, id);
            assert_eq!(Material::ALL[index], material);
        }
        for v in 0..=19u8 {
            assert_eq!(Material::from_u8(v).map(|m| m as u8), Some(v));
        }
        for v in 20..=255u8 {
            assert_eq!(Material::from_u8(v), None);
        }
    }

    #[test]
    fn paintable_set() {
        let paintable: Vec<Material> = Material::paintable().collect();
        assert_eq!(
            paintable,
            vec![
                Material::Rock,
                Material::Dirt,
                Material::Sand,
                Material::Gunpowder,
                Material::Wood,
                Material::Ice,
                Material::Water,
                Material::Oil,
                Material::Lava,
                Material::Acid,
            ]
        );
    }

    #[test]
    fn property_table_matches_design() {
        let sand = Material::Sand.props();
        assert_eq!(sand.kind, MaterialKind::Powder);
        assert_eq!((sand.density, sand.hardness), (150, 20));
        let oil = Material::Oil.props();
        assert_eq!(oil.kind, MaterialKind::Liquid);
        assert_eq!((oil.density, oil.flammability, oil.dispersion), (80, 40, 4));
        assert_eq!(Material::Fire.kind(), MaterialKind::Fire);
        assert_eq!(Material::Fire.props().base_life, 40);
        assert_eq!(Material::Smoke.props().base_life, 90);
        assert_eq!(Material::Steam.props().base_life, 120);
        assert_eq!(Material::Gunpowder.props().flammability, 255);
        assert_eq!(Material::Obsidian.props().hardness, 230);
        let grass = Material::Grass.props();
        assert_eq!(grass.kind, MaterialKind::Static);
        assert_eq!((grass.hardness, grass.flammability), (30, 60));
        let leaves = Material::Leaves.props();
        assert_eq!(leaves.kind, MaterialKind::Static);
        assert_eq!((leaves.hardness, leaves.flammability), (10, 120));
        let snow = Material::Snow.props();
        assert_eq!(snow.kind, MaterialKind::Powder);
        assert_eq!((snow.density, snow.hardness, snow.flammability), (60, 5, 0));
        assert!(!Material::Grass.is_paintable() && !Material::Leaves.is_paintable());
        assert!(!Material::Snow.is_paintable());
    }

    #[test]
    fn palette_alpha_rules() {
        for material in Material::ALL {
            let colors = material.props().colors;
            for color in colors {
                match material {
                    Material::Empty | Material::Body => assert_eq!(color[3], 0),
                    Material::Smoke | Material::Steam => {
                        assert!((120..=200).contains(&color[3]))
                    }
                    _ => assert_eq!(color[3], 255),
                }
            }
        }
    }

    #[test]
    fn see_through_materials_are_the_colorless_ones() {
        for material in Material::ALL {
            let colorless = material.props().colors.iter().all(|color| color[3] == 0);
            assert_eq!(material.is_see_through(), colorless, "{material:?}");
        }
    }

    #[test]
    fn names_are_french() {
        assert_eq!(Material::Smoke.props().name_fr, "Fum\u{e9}e");
        assert_eq!(Material::Gunpowder.props().name_fr, "Poudre noire");
        assert_eq!(Material::Empty.props().name_fr, "Vide");
        assert_eq!(Material::Grass.props().name_fr, "Herbe");
        assert_eq!(Material::Leaves.props().name_fr, "Feuillage");
        assert_eq!(Material::Snow.props().name_fr, "Neige");
    }

    #[test]
    fn displaced_masks_match_the_density_rule() {
        for mover in Material::ALL {
            for target in Material::ALL {
                let enters = match target.props().kind {
                    MaterialKind::Empty | MaterialKind::Gas | MaterialKind::Fire => true,
                    MaterialKind::Liquid => target.props().density < mover.props().density,
                    MaterialKind::Static | MaterialKind::Powder => false,
                };
                assert_eq!(
                    target.within(mover.displaced()),
                    enters,
                    "{mover:?} into {target:?}"
                );
            }
        }
    }

    #[test]
    fn compact_tables_match_the_property_table() {
        for mat in Material::ALL {
            let props = mat.props();
            let solid = matches!(props.kind, MaterialKind::Static | MaterialKind::Powder)
                && mat != Material::Body;
            let fixed = solid && props.hardness == UNBREAKABLE;
            let idle = matches!(props.kind, MaterialKind::Empty | MaterialKind::Static)
                && mat != Material::Ice;
            assert_eq!(mat.kind(), props.kind, "{mat:?}");
            assert_eq!(mat.dispersion(), i32::from(props.dispersion), "{mat:?}");
            assert_eq!(mat.solid_bit() == 1, solid, "{mat:?}");
            assert_eq!(mat.fixed_bit() == 1, fixed, "{mat:?}");
            assert_eq!(mat.is_idle(), idle, "{mat:?}");
            assert_eq!(mat.within(EMPTY_ONLY), mat == Material::Empty, "{mat:?}");
        }
    }
}
