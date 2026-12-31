use std::collections::HashSet;
use std::fs;

use sf_assets::{Catalog, Pixel, SpriteId, Team, palette_color, parse_sprites};

type ExpectedSprite = (SpriteId, &'static str, (u32, u32), usize, bool);

const EXPECTED: [ExpectedSprite; 229] = [
    (SpriteId::UnitIdle, "unit_idle", (8, 10), 2, true),
    (SpriteId::UnitWalk, "unit_walk", (8, 10), 4, true),
    (SpriteId::UnitJump, "unit_jump", (8, 10), 1, true),
    (SpriteId::UnitFall, "unit_fall", (8, 10), 4, true),
    (SpriteId::UnitAim, "unit_aim", (8, 10), 1, true),
    (SpriteId::UnitHurt, "unit_hurt", (8, 10), 1, true),
    (SpriteId::UnitVictory, "unit_victory", (8, 10), 2, true),
    (SpriteId::UnitGrave, "unit_grave", (7, 9), 1, true),
    (SpriteId::WeaponRocket, "weapon_rocket", (18, 8), 1, false),
    (SpriteId::WeaponRifle, "weapon_rifle", (18, 6), 1, false),
    (SpriteId::WeaponGrenade, "weapon_grenade", (8, 8), 1, false),
    (SpriteId::WeaponFist, "weapon_fist", (10, 8), 1, false),
    (
        SpriteId::WeaponDynamite,
        "weapon_dynamite",
        (6, 12),
        1,
        false,
    ),
    (SpriteId::WeaponDrill, "weapon_drill", (14, 8), 1, false),
    (SpriteId::WeaponMine, "weapon_mine", (12, 6), 1, false),
    (SpriteId::WeaponRadio, "weapon_radio", (8, 12), 1, false),
    (
        SpriteId::WeaponSandBomb,
        "weapon_sand_bomb",
        (10, 10),
        1,
        false,
    ),
    (
        SpriteId::WeaponWaterBomb,
        "weapon_water_bomb",
        (10, 10),
        1,
        false,
    ),
    (
        SpriteId::WeaponTeleporter,
        "weapon_teleporter",
        (10, 10),
        1,
        false,
    ),
    (
        SpriteId::WeaponLavaCocktail,
        "weapon_lava_cocktail",
        (8, 12),
        1,
        false,
    ),
    (
        SpriteId::WeaponAcidFlask,
        "weapon_acid_flask",
        (8, 12),
        1,
        false,
    ),
    (
        SpriteId::WeaponRockWall,
        "weapon_rock_wall",
        (12, 10),
        1,
        false,
    ),
    (
        SpriteId::WeaponGrapple,
        "weapon_grapple",
        (14, 10),
        1,
        false,
    ),
    (
        SpriteId::WeaponTimePill,
        "weapon_time_pill",
        (12, 8),
        1,
        false,
    ),
    (
        SpriteId::WeaponAtomicBomb,
        "weapon_atomic_bomb",
        (10, 16),
        1,
        false,
    ),
    (SpriteId::WeaponXray, "weapon_xray", (18, 8), 1, false),
    (SpriteId::WeaponClone, "weapon_clone", (10, 12), 1, false),
    (
        SpriteId::WeaponFragGrenade,
        "weapon_frag_grenade",
        (10, 10),
        1,
        false,
    ),
    (SpriteId::WeaponBubble, "weapon_bubble", (12, 12), 1, false),
    (SpriteId::WeaponBat, "weapon_bat", (16, 6), 1, false),
    (
        SpriteId::WeaponMachineGun,
        "weapon_machine_gun",
        (18, 8),
        1,
        false,
    ),
    (SpriteId::WeaponGirder, "weapon_girder", (16, 10), 1, false),
    (
        SpriteId::WeaponBlessedGrenade,
        "weapon_blessed_grenade",
        (12, 12),
        1,
        false,
    ),
    (SpriteId::WeaponBanana, "weapon_banana", (12, 12), 1, false),
    (SpriteId::WeaponNapalm, "weapon_napalm", (12, 12), 1, false),
    (SpriteId::WeaponSheep, "weapon_sheep", (16, 12), 1, false),
    (
        SpriteId::WeaponHomingMissile,
        "weapon_homing_missile",
        (18, 8),
        1,
        false,
    ),
    (
        SpriteId::WeaponGrenadeLauncher,
        "weapon_grenade_launcher",
        (18, 8),
        1,
        false,
    ),
    (SpriteId::WeaponTurret, "weapon_turret", (14, 10), 1, false),
    (SpriteId::WeaponStairs, "weapon_stairs", (14, 10), 1, false),
    (SpriteId::WeaponFort, "weapon_fort", (14, 10), 1, false),
    (
        SpriteId::WeaponInterceptor,
        "weapon_interceptor",
        (14, 10),
        1,
        false,
    ),
    (SpriteId::CardRocket, "card_rocket", (24, 24), 1, false),
    (SpriteId::CardGrenade, "card_grenade", (24, 24), 1, false),
    (SpriteId::CardRifle, "card_rifle", (24, 24), 1, false),
    (SpriteId::CardDynamite, "card_dynamite", (24, 24), 1, false),
    (SpriteId::CardDrill, "card_drill", (24, 24), 1, false),
    (
        SpriteId::CardAirstrike,
        "card_airstrike",
        (24, 24),
        1,
        false,
    ),
    (SpriteId::CardSandBomb, "card_sand_bomb", (24, 24), 1, false),
    (
        SpriteId::CardWaterBomb,
        "card_water_bomb",
        (24, 24),
        1,
        false,
    ),
    (
        SpriteId::CardLavaCocktail,
        "card_lava_cocktail",
        (24, 24),
        1,
        false,
    ),
    (
        SpriteId::CardAcidFlask,
        "card_acid_flask",
        (24, 24),
        1,
        false,
    ),
    (
        SpriteId::CardTeleporter,
        "card_teleporter",
        (24, 24),
        1,
        false,
    ),
    (SpriteId::CardMine, "card_mine", (24, 24), 1, false),
    (SpriteId::CardRockWall, "card_rock_wall", (24, 24), 1, false),
    (SpriteId::CardFist, "card_fist", (24, 24), 1, false),
    (SpriteId::CardGrapple, "card_grapple", (24, 24), 1, false),
    (SpriteId::CardTimePill, "card_time_pill", (24, 24), 1, false),
    (
        SpriteId::CardAtomicBomb,
        "card_atomic_bomb",
        (24, 24),
        1,
        false,
    ),
    (SpriteId::CardXray, "card_xray", (24, 24), 1, false),
    (SpriteId::CardClone, "card_clone", (24, 24), 1, false),
    (
        SpriteId::CardFragGrenade,
        "card_frag_grenade",
        (24, 24),
        1,
        false,
    ),
    (SpriteId::CardBubble, "card_bubble", (24, 24), 1, false),
    (SpriteId::CardBat, "card_bat", (24, 24), 1, false),
    (
        SpriteId::CardMachineGun,
        "card_machine_gun",
        (24, 24),
        1,
        false,
    ),
    (SpriteId::CardGirder, "card_girder", (24, 24), 1, false),
    (
        SpriteId::CardBlessedGrenade,
        "card_blessed_grenade",
        (24, 24),
        1,
        false,
    ),
    (SpriteId::CardBanana, "card_banana", (24, 24), 1, false),
    (SpriteId::CardNapalm, "card_napalm", (24, 24), 1, false),
    (SpriteId::CardSheep, "card_sheep", (24, 24), 1, false),
    (
        SpriteId::CardHomingMissile,
        "card_homing_missile",
        (24, 24),
        1,
        false,
    ),
    (
        SpriteId::CardGrenadeLauncher,
        "card_grenade_launcher",
        (24, 24),
        1,
        false,
    ),
    (SpriteId::CardTurret, "card_turret", (24, 24), 1, false),
    (SpriteId::CardStairs, "card_stairs", (24, 24), 1, false),
    (SpriteId::CardFort, "card_fort", (24, 24), 1, false),
    (
        SpriteId::CardInterceptor,
        "card_interceptor",
        (24, 24),
        1,
        false,
    ),
    (SpriteId::ProjRocket, "proj_rocket", (12, 6), 2, false),
    (SpriteId::ProjMissile, "proj_missile", (6, 12), 2, false),
    (
        SpriteId::ProjDynamiteLit,
        "proj_dynamite_lit",
        (6, 12),
        2,
        false,
    ),
    (
        SpriteId::ProjMineArmed,
        "proj_mine_armed",
        (12, 6),
        2,
        false,
    ),
    (SpriteId::ProjAtomic, "proj_atomic", (10, 18), 2, false),
    (SpriteId::ProjShard, "proj_shard", (4, 4), 1, false),
    (SpriteId::CrateWeapon, "crate_weapon", (9, 9), 1, false),
    (SpriteId::CrateHealth, "crate_health", (9, 9), 1, false),
    (SpriteId::Parachute, "parachute", (14, 8), 4, false),
    (SpriteId::CanopyEquipe, "canopy_equipe", (14, 8), 4, true),
    (SpriteId::CanopyRayures, "canopy_rayures", (14, 8), 4, true),
    (SpriteId::CanopyDamier, "canopy_damier", (14, 8), 4, true),
    (SpriteId::CanopyEtoile, "canopy_etoile", (14, 8), 4, false),
    (SpriteId::CanopyRequin, "canopy_requin", (14, 8), 4, false),
    (SpriteId::CanopyArc, "canopy_arc", (14, 8), 4, false),
    (SpriteId::CanopyFantome, "canopy_fantome", (14, 8), 4, false),
    (SpriteId::Crosshair, "crosshair", (7, 7), 1, true),
    (SpriteId::Smoke, "smoke", (7, 7), 4, false),
    (SpriteId::Spark, "spark", (3, 3), 2, false),
    (SpriteId::UiPanel, "ui_panel", (9, 9), 1, false),
    (SpriteId::UiButton, "ui_button", (9, 9), 3, false),
    (SpriteId::UiField, "ui_field", (9, 9), 2, false),
    (SpriteId::UiKnob, "ui_knob", (5, 7), 1, false),
    (SpriteId::UiStar, "ui_star", (7, 7), 2, false),
    (SpriteId::MarkTarget, "mark_target", (13, 13), 1, false),
    (SpriteId::MarkTargetTip, "mark_target_tip", (7, 4), 1, false),
    (SpriteId::UnitLaugh, "unit_laugh", (8, 10), 2, true),
    (SpriteId::UnitScared, "unit_scared", (8, 10), 1, true),
    (SpriteId::UnitCold, "unit_cold", (8, 10), 1, true),
    (SpriteId::UnitHot, "unit_hot", (8, 10), 2, true),
    (SpriteId::UnitSad, "unit_sad", (8, 10), 1, true),
    (SpriteId::UnitSwim, "unit_swim", (8, 10), 2, true),
    (SpriteId::UnitBuoy, "unit_buoy", (8, 10), 2, true),
    (SpriteId::UnitBuoySwim, "unit_buoy_swim", (8, 10), 2, true),
    (SpriteId::UnitHold, "unit_hold", (8, 10), 2, true),
    (SpriteId::UnitThrow, "unit_throw", (8, 10), 3, true),
    (SpriteId::UnitCrouch, "unit_crouch", (8, 10), 1, true),
    (SpriteId::EmoteBubble, "emote_bubble", (9, 9), 1, false),
    (SpriteId::EmoteIcon, "emote_icon", (5, 5), 9, false),
    (SpriteId::PlaneCargo, "plane_cargo", (48, 18), 2, false),
    (
        SpriteId::PlaneCargoOpen,
        "plane_cargo_open",
        (48, 18),
        2,
        false,
    ),
    (SpriteId::PlaneJet, "plane_jet", (32, 12), 2, true),
    (SpriteId::PlaneBomber, "plane_bomber", (56, 20), 2, true),
    (
        SpriteId::PlaneBomberOpen,
        "plane_bomber_open",
        (56, 20),
        2,
        true,
    ),
    (SpriteId::SkyGull, "sky_gull", (7, 3), 2, false),
    (SpriteId::SkyGoose, "sky_goose", (7, 4), 2, false),
    (SpriteId::SkyBat, "sky_bat", (7, 4), 2, false),
    (SpriteId::CloudSmall, "cloud_small", (12, 5), 1, false),
    (SpriteId::CloudMedium, "cloud_medium", (18, 6), 1, false),
    (SpriteId::CloudLarge, "cloud_large", (26, 8), 1, false),
    (SpriteId::CloudPuff, "cloud_puff", (6, 4), 1, false),
    (SpriteId::SkyBoat, "sky_boat", (7, 6), 1, false),
    (SpriteId::SkyFloe, "sky_floe", (7, 2), 1, false),
    (SpriteId::DecorFlower, "decor_flower", (5, 6), 4, false),
    (SpriteId::DecorBush, "decor_bush", (7, 5), 4, false),
    (SpriteId::DecorPebble, "decor_pebble", (4, 3), 2, false),
    (SpriteId::DecorMushroom, "decor_mushroom", (4, 4), 2, false),
    (SpriteId::DecorReed, "decor_reed", (3, 8), 2, false),
    (SpriteId::DecorCactus, "decor_cactus", (5, 8), 2, false),
    (SpriteId::DecorDryGrass, "decor_dry_grass", (5, 4), 2, false),
    (SpriteId::DecorLeaves, "decor_leaves", (5, 2), 2, false),
    (SpriteId::DecorCrystal, "decor_crystal", (5, 6), 2, false),
    (SpriteId::DecorBones, "decor_bones", (7, 3), 2, false),
    (
        SpriteId::DecorCaveMushroom,
        "decor_cave_mushroom",
        (4, 5),
        2,
        false,
    ),
    (
        SpriteId::DecorStalagmite,
        "decor_stalagmite",
        (3, 6),
        2,
        false,
    ),
    (
        SpriteId::DecorMineSupport,
        "decor_mine_support",
        (5, 12),
        1,
        false,
    ),
    (SpriteId::DecorLantern, "decor_lantern", (3, 6), 2, false),
    (SpriteId::DecorMineCart, "decor_mine_cart", (9, 6), 1, false),
    (SpriteId::DecorRails, "decor_rails", (8, 2), 1, false),
    (SpriteId::DecorSkull, "decor_skull", (7, 6), 2, false),
    (SpriteId::DecorRibs, "decor_ribs", (9, 5), 1, false),
    (SpriteId::DecorPickaxe, "decor_pickaxe", (9, 9), 2, false),
    (SpriteId::DecorShovel, "decor_shovel", (5, 9), 1, false),
    (SpriteId::DecorBarrel, "decor_barrel", (6, 7), 2, false),
    (SpriteId::DecorBrokenCrate, "decor_crate", (8, 7), 1, false),
    (SpriteId::DecorUrn, "decor_urn", (5, 6), 2, false),
    (SpriteId::DecorHelmet, "decor_helmet", (7, 4), 1, false),
    (SpriteId::DecorCampfire, "decor_campfire", (9, 5), 1, false),
    (SpriteId::DecorFossil, "decor_fossil", (6, 5), 1, false),
    (SpriteId::DecorFir, "decor_fir", (9, 14), 1, false),
    (SpriteId::DecorTree, "decor_tree", (11, 12), 1, false),
    (SpriteId::DecorPumpkin, "decor_pumpkin", (9, 8), 1, false),
    (SpriteId::DecorFlowers, "decor_flowers", (9, 5), 1, false),
    (SpriteId::SkySun, "sky_sun", (13, 13), 1, false),
    (SpriteId::TankBody, "tank_body", (28, 12), 4, true),
    (SpriteId::TankTurret, "tank_turret", (14, 7), 1, true),
    (SpriteId::TankBarrel, "tank_barrel", (14, 5), 1, false),
    (
        SpriteId::HelicopterBody,
        "helicopter_body",
        (32, 14),
        2,
        true,
    ),
    (
        SpriteId::HelicopterRotor,
        "helicopter_rotor",
        (34, 3),
        4,
        false,
    ),
    (
        SpriteId::HelicopterTail,
        "helicopter_tail",
        (5, 5),
        2,
        false,
    ),
    (SpriteId::BorerBody, "borer_body", (28, 12), 4, true),
    (SpriteId::BorerHead, "borer_head", (12, 11), 4, false),
    (SpriteId::SubmarineBody, "submarine_body", (32, 14), 2, true),
    (
        SpriteId::SubmarinePropeller,
        "submarine_propeller",
        (4, 9),
        4,
        false,
    ),
    (SpriteId::PlaneHauler, "plane_hauler", (64, 24), 2, false),
    (
        SpriteId::PlaneHaulerOpen,
        "plane_hauler_open",
        (64, 24),
        2,
        false,
    ),
    (SpriteId::ProjShell, "proj_shell", (12, 6), 2, false),
    (SpriteId::ProjBullet, "proj_bullet", (4, 6), 1, false),
    (
        SpriteId::ProjBlessedGrenade,
        "proj_blessed_grenade",
        (12, 12),
        2,
        false,
    ),
    (SpriteId::ProjBanana, "proj_banana", (12, 12), 2, false),
    (SpriteId::ProjNapalm, "proj_napalm", (8, 12), 2, false),
    (SpriteId::ProjSheep, "proj_sheep", (16, 12), 2, false),
    (
        SpriteId::ProjHomingMissile,
        "proj_homing_missile",
        (16, 8),
        2,
        false,
    ),
    (
        SpriteId::ProjCruiseMissile,
        "proj_cruise_missile",
        (18, 8),
        2,
        false,
    ),
    (SpriteId::ProjGirder, "proj_girder", (10, 10), 2, false),
    (
        SpriteId::ProjGrenadeLauncher,
        "proj_grenade_launcher",
        (6, 6),
        2,
        false,
    ),
    (
        SpriteId::ParachuteLarge,
        "parachute_large",
        (28, 12),
        4,
        false,
    ),
    (SpriteId::HeldRocket, "held_rocket", (28, 14), 3, false),
    (SpriteId::HeldGrenade, "held_grenade", (16, 16), 3, false),
    (SpriteId::HeldRifle, "held_rifle", (28, 14), 3, false),
    (SpriteId::HeldDynamite, "held_dynamite", (20, 14), 3, false),
    (SpriteId::HeldDrill, "held_drill", (28, 14), 3, false),
    (
        SpriteId::HeldAirstrike,
        "held_airstrike",
        (16, 16),
        3,
        false,
    ),
    (SpriteId::HeldSandBomb, "held_sand_bomb", (16, 16), 3, false),
    (
        SpriteId::HeldWaterBomb,
        "held_water_bomb",
        (16, 16),
        3,
        false,
    ),
    (
        SpriteId::HeldLavaCocktail,
        "held_lava_cocktail",
        (16, 16),
        3,
        false,
    ),
    (
        SpriteId::HeldAcidFlask,
        "held_acid_flask",
        (16, 16),
        3,
        false,
    ),
    (
        SpriteId::HeldTeleporter,
        "held_teleporter",
        (22, 16),
        3,
        false,
    ),
    (SpriteId::HeldMine, "held_mine", (22, 12), 3, false),
    (SpriteId::HeldRockWall, "held_rock_wall", (20, 16), 3, false),
    (SpriteId::HeldFist, "held_fist", (18, 14), 3, false),
    (SpriteId::HeldGrapple, "held_grapple", (24, 14), 3, false),
    (SpriteId::HeldTimePill, "held_time_pill", (20, 16), 3, false),
    (
        SpriteId::HeldAtomicBomb,
        "held_atomic_bomb",
        (16, 16),
        3,
        false,
    ),
    (SpriteId::HeldXray, "held_xray", (28, 16), 3, false),
    (SpriteId::HeldClone, "held_clone", (18, 16), 3, false),
    (
        SpriteId::HeldFragGrenade,
        "held_frag_grenade",
        (16, 16),
        3,
        false,
    ),
    (SpriteId::HeldBubble, "held_bubble", (24, 16), 3, false),
    (SpriteId::HeldBat, "held_bat", (24, 16), 3, false),
    (
        SpriteId::HeldMachineGun,
        "held_machine_gun",
        (28, 14),
        3,
        false,
    ),
    (SpriteId::HeldGirder, "held_girder", (20, 16), 3, false),
    (
        SpriteId::HeldBlessedGrenade,
        "held_blessed_grenade",
        (16, 16),
        3,
        false,
    ),
    (SpriteId::HeldBanana, "held_banana", (16, 16), 3, false),
    (SpriteId::HeldNapalm, "held_napalm", (16, 16), 3, false),
    (SpriteId::HeldSheep, "held_sheep", (18, 16), 3, false),
    (
        SpriteId::HeldHomingMissile,
        "held_homing_missile",
        (28, 14),
        3,
        false,
    ),
    (
        SpriteId::HeldGrenadeLauncher,
        "held_grenade_launcher",
        (28, 14),
        3,
        false,
    ),
    (SpriteId::HeldTurret, "held_turret", (24, 16), 3, false),
    (SpriteId::HeldStairs, "held_stairs", (24, 16), 3, false),
    (SpriteId::HeldFort, "held_fort", (24, 16), 3, false),
    (
        SpriteId::HeldInterceptor,
        "held_interceptor",
        (24, 16),
        3,
        false,
    ),
    (
        SpriteId::BuildingTurret,
        "building_turret",
        (11, 12),
        1,
        true,
    ),
    (
        SpriteId::BuildingTurretBarrel,
        "building_turret_barrel",
        (12, 6),
        1,
        false,
    ),
    (
        SpriteId::BuildingInterceptor,
        "building_interceptor",
        (11, 13),
        1,
        true,
    ),
    (SpriteId::WeaponTesla, "weapon_tesla", (14, 10), 1, false),
    (SpriteId::CardTesla, "card_tesla", (24, 24), 1, false),
    (SpriteId::HeldTesla, "held_tesla", (24, 16), 3, false),
    (SpriteId::BuildingTesla, "building_tesla", (9, 20), 1, true),
    (SpriteId::UnitShocked, "unit_shocked", (8, 10), 2, false),
    (SpriteId::WeaponFan, "weapon_fan", (14, 10), 1, false),
    (SpriteId::CardFan, "card_fan", (24, 24), 1, false),
    (SpriteId::HeldFan, "held_fan", (24, 16), 3, false),
    (SpriteId::BuildingFan, "building_fan", (12, 14), 3, false),
];

const OUTLINED_PREFIXES: [&str; 5] = ["unit_", "weapon_", "proj_", "crate_", "held_"];
const DOUBLE_DENSITY_PREFIXES: [&str; 4] = ["card_", "weapon_", "proj_", "held_"];

fn sprite_files_names() -> Vec<String> {
    let directory =
        std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("data/sprites");
    let mut paths: Vec<_> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "sfs"))
        .filter(|path| path.file_name().is_some_and(|name| name != "looks.sfs"))
        .collect();
    paths.sort();
    paths
        .iter()
        .flat_map(|path| parse_sprites(&fs::read_to_string(path).unwrap()).unwrap())
        .map(|sprite| sprite.name)
        .filter(|name| !name.starts_with("hat_") && !name.starts_with("face_"))
        .collect()
}

