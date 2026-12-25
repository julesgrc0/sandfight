use super::caves::{Crumbs, is_firm};
use super::{Canvas, Terrain, soil_base};
use crate::tuning::{
    GRAVITY, JUMP_BACK, JUMP_FORWARD, MAX_FALL_SPEED, MAX_STEP_UP, UNIT_HEIGHT, UNIT_WIDTH,
};
use crate::unit::{GRAB_MIN_ROWS, fly_through, impact_damage};
use sf_core::{FxVec2, IVec2};
use sf_sim::Material;

const CLIMB_ROWS: i32 = 40;
const FLIGHT_TICKS: u32 = 160;
const REACH: i32 = UNIT_WIDTH / 2;
const TRAP_ROUNDS: usize = 24;
const NEAR_ROWS: i32 = 8;
const MOUTH_ROWS: i32 = 6;

pub(super) type Cell = (i32, i32);

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Sweep {
    Clear,
    Walked,
    Flown,
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum Move {
    Step(i32),
    Hop(i32),
    Flip(i32),
}

const MOVES: [Move; 6] = [
    Move::Step(-1),
    Move::Step(1),
    Move::Hop(-1),
    Move::Hop(1),
    Move::Flip(-1),
    Move::Flip(1),
];

#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Passage {
    to: usize,
    from: usize,
    by: usize,
}

pub(super) struct Walk {
    width: i32,
    height: i32,
    blocked: Vec<u8>,
    reached: Vec<bool>,
    pub(super) safe: Vec<bool>,
    outside: Vec<bool>,
    visits: Vec<u32>,
    round: u32,
    starts: Vec<Cell>,
    passages: Vec<Passage>,
}

#[derive(Default)]
pub(super) struct Progress {
    pub(super) safe: Vec<usize>,
    reached: Vec<usize>,
    passages: Vec<Passage>,
}

fn box_counts(canvas: &Canvas) -> Vec<u8> {
    let (width, height) = (canvas.width() as usize, canvas.height() as usize);
    let (columns, rows) = (UNIT_WIDTH as usize, UNIT_HEIGHT as usize);
    let blocks = |x: usize, y: usize| {
        let material = canvas.cells[y * width + x];
        u8::from(!matches!(material, Material::Empty | Material::Lava))
    };
    let mut counts = vec![0; width * height];
    let mut tall = vec![0; width];
    for y in 0..height {
        let mut wide = 0;
        for x in 0..width {
            tall[x] += blocks(x, y);
            if y >= rows {
                tall[x] -= blocks(x, y - rows);
            }
            wide += tall[x];
            if x >= columns {
                wide -= tall[x - columns];
            }
            if x + 1 >= columns {
                counts[y * width + x - columns / 2] = wide;
            }
        }
    }
    counts
}

fn holds(canvas: &Canvas, (x, y): Cell) -> bool {
    (x - REACH..=x + REACH).any(|column| is_firm(canvas.get(column, y + 1)))
}

fn wall_rows(canvas: &Canvas, (x, y): Cell, side: i32) -> i32 {
    let wall = x + side * (REACH + 1);
    (y - UNIT_HEIGHT + 1..=y)
        .filter(|&row| is_firm(canvas.get(wall, row)))
        .count() as i32
}

impl Walk {
    pub(super) fn survey(canvas: &Canvas, terrain: &Terrain) -> Walk {
        let (width, height) = (canvas.width(), canvas.height());
        let size = (width * height) as usize;
        let mut walk = Walk {
            width,
            height,
            blocked: box_counts(canvas),
            reached: vec![false; size],
            safe: vec![false; size],
            outside: Vec::new(),
            visits: vec![0; size],
            round: 0,
            starts: Vec::new(),
            passages: Vec::new(),
        };
        for index in (0..size).filter(|&index| canvas.cells[index] == Material::Lava) {
            walk.count(walk.cell(index), 1, 1);
        }
        let mouths = terrain.entrances.iter().map(|entrance| entrance.mouth);
        let works = terrain.works.iter().map(|work| work.galleries[0][0]);
        walk.starts = mouths
            .chain(works)
            .filter_map(|(x, y)| {
                (y..=y + MOUTH_ROWS)
                    .map(|row| (x, row))
                    .find(|&cell| walk.stands(canvas, cell))
            })
            .collect();
        for x in REACH..width - REACH {
            let ground = terrain.surface_at(x).min(height - 1);
            for y in (ground - UNIT_HEIGHT).max(0)..=ground {
                let index = walk.index((x, y));
                walk.safe[index] = walk.stands(canvas, (x, y));
            }
        }
        for start in walk.starts.clone() {
            let index = walk.index(start);
            walk.reached[index] = true;
            walk.safe[index] = true;
        }
        walk.outside = walk.safe.clone();
        let progress = walk.extend(canvas, &walk.starts.clone());
        walk.passages = progress.passages;
        walk
    }

