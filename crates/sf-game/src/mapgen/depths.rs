use super::caves::{
    self, CAVE_BOX_HEIGHT, CAVE_BOX_WIDTH, COVER_ROWS, Crumbs, Dig, ROOF_CLEARANCE, ROOM_WIDTH,
    Room, Route, WALL_SKIP, Wall,
};
use super::landings::Landings;
use super::walk::{Cell, Walk};
use super::{BEDROCK_ROWS, Canvas, Terrain};
use sf_core::IRect;
use sf_sim::Material;

const REACH: i32 = CAVE_BOX_WIDTH / 2;
const NONE: u32 = u32::MAX;
const OPEN: u32 = 1;
const FLAT_COST: u32 = 2;
const SLOPE_COST: u32 = 3;
const HUNG_COST: u32 = 2;
const PIERCED_COST: u32 = 4;
const ROOM_COST: u32 = 40;
const ROOM_HEIGHTS: [i32; 2] = [20, 14];
const LONGEST: u32 = 900;
const PASSES: usize = 6;
const CHAMBER_FLOOR: i32 = 16;
const HEADINGS: [i32; 2] = [-1, 1];
const LOST_CELLS: usize = 40;

#[derive(Copy, Clone)]
enum Step {
    Start,
    Slope(i32),
    Drop(i32),
    Climb(i32),
}

struct Node {
    x: i32,
    y: i32,
    burden: u32,
    group: u32,
}

struct Ground {
    width: i32,
    height: i32,
    clear: Vec<u8>,
    rock: Vec<u8>,
    nodes: Vec<Node>,
    slots: Vec<u32>,
}

#[derive(Copy, Clone)]
struct State {
    cost: u32,
    source: u32,
    step: Step,
}

struct Sweep {
    heading: i32,
    states: Vec<State>,
}

struct Link {
    cost: u32,
    sweep: usize,
    from: u32,
    to: u32,
    step: Step,
}

fn shut_cells(canvas: &Canvas, terrain: &Terrain, wet: &[bool]) -> Vec<bool> {
    let mut shut: Vec<bool> = wet
        .iter()
        .zip(&canvas.built)
        .map(|(&wet, &built)| wet || built)
        .collect();
    for chamber in &terrain.chambers {
        for x in chamber.left..=chamber.right {
            for y in chamber.top..chamber.bottom - CHAMBER_FLOOR {
                if let Some(index) = canvas.index(x, y) {
                    shut[index] = true;
                }
            }
        }
    }
    shut
}

fn label_voids(terrain: &Terrain, walk: &Walk, (width, height): (i32, i32)) -> Vec<u32> {
    let mut labels = vec![0; (width * height) as usize];
    let mut stack = Vec::new();
    let mut label = OPEN;
    for x in 0..width {
        for y in terrain.surface_at(x) + ROOF_CLEARANCE + 1..height {
            if labels[walk.index((x, y))] != 0 || !walk.is_free((x, y)) {
                continue;
            }
            label += 1;
            labels[walk.index((x, y))] = label;
            stack.push((x, y));
            while let Some((cx, cy)) = stack.pop() {
                for next in [(cx - 1, cy), (cx + 1, cy), (cx, cy - 1), (cx, cy + 1)] {
                    if walk.is_free(next)
                        && next.1 > terrain.surface_at(next.0) + ROOF_CLEARANCE
                        && labels[walk.index(next)] == 0
                    {
                        labels[walk.index(next)] = label;
                        stack.push(next);
                    }
                }
            }
        }
    }
    labels
}