#[test]
fn no_town_sprite_remains() {
    assert!(
        SpriteId::ALL
            .iter()
            .all(|id| !id.name().starts_with("town_"))
    );
    assert!(
        sprite_files_names()
            .iter()
            .all(|name| !name.starts_with("town_"))
    );
}

#[test]
fn catalog_is_complete() {
    let catalog = Catalog::load();
    let listed: Vec<SpriteId> = EXPECTED.iter().map(|(id, ..)| *id).collect();
    assert_eq!(listed, SpriteId::ALL);
    for (id, name, size, frame_count, uses_team) in EXPECTED {
        let sprite = catalog.sprite(id);
        assert_eq!(id.name(), name);
        assert_eq!(sprite.name, name);
        assert_eq!((sprite.width, sprite.height), size, "{name}");
        assert_eq!(sprite.frames.len(), frame_count, "{name}");
        assert_eq!(sprite.uses_team(), uses_team, "{name}");
    }
    let file_names = sprite_files_names();
    assert_eq!(file_names.len(), 229);
    let unique: HashSet<String> = file_names.iter().cloned().collect();
    assert_eq!(unique.len(), file_names.len());
    let expected: HashSet<String> = EXPECTED
        .iter()
        .map(|(_, name, ..)| name.to_string())
        .collect();
    assert_eq!(unique, expected);
}

