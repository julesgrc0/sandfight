use super::excavation::{Excavation, is_free_mouth, roofed};
use super::mines::{Column, exit_column, gallery, is_roofed, level, mouth_span, stairs};
use super::{Canvas, Site, SiteKind, Terrain, Work};
use crate::tuning::UNIT_HEIGHT;
use sf_core::Rng;
use sf_sim::Material;

const ATTEMPTS: u32 = 600;
const SMALLEST_MAP: i32 = 400;
const DRAWN_WIDTH: i32 = 800;
const DROP: (i32, i32) = (12, 20);
const ROOM_COLUMNS: (i32, i32) = (22, 34);
const ROOM_REDUCTION: i32 = 6;
const ROOM_ROWS: i32 = UNIT_HEIGHT + 5;
const LINING: i32 = 2;
const PILLAR_PERIOD: i32 = 8;
const PILLAR_WIDTH: i32 = 2;
const PILLAR_ROWS: i32 = 3;
const DOOR_COLUMNS: i32 = 2;
const DOOR_HEIGHT: i32 = 6;

struct Dwelling {
    descent: Vec<Column>,
    room: Vec<Column>,
    pillar: i32,
    x: i32,
    direction: i32,
}

impl Dwelling {
    fn excavation(&self) -> Excavation {
        let mut excavation = Excavation::default();
        let first = self.room[0];
        let (top, feet) = (first.feet - ROOM_ROWS + 1, first.feet);
        let columns = self.room.len() as i32;
        for offset in -LINING..columns + LINING {
            for y in top - LINING..=feet + LINING + 1 {
                excavation.set(first.x + self.direction * offset, y, Material::Rock);
            }
        }
        for (offset, column) in self.room.iter().enumerate() {
            excavation.column(column.x, top, feet);
            excavation.set(column.x, feet + 1, Material::Wood);
            let hanging = offset as i32 % PILLAR_PERIOD - PILLAR_PERIOD / 2;
            if (0..PILLAR_WIDTH).contains(&hanging) {
                for y in top..top + PILLAR_ROWS {
                    excavation.set(column.x, y, Material::Rock);
                }
            }
        }
        gallery(&mut excavation, &self.descent);
        excavation
    }

    fn profile(&self) -> Vec<Column> {
        self.descent.iter().chain(&self.room).copied().collect()
    }

    fn fits(&self, canvas: &Canvas, terrain: &Terrain, wet: &[bool]) -> bool {
        let top = self.room[0].feet - ROOM_ROWS + 1 - LINING;
        is_roofed(terrain, &self.descent)
            && self
                .room
                .iter()
                .all(|column| roofed(terrain, column.x, top))
            && self.excavation().fits(canvas, terrain, wet)
    }
}

struct Sketch {
    x: i32,
    direction: i32,
    drop: i32,
    columns: i32,
}

fn plan(canvas: &Canvas, terrain: &Terrain, wet: &[bool], sketch: &Sketch) -> Option<Dwelling> {
    let &Sketch { x, direction, .. } = sketch;
    let span = mouth_span(x, direction, x + direction * DROP.0);
    if !is_free_mouth(canvas, terrain, x, span) {
        return None;
    }
    let feet = terrain.surface_at(x) - 1;
    for drop in (sketch.drop..=DROP.1).chain((DROP.0..sketch.drop).rev()) {
        let mut columns = sketch.columns;
        loop {
            let mut descent = Vec::new();
            stairs(&mut descent, (x, feet), direction, drop);
            let mut room = descent.clone();
            level(&mut room, direction, columns);
            let room = room.split_off(descent.len());
            let pillar = exit_column(terrain, &descent, direction);
            let dwelling = Dwelling {
                descent,
                room,
                pillar,
                x,
                direction,
            };
            let span = mouth_span(x, direction, pillar + direction * DOOR_COLUMNS);
            if is_free_mouth(canvas, terrain, x, span) && dwelling.fits(canvas, terrain, wet) {
                return Some(dwelling);
            }
            if columns == ROOM_COLUMNS.0 {
                break;
            }
            columns = (columns - ROOM_REDUCTION).max(ROOM_COLUMNS.0);
        }
    }
    None
}

fn open(canvas: &mut Canvas, terrain: &mut Terrain, dwelling: &Dwelling) {
    dwelling.excavation().open(canvas, terrain);
    let mouth = (dwelling.x, terrain.surface_at(dwelling.x) - 1);
    let mut top = mouth.1;
    for offset in 0..DOOR_COLUMNS {
        let column = dwelling.pillar + dwelling.direction * offset;
        let ground = terrain.surface_at(column);
        top = top.min(ground - DOOR_HEIGHT);
        for y in ground - DOOR_HEIGHT..ground {
            canvas.set(column, y, Material::Rock);
        }
    }
    let profile = dwelling.profile();
    let galleries = vec![
        profile
            .iter()
            .map(|column| (column.x, column.feet))
            .collect::<Vec<_>>(),
    ];
    terrain.occupied.push(mouth_span(
        dwelling.x,
        dwelling.direction,
        dwelling.pillar + dwelling.direction * DOOR_COLUMNS,
    ));
    terrain.works.push(Work {
        site: Site::around(SiteKind::Dwelling, &profile, mouth, top),
        galleries,
    });
}

pub(super) fn dig(canvas: &mut Canvas, terrain: &mut Terrain, wet: &[bool], rng: &mut Rng) {
    if canvas.width() < SMALLEST_MAP || (canvas.width() >= DRAWN_WIDTH && !rng.chance(1, 2)) {
        return;
    }
    let (first, last) = terrain.inland;
    for _ in 0..ATTEMPTS {
        let sketch = Sketch {
            x: rng.range_i32(first, last),
            direction: if rng.chance(1, 2) { 1 } else { -1 },
            drop: rng.range_i32(DROP.0, DROP.1),
            columns: rng.range_i32(ROOM_COLUMNS.0, ROOM_COLUMNS.1),
        };
        if let Some(dwelling) = plan(canvas, terrain, wet, &sketch) {
            open(canvas, terrain, &dwelling);
            return;
        }
    }
}
