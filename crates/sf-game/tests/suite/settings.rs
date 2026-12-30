use sf_core::Fx;
use sf_game::tuning::TICKS_PER_SECOND;
use sf_game::{
    Aiming, Behavior, CrateRate, GameSettings, MapSize, TerrainMode, WeaponCategory, WeaponKind,
};
use sf_sim::Material;
use std::collections::HashSet;

fn extreme(low: bool) -> GameSettings {
    let (small, big) = (0, 1_000_000_000);
    let pick = |value: u32| if low { small } else { value.max(big) };
    GameSettings {
        max_players: if low { 0 } else { 255 },
        units_per_player: if low { 0 } else { 255 },
        unit_hp: if low { i32::MIN } else { i32::MAX },
        build_seconds: pick(1),
        turn_seconds: pick(1),
        retreat_seconds: pick(1),
        rounds_to_win: if low { 0 } else { 255 },
        build_budget: Some(pick(1)),
        sudden_death_turn: Some(pick(1)),
        ammo: [if low { -100 } else { 100 }; WeaponKind::COUNT],
        ..GameSettings::default()
    }
}

const NEW_WEAPONS: [WeaponKind; 7] = [
    WeaponKind::Grapple,
    WeaponKind::TimePill,
    WeaponKind::AtomicBomb,
    WeaponKind::XRay,
    WeaponKind::Clone,
    WeaponKind::FragGrenade,
    WeaponKind::Bubble,
];

#[test]
fn defaults_match_design() {
    let settings = GameSettings::default();
    assert_eq!(settings.map_size, MapSize::Medium);
    assert_eq!(settings.max_players, 4);
    assert_eq!(settings.units_per_player, 2);
    assert_eq!(settings.unit_hp, 100);
    assert_eq!(settings.build_seconds, 90);
    assert_eq!(settings.turn_seconds, 45);
    assert_eq!(settings.retreat_seconds, 3);
    assert!(settings.wind);
    assert!(settings.fall_damage);
    assert_eq!(settings.rounds_to_win, 2);
    assert_eq!(settings.crates, CrateRate::Normal);
    assert_eq!(settings.build_budget, None);
    assert_eq!(settings.sudden_death_turn, Some(20));
    assert_eq!(
        settings.materials,
        Material::paintable().collect::<Vec<_>>()
    );
    for weapon in WeaponKind::ALL {
        assert_eq!(
            settings.ammo[weapon.index()],
            weapon.spec().default_ammo,
            "{weapon:?}"
        );
    }
    assert_eq!(GameSettings::ticks(3), 3 * TICKS_PER_SECOND);
    assert_eq!(CrateRate::Off.chance(), (0, 1));
    assert_eq!(CrateRate::Rare.chance(), (1, 6));
    assert_eq!(CrateRate::Normal.chance(), (1, 3));
    assert_eq!(CrateRate::Frequent.chance(), (1, 2));
}

#[test]
fn map_sizes_offer_more_room() {
    assert_eq!(MapSize::Small.dimensions(), (416, 216));
    assert_eq!(MapSize::Medium.dimensions(), (640, 324));
    assert_eq!(MapSize::Large.dimensions(), (864, 432));
    assert_eq!(MapSize::Huge.dimensions(), (1280, 648));
    assert_eq!(MapSize::Small.name_fr(), "Petite");
    assert_eq!(MapSize::Medium.name_fr(), "Moyenne");
    assert_eq!(MapSize::Large.name_fr(), "Grande");
    assert_eq!(MapSize::Huge.name_fr(), "Immense");
    assert_eq!(MapSize::ALL.len(), 4);
}

#[test]
fn sanitize_clamps_everything() {
    let low = extreme(true).sanitized();
    assert_eq!(low.max_players, 2);
    assert_eq!(low.units_per_player, 1);
    assert_eq!(low.unit_hp, 10);
    assert_eq!(low.build_seconds, 15);
    assert_eq!(low.turn_seconds, 5);
    assert_eq!(low.retreat_seconds, 0);
    assert_eq!(low.rounds_to_win, 1);
    assert_eq!(low.build_budget, Some(50));
    assert_eq!(low.sudden_death_turn, Some(1));
    assert_eq!(low.ammo, [-1; WeaponKind::COUNT]);

    let high = extreme(false).sanitized();
    assert_eq!(high.max_players, 8);
    assert_eq!(high.units_per_player, 4);
    assert_eq!(high.unit_hp, 200);
    assert_eq!(high.build_seconds, 600);
    assert_eq!(high.turn_seconds, 180);
    assert_eq!(high.retreat_seconds, 10);
    assert_eq!(high.rounds_to_win, 9);
    assert_eq!(high.build_budget, Some(1_000_000));
    assert_eq!(high.sudden_death_turn, Some(999));
    assert_eq!(high.ammo, [9; WeaponKind::COUNT]);
}

