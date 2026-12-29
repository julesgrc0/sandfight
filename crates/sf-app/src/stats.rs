use sf_lang::{fill, tr};
use sf_profile::{FRAME_BUDGET_NS, Recent};
use sf_sim::{Material, World};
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

    pub fn frame_ms(&self) -> f32 {
        mean(&self.frame_ms)
    }
}

pub fn battle_lines(fps: f32, frame_ms: f32, sim_ms: f32, grains: usize) -> Vec<String> {
    vec![
        fill(tr("Images/s : {0}"), &[&format_args!("{fps:.0}")]),
        fill(tr("Image : {0} ms"), &[&format_args!("{frame_ms:.2}")]),
        fill(tr("Simulation : {0} ms"), &[&format_args!("{sim_ms:.2}")]),
        fill(tr("Particules : {0}"), &[&grains]),
    ]
}

const BAR_BUDGETS: f32 = 2.0;
const NANOS_PER_MILLI: f64 = 1_000_000.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    pub height: f32,
    pub late: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FrameBars {
    pub bars: Vec<Bar>,
    pub note: Option<[String; 2]>,
}

fn millis(ns: u64) -> String {
    format!("{:.1}", ns as f64 / NANOS_PER_MILLI)
}

pub fn frame_bars(recent: &Recent) -> FrameBars {
    let full = FRAME_BUDGET_NS as f32 * BAR_BUDGETS;
    let bars = recent
        .work_ns
        .iter()
        .map(|&work| Bar {
            height: (work as f32 / full).min(1.0),
            late: work > FRAME_BUDGET_NS,
        })
        .collect();
    let note = recent.late.map(|late| {
        [
            fill(
                tr("Retard : image {0}, {1} ms"),
                &[&late.number, &millis(late.work_ns)],
            ),
            format!("{} {} ms", late.name.entry().key, millis(late.own_ns)),
        ]
    });
    FrameBars { bars, note }
}

#[derive(Clone, Debug, Default)]
pub struct Census {
    counts: [u32; Material::COUNT],
    partial: [u32; Material::COUNT],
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
            self.partial = [0; Material::COUNT];
            self.next_row = 0;
        }
    }

    pub fn counts(&self) -> &[u32; Material::COUNT] {
        &self.counts
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_profile::{LateFrame, Name};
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
    fn battle_lines_list_the_costs() {
        let lines = battle_lines(143.6, 6.5, 0.25, 31);
        assert_eq!(lines[0], "Images/s : 144");
        assert_eq!(lines[1], "Image : 6.50 ms");
        assert_eq!(lines[2], "Simulation : 0.25 ms");
        assert_eq!(lines[3], "Particules : 31");
    }

    #[test]
    fn frame_time_is_the_mean() {
        let mut stats = FrameStats::new();
        stats.push_frame(0.010);
        stats.push_frame(0.020);
        assert!((stats.frame_ms() - 15.0).abs() < 1e-3);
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
    fn late_frames_stand_out_and_tall_bars_are_cut() {
        let recent = Recent {
            work_ns: vec![0, FRAME_BUDGET_NS, FRAME_BUDGET_NS + 1, FRAME_BUDGET_NS * 5],
            late: None,
        };
        let shown = frame_bars(&recent);
        let late: Vec<bool> = shown.bars.iter().map(|bar| bar.late).collect();
        assert_eq!(late, [false, false, true, true]);
        assert_eq!(shown.bars[0].height, 0.0);
        assert!((shown.bars[1].height - 0.5).abs() < 1e-6);
        assert_eq!(shown.bars[3].height, 1.0);
        assert_eq!(shown.note, None);
    }

    #[test]
    fn the_note_names_the_heaviest_item() {
        let recent = Recent {
            work_ns: vec![23_400_000],
            late: Some(LateFrame {
                number: 812,
                work_ns: 23_400_000,
                name: Name::Placement,
                own_ns: 12_060_000,
            }),
        };
        assert_eq!(
            frame_bars(&recent).note,
            Some([
                "Retard : image 812, 23.4 ms".to_string(),
                "simulation.placement 12.1 ms".to_string(),
            ])
        );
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
