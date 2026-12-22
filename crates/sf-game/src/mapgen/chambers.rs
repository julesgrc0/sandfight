use super::caves::{
    CAVE_BOX_HEIGHT, CAVE_BOX_WIDTH, CAVERN_FLOOR_MARGIN, COVER_ROWS, open_entrance,
};
use super::noise::{ONE, noise1};
use super::{BEDROCK_ROWS, Canvas, Chamber, Terrain};
use sf_core::hash32;
use sf_sim::Material;

const SMALLEST_MAP: i32 = 320;
const NARROW_MAP: i32 = 600;
const WIDE_MAP: i32 = 1000;
const WANTED_COLUMNS: (i32, i32) = (60, 110);
const WANTED_ROWS: (i32, i32) = (26, 44);
const MIN_COLUMNS: i32 = 44;
const DEPTH_STEP: i32 = 8;
const DEPTH_TRIES: i32 = 8;
const COLUMN_TRIES: u32 = 6;
const DESCENT_TRIES: u32 = 6;
const DESCENT_REACH: (i32, u32) = (16, 160);
const DESCENT_BUDGET: u32 = 96;
const FLOOR_PERIOD: i32 = 10;
const FLOOR_AMPLITUDE: i32 = 2;
const FLOOR_ROWS: i32 = 2;
const SITE_MARGIN: i32 = 2;
const CEILING_PERIOD: i32 = 14;
const CEILING_AMPLITUDE: i64 = 5;
const SCALE: i64 = 1000;
const COLUMNS_SALT: u32 = 0xC1;
const ROWS_SALT: u32 = 0xC2;
const SITE_SALT: u32 = 0xC3;
const CEILING_SALT: u32 = 0xC4;
const FLOOR_SALT: u32 = 0xC5;
const DESCENT_SALT: u32 = 0xC6;

struct Shape {
    left: i32,
    floor: Vec<i32>,
    ceiling: Vec<i32>,
}

impl Shape {
    fn right(&self) -> i32 {
        self.left + self.floor.len() as i32 - 1
    }

    fn anchor(&self, outward: i32, base: i32) -> (i32, i32) {
        let x = if outward < 0 {
            self.left + CAVE_BOX_WIDTH
        } else {
            self.right() - CAVE_BOX_WIDTH
        };
        (x, base + self.floor[(x - self.left) as usize])
    }
}

fn wanted_count(width: i32) -> i32 {
    if width < SMALLEST_MAP {
        0
    } else if width < NARROW_MAP {
        1
    } else if width < WIDE_MAP {
        2
    } else {
        3
    }
}

fn drawn(range: (i32, i32), map_width: i32, roll: u32) -> i32 {
    let most = if map_width < NARROW_MAP {
        (range.0 + range.1) / 2
    } else {
        range.1
    };
    range.0 + (roll % (most - range.0 + 1) as u32) as i32
}

fn floor_profile(columns: i32, seed: u32) -> Vec<i32> {
    let mut floor: Vec<i32> = Vec::with_capacity(columns as usize);
    for offset in 0..columns {
        let wanted = (noise1(seed, offset * ONE / FLOOR_PERIOD) * 2 * FLOOR_AMPLITUDE / ONE)
            .clamp(-FLOOR_AMPLITUDE, FLOOR_AMPLITUDE);
        let row = floor.last().map_or(wanted, |&previous| {
            previous + (wanted - previous).clamp(-1, 1)
        });
        floor.push(row);
    }
    floor
}

fn ceiling_profile(columns: i32, rows: i32, seed: u32) -> Vec<i32> {
    let span = i64::from(columns - 1);
    (0..columns)
        .map(|offset| {
            let from_middle = 2 * i64::from(offset) - span;
            let arch =
                ((span * span - from_middle * from_middle) * SCALE * SCALE).isqrt() / span.max(1);
            let swing =
                i64::from(noise1(seed, offset * ONE / CEILING_PERIOD)) * CEILING_AMPLITUDE * SCALE
                    / i64::from(ONE);
            let raised = i64::from(rows - CAVE_BOX_HEIGHT) * SCALE + swing;
            CAVE_BOX_HEIGHT + (raised * arch / (SCALE * SCALE)).max(0) as i32
        })
        .collect()
}

