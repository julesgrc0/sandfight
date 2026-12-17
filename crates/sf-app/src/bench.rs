use crate::bench_checks::DurationCheck;
use crate::draw_stats::{Category, DrawStats};
use serde::Serialize;
use std::collections::BTreeMap;

pub const DEFAULT_SECONDS: f32 = 20.0;
pub const WARMUP_SECONDS: f32 = 1.0;
pub const CHECKSUM_TICK: u64 = 600;
pub const BENCH_SEED: u64 = 7;
pub const JUMP_FACTOR: f32 = 3.0;
pub const MIN_JUMP_PIXELS: f32 = 4.0;
pub const REPORT_FILE: &str = "bench-graphics.json";
const FLAG: &str = "--bench-graphics";

pub fn parse_seconds(arguments: &[String]) -> Option<f32> {
    let position = arguments.iter().position(|argument| argument == FLAG)?;
    let seconds = arguments
        .get(position + 1)
        .and_then(|value| value.parse::<f32>().ok())
        .filter(|value| value.is_finite() && *value > 0.0);
    Some(seconds.unwrap_or(DEFAULT_SECONDS))
}

pub fn mean(values: &[f32]) -> f32 {
    if values.is_empty() {
        0.0
    } else {
        values.iter().sum::<f32>() / values.len() as f32
    }
}

fn sorted(values: &[f32]) -> Vec<f32> {
    let mut copy = values.to_vec();
    copy.sort_by(f32::total_cmp);
    copy
}

pub fn percentile(values: &[f32], fraction: f32) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    let ordered = sorted(values);
    let rank = (fraction.clamp(0.0, 1.0) * ordered.len() as f32).ceil() as usize;
    ordered[rank.clamp(1, ordered.len()) - 1]
}

pub fn maximum(values: &[f32]) -> f32 {
    values.iter().copied().fold(0.0, f32::max)
}

pub fn median(values: &[f32]) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    sorted(values)[values.len() / 2]
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct CameraSmoothness {
    pub max_step_px: f32,
    pub median_step_px: f32,
    pub jumps: usize,
}

#[derive(Clone, Debug, Default)]
pub struct CameraTrack {
    last: Option<(f32, f32)>,
    steps: Vec<f32>,
    speeds: Vec<f32>,
}

impl CameraTrack {
    pub fn push(&mut self, center_px: (f32, f32), seconds: f32) {
        if let Some(last) = self.last {
            let step = (center_px.0 - last.0).hypot(center_px.1 - last.1);
            self.steps.push(step);
            self.speeds.push(step / seconds.max(f32::EPSILON));
        }
        self.last = Some(center_px);
    }

    pub fn summary(&self) -> CameraSmoothness {
        let limit = median(&self.speeds) * JUMP_FACTOR;
        CameraSmoothness {
            max_step_px: maximum(&self.steps),
            median_step_px: median(&self.steps),
            jumps: self
                .steps
                .iter()
                .zip(&self.speeds)
                .filter(|(step, speed)| **step > MIN_JUMP_PIXELS && **speed > limit)
                .count(),
        }
    }
}

