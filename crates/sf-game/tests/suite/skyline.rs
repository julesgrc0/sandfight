use sf_core::IVec2;
use sf_game::mapgen::sea_level;
use sf_game::{
    BuildCanvas, GameSettings, Landform, MapOptions, MapSize, SEA_MARGIN, SHAPE_BOTTOM_PERCENT,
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

fn rows_of(settings: &GameSettings, canvas: &BuildCanvas) -> Vec<i32> {
    let zone = canvas.zone();
    Skyline::of_zones(settings, 2, &[canvas.submit()]).rows()
        [zone.min_x as usize..=zone.max_x as usize]
        .to_vec()
}

#[test]
fn a_skyline_canvas_starts_flat_and_refuses_the_brush() {
    let settings = shaped(MapSize::Small);
    let mut canvas = BuildCanvas::new(&settings, 2, 0, 1);
    let flat = Skyline::flat(&settings).rows()[0];
    assert!(canvas.is_skyline());
    assert_eq!(canvas.remaining_budget(), None);
    assert!(rows_of(&settings, &canvas).iter().all(|&row| row == flat));
    let at = IVec2 { x: 10, y: 100 };
    assert_eq!(canvas.stroke(at, at, 4, Material::Empty), 0);
    let mut free = BuildCanvas::new(&GameSettings::default(), 2, 0, 1);
    assert!(!free.is_skyline());
    assert!(!free.trace(at, at));
    assert_eq!(free.filled_cells(), 0);
}

#[test]
fn a_fast_trace_leaves_no_gap_and_stays_in_the_zone() {
    let settings = shaped(MapSize::Small);
    let mut canvas = BuildCanvas::new(&settings, 2, 0, 1);
    let zone = canvas.zone();
    let (top, bottom) = bounds(&settings);
    assert!(canvas.trace(IVec2 { x: -50, y: 80 }, IVec2 { x: 100, y: 155 }));
    let rows = rows_of(&settings, &canvas);
    for x in zone.min_x..=100 {
        assert_eq!(rows[x as usize], 80 + 75 * (x + 50) / 150, "{x}");
    }
    assert!(canvas.trace(IVec2 { x: 100, y: -40 }, IVec2 { x: 900, y: 900 }));
    let rows = rows_of(&settings, &canvas);
    assert_eq!(rows[100], top);
    assert_eq!(
        rows[zone.max_x as usize],
        -40 + 940 * (zone.max_x - 100) / 800
    );
    assert!(rows.iter().all(|row| (top..=bottom).contains(row)));
    let outside = (zone.max_x + 1..settings.map_size.dimensions().0)
        .all(|x| canvas.world().material(x, bottom) == Material::Empty);
    assert!(outside);
    assert!(!canvas.trace(IVec2 { x: 300, y: 80 }, IVec2 { x: 400, y: 80 }));
}

#[test]
fn the_skyline_canvas_shows_earth_rock_and_sea() {
    let settings = shaped(MapSize::Small);
    let mut canvas = BuildCanvas::new(&settings, 2, 0, 1);
    let height = MapSize::Small.dimensions().1;
    let (_, bottom) = bounds(&settings);
    let sea = sea_level(height);
    canvas.trace(IVec2 { x: 0, y: bottom }, IVec2 { x: 20, y: bottom });
    let world = canvas.world();
    assert_eq!(world.material(5, sea - 1), Material::Empty);
    assert_eq!(world.material(5, sea), Material::Water);
    assert_eq!(world.material(5, bottom), Material::Dirt);
    assert_eq!(world.material(5, height - 1), Material::Rock);
}

#[test]
fn a_skyline_can_be_levelled_reshaped_and_redrawn() {
    let settings = shaped(MapSize::Small);
    let mut canvas = BuildCanvas::new(&settings, 2, 1, 1);
    let flat = rows_of(&settings, &canvas);
    canvas.reshape(5);
    let drawn = canvas.submit();
    let shaped_rows = rows_of(&settings, &canvas);
    assert_ne!(shaped_rows, flat);
    canvas.reshape(6);
    assert_ne!(rows_of(&settings, &canvas), shaped_rows);
    assert!(canvas.redraw(&drawn));
    assert_eq!(rows_of(&settings, &canvas), shaped_rows);
    canvas.level();
    assert_eq!(rows_of(&settings, &canvas), flat);
    canvas.reshape(5);
    canvas.clear();
    assert_eq!(rows_of(&settings, &canvas), flat);
}