#[test]
fn sanitize_materials() {
    let settings = GameSettings {
        materials: vec![
            Material::Sand,
            Material::Bedrock,
            Material::Water,
            Material::Sand,
            Material::Body,
            Material::Rock,
            Material::Water,
        ],
        ..GameSettings::default()
    };
    assert_eq!(
        settings.sanitized().materials,
        vec![Material::Sand, Material::Water, Material::Rock]
    );
    let empty = GameSettings {
        materials: Vec::new(),
        ..GameSettings::default()
    };
    assert_eq!(
        empty.sanitized().materials,
        Material::paintable().collect::<Vec<_>>()
    );
    let only_forbidden = GameSettings {
        materials: vec![Material::Bedrock, Material::Body],
        ..GameSettings::default()
    };
    assert_eq!(
        only_forbidden.sanitized().materials,
        Material::paintable().collect::<Vec<_>>()
    );
}

#[test]
fn ammo_all_zero_falls_back() {
    let settings = GameSettings {
        ammo: [0; WeaponKind::COUNT],
        ..GameSettings::default()
    };
    assert_eq!(settings.sanitized().ammo, GameSettings::default().ammo);
}

#[test]
fn weapon_table() {
    let rocket = WeaponKind::Rocket.spec();
    assert_eq!(rocket.name_fr, "Roquette");
    assert_eq!(rocket.aiming, Aiming::AngleAndPower);
    assert!(!rocket.uses_fuse);
    assert_eq!(rocket.shots, 1);
    assert_eq!(rocket.default_ammo, -1);
    assert_eq!(rocket.radius, 10);
    assert_eq!(rocket.damage, 45);
    assert_eq!(rocket.knockback, Fx::from_ratio(5, 2));
    assert!(rocket.wind);

    let fist = WeaponKind::Fist.spec();
    assert_eq!(fist.name_fr, "Coup de poing");
    assert_eq!(fist.aiming, Aiming::None);
    assert!(!fist.uses_fuse);
    assert_eq!(fist.shots, 1);
    assert_eq!(fist.default_ammo, -1);
    assert_eq!(fist.radius, 0);
    assert_eq!(fist.damage, 30);
    assert_eq!(fist.knockback, Fx::from_int(3));
    assert!(!fist.wind);

    assert_eq!(WeaponKind::Rifle.spec().shots, 2);
    assert!(WeaponKind::Grenade.spec().uses_fuse);
    assert_eq!(WeaponKind::Airstrike.spec().aiming, Aiming::Target);
    assert_eq!(WeaponKind::Teleporter.spec().aiming, Aiming::Target);
    assert_eq!(WeaponKind::COUNT, WeaponKind::ALL.len());
    for weapon in WeaponKind::ALL {
        assert_eq!(WeaponKind::from_index(weapon.index()), Some(weapon));
    }
    assert_eq!(WeaponKind::from_index(WeaponKind::COUNT), None);
    let names: HashSet<&str> = WeaponKind::ALL
        .iter()
        .map(|weapon| weapon.spec().name_fr)
        .collect();
    assert_eq!(names.len(), WeaponKind::COUNT);
    assert_eq!(WeaponKind::COUNT, 36);
    assert_eq!(WeaponKind::ALL[14..21], NEW_WEAPONS);
    let rows = [
        (
            "Grappin",
            Aiming::Angle,
            false,
            2,
            (0, 0, Fx::ZERO),
            Behavior::Grapple,
        ),
        (
            "Pilule temporelle",
            Aiming::None,
            false,
            1,
            (0, 0, Fx::ZERO),
            Behavior::TimePill,
        ),
        (
            "Bombe atomique",
            Aiming::Target,
            false,
            1,
            (48, 150, Fx::from_int(5)),
            Behavior::Atomic,
        ),
        (
            "Rayon X",
            Aiming::Angle,
            false,
            2,
            (0, 35, Fx::ZERO),
            Behavior::Beam,
        ),
        (
            "Clone zombie",
            Aiming::Power,
            false,
            1,
            (12, 50, Fx::from_ratio(5, 2)),
            Behavior::Clone,
        ),
        (
            "Grenade à fragmentation",
            Aiming::AngleAndPower,
            true,
            2,
            (6, 30, Fx::from_ratio(3, 2)),
            Behavior::Bouncing,
        ),
        (
            "Bulle de protection",
            Aiming::None,
            false,
            1,
            (0, 0, Fx::ZERO),
            Behavior::Shield,
        ),
    ];
    for (weapon, row) in NEW_WEAPONS.into_iter().zip(rows) {
        let (name, aiming, uses_fuse, ammo, blast, behavior) = row;
        let spec = weapon.spec();
        assert_eq!(spec.name_fr, name);
        assert_eq!(spec.aiming, aiming, "{weapon:?}");
        assert_eq!(spec.uses_fuse, uses_fuse, "{weapon:?}");
        assert_eq!(spec.shots, 1, "{weapon:?}");
        assert_eq!(spec.default_ammo, ammo, "{weapon:?}");
        assert_eq!((spec.radius, spec.damage, spec.knockback), blast);
        assert!(!spec.wind, "{weapon:?}");
        assert_eq!(weapon.behavior(), behavior);
    }
    assert!(Aiming::AngleAndPower.charges());
    assert!(Aiming::Power.charges());
    for aiming in [Aiming::None, Aiming::Angle, Aiming::Target] {
        assert!(!aiming.charges(), "{aiming:?}");
    }
}