    pub(super) fn index(&self, (x, y): Cell) -> usize {
        (y * self.width + x) as usize
    }

    fn cell(&self, index: usize) -> Cell {
        (index as i32 % self.width, index as i32 / self.width)
    }

    pub(super) fn reach(&self) -> usize {
        self.safe.iter().filter(|&&safe| safe).count()
    }

    pub(super) fn sealed_percent(&self, canvas: &Canvas, terrain: &Terrain) -> usize {
        let sealed = (REACH..self.width - REACH)
            .flat_map(|x| (terrain.surface_at(x) + 1..self.height).map(move |y| (x, y)))
            .filter(|&cell| !self.is_safe(cell) && self.stands(canvas, cell))
            .count();
        sealed * 100 / (sealed + self.reach()).max(1)
    }

    pub(super) fn is_safe(&self, cell: Cell) -> bool {
        self.safe[self.index(cell)]
    }

    pub(super) fn passes(&self, (x, y): Cell) -> bool {
        ((y - NEAR_ROWS).max(0)..=(y + MAX_STEP_UP).min(self.height - 1))
            .any(|row| self.is_safe((x, row)))
    }

    pub(super) fn is_free(&self, (x, y): Cell) -> bool {
        (REACH..self.width - REACH).contains(&x)
            && (UNIT_HEIGHT - 1..self.height).contains(&y)
            && self.blocked[self.index((x, y))] == 0
    }

    pub(super) fn stands(&self, canvas: &Canvas, cell: Cell) -> bool {
        self.is_free(cell) && holds(canvas, cell)
    }

    fn count(&mut self, (x, y): Cell, margin: i32, by: i32) {
        let (left, right) = (x - REACH - margin, x + REACH + margin);
        let (top, bottom) = (y - margin, y + UNIT_HEIGHT - 1 + margin);
        for row in top.max(0)..=bottom.min(self.height - 1) {
            for column in left.max(0)..=right.min(self.width - 1) {
                let index = self.index((column, row));
                self.blocked[index] = (i32::from(self.blocked[index]) + by) as u8;
            }
        }
    }

    pub(super) fn update(&mut self, cell: Cell, before: Material, after: Material) {
        let blocks = |material: Material| i32::from(material != Material::Empty);
        let by = blocks(after) - blocks(before);
        if by != 0 {
            self.count(cell, 0, by);
        }
    }

    fn sideways(&self, (x, y): Cell, side: i32) -> Option<Cell> {
        (0..=MAX_STEP_UP)
            .map(|rise| (x + side, y - rise))
            .find(|&cell| self.is_free(cell))
    }

    fn step(
        &self,
        canvas: &Canvas,
        from: Cell,
        side: i32,
        visit: &mut impl FnMut(Cell),
    ) -> Option<Cell> {
        let (x, y) = self.sideways(from, side)?;
        visit((x, y));
        (0..=MAX_STEP_UP)
            .map(|drop| (x, y + drop))
            .find(|&cell| self.stands(canvas, cell))
            .or_else(|| self.fly(canvas, (x, y), FxVec2::ZERO, 0, visit))
    }

