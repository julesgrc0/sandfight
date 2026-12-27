use super::island::{COAST_MAX_STEP, sea_level};
use super::noise::ONE;
use super::{Canvas, Terrain};
use crate::tuning::{UNIT_HEIGHT, UNIT_WIDTH};
use sf_core::hash32;
use sf_sim::{Material, MaterialKind};

const STRAIT_PERCENT: i32 = 14;
const STRAIT_COAST_PERCENT: i32 = 8;
const STRAIT_SHIFT_PERCENT: i32 = 4;
const STRAIT_SALT: u32 = 0x57;
const BRIDGE_RISE: i32 = 14;
const BRIDGE_END_RISE: i32 = 8;
const BRIDGE_ANCHOR: i32 = 6;
const DECK_ROWS: i32 = 2;
const PIER_WIDTH: i32 = 4;
const PIER_SPACING: i32 = 28;
const TOWER_REACH: i32 = 2;
const TOWER_HEIGHT: i32 = 24;
const PASSAGE_HEIGHT: i32 = 12;
const CABLE_SAG_HEIGHT: i32 = 15;
const CABLE_CLEARANCE: i32 = UNIT_HEIGHT + 2;
const CABLE_REACH: i32 = UNIT_WIDTH - 1;
const SUSPENDER_SPACING: i32 = 6;

fn coast_columns(width: i32) -> i32 {
    width * STRAIT_COAST_PERCENT / 100
}

pub(crate) fn span(width: i32, seed: u32) -> (i32, i32) {
    let water = width * STRAIT_PERCENT / 100;
    let shift = width * STRAIT_SHIFT_PERCENT / 100;
    let drawn = (hash32(seed, 0, STRAIT_SALT) % (2 * shift + 1) as u32) as i32 - shift;
    let left = width / 2 + drawn - water / 2 - coast_columns(width);
    (left, left + water + 2 * coast_columns(width) - 1)
}

pub(crate) fn weight(x: i32, width: i32, (left, right): (i32, i32)) -> i32 {
    let coast = coast_columns(width);
    let ashore = (left + coast - x).max(x - (right - coast)).max(0);
    if ashore >= coast {
        ONE
    } else {
        (i64::from(ashore) * i64::from(ONE) / i64::from(coast)) as i32
    }
}

pub(crate) fn reserve(terrain: &mut Terrain, great_bridge: bool) {
    let Some((left, right)) = terrain.strait else {
        return;
    };
    let anchor = if great_bridge { BRIDGE_ANCHOR } else { 0 };
    terrain.occupied.push((left - anchor, right + anchor));
}

#[derive(Copy, Clone)]
struct Deck {
    left: i32,
    right: i32,
    level: i32,
}

impl Deck {
    fn over((left, right): (i32, i32), height: i32) -> Deck {
        Deck {
            left,
            right,
            level: sea_level(height),
        }
    }

    fn middle(self) -> i32 {
        (self.left + self.right) / 2
    }

    fn half(self) -> i32 {
        self.middle() - self.left
    }

    fn ends(self) -> (i32, i32) {
        (self.left - BRIDGE_ANCHOR, self.right + BRIDGE_ANCHOR)
    }

    fn row(self, x: i32) -> i32 {
        let half = self.half();
        let out = (x - self.middle()).abs().min(half);
        let drop = BRIDGE_RISE - BRIDGE_END_RISE;
        self.level - BRIDGE_RISE + (drop * out * out + half * half / 2) / (half * half)
    }

    fn towers(self) -> [i32; 2] {
        let quarter = (self.right - self.left) / 4;
        [self.left + quarter, self.right - quarter]
    }

    fn highest_row(self, from: i32, to: i32) -> i32 {
        (from..=to).map(|x| self.row(x)).min().unwrap_or(self.level)
    }
}

pub(crate) fn grade(terrain: &mut Terrain, height: i32) {
    let Some(strait) = terrain.strait else {
        return;
    };
    let deck = Deck::over(strait, height);
    let (first, last) = deck.ends();
    for x in first..=last {
        let row = deck.row(x);
        let cell = &mut terrain.surface[x as usize];
        *cell = if x <= deck.left || x >= deck.right {
            row
        } else {
            (*cell).max(row + DECK_ROWS)
        };
    }
    let width = terrain.surface.len() as i32;
    ramp(&mut terrain.surface, (first - 1, -1), -1);
    ramp(&mut terrain.surface, (last + 1, width), 1);
}