#[test]
fn planes_dwarf_the_units() {
    let catalog = Catalog::load();
    let unit_height = catalog.sprite(SpriteId::UnitIdle).height as f32;
    for id in [
        SpriteId::PlaneCargo,
        SpriteId::PlaneCargoOpen,
        SpriteId::PlaneJet,
        SpriteId::PlaneBomber,
        SpriteId::PlaneBomberOpen,
        SpriteId::PlaneHauler,
        SpriteId::PlaneHaulerOpen,
    ] {
        let plane = catalog.sprite(id);
        assert!(plane.height as f32 > unit_height, "{}", id.name());
        assert!(plane.width as f32 > unit_height * 3.0, "{}", id.name());
    }
}

#[test]
fn non_team_sprites_ignore_team() {
    let catalog = Catalog::load();
    for (id, name, _, frame_count, _) in EXPECTED.into_iter().filter(|&(.., uses_team)| !uses_team)
    {
        for frame in 0..frame_count {
            let reference = catalog.render(id, frame, Team::Red);
            for team in Team::ALL {
                assert_eq!(catalog.render(id, frame, team), reference, "{name}");
            }
        }
    }
}

#[test]
fn units_use_team_colors() {
    let catalog = Catalog::load();
    for (id, name, _, frame_count, _) in EXPECTED.into_iter().filter(|&(.., uses_team)| uses_team) {
        for frame in 0..frame_count {
            let red = catalog.render(id, frame, Team::Red);
            let blue = catalog.render(id, frame, Team::Blue);
            assert_ne!(red, blue, "{name} {frame}");
        }
    }
}

