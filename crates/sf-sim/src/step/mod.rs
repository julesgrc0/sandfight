mod gas;
mod liquid;
mod powder;
mod reaction;

use crate::material::EMPTY_ONLY;
use crate::{CHUNK_SIZE, Cell, Material, MaterialKind, SPECK_SIZE, StepStats, World};
use sf_core::{IRect, hash32};
use sf_profile::Name;

pub(crate) const STEP_FLAGS: u8 = Cell::FLAG_MOVED | Cell::FLAG_CLOCK;

struct Tick {
    clock: u8,
    key: u32,
}

impl Tick {
    fn new(number: u64, seed: u64) -> Tick {
        let mixed = number ^ seed;
        Tick {
            clock: if number & 1 == 0 { 0 } else { Cell::FLAG_CLOCK },
            key: (mixed ^ (mixed >> 32)) as u32,
        }
    }

    fn left_to_right(&self) -> bool {
        self.clock == 0
    }

    fn moved_this_tick(&self, cell: Cell) -> bool {
        cell.flags & STEP_FLAGS == Cell::FLAG_MOVED | self.clock
    }

    fn stamp_moved(&self, cell: Cell) -> Cell {
        Cell {
            flags: (cell.flags & !STEP_FLAGS) | Cell::FLAG_MOVED | self.clock,
            ..cell
        }
    }

    fn hash(&self, x: i32, y: i32) -> u32 {
        hash32(x as u32, y as u32, self.key)
    }

    fn side(&self, x: i32, y: i32, mask: u32) -> i32 {
        if self.hash(x, y) & mask == 0 { -1 } else { 1 }
    }

    fn dice(&self, x: i32, y: i32) -> Dice {
        Dice {
            seed: self.hash(x, y),
            key: self.key,
            rolls: 0,
        }
    }

    fn spawn(&self, mat: Material, x: i32, y: i32) -> Cell {
        Cell::spawn(mat, x, y, u64::from(self.key))
    }
}

struct Dice {
    seed: u32,
    key: u32,
    rolls: u32,
}

impl Dice {
    fn chance(&mut self, numerator: u32, denominator: u32) -> bool {
        self.rolls += 1;
        hash32(self.seed, self.rolls, self.key) % denominator < numerator
    }
}

fn at_rest(cell: Cell) -> bool {
    cell.mat.is_idle() && cell.flags & (Cell::FLAG_MOVED | Cell::FLAG_FALLING) == 0
}

fn age(cell: Cell) -> Option<Cell> {
    match cell.life.saturating_sub(1) {
        0 => None,
        life => Some(Cell { life, ..cell }),
    }
}

impl World {
    pub fn step(&mut self) {
        let _world = sf_profile::span(Name::World);
        let tick = Tick::new(self.tick, self.seed);
        self.chunks.begin_tick();
        self.stats = StepStats::default();
        for y in (0..self.height).rev() {
            if self.chunks.is_row_awake(y) {
                self.step_row(y, &tick);
            }
        }
        self.stats.active_chunks = self.chunks.scanned() as u32;
        self.step_particles();
        self.apply_pending_explosions();
        self.tick = self.tick.wrapping_add(1);
        sf_profile::counter(Name::ActiveChunks, self.stats.active_chunks);
        sf_profile::counter(Name::VisitedCells, self.stats.visited_cells);
        sf_profile::counter(Name::MovedCells, self.stats.moved_cells);
    }

    fn step_row(&mut self, y: i32, tick: &Tick) {
        let row = y / CHUNK_SIZE;
        let columns = self.chunks.columns();
        if tick.left_to_right() {
            for column in 0..columns {
                self.scan_rightward(column, row, y, tick);
            }
        } else {
            for column in (0..columns).rev() {
                self.scan_leftward(column, row, y, tick);
            }
        }
    }

    fn scan_rightward(&mut self, column: i32, row: i32, y: i32, tick: &Tick) {
        let slot = self.chunks.slot(column, row);
        let dirty = self.chunks.dirty_at(slot);
        if y < dirty.min_y || y > dirty.max_y {
            return;
        }
        let start = self.index(0, y);
        let mut last = dirty.max_x;
        let mut x = dirty.min_x;
        while x <= last {
            if at_rest(self.cells[start + x as usize]) {
                x += 1;
                continue;
            }
            self.visit(x, y, tick);
            last = self.chunks.dirty_at(slot).max_x;
            x += 1;
        }
        self.stats.visited_cells += (x - dirty.min_x) as u32;
    }

    fn scan_leftward(&mut self, column: i32, row: i32, y: i32, tick: &Tick) {
        let slot = self.chunks.slot(column, row);
        let dirty = self.chunks.dirty_at(slot);
        if y < dirty.min_y || y > dirty.max_y {
            return;
        }
        let start = self.index(0, y);
        let mut first = dirty.min_x;
        let mut x = dirty.max_x;
        while x >= first {
            if at_rest(self.cells[start + x as usize]) {
                x -= 1;
                continue;
            }
            self.visit(x, y, tick);
            first = self.chunks.dirty_at(slot).min_x;
            x -= 1;
        }
        self.stats.visited_cells += (dirty.max_x - x) as u32;
    }

