use super::{kind, label};
use crate::engine::Target;
use sf_core::IRect;
use sf_game::{GameSettings, MapSize, Skyline, TerrainMode, ZoneData};
use sf_sim::{Material, World};

const TICKS: u32 = 60;
const WIDTH: i32 = 64;
const HEIGHT: i32 = 48;

pub fn target() -> Target {
    Target {
        name: "carte",
        corpus,
        run,
    }
}

fn sample() -> World {
    let mut world = World::new(WIDTH, HEIGHT, 3);
    for y in 30..HEIGHT {
        for x in 0..WIDTH {
            world.place(
                x,
                y,
                if y > 40 {
                    Material::Rock
                } else {
                    Material::Dirt
                },
            );
        }
    }
    for y in 10..20 {
        for x in 10..30 {
            world.place(
                x,
                y,
                if x < 20 {
                    Material::Sand
                } else {
                    Material::Water
                },
            );
        }
    }
    world
}

fn whole() -> IRect {
    IRect::new(0, 0, WIDTH - 1, HEIGHT - 1)
}

fn with_rect(rect: IRect, data: &[u8]) -> Vec<u8> {
    let mut bytes = vec![1];
    for field in [rect.min_x, rect.min_y, rect.max_x, rect.max_y] {
        bytes.extend_from_slice(&field.to_le_bytes());
    }
    bytes.extend_from_slice(data);
    bytes
}

fn corpus() -> Vec<Vec<u8>> {
    let world = sample();
    let part = IRect::new(8, 8, 40, 30);
    let mut skyline = vec![2];
    skyline.extend(Skyline::flat(&settings()).encode());
    let mut snapshot = vec![0];
    snapshot.extend(world.snapshot());
    vec![
        skyline,
        snapshot,
        with_rect(whole(), &world.encode_materials(whole())),
        with_rect(part, &world.encode_materials(part)),
    ]
}

fn settings() -> GameSettings {
    GameSettings {
        map_size: MapSize::Small,
        terrain: TerrainMode::Shaped,
        ..GameSettings::default()
    }
}

fn skyline(bytes: &[u8]) -> u64 {
    let settings = settings();
    let zone = ZoneData {
        index: 0,
        encoded: bytes.to_vec(),
    };
    let read = Skyline::of_zones(&settings, 2, &[zone]);
    assert_eq!(Skyline::decode(&settings, &read.encode()), Some(read));
    match Skyline::decode(&settings, bytes) {
        Some(line) => {
            assert_eq!(line.encode(), bytes);
            label("ligne:ok")
        }
        None => label("ligne:refusee"),
    }
}

fn settle(world: &mut World) {
    for _ in 0..TICKS {
        world.step();
    }
}

fn run(input: &[u8]) -> u64 {
    let Some((&mode, rest)) = input.split_first() else {
        return label("vide");
    };
    if mode & 2 != 0 {
        return skyline(rest);
    }
    if mode & 1 == 0 {
        return match World::from_snapshot(rest) {
            Ok(mut world) => {
                settle(&mut world);
                label("snapshot:ok")
            }
            Err(error) => label(&format!("snapshot:{}", kind(&error))),
        };
    }
    if rest.len() < 16 {
        return label("rect:court");
    }
    let field =
        |at: usize| i32::from_le_bytes([rest[at], rest[at + 1], rest[at + 2], rest[at + 3]]);
    let rect = IRect::new(field(0), field(4), field(8), field(12));
    let mut world = sample();
    match world.decode_materials(rect, &rest[16..]) {
        Ok(()) => {
            settle(&mut world);
            label("materiaux:ok")
        }
        Err(error) => label(&format!("materiaux:{}", kind(&error))),
    }
}
