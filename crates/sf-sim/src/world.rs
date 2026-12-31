use crate::chunk::ChunkGrid;
use crate::particle::Particle;
use crate::step::STEP_FLAGS;
use crate::{Cell, Material, MaterialKind, SimEvent};
use sf_core::{IRect, StateHasher};
use sf_profile::Name;
use std::collections::VecDeque;

const OUT_OF_BOUNDS: Cell = Cell {
    mat: Material::Bedrock,
    ..Cell::EMPTY
};
const EXPLOSIONS_PER_TICK: usize = 64;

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
    pub(crate) pending_explosions: VecDeque<SimEvent>,
    pub(crate) particles: Vec<Particle>,
    pub(crate) events: Vec<SimEvent>,
    pub(crate) bodies: Vec<(i32, i32)>,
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
            pending_explosions: VecDeque::new(),
            particles: Vec::new(),
            events: Vec::new(),
            bodies: Vec::new(),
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

    pub fn active_chunk_areas(&self) -> Vec<IRect> {
        self.chunks.pending_areas()
    }

    pub fn is_settled(&self) -> bool {
        self.active_chunks() == 0 && self.pending_explosions.is_empty() && self.particles.is_empty()
    }

    pub fn liquids_at_rest(&self) -> bool {
        self.pending_explosions.is_empty()
            && !self.chunks.pending_areas().iter().any(|area| {
                (area.min_y..=area.max_y).any(|y| {
                    (area.min_x..=area.max_x)
                        .any(|x| self.material(x, y).kind() == MaterialKind::Liquid)
                })
            })
    }

    pub fn count(&self, mat: Material) -> usize {
        self.cells.iter().filter(|cell| cell.mat == mat).count()
    }

    pub fn checksum(&self) -> u64 {
        let _checksum = sf_profile::span(Name::Checksum);
        sf_profile::counter(Name::HashedCells, self.cells.len() as u32);
        let mut hasher = StateHasher::new();
        hasher.write_i32(self.width);
        hasher.write_i32(self.height);
        hasher.write_u64(self.seed);
        hasher.write_u64(self.tick);
        let word =
            |cell: &Cell| u32::from_le_bytes([cell.mat as u8, cell.shade, cell.life, cell.flags]);
        let (pairs, rest) = self.cells.as_chunks::<2>();
        for [first, second] in pairs {
            hasher.write_u64(u64::from(word(first)) | u64::from(word(second)) << 32);
        }
        for cell in rest {
            hasher.write_u32(word(cell));
        }
        hasher.write_u64(self.pending_explosions.len() as u64);
        for &SimEvent::Explosion { x, y, radius } in &self.pending_explosions {
            hasher.write_i32(x);
            hasher.write_i32(y);
            hasher.write_i32(radius);
        }
        hasher.write_u64(self.particles.len() as u64);
        for particle in &self.particles {
            hasher.write_i32(particle.x.raw());
            hasher.write_i32(particle.y.raw());
            hasher.write_i32(particle.vx.raw());
            hasher.write_i32(particle.vy.raw());
            hasher.write_u8(particle.mat as u8);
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

    pub(crate) fn queue_explosion(&mut self, x: i32, y: i32, radius: i32) {
        let explosion = SimEvent::Explosion { x, y, radius };
        if !self.pending_explosions.contains(&explosion) {
            self.pending_explosions.push_back(explosion);
        }
    }

    pub(crate) fn apply_pending_explosions(&mut self) {
        let count = self.pending_explosions.len().min(EXPLOSIONS_PER_TICK);
        let due: Vec<SimEvent> = self.pending_explosions.drain(..count).collect();
        for SimEvent::Explosion { x, y, radius } in due {
            self.explode(x, y, radius);
        }
    }

    pub(crate) fn replace(&mut self, x: i32, y: i32, cell: Cell) {
        debug_assert!(self.in_bounds(x, y));
        let index = self.index(x, y);
        let old = self.cells[index];
        if old != cell {
            self.cells[index] = cell;
            if !old.mat.is_see_through() || !cell.mat.is_see_through() {
                self.chunks.mark_render(x, y);
            }
            self.mark_around(x, y);
        }
    }

    pub(crate) fn mark_around(&mut self, x: i32, y: i32) {
        self.chunks.mark(IRect::new(x - 1, y - 1, x + 1, y + 1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_chunk_areas_cover_the_woken_chunks() {
        let mut world = World::new(200, 130, 3);
        assert!(world.active_chunk_areas().is_empty());
        world.wake_rect(IRect::from_pos_size(70, 70, 2, 2));
        let areas = world.active_chunk_areas();
        assert_eq!(areas.len(), world.active_chunks());
        assert_eq!(areas, vec![IRect::from_pos_size(64, 64, 64, 64)]);
    }

    #[test]
    fn pending_explosions_keep_the_world_unsettled() {
        let mut world = World::new(16, 16, 3);
        world.queue_explosion(4, 5, 4);
        assert_eq!(world.active_chunks(), 0);
        assert!(!world.is_settled());
        world.step();
        assert!(world.is_settled());
        assert_eq!(
            world.drain_events(),
            vec![SimEvent::Explosion {
                x: 4,
                y: 5,
                radius: 4
            }]
        );
    }

    #[test]
    fn checksum_covers_pending_explosions() {
        let quiet = World::new(16, 16, 3);
        let mut first = quiet.clone();
        let mut second = quiet.clone();
        first.queue_explosion(4, 5, 4);
        second.queue_explosion(5, 4, 4);
        assert_ne!(first.checksum(), quiet.checksum());
        assert_ne!(first.checksum(), second.checksum());
    }

    #[test]
    fn checksum_reads_every_cell_of_an_odd_world() {
        let mut world = World::new(3, 3, 7);
        for (x, y) in [(0, 0), (1, 1), (2, 2)] {
            world.place(x, y, Material::Rock);
        }
        let mut reference = StateHasher::new();
        reference.write_i32(3);
        reference.write_i32(3);
        reference.write_u64(7);
        reference.write_u64(world.tick());
        for cell in &world.cells {
            for byte in [cell.mat as u8, cell.shade, cell.life, cell.flags] {
                reference.write_u8(byte);
            }
        }
        reference.write_u64(0);
        reference.write_u64(0);
        assert_eq!(world.checksum(), reference.finish());
    }
}