    fn fly(
        &self,
        canvas: &Canvas,
        from: Cell,
        launch: FxVec2,
        hold: i32,
        visit: &mut impl FnMut(Cell),
    ) -> Option<Cell> {
        let mut pos = FxVec2::from_ints(from.0, from.1);
        let mut vel = launch;
        for _ in 0..FLIGHT_TICKS {
            vel.y = (vel.y + GRAVITY).min(MAX_FALL_SPEED);
            let impact = vel.y;
            if hold == 0 && impact_damage(impact) > 0 {
                return None;
            }
            let flight = fly_through(pos, vel, |next| {
                let free = self.is_free((next.x, next.y));
                if free {
                    visit((next.x, next.y));
                }
                free
            });
            (pos, vel) = (flight.pos, flight.vel);
            let IVec2 { x, y } = pos.floor();
            if flight.landed {
                let safe = impact_damage(impact) == 0 && holds(canvas, (x, y));
                return safe.then_some((x, y));
            }
            if hold != 0 && wall_rows(canvas, (x, y), hold) >= GRAB_MIN_ROWS {
                let ledge = self.climb(canvas, (x, y), hold, visit)?;
                if holds(canvas, ledge) {
                    return Some(ledge);
                }
                (pos, vel) = (FxVec2::from_ints(ledge.0, ledge.1), FxVec2::ZERO);
            }
        }
        None
    }

    fn climb(
        &self,
        canvas: &Canvas,
        from: Cell,
        side: i32,
        visit: &mut impl FnMut(Cell),
    ) -> Option<Cell> {
        let mut at = from;
        for _ in 0..CLIMB_ROWS {
            if let Some(ledge) = self.sideways(at, side) {
                visit(ledge);
                return Some(ledge);
            }
            let above = (at.0, at.1 - 1);
            if wall_rows(canvas, at, side) == 0 || !self.is_free(above) {
                return None;
            }
            at = above;
            visit(at);
        }
        None
    }

    fn perform(
        &self,
        canvas: &Canvas,
        from: Cell,
        by: Move,
        visit: &mut impl FnMut(Cell),
    ) -> Option<Cell> {
        match by {
            Move::Step(side) => self.step(canvas, from, side, visit),
            Move::Hop(side) => {
                let launch = FxVec2::new(JUMP_FORWARD.x * side, JUMP_FORWARD.y);
                self.fly(canvas, from, launch, side, visit)
            }
            Move::Flip(side) => {
                let launch = FxVec2::new(JUMP_BACK.x * side, JUMP_BACK.y);
                self.fly(canvas, from, launch, 0, visit)
            }
        }
    }

    pub(super) fn extend(&mut self, canvas: &Canvas, starts: &[Cell]) -> Progress {
        let mut progress = Progress::default();
        self.round += 1;
        let mut queue: Vec<usize> = starts.iter().map(|&start| self.index(start)).collect();
        for &start in &queue {
            self.visits[start] = self.round;
        }
        let mut passages = Vec::new();
        let mut head = 0;
        while head < queue.len() {
            let from = queue[head];
            head += 1;
            for (by, &chosen) in MOVES.iter().enumerate() {
                let Some(next) = self.perform(canvas, self.cell(from), chosen, &mut |_| {}) else {
                    continue;
                };
                let to = self.index(next);
                passages.push(Passage { to, from, by });
                if !self.reached[to] {
                    self.reached[to] = true;
                    progress.reached.push(to);
                }
                if !self.safe[to] && self.visits[to] != self.round {
                    self.visits[to] = self.round;
                    queue.push(to);
                }
            }
        }
        passages.sort_unstable();
        let mut stack: Vec<usize> = passages
            .iter()
            .map(|passage| passage.to)
            .filter(|&to| self.safe[to])
            .collect();
        stack.dedup();
        while let Some(to) = stack.pop() {
            for from in arriving(&passages, to).map(|passage| passage.from) {
                if !self.safe[from] {
                    self.safe[from] = true;
                    progress.safe.push(from);
                    stack.push(from);
                }
            }
        }
        progress.passages = passages;
        progress
    }

    pub(super) fn forget(&mut self, progress: &Progress) {
        for &index in &progress.reached {
            self.reached[index] = false;
        }
        for &index in &progress.safe {
            self.safe[index] = false;
        }
    }