impl Ground {
    fn survey(
        canvas: &Canvas,
        terrain: &Terrain,
        shut: &[bool],
        walk: &Walk,
        labels: &[u32],
    ) -> Ground {
        let (width, height) = (canvas.width(), canvas.height());
        let size = (width * height) as usize;
        let mut ground = Ground {
            width,
            height,
            clear: vec![0; size],
            rock: vec![0; size],
            nodes: Vec::new(),
            slots: vec![NONE; size],
        };
        let mut fresh = vec![0u8; size];
        let mut wide = vec![0; height as usize];
        for x in 0..width {
            let (mut clear, mut rock, mut since) = (0u8, 0u8, u8::MAX);
            for y in (terrain.surface_at(x) + COVER_ROWS).max(1)..height {
                let index = (y * width + x) as usize;
                let material = canvas.cells[index];
                let empty = material == Material::Empty;
                let soft = matches!(material, Material::Dirt | Material::Rock);
                let open = y < height - BEDROCK_ROWS && (empty || soft) && !shut[index];
                let firm = (soft && !canvas.built[index]) || material == Material::Bedrock;
                clear = if open { clear.saturating_add(1) } else { 0 };
                rock = if firm { rock.saturating_add(1) } else { 0 };
                since = if soft && canvas.kept[index] {
                    0
                } else {
                    since.saturating_add(1)
                };
                let slot = ground.at(x, y);
                let above = ground.clear[slot - 1];
                ground.clear[slot] = clear;
                ground.rock[slot] = rock;
                fresh[slot] = since;
                let holds = rock > 0 || (open && empty && !canvas.reserved[index]);
                let run = &mut wide[y as usize - 1];
                *run = if holds && i32::from(above) >= CAVE_BOX_HEIGHT {
                    *run + 1
                } else {
                    0
                };
                if *run < CAVE_BOX_WIDTH {
                    continue;
                }
                let at = (x - REACH, y - 1);
                let mut hung = 0u32;
                let mut pierced = false;
                for column in x - CAVE_BOX_WIDTH + 1..=x {
                    hung += u32::from(ground.rock[ground.at(column, y)] == 0);
                    pierced |= i32::from(fresh[ground.at(column, y - 1)]) < CAVE_BOX_HEIGHT;
                }
                let group = if !walk.stands(canvas, at) {
                    0
                } else if walk.is_safe(at) {
                    OPEN
                } else {
                    labels[walk.index(at)]
                };
                let center = ground.at(at.0, at.1);
                ground.slots[center] = ground.nodes.len() as u32;
                ground.nodes.push(Node {
                    x: at.0,
                    y: at.1,
                    burden: HUNG_COST * hung + PIERCED_COST * u32::from(pierced),
                    group,
                });
            }
        }
        ground
    }

    #[inline(always)]
    fn at(&self, x: i32, y: i32) -> usize {
        (x * self.height + y) as usize
    }

    #[inline(always)]
    fn node(&self, x: i32, y: i32) -> Option<usize> {
        if !(0..self.width).contains(&x) || !(0..self.height).contains(&y) {
            return None;
        }
        let slot = self.slots[self.at(x, y)];
        (slot != NONE).then_some(slot as usize)
    }

    fn cell(&self, slot: u32) -> Cell {
        let node = &self.nodes[slot as usize];
        (node.x, node.y)
    }

    #[inline(always)]
    fn room_fits(&self, from: i32, to: i32, bottom: i32, rows: i32) -> bool {
        let (left, right) = (from.min(to), from.max(to));
        left >= 0
            && right < self.width
            && bottom < self.height - BEDROCK_ROWS
            && self.floor_fits(left, right, bottom, rows)
    }

    #[inline(always)]
    fn floor_fits(&self, left: i32, right: i32, bottom: i32, rows: i32) -> bool {
        for column in left..=right {
            let slot = self.at(column, bottom);
            if i32::from(self.clear[slot]) < rows || self.rock[slot + 1] == 0 {
                return false;
            }
        }
        true
    }

    fn wall_holds(&self, x: i32, bottom: i32, rows: i32) -> bool {
        i32::from(self.rock[self.at(x, bottom)]) >= rows
    }

    fn arrive(&self, node: &Node, sweep: &Sweep) -> State {
        let (x, y, heading) = (node.x, node.y, sweep.heading);
        let mut best = State {
            cost: LONGEST,
            source: NONE,
            step: Step::Start,
        };
        for rise in -1..=1 {
            let Some(from) = self.node(x - heading, y - rise) else {
                continue;
            };
            let state = sweep.states[from];
            let slope = if rise == 0 { FLAT_COST } else { SLOPE_COST };
            let cost = state.cost.saturating_add(slope + node.burden);
            if cost < best.cost {
                best = State {
                    cost,
                    source: state.source,
                    step: Step::Slope(rise),
                };
            }
        }
        let start = x - heading * ROOM_WIDTH;
        for &rows in ROOM_HEIGHTS.iter() {
            let tall = rows + CAVE_BOX_HEIGHT;
            let price = ROOM_COST + rows as u32;
            if let Some(from) = self.node(start, y - rows) {
                let state = sweep.states[from];
                let cost = state.cost.saturating_add(price);
                if cost < best.cost
                    && self.wall_holds(start, y, rows)
                    && self.room_fits(start + heading, x, y, tall)
                {
                    best = State {
                        cost,
                        source: state.source,
                        step: Step::Drop(rows),
                    };
                }
            }
            if let Some(from) = self.node(start, y + rows) {
                let state = sweep.states[from];
                let cost = state.cost.saturating_add(price);
                if cost < best.cost
                    && self.wall_holds(x, y + rows, rows)
                    && self.room_fits(start, x - heading, y + rows, tall)
                {
                    best = State {
                        cost,
                        source: state.source,
                        step: Step::Climb(rows),
                    };
                }
            }
        }
        best
    }