#[test]
fn frames_differ() {
    let catalog = Catalog::load();
    for id in [
        SpriteId::ProjAtomic,
        SpriteId::PlaneBomber,
        SpriteId::PlaneBomberOpen,
    ] {
        assert_eq!(catalog.sprite(id).frames.len(), 2, "{}", id.name());
    }
    for id in SpriteId::ALL {
        let frame_count = catalog.sprite(id).frames.len();
        if frame_count < 2 {
            continue;
        }
        for frame in 0..frame_count {
            let current = catalog.render(id, frame, Team::Red);
            let next = catalog.render(id, frame + 1, Team::Red);
            assert_ne!(current, next, "{} {frame}", id.name());
        }
    }
}

fn opaque_columns(id: SpriteId, frame: usize, row: u32) -> Vec<u32> {
    let catalog = Catalog::load();
    let sprite = catalog.sprite(id);
    (0..sprite.width)
        .filter(|&x| sprite.frames[frame][(row * sprite.width + x) as usize] != Pixel::Clear)
        .collect()
}

#[test]
fn the_parachute_strings_end_above_the_hands() {
    for frame in 0..4 {
        assert_eq!(opaque_columns(SpriteId::Parachute, frame, 7), [3, 10]);
    }
}

#[test]
fn a_falling_unit_keeps_its_hands_up_on_the_strings() {
    for frame in 0..4 {
        let columns = opaque_columns(SpriteId::UnitFall, frame, 0);
        assert!(columns.contains(&0) && columns.contains(&7), "{frame}");
    }
}

