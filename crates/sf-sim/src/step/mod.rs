use crate::{CHUNK_SIZE, Cell, StepStats, World};

pub(crate) const STEP_FLAGS: u8 = Cell::FLAG_MOVED | Cell::FLAG_CLOCK;

struct Tick {
    clock: u8,
}

impl Tick {
    fn new(number: u64) -> Tick {
        let clock = if number & 1 == 0 { 0 } else { Cell::FLAG_CLOCK };
        Tick { clock }
    }

    fn left_to_right(&self) -> bool {
        self.clock == 0
    }

    fn moved_this_tick(&self, cell: Cell) -> bool {
        cell.flags & STEP_FLAGS == Cell::FLAG_MOVED | self.clock
    }
}

impl World {
    pub fn step(&mut self) {
        let tick = Tick::new(self.tick);
        self.stats = StepStats {
            active_chunks: self.chunks.begin_tick(),
            ..StepStats::default()
        };
        for y in (0..self.height).rev() {
            self.step_row(y, &tick);
        }
        self.tick = self.tick.wrapping_add(1);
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
        let dirty = self.chunks.dirty(column, row);
        if !(dirty.min_y..=dirty.max_y).contains(&y) {
            return;
        }
        let mut x = dirty.min_x;
        while x <= self.chunks.dirty(column, row).max_x {
            self.visit(x, y, tick);
            x += 1;
        }
    }

    fn scan_leftward(&mut self, column: i32, row: i32, y: i32, tick: &Tick) {
        let dirty = self.chunks.dirty(column, row);
        if !(dirty.min_y..=dirty.max_y).contains(&y) {
            return;
        }
        let mut x = dirty.max_x;
        while x >= self.chunks.dirty(column, row).min_x {
            self.visit(x, y, tick);
            x -= 1;
        }
    }

    fn visit(&mut self, x: i32, y: i32, tick: &Tick) {
        self.stats.visited_cells += 1;
        let index = self.index(x, y);
        let cell = self.cells[index];
        if cell.flags & Cell::FLAG_MOVED != 0 && !tick.moved_this_tick(cell) {
            self.cells[index].flags &= !STEP_FLAGS;
        }
    }
}