fn shape_for(canvas: &Canvas, sector: (i32, i32), seed: u32, pick: u32) -> Option<Shape> {
    let width = canvas.width();
    let span = sector.1 - sector.0 + 1;
    let columns = drawn(WANTED_COLUMNS, width, hash32(seed, pick, COLUMNS_SALT)).min(span);
    if columns < MIN_COLUMNS {
        return None;
    }
    let rows = drawn(WANTED_ROWS, width, hash32(seed, pick, ROWS_SALT));
    let slack = (span - columns + 1) as u32;
    let left = sector.0 + (hash32(seed, pick, SITE_SALT) % slack) as i32;
    Some(Shape {
        left,
        floor: floor_profile(columns, hash32(seed, pick, FLOOR_SALT)),
        ceiling: ceiling_profile(columns, rows, hash32(seed, pick, CEILING_SALT)),
    })
}

fn shallowest_base(terrain: &Terrain, shape: &Shape) -> i32 {
    let (_, lowest) = terrain.span_surface(shape.left, shape.right());
    let tallest = shape.ceiling.iter().copied().max().unwrap_or(0);
    lowest + COVER_ROWS + tallest - 1 + FLOOR_AMPLITUDE
}

fn deepest_base(canvas: &Canvas) -> i32 {
    canvas.height() - BEDROCK_ROWS - CAVERN_FLOOR_MARGIN - 1 - FLOOR_AMPLITUDE
}

fn site_is_free(canvas: &Canvas, wet: &[bool], shape: &Shape, base: i32) -> bool {
    let width = canvas.width();
    (shape.left..=shape.right()).enumerate().all(|(offset, x)| {
        let floor = base + shape.floor[offset];
        (floor - shape.ceiling[offset] + 1..=floor + FLOOR_ROWS).all(|y| {
            canvas.index(x, y).is_some_and(|index| {
                !wet[(y * width + x) as usize] && !canvas.kept[index] && !canvas.reserved[index]
            })
        })
    })
}

fn site_is_solid(canvas: &Canvas, shape: &Shape, base: i32) -> bool {
    (shape.left - SITE_MARGIN..=shape.right() + SITE_MARGIN).all(|x| {
        let offset = (x - shape.left).clamp(0, shape.floor.len() as i32 - 1) as usize;
        let floor = base + shape.floor[offset];
        (floor - shape.ceiling[offset] + 1 - SITE_MARGIN..=floor + FLOOR_ROWS)
            .all(|y| canvas.get(x, y) != Material::Empty)
    })
}

fn hollow(
    canvas: &mut Canvas,
    terrain: &Terrain,
    shape: &Shape,
    base: i32,
) -> (Chamber, Vec<(i32, i32, Material)>) {
    let (_, lowest) = terrain.span_surface(shape.left, shape.right());
    let mut chamber = Chamber {
        left: shape.left,
        right: shape.right(),
        top: i32::MAX,
        bottom: i32::MIN,
    };
    let mut changed = Vec::new();
    for x in shape.left - SITE_MARGIN..=shape.right() + SITE_MARGIN {
        let offset = (x - shape.left).clamp(0, shape.floor.len() as i32 - 1) as usize;
        let floor = base + shape.floor[offset];
        let top = (floor - shape.ceiling[offset] + 1).max(lowest + COVER_ROWS);
        let inside = (shape.left..=shape.right()).contains(&x);
        if inside {
            chamber.top = chamber.top.min(top);
            chamber.bottom = chamber.bottom.max(floor);
        }
        for y in top - SITE_MARGIN..=floor + FLOOR_ROWS {
            let material = canvas.get(x, y);
            let filling = if inside && (top..=floor).contains(&y) {
                matches!(material, Material::Dirt | Material::Rock).then_some(Material::Empty)
            } else {
                (material == Material::Empty && y > terrain.surface_at(x)).then_some(Material::Rock)
            };
            if let Some(filling) = filling {
                canvas.set(x, y, filling);
                changed.push((x, y, material));
            }
        }
    }
    (chamber, changed)
}

