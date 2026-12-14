use crate::tuning::{DROP_MIN_SPACING, UNIT_HEIGHT, UNIT_WIDTH};
use sf_core::{IRect, IVec2, Rng};
use sf_sim::World;

const CANDIDATES_PER_UNIT: u32 = 64;
const FALLBACK_X: i32 = 2;
const MARGIN: i32 = 2;

pub fn drop_positions(world: &World, count: usize, rng: &mut Rng) -> Vec<IVec2> {
    let mut chosen: Vec<i32> = Vec::with_capacity(count);
    for _ in 0..count {
        chosen.push(pick_column(world, &chosen, rng));
    }
    chosen.into_iter().map(|x| IVec2 { x, y: 0 }).collect()
}

fn pick_column(world: &World, chosen: &[i32], rng: &mut Rng) -> i32 {
    let mut best: Option<(i32, i32)> = None;
    for _ in 0..CANDIDATES_PER_UNIT {
        let x = rng.range_i32(MARGIN, world.width() - UNIT_WIDTH - MARGIN);
        if world.rect_blocked(IRect::from_pos_size(x, 0, UNIT_WIDTH, UNIT_HEIGHT)) {
            continue;
        }
        let spacing = chosen
            .iter()
            .map(|&other| (other - x).abs())
            .min()
            .unwrap_or(i32::MAX);
        if spacing >= DROP_MIN_SPACING {
            return x;
        }
        if best.is_none_or(|(_, best_spacing)| spacing > best_spacing) {
            best = Some((x, spacing));
        }
    }
    best.map_or(FALLBACK_X, |(x, _)| x)
}
