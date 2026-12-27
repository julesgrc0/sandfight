use sf_game::mapgen::generate;
use sf_game::{
    Caves, Climate, Game, GameSettings, Lakes, Landform, LavaPools, MapOptions, MapSize, Relief,
    SEA_MARGIN, Structures, TerrainMode, TickInput, Vegetation,
};
use sf_sim::{Material, World};

const SEEDS: u64 = 6;
const REST_TICKS: u32 = 300;
const LANDING_TICKS: u32 = 240;
const LEAKY_DESERT_SEED: u64 = 6;
const BARE: MapOptions = MapOptions {
    climate: Climate::Any,
    relief: Relief::Hilly,
    caves: Caves::None,
    structures: Structures::None,
    lakes: Lakes::None,
    lava: LavaPools::None,
    vegetation: Vegetation::None,
    landform: Landform::Island,
    great_bridge: false,
};

fn settings(map_size: MapSize, map: MapOptions) -> GameSettings {
    GameSettings {
        map_size,
        terrain: TerrainMode::Generated,
        map,
        ..GameSettings::default()
    }
}

fn worlds(map: MapOptions) -> Vec<World> {
    (0..SEEDS)
        .map(|seed| generate(&settings(MapSize::Medium, map), 2, seed))
        .collect()
}

fn heart(world: &World) -> std::ops::Range<i32> {
    let width = world.width() - 2 * SEA_MARGIN;
    SEA_MARGIN + width / 4..SEA_MARGIN + width * 3 / 4
}

fn ground_row(world: &World, x: i32) -> i32 {
    (0..world.height())
        .find(|&y| world.material(x, y) != Material::Empty)
        .unwrap_or(world.height())
}

fn below_ground(world: &World) -> Vec<Material> {
    heart(world)
        .flat_map(|x| (ground_row(world, x)..world.height()).map(move |y| (x, y)))
        .map(|(x, y)| world.material(x, y))
        .collect()
}

fn amount(map: MapOptions, material: Material) -> usize {
    worlds(map)
        .iter()
        .flat_map(below_ground)
        .filter(|&found| found == material)
        .count()
}

fn relief_span(relief: Relief) -> i32 {
    worlds(MapOptions { relief, ..BARE })
        .iter()
        .map(|world| {
            let rows: Vec<i32> = heart(world).map(|x| ground_row(world, x)).collect();
            let highest = rows.iter().min().copied().unwrap_or(0);
            let lowest = rows.iter().max().copied().unwrap_or(0);
            lowest - highest
        })
        .sum()
}

fn extremes() -> Vec<MapOptions> {
    let base = MapOptions::default();
    let mut all = vec![
        BARE,
        MapOptions {
            relief: Relief::Steep,
            structures: Structures::Many,
            lakes: Lakes::Many,
            lava: LavaPools::Always,
            vegetation: Vegetation::Dense,
            ..base
        },
        MapOptions {
            relief: Relief::Flat,
            caves: Caves::Few,
            ..base
        },
    ];
    all.extend(
        [Climate::Temperate, Climate::Desert, Climate::Frozen].map(|climate| MapOptions {
            climate,
            lakes: Lakes::Many,
            ..base
        }),
    );
    all
}

#[test]
fn a_bare_island_is_solid_ground() {
    for world in worlds(BARE) {
        for material in below_ground(&world) {
            assert!(
                !matches!(
                    material,
                    Material::Empty
                        | Material::Water
                        | Material::Lava
                        | Material::Wood
                        | Material::Leaves
                ),
                "{material:?} under the ground of a bare island"
            );
        }
    }
}

#[test]
fn each_climate_lays_its_own_ground() {
    for (climate, own, foreign) in [
        (
            Climate::Temperate,
            Material::Grass,
            [Material::Ice, Material::Snow],
        ),
        (
            Climate::Desert,
            Material::Sand,
            [Material::Grass, Material::Ice],
        ),
        (
            Climate::Frozen,
            Material::Ice,
            [Material::Grass, Material::Sand],
        ),
    ] {
        let map = MapOptions { climate, ..BARE };
        assert!(amount(map, own) > 0, "{climate:?} has no {own:?}");
        for material in foreign {
            assert_eq!(amount(map, material), 0, "{climate:?} has {material:?}");
        }
    }
}

#[test]
fn relief_follows_its_option() {
    let [flat, hilly, steep] = Relief::ALL.map(relief_span);
    assert!(flat * 2 < hilly, "flat {flat} against hilly {hilly}");
    assert!(hilly * 3 < steep * 2, "hilly {hilly} against steep {steep}");
}