pub fn measures_scenery(probe_active: bool) -> bool {
    cfg!(not(target_os = "emscripten")) && probe_active
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameSample {
    pub seconds: f32,
    pub sim_ms: Option<f32>,
    pub upload_ms: f32,
    pub scenery_ms: f32,
    pub particles: usize,
    pub camera_px: (f32, f32),
    pub draw: DrawStats,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct DrawSummary {
    pub calls_mean: f32,
    pub calls_max: u32,
    pub texture_switches_mean: f32,
    pub texture_switches_max: u32,
    pub estimated_flushes_mean: f32,
    pub estimated_flushes_max: u32,
    pub calls_by_category: BTreeMap<&'static str, f32>,
}

pub fn summarize_draws(draws: &[DrawStats]) -> DrawSummary {
    let average = |read: &dyn Fn(&DrawStats) -> u32| -> f32 {
        if draws.is_empty() {
            0.0
        } else {
            draws.iter().map(|draw| read(draw) as f32).sum::<f32>() / draws.len() as f32
        }
    };
    let peak = |read: &dyn Fn(&DrawStats) -> u32| draws.iter().map(read).max().unwrap_or(0);
    DrawSummary {
        calls_mean: average(&DrawStats::total_calls),
        calls_max: peak(&DrawStats::total_calls),
        texture_switches_mean: average(&DrawStats::texture_switches),
        texture_switches_max: peak(&DrawStats::texture_switches),
        estimated_flushes_mean: average(&DrawStats::estimated_flushes),
        estimated_flushes_max: peak(&DrawStats::estimated_flushes),
        calls_by_category: Category::ALL
            .iter()
            .map(|&category| (category.key(), average(&|draw| draw.calls(category))))
            .collect(),
    }
}

#[derive(Clone, Debug)]
pub struct BenchProbe {
    warmup_left: f32,
    elapsed: f32,
    frames: Vec<f32>,
    sim: Vec<f32>,
    upload: Vec<f32>,
    scenery: Vec<f32>,
    max_particles: usize,
    draws: Vec<DrawStats>,
    camera: CameraTrack,
    checksum: Option<u64>,
}

impl BenchProbe {
    pub fn new(warmup_seconds: f32) -> BenchProbe {
        BenchProbe {
            warmup_left: warmup_seconds,
            elapsed: 0.0,
            frames: Vec::new(),
            sim: Vec::new(),
            upload: Vec::new(),
            scenery: Vec::new(),
            max_particles: 0,
            draws: Vec::new(),
            camera: CameraTrack::default(),
            checksum: None,
        }
    }

    pub fn elapsed(&self) -> f32 {
        self.elapsed
    }

    pub fn record(&mut self, sample: FrameSample) {
        if self.warmup_left > 0.0 {
            self.warmup_left -= sample.seconds;
            return;
        }
        self.elapsed += sample.seconds;
        self.frames.push(sample.seconds * 1000.0);
        if let Some(sim_ms) = sample.sim_ms {
            self.sim.push(sim_ms);
        }
        self.upload.push(sample.upload_ms);
        self.scenery.push(sample.scenery_ms);
        self.max_particles = self.max_particles.max(sample.particles);
        self.draws.push(sample.draw);
        self.camera.push(sample.camera_px, sample.seconds);
    }

    pub fn observe_tick(&mut self, tick: u64, checksum: impl FnOnce() -> u64) {
        if tick == CHECKSUM_TICK && self.checksum.is_none() {
            self.checksum = Some(checksum());
        }
    }

    pub fn finish(&self, preset: &str, mode: &str, completed: bool) -> BenchResult {
        let frame_ms = mean(&self.frames);
        BenchResult {
            preset: preset.to_string(),
            mode: mode.to_string(),
            frames: self.frames.len(),
            seconds: self.elapsed,
            fps: if frame_ms > 0.0 {
                1000.0 / frame_ms
            } else {
                0.0
            },
            frame_ms,
            p95_ms: percentile(&self.frames, 0.95),
            p99_ms: percentile(&self.frames, 0.99),
            max_ms: maximum(&self.frames),
            sim_ms_per_tick: mean(&self.sim),
            upload_ms: mean(&self.upload),
            scenery_ms: mean(&self.scenery),
            max_particles: self.max_particles,
            draw_calls: summarize_draws(&self.draws),
            camera: self.camera.summary(),
            checksum: self.checksum,
            completed,
        }
    }
}

#[derive(Clone, Debug)]
pub struct MenuProbe {
    warmup_left: f32,
    elapsed: f32,
    frames: Vec<f32>,
    update: Vec<f32>,
    draw: Vec<f32>,
}

impl MenuProbe {
    pub fn new(warmup_seconds: f32) -> MenuProbe {
        MenuProbe {
            warmup_left: warmup_seconds,
            elapsed: 0.0,
            frames: Vec::new(),
            update: Vec::new(),
            draw: Vec::new(),
        }
    }

    pub fn elapsed(&self) -> f32 {
        self.elapsed
    }

    pub fn record(&mut self, seconds: f32, update_ms: f32, draw_ms: f32) {
        if self.warmup_left > 0.0 {
            self.warmup_left -= seconds;
            return;
        }
        self.elapsed += seconds;
        self.frames.push(seconds * 1000.0);
        self.update.push(update_ms);
        self.draw.push(draw_ms);
    }

    pub fn finish(&self, preset: &str, backdrop: bool, completed: bool) -> MenuResult {
        MenuResult {
            preset: preset.to_string(),
            backdrop,
            frames: self.frames.len(),
            seconds: self.elapsed,
            frame_ms: mean(&self.frames),
            p95_ms: percentile(&self.frames, 0.95),
            p99_ms: percentile(&self.frames, 0.99),
            max_ms: maximum(&self.frames),
            update_ms: mean(&self.update),
            draw_ms: mean(&self.draw),
            completed,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MenuResult {
    pub preset: String,
    pub backdrop: bool,
    pub frames: usize,
    pub seconds: f32,
    pub frame_ms: f32,
    pub p95_ms: f32,
    pub p99_ms: f32,
    pub max_ms: f32,
    pub update_ms: f32,
    pub draw_ms: f32,
    pub completed: bool,
}

impl MenuResult {
    pub fn line(&self) -> String {
        format!(
            "menu {:<10} {:<9} image {:>6.3} ms p95 {:>6.3} p99 {:>6.3} max {:>6.3} update {:>6.3} ms draw {:>6.3} ms images {}",
            self.preset,
            if self.backdrop {
                "avec fond"
            } else {
                "sans fond"
            },
            self.frame_ms,
            self.p95_ms,
            self.p99_ms,
            self.max_ms,
            self.update_ms,
            self.draw_ms,
            self.frames,
        )
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BenchResult {
    pub preset: String,
    pub mode: String,
    pub frames: usize,
    pub seconds: f32,
    pub fps: f32,
    pub frame_ms: f32,
    pub p95_ms: f32,
    pub p99_ms: f32,
    pub max_ms: f32,
    pub sim_ms_per_tick: f32,
    pub upload_ms: f32,
    pub scenery_ms: f32,
    pub max_particles: usize,
    pub draw_calls: DrawSummary,
    pub camera: CameraSmoothness,
    pub checksum: Option<u64>,
    pub completed: bool,
}

impl BenchResult {
    pub fn line(&self) -> String {
        format!(
            "{:<10} {:<7} fps {:>7.1} image {:>6.2} ms p95 {:>6.2} p99 {:>6.2} max {:>6.2} sim {:>5.2} ms/tick envoi {:>5.2} ms décor {:>5.2} ms particules {:>4} appels {:>6.1} max {:>4} textures {:>6.1} lots {:>6.1} camera max {:>5.2} px sauts {} somme {}",
            self.preset,
            self.mode,
            self.fps,
            self.frame_ms,
            self.p95_ms,
            self.p99_ms,
            self.max_ms,
            self.sim_ms_per_tick,
            self.upload_ms,
            self.scenery_ms,
            self.max_particles,
            self.draw_calls.calls_mean,
            self.draw_calls.calls_max,
            self.draw_calls.texture_switches_mean,
            self.draw_calls.estimated_flushes_mean,
            self.camera.max_step_px,
            self.camera.jumps,
            self.checksum
                .map_or_else(|| "aucune".to_string(), |sum| format!("{sum:016x}")),
        )
    }
}

pub fn checksums_equal(results: &[BenchResult]) -> bool {
    let mut sums = results.iter().filter_map(|result| result.checksum);
    match sums.next() {
        Some(first) => sums.all(|sum| sum == first),
        None => false,
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct BenchReport {
    pub seconds: f32,
    pub map: &'static str,
    pub seed: u64,
    pub window: (i32, i32),
    pub checksum_tick: u64,
    pub checksums_equal: bool,
    pub results: Vec<BenchResult>,
    pub menu: Vec<MenuResult>,
    pub animation_checks: Vec<DurationCheck>,
}

impl BenchReport {
    pub fn json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    fn sample(seconds: f32, camera_x: f32) -> FrameSample {
        FrameSample {
            seconds,
            sim_ms: Some(1.0),
            upload_ms: 0.5,
            scenery_ms: 0.25,
            particles: 3,
            camera_px: (camera_x, 0.0),
            draw: DrawStats::new(),
        }
    }

    #[test]
    fn flag_is_absent_without_the_option() {
        assert_eq!(parse_seconds(&args(&[])), None);
        assert_eq!(parse_seconds(&args(&["--autre"])), None);
    }

    #[test]
    fn flag_uses_the_default_or_the_given_seconds() {
        assert_eq!(
            parse_seconds(&args(&["--bench-graphics"])),
            Some(DEFAULT_SECONDS)
        );
        assert_eq!(parse_seconds(&args(&["--bench-graphics", "5"])), Some(5.0));
        assert_eq!(
            parse_seconds(&args(&["--bench-graphics", "abc"])),
            Some(DEFAULT_SECONDS)
        );
        assert_eq!(
            parse_seconds(&args(&["--bench-graphics", "-3"])),
            Some(DEFAULT_SECONDS)
        );
    }

    #[test]
    fn percentiles_use_the_nearest_rank() {
        let values: Vec<f32> = (1..=100).map(|value| value as f32).collect();
        assert_eq!(percentile(&values, 0.95), 95.0);
        assert_eq!(percentile(&values, 0.99), 99.0);
        assert_eq!(percentile(&values, 1.0), 100.0);
        assert_eq!(percentile(&[], 0.95), 0.0);
        assert_eq!(maximum(&values), 100.0);
        assert_eq!(mean(&[1.0, 3.0]), 2.0);
    }

    #[test]
    fn steady_camera_has_no_jump() {
        let mut track = CameraTrack::default();
        for index in 0..50 {
            track.push((index as f32 * 2.0, 0.0), 1.0 / 60.0);
        }
        let summary = track.summary();
        assert_eq!(summary.jumps, 0);
        assert_eq!(summary.max_step_px, 2.0);
        assert_eq!(summary.median_step_px, 2.0);
    }

    #[test]
    fn a_sudden_step_counts_as_a_jump() {
        let mut track = CameraTrack::default();
        let mut x = 0.0;
        for index in 0..50 {
            x += if index == 25 { 40.0 } else { 2.0 };
            track.push((x, 0.0), 1.0 / 60.0);
        }
        let summary = track.summary();
        assert_eq!(summary.jumps, 1);
        assert_eq!(summary.max_step_px, 40.0);
    }

    #[test]
    fn a_long_frame_with_a_matching_step_is_not_a_jump() {
        let mut track = CameraTrack::default();
        let mut x = 0.0;
        for index in 0..50 {
            let long = index == 25;
            x += if long { 20.0 } else { 10.0 };
            track.push((x, 0.0), if long { 2.0 / 60.0 } else { 1.0 / 60.0 });
        }
        assert_eq!(track.summary().jumps, 0);
    }

    #[test]
    fn a_still_camera_only_jumps_past_four_pixels() {
        let mut track = CameraTrack::default();
        for _ in 0..10 {
            track.push((5.0, 5.0), 1.0 / 60.0);
        }
        track.push((5.5, 5.0), 1.0 / 60.0);
        track.push((14.0, 5.0), 1.0 / 60.0);
        assert_eq!(track.summary().jumps, 1);
    }

    #[test]
    fn warmup_frames_are_ignored() {
        let mut probe = BenchProbe::new(0.05);
        probe.record(sample(0.04, 0.0));
        probe.record(sample(0.04, 0.0));
        assert_eq!(probe.elapsed(), 0.0);
        probe.record(sample(0.02, 1.0));
        probe.record(sample(0.02, 2.0));
        assert!((probe.elapsed() - 0.04).abs() < 1e-6);
        let result = probe.finish("Test", "libre", true);
        assert_eq!(result.frames, 2);
        assert!((result.frame_ms - 20.0).abs() < 1e-3);
        assert!((result.fps - 50.0).abs() < 1e-2);
        assert_eq!(result.max_particles, 3);
        assert_eq!(result.sim_ms_per_tick, 1.0);
        assert_eq!(result.upload_ms, 0.5);
    }

    #[test]
    fn scenery_is_timed_only_with_an_active_probe() {
        assert!(measures_scenery(true));
        assert!(!measures_scenery(false));
    }

    #[test]
    fn frame_samples_average_the_scenery_time() {
        let mut probe = BenchProbe::new(0.05);
        let mut warmup = sample(0.05, 0.0);
        warmup.scenery_ms = 9.0;
        probe.record(warmup);
        let mut first = sample(0.02, 1.0);
        first.scenery_ms = 1.0;
        let mut second = sample(0.02, 2.0);
        second.scenery_ms = 3.0;
        probe.record(first);
        probe.record(second);
        assert_eq!(probe.finish("Test", "libre", true).scenery_ms, 2.0);
    }

    #[test]
    fn checksum_is_taken_once_at_the_chosen_tick() {
        let mut probe = BenchProbe::new(0.0);
        probe.observe_tick(CHECKSUM_TICK - 1, || 1);
        probe.observe_tick(CHECKSUM_TICK, || 2);
        probe.observe_tick(CHECKSUM_TICK, || 3);
        assert_eq!(probe.finish("a", "b", true).checksum, Some(2));
    }

    #[test]
    fn checksums_compare_across_results() {
        let make = |checksum| BenchResult {
            checksum,
            ..BenchProbe::new(0.0).finish("a", "b", true)
        };
        assert!(checksums_equal(&[make(Some(4)), make(Some(4))]));
        assert!(!checksums_equal(&[make(Some(4)), make(Some(5))]));
        assert!(!checksums_equal(&[make(None)]));
    }

    #[test]
    fn bench_summary_averages_draw_calls_by_category() {
        let mut first = DrawStats::new();
        first.set_category(Category::Units);
        first.record_texture(1);
        first.record_texture(1);
        let mut second = DrawStats::new();
        second.set_category(Category::Units);
        second.record_texture(1);
        let summary = summarize_draws(&[first, second]);
        assert_eq!(summary.calls_mean, 1.5);
        assert_eq!(summary.calls_max, 2);
        assert_eq!(summary.calls_by_category["units"], 1.5);
        assert_eq!(summary.calls_by_category["hud"], 0.0);
        let empty = summarize_draws(&[]);
        assert_eq!(empty.calls_mean, 0.0);
        assert_eq!(empty.calls_max, 0);
    }

    #[test]
    fn report_json_has_the_draw_calls() {
        let report = BenchReport {
            seconds: 1.0,
            map: "Immense",
            seed: 7,
            window: (1280, 720),
            checksum_tick: CHECKSUM_TICK,
            checksums_equal: true,
            results: vec![BenchProbe::new(0.0).finish("Test", "libre", true)],
            menu: Vec::new(),
            animation_checks: Vec::new(),
        };
        assert!(report.json().contains("\"draw_calls\""));
    }

    #[test]
    fn report_json_has_the_scenery_time() {
        let report = BenchReport {
            seconds: 1.0,
            map: "Immense",
            seed: 7,
            window: (1280, 720),
            checksum_tick: CHECKSUM_TICK,
            checksums_equal: true,
            results: vec![BenchProbe::new(0.0).finish("Test", "libre", true)],
            menu: Vec::new(),
            animation_checks: Vec::new(),
        };
        assert!(report.json().contains("\"scenery_ms\""));
    }

    #[test]
    fn report_serializes_to_json() {
        let report = BenchReport {
            seconds: 1.0,
            map: "Immense",
            seed: 7,
            window: (1280, 720),
            checksum_tick: CHECKSUM_TICK,
            checksums_equal: true,
            results: vec![BenchProbe::new(0.0).finish("Économie", "libre", true)],
            menu: vec![MenuProbe::new(0.0).finish("Économie", false, true)],
            animation_checks: Vec::new(),
        };
        let json = report.json();
        assert!(json.contains("\"preset\": \"Économie\""));
        assert!(json.contains("\"p99_ms\""));
        assert!(json.contains("\"scenery_ms\""));
        assert!(json.contains("\"menu\""));
        assert!(json.contains("\"backdrop\": false"));
    }

    #[test]
    fn menu_probe_skips_warmup_and_averages() {
        let mut probe = MenuProbe::new(0.03);
        probe.record(0.02, 9.0, 9.0);
        probe.record(0.02, 9.0, 9.0);
        probe.record(0.01, 1.0, 3.0);
        probe.record(0.03, 3.0, 5.0);
        assert!((probe.elapsed() - 0.04).abs() < 1e-6);
        let result = probe.finish("Test", true, true);
        assert_eq!(result.frames, 2);
        assert!((result.frame_ms - 20.0).abs() < 1e-3);
        assert_eq!(result.update_ms, 2.0);
        assert_eq!(result.draw_ms, 4.0);
        assert!((result.max_ms - 30.0).abs() < 1e-3);
    }
}