    fn sweep(&self, number: usize, links: &mut Vec<Link>) -> Sweep {
        let heading = HEADINGS[number];
        let mut sweep = Sweep {
            heading,
            states: vec![
                State {
                    cost: NONE,
                    source: NONE,
                    step: Step::Start,
                };
                self.nodes.len()
            ],
        };
        for turn in 0..self.nodes.len() {
            let slot = if heading > 0 {
                turn
            } else {
                self.nodes.len() - 1 - turn
            };
            let node = &self.nodes[slot];
            let best = self.arrive(node, &sweep);
            let known = best.source != NONE;
            if node.group == 0 {
                if known {
                    sweep.states[slot] = best;
                }
                continue;
            }
            if known && self.nodes[best.source as usize].group != node.group {
                links.push(Link {
                    cost: best.cost,
                    sweep: number,
                    from: best.source,
                    to: slot as u32,
                    step: best.step,
                });
            }
            sweep.states[slot] = State {
                cost: 0,
                source: slot as u32,
                step: Step::Start,
            };
        }
        sweep
    }

    fn trace(&self, sweep: &Sweep, link: &Link) -> Route {
        let heading = sweep.heading;
        let (mut x, mut y) = self.cell(link.to);
        let mut step = link.step;
        let mut steps = Vec::new();
        loop {
            match step {
                Step::Start => break,
                Step::Slope(rise) => (x, y) = (x - heading, y - rise),
                Step::Drop(rows) => (x, y) = (x - heading * ROOM_WIDTH, y - rows),
                Step::Climb(rows) => (x, y) = (x - heading * ROOM_WIDTH, y + rows),
            }
            steps.push(step);
            step = sweep.states[self.slots[self.at(x, y)] as usize].step;
        }
        steps.reverse();
        route((x, y), heading, &steps)
    }
}

fn room(from: i32, to: i32, top: i32, bottom: i32) -> Room {
    Room {
        left: from.min(to),
        right: from.max(to),
        top: top - CAVE_BOX_HEIGHT + 1,
        bottom,
    }
}

fn route(from: Cell, heading: i32, steps: &[Step]) -> Route {
    let mut route = Route {
        points: vec![from],
        skip: vec![false],
        rooms: Vec::new(),
        walls: Vec::new(),
        stepped: true,
    };
    let (mut x, mut y) = from;
    for &step in steps {
        let far = x + heading * ROOM_WIDTH;
        match step {
            Step::Start => {}
            Step::Slope(rise) => {
                (x, y) = (x + heading, y + rise);
                route.add((x, y), false);
            }
            Step::Drop(rows) => {
                for column in 1..=ROOM_WIDTH {
                    let skip = column as usize <= WALL_SKIP;
                    route.add((x + heading * column, y + rows), skip);
                }
                route.rooms.push(room(x + heading, far, y, y + rows));
                route.walls.push(Wall {
                    x,
                    top: y + 1,
                    bottom: y + rows,
                });
                (x, y) = (far, y + rows);
            }
            Step::Climb(rows) => {
                for column in 1..ROOM_WIDTH {
                    let skip = column >= ROOM_WIDTH - WALL_SKIP as i32;
                    route.add((x + heading * column, y), skip);
                }
                route.add((far, y - rows), false);
                route.rooms.push(room(x, far - heading, y - rows, y));
                route.walls.push(Wall {
                    x: far,
                    top: y - rows + 1,
                    bottom: y,
                });
                (x, y) = (far, y - rows);
            }
        }
    }
    route
}

struct Linker<'a> {
    canvas: &'a mut Canvas,
    terrain: &'a mut Terrain,
    wet: Vec<bool>,
    shut: Vec<bool>,
    labels: Vec<u32>,
    walk: Walk,
    landings: Landings,
    crumbs: Crumbs,
    careful: bool,
}

