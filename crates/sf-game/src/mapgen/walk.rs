use super::caves::{Crumbs, is_firm};
use super::landings::{Landings, NONE};
use super::{Canvas, Terrain, soil_base};
use crate::tuning::{
    GRAVITY, JUMP_BACK, JUMP_FORWARD, MAX_FALL_SPEED, MAX_STEP_UP, UNIT_HEIGHT, UNIT_WIDTH,
};
use crate::unit::{GRAB_MIN_ROWS, fly_through, impact_damage};
use sf_core::{FxVec2, IRect, IVec2};
use sf_sim::Material;

const CLIMB_ROWS: i32 = 40;
const FLIGHT_TICKS: u32 = 160;
const REACH: i32 = UNIT_WIDTH / 2;
const TRAP_ROUNDS: usize = 24;
const NEAR_ROWS: i32 = 8;
const MOUTH_ROWS: i32 = 6;
const READ_SIDE: i32 = REACH + 2;
const READ_ABOVE: i32 = UNIT_HEIGHT + MAX_STEP_UP;
const READ_BELOW: i32 = MAX_STEP_UP + 2;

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
    to: u32,
    from: u32,
    by: u8,
}

pub(super) struct Walk {
    width: i32,
    height: i32,
    pub(super) blocked: Vec<u8>,
    pub(super) reached: Vec<bool>,
    pub(super) safe: Vec<bool>,
    outside: Vec<bool>,
    visits: Vec<u32>,
    round: u32,
    heads: Vec<(u32, u32)>,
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
    for column in x - REACH..=x + REACH {
        if is_firm(canvas.get(column, y + 1)) {
            return true;
        }
    }
    false
}

fn wall_rows(canvas: &Canvas, (x, y): Cell, side: i32) -> i32 {
    let wall = x + side * (REACH + 1);
    let mut rows = 0;
    for row in y - UNIT_HEIGHT + 1..=y {
        rows += i32::from(is_firm(canvas.get(wall, row)));
    }
    rows
}

impl Walk {
    #[cfg(test)]
    pub(super) fn survey(canvas: &Canvas, terrain: &Terrain) -> Walk {
        let mut landings = Landings::new(canvas.cells.len());
        Walk::survey_with(canvas, terrain, &mut landings)
    }

    pub(super) fn survey_with(canvas: &Canvas, terrain: &Terrain, landings: &mut Landings) -> Walk {
        let mut walk = Walk::blank(canvas, box_counts(canvas));
        for index in (0..canvas.cells.len()).filter(|&index| canvas.cells[index] == Material::Lava)
        {
            walk.count(walk.cell(index), 1, 1);
        }
        walk.explore(canvas, terrain, landings);
        walk
    }

    pub(super) fn resurvey(
        &self,
        canvas: &Canvas,
        terrain: &Terrain,
        landings: &mut Landings,
    ) -> Walk {
        let mut walk = Walk::blank(canvas, self.blocked.clone());
        walk.explore(canvas, terrain, landings);
        walk
    }

    fn blank(canvas: &Canvas, blocked: Vec<u8>) -> Walk {
        let size = canvas.cells.len();
        Walk {
            width: canvas.width(),
            height: canvas.height(),
            blocked,
            reached: vec![false; size],
            safe: vec![false; size],
            outside: Vec::new(),
            visits: vec![0; size],
            round: 0,
            heads: vec![(0, NONE); size],
            starts: Vec::new(),
            passages: Vec::new(),
        }
    }

