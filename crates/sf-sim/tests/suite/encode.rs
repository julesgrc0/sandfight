use proptest::prelude::*;
use sf_core::IRect;
use sf_sim::scenes::busy_scene;
use sf_sim::{DecodeError, Material, World};

const PALETTE: [Material; 8] = [
    Material::Empty,
    Material::Rock,
    Material::Dirt,
    Material::Sand,
    Material::Water,
    Material::Oil,
    Material::Lava,
    Material::Wood,
];

fn materials_in(world: &World, rect: IRect) -> Vec<Material> {
    let mut materials = Vec::new();
    for y in rect.min_y..=rect.max_y {
        for x in rect.min_x..=rect.max_x {
            materials.push(world.material(x, y));
        }
    }
    materials
}

proptest! {
    #[test]
    fn materials_roundtrip(
        x in -10i32..50,
        y in -10i32..40,
        w in 1i32..60,
        h in 1i32..50,
        picks in proptest::collection::vec(0usize..8, 40 * 30),
    ) {
        let mut source = World::new(40, 30, 9);
        for (index, pick) in picks.iter().enumerate() {
            source.place(index as i32 % 40, index as i32 / 40, PALETTE[*pick]);
        }
        let rect = IRect::from_pos_size(x, y, w, h);
        let clipped = rect.intersect(&source.bounds());
        let data = source.encode_materials(rect);
        let mut target = World::new(40, 30, 9);
        prop_assert_eq!(target.decode_materials(rect, &data), Ok(()));
        if !clipped.is_empty() {
            prop_assert_eq!(materials_in(&target, clipped), materials_in(&source, clipped));
        }
    }
}

#[test]
fn decode_rejects_garbage() {
    let mut world = World::new(4, 4, 1);
    let rect = IRect::new(0, 0, 0, 0);
    assert_eq!(
        world.decode_materials(rect, &[]),
        Err(DecodeError::Truncated)
    );
    assert_eq!(
        world.decode_materials(rect, &[1]),
        Err(DecodeError::Truncated)
    );
    assert_eq!(
        world.decode_materials(rect, &[1, 1]),
        Err(DecodeError::Truncated)
    );
    assert_eq!(
        world.decode_materials(rect, &[1, 1, 200]),
        Err(DecodeError::InvalidMaterial(200))
    );
    assert_eq!(
        world.decode_materials(rect, &[9, 1, 2]),
        Err(DecodeError::BadVersion(9))
    );
    assert_eq!(
        world.decode_materials(rect, &[1, 2, 2]),
        Err(DecodeError::SizeMismatch)
    );
    assert_eq!(
        world.decode_materials(rect, &[1, 1, 2, 7]),
        Err(DecodeError::SizeMismatch)
    );
    assert_eq!(world.material(0, 0), Material::Empty);
}

#[test]
fn decode_wakes_the_rect() {
    let mut source = World::new(10, 10, 2);
    source.place(3, 3, Material::Sand);
    let data = source.encode_materials(source.bounds());
    let mut target = World::new(10, 10, 2);
    target.decode_materials(target.bounds(), &data).unwrap();
    assert!(target.active_chunks() >= 1);
    assert_eq!(target.material(3, 3), Material::Sand);
}

#[test]
fn snapshot_restore_continues_identically() {
    let mut original = busy_scene(21);
    for _ in 0..100 {
        original.step();
    }
    let mut restored = World::from_snapshot(&original.snapshot()).unwrap();
    assert_eq!(restored.checksum(), original.checksum());
    for step in 0..300 {
        original.step();
        restored.step();
        assert_eq!(restored.checksum(), original.checksum(), "step {step}");
    }
}

#[test]
fn snapshot_rejects_garbage() {
    let data = busy_scene(1).snapshot();
    assert_eq!(
        World::from_snapshot(&[]).err(),
        Some(DecodeError::Truncated)
    );
    assert_eq!(
        World::from_snapshot(&[7]).err(),
        Some(DecodeError::BadVersion(7))
    );
    assert_eq!(
        World::from_snapshot(&data[..data.len() - 1]).err(),
        Some(DecodeError::Truncated)
    );
    let mut padded = data.clone();
    padded.push(0);
    assert_eq!(
        World::from_snapshot(&padded).err(),
        Some(DecodeError::SizeMismatch)
    );
    let mut huge = data;
    huge[1..5].copy_from_slice(&i32::MAX.to_le_bytes());
    assert_eq!(
        World::from_snapshot(&huge).err(),
        Some(DecodeError::SizeMismatch)
    );
}

#[test]
fn layered_map_encodes_small() {
    let mut world = World::new(480, 270, 3);
    let bounds = world.bounds();
    for y in 90..180 {
        for x in 0..480 {
            world.place(x, y, Material::Dirt);
        }
    }
    for y in 180..270 {
        for x in 0..480 {
            world.place(x, y, Material::Rock);
        }
    }
    assert!(world.encode_materials(bounds).len() < 4096);
}
