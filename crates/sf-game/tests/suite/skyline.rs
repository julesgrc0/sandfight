use sf_game::{
    GameSettings, Landform, MapOptions, MapSize, SEA_MARGIN, SHAPE_BOTTOM_PERCENT,
    SHAPE_TOP_PERCENT, SeasonMode, Skyline, TerrainMode, ZoneData, bot_zone_data, zone_rect,
};
use sf_sim::{Material, World};

fn shaped(size: MapSize) -> GameSettings {
    GameSettings {
        map_size: size,
        terrain: TerrainMode::Shaped,
        ..GameSettings::default()
    }
}

fn bounds(settings: &GameSettings) -> (i32, i32) {
    let height = settings.map_size.dimensions().1;
    (
        height * SHAPE_TOP_PERCENT / 100,
        height * SHAPE_BOTTOM_PERCENT / 100,
    )
}

fn zone_of(
    settings: &GameSettings,
    count: usize,
    index: usize,
    cells: &[(i32, i32, Material)],
) -> ZoneData {
    let (width, height) = settings.map_size.dimensions();
    let rect = zone_rect(width, height, count, index);
    let mut world = World::new(width, height, 1);
    for &(x, y, material) in cells {
        world.place(rect.min_x + x, y, material);
    }
    ZoneData {
        index: index as u8,
        encoded: world.encode_materials(rect),
    }
}

#[test]
fn a_flat_skyline_starts_at_the_middle() {
    for size in MapSize::ALL {
        let settings = shaped(size);
        let (width, height) = size.dimensions();
        let flat = Skyline::flat(&settings);
        assert_eq!(flat.rows().len(), width as usize);
        assert!(flat.rows().iter().all(|&row| row == height * 55 / 100));
    }
}

#[test]
fn a_skyline_survives_encoding() {
    for size in MapSize::ALL {
        let settings = shaped(size);
        let zones: Vec<ZoneData> = (0..4)
            .map(|index| bot_zone_data(&settings, 4, index, 9 + index as u64))
            .collect();
        let skyline = Skyline::of_zones(&settings, 4, &zones);
        assert_ne!(skyline, Skyline::flat(&settings));
        let bytes = skyline.encode();
        assert_eq!(bytes.len(), size.dimensions().0 as usize * 2);
        assert_eq!(Skyline::decode(&settings, &bytes), Some(skyline));
    }
}

#[test]
fn bad_lengths_and_rows_are_refused() {
    let settings = shaped(MapSize::Small);
    let good = Skyline::flat(&settings).encode();
    assert_eq!(Skyline::decode(&settings, &[]), None);
    assert_eq!(Skyline::decode(&settings, &good[1..]), None);
    assert_eq!(
        Skyline::decode(&settings, &[good.clone(), vec![0, 0]].concat()),
        None
    );
    assert_eq!(Skyline::decode(&shaped(MapSize::Medium), &good), None);
    let (top, bottom) = bounds(&settings);
    for (row, accepted) in [
        (top, true),
        (bottom, true),
        (top - 1, false),
        (bottom + 1, false),
        (i32::from(u16::MAX), false),
    ] {
        let mut bytes = good.clone();
        bytes[6..8].copy_from_slice(&(row as u16).to_le_bytes());
        assert_eq!(
            Skyline::decode(&settings, &bytes).is_some(),
            accepted,
            "{row}"
        );
    }
}

#[test]
fn each_column_reads_its_first_ground_cell() {
    let settings = shaped(MapSize::Small);
    let height = MapSize::Small.dimensions().1;
    let (top, bottom) = bounds(&settings);
    let zone = zone_of(
        &settings,
        2,
        0,
        &[
            (0, 100, Material::Water),
            (0, 120, Material::Dirt),
            (1, 90, Material::Rock),
            (2, height / 5, Material::Dirt),
            (3, height - 1, Material::Dirt),
            (4, 100, Material::Water),
        ],
    );
    let skyline = Skyline::of_zones(&settings, 2, &[zone]);
    let flat = Skyline::flat(&settings).rows()[0];
    assert_eq!(skyline.rows()[..6], [120, 90, top, bottom, flat, flat]);
}

#[test]
fn missing_and_hostile_zones_only_give_a_valid_line() {
    let settings = shaped(MapSize::Small);
    let flat = Skyline::flat(&settings);
    assert_eq!(Skyline::of_zones(&settings, 4, &[]), flat);
    let junk = [
        ZoneData {
            index: 0,
            encoded: vec![255; 40],
        },
        ZoneData {
            index: 1,
            encoded: Vec::new(),
        },
        ZoneData {
            index: 200,
            encoded: bot_zone_data(&settings, 4, 2, 3).encoded,
        },
    ];
    assert_eq!(Skyline::of_zones(&settings, 4, &junk), flat);
    let owned = Skyline::of_zones(&settings, 2, &[bot_zone_data(&settings, 2, 1, 3)]);
    let half = owned.rows().len() / 2;
    assert_eq!(owned.rows()[..half], flat.rows()[..half]);
    assert_ne!(owned.rows()[half..], flat.rows()[half..]);
}

#[test]
fn a_shaped_match_is_drawn_by_hand_on_a_natural_map() {
    assert!(TerrainMode::Drawn.is_handmade() && !TerrainMode::Drawn.is_natural());
    assert!(TerrainMode::Generated.is_natural() && !TerrainMode::Generated.is_handmade());
    assert!(TerrainMode::Shaped.is_handmade() && TerrainMode::Shaped.is_natural());
    assert_eq!(TerrainMode::Shaped.name_fr(), "Forme de la carte");
    assert_eq!(TerrainMode::ALL.len(), 3);
}

#[test]
fn shaped_settings_keep_an_island_with_seasons_and_an_open_sea() {
    let settings = GameSettings {
        terrain: TerrainMode::Shaped,
        seasons: SeasonMode::Auto,
        map: MapOptions {
            landform: Landform::Cavern,
            great_bridge: true,
            ..MapOptions::default()
        },
        ..GameSettings::default()
    };
    let clean = settings.sanitized();
    assert_eq!(clean.map.landform, Landform::Island);
    assert!(!clean.map.great_bridge);
    assert!(!clean.is_underground());
    assert_eq!(clean.seasons, SeasonMode::Auto);
    assert_eq!(clean.sea_margin(), SEA_MARGIN);
}
