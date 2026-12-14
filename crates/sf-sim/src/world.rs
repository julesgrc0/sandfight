use crate::chunk::ChunkGrid;
use crate::step::STEP_FLAGS;
use crate::{Cell, Material, SimEvent};
use sf_core::{IRect, StateHasher};

const OUT_OF_BOUNDS: Cell = Cell {
    mat: Material::Bedrock,
    ..Cell::EMPTY
};

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct StepStats {
    pub active_chunks: u32,
    pub visited_cells: u32,
    pub moved_cells: u32,
}

#[derive(Clone)]
pub struct World {
    width: i32,
    pub(crate) height: i32,
    pub(crate) seed: u64,
    pub(crate) tick: u64,
    pub(crate) cells: Vec<Cell>,
    pub(crate) chunks: ChunkGrid,
    events: Vec<SimEvent>,
    pub(crate) stats: StepStats,
}

impl World {
    pub fn new(width: i32, height: i32, seed: u64) -> World {
        let width = width.max(1);
        let height = height.max(1);
        World {
            width,
            height,
            seed,
            tick: 0,
            cells: vec![Cell::EMPTY; width as usize * height as usize],
            chunks: ChunkGrid::new(width, height),
            events: Vec::new(),
            stats: StepStats::default(),
        }
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }

    pub fn bounds(&self) -> IRect {
        IRect::from_pos_size(0, 0, self.width, self.height)
    }

    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.width && y < self.height
    }

    pub fn get(&self, x: i32, y: i32) -> Cell {
        if self.in_bounds(x, y) {
            self.cells[self.index(x, y)]
        } else {
            OUT_OF_BOUNDS
        }
    }

    pub fn material(&self, x: i32, y: i32) -> Material {
        self.get(x, y).mat
    }

    pub fn set(&mut self, x: i32, y: i32, cell: Cell) {
        if self.in_bounds(x, y) {
            let flags = cell.flags & !STEP_FLAGS;
            self.replace(x, y, Cell { flags, ..cell });
        }
    }

    pub fn place(&mut self, x: i32, y: i32, mat: Material) {
        let cell = if mat == Material::Empty {
            Cell::EMPTY
        } else {
            Cell::spawn(mat, x, y, self.seed)
        };
        self.set(x, y, cell);
    }

    pub fn wake_all(&mut self) {
        self.wake_rect(self.bounds());
    }

    pub fn wake_rect(&mut self, rect: IRect) {
        self.chunks.mark(rect);
    }

    pub fn active_chunks(&self) -> usize {
        self.chunks.pending()
    }

    pub fn is_settled(&self) -> bool {
        self.active_chunks() == 0
    }

    pub fn count(&self, mat: Material) -> usize {
        self.cells.iter().filter(|cell| cell.mat == mat).count()
    }

    pub fn checksum(&self) -> u64 {
        let mut hasher = StateHasher::new();
        hasher.write_i32(self.width);
        hasher.write_i32(self.height);
        hasher.write_u64(self.seed);
        hasher.write_u64(self.tick);
        for cell in &self.cells {
            hasher.write_bytes(&[cell.mat as u8, cell.shade, cell.life, cell.flags]);
        }
        hasher.finish()
    }

    pub fn drain_events(&mut self) -> Vec<SimEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn last_stats(&self) -> StepStats {
        self.stats
    }

    pub(crate) fn index(&self, x: i32, y: i32) -> usize {
        y as usize * self.width as usize + x as usize
    }

    fn replace(&mut self, x: i32, y: i32, cell: Cell) {
        let index = self.index(x, y);
        if self.cells[index] != cell {
            self.cells[index] = cell;
            self.mark_around(x, y);
        }
    }

    pub(crate) fn mark_around(&mut self, x: i32, y: i32) {
        self.chunks.mark(IRect::new(x - 1, y - 1, x + 1, y + 1));
    }
}
