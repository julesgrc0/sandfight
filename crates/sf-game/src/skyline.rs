use crate::settings::GameSettings;
use crate::zones::{ZoneData, zone_rect};
use sf_sim::{Material, World};

pub const SHAPE_TOP_PERCENT: i32 = 22;
pub const SHAPE_BOTTOM_PERCENT: i32 = 88;
const SHAPE_START_PERCENT: i32 = 55;
const MAX_PLAYERS: usize = 8;
const ROW_BYTES: usize = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skyline {
    rows: Vec<i32>,
}

pub(crate) fn shape_bounds(height: i32) -> (i32, i32) {
    (
        height * SHAPE_TOP_PERCENT / 100,
        height * SHAPE_BOTTOM_PERCENT / 100,
    )
}

pub(crate) fn start_row(height: i32) -> i32 {
    height * SHAPE_START_PERCENT / 100
}

impl Skyline {
    pub fn flat(settings: &GameSettings) -> Skyline {
        let (width, height) = settings.map_size.dimensions();
        Skyline {
            rows: vec![start_row(height); width as usize],
        }
    }

    pub fn of_zones(settings: &GameSettings, player_count: usize, zones: &[ZoneData]) -> Skyline {
        let (width, height) = settings.map_size.dimensions();
        let (top, bottom) = shape_bounds(height);
        let count = player_count.clamp(1, MAX_PLAYERS);
        let mut skyline = Skyline::flat(settings);
        let mut world = World::new(width, height, 0);
        for index in 0..count {
            let Some(data) = zones.iter().find(|zone| usize::from(zone.index) == index) else {
                continue;
            };
            let rect = zone_rect(width, height, count, index);
            if world.decode_materials(rect, &data.encoded).is_err() {
                continue;
            }
            for x in rect.min_x..=rect.max_x {
                let ground = (rect.min_y..=rect.max_y)
                    .find(|&y| !matches!(world.material(x, y), Material::Empty | Material::Water));
                if let Some(row) = ground {
                    skyline.rows[x as usize] = row.clamp(top, bottom);
                }
            }
        }
        skyline
    }

    pub fn encode(&self) -> Vec<u8> {
        self.rows
            .iter()
            .flat_map(|&row| (row as u16).to_le_bytes())
            .collect()
    }

    pub fn decode(settings: &GameSettings, bytes: &[u8]) -> Option<Skyline> {
        let (width, height) = settings.map_size.dimensions();
        let (top, bottom) = shape_bounds(height);
        if bytes.len() != width as usize * ROW_BYTES {
            return None;
        }
        let rows: Vec<i32> = bytes
            .as_chunks::<ROW_BYTES>()
            .0
            .iter()
            .map(|&pair| i32::from(u16::from_le_bytes(pair)))
            .collect();
        rows.iter()
            .all(|row| (top..=bottom).contains(row))
            .then_some(Skyline { rows })
    }

    pub fn rows(&self) -> &[i32] {
        &self.rows
    }
}
