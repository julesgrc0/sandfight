use std::collections::HashMap;

use crate::image::RgbaImage;
use crate::palette::Team;
use crate::sheet::{SheetSprite, parse_sprites};

const SPRITE_FILES: [(&str, &str); 12] = [
    (
        "data/sprites/units.sfs",
        include_str!("../data/sprites/units.sfs"),
    ),
    (
        "data/sprites/weapons.sfs",
        include_str!("../data/sprites/weapons.sfs"),
    ),
    (
        "data/sprites/cards.sfs",
        include_str!("../data/sprites/cards.sfs"),
    ),
    (
        "data/sprites/projectiles.sfs",
        include_str!("../data/sprites/projectiles.sfs"),
    ),
    (
        "data/sprites/props.sfs",
        include_str!("../data/sprites/props.sfs"),
    ),
    (
        "data/sprites/ui.sfs",
        include_str!("../data/sprites/ui.sfs"),
    ),
    (
        "data/sprites/emotes.sfs",
        include_str!("../data/sprites/emotes.sfs"),
    ),
    (
        "data/sprites/planes.sfs",
        include_str!("../data/sprites/planes.sfs"),
    ),
    (
        "data/sprites/looks.sfs",
        include_str!("../data/sprites/looks.sfs"),
    ),
    (
        "data/sprites/skins.sfs",
        include_str!("../data/sprites/skins.sfs"),
    ),
    (
        "data/sprites/sky.sfs",
        include_str!("../data/sprites/sky.sfs"),
    ),
    (
        "data/sprites/decor.sfs",
        include_str!("../data/sprites/decor.sfs"),
    ),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpriteFile {
    pub path: &'static str,
    pub sprites: Vec<SheetSprite>,
}

pub fn sprite_files() -> Vec<SpriteFile> {
    SPRITE_FILES
        .iter()
        .map(|(path, text)| SpriteFile {
            path,
            sprites: parse_sprites(text)
                .unwrap_or_else(|error| panic!("sprites invalides dans {path} : {error}")),
        })
        .collect()
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum SpriteId {
    UnitIdle,
    UnitWalk,
    UnitJump,
    UnitFall,
    UnitAim,
    UnitHurt,
    UnitVictory,
    UnitGrave,
    WeaponRocket,
    WeaponRifle,
    WeaponGrenade,
    WeaponFist,
    WeaponDynamite,
    WeaponDrill,
    WeaponMine,
    WeaponRadio,
    WeaponSandBomb,
    WeaponWaterBomb,
    WeaponTeleporter,
    WeaponLavaCocktail,
    WeaponAcidFlask,
    WeaponRockWall,
    CardRocket,
    CardGrenade,
    CardRifle,
    CardDynamite,
    CardDrill,
    CardAirstrike,
    CardSandBomb,
    CardWaterBomb,
    CardLavaCocktail,
    CardAcidFlask,
    CardTeleporter,
    CardMine,
    CardRockWall,
    CardFist,
    ProjRocket,
    ProjMissile,
    ProjDynamiteLit,
    ProjMineArmed,
    CrateWeapon,
    CrateHealth,
    Parachute,
    Crosshair,
    Smoke,
    Spark,
    UiPanel,
    UiButton,
    UiField,
    UiKnob,
    UnitLaugh,
    UnitScared,
    UnitCold,
    UnitHot,
    UnitSad,
    UnitSwim,
    UnitBuoy,
    UnitBuoySwim,
    EmoteBubble,
    EmoteIcon,
    PlaneCargo,
    PlaneCargoOpen,
    PlaneJet,
    SkyGull,
    SkyGoose,
    SkyBat,
    CloudSmall,
    CloudMedium,
    CloudLarge,
    CloudPuff,
    SkyBoat,
    SkyFloe,
    DecorFlower,
    DecorBush,
    DecorPebble,
    DecorMushroom,
    DecorReed,
    DecorCactus,
    DecorDryGrass,
    DecorLeaves,
    DecorCrystal,
    DecorBones,
    DecorCaveMushroom,
    DecorStalagmite,
    DecorMineSupport,
    DecorLantern,
    DecorMineCart,
    DecorRails,
    DecorFir,
    DecorTree,
    DecorPumpkin,
    DecorFlowers,
    SkySun,
}

impl SpriteId {
    pub const ALL: [SpriteId; 93] = [
        SpriteId::UnitIdle,
        SpriteId::UnitWalk,
        SpriteId::UnitJump,
        SpriteId::UnitFall,
        SpriteId::UnitAim,
        SpriteId::UnitHurt,
        SpriteId::UnitVictory,
        SpriteId::UnitGrave,
        SpriteId::WeaponRocket,
        SpriteId::WeaponRifle,
        SpriteId::WeaponGrenade,
        SpriteId::WeaponFist,
        SpriteId::WeaponDynamite,
        SpriteId::WeaponDrill,
        SpriteId::WeaponMine,
        SpriteId::WeaponRadio,
        SpriteId::WeaponSandBomb,
        SpriteId::WeaponWaterBomb,
        SpriteId::WeaponTeleporter,
        SpriteId::WeaponLavaCocktail,
        SpriteId::WeaponAcidFlask,
        SpriteId::WeaponRockWall,
        SpriteId::CardRocket,
        SpriteId::CardGrenade,
        SpriteId::CardRifle,
        SpriteId::CardDynamite,
        SpriteId::CardDrill,
        SpriteId::CardAirstrike,
        SpriteId::CardSandBomb,
        SpriteId::CardWaterBomb,
        SpriteId::CardLavaCocktail,
        SpriteId::CardAcidFlask,
        SpriteId::CardTeleporter,
        SpriteId::CardMine,
        SpriteId::CardRockWall,
        SpriteId::CardFist,
        SpriteId::ProjRocket,
        SpriteId::ProjMissile,
        SpriteId::ProjDynamiteLit,
        SpriteId::ProjMineArmed,
        SpriteId::CrateWeapon,
        SpriteId::CrateHealth,
        SpriteId::Parachute,
        SpriteId::Crosshair,
        SpriteId::Smoke,
        SpriteId::Spark,
        SpriteId::UiPanel,
        SpriteId::UiButton,
        SpriteId::UiField,
        SpriteId::UiKnob,
        SpriteId::UnitLaugh,
        SpriteId::UnitScared,
        SpriteId::UnitCold,
        SpriteId::UnitHot,
        SpriteId::UnitSad,
        SpriteId::UnitSwim,
        SpriteId::UnitBuoy,
        SpriteId::UnitBuoySwim,
        SpriteId::EmoteBubble,
        SpriteId::EmoteIcon,
        SpriteId::PlaneCargo,
        SpriteId::PlaneCargoOpen,
        SpriteId::PlaneJet,
        SpriteId::SkyGull,
        SpriteId::SkyGoose,
        SpriteId::SkyBat,
        SpriteId::CloudSmall,
        SpriteId::CloudMedium,
        SpriteId::CloudLarge,
        SpriteId::CloudPuff,
        SpriteId::SkyBoat,
        SpriteId::SkyFloe,
        SpriteId::DecorFlower,
        SpriteId::DecorBush,
        SpriteId::DecorPebble,
        SpriteId::DecorMushroom,
        SpriteId::DecorReed,
        SpriteId::DecorCactus,
        SpriteId::DecorDryGrass,
        SpriteId::DecorLeaves,
        SpriteId::DecorCrystal,
        SpriteId::DecorBones,
        SpriteId::DecorCaveMushroom,
        SpriteId::DecorStalagmite,
        SpriteId::DecorMineSupport,
        SpriteId::DecorLantern,
        SpriteId::DecorMineCart,
        SpriteId::DecorRails,
        SpriteId::DecorFir,
        SpriteId::DecorTree,
        SpriteId::DecorPumpkin,
        SpriteId::DecorFlowers,
        SpriteId::SkySun,
    ];

    pub fn name(self) -> &'static str {
        match self {
            SpriteId::UnitIdle => "unit_idle",
            SpriteId::UnitLaugh => "unit_laugh",
            SpriteId::UnitScared => "unit_scared",
            SpriteId::UnitCold => "unit_cold",
            SpriteId::UnitHot => "unit_hot",
            SpriteId::UnitSad => "unit_sad",
            SpriteId::UnitSwim => "unit_swim",
            SpriteId::UnitBuoy => "unit_buoy",
            SpriteId::UnitBuoySwim => "unit_buoy_swim",
            SpriteId::EmoteBubble => "emote_bubble",
            SpriteId::EmoteIcon => "emote_icon",
            SpriteId::UnitWalk => "unit_walk",
            SpriteId::UnitJump => "unit_jump",
            SpriteId::UnitFall => "unit_fall",
            SpriteId::UnitAim => "unit_aim",
            SpriteId::UnitHurt => "unit_hurt",
            SpriteId::UnitVictory => "unit_victory",
            SpriteId::UnitGrave => "unit_grave",
            SpriteId::WeaponRocket => "weapon_rocket",
            SpriteId::WeaponRifle => "weapon_rifle",
            SpriteId::WeaponGrenade => "weapon_grenade",
            SpriteId::WeaponFist => "weapon_fist",
            SpriteId::WeaponDynamite => "weapon_dynamite",
            SpriteId::WeaponDrill => "weapon_drill",
            SpriteId::WeaponMine => "weapon_mine",
            SpriteId::WeaponRadio => "weapon_radio",
            SpriteId::WeaponSandBomb => "weapon_sand_bomb",
            SpriteId::WeaponWaterBomb => "weapon_water_bomb",
            SpriteId::WeaponTeleporter => "weapon_teleporter",
            SpriteId::WeaponLavaCocktail => "weapon_lava_cocktail",
            SpriteId::WeaponAcidFlask => "weapon_acid_flask",
            SpriteId::WeaponRockWall => "weapon_rock_wall",
            SpriteId::CardRocket => "card_rocket",
            SpriteId::CardGrenade => "card_grenade",
            SpriteId::CardRifle => "card_rifle",
            SpriteId::CardDynamite => "card_dynamite",
            SpriteId::CardDrill => "card_drill",
            SpriteId::CardAirstrike => "card_airstrike",
            SpriteId::CardSandBomb => "card_sand_bomb",
            SpriteId::CardWaterBomb => "card_water_bomb",
            SpriteId::CardLavaCocktail => "card_lava_cocktail",
            SpriteId::CardAcidFlask => "card_acid_flask",
            SpriteId::CardTeleporter => "card_teleporter",
            SpriteId::CardMine => "card_mine",
            SpriteId::CardRockWall => "card_rock_wall",
            SpriteId::CardFist => "card_fist",
            SpriteId::ProjRocket => "proj_rocket",
            SpriteId::ProjMissile => "proj_missile",
            SpriteId::ProjDynamiteLit => "proj_dynamite_lit",
            SpriteId::ProjMineArmed => "proj_mine_armed",
            SpriteId::CrateWeapon => "crate_weapon",
            SpriteId::CrateHealth => "crate_health",
            SpriteId::Parachute => "parachute",
            SpriteId::Crosshair => "crosshair",
            SpriteId::Smoke => "smoke",
            SpriteId::Spark => "spark",
            SpriteId::UiPanel => "ui_panel",
            SpriteId::UiButton => "ui_button",
            SpriteId::UiField => "ui_field",
            SpriteId::UiKnob => "ui_knob",
            SpriteId::PlaneCargo => "plane_cargo",
            SpriteId::PlaneCargoOpen => "plane_cargo_open",
            SpriteId::PlaneJet => "plane_jet",
            SpriteId::SkyGull => "sky_gull",
            SpriteId::SkyGoose => "sky_goose",
            SpriteId::SkyBat => "sky_bat",
            SpriteId::CloudSmall => "cloud_small",
            SpriteId::CloudMedium => "cloud_medium",
            SpriteId::CloudLarge => "cloud_large",
            SpriteId::CloudPuff => "cloud_puff",
            SpriteId::SkyBoat => "sky_boat",
            SpriteId::SkyFloe => "sky_floe",
            SpriteId::DecorFlower => "decor_flower",
            SpriteId::DecorBush => "decor_bush",
            SpriteId::DecorPebble => "decor_pebble",
            SpriteId::DecorMushroom => "decor_mushroom",
            SpriteId::DecorReed => "decor_reed",
            SpriteId::DecorCactus => "decor_cactus",
            SpriteId::DecorDryGrass => "decor_dry_grass",
            SpriteId::DecorLeaves => "decor_leaves",
            SpriteId::DecorCrystal => "decor_crystal",
            SpriteId::DecorBones => "decor_bones",
            SpriteId::DecorCaveMushroom => "decor_cave_mushroom",
            SpriteId::DecorStalagmite => "decor_stalagmite",
            SpriteId::DecorMineSupport => "decor_mine_support",
            SpriteId::DecorLantern => "decor_lantern",
            SpriteId::DecorMineCart => "decor_mine_cart",
            SpriteId::DecorRails => "decor_rails",
            SpriteId::DecorFir => "decor_fir",
            SpriteId::DecorTree => "decor_tree",
            SpriteId::DecorPumpkin => "decor_pumpkin",
            SpriteId::DecorFlowers => "decor_flowers",
            SpriteId::SkySun => "sky_sun",
        }
    }
}

#[derive(Clone)]
pub struct Catalog {
    sprites: Vec<SheetSprite>,
}

impl Catalog {
    pub fn load() -> Catalog {
        Catalog::from_files(&sprite_files())
    }

    pub fn from_files(files: &[SpriteFile]) -> Catalog {
        let mut by_name = HashMap::new();
        for file in files {
            by_name.extend(
                file.sprites
                    .iter()
                    .map(|sprite| (sprite.name.clone(), sprite.clone())),
            );
        }
        let sprites = SpriteId::ALL
            .iter()
            .map(|id| {
                by_name.remove(id.name()).unwrap_or_else(|| {
                    panic!("sprite {} absent des fichiers de sprites", id.name())
                })
            })
            .collect();
        Catalog { sprites }
    }

    pub fn sprite(&self, id: SpriteId) -> &SheetSprite {
        &self.sprites[id as usize]
    }

    pub fn render(&self, id: SpriteId, frame: usize, team: Team) -> RgbaImage {
        self.sprite(id).render(frame, team)
    }
}