#[test]
fn caves_follow_their_option() {
    let [none, few, many] =
        Caves::ALL.map(|caves| amount(MapOptions { caves, ..BARE }, Material::Empty));
    assert_eq!(none, 0);
    assert!(few > 0);
    assert!(few * 3 < many * 2, "few {few} against many {many}");
}

#[test]
fn structures_follow_their_option() {
    let [none, normal, many] = Structures::ALL.map(|structures| {
        let map = MapOptions {
            structures,
            caves: Caves::Many,
            ..BARE
        };
        amount(map, Material::Wood)
    });
    assert_eq!(none, 0);
    assert!(normal > 0);
    assert!(many > normal, "many {many} against normal {normal}");
}

#[test]
fn lakes_follow_their_option() {
    let [none, normal, many] = Lakes::ALL.map(|lakes| {
        let map = MapOptions {
            climate: Climate::Temperate,
            lakes,
            ..BARE
        };
        amount(map, Material::Water)
    });
    assert_eq!(none, 0);
    assert!(normal > 0);
    assert!(many * 2 > normal * 3, "many {many} against normal {normal}");
}

#[test]
fn lava_follows_its_option() {
    let base = MapOptions {
        caves: Caves::Many,
        ..BARE
    };
    assert_eq!(amount(base, Material::Lava), 0);
    let always = MapOptions {
        lava: LavaPools::Always,
        ..base
    };
    for (seed, world) in worlds(always).iter().enumerate() {
        let lava = (0..world.height())
            .flat_map(|y| (0..world.width()).map(move |x| (x, y)))
            .any(|(x, y)| world.material(x, y) == Material::Lava);
        assert!(lava, "seed {seed} has no lava");
    }
}

#[test]
fn vegetation_follows_its_option() {
    let [none, normal, dense] = Vegetation::ALL.map(|vegetation| {
        let map = MapOptions {
            climate: Climate::Temperate,
            vegetation,
            ..BARE
        };
        amount(map, Material::Leaves)
    });
    assert_eq!(none, 0);
    assert!(normal > 0);
    assert!(dense > normal, "dense {dense} against normal {normal}");
}

#[test]
fn every_option_leaves_the_world_at_rest() {
    let leaky = MapOptions {
        climate: Climate::Desert,
        lakes: Lakes::Many,
        ..MapOptions::default()
    };
    let cases = extremes()
        .into_iter()
        .flat_map(|map| (0..2).map(move |seed| (map, seed)))
        .chain([(leaky, LEAKY_DESERT_SEED)]);
    for (map, seed) in cases {
        let mut world = generate(&settings(MapSize::Medium, map), 2, seed);
        for _ in 0..REST_TICKS {
            world.step();
        }
        assert!(world.is_settled(), "seed {seed} never rests with {map:?}");
    }
}

#[test]
fn units_start_safe_with_any_option() {
    for map in extremes() {
        let settings = GameSettings {
            units_per_player: 4,
            ..settings(MapSize::Small, map)
        };
        for seed in 0..2 {
            let world = generate(&settings, 4, seed);
            let mut game = Game::new(settings.clone(), 4, &world, seed);
            for _ in 0..LANDING_TICKS {
                game.step(&TickInput::default());
            }
            assert_eq!(game.units().len(), 16);
            for unit in game.units() {
                assert!(
                    unit.alive && unit.hp == settings.unit_hp,
                    "seed {seed}, unit {} is hurt with {map:?}",
                    unit.id
                );
            }
        }
    }
}

#[test]
fn settings_without_map_options_still_load() {
    let mut json = serde_json::to_value(GameSettings::default()).unwrap();
    json.as_object_mut().unwrap().remove("map");
    let old: GameSettings = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(old, GameSettings::default());
    json["map"] = serde_json::json!({ "climate": "Desert" });
    let partial: GameSettings = serde_json::from_value(json).unwrap();
    assert_eq!(partial.map.climate, Climate::Desert);
    assert_eq!(partial.map.caves, Caves::Many);
}

#[test]
fn sanitizing_keeps_the_map_options() {
    for map in extremes() {
        assert_eq!(settings(MapSize::Small, map).sanitized().map, map);
    }
}

#[test]
fn old_map_options_still_load() {
    let old = r#"{"climate":"Desert","relief":"Steep","caves":"Few","structures":"Many",
        "lakes":"None","lava":"Always","vegetation":"Dense"}"#;
    let loaded: MapOptions = serde_json::from_str(old).expect("old map options");
    assert_eq!(loaded.relief, Relief::Steep);
    assert_eq!(loaded.landform, Landform::Island);
    assert!(!loaded.great_bridge);
}
