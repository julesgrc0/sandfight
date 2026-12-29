use proptest::prelude::*;
use sf_core::{IRect, StateHasher};
use sf_sim::scenes::{busy_scene, idle_terrain, water_pool};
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

fn fingerprint(bytes: &[u8]) -> u64 {
    let mut hasher = StateHasher::new();
    hasher.write_bytes(bytes);
    hasher.finish()
}

fn advanced(mut world: World, steps: u32) -> World {
    for _ in 0..steps {
        world.step();
    }
    world
}

#[test]
fn snapshots_keep_their_reference_bytes() {
    let cases = [
        ("busy", advanced(busy_scene(1), 50)),
        ("idle", idle_terrain(640, 360, 1)),
        ("pool", advanced(water_pool(320, 180, 3), 80)),
    ];
    let seen: Vec<(&str, usize, u64)> = cases
        .iter()
        .map(|(name, world)| {
            let bytes = world.snapshot();
            (*name, bytes.len(), fingerprint(&bytes))
        })
        .collect();
    assert_eq!(
        seen,
        vec![
            ("busy", 80422, 17605482870254993584),
            ("idle", 240684, 16587030284511175854),
            ("pool", 54829, 13848087171397908963),
        ]
    );
}

#[test]
fn encoded_materials_keep_their_reference_bytes() {
    let world = advanced(busy_scene(1), 50);
    let rects = [world.bounds(), IRect::from_pos_size(100, 100, 200, 150)];
    let seen: Vec<(usize, u64)> = rects
        .iter()
        .map(|rect| {
            let bytes = world.encode_materials(*rect);
            (bytes.len(), fingerprint(&bytes))
        })
        .collect();
    assert_eq!(
        seen,
        vec![(1067, 10318529575739770890), (244, 3073726599485310322),]
    );
}

const RUN_WIDTH: i32 = 4096;
const SNAPSHOT_VERSION: u8 = 1;
const RUN_LENGTHS: [u32; 8] = [1, 2, 127, 128, 129, 16383, 16384, 20000];

fn write_varint(out: &mut Vec<u8>, mut value: u32) {
    while value >= 0x80 {
        out.push((value & 0x7f) as u8 | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

fn naive_snapshot(seed: u64, runs: &[(u32, [u8; 4])]) -> (Vec<u8>, i32) {
    let total: u32 = runs.iter().map(|run| run.0).sum();
    let height = total.div_ceil(RUN_WIDTH as u32);
    let padding = height * RUN_WIDTH as u32 - total;
    let mut bytes = vec![SNAPSHOT_VERSION];
    bytes.extend_from_slice(&RUN_WIDTH.to_le_bytes());
    bytes.extend_from_slice(&(height as i32).to_le_bytes());
    bytes.extend_from_slice(&seed.to_le_bytes());
    bytes.extend_from_slice(&0u64.to_le_bytes());
    for (index, (length, cell)) in runs.iter().enumerate() {
        let extra = if index + 1 == runs.len() { padding } else { 0 };
        write_varint(&mut bytes, length + extra);
        bytes.extend_from_slice(cell);
    }
    write_varint(&mut bytes, 0);
    write_varint(&mut bytes, 0);
    (bytes, height as i32)
}

proptest! {
    #[test]
    fn snapshot_runs_match_a_naive_writer(
        lengths in proptest::collection::vec(0usize..8, 1..6),
        materials in proptest::collection::vec(0usize..8, 6),
        seed in any::<u64>(),
    ) {
        let runs: Vec<(u32, [u8; 4])> = lengths
            .iter()
            .enumerate()
            .map(|(index, pick)| {
                let cell = [PALETTE[materials[index]] as u8, 7, index as u8, 0];
                (RUN_LENGTHS[*pick], cell)
            })
            .collect();
        let (bytes, height) = naive_snapshot(seed, &runs);
        let world = World::from_snapshot(&bytes).unwrap();
        prop_assert_eq!(world.height(), height);
        prop_assert_eq!(world.snapshot(), bytes);
    }
}