    fn explore(&mut self, canvas: &Canvas, terrain: &Terrain, landings: &mut Landings) {
        let mouths = terrain.entrances.iter().map(|entrance| entrance.mouth);
        let works = terrain.works.iter().map(|work| work.galleries[0][0]);
        self.starts = mouths
            .chain(works)
            .filter_map(|(x, y)| {
                (y..=y + MOUTH_ROWS)
                    .map(|row| (x, row))
                    .find(|&cell| self.stands(canvas, cell))
            })
            .collect();
        for x in REACH..self.width - REACH {
            let ground = terrain.surface_at(x).min(self.height - 1);
            for y in (ground - UNIT_HEIGHT).max(0)..=ground {
                let index = self.index((x, y));
                self.safe[index] = self.stands(canvas, (x, y));
            }
        }
        let starts = self.starts.clone();
        for &start in &starts {
            let index = self.index(start);
            self.reached[index] = true;
            self.safe[index] = true;
        }
        self.outside = self.safe.clone();
        self.passages = self.extend(canvas, &starts, landings).passages;
    }

    #[inline(always)]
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

    #[inline(always)]
    pub(super) fn is_free(&self, (x, y): Cell) -> bool {
        (REACH..self.width - REACH).contains(&x)
            && (UNIT_HEIGHT - 1..self.height).contains(&y)
            && self.blocked[self.index((x, y))] == 0
    }