#[test]
fn the_bomber_is_bigger_than_the_cargo_plane() {
    let catalog = Catalog::load();
    let cargo = catalog.sprite(SpriteId::PlaneCargo);
    let bomber = catalog.sprite(SpriteId::PlaneBomber);
    assert!(bomber.width > cargo.width);
    assert!(bomber.height > cargo.height);
}

#[test]
fn an_open_bay_changes_the_bomber() {
    let catalog = Catalog::load();
    assert_ne!(
        catalog.render(SpriteId::PlaneBomberOpen, 0, Team::Red),
        catalog.render(SpriteId::PlaneBomber, 0, Team::Red)
    );
}

#[test]
fn the_bomber_bay_is_centered() {
    const BELLY_ROW: usize = 16;
    let catalog = Catalog::load();
    let closed = catalog.sprite(SpriteId::PlaneBomber);
    let open = catalog.sprite(SpriteId::PlaneBomberOpen);
    let width = open.width as usize;
    for (frame, (open_pixels, closed_pixels)) in open.frames.iter().zip(&closed.frames).enumerate()
    {
        let columns: Vec<usize> = open_pixels
            .iter()
            .zip(closed_pixels)
            .enumerate()
            .filter(|&(index, (open_pixel, closed_pixel))| {
                index / width >= BELLY_ROW
                    && *open_pixel != Pixel::Clear
                    && *closed_pixel == Pixel::Clear
            })
            .map(|(index, _)| index % width)
            .collect();
        assert!(!columns.is_empty(), "{frame}");
        for &column in &columns {
            assert!(
                columns
                    .iter()
                    .any(|&mirror| (column + mirror).abs_diff(width - 1) <= 1),
                "{frame} {column}"
            );
        }
    }
}