fn keep_floor(canvas: &mut Canvas, shape: &Shape, base: i32) {
    for (offset, x) in (shape.left..=shape.right()).enumerate() {
        let floor = base + shape.floor[offset];
        for y in floor + 1..=floor + FLOOR_ROWS {
            if canvas.get(x, y) != Material::Empty
                && let Some(index) = canvas.index(x, y)
            {
                canvas.kept[index] = true;
            }
        }
    }
}

fn descend(
    canvas: &mut Canvas,
    terrain: &mut Terrain,
    wet: &[bool],
    shape: &Shape,
    base: i32,
    seed: u32,
    budget: &mut u32,
) -> Option<(usize, (i32, i32))> {
    let first_side = if hash32(seed, base as u32, shape.left as u32).is_multiple_of(2) {
        -1
    } else {
        1
    };
    let (first, last) = terrain.inland;
    for outward in [first_side, -first_side] {
        let anchor = shape.anchor(outward, base);
        for attempt in 0..DESCENT_TRIES {
            let roll = hash32(seed, anchor.0 as u32 ^ (anchor.1 as u32) << 16, attempt);
            let x = anchor.0 + outward * (DESCENT_REACH.0 + (roll % DESCENT_REACH.1) as i32);
            if x < first || x > last || *budget == 0 {
                continue;
            }
            *budget -= 1;
            let opened = open_entrance(
                canvas,
                terrain,
                wet,
                &[anchor],
                x,
                hash32(seed, x as u32, DESCENT_SALT),
            );
            if opened.is_some() {
                return opened;
            }
        }
    }
    None
}

fn dig_in_sector(
    canvas: &mut Canvas,
    terrain: &mut Terrain,
    wet: &[bool],
    sector: (i32, i32),
    seed: u32,
) -> Option<(usize, (i32, i32))> {
    let shapes: Vec<Shape> = (0..COLUMN_TRIES)
        .filter_map(|pick| shape_for(canvas, sector, seed, pick))
        .collect();
    let mut budget = DESCENT_BUDGET;
    for (solid_only, step) in [true, false]
        .into_iter()
        .flat_map(|solid_only| (0..DEPTH_TRIES).map(move |step| (solid_only, step)))
    {
        for shape in &shapes {
            let base = shallowest_base(terrain, shape) + step * DEPTH_STEP;
            if base > deepest_base(canvas)
                || !site_is_free(canvas, wet, shape, base)
                || (solid_only && !site_is_solid(canvas, shape, base))
            {
                continue;
            }
            let (chamber, changed) = hollow(canvas, terrain, shape, base);
            if let Some(opened) = descend(canvas, terrain, wet, shape, base, seed, &mut budget) {
                keep_floor(canvas, shape, base);
                terrain.chambers.push(chamber);
                return Some(opened);
            }
            for (x, y, material) in changed {
                canvas.set(x, y, material);
            }
        }
    }
    None
}