    fn traps(&self) -> Vec<Cell> {
        (0..self.safe.len())
            .filter(|&index| self.reached[index] && !self.safe[index])
            .map(|index| self.cell(index))
            .collect()
    }

    fn essential(&self) -> Vec<Passage> {
        let mut essential = Vec::new();
        let mut leaving: Vec<Passage> = self
            .passages
            .iter()
            .map(|&Passage { to, from, by }| Passage {
                to: from,
                from: to,
                by,
            })
            .collect();
        leaving.sort_unstable();
        for (passages, out) in [(&leaving, true), (&self.passages, false)] {
            let mut seen = vec![false; self.safe.len()];
            let mut queue: Vec<usize> = self.starts.iter().map(|&at| self.index(at)).collect();
            if !out {
                queue.extend(
                    self.passages
                        .iter()
                        .map(|passage| passage.to)
                        .filter(|&to| self.outside[to]),
                );
                queue.sort_unstable();
                queue.dedup();
            }
            for &start in &queue {
                seen[start] = true;
            }
            let mut head = 0;
            while head < queue.len() {
                let at = queue[head];
                head += 1;
                for &Passage { to, from, by } in arriving(passages, at) {
                    if !self.safe[from] || seen[from] {
                        continue;
                    }
                    seen[from] = true;
                    queue.push(from);
                    essential.push(if out {
                        Passage {
                            to: from,
                            from: to,
                            by,
                        }
                    } else {
                        Passage { to, from, by }
                    });
                }
            }
        }
        essential
    }

    pub(super) fn passage(&self, canvas: &Canvas) -> Vec<Sweep> {
        let mut passage = vec![Sweep::Clear; self.safe.len()];
        let mut mark = |(x, y): Cell, bottom: i32, sweep: Sweep| {
            for row in y - UNIT_HEIGHT + 1..=bottom {
                for column in x - REACH..=x + REACH {
                    let known = &mut passage[self.index((column, row))];
                    *known = (*known).max(sweep);
                }
            }
        };
        for &start in &self.starts {
            mark(start, start.1 + 1, Sweep::Walked);
        }
        for Passage { from, to, by } in self.essential() {
            let sweep = match MOVES[by] {
                Move::Step(_) => Sweep::Walked,
                Move::Hop(_) | Move::Flip(_) => Sweep::Flown,
            };
            for end in [self.cell(from), self.cell(to)] {
                mark(end, end.1 + 1, sweep);
            }
            self.perform(canvas, self.cell(from), MOVES[by], &mut |cell| {
                mark(cell, cell.1, sweep)
            });
        }
        passage
    }
}

fn arriving(passages: &[Passage], to: usize) -> impl Iterator<Item = &Passage> {
    let first = passages.partition_point(|passage| passage.to < to);
    passages[first..]
        .iter()
        .take_while(move |passage| passage.to == to)
}

