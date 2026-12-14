mod common;

use common::painted_canvas;
use proptest::prelude::*;
use sf_core::{IRect, IVec2};
use sf_game::tuning::SKY_FRACTION;
use sf_game::{BuildCanvas, GameSettings, MapSize, ZoneData, assemble_world, zone_rect};
use sf_sim::{Material, World};

fn solid_cells(world: &World, rect: IRect) -> u32 {
    world.count_in_rect(rect, |mat| mat != Material::Empty)
}

fn allowing(materials: &[Material]) -> GameSettings {
    GameSettings {
        materials: materials.to_vec(),
        ..GameSettings::default()
    }
}

#[test]
fn zones_tile_the_map() {
    for size in MapSize::ALL {
        let (width, height) = size.dimensions();
        for count in 1..=8usize {
            let rects: Vec<IRect> = (0..count)
                .map(|index| zone_rect(width, height, count, index))
                .collect();
            assert_eq!(rects[0].min_x, 0);
            assert_eq!(rects[count - 1].max_x, width - 1);
            for (index, rect) in rects.iter().enumerate() {
                assert_eq!(rect.min_y, height / SKY_FRACTION);
                assert_eq!(rect.max_y, height - 1);
                assert!(rect.width() >= 1);
                if index > 0 {
                    assert_eq!(rect.min_x, rects[index - 1].max_x + 1);
                    assert!(rect.intersect(&rects[index - 1]).is_empty());
                }
            }
            let widths: Vec<i32> = rects.iter().map(IRect::width).collect();
            let narrowest = widths.iter().min().unwrap();
            let widest = widths.iter().max().unwrap();
            assert!(widest - narrowest <= 1);
        }
    }
}

#[test]
fn stroke_is_clipped_to_zone() {
    let settings = GameSettings::default();
    let mut canvas = BuildCanvas::new(&settings, 2, 0, 1);
    let (width, height) = settings.map_size.dimensions();
    let painted = canvas.stroke(
        IVec2 {
            x: -50,
            y: height / 2,
        },
        IVec2 {
            x: width + 50,
            y: height / 2,
        },
        12,
        Material::Rock,
    );
    assert!(painted > 0);
    let zone = canvas.zone();
    let world = canvas.world();
    assert_eq!(solid_cells(world, zone), painted);
    assert_eq!(solid_cells(world, world.bounds()), painted);
    assert_eq!(canvas.filled_cells(), painted);
}

#[test]
fn disallowed_materials_paint_nothing() {
    let mut canvas = BuildCanvas::new(&allowing(&[Material::Sand]), 2, 1, 1);
    let zone = canvas.zone();
    let y = (zone.min_y + zone.max_y) / 2;
    let from = IVec2 { x: zone.min_x, y };
    let to = IVec2 { x: zone.max_x, y };
    for mat in [
        Material::Rock,
        Material::Bedrock,
        Material::Body,
        Material::Lava,
    ] {
        assert_eq!(canvas.stroke(from, to, 3, mat), 0);
    }
    assert_eq!(canvas.filled_cells(), 0);
    assert!(canvas.stroke(from, to, 3, Material::Sand) > 0);
}

#[test]
fn eraser_works() {
    let mut canvas = painted_canvas(&GameSettings::default(), 2, 0, Material::Rock);
    assert!(canvas.filled_cells() > 0);
    let zone = canvas.zone();
    let erased = canvas.stroke(
        IVec2 {
            x: zone.min_x,
            y: zone.min_y,
        },
        IVec2 {
            x: zone.max_x,
            y: zone.max_y,
        },
        12,
        Material::Empty,
    );
    assert!(erased > 0);
    let from = IVec2 {
        x: zone.min_x,
        y: (zone.min_y + zone.max_y) / 2,
    };
    let to = IVec2 {
        x: zone.max_x,
        y: (zone.min_y + zone.max_y) / 2,
    };
    canvas.stroke(from, to, 12, Material::Empty);
    assert_eq!(canvas.filled_cells(), 0);
}

#[test]
fn clear_empties_the_zone() {
    let mut canvas = painted_canvas(&GameSettings::default(), 3, 1, Material::Dirt);
    assert!(canvas.filled_cells() > 0);
    canvas.clear();
    assert_eq!(canvas.filled_cells(), 0);
}

#[test]
fn budget_limits_painting() {
    let settings = GameSettings {
        build_budget: Some(50),
        ..GameSettings::default()
    };
    let mut canvas = BuildCanvas::new(&settings, 2, 0, 1);
    assert_eq!(canvas.remaining_budget(), Some(50));
    let zone = canvas.zone();
    let y = (zone.min_y + zone.max_y) / 2;
    let from = IVec2 { x: zone.min_x, y };
    let to = IVec2 { x: zone.max_x, y };
    assert!(canvas.stroke(from, to, 3, Material::Rock) >= 50);
    let filled = canvas.filled_cells();
    assert!(filled >= 50);
    assert_eq!(canvas.remaining_budget(), Some(0));
    assert_eq!(canvas.stroke(from, to, 5, Material::Sand), 0);
    assert_eq!(canvas.filled_cells(), filled);
    assert!(canvas.stroke(from, to, 12, Material::Empty) > 0);
    assert!(canvas.remaining_budget().unwrap() > 0);
    let unlimited = BuildCanvas::new(&GameSettings::default(), 2, 0, 1);
    assert_eq!(unlimited.remaining_budget(), None);
}