impl Linker<'_> {
    fn dig(&mut self, route: &Route, near: Cell, target: u32) -> bool {
        let (mut dug, intact) = caves::dig_route(self.canvas, self.terrain, &self.wet, route, 0);
        if !intact
            || !self
                .crumbs
                .drop_around(self.canvas, &mut dug, !self.careful)
        {
            caves::undo(self.canvas, &dug);
            return false;
        }
        let known = if self.careful { self.walk.reach() } else { 0 };
        self.replay(&dug, true);
        let progress = self.walk.extend(self.canvas, &[near], &mut self.landings);
        let mut linked = progress
            .safe
            .iter()
            .any(|&index| self.labels[index] == target);
        if linked && self.careful {
            let walk = self
                .walk
                .resurvey(self.canvas, self.terrain, &mut self.landings);
            linked = walk.reach() > known.max(self.walk.reach().saturating_sub(LOST_CELLS));
            if linked {
                self.walk = walk;
            }
        }
        if linked {
            self.terrain.routes.push(dug.into_centers());
            return true;
        }
        self.walk.forget(&progress);
        self.replay(&dug, false);
        caves::undo(self.canvas, &dug);
        false
    }

    fn replay(&mut self, dug: &Dig, forward: bool) {
        let mut area = IRect::EMPTY;
        for (cell, before) in dug.changes() {
            area.include(cell.0, cell.1);
            let after = self.canvas.get(cell.0, cell.1);
            let (from, to) = if forward {
                (before, after)
            } else {
                (after, before)
            };
            self.walk.update(cell, from, to);
        }
        self.landings.forget(area);
    }

    fn pass(&mut self) -> bool {
        let ground = Ground::survey(
            self.canvas,
            self.terrain,
            &self.shut,
            &self.walk,
            &self.labels,
        );
        let mut links = Vec::new();
        let sweeps = [0, 1].map(|number| ground.sweep(number, &mut links));
        sf_core::sort_by_rank(&mut links, |link| {
            [
                i64::from(link.cost),
                link.sweep as i64,
                i64::from(link.from),
                i64::from(link.to),
            ]
        });
        let mut joined = false;
        let mut at = 0;
        while at < links.len() {
            let link = &links[at];
            let (start, end) = (ground.cell(link.from), ground.cell(link.to));
            let (near, far) = match (self.walk.is_safe(start), self.walk.is_safe(end)) {
                (true, false) => (start, end),
                (false, true) => (end, start),
                (true, true) => {
                    links.remove(at);
                    continue;
                }
                (false, false) => {
                    at += 1;
                    continue;
                }
            };
            let target = self.labels[self.walk.index(far)];
            let route = ground.trace(&sweeps[link.sweep], link);
            links.remove(at);
            if self.dig(&route, near, target) {
                joined = true;
                at = 0;
            }
        }
        joined
    }
}

struct Snapshot {
    cells: Vec<Material>,
    reserved: Vec<bool>,
    kept: Vec<bool>,
    routes: usize,
    reach: usize,
}

impl Snapshot {
    fn take(canvas: &Canvas, terrain: &Terrain, walk: &Walk) -> Snapshot {
        Snapshot {
            cells: canvas.cells.clone(),
            reserved: canvas.reserved.clone(),
            kept: canvas.kept.clone(),
            routes: terrain.routes.len(),
            reach: walk.reach(),
        }
    }

    fn restore(&self, canvas: &mut Canvas, terrain: &mut Terrain) {
        canvas.cells.clone_from(&self.cells);
        canvas.reserved.clone_from(&self.reserved);
        canvas.kept.clone_from(&self.kept);
        terrain.routes.truncate(self.routes);
    }
}

pub(super) fn link(canvas: &mut Canvas, terrain: &mut Terrain) -> Walk {
    let wet = caves::wet_mask(canvas);
    let shut = shut_cells(canvas, terrain, &wet);
    let mut crumbs = Crumbs::new(canvas);
    crumbs.drop_all(canvas);
    let mut landings = Landings::new(canvas.cells.len());
    let walk = Walk::survey_with(canvas, terrain, &mut landings);
    let labels = label_voids(terrain, &walk, (canvas.width(), canvas.height()));
    let mut best = Snapshot::take(canvas, terrain, &walk);
    let mut linker = Linker {
        canvas,
        terrain,
        wet,
        shut,
        labels,
        walk,
        landings,
        crumbs,
        careful: false,
    };
    for _ in 0..PASSES {
        if !linker.pass() {
            if linker.careful {
                break;
            }
            linker.careful = true;
            continue;
        }
        linker.walk = linker
            .walk
            .resurvey(linker.canvas, linker.terrain, &mut linker.landings);
        if linker.walk.reach() >= best.reach {
            best = Snapshot::take(linker.canvas, linker.terrain, &linker.walk);
            continue;
        }
        best.restore(linker.canvas, linker.terrain);
        linker.landings.clear();
        linker.walk = Walk::survey_with(linker.canvas, linker.terrain, &mut linker.landings);
        if linker.careful {
            break;
        }
        linker.careful = true;
    }
    linker.walk
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MapSize;
    use crate::mapgen::caves::level_floors;
    use crate::mapgen::caves::tests::linkable;

    #[test]
    fn the_linked_walk_is_exact() {
        for (size, seeds) in [
            (MapSize::Small, [0, 3, 14]),
            (MapSize::Medium, [0, 4, 28]),
            (MapSize::Large, [0, 3, 19]),
            (MapSize::Huge, [0, 14, 22]),
        ] {
            for seed in seeds {
                let (mut canvas, mut terrain, _) = linkable(size, seed);
                level_floors(&mut canvas, &terrain);
                let walk = link(&mut canvas, &mut terrain);
                let fresh = Walk::survey(&canvas, &terrain);
                assert!(walk.reached == fresh.reached, "{size:?} {seed}");
                assert!(walk.safe == fresh.safe, "{size:?} {seed}");
                assert!(walk.blocked == fresh.blocked, "{size:?} {seed}");
            }
        }
    }
}