    fn visit(&mut self, x: i32, y: i32, tick: &Tick) {
        let index = self.index(x, y);
        let mut cell = self.cells[index];
        if cell.flags & Cell::FLAG_MOVED != 0 {
            if tick.moved_this_tick(cell) {
                return;
            }
            cell.flags &= !STEP_FLAGS;
            self.cells[index] = cell;
        }
        match cell.mat.kind() {
            MaterialKind::Static if cell.flags & Cell::FLAG_FALLING != 0 => {
                self.update_falling(x, y, cell, tick)
            }
            MaterialKind::Static if cell.mat == Material::Ice => reaction::thaw(self, x, y, tick),
            MaterialKind::Empty | MaterialKind::Static => {}
            MaterialKind::Powder => powder::update(self, x, y, cell, tick),
            MaterialKind::Liquid => liquid::update(self, x, y, cell, tick),
            MaterialKind::Gas => gas::update(self, x, y, cell, tick),
            MaterialKind::Fire => reaction::burn(self, x, y, cell, tick),
        }
    }

    fn update_falling(&mut self, x: i32, y: i32, cell: Cell, tick: &Tick) {
        if !self.fall(x, y, cell.mat, 1, tick) && cell.mat == Material::Ice {
            reaction::thaw(self, x, y, tick);
        }
    }

    fn fall(&mut self, x: i32, y: i32, mover: Material, side_mask: u32, tick: &Tick) -> bool {
        self.drift(x, y, 1, mover.displaced(), side_mask, tick)
    }

    fn rise(&mut self, x: i32, y: i32, side_mask: u32, tick: &Tick) -> bool {
        self.drift(x, y, -1, EMPTY_ONLY, side_mask, tick)
    }

    fn drift(&mut self, x: i32, y: i32, dy: i32, enters: u32, side_mask: u32, tick: &Tick) -> bool {
        let [left, ahead, right] = self.openings(x, y + dy, enters);
        let dx = match (ahead, left, right) {
            (true, _, _) => 0,
            (false, true, true) => tick.side(x, y, side_mask),
            (false, true, false) => -1,
            (false, false, true) => 1,
            (false, false, false) => return false,
        };
        self.move_cell(x, y, x + dx, y + dy, tick);
        true
    }

    fn openings(&self, x: i32, y: i32, enters: u32) -> [bool; 3] {
        if y < 0 || y >= self.height {
            return [false; 3];
        }
        if x > 0 && x + 1 < self.width() {
            let index = self.index(x, y);
            let around = &self.cells[index - 1..index + 2];
            return [
                around[0].mat.within(enters),
                around[1].mat.within(enters),
                around[2].mat.within(enters),
            ];
        }
        [-1, 0, 1].map(|dx| self.material(x + dx, y).within(enters))
    }

    fn flow(&mut self, x: i32, y: i32, side_mask: u32, reach: i32, tick: &Tick) {
        let west = self.empty_run(x, y, -1, reach);
        let east = self.empty_run(x, y, 1, reach);
        let shift = match (west > 0, east > 0) {
            (false, false) => return,
            (true, false) => -west,
            (false, true) => east,
            (true, true) if tick.side(x, y, side_mask) < 0 => -west,
            (true, true) => east,
        };
        self.move_cell(x, y, x + shift, y, tick);
    }

    fn can_fall(&self, x: i32, y: i32, mover: Material) -> bool {
        self.openings(x, y + 1, mover.displaced()).contains(&true)
    }

    fn can_flow(&self, x: i32, y: i32, reach: i32) -> bool {
        self.empty_run(x, y, -1, reach) > 0 || self.empty_run(x, y, 1, reach) > 0
    }

    fn empty_run(&self, x: i32, y: i32, side: i32, reach: i32) -> i32 {
        let index = self.index(x, y);
        let empty = |cell: &&Cell| cell.mat == Material::Empty;
        if side < 0 {
            let room = reach.min(x) as usize;
            let run = self.cells[index - room..index].iter().rev();
            run.take_while(empty).count() as i32
        } else {
            let room = reach.min(self.width() - 1 - x) as usize;
            let run = self.cells[index + 1..index + 1 + room].iter();
            run.take_while(empty).count() as i32
        }
    }

    fn transform(&mut self, x: i32, y: i32, product: Material, tick: &Tick) {
        let cell = if product == Material::Empty {
            Cell::EMPTY
        } else {
            tick.stamp_moved(tick.spawn(product, x, y))
        };
        let old = self.material(x, y);
        self.replace(x, y, cell);
        if old.kind() == MaterialKind::Static && product.kind() != MaterialKind::Static {
            self.loosen_specks(IRect::new(x, y, x, y).expand(SPECK_SIZE as i32));
        }
    }

    fn move_cell(&mut self, x: i32, y: i32, to_x: i32, to_y: i32, tick: &Tick) {
        let from = self.index(x, y);
        let to = self.index(to_x, to_y);
        let displaced = self.cells[to];
        self.cells[to] = tick.stamp_moved(self.cells[from]);
        self.cells[from] = if displaced.mat == Material::Empty {
            Cell::EMPTY
        } else {
            tick.stamp_moved(displaced)
        };
        self.chunks.mark_move(x, y, to_x, to_y);
        self.stats.moved_cells += 1;
    }
}