pub(super) fn fill_traps(canvas: &mut Canvas, terrain: &Terrain) -> Walk {
    let soil = soil_base(canvas.height());
    let mut crumbs = Crumbs::new(canvas);
    let mut walk = Walk::survey(canvas, terrain);
    for _ in 0..TRAP_ROUNDS {
        let traps = walk.traps();
        if traps.is_empty() {
            if !crumbs.drop_all(canvas) {
                break;
            }
            walk = Walk::survey(canvas, terrain);
            continue;
        }
        let passage = walk.passage(canvas);
        for (cx, cy) in traps {
            let mut filled = false;
            for x in cx - REACH..=cx + REACH {
                for y in cy - UNIT_HEIGHT + 1..=cy {
                    let index = walk.index((x, y));
                    if passage[index] != Sweep::Clear || canvas.built[index] {
                        continue;
                    }
                    let material = if y < terrain.surface_at(x) + soil {
                        Material::Dirt
                    } else {
                        Material::Rock
                    };
                    filled |= canvas.get(x, y) == Material::Empty;
                    canvas.set_if_empty(x, y, material);
                }
            }
            if !filled {
                for x in cx - REACH..=cx + REACH {
                    let index = walk.index((x, cy + 1));
                    let soft = matches!(canvas.cells[index], Material::Dirt | Material::Rock);
                    if soft && passage[index] == Sweep::Clear && !canvas.built[index] {
                        canvas.set(x, cy + 1, Material::Empty);
                    }
                }
            }
        }
        walk = Walk::survey(canvas, terrain);
    }
    walk
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mapgen::{Underground, dig_underground, into_world};
    use crate::settings::{GameSettings, MapSize, TerrainMode};
    use crate::unit::{Facing, Motion, Unit, UnitControl, step_unit};
    use sf_sim::World;

    const HP: i32 = 1000;
    const TICKS: u32 = 900;
    const SETTLING_TICKS: u32 = 60;
    const COVER: i32 = 10;
    const LEAST_COMPARED: usize = 4000;

    fn dug(map_size: MapSize, seed: u64) -> (Canvas, Terrain) {
        let settings = GameSettings {
            map_size,
            terrain: TerrainMode::Generated,
            ..GameSettings::default()
        };
        let Underground {
            canvas, terrain, ..
        } = dig_underground(&settings, seed);
        (canvas, terrain)
    }

    fn control(by: Move, tick: u32, moved: bool, airborne: bool) -> UnitControl {
        let mut control = UnitControl::default();
        match by {
            Move::Step(side) => {
                control.left = !moved && side < 0;
                control.right = !moved && side > 0;
            }
            Move::Hop(side) => {
                control.jump = tick == 0;
                control.left = side < 0 && (tick == 0 || airborne);
                control.right = side > 0 && (tick == 0 || airborne);
            }
            Move::Flip(_) => control.backflip = tick == 0,
        }
        control
    }

    fn act(world: &World, from: Cell, by: Move) -> Option<Cell> {
        let corner = IVec2 {
            x: from.0 - REACH,
            y: from.1 - UNIT_HEIGHT + 1,
        };
        let mut unit = Unit::new(0, 0, corner, HP);
        unit.motion = Motion::Grounded;
        if let Move::Flip(side) = by {
            unit.facing = if side < 0 {
                Facing::Left
            } else {
                Facing::Right
            };
        }
        let mut moved = false;
        for tick in 0..TICKS {
            let airborne = unit.motion != Motion::Grounded;
            let step = step_unit(
                &mut unit,
                world,
                control(by, tick, moved, airborne),
                0,
                true,
            );
            if step.damage > 0 || !unit.alive {
                return None;
            }
            let at = unit.pos.floor();
            moved |= at != corner;
            if unit.motion == Motion::Grounded && (moved || tick > SETTLING_TICKS) {
                return Some((at.x + REACH, at.y + UNIT_HEIGHT - 1));
            }
        }
        None
    }

    #[test]
    fn underground_moves_match_the_unit_physics() {
        let mut compared = 0;
        for (size, seed) in [
            (MapSize::Small, 3),
            (MapSize::Small, 56),
            (MapSize::Medium, 9),
            (MapSize::Medium, 15),
        ] {
            let (canvas, terrain) = dug(size, seed);
            let world = into_world(&canvas, seed);
            let walk = Walk::survey(&canvas, &terrain);
            for passage in walk.essential() {
                let (from, to) = (walk.cell(passage.from), walk.cell(passage.to));
                if from.1 - terrain.surface_at(from.0) < COVER {
                    continue;
                }
                compared += 1;
                assert_eq!(
                    act(&world, from, MOVES[passage.by]),
                    Some(to),
                    "{size:?} {seed}: move {} from {from:?}",
                    passage.by
                );
            }
        }
        assert!(compared >= LEAST_COMPARED, "{compared}");
    }

    #[test]
    fn nobody_gets_trapped_in_the_caves() {
        for (size, seed) in [
            (MapSize::Small, 4),
            (MapSize::Medium, 10),
            (MapSize::Medium, 15),
        ] {
            let (canvas, terrain) = dug(size, seed);
            let walk = Walk::survey(&canvas, &terrain);
            assert_eq!(walk.traps(), Vec::new(), "{size:?} {seed}");
        }
    }
}
