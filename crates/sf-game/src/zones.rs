use crate::mapgen::{sea_level, smooth_profile, soil_base};
use crate::settings::{GameSettings, TerrainMode};
use crate::skyline::{shape_bounds, start_row};
use crate::tuning::SKY_FRACTION;
use serde::{Deserialize, Serialize};
use sf_core::{IRect, IVec2};
use sf_profile::Name;
use sf_sim::{Material, World};

const MIN_PLAYERS: usize = 1;
const MAX_PLAYERS: usize = 8;
const MIN_BRUSH_RADIUS: i32 = 1;
const MAX_BRUSH_RADIUS: i32 = 12;
const MIN_HEIGHT_PERCENT: i32 = 30;
const MAX_HEIGHT_PERCENT: i32 = 60;
const ROCK_PERCENT: i32 = 40;

pub fn zone_rect(map_width: i32, map_height: i32, player_count: usize, index: usize) -> IRect {
    let count = player_count.clamp(MIN_PLAYERS, MAX_PLAYERS) as i32;
    let index = index.min(count as usize - 1) as i32;
    IRect::new(
        index * map_width / count,
        map_height / SKY_FRACTION,
        (index + 1) * map_width / count - 1,
        map_height - 1,
    )
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ZoneData {
    pub index: u8,
    pub encoded: Vec<u8>,
}

pub fn bot_zone(rect: IRect, map_height: i32, seed: u64) -> Vec<(IVec2, Material)> {
    let lowest = map_height * MIN_HEIGHT_PERCENT / 100;
    let highest = map_height * MAX_HEIGHT_PERCENT / 100;
    let profile = smooth_profile(seed, rect.max_x - rect.min_x + 1, lowest, highest);
    let mut cells = Vec::new();
    for x in rect.min_x..=rect.max_x {
        let height = profile[(x - rect.min_x) as usize];
        let top = map_height - height;
        let rock_top = map_height - height * ROCK_PERCENT / 100;
        for y in top.max(rect.min_y)..=(map_height - 1).min(rect.max_y) {
            let material = if y >= rock_top {
                Material::Rock
            } else {
                Material::Dirt
            };
            cells.push((IVec2 { x, y }, material));
        }
    }
    cells
}

pub fn bot_zone_data(settings: &GameSettings, count: usize, index: usize, seed: u64) -> ZoneData {
    let settings = settings.sanitized();
    let (width, height) = settings.map_size.dimensions();
    let rect = zone_rect(width, height, count, index);
    let mut world = World::new(width, height, seed);
    for (position, material) in bot_zone(rect, height, seed) {
        world.place(position.x, position.y, material);
    }
    ZoneData {
        index: index as u8,
        encoded: world.encode_materials(rect),
    }
}

pub struct BuildCanvas {
    index: u8,
    zone: IRect,
    world: World,
    materials: Vec<Material>,
    budget: Option<u32>,
    skyline: bool,
}

impl BuildCanvas {
    pub fn new(
        settings: &GameSettings,
        player_count: usize,
        index: usize,
        seed: u64,
    ) -> BuildCanvas {
        let settings = settings.sanitized();
        let (width, height) = settings.map_size.dimensions();
        let count = player_count.clamp(MIN_PLAYERS, MAX_PLAYERS);
        let index = index.min(count - 1);
        let skyline = settings.terrain == TerrainMode::Shaped;
        let mut canvas = BuildCanvas {
            index: index as u8,
            zone: zone_rect(width, height, count, index),
            world: World::new(width, height, seed),
            materials: settings.materials,
            budget: settings.build_budget.filter(|_| !skyline),
            skyline,
        };
        if skyline {
            canvas.level();
        }
        canvas
    }

    pub fn is_skyline(&self) -> bool {
        self.skyline
    }

    pub fn trace(&mut self, from: IVec2, to: IVec2) -> bool {
        let first = from.x.min(to.x).max(self.zone.min_x);
        let last = from.x.max(to.x).min(self.zone.max_x);
        if !self.skyline || first > last {
            return false;
        }
        for x in first..=last {
            let row = if from.x == to.x {
                to.y
            } else {
                from.y + (to.y - from.y) * (x - from.x) / (to.x - from.x)
            };
            self.draw_column(x, row);
        }
        true
    }

    pub fn level(&mut self) {
        let row = start_row(self.world.height());
        for x in self.zone.min_x..=self.zone.max_x {
            self.draw_column(x, row);
        }
    }

    pub fn reshape(&mut self, seed: u64) {
        let (top, bottom) = shape_bounds(self.world.height());
        let width = self.zone.max_x - self.zone.min_x + 1;
        let rows = smooth_profile(seed, width, top, bottom);
        for (x, row) in (self.zone.min_x..).zip(rows) {
            self.draw_column(x, row);
        }
    }

    fn draw_column(&mut self, x: i32, row: i32) {
        let height = self.world.height();
        let (top, bottom) = shape_bounds(height);
        let ground = row.clamp(top, bottom);
        let (sea, rock) = (sea_level(height), ground + soil_base(height));
        for y in self.zone.min_y..=self.zone.max_y {
            let material = if y >= rock {
                Material::Rock
            } else if y >= ground {
                Material::Dirt
            } else if y >= sea {
                Material::Water
            } else {
                Material::Empty
            };
            self.world.place(x, y, material);
        }
    }

    pub fn zone(&self) -> IRect {
        self.zone
    }

    pub fn world(&self) -> &World {
        &self.world
    }

    pub fn take_render_dirty(&mut self) -> Vec<IRect> {
        self.world.take_render_dirty()
    }

    pub fn stroke(&mut self, from: IVec2, to: IVec2, radius: i32, mat: Material) -> u32 {
        if self.skyline {
            return 0;
        }
        if mat != Material::Empty && !self.materials.contains(&mat) {
            return 0;
        }
        if mat != Material::Empty && self.remaining_budget() == Some(0) {
            return 0;
        }
        let radius = radius.clamp(MIN_BRUSH_RADIUS, MAX_BRUSH_RADIUS);
        self.world
            .paint_line(from.x, from.y, to.x, to.y, radius, mat, self.zone)
    }

    pub fn filled_cells(&self) -> u32 {
        self.world
            .count_in_rect(self.zone, |mat| mat != Material::Empty)
    }

    pub fn remaining_budget(&self) -> Option<u32> {
        self.budget
            .map(|budget| budget.saturating_sub(self.filled_cells()))
    }

    pub fn clear(&mut self) {
        if self.skyline {
            return self.level();
        }
        for y in self.zone.min_y..=self.zone.max_y {
            for x in self.zone.min_x..=self.zone.max_x {
                self.world.place(x, y, Material::Empty);
            }
        }
    }

    pub fn redraw(&mut self, drawing: &ZoneData) -> bool {
        drawing.index == self.index
            && self
                .world
                .decode_materials(self.zone, &drawing.encoded)
                .is_ok()
    }

    pub fn submit(&self) -> ZoneData {
        ZoneData {
            index: self.index,
            encoded: self.world.encode_materials(self.zone),
        }
    }
}

pub fn assemble_world(
    settings: &GameSettings,
    player_count: usize,
    zones: &[ZoneData],
    seed: u64,
) -> World {
    let _map = sf_profile::span(Name::Map);
    let settings = settings.sanitized();
    let (width, height) = settings.map_size.dimensions();
    let count = player_count.clamp(MIN_PLAYERS, MAX_PLAYERS);
    let mut world = World::new(width, height, seed);
    for index in 0..count {
        let Some(data) = zones.iter().find(|zone| usize::from(zone.index) == index) else {
            continue;
        };
        let rect = zone_rect(width, height, count, index);
        if world.decode_materials(rect, &data.encoded).is_err() {
            continue;
        }
        for y in rect.min_y..=rect.max_y {
            for x in rect.min_x..=rect.max_x {
                if !settings.materials.contains(&world.material(x, y)) {
                    world.place(x, y, Material::Empty);
                }
            }
        }
    }
    world.wake_all();
    world
}