#[test]
fn every_weapon_card_is_distinct() {
    let catalog = Catalog::load();
    let cards: Vec<SpriteId> = SpriteId::ALL
        .into_iter()
        .filter(|id| id.name().starts_with("card_"))
        .collect();
    for (index, &first) in cards.iter().enumerate() {
        for &second in &cards[index + 1..] {
            assert_ne!(
                catalog.render(first, 0, Team::Red),
                catalog.render(second, 0, Team::Red),
                "{} {}",
                first.name(),
                second.name()
            );
        }
    }
}

#[test]
fn the_fist_is_red() {
    let catalog = Catalog::load();
    let neutral: Vec<Pixel> = ['k', 'w', 'g']
        .into_iter()
        .map(|key| Pixel::Color(palette_color(key).expect("palette key")))
        .collect();
    for id in [SpriteId::WeaponFist, SpriteId::HeldFist, SpriteId::CardFist] {
        for (index, frame) in catalog.sprite(id).frames.iter().enumerate() {
            let inked: Vec<Pixel> = frame
                .iter()
                .copied()
                .filter(|pixel| *pixel != Pixel::Clear && !neutral.contains(pixel))
                .collect();
            let red = inked
                .iter()
                .filter(|pixel| {
                    matches!(pixel, Pixel::Color(color)
                        if u16::from(color.r) > 2 * u16::from(color.g)
                            && u16::from(color.r) > 2 * u16::from(color.b))
                })
                .count();
            assert!(
                red * 5 >= inked.len() * 3,
                "{} {index}: {red}/{}",
                id.name(),
                inked.len()
            );
        }
    }
}

