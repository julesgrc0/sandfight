use sf_sim::World;
use std::collections::VecDeque;

pub const HISTORY: usize = 120;
pub const CENSUS_ROWS_PER_FRAME: i32 = 64;

#[derive(Clone, Debug, Default)]
pub struct FrameStats {
    frame_ms: VecDeque<f32>,
    sim_ms: VecDeque<f32>,
}

fn push_bounded(queue: &mut VecDeque<f32>, value: f32) {
    if queue.len() == HISTORY {
        queue.pop_front();
    }
    queue.push_back(value);
}

fn mean(queue: &VecDeque<f32>) -> f32 {
    if queue.is_empty() {
        0.0
    } else {
        queue.iter().sum::<f32>() / queue.len() as f32
    }
}

impl FrameStats {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_frame(&mut self, seconds: f32) {
        push_bounded(&mut self.frame_ms, seconds * 1000.0);
    }

    pub fn push_sim(&mut self, ms_per_tick: f32) {
        push_bounded(&mut self.sim_ms, ms_per_tick);
    }

    pub fn fps(&self) -> f32 {
        let average = mean(&self.frame_ms);
        if average == 0.0 {
            0.0
        } else {
            1000.0 / average
        }
    }

    pub fn sim_ms(&self) -> f32 {
        mean(&self.sim_ms)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Census {
    counts: [u32; 17],
    partial: [u32; 17],
    next_row: i32,
}

impl Census {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn advance(&mut self, world: &World) {
        let end = (self.next_row + CENSUS_ROWS_PER_FRAME).min(world.height());
        for y in self.next_row..end {
            for x in 0..world.width() {
                self.partial[world.material(x, y) as usize] += 1;
            }
        }
        self.next_row = end;
        if self.next_row >= world.height() {
            self.counts = self.partial;
            self.partial = [0; 17];
            self.next_row = 0;
        }
    }

    pub fn counts(&self) -> &[u32; 17] {
        &self.counts
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_sim::Material;
    use sf_sim::scenes::busy_scene;

    #[test]
    fn fps_of_steady_frames() {
        let mut stats = FrameStats::new();
        for _ in 0..120 {
            stats.push_frame(1.0 / 60.0);
        }
        assert!((stats.fps() - 60.0).abs() < 0.01);
    }

    #[test]
    fn history_is_bounded() {
        let mut stats = FrameStats::new();
        for i in 0..300 {
            stats.push_frame(0.016);
            stats.push_sim(i as f32);
        }
        assert_eq!(stats.frame_ms.len(), HISTORY);
        assert_eq!(stats.sim_ms.len(), HISTORY);
    }

    #[test]
    fn empty_stats_are_zero() {
        let stats = FrameStats::new();
        assert_eq!(stats.fps(), 0.0);
        assert_eq!(stats.sim_ms(), 0.0);
    }

    #[test]
    fn census_matches_full_count() {
        let world = busy_scene(7);
        let mut census = Census::new();
        for _ in 0..5 {
            census.advance(&world);
        }
        for material in Material::ALL {
            assert_eq!(
                census.counts()[material as usize] as usize,
                world.count(material)
            );
        }
    }

    #[test]
    fn census_waits_for_a_full_pass() {
        let world = busy_scene(7);
        let mut census = Census::new();
        for _ in 0..4 {
            census.advance(&world);
        }
        assert!(census.counts().iter().all(|&n| n == 0));
    }
}