#[test]
fn the_host_can_stock_every_new_weapon() {
    for weapon in NEW_WEAPONS {
        let mut ammo = [0; WeaponKind::COUNT];
        ammo[weapon.index()] = 9;
        let settings = GameSettings {
            ammo,
            ..GameSettings::default()
        };
        assert_eq!(settings.sanitized().ammo, ammo, "{weapon:?}");
    }
    assert_eq!(GameSettings::default(), GameSettings::default().sanitized());
}

#[test]
fn settings_roundtrip_postcard() {
    let settings = GameSettings {
        build_budget: Some(1234),
        sudden_death_turn: None,
        ..GameSettings::default()
    };
    let bytes = postcard::to_allocvec(&settings).unwrap();
    let decoded: GameSettings = postcard::from_bytes(&bytes).unwrap();
    assert_eq!(decoded, settings);
}

#[test]
fn terrain_mode_defaults_to_drawn_and_survives_sanitizing() {
    assert_eq!(GameSettings::default().terrain, TerrainMode::Drawn);
    let generated = GameSettings {
        terrain: TerrainMode::Generated,
        ..GameSettings::default()
    };
    assert_eq!(generated.sanitized().terrain, TerrainMode::Generated);
    assert_eq!(TerrainMode::Generated.name_fr(), "Généré");
    assert_eq!(TerrainMode::Drawn.name_fr(), "Dessiné");
}

#[test]
fn every_weapon_belongs_to_exactly_one_category() {
    for weapon in WeaponKind::ALL {
        let holders: Vec<WeaponCategory> = WeaponCategory::ALL
            .into_iter()
            .filter(|category| category.weapons().contains(&weapon))
            .collect();
        assert_eq!(holders, [weapon.category()], "{weapon:?}");
    }
    let listed: HashSet<WeaponKind> = WeaponCategory::ALL
        .into_iter()
        .flat_map(WeaponCategory::weapons)
        .copied()
        .collect();
    assert_eq!(listed.len(), WeaponKind::COUNT);
    assert_eq!(
        WeaponCategory::ALL.map(WeaponCategory::name_fr),
        [
            "Tirs",
            "Explosifs",
            "Matières",
            "Renforts",
            "Outils",
            "Bâtiments"
        ]
    );
    assert!(
        WeaponCategory::ALL
            .into_iter()
            .all(|category| category.weapons().len() <= 6)
    );
}

#[test]
fn settings_saved_before_the_bubble_still_read() {
    let mut saved = serde_json::to_value(GameSettings::default()).expect("json");
    let ammo = saved["ammo"].as_array_mut().expect("ammo");
    ammo.truncate(20);
    ammo[WeaponKind::Dynamite.index()] = 5.into();
    let read: GameSettings = serde_json::from_value(saved.clone()).expect("old settings");
    assert_eq!(read.ammo[WeaponKind::Dynamite.index()], 5);
    assert_eq!(read.ammo[WeaponKind::Bubble.index()], 1);
    saved["ammo"] = vec![1; WeaponKind::COUNT + 1].into();
    assert!(serde_json::from_value::<GameSettings>(saved).is_err());
}