#[test]
fn every_frame_has_ink() {
    let catalog = Catalog::load();
    for id in SpriteId::ALL {
        for frame in 0..catalog.sprite(id).frames.len() {
            let image = catalog.render(id, frame, Team::Red);
            let has_ink = image
                .pixels
                .as_chunks::<4>()
                .0
                .iter()
                .any(|&[.., alpha]| alpha != 0);
            assert!(has_ink, "{} {frame}", id.name());
        }
    }
}

#[test]
fn characters_are_outlined() {
    let catalog = Catalog::load();
    let outline = Pixel::Color(palette_color('k').unwrap());
    let outlined = SpriteId::ALL.into_iter().filter(|id| {
        OUTLINED_PREFIXES
            .iter()
            .any(|prefix| id.name().starts_with(prefix))
    });
    for id in outlined {
        for (frame, pixels) in catalog.sprite(id).frames.iter().enumerate() {
            assert!(pixels.contains(&outline), "{} {frame}", id.name());
        }
    }
}

const CANOPIES: [SpriteId; 7] = [
    SpriteId::CanopyEquipe,
    SpriteId::CanopyRayures,
    SpriteId::CanopyDamier,
    SpriteId::CanopyEtoile,
    SpriteId::CanopyRequin,
    SpriteId::CanopyArc,
    SpriteId::CanopyFantome,
];

