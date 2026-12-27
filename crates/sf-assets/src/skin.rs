use std::ops::RangeInclusive;
use std::sync::OnceLock;

use crate::catalog::{Catalog, SpriteId};
use crate::image::{Rgba, RgbaImage};
use crate::look::{Look, apply_look, head_top, key_color, recolor};
use crate::palette::Team;
use crate::sheet::{SheetSprite, parse_sprites};

const SKIN_TEXT: &str = include_str!("../data/sprites/skins.sfs");
const VISOR_COLUMNS: RangeInclusive<u32> = 4..=6;
const VISOR_ROWS: u32 = 3;
const VISOR_KEY: char = 'j';
const GLASSES_NAME: &str = "face_glasses";

pub const HEAD_ROOM: u32 = 4;
pub const SKIN_BYTES: usize = 5;
pub const FALL_WIDTH: u32 = 14;
pub const FALL_HEIGHT: u32 = 18;
const LEGACY_SKIN_BYTES: usize = 4;
const CANOPY_HEIGHT: u32 = 8;

pub type SkinCode = [u8; SKIN_BYTES];

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Headgear {
    Casque,
    Casquette,
    Bonnet,
    HautDeForme,
    Bandeau,
    Couronne,
    Beret,
    Chantier,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Visor {
    Fumee,
    Azur,
    Or,
    Rubis,
    Lunettes,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Outfit {
    Sable,
    Foret,
    Marine,
    Neige,
    Brique,
    Acier,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Canopy {
    Classique,
    Equipe,
    Rayures,
    Damier,
    Etoile,
    Requin,
    Arc,
    Fantome,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Skin {
    pub color: Team,
    pub headgear: Headgear,
    pub visor: Visor,
    pub outfit: Outfit,
    pub canopy: Canopy,
}

impl Headgear {
    pub const ALL: [Headgear; 8] = [
        Headgear::Casque,
        Headgear::Casquette,
        Headgear::Bonnet,
        Headgear::HautDeForme,
        Headgear::Bandeau,
        Headgear::Couronne,
        Headgear::Beret,
        Headgear::Chantier,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(index: usize) -> Option<Headgear> {
        Headgear::ALL.get(index).copied()
    }

    pub fn name_fr(self) -> &'static str {
        match self {
            Headgear::Casque => "Casque",
            Headgear::Casquette => "Casquette",
            Headgear::Bonnet => "Bonnet",
            Headgear::HautDeForme => "Haut-de-forme",
            Headgear::Bandeau => "Bandeau",
            Headgear::Couronne => "Couronne",
            Headgear::Beret => "Béret",
            Headgear::Chantier => "Casque de chantier",
        }
    }

    fn sprite_name(self) -> Option<&'static str> {
        match self {
            Headgear::Casque => None,
            Headgear::Casquette => Some("hat_cap"),
            Headgear::Bonnet => Some("hat_beanie"),
            Headgear::HautDeForme => Some("hat_top"),
            Headgear::Bandeau => Some("hat_headband"),
            Headgear::Couronne => Some("hat_crown"),
            Headgear::Beret => Some("hat_beret"),
            Headgear::Chantier => Some("hat_hardhat"),
        }
    }
}

impl Visor {
    pub const ALL: [Visor; 5] = [
        Visor::Fumee,
        Visor::Azur,
        Visor::Or,
        Visor::Rubis,
        Visor::Lunettes,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(index: usize) -> Option<Visor> {
        Visor::ALL.get(index).copied()
    }

    pub fn name_fr(self) -> &'static str {
        match self {
            Visor::Fumee => "Fumée",
            Visor::Azur => "Azur",
            Visor::Or => "Or",
            Visor::Rubis => "Rubis",
            Visor::Lunettes => "Lunettes",
        }
    }

    fn tint(self) -> Option<char> {
        match self {
            Visor::Azur => Some('v'),
            Visor::Or => Some('z'),
            Visor::Rubis => Some('r'),
            Visor::Fumee | Visor::Lunettes => None,
        }
    }
}

impl Outfit {
    pub const ALL: [Outfit; 6] = [
        Outfit::Sable,
        Outfit::Foret,
        Outfit::Marine,
        Outfit::Neige,
        Outfit::Brique,
        Outfit::Acier,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(index: usize) -> Option<Outfit> {
        Outfit::ALL.get(index).copied()
    }

    pub fn name_fr(self) -> &'static str {
        match self {
            Outfit::Sable => "Sable",
            Outfit::Foret => "Forêt",
            Outfit::Marine => "Marine",
            Outfit::Neige => "Neige",
            Outfit::Brique => "Brique",
            Outfit::Acier => "Acier",
        }
    }

    fn shades(self) -> [char; 3] {
        match self {
            Outfit::Sable => ['B', 'C', 'D'],
            Outfit::Foret => ['b', 'G', 'H'],
            Outfit::Marine => ['n', 'o', 'N'],
            Outfit::Neige => ['w', 'm', 'n'],
            Outfit::Brique => ['c', 'r', 't'],
            Outfit::Acier => ['g', 'h', 'i'],
        }
    }
}

impl Canopy {
    pub const ALL: [Canopy; 8] = [
        Canopy::Classique,
        Canopy::Equipe,
        Canopy::Rayures,
        Canopy::Damier,
        Canopy::Etoile,
        Canopy::Requin,
        Canopy::Arc,
        Canopy::Fantome,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(index: usize) -> Option<Canopy> {
        Canopy::ALL.get(index).copied()
    }

    pub fn name_fr(self) -> &'static str {
        match self {
            Canopy::Classique => "Classique",
            Canopy::Equipe => "Équipe",
            Canopy::Rayures => "Rayures",
            Canopy::Damier => "Damier",
            Canopy::Etoile => "Étoile",
            Canopy::Requin => "Requin",
            Canopy::Arc => "Arc-en-ciel",
            Canopy::Fantome => "Fantôme",
        }
    }

    pub fn sprite(self) -> SpriteId {
        match self {
            Canopy::Classique => SpriteId::Parachute,
            Canopy::Equipe => SpriteId::CanopyEquipe,
            Canopy::Rayures => SpriteId::CanopyRayures,
            Canopy::Damier => SpriteId::CanopyDamier,
            Canopy::Etoile => SpriteId::CanopyEtoile,
            Canopy::Requin => SpriteId::CanopyRequin,
            Canopy::Arc => SpriteId::CanopyArc,
            Canopy::Fantome => SpriteId::CanopyFantome,
        }
    }
}

impl Skin {
    pub fn sleeve(self) -> Rgba {
        key_color(self.outfit.shades()[1])
    }

    pub fn default_for(seat: usize) -> Skin {
        Skin {
            color: Team::ALL[seat % Team::ALL.len()],
            headgear: Headgear::Casque,
            visor: Visor::Fumee,
            outfit: Outfit::Sable,
            canopy: Canopy::Classique,
        }
    }

    pub fn to_code(self) -> SkinCode {
        [
            self.color.index() as u8,
            self.headgear.index() as u8,
            self.visor.index() as u8,
            self.outfit.index() as u8,
            self.canopy.index() as u8,
        ]
    }

    pub fn upgraded_code(stored: &[u8]) -> Option<SkinCode> {
        if !(LEGACY_SKIN_BYTES..=SKIN_BYTES).contains(&stored.len()) {
            return None;
        }
        let mut code = [Canopy::Classique.index() as u8; SKIN_BYTES];
        code[..stored.len()].copy_from_slice(stored);
        Some(code)
    }

    pub fn from_code(code: SkinCode) -> Skin {
        let fallback = Skin::default_for(0);
        Skin {
            color: Team::from_index(usize::from(code[0])).unwrap_or(fallback.color),
            headgear: Headgear::from_index(usize::from(code[1])).unwrap_or(fallback.headgear),
            visor: Visor::from_index(usize::from(code[2])).unwrap_or(fallback.visor),
            outfit: Outfit::from_index(usize::from(code[3])).unwrap_or(fallback.outfit),
            canopy: Canopy::from_index(usize::from(code[4])).unwrap_or(fallback.canopy),
        }
    }
}

fn parts() -> &'static [SheetSprite] {
    static PARTS: OnceLock<Vec<SheetSprite>> = OnceLock::new();
    PARTS.get_or_init(|| {
        parse_sprites(SKIN_TEXT)
            .unwrap_or_else(|error| panic!("pieces invalides dans skins.sfs : {error}"))
    })
}

fn part(name: &str) -> &'static SheetSprite {
    parts()
        .iter()
        .find(|sprite| sprite.name == name)
        .unwrap_or_else(|| panic!("piece {name} absente de skins.sfs"))
}

fn wears_skin(id: SpriteId) -> bool {
    id.name().starts_with("unit_") && id != SpriteId::UnitGrave
}

fn dress(image: &mut RgbaImage, skin: &Skin, top: u32) {
    let base = Outfit::Sable.shades();
    let worn = skin.outfit.shades();
    let pairs: Vec<(char, char)> = base.into_iter().zip(worn).collect();
    recolor(image, &pairs);
    if let Some(tint) = skin.visor.tint() {
        let from = key_color(VISOR_KEY);
        let to = key_color(tint);
        for y in top + 1..=top + VISOR_ROWS {
            for x in VISOR_COLUMNS {
                if y < image.height && x < image.width && image.get(x, y) == from {
                    image.set(x, y, to);
                }
            }
        }
    }
    if skin.visor == Visor::Lunettes {
        let glasses = part(GLASSES_NAME).render(0, skin.color);
        image.blit(&glasses, *VISOR_COLUMNS.start() as i32, (top + 1) as i32);
    }
}

pub fn compose(
    catalog: &Catalog,
    id: SpriteId,
    frame: usize,
    skin: &Skin,
    look: Option<Look>,
) -> RgbaImage {
    let mut image = catalog.render(id, frame, skin.color);
    let top = head_top(catalog.sprite(id), frame).filter(|_| wears_skin(id));
    if let Some(top) = top {
        dress(&mut image, skin, top);
    }
    if let Some(look) = look {
        apply_look(&mut image, id, frame, look);
    }
    let mut composed = RgbaImage::new(image.width, image.height + HEAD_ROOM);
    composed.blit(&image, 0, HEAD_ROOM as i32);
    if let Some(top) = top
        && let Some(name) = skin.headgear.sprite_name()
    {
        let hat = part(name);
        let x = (image.width as i32 - hat.width as i32) / 2;
        let y = (HEAD_ROOM + top + 2) as i32 - hat.height as i32;
        composed.blit(&hat.render(0, skin.color), x, y);
    }
    composed
}

pub fn compose_falling(
    catalog: &Catalog,
    frame: usize,
    skin: &Skin,
    look: Option<Look>,
) -> RgbaImage {
    let id = skin.canopy.sprite();
    let mut canopy = catalog.render(id, frame, skin.color);
    if let Some(look) = look {
        apply_look(&mut canopy, id, frame, look);
    }
    let unit = compose(catalog, SpriteId::UnitFall, frame, skin, look);
    let mut image = RgbaImage::new(FALL_WIDTH, FALL_HEIGHT);
    image.blit(&canopy, 0, 0);
    let x = (FALL_WIDTH - unit.width) / 2;
    image.blit(&unit, x as i32, (CANOPY_HEIGHT - HEAD_ROOM) as i32);
    image
}

pub fn resolve_colors(wanted: &[Team]) -> Vec<Team> {
    let mut taken: Vec<Team> = Vec::with_capacity(wanted.len());
    for &color in wanted {
        let chosen = if taken.contains(&color) {
            Team::ALL
                .into_iter()
                .find(|candidate| !taken.contains(candidate))
                .unwrap_or(color)
        } else {
            color
        };
        taken.push(chosen);
    }
    taken
}
