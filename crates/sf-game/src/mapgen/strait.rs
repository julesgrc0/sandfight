use super::island::{COAST_MAX_STEP, sea_level};
use super::noise::ONE;
use super::{Canvas, Terrain};
use crate::scene::{BridgeMaterial, BridgePart};
use sf_core::hash32;
use sf_sim::{Material, MaterialKind, World};
use std::collections::BTreeMap;

const STRAIT_PERCENT: i32 = 14;
const STRAIT_COAST_PERCENT: i32 = 8;
const STRAIT_SHIFT_PERCENT: i32 = 4;
const STRAIT_SALT: u32 = 0x57;
const BRIDGE_RISE: i32 = 14;
const BRIDGE_END_RISE: i32 = 8;
pub(super) const BRIDGE_ANCHOR: i32 = 6;
const DECK_ROWS: i32 = 2;
const PIER_WIDTH: i32 = 4;
const PIER_SPACING: i32 = 28;
const TOWER_REACH: i32 = 2;
const TOWER_HEIGHT: i32 = 24;
const CABLE_SAG_HEIGHT: i32 = 15;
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
    lay_deck(canvas, Deck::over(strait, canvas.height()));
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

type Cells = BTreeMap<(i32, i32), BridgeMaterial>;

pub(crate) fn structure(strait: (i32, i32), world: &World, margin: i32) -> Vec<BridgePart> {
    let deck = Deck::over(strait, world.height());
    let mut cells = Cells::new();
    raise_towers(&mut cells, deck);
    hang_cables(&mut cells, deck);
    sink_piers(&mut cells, deck, world, margin);
    merged(&cells, margin)
}

fn raise_towers(cells: &mut Cells, deck: Deck) {
    for tower in deck.towers() {
        let top = deck.row(tower) - TOWER_HEIGHT;
        for x in tower - TOWER_REACH..=tower + TOWER_REACH {
            for y in top..deck.row(x) {
                cells.entry((x, y)).or_insert(BridgeMaterial::Stone);
            }
        }
    }
}

fn cable_row(deck: Deck, x: i32) -> i32 {
    let [first, second] = deck.towers();
    let top_of = |tower: i32| deck.row(tower) - TOWER_HEIGHT;
    let row = if x >= first && x <= second {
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
        let foot = deck.row(bank) - 1;
        let (out, reach) = ((x - bank).abs(), (tower - bank).abs() - TOWER_REACH);
        foot + (top_of(tower) - foot) * out * out / (reach * reach)
    };
    row.min(deck.row(x) - 1)
}

fn hang_cables(cells: &mut Cells, deck: Deck) {
    let mut previous = cable_row(deck, deck.left);
    let mut hangers = Vec::new();
    for x in deck.left..=deck.right {
        let row = cable_row(deck, x);
        let (from, to) = if row < previous {
            (row, previous - 1)
        } else {
            ((previous + 1).min(row), row)
        };
        for y in from..=to {
            cells.entry((x, y)).or_insert(BridgeMaterial::Timber);
        }
        previous = row;
        if (x - deck.middle()) % SUSPENDER_SPACING == 0 {
            hangers.push((x, row));
        }
    }
    for (x, row) in hangers {
        for y in row + 1..deck.row(x) {
            cells.entry((x, y)).or_insert(BridgeMaterial::Timber);
        }
    }
}

fn sink_piers(cells: &mut Cells, deck: Deck, world: &World, margin: i32) {
    let reach = (deck.half() - 1) / PIER_SPACING;
    for index in -reach..=reach {
        let left = deck.middle() + index * PIER_SPACING - PIER_WIDTH / 2;
        for x in left..left + PIER_WIDTH {
            let open = (deck.row(x) + DECK_ROWS..world.height()).take_while(|&y| {
                !matches!(
                    world.material(x + margin, y).kind(),
                    MaterialKind::Static | MaterialKind::Powder
                )
            });
            for y in open {
                cells.entry((x, y)).or_insert(BridgeMaterial::Stone);
            }
        }
    }
}

fn merged(cells: &Cells, margin: i32) -> Vec<BridgePart> {
    let mut runs: Vec<BridgePart> = Vec::new();
    for (&(x, y), &material) in cells {
        let x = x + margin;
        match runs.last_mut() {
            Some(run) if run.x == x && run.y + run.h == y && run.material == material => run.h += 1,
            _ => runs.push(BridgePart {
                x,
                y,
                w: 1,
                h: 1,
                material,
            }),
        }
    }
    let mut parts: Vec<BridgePart> = Vec::new();
    for run in runs {
        let neighbour = parts.iter_mut().find(|part| {
            part.x + part.w == run.x
                && part.y == run.y
                && part.h == run.h
                && part.material == run.material
        });
        match neighbour {
            Some(part) => part.w += 1,
            None => parts.push(run),
        }
    }
    parts
}