#[test]
fn every_canopy_keeps_the_strings_and_outline() {
    let catalog = Catalog::load();
    let fixed = |key: char| Pixel::Color(sf_assets::palette_color(key).unwrap());
    let shape = |pixel: &Pixel| match pixel {
        Pixel::Clear => Some('.'),
        _ if *pixel == fixed('k') => Some('k'),
        _ if *pixel == fixed('i') => Some('i'),
        _ => None,
    };
    let reference = catalog.sprite(SpriteId::Parachute);
    for id in CANOPIES {
        let canopy = catalog.sprite(id);
        for (frame, pixels) in reference.frames.iter().enumerate() {
            let expected: Vec<Option<char>> = pixels.iter().map(shape).collect();
            let drawn: Vec<Option<char>> = canopy.frames[frame].iter().map(shape).collect();
            assert_eq!(drawn, expected, "{} {frame}", id.name());
        }
    }
}

#[test]
fn canopies_are_distinct() {
    let catalog = Catalog::load();
    for frame in 0..4 {
        let images: Vec<_> = std::iter::once(SpriteId::Parachute)
            .chain(CANOPIES)
            .map(|id| catalog.render(id, frame, Team::Red))
            .collect();
        for (index, image) in images.iter().enumerate() {
            assert!(!images[index + 1..].contains(image), "{index} {frame}");
        }
    }
}

fn double_density_sprites() -> impl Iterator<Item = SpriteId> {
    SpriteId::ALL.into_iter().filter(|id| {
        DOUBLE_DENSITY_PREFIXES
            .iter()
            .any(|prefix| id.name().starts_with(prefix))
    })
}

#[test]
fn only_weapons_cards_projectiles_and_held_sprites_are_double_density() {
    for id in SpriteId::ALL {
        let fine = double_density_sprites().any(|other| other == id);
        assert_eq!(id.density(), if fine { 2 } else { 1 }, "{}", id.name());
    }
}

#[test]
fn double_density_sprites_have_whole_cell_sizes() {
    let catalog = Catalog::load();
    for id in double_density_sprites() {
        let sprite = catalog.sprite(id);
        assert_eq!(
            (sprite.width % 2, sprite.height % 2),
            (0, 0),
            "{}",
            id.name()
        );
    }
}

#[test]
fn no_double_density_sprite_is_a_plain_upscale() {
    let catalog = Catalog::load();
    for id in double_density_sprites() {
        let sprite = catalog.sprite(id);
        let width = sprite.width as usize;
        for (frame, pixels) in sprite.frames.iter().enumerate() {
            let different = pixels
                .iter()
                .enumerate()
                .filter(|&(index, pixel)| {
                    let (x, y) = (index % width, index / width);
                    *pixel != pixels[(y - y % 2) * width + (x - x % 2)]
                })
                .count();
            assert!(
                different * 100 >= pixels.len() * 15,
                "{} {frame} : {different} sur {}",
                id.name(),
                pixels.len()
            );
        }
    }
}

#[test]
fn held_frames_differ() {
    let catalog = Catalog::load();
    let held: Vec<SpriteId> = double_density_sprites()
        .filter(|id| id.name().starts_with("held_"))
        .collect();
    assert_eq!(held.len(), 36);
    for id in held {
        let frames: Vec<_> = (0..3)
            .map(|frame| catalog.render(id, frame, Team::Red))
            .collect();
        assert_eq!(catalog.sprite(id).frames.len(), 3, "{}", id.name());
        assert_ne!(frames[0], frames[1], "{}", id.name());
        assert_ne!(frames[1], frames[2], "{}", id.name());
        assert_ne!(frames[0], frames[2], "{}", id.name());
    }
}

#[test]
fn held_sprites_fit_in_the_hands() {
    let catalog = Catalog::load();
    for id in double_density_sprites().filter(|id| id.name().starts_with("held_")) {
        let sprite = catalog.sprite(id);
        assert!(sprite.width <= 28 && sprite.height <= 16, "{}", id.name());
        for (frame, pixels) in sprite.frames.iter().enumerate() {
            let glove = if id == SpriteId::HeldFist {
                ['R', 'l']
            } else {
                ['B', 'C']
            };
            let gloved = glove
                .into_iter()
                .all(|key| pixels.contains(&Pixel::Color(palette_color(key).unwrap())));
            assert!(gloved, "{} {frame}", id.name());
        }
    }
}