#[test]
fn render_dirty_reports_painted_area() {
    let mut canvas = painted_canvas(&GameSettings::default(), 2, 0, Material::Rock);
    assert!(!canvas.take_render_dirty().is_empty());
}

#[test]
fn submit_and_assemble_roundtrip() {
    let settings = GameSettings::default();
    let first = painted_canvas(&settings, 2, 0, Material::Rock);
    let second = painted_canvas(&settings, 2, 1, Material::Sand);
    let zones = vec![second.submit(), first.submit()];
    let world = assemble_world(&settings, 2, &zones, 9);
    let (width, height) = settings.map_size.dimensions();
    assert_eq!((world.width(), world.height()), (width, height));
    for canvas in [&first, &second] {
        let zone = canvas.zone();
        for y in zone.min_y..=zone.max_y {
            for x in zone.min_x..=zone.max_x {
                assert_eq!(world.material(x, y), canvas.world().material(x, y));
            }
        }
    }
    let sky = IRect::new(0, 0, width - 1, height / SKY_FRACTION - 1);
    assert_eq!(solid_cells(&world, sky), 0);
    assert!(!world.is_settled());
}

#[test]
fn assemble_rejects_bad_zones() {
    let settings = allowing(&[Material::Sand]);
    let (width, height) = settings.map_size.dimensions();
    let zone_of = |index: usize| zone_rect(width, height, 2, index);
    let all_materials = GameSettings::default();

    let garbage = ZoneData {
        index: 0,
        encoded: vec![255; 40],
    };
    let world = assemble_world(&settings, 2, &[garbage], 1);
    assert_eq!(solid_cells(&world, world.bounds()), 0);

    let valid = painted_canvas(&settings, 2, 0, Material::Sand).submit();
    let truncated = ZoneData {
        index: 0,
        encoded: valid.encoded[..valid.encoded.len() / 2].to_vec(),
    };
    let world = assemble_world(&settings, 2, &[truncated], 1);
    assert_eq!(solid_cells(&world, world.bounds()), 0);

    let mut forged_world = World::new(width, height, 0);
    let zone = zone_of(0);
    for x in zone.min_x..=zone.max_x {
        forged_world.place(x, zone.min_y, Material::Bedrock);
        forged_world.place(x, zone.min_y + 1, Material::Body);
        forged_world.place(x, zone.min_y + 2, Material::Lava);
        forged_world.place(x, zone.min_y + 3, Material::Sand);
    }
    let forged = ZoneData {
        index: 0,
        encoded: forged_world.encode_materials(zone),
    };
    let world = assemble_world(&settings, 2, &[forged], 1);
    let mut sand = 0;
    for y in 0..height {
        for x in 0..width {
            let mat = world.material(x, y);
            assert!(mat == Material::Empty || mat == Material::Sand);
            sand += u32::from(mat == Material::Sand);
        }
    }
    assert_eq!(sand, zone.width() as u32);

    let rock_first = painted_canvas(&all_materials, 2, 0, Material::Sand).submit();
    let second_try = painted_canvas(&all_materials, 2, 0, Material::Rock).submit();
    let world = assemble_world(&all_materials, 2, &[rock_first.clone(), second_try], 1);
    let reference = assemble_world(&all_materials, 2, &[rock_first], 1);
    assert_eq!(world.count(Material::Rock), 0);
    assert_eq!(world.checksum(), reference.checksum());
    assert!(world.count(Material::Sand) > 0);
    assert_eq!(solid_cells(&world, zone_of(1)), 0);

    let stray = ZoneData {
        index: 5,
        encoded: painted_canvas(&all_materials, 2, 1, Material::Rock)
            .submit()
            .encoded,
    };
    let far_stray = ZoneData {
        index: 200,
        encoded: stray.encoded.clone(),
    };
    let world = assemble_world(&all_materials, 2, &[stray, far_stray], 1);
    assert_eq!(solid_cells(&world, world.bounds()), 0);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    #[test]
    fn assemble_never_panics(
        raw in prop::collection::vec(
            (any::<u8>(), prop::collection::vec(any::<u8>(), 0..300)),
            0..12,
        ),
        players in 0usize..12,
    ) {
        let zones: Vec<ZoneData> = raw
            .into_iter()
            .map(|(index, encoded)| ZoneData { index, encoded })
            .collect();
        let world = assemble_world(&GameSettings::default(), players, &zones, 3);
        let allowed = GameSettings::default().materials;
        for y in 0..world.height() {
            for x in 0..world.width() {
                let mat = world.material(x, y);
                prop_assert!(mat == Material::Empty || allowed.contains(&mat));
            }
        }
    }
}