    #[inline(always)]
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
        let margin = |material: Material| match material {
            Material::Empty => None,
            Material::Lava => Some(1),
            _ => Some(0),
        };
        let (old, new) = (margin(before), margin(after));
        if old == new {
            return;
        }
        if let Some(margin) = old {
            self.count(cell, margin, -1);
        }
        if let Some(margin) = new {
            self.count(cell, margin, 1);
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

    fn land(&self, canvas: &Canvas, from: Cell) -> ([u32; 6], IRect) {
        let mut seen = IRect::new(from.0, from.1, from.0, from.1);
        let mut ends = [NONE; 6];
        for (end, &chosen) in ends.iter_mut().zip(MOVES.iter()) {
            if let Some(reached) =
                self.perform(canvas, from, chosen, &mut |(x, y)| seen.include(x, y))
            {
                *end = self.index(reached) as u32;
            }
        }
        let read = IRect::new(
            seen.min_x - READ_SIDE,
            seen.min_y - READ_ABOVE,
            seen.max_x + READ_SIDE,
            seen.max_y + READ_BELOW,
        );
        (ends, read)
    }

    pub(super) fn extend(
        &mut self,
        canvas: &Canvas,
        starts: &[Cell],
        landings: &mut Landings,
    ) -> Progress {
        let mut progress = Progress::default();
        self.round += 1;
        let mut queue: Vec<usize> = starts.iter().map(|&start| self.index(start)).collect();
        for &start in &queue {
            self.visits[start] = self.round;
        }
        let mut passages = Vec::new();
        let mut links = Vec::new();
        let mut stack = Vec::new();
        let mut head = 0;
        while head < queue.len() {
            let from = queue[head];
            head += 1;
            let ends = landings.get(from).unwrap_or_else(|| {
                let (ends, read) = self.land(canvas, self.cell(from));
                landings.keep(from, ends, read);
                ends
            });
            for (by, end) in (0..).zip(ends) {
                if end == NONE {
                    continue;
                }
                let to = end as usize;
                let (round, last) = self.heads[to];
                if round == self.round {
                    links.push(last);
                } else {
                    links.push(NONE);
                    if self.safe[to] {
                        stack.push(to);
                    }
                }
                self.heads[to] = (self.round, passages.len() as u32);
                passages.push(Passage {
                    to: end,
                    from: from as u32,
                    by,
                });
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
        while let Some(to) = stack.pop() {
            let (round, mut at) = self.heads[to];
            if round != self.round {
                continue;
            }
            while at != NONE {
                let from = passages[at as usize].from as usize;
                if !self.safe[from] {
                    self.safe[from] = true;
                    progress.safe.push(from);
                    stack.push(from);
                }
                at = links[at as usize];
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
        let mut incoming = self.passages.clone();
        incoming.sort_unstable();
        for (passages, out) in [(&leaving, true), (&incoming, false)] {
            let mut seen = vec![false; self.safe.len()];
            let mut queue: Vec<usize> = self.starts.iter().map(|&at| self.index(at)).collect();
            if !out {
                queue.extend(
                    incoming
                        .iter()
                        .map(|passage| passage.to as usize)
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
                    let next = from as usize;
                    if !self.safe[next] || seen[next] {
                        continue;
                    }
                    seen[next] = true;
                    queue.push(next);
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
            let (from, to, chosen) = (from as usize, to as usize, MOVES[usize::from(by)]);
            let sweep = match chosen {
                Move::Step(_) => Sweep::Walked,
                Move::Hop(_) | Move::Flip(_) => Sweep::Flown,
            };
            for end in [self.cell(from), self.cell(to)] {
                mark(end, end.1 + 1, sweep);
            }
            self.perform(canvas, self.cell(from), chosen, &mut |cell| {
                mark(cell, cell.1, sweep)
            });
        }
        passage
    }
}

fn arriving(passages: &[Passage], to: usize) -> impl Iterator<Item = &Passage> {
    let first = passages.partition_point(|passage| (passage.to as usize) < to);
    passages[first..]
        .iter()
        .take_while(move |passage| passage.to as usize == to)
}

pub(super) fn fill_traps(canvas: &mut Canvas, terrain: &Terrain) -> Walk {
    let soil = soil_base(canvas.height());
    let mut crumbs = Crumbs::new(canvas);
    let mut landings = Landings::new(canvas.cells.len());
    let mut walk = Walk::survey_with(canvas, terrain, &mut landings);
    for _ in 0..TRAP_ROUNDS {
        let traps = walk.traps();
        if traps.is_empty() {
            if !crumbs.drop_all(canvas) {
                break;
            }
            landings.clear();
            walk = Walk::survey_with(canvas, terrain, &mut landings);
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
                    if canvas.get(x, y) == Material::Empty {
                        filled = true;
                        canvas.set(x, y, material);
                        walk.update((x, y), Material::Empty, material);
                    }
                }
            }
            if !filled {
                for x in cx - REACH..=cx + REACH {
                    let index = walk.index((x, cy + 1));
                    let soft = matches!(canvas.cells[index], Material::Dirt | Material::Rock);
                    if soft && passage[index] == Sweep::Clear && !canvas.built[index] {
                        let before = canvas.cells[index];
                        canvas.set(x, cy + 1, Material::Empty);
                        walk.update((x, cy + 1), before, Material::Empty);
                    }
                }
            }
            landings.forget(IRect::new(
                cx - REACH,
                cy - UNIT_HEIGHT + 1,
                cx + REACH,
                cy + 1,
            ));
        }
        walk = walk.resurvey(canvas, terrain, &mut landings);
    }
    walk
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mapgen::{Underground, dig_underground, into_world};
    use crate::settings::{GameSettings, MapSize, TerrainMode};
    use crate::unit::{Facing, Motion, Unit, UnitControl, step_unit};
    use sf_core::Rng;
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
        } = dig_underground(&settings, None, seed);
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
                let (from, to) = (
                    walk.cell(passage.from as usize),
                    walk.cell(passage.to as usize),
                );
                if from.1 - terrain.surface_at(from.0) < COVER {
                    continue;
                }
                compared += 1;
                assert_eq!(
                    act(&world, from, MOVES[usize::from(passage.by)]),
                    Some(to),
                    "{size:?} {seed}: move {} from {from:?}",
                    passage.by
                );
            }
        }
        assert!(compared >= LEAST_COMPARED, "{compared}");
    }

    const HOLE_WIDTH: i32 = 12;
    const HOLE_HEIGHT: i32 = 14;
    const HOLES: usize = 20;

    fn sorted(passages: &[Passage]) -> Vec<Passage> {
        let mut sorted = passages.to_vec();
        sorted.sort_unstable();
        sorted
    }

    fn assert_matches_a_fresh_survey(walk: &Walk, canvas: &Canvas, terrain: &Terrain) {
        let fresh = Walk::survey(canvas, terrain);
        assert!(walk.safe == fresh.safe);
        assert!(walk.reached == fresh.reached);
        assert!(sorted(&walk.passages) == sorted(&fresh.passages));
    }

    fn change(
        canvas: &mut Canvas,
        walk: &mut Walk,
        landings: &mut Landings,
        cells: &[(Cell, Material)],
    ) {
        let mut changed = IRect::EMPTY;
        for &((x, y), after) in cells {
            walk.update((x, y), canvas.get(x, y), after);
            canvas.set(x, y, after);
            changed.include(x, y);
        }
        landings.forget(changed);
    }

    #[test]
    fn a_resurvey_matches_a_fresh_survey() {
        for (size, seed) in [
            (MapSize::Small, 3),
            (MapSize::Medium, 9),
            (MapSize::Large, 5),
        ] {
            let (mut canvas, terrain) = dug(size, seed);
            let mut landings = Landings::new(canvas.cells.len());
            let mut walk = Walk::survey_with(&canvas, &terrain, &mut landings);
            let mut rng = Rng::new(seed);
            for _ in 0..HOLES {
                let left = rng.range_i32(0, canvas.width() - HOLE_WIDTH);
                let top = rng.range_i32(terrain.surface_at(left), canvas.height() - HOLE_HEIGHT);
                let filled: Vec<(Cell, Material)> = (left..left + HOLE_WIDTH)
                    .flat_map(|x| (top..top + HOLE_HEIGHT).map(move |y| (x, y)))
                    .map(|(x, y)| ((x, y), canvas.get(x, y)))
                    .filter(|&(_, material)| matches!(material, Material::Dirt | Material::Rock))
                    .collect();
                let emptied: Vec<(Cell, Material)> = filled
                    .iter()
                    .map(|&(cell, _)| (cell, Material::Empty))
                    .collect();
                for cells in [&emptied, &filled] {
                    change(&mut canvas, &mut walk, &mut landings, cells);
                    walk = walk.resurvey(&canvas, &terrain, &mut landings);
                    assert_matches_a_fresh_survey(&walk, &canvas, &terrain);
                }
            }
        }
    }

    #[test]
    fn lava_counts_the_same_in_updates_and_surveys() {
        let (mut canvas, terrain) = dug(MapSize::Small, 3);
        let mut landings = Landings::new(canvas.cells.len());
        let mut walk = Walk::survey_with(&canvas, &terrain, &mut landings);
        let middle = (canvas.width() / 2, canvas.height() / 2);
        let pool: Vec<Cell> = (middle.0..middle.0 + HOLE_WIDTH)
            .flat_map(|x| (middle.1..middle.1 + HOLE_HEIGHT).map(move |y| (x, y)))
            .collect();
        for material in [
            Material::Empty,
            Material::Lava,
            Material::Empty,
            Material::Lava,
            Material::Rock,
            Material::Lava,
            Material::Empty,
        ] {
            let cells: Vec<(Cell, Material)> = pool.iter().map(|&cell| (cell, material)).collect();
            change(&mut canvas, &mut walk, &mut landings, &cells);
            let fresh = Walk::survey(&canvas, &terrain);
            assert!(walk.blocked == fresh.blocked, "{material:?}");
        }
    }

    #[test]
    fn untouched_landings_are_kept() {
        let (canvas, terrain) = dug(MapSize::Small, 3);
        let mut landings = Landings::new(canvas.cells.len());
        let walk = Walk::survey_with(&canvas, &terrain, &mut landings);
        let known = |landings: &Landings| {
            (0..canvas.cells.len())
                .filter(|&from| landings.get(from).is_some())
                .count()
        };
        let before = known(&landings);
        assert!(before > 0);
        landings.forget(IRect::new(-90, -90, -80, -80));
        assert_eq!(known(&landings), before);
        let (x, y) = walk.starts[0];
        let from = walk.index((x, y));
        assert!(landings.get(from).is_some());
        landings.forget(IRect::new(x, y + 1, x, y + 1));
        assert!(landings.get(from).is_none());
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