fn ramp(surface: &mut [i32], (from, stop): (i32, i32), step: i32) {
    let mut x = from;
    while x != stop {
        let anchor = surface[(x - step) as usize];
        let cell = &mut surface[x as usize];
        let eased = (*cell).clamp(anchor - COAST_MAX_STEP, anchor + COAST_MAX_STEP);
        if eased == *cell {
            break;
        }
        *cell = eased;
        x += step;
    }
}

pub(crate) fn build_bridge(canvas: &mut Canvas, terrain: &Terrain) {
    let Some(strait) = terrain.strait else {
        return;
    };
    let deck = Deck::over(strait, canvas.height());
    lay_piers(canvas, terrain, deck);
    hang_cables(canvas, terrain, deck);
    for tower in deck.towers() {
        raise_tower(canvas, deck, tower);
    }
    lay_deck(canvas, deck);
}

fn lay_deck(canvas: &mut Canvas, deck: Deck) {
    let (first, last) = deck.ends();
    for x in first..=last {
        let row = deck.row(x);
        for y in row..row + DECK_ROWS {
            canvas.set(x, y, Material::Wood);
        }
    }
}

fn lay_piers(canvas: &mut Canvas, terrain: &Terrain, deck: Deck) {
    let reach = (deck.half() - 1) / PIER_SPACING;
    for index in -reach..=reach {
        let left = deck.middle() + index * PIER_SPACING - PIER_WIDTH / 2;
        for x in left..left + PIER_WIDTH {
            let mut y = deck.row(x) + DECK_ROWS;
            while y < canvas.height()
                && (y < terrain.surface_at(x)
                    || matches!(
                        canvas.get(x, y).kind(),
                        MaterialKind::Empty | MaterialKind::Liquid | MaterialKind::Gas
                    ))
            {
                canvas.set(x, y, Material::Rock);
                y += 1;
            }
        }
    }
}

fn walking_row(terrain: &Terrain, deck: Deck, x: i32) -> i32 {
    deck.row(x).min(terrain.surface_at(x))
}

fn cable_row(terrain: &Terrain, deck: Deck, x: i32) -> i32 {
    let [first, second] = deck.towers();
    let top_of = |tower: i32| deck.row(tower) - TOWER_HEIGHT;
    let lowest = (x - CABLE_REACH..=x + CABLE_REACH)
        .map(|column| walking_row(terrain, deck, column))
        .min()
        .unwrap_or(deck.level)
        - CABLE_CLEARANCE;
    let row = if (x - first).abs() <= TOWER_REACH {
        top_of(first)
    } else if (x - second).abs() <= TOWER_REACH {
        top_of(second)
    } else if x > first && x < second {
        let middle = deck.middle();
        let low = deck.row(middle) - CABLE_SAG_HEIGHT;
        let (out, reach) = (x - middle, middle - first);
        low + (top_of(first) - low) * out * out / (reach * reach)
    } else {
        let (bank, tower) = if x < first {
            (deck.left, first)
        } else {
            (deck.right, second)
        };
        let foot = (bank - CABLE_REACH..=bank + CABLE_REACH)
            .map(|column| walking_row(terrain, deck, column))
            .min()
            .unwrap_or(deck.level)
            - CABLE_CLEARANCE;
        let (out, reach) = ((x - bank).abs(), (tower - bank).abs() - TOWER_REACH);
        foot + (top_of(tower) - foot) * out * out / (reach * reach)
    };
    row.min(lowest)
}

fn hang_cables(canvas: &mut Canvas, terrain: &Terrain, deck: Deck) {
    let mut previous = cable_row(terrain, deck, deck.left);
    for x in deck.left..=deck.right {
        let row = cable_row(terrain, deck, x);
        for y in row.min(previous)..=row.max(previous) {
            canvas.set(x, y, Material::Wood);
        }
        previous = row;
        if (x - deck.middle()) % SUSPENDER_SPACING == 0 {
            let foot = walking_row(terrain, deck, x) - CABLE_CLEARANCE;
            for y in row + 1..=foot {
                canvas.set(x, y, Material::Wood);
            }
        }
    }
}

fn raise_tower(canvas: &mut Canvas, deck: Deck, tower: i32) {
    let (first, last) = (tower - TOWER_REACH, tower + TOWER_REACH);
    let passage = deck.highest_row(first, last) - PASSAGE_HEIGHT;
    let top = deck.row(tower) - TOWER_HEIGHT;
    for x in first..=last {
        for y in top..passage {
            canvas.set(x, y, Material::Rock);
        }
        for y in passage..deck.row(x) {
            canvas.set(x, y, Material::Empty);
        }
    }
}
