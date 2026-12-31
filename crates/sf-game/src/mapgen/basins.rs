use super::{Biome, Lake, Terrain, sea_level};
use crate::map_options::Lakes;
use sf_core::sort_by_rank;

const SHORE_REACH: i32 = 4;
const BASIN_DEPTH: i32 = 8;
const BASIN_WIDTH: i32 = 16;
const WATER_PERCENT: i32 = 45;
const WATER_ROWS: (i32, i32) = (4, 20);
const KEPT_BASINS: usize = 2;

struct Basin {
    lake: Lake,
    depth: i32,
}

pub(super) fn flood(terrain: &mut Terrain, lakes: Lakes, height: i32) {
    let sea = sea_level(height);
    let (first, last) = terrain.inland;
    let below: Vec<(i32, i32)> = runs(first, last, |x| terrain.surface_at(x) > sea);
    let mut basins = closed_basins(terrain, sea);
    sort_by_rank(&mut basins, |basin| {
        [-i64::from(basin.depth), i64::from(basin.lake.left), 0, 0]
    });
    let kept = match lakes {
        _ if terrain.biome == Biome::Desert => 0,
        Lakes::None => 0,
        Lakes::Normal => KEPT_BASINS,
        Lakes::Many => basins.len(),
    };
    let flooded = below.into_iter().map(|(left, right)| Lake {
        left,
        right,
        level: sea - 1,
    });
    for lake in flooded.chain(basins.into_iter().take(kept).map(|basin| basin.lake)) {
        terrain
            .occupied
            .push((lake.left - SHORE_REACH, lake.right + SHORE_REACH));
        terrain.lakes.push(lake);
    }
}

fn runs(first: i32, last: i32, wanted: impl Fn(i32) -> bool) -> Vec<(i32, i32)> {
    let mut found = Vec::new();
    let mut start = None;
    for x in first..=last {
        if wanted(x) {
            start.get_or_insert(x);
        } else if let Some(left) = start.take() {
            found.push((left, x - 1));
        }
    }
    if let Some(left) = start {
        found.push((left, last));
    }
    found
}

fn closed_basins(terrain: &Terrain, sea: i32) -> Vec<Basin> {
    valleys(&terrain.surface)
        .into_iter()
        .filter_map(|valley| basin(terrain, sea, valley))
        .collect()
}

fn valleys(surface: &[i32]) -> Vec<(usize, usize, usize)> {
    let mut found = Vec::new();
    let (mut crest, mut floor, mut far) = (0, 0, None);
    for x in 1..surface.len() {
        let row = surface[x];
        match far {
            None if row <= surface[crest] && surface[floor] - surface[crest] < BASIN_DEPTH => {
                (crest, floor) = (x, x);
            }
            None if row > surface[floor] => floor = x,
            None if surface[floor] - row >= BASIN_DEPTH => far = Some(x),
            None => {}
            Some(other) if row < surface[other] => far = Some(x),
            Some(other) if row - surface[other] >= BASIN_DEPTH => {
                found.push((crest, floor, other));
                (crest, floor, far) = (other, x, None);
            }
            Some(_) => {}
        }
    }
    found.extend(far.map(|other| (crest, floor, other)));
    found
}

fn basin(
    terrain: &Terrain,
    sea: i32,
    (crest, floor, other): (usize, usize, usize),
) -> Option<Basin> {
    let bottom = terrain.surface[floor];
    let rim = terrain.surface[crest].max(terrain.surface[other]);
    let depth = bottom - rim;
    let floor = floor as i32;
    let (left, right) = reach(terrain, floor, rim);
    if bottom > sea || depth < BASIN_DEPTH || right - left + 1 < BASIN_WIDTH {
        return None;
    }
    let rows = (depth * WATER_PERCENT / 100).clamp(WATER_ROWS.0, WATER_ROWS.1);
    let level = bottom - rows - 1;
    let (left, right) = reach(terrain, floor, level + 1);
    let (first, last) = terrain.inland;
    (left >= first && right <= last).then_some(Basin {
        lake: Lake { left, right, level },
        depth,
    })
}

fn reach(terrain: &Terrain, from: i32, row: i32) -> (i32, i32) {
    let last = terrain.surface.len() as i32 - 1;
    let (mut left, mut right) = (from, from);
    while left > 0 && terrain.surface_at(left - 1) > row {
        left -= 1;
    }
    while right < last && terrain.surface_at(right + 1) > row {
        right += 1;
    }
    (left, right)
}
