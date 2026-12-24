use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};

use serde::Serialize;
use sf_profile::{FRAME_BUDGET_NS, Recording, Slice, Timeline};

const ROOT: &str = "image";
const IDLE: [&str; 2] = ["image.attente", "reseau.simules"];
const VOLUME_UNITS: [&str; 3] = ["cellules", "colonnes", "octets"];
const VOLUME_KEYS: [&str; 2] = ["image.ticks_joues", "simulation.ticks_prevus"];
const TICK_MARK: &str = "simulation.numero";

const WORST_CALLS: usize = 8;
const WORST_FRAMES: usize = 5;
const TOP_OF_FRAME: usize = 3;
const FINDINGS: usize = 6;
const HEAVY_SHARE: f64 = 0.10;
const RARE_PRESENCE: f64 = 0.10;
const COSTLY_NS: u64 = 1_000_000;
const PEAK_RATIO: u64 = 5;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Report {
    pub info: Vec<(String, String)>,
    pub frames: usize,
    pub duration_ns: u64,
    pub skipped_frames: usize,
    pub dropped: u64,
    pub work: Stats,
    pub over_budget: usize,
    pub budget_ns: u64,
    pub explained: f64,
    pub items: Vec<Item>,
    pub outside: Outside,
    pub worst_calls: Vec<usize>,
    pub worst_frames: Vec<WorstFrame>,
    pub findings: Vec<Finding>,
    pub intervals: Vec<IntervalRow>,
    pub levels: Vec<Level>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Stats {
    pub mean_ns: f64,
    pub p50_ns: u64,
    pub p95_ns: u64,
    pub p99_ns: u64,
    pub max_ns: u64,
}

impl Stats {
    pub fn of(mut values: Vec<u64>) -> Stats {
        if values.is_empty() {
            return Stats::default();
        }
        values.sort_unstable();
        Stats {
            mean_ns: values.iter().sum::<u64>() as f64 / values.len() as f64,
            p50_ns: percentile(&values, 0.50),
            p95_ns: percentile(&values, 0.95),
            p99_ns: percentile(&values, 0.99),
            max_ns: percentile(&values, 1.0),
        }
    }
}

fn percentile(ordered: &[u64], fraction: f64) -> u64 {
    let rank = (fraction * ordered.len() as f64).ceil() as usize;
    ordered[rank.clamp(1, ordered.len()) - 1]
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Item {
    pub path: Vec<String>,
    pub label: String,
    pub idle: bool,
    pub calls: usize,
    pub frames_present: usize,
    pub total_ns: u64,
    pub frame_mean_ns: f64,
    pub share: f64,
    pub self_frame_ns: f64,
    pub calls_per_frame: f64,
    pub stats: Stats,
    pub worst: Call,
    pub counters: Vec<Counter>,
}

impl Item {
    pub fn key(&self) -> &str {
        self.path.last().map_or("", String::as_str)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Call {
    pub frame: u32,
    pub tick: Option<u32>,
    pub duration_ns: u64,
    pub self_ns: u64,
    pub counters: Vec<CounterValue>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CounterValue {
    pub key: String,
    pub unit: String,
    pub value: u64,
}

impl CounterValue {
    pub fn is_volume(&self) -> bool {
        is_volume(&self.key, &self.unit)
    }
}

pub fn is_volume(key: &str, unit: &str) -> bool {
    VOLUME_UNITS.contains(&unit) || VOLUME_KEYS.contains(&key)
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Counter {
    pub key: String,
    pub unit: String,
    pub call_mean: f64,
    pub frame_mean: f64,
    pub max: u64,
    pub unit_ns: Option<f64>,
    pub volume: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Outside {
    pub spans: usize,
    pub total_ns: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct WorstFrame {
    pub number: u32,
    pub tick: Option<u32>,
    pub work_ns: u64,
    pub top: Vec<SelfTime>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SelfTime {
    pub label: String,
    pub self_ns: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Reason {
    Heavy,
    Rare,
    Peaks,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub item: usize,
    pub reason: Reason,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct IntervalRow {
    pub track: String,
    pub key: String,
    pub count: usize,
    pub total_ns: u64,
    pub stats: Stats,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Level {
    pub track: String,
    pub key: String,
    pub unit: String,
    pub mean: f64,
    pub max: u64,
}

pub struct Calls {
    pub paths: Vec<PathCalls>,
}

pub struct PathCalls {
    pub path: Vec<u16>,
    pub idle: bool,
    pub calls: Vec<Call>,
}

pub fn key_of(recording: &Recording, name: u16) -> &str {
    recording
        .names
        .get(usize::from(name))
        .map_or("", |name| name.key.as_str())
}

fn unit_of(recording: &Recording, name: u16) -> &str {
    recording
        .names
        .get(usize::from(name))
        .map_or("", |name| name.unit.as_str())
}

pub fn counters_by_slice(
    recording: &Recording,
    timeline: &Timeline,
) -> HashMap<usize, Vec<CounterValue>> {
    let mut counters: HashMap<usize, Vec<CounterValue>> = HashMap::new();
    for sample in &timeline.samples {
        let Some(slice) = sample.slice else {
            continue;
        };
        let key = key_of(recording, sample.name);
        let of_slice = counters.entry(slice).or_default();
        match of_slice.iter_mut().find(|counter| counter.key == key) {
            Some(counter) => counter.value += u64::from(sample.value),
            None => of_slice.push(CounterValue {
                key: key.to_string(),
                unit: unit_of(recording, sample.name).to_string(),
                value: u64::from(sample.value),
            }),
        }
    }
    counters
}

pub fn tick_of(recording: &Recording, timeline: &Timeline, slice: &Slice) -> Option<u32> {
    let frame = slice.frame?;
    let end_ns = slice.start_ns.saturating_add(slice.duration_ns);
    let after = timeline.marks.partition_point(|mark| mark.at_ns <= end_ns);
    timeline.marks[..after]
        .iter()
        .rev()
        .take_while(|mark| mark.at_ns >= timeline.frames[frame].start_ns)
        .find(|mark| mark.frame == Some(frame) && key_of(recording, mark.name) == TICK_MARK)
        .map(|mark| mark.value)
}

struct Shape {
    idle: Vec<bool>,
    work_ns: Vec<u64>,
}

fn shape(recording: &Recording, timeline: &Timeline) -> Shape {
    let mut idle: Vec<bool> = Vec::with_capacity(timeline.slices.len());
    let mut inside = vec![0u64; timeline.slices.len()];
    for slice in &timeline.slices {
        let own = IDLE.contains(&key_of(recording, slice.name));
        idle.push(own || slice.parent.is_some_and(|parent| idle[parent]));
    }
    let mut work_ns = vec![0; timeline.slices.len()];
    for (index, slice) in timeline.slices.iter().enumerate().rev() {
        work_ns[index] = if idle[index] {
            slice.duration_ns
        } else {
            slice.duration_ns.saturating_sub(inside[index])
        };
        if let Some(parent) = slice.parent {
            inside[parent] += if IDLE.contains(&key_of(recording, slice.name)) {
                slice.duration_ns
            } else {
                inside[index]
            };
        }
    }
    Shape { idle, work_ns }
}

impl Calls {
    pub fn of(recording: &Recording, timeline: &Timeline) -> Calls {
        let shape = shape(recording, timeline);
        let mut counters = counters_by_slice(recording, timeline);
        let mut paths: Vec<PathCalls> = Vec::new();
        let mut known: HashMap<(Option<usize>, u16), usize> = HashMap::new();
        let mut path_of: Vec<usize> = vec![0; timeline.slices.len()];
        for (index, slice) in timeline.slices.iter().enumerate() {
            let Some(frame) = slice.frame else {
                continue;
            };
            let parent = slice.parent.map(|parent| path_of[parent]);
            let path = *known.entry((parent, slice.name)).or_insert_with(|| {
                let mut path = parent.map_or_else(Vec::new, |parent| paths[parent].path.clone());
                path.push(slice.name);
                paths.push(PathCalls {
                    path,
                    idle: shape.idle[index],
                    calls: Vec::new(),
                });
                paths.len() - 1
            });
            path_of[index] = path;
            paths[path].calls.push(Call {
                frame: timeline.frames[frame].number,
                tick: tick_of(recording, timeline, slice),
                duration_ns: shape.work_ns[index],
                self_ns: slice.self_ns,
                counters: counters.remove(&index).unwrap_or_default(),
            });
        }
        Calls { paths }
    }
}

fn counters_of(calls: &[Call], frames: usize) -> Vec<Counter> {
    let time_ns: u64 = calls.iter().map(|call| call.duration_ns).sum();
    let mut totals: Vec<(&str, &str, u64, u64)> = Vec::new();
    for counter in calls.iter().flat_map(|call| &call.counters) {
        match totals.iter_mut().find(|total| total.0 == counter.key) {
            Some(total) => {
                total.2 += counter.value;
                total.3 = total.3.max(counter.value);
            }
            None => totals.push((&counter.key, &counter.unit, counter.value, counter.value)),
        }
    }
    totals
        .into_iter()
        .map(|(key, unit, sum, max)| {
            let volume = is_volume(key, unit);
            Counter {
                key: key.to_string(),
                unit: unit.to_string(),
                call_mean: sum as f64 / calls.len() as f64,
                frame_mean: sum as f64 / frames as f64,
                max,
                unit_ns: (volume && sum > 0).then(|| time_ns as f64 / sum as f64),
                volume,
            }
        })
        .collect()
}

fn item(recording: &Recording, path: &PathCalls, frames: usize, total_work_ns: u64) -> Item {
    let calls = &path.calls;
    let total_ns: u64 = calls.iter().map(|call| call.duration_ns).sum();
    let self_ns: u64 = calls.iter().map(|call| call.self_ns).sum();
    let mut present: Vec<u32> = calls.iter().map(|call| call.frame).collect();
    present.dedup();
    let worst = calls
        .iter()
        .rev()
        .max_by_key(|call| call.duration_ns)
        .cloned()
        .unwrap_or_default();
    Item {
        path: path
            .path
            .iter()
            .map(|&name| key_of(recording, name).to_string())
            .collect(),
        label: String::new(),
        idle: path.idle,
        calls: calls.len(),
        frames_present: present.len(),
        total_ns,
        frame_mean_ns: total_ns as f64 / frames as f64,
        share: total_ns as f64 / total_work_ns.max(1) as f64,
        self_frame_ns: self_ns as f64 / frames as f64,
        calls_per_frame: calls.len() as f64 / frames as f64,
        stats: Stats::of(calls.iter().map(|call| call.duration_ns).collect()),
        worst,
        counters: counters_of(calls, frames),
    }
}

fn label(items: &mut [Item]) {
    let mut paths: HashMap<String, usize> = HashMap::new();
    for item in items.iter().filter(|item| !item.idle) {
        *paths.entry(item.key().to_string()).or_default() += 1;
    }
    for item in items {
        item.label = match item.path.len().checked_sub(2) {
            Some(parent) if paths.get(item.key()).is_some_and(|&count| count > 1) => {
                format!("{} (sous {})", item.key(), item.path[parent])
            }
            _ => item.key().to_string(),
        };
    }
}

type Rank = Vec<(Reverse<u64>, String)>;

fn tree_order(items: Vec<Item>) -> Vec<Item> {
    let totals: HashMap<Vec<String>, u64> = items
        .iter()
        .map(|item| (item.path.clone(), item.total_ns))
        .collect();
    let mut ordered: Vec<(Rank, Item)> = items
        .into_iter()
        .map(|item| {
            let rank = (1..=item.path.len())
                .map(|length| {
                    let total = totals.get(&item.path[..length]).copied().unwrap_or(0);
                    (Reverse(total), item.path[length - 1].clone())
                })
                .collect();
            (rank, item)
        })
        .collect();
    ordered.sort_by(|a, b| a.0.cmp(&b.0));
    ordered.into_iter().map(|(_, item)| item).collect()
}

fn listed(item: &Item) -> bool {
    !item.idle && item.path.len() > 1
}

fn worst_calls(items: &[Item]) -> Vec<usize> {
    let mut worst: Vec<usize> = (0..items.len())
        .filter(|&index| {
            let item = &items[index];
            let leaf = !items.iter().any(|other| {
                !other.idle
                    && other.path.len() > item.path.len()
                    && other.path.starts_with(&item.path)
            });
            listed(item) && (leaf || item.self_frame_ns * 2.0 > item.frame_mean_ns)
        })
        .collect();
    worst.sort_by_key(|&index| Reverse(items[index].stats.max_ns));
    worst.truncate(WORST_CALLS);
    worst
}

fn findings(items: &[Item], frames: usize, total_work_ns: u64) -> Vec<Finding> {
    let self_share = |item: &Item| item.self_frame_ns * frames as f64 / total_work_ns.max(1) as f64;
    let candidates: Vec<usize> = (0..items.len())
        .filter(|&index| listed(&items[index]))
        .collect();
    let chosen = |keep: &dyn Fn(&Item) -> bool| -> Vec<usize> {
        candidates
            .iter()
            .copied()
            .filter(|&index| keep(&items[index]))
            .collect()
    };
    let mut heavy = chosen(&|item| self_share(item) > HEAVY_SHARE);
    heavy.sort_by(|&a, &b| items[b].self_frame_ns.total_cmp(&items[a].self_frame_ns));
    let mut rare = chosen(&|item| {
        (item.frames_present as f64) < RARE_PRESENCE * frames as f64
            && item.stats.max_ns > COSTLY_NS
    });
    rare.sort_by_key(|&index| Reverse(items[index].stats.max_ns));
    let mut peaks = chosen(&|item| {
        item.stats.p99_ns > PEAK_RATIO * item.stats.p50_ns && item.stats.max_ns > COSTLY_NS
    });
    peaks.sort_by_key(|&index| Reverse(items[index].stats.max_ns));

    let mut findings: Vec<Finding> = Vec::new();
    for (reason, chosen) in [
        (Reason::Heavy, heavy),
        (Reason::Rare, rare),
        (Reason::Peaks, peaks),
    ] {
        for item in chosen {
            if findings.iter().all(|finding| finding.item != item) {
                findings.push(Finding { item, reason });
            }
        }
    }
    findings.truncate(FINDINGS);
    findings
}

fn worst_frames(recording: &Recording, timeline: &Timeline, items: &[Item]) -> Vec<WorstFrame> {
    let mut order: Vec<usize> = (0..timeline.frames.len()).collect();
    order.sort_by_key(|&frame| Reverse(timeline.frames[frame].work_ns()));
    order.truncate(WORST_FRAMES);
    let shape = shape(recording, timeline);
    order
        .into_iter()
        .map(|index| {
            let frame = &timeline.frames[index];
            let mut by_label: BTreeMap<&str, u64> = BTreeMap::new();
            let mut tick = None;
            for (place, slice) in timeline.slices.iter().enumerate().skip(frame.root) {
                if slice.frame != Some(index) {
                    break;
                }
                if shape.idle[place] {
                    continue;
                }
                let key = key_of(recording, slice.name);
                let parent = slice
                    .parent
                    .map(|parent| key_of(recording, timeline.slices[parent].name));
                let label = items
                    .iter()
                    .find(|item| {
                        !item.idle
                            && item.key() == key
                            && item.path.iter().rev().nth(1).map(String::as_str) == parent
                    })
                    .map_or(key, |item| item.label.as_str());
                *by_label.entry(label).or_default() += slice.self_ns;
                if place == frame.root {
                    tick = tick_of(recording, timeline, slice);
                }
            }
            let mut top: Vec<SelfTime> = by_label
                .into_iter()
                .map(|(label, self_ns)| SelfTime {
                    label: label.to_string(),
                    self_ns,
                })
                .collect();
            top.sort_by_key(|time| Reverse(time.self_ns));
            top.truncate(TOP_OF_FRAME);
            WorstFrame {
                number: frame.number,
                tick,
                work_ns: frame.work_ns(),
                top,
            }
        })
        .collect()
}

fn outside(timeline: &Timeline) -> Outside {
    let spans = timeline.slices.iter().filter(|slice| slice.frame.is_none());
    Outside {
        spans: spans.clone().count(),
        total_ns: spans
            .filter(|slice| slice.parent.is_none())
            .map(|slice| slice.duration_ns)
            .sum(),
    }
}

fn track_label(recording: &Recording, track: u8) -> String {
    recording
        .tracks
        .iter()
        .find(|(number, _)| *number == track)
        .map_or_else(|| format!("Piste {track}"), |(_, label)| label.clone())
}

fn intervals(recording: &Recording, timeline: &Timeline) -> Vec<IntervalRow> {
    let mut rows: BTreeMap<(u8, u16), Vec<u64>> = BTreeMap::new();
    for interval in &timeline.intervals {
        rows.entry((interval.track, interval.name))
            .or_default()
            .push(interval.duration_ns);
    }
    rows.into_iter()
        .map(|((track, name), durations)| IntervalRow {
            track: track_label(recording, track),
            key: key_of(recording, name).to_string(),
            count: durations.len(),
            total_ns: durations.iter().sum(),
            stats: Stats::of(durations),
        })
        .collect()
}

fn levels(recording: &Recording, timeline: &Timeline) -> Vec<Level> {
    let mut rows: BTreeMap<(u8, u16), Vec<u64>> = BTreeMap::new();
    for sample in &timeline.samples {
        rows.entry((sample.track, sample.name))
            .or_default()
            .push(u64::from(sample.value));
    }
    rows.into_iter()
        .map(|((track, name), values)| Level {
            track: track_label(recording, track),
            key: key_of(recording, name).to_string(),
            unit: unit_of(recording, name).to_string(),
            mean: values.iter().sum::<u64>() as f64 / values.len() as f64,
            max: values.iter().copied().max().unwrap_or(0),
        })
        .collect()
}

impl Report {
    pub fn of(recording: &Recording, timeline: &Timeline) -> Report {
        let frames = timeline.frames.len();
        let work: Vec<u64> = timeline
            .frames
            .iter()
            .map(|frame| frame.work_ns())
            .collect();
        let total_work_ns: u64 = work.iter().sum();
        let mut report = Report {
            info: recording.info.clone(),
            frames,
            duration_ns: timeline.end_ns.saturating_sub(timeline.start_ns),
            skipped_frames: timeline.skipped_frames,
            dropped: recording.dropped,
            over_budget: work.iter().filter(|&&work| work > FRAME_BUDGET_NS).count(),
            budget_ns: FRAME_BUDGET_NS,
            work: Stats::of(work),
            ..Report::default()
        };
        if frames == 0 {
            report.intervals = intervals(recording, timeline);
            report.levels = levels(recording, timeline);
            return report;
        }
        let mut items = tree_order(
            Calls::of(recording, timeline)
                .paths
                .iter()
                .map(|path| item(recording, path, frames, total_work_ns))
                .collect(),
        );
        label(&mut items);
        let unexplained_ns: f64 = items
            .iter()
            .filter(|item| item.path == [ROOT])
            .map(|item| item.self_frame_ns * frames as f64)
            .sum();
        report.explained = 1.0 - unexplained_ns / total_work_ns.max(1) as f64;
        report.outside = outside(timeline);
        report.worst_calls = worst_calls(&items);
        report.worst_frames = worst_frames(recording, timeline, &items);
        report.findings = findings(&items, frames, total_work_ns);
        report.items = items;
        report
    }
}

#[cfg(test)]
impl Report {
    fn item(&self, path: &[&str]) -> Option<&Item> {
        self.items.iter().find(|item| item.path == path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::sample::{self, Builder, Part, span};

    fn of(recording: &Recording) -> Report {
        Report::of(recording, &Timeline::of(recording))
    }

    const TICK: [&str; 3] = ["image", "image.ticks", "simulation.tick"];

    #[test]
    fn shares_exclude_the_wait_for_the_screen() {
        let report = of(&sample::recording());
        assert_eq!(report.frames, 121);
        assert_eq!(report.skipped_frames, 1);
        assert_eq!(report.work.p50_ns, 2_000_000);
        assert_eq!(report.work.max_ns, 21_000_000);
        assert_eq!(report.over_budget, 1);
        let total = 261_000_000.0;
        let terrain = report.item(&["image", "rendu.terrain"]).unwrap();
        assert_eq!(terrain.total_ns, 103_800_000);
        assert!((terrain.share - 103_800_000.0 / total).abs() < 1e-9);
        let turn = report.item(&["image", "reseau.tour"]).unwrap();
        assert_eq!(turn.stats.max_ns, 40_000);
        let presentation = report.item(&["image", "image.presentation"]).unwrap();
        assert_eq!(presentation.stats.max_ns, 30_000);
        let wait = report
            .item(&["image", "image.presentation", "image.attente"])
            .unwrap();
        assert!(wait.idle);
        assert!((wait.frame_mean_ns - 10_000_000.0).abs() < 1e-6);
        assert!(report.explained > 0.97 && report.explained < 1.0);
    }

    #[test]
    fn the_same_span_under_two_parents_stays_apart() {
        let report = of(&sample::recording());
        let drawn = report
            .item(&["image", "rendu.monde", "rendu.texte"])
            .unwrap();
        let hud = report
            .item(&["image", "rendu.interface", "rendu.texte"])
            .unwrap();
        assert_eq!(drawn.stats.max_ns, 8_000);
        assert_eq!(hud.stats.max_ns, 30_000);
        assert_eq!(drawn.label, "rendu.texte (sous rendu.monde)");
        assert_eq!(hud.label, "rendu.texte (sous rendu.interface)");
    }

    #[test]
    fn a_rare_expensive_call_is_pointed_out_with_its_frame_and_tick() {
        let report = of(&sample::recording());
        let finding = report
            .findings
            .iter()
            .find(|finding| report.items[finding.item].key() == "simulation.placement")
            .expect("placement pointed out");
        assert_eq!(finding.reason, Reason::Rare);
        let worst = &report.items[finding.item].worst;
        assert_eq!((worst.frame, worst.tick), (62, Some(62)));
        assert_eq!(worst.duration_ns, 12_000_000);
        assert_eq!(report.worst_frames[0].number, 62);
        assert_eq!(report.worst_frames[0].tick, Some(62));
        assert_eq!(report.worst_frames[0].top[0].label, "simulation.placement");
        assert_eq!(report.worst_calls[0], finding.item);
    }

    #[test]
    fn counters_give_the_cost_per_unit() {
        let report = of(&sample::recording());
        let world = report
            .item(&[TICK[0], TICK[1], TICK[2], "simulation.monde"])
            .unwrap();
        let visited = &world.counters[0];
        assert_eq!(visited.key, "simulation.visitees");
        assert_eq!(visited.call_mean, 5_000.0);
        assert_eq!(visited.max, 5_000);
        assert_eq!(visited.unit_ns, Some(100.0));
        let ticks = report.item(&["image", "image.ticks"]).unwrap();
        assert!(ticks.counters[0].volume);
        assert!(is_volume("simulation.ticks_prevus", "ticks"));
        assert!(!is_volume("reseau.tampon", "ticks"));
    }

    #[test]
    fn spans_outside_every_frame_are_counted_apart() {
        let recording = Builder::new()
            .loose(span("image.entrees", 400, vec![]))
            .frame(
                1,
                span("image", 1_000, vec![Part::Mark("simulation.numero", 7)]),
            )
            .loose(span("image.entrees", 600, vec![]))
            .build();
        let report = of(&recording);
        assert_eq!(
            report.outside,
            Outside {
                spans: 2,
                total_ns: sample::us(1_000),
            }
        );
        assert_eq!(report.items.len(), 1);
    }

    #[test]
    fn the_json_report_carries_the_same_numbers() {
        let report = of(&sample::recording());
        let json: serde_json::Value =
            serde_json::from_str(&serde_json::to_string(&report).unwrap()).unwrap();
        assert_eq!(json["frames"], 121);
        assert_eq!(json["work"]["max_ns"], 21_000_000);
        assert_eq!(json["over_budget"], 1);
        assert_eq!(json["items"].as_array().unwrap().len(), report.items.len());
        for (value, item) in json["items"].as_array().unwrap().iter().zip(&report.items) {
            assert_eq!(value["total_ns"], item.total_ns);
            assert_eq!(value["calls"], item.calls);
        }
    }
}