pub(super) fn dig(
    canvas: &mut Canvas,
    terrain: &mut Terrain,
    wet: &[bool],
    seed: u32,
) -> Vec<(usize, (i32, i32))> {
    let (first, last) = terrain.inland;
    let span = last - first + 1;
    let count = wanted_count(canvas.width());
    let mut opened = Vec::new();
    for sector in 0..count {
        let bounds = (
            first + span * sector / count,
            first + span * (sector + 1) / count - 1,
        );
        let sector_seed = hash32(seed, sector as u32, SITE_SALT);
        opened.extend(dig_in_sector(canvas, terrain, wet, bounds, sector_seed));
    }
    opened
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mapgen::caves::{speleothems, walkable_cells};
    use crate::mapgen::{SEED_SPELEOTHEMS, Underground, dig_underground, draft, stage_seed};
    use crate::settings::{GameSettings, MapSize, TerrainMode};

    const SEEDS: u64 = 20;
    const MIN_MAPS_PERCENT: u64 = 90;
    const MIN_ROWS: i32 = 22;
    const STALAGMITE_REACH: i32 = 4;
    const STALACTITE_REACH: i32 = 8;

    #[derive(Default)]
    struct Tally {
        maps: u64,
        rooms: usize,
        hanging: usize,
        standing: usize,
    }

    fn open_rows(canvas: &Canvas, chamber: &Chamber, x: i32) -> i32 {
        (chamber.top..=chamber.bottom)
            .fold((0, 0), |(run, best), y| {
                let run = if canvas.get(x, y) == Material::Empty {
                    run + 1
                } else {
                    0
                };
                (run, best.max(run))
            })
            .1
    }

    fn is_wide_and_tall(canvas: &Canvas, chamber: &Chamber) -> bool {
        let rows: Vec<i32> = (chamber.left..=chamber.right)
            .map(|x| open_rows(canvas, chamber, x))
            .collect();
        let columns = rows
            .split(|&open| open < CAVE_BOX_HEIGHT)
            .map(<[i32]>::len)
            .max()
            .unwrap_or(0) as i32;
        columns >= MIN_COLUMNS && rows.iter().any(|&open| open >= MIN_ROWS)
    }

    fn is_reached(canvas: &Canvas, walkable: &[bool], chamber: &Chamber) -> bool {
        (chamber.left..=chamber.right).any(|x| {
            (chamber.top..=chamber.bottom).any(|y| walkable[(y * canvas.width() + x) as usize])
        })
    }

    fn growth(settings: &GameSettings, seed: u64, tally: &mut Tally) {
        let Underground {
            mut canvas,
            mut terrain,
            folded,
            ..
        } = dig_underground(settings, seed);
        let bare = canvas.cells.clone();
        speleothems(
            &mut canvas,
            &mut terrain,
            stage_seed(folded, SEED_SPELEOTHEMS),
        );
        let width = canvas.width();
        let was_solid = |x: i32, y: i32| bare[(y * width + x) as usize] != Material::Empty;
        for chamber in &terrain.chambers {
            let grown: Vec<(i32, i32)> = (chamber.left..=chamber.right)
                .flat_map(|x| (chamber.top..=chamber.bottom).map(move |y| (x, y)))
                .filter(|&(x, y)| !was_solid(x, y) && canvas.get(x, y) != Material::Empty)
                .collect();
            tally.rooms += 1;
            tally.hanging += usize::from(
                grown
                    .iter()
                    .any(|&(x, y)| (1..=STALACTITE_REACH).any(|up| was_solid(x, y - up))),
            );
            tally.standing += usize::from(
                grown
                    .iter()
                    .any(|&(x, y)| (1..=STALAGMITE_REACH).any(|down| was_solid(x, y + down))),
            );
        }
    }

    fn survey(size: MapSize) -> Tally {
        let settings = GameSettings {
            map_size: size,
            terrain: TerrainMode::Generated,
            ..GameSettings::default()
        };
        let mut tally = Tally::default();
        for seed in 1..=SEEDS {
            let (canvas, terrain) = draft(&settings, 4, seed);
            let walkable = walkable_cells(&canvas, &terrain);
            tally.maps += u64::from(terrain.chambers.iter().any(|chamber| {
                is_wide_and_tall(&canvas, chamber) && is_reached(&canvas, &walkable, chamber)
            }));
            growth(&settings, seed, &mut tally);
        }
        tally
    }

    #[test]
    fn nearly_every_map_holds_a_wide_reachable_chamber() {
        std::thread::scope(|scope| {
            for size in MapSize::ALL {
                scope.spawn(move || {
                    let tally = survey(size);
                    println!(
                        "{size:?}: {} maps, {} rooms, {} hanging, {} standing",
                        tally.maps, tally.rooms, tally.hanging, tally.standing
                    );
                    assert!(
                        tally.maps * 100 >= SEEDS * MIN_MAPS_PERCENT,
                        "{size:?}: {} maps of {SEEDS}",
                        tally.maps
                    );
                    assert!(tally.hanging * 2 > tally.rooms, "{size:?}: hanging");
                    assert!(tally.standing * 2 > tally.rooms, "{size:?}: standing");
                });
            }
        });
    }
}
