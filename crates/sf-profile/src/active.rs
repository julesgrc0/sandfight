use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, VecDeque};

use crate::event::{COUNTER, FRAME_START, INTERVAL, LONG_INTERVAL, LONG_SPAN, MARK, SPAN};
use crate::{
    CATALOGUE, Config, Event, FRAME_BUDGET_NS, LateFrame, Name, NameInfo, RECENT_FRAMES, Recent,
    Recording, Track,
};

const MAX_DEPTH: u32 = 16;
const DEPTH_LEVELS: usize = MAX_DEPTH as usize;
const DEEPEST_POINT: u32 = MAX_DEPTH - 1;

thread_local! {
    static RECORDER: RefCell<Option<Recorder>> = const { RefCell::new(None) };
    static GENERATION: Cell<u32> = const { Cell::new(0) };
}

struct Recorder {
    generation: u32,
    clock: fn() -> u64,
    tracks: u32,
    ring: Vec<Event>,
    capacity: usize,
    head: usize,
    written: u64,
    depth: u32,
    pauses: u32,
    frame_number: u32,
    frame_mark: u64,
    idle_open: u32,
    wait_ns: u64,
    recent: VecDeque<u64>,
    late: Option<LateFrame>,
}

#[derive(Clone, Copy)]
struct Open {
    generation: u32,
    start_ns: u64,
    name: Name,
    track: Track,
    depth: u32,
    root: bool,
}

fn with<R>(act: impl FnOnce(&mut Recorder) -> R) -> Option<R> {
    RECORDER
        .try_with(|recorder| recorder.borrow_mut().as_mut().map(act))
        .ok()
        .flatten()
}

fn kind(sort: u8, depth: u32) -> u8 {
    sort | ((depth.min(DEEPEST_POINT) as u8) << 4)
}

fn is_idle(name: Name) -> bool {
    matches!(name, Name::ScreenWait | Name::SimulatedPeers)
}

impl Recorder {
    fn new(generation: u32, config: Config) -> Recorder {
        let capacity = config.capacity.max(1);
        Recorder {
            generation,
            clock: config.clock,
            tracks: config.tracks,
            ring: Vec::with_capacity(capacity),
            capacity,
            head: 0,
            written: 0,
            depth: 0,
            pauses: 0,
            frame_number: 0,
            frame_mark: 0,
            idle_open: 0,
            wait_ns: 0,
            recent: VecDeque::with_capacity(RECENT_FRAMES),
            late: None,
        }
    }

    fn accepts(&self, track: Track) -> bool {
        self.pauses == 0 && self.tracks & track.bit() != 0
    }

    fn push(&mut self, event: Event) {
        if self.ring.len() < self.capacity {
            self.ring.push(event);
        } else {
            self.ring[self.head] = event;
        }
        self.head += 1;
        if self.head == self.capacity && self.ring.len() == self.capacity {
            self.head = 0;
        }
        self.written += 1;
    }

    fn push_timed(&mut self, short: u8, long: u8, depth: u32, event: Event, duration_ns: u64) {
        let (sort, value) = match u32::try_from(duration_ns) {
            Ok(value) => (short, value),
            Err(_) => (long, u32::try_from(duration_ns / 1_000).unwrap_or(u32::MAX)),
        };
        self.push(Event {
            value,
            kind: kind(sort, depth),
            ..event
        });
    }

    fn open(&mut self, track: Track, name: Name, start_ns: u64, root: bool) -> Open {
        let depth = self.depth;
        self.depth += 1;
        if is_idle(name) {
            self.idle_open += 1;
        }
        Open {
            generation: self.generation,
            start_ns,
            name,
            track,
            depth,
            root,
        }
    }

    fn open_frame(&mut self, number: u32) -> Option<Open> {
        if !self.accepts(Track::IMAGE) {
            return None;
        }
        self.frame_number = number;
        self.frame_mark = self.written;
        self.wait_ns = 0;
        let at_ns = (self.clock)();
        self.push(Event {
            at_ns,
            value: number,
            name: Name::Frame.index(),
            track: Track::IMAGE.0,
            kind: kind(FRAME_START, self.depth),
        });
        Some(self.open(Track::IMAGE, Name::Frame, at_ns, true))
    }

    fn close(&mut self, open: Open) {
        if open.generation != self.generation {
            return;
        }
        self.depth = self.depth.saturating_sub(1);
        if is_idle(open.name) {
            self.idle_open = self.idle_open.saturating_sub(1);
        }
        if self.pauses > 0 || open.depth >= MAX_DEPTH {
            return;
        }
        let duration_ns = (self.clock)().saturating_sub(open.start_ns);
        let event = Event {
            at_ns: open.start_ns,
            value: 0,
            name: open.name.index(),
            track: open.track.0,
            kind: 0,
        };
        self.push_timed(SPAN, LONG_SPAN, open.depth, event, duration_ns);
        if is_idle(open.name) && self.idle_open == 0 {
            self.wait_ns += duration_ns;
        }
        if open.root {
            self.finish_frame(duration_ns);
        }
    }

    fn finish_frame(&mut self, duration_ns: u64) {
        let work_ns = duration_ns.saturating_sub(self.wait_ns);
        if self.recent.len() == RECENT_FRAMES {
            self.recent.pop_front();
        }
        self.recent.push_back(work_ns);
        if work_ns > FRAME_BUDGET_NS {
            let (name, own_ns) = self.heaviest();
            self.late = Some(LateFrame {
                number: self.frame_number,
                work_ns,
                name,
                own_ns,
            });
        }
    }

    fn heaviest(&self) -> (Name, u64) {
        let length = self.ring.len();
        let count = usize::try_from(self.written - self.frame_mark)
            .map_or(length, |count| count.min(length));
        let mut nested = [0_u64; DEPTH_LEVELS + 1];
        let mut totals = [None::<u64>; CATALOGUE.len()];
        let mut root_ns = 0;
        for age in (0..count).rev() {
            let event = self.ring[(self.head + length - 1 - age) % length];
            if !matches!(event.sort_of(), SPAN | LONG_SPAN) {
                continue;
            }
            let depth = usize::from(event.depth());
            let duration_ns = event.duration_ns();
            let own_ns = duration_ns.saturating_sub(nested[depth + 1]);
            nested[depth + 1] = 0;
            nested[depth] += duration_ns;
            if event.name == Name::Frame.index() {
                root_ns = own_ns;
            } else if !is_idle(CATALOGUE[usize::from(event.name)].name) {
                *totals[usize::from(event.name)].get_or_insert(0) += own_ns;
            }
        }
        let mut heaviest: Option<(Name, u64)> = None;
        for (entry, total) in CATALOGUE.iter().zip(totals) {
            if let Some(total) = total
                && heaviest.is_none_or(|(_, most)| total > most)
            {
                heaviest = Some((entry.name, total));
            }
        }
        heaviest.unwrap_or((Name::Frame, root_ns))
    }

    fn point(&mut self, sort: u8, track: Track, name: Name, value: u32) {
        if !self.accepts(track) {
            return;
        }
        let at_ns = (self.clock)();
        self.push(Event {
            at_ns,
            value,
            name: name.index(),
            track: track.0,
            kind: kind(sort, self.depth),
        });
    }

    fn recording(&self) -> Recording {
        let (newer, older) = self.ring.split_at(self.head);
        let events: Vec<Event> = older.iter().chain(newer).copied().collect();
        let tracks: BTreeSet<u8> = CATALOGUE
            .iter()
            .map(|entry| entry.track.0)
            .chain(events.iter().map(|event| event.track))
            .collect();
        Recording {
            info: Vec::new(),
            names: CATALOGUE
                .iter()
                .map(|entry| NameInfo {
                    key: entry.key.to_string(),
                    track: entry.track.0,
                    shape: entry.shape,
                    unit: entry.unit.to_string(),
                })
                .collect(),
            tracks: tracks
                .into_iter()
                .map(|number| (number, Track(number).label()))
                .collect(),
            dropped: self.written - events.len() as u64,
            events,
        }
    }
}

#[must_use]
pub struct Span {
    open: Option<Open>,
}

impl Drop for Span {
    fn drop(&mut self) {
        if let Some(open) = self.open.take() {
            with(|recorder| recorder.close(open));
        }
    }
}

#[must_use]
pub struct Phase {
    span: Span,
}

impl Phase {
    pub fn next(&mut self, name: Name) {
        drop(std::mem::replace(&mut self.span, Span { open: None }));
        self.span = span(name);
    }
}

#[must_use]
pub struct Pause {
    generation: Option<u32>,
}

impl Drop for Pause {
    fn drop(&mut self) {
        with(|recorder| {
            if self.generation == Some(recorder.generation) {
                recorder.pauses = recorder.pauses.saturating_sub(1);
            }
        });
    }
}

pub fn start(config: Config) {
    let generation = GENERATION.get().wrapping_add(1);
    GENERATION.set(generation);
    RECORDER.set(Some(Recorder::new(generation, config)));
}

pub fn stop() -> Option<Recording> {
    RECORDER.take().map(|recorder| recorder.recording())
}

pub fn snapshot() -> Option<Recording> {
    with(|recorder| recorder.recording())
}

pub fn now() -> Option<u64> {
    with(|recorder| (recorder.clock)())
}

pub fn frame(number: u32) -> Span {
    Span {
        open: with(|recorder| recorder.open_frame(number)).flatten(),
    }
}

pub fn span(name: Name) -> Span {
    span_on(name.entry().track, name)
}

pub fn span_on(track: Track, name: Name) -> Span {
    let open = with(|recorder| {
        recorder.accepts(track).then(|| {
            let start_ns = (recorder.clock)();
            recorder.open(track, name, start_ns, false)
        })
    });
    Span {
        open: open.flatten(),
    }
}

pub fn phase(name: Name) -> Phase {
    Phase { span: span(name) }
}

pub fn counter(name: Name, value: u32) {
    counter_on(name.entry().track, name, value);
}

pub fn counter_on(track: Track, name: Name, value: u32) {
    with(|recorder| recorder.point(COUNTER, track, name, value));
}

pub fn mark(name: Name, value: u32) {
    mark_on(name.entry().track, name, value);
}

pub fn mark_on(track: Track, name: Name, value: u32) {
    with(|recorder| recorder.point(MARK, track, name, value));
}

pub fn interval(track: Track, name: Name, start_ns: u64, end_ns: u64) {
    with(|recorder| {
        if recorder.accepts(track) {
            let event = Event {
                at_ns: start_ns,
                value: 0,
                name: name.index(),
                track: track.0,
                kind: 0,
            };
            let duration_ns = end_ns.saturating_sub(start_ns);
            recorder.push_timed(INTERVAL, LONG_INTERVAL, 0, event, duration_ns);
        }
    });
}

pub fn pause() -> Pause {
    Pause {
        generation: with(|recorder| {
            recorder.pauses += 1;
            recorder.generation
        }),
    }
}

pub fn recent() -> Recent {
    with(|recorder| Recent {
        work_ns: recorder.recent.iter().copied().collect(),
        late: recorder.late,
    })
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::{Name, Slice, Timeline};

    const MS: u64 = 1_000_000;

    thread_local! {
        static NOW: Cell<u64> = const { Cell::new(0) };
    }

    fn clock() -> u64 {
        NOW.get()
    }

    fn wait(ns: u64) {
        NOW.set(NOW.get() + ns);
    }

    fn begin(capacity: usize, tracks: u32) {
        NOW.set(0);
        start(Config {
            capacity,
            clock,
            tracks,
        });
    }

    fn recorded(capacity: usize, tracks: u32, play: impl FnOnce()) -> Timeline {
        begin(capacity, tracks);
        play();
        Timeline::of(&stop().expect("recording"))
    }

    fn spent(name: Name, ns: u64) {
        let _span = span(name);
        wait(ns);
    }

    fn column<T>(timeline: &Timeline, read: impl Fn(&Slice) -> T) -> Vec<T> {
        timeline.slices.iter().map(read).collect()
    }

    fn numbers(timeline: &Timeline) -> Vec<u32> {
        timeline.frames.iter().map(|frame| frame.number).collect()
    }

    fn five_frames(count: u32) {
        for number in 0..count {
            let _frame = frame(number);
            spent(Name::Tick, 10);
            spent(Name::World, 20);
        }
    }

    #[test]
    fn nothing_is_recorded_before_start() {
        counter(Name::DrawCommands, 3);
        drop(span(Name::Tick));
        assert!(stop().is_none());
        assert!(snapshot().is_none());
        assert_eq!(now(), None);
        assert_eq!(recent(), Recent::default());
    }

    #[test]
    fn spans_nest_and_report_their_self_time() {
        let timeline = recorded(64, Track::ALL, || {
            let _frame = frame(7);
            wait(10);
            {
                let _tick = span(Name::Tick);
                wait(5);
                {
                    let _world = span(Name::World);
                    wait(20);
                    counter(Name::ActiveChunks, 12);
                }
            }
            wait(3);
        });
        let names: Vec<u16> = timeline.slices.iter().map(|slice| slice.name).collect();
        assert_eq!(
            names,
            [Name::Frame.index(), Name::Tick.index(), Name::World.index()]
        );
        let own: Vec<u64> = timeline.slices.iter().map(|slice| slice.self_ns).collect();
        assert_eq!(own, [13, 5, 20]);
        assert_eq!(timeline.slices[2].parent, Some(1));
        assert_eq!(timeline.samples[0].slice, Some(2));
        assert_eq!(
            (timeline.frames[0].number, timeline.frames[0].duration_ns),
            (7, 38)
        );
    }

    #[test]
    fn a_phase_replaces_the_previous_one_at_the_same_level() {
        let timeline = recorded(64, Track::ALL, || {
            let _frame = frame(1);
            let mut step = phase(Name::Inputs);
            wait(4);
            step.next(Name::Ticks);
            wait(6);
            step.next(Name::Effects);
            wait(1);
        });
        assert_eq!(
            column(&timeline, |slice| slice.name),
            [Name::Frame, Name::Inputs, Name::Ticks, Name::Effects].map(Name::index)
        );
        assert_eq!(column(&timeline, |slice| slice.depth), [0, 1, 1, 1]);
        assert_eq!(column(&timeline, |slice| slice.duration_ns), [11, 4, 6, 1]);
        assert_eq!(
            column(&timeline, |slice| slice.parent),
            [None, Some(0), Some(0), Some(0)]
        );
    }

    #[test]
    fn a_full_ring_keeps_the_most_recent_events_and_counts_the_lost_ones() {
        begin(8, Track::ALL);
        five_frames(5);
        let recording = stop().expect("recording");
        assert_eq!(recording.dropped, 12);
        assert_eq!(recording.events.len(), 8);
        let timeline = Timeline::of(&recording);
        assert_eq!(numbers(&timeline), [3, 4]);
        assert_eq!(timeline.skipped_frames, 0);
        assert_eq!(
            column(&timeline, |slice| slice.start_ns),
            [90, 90, 100, 120, 120, 130]
        );
        assert_eq!(
            column(&timeline, |slice| slice.duration_ns),
            [30, 10, 20, 30, 10, 20]
        );
    }

    #[test]
    fn a_frame_whose_start_was_overwritten_is_left_out() {
        let timeline = recorded(11, Track::ALL, || five_frames(3));
        assert_eq!(timeline.skipped_frames, 1);
        assert_eq!(numbers(&timeline), [1, 2]);
        assert_eq!(timeline.slices.len(), 6);
        assert_eq!(timeline.start_ns, 30);
    }

    #[test]
    fn an_open_frame_is_left_out_of_a_snapshot() {
        begin(64, Track::ALL);
        {
            let _frame = frame(1);
            spent(Name::Tick, 5);
        }
        let open = frame(2);
        {
            let _tick = span(Name::Tick);
            spent(Name::World, 5);
            counter(Name::ActiveChunks, 1);
        }
        let timeline = Timeline::of(&snapshot().expect("recording"));
        assert_eq!(numbers(&timeline), [1]);
        assert_eq!(timeline.skipped_frames, 1);
        assert_eq!(timeline.slices.len(), 2);
        assert!(timeline.samples.is_empty());
        drop(open);
        let timeline = Timeline::of(&stop().expect("recording"));
        assert_eq!(numbers(&timeline), [1, 2]);
    }

    #[test]
    fn a_long_span_keeps_its_duration() {
        let timeline = recorded(64, Track::ALL, || {
            let _frame = frame(1);
            spent(Name::Map, 10_000_000_000);
        });
        assert_eq!(
            column(&timeline, |slice| slice.duration_ns),
            [10_000_000_000, 10_000_000_000]
        );
        assert_eq!(timeline.end_ns, 10_000_000_000);
    }

    #[test]
    fn masked_tracks_and_pauses_leave_no_hole_in_the_depth() {
        let timeline = recorded(64, Track::ALL & !Track::SIMULATION.bit(), || {
            let _frame = frame(1);
            {
                let _tick = span(Name::Tick);
                counter(Name::ActiveChunks, 1);
                spent(Name::Terrain, 2);
            }
            {
                let _outer = span(Name::WorldDraw);
                let first = pause();
                {
                    let _second = pause();
                    spent(Name::Text, 1);
                }
                spent(Name::Text, 1);
                counter(Name::DrawCommands, 2);
                mark(Name::TickNumber, 3);
                interval(Track::NETWORK, Name::Stall, 1, 2);
                drop(first);
                spent(Name::UnitsDraw, 3);
            }
            spent(Name::Hud, 3);
            counter(Name::DrawCommands, 4);
        });
        assert_eq!(
            column(&timeline, |slice| slice.name),
            [
                Name::Frame,
                Name::Terrain,
                Name::WorldDraw,
                Name::UnitsDraw,
                Name::Hud
            ]
            .map(Name::index)
        );
        assert_eq!(column(&timeline, |slice| slice.depth), [0, 1, 1, 2, 1]);
        assert_eq!(
            column(&timeline, |slice| slice.parent),
            [None, Some(0), Some(0), Some(2), Some(0)]
        );
        assert_eq!(timeline.samples.len(), 1);
        assert_eq!(timeline.samples[0].value, 4);
        assert_eq!(timeline.samples[0].slice, Some(0));
        assert!(timeline.marks.is_empty());
        assert!(timeline.intervals.is_empty());
    }

    #[test]
    fn a_span_from_a_previous_recording_is_ignored() {
        begin(64, Track::ALL);
        let old = span(Name::Tick);
        let old_pause = pause();
        begin(64, Track::ALL);
        let recording = {
            let _frame = frame(1);
            let new_pause = pause();
            drop(old_pause);
            spent(Name::Text, 1);
            drop(new_pause);
            drop(old);
            spent(Name::World, 5);
            drop(_frame);
            stop().expect("recording")
        };
        assert_eq!(recording.events.len(), 3);
        let timeline = Timeline::of(&recording);
        assert_eq!(column(&timeline, |slice| slice.depth), [0, 1]);
        assert_eq!(column(&timeline, |slice| slice.parent), [None, Some(0)]);
    }

    #[test]
    fn counters_belong_to_the_innermost_open_span() {
        let timeline = recorded(64, Track::ALL, || {
            {
                let _frame = frame(1);
                counter(Name::DrawCommands, 1);
                wait(1);
                let _terrain = span(Name::Terrain);
                counter(Name::DrawCommands, 2);
                wait(1);
                {
                    let _colors = span(Name::Colors);
                    counter(Name::DrawCommands, 3);
                    wait(1);
                }
                counter(Name::DrawCommands, 4);
                wait(1);
            }
            counter_on(Track::peer(1), Name::DrawCommands, 5);
        });
        let values: Vec<u32> = timeline.samples.iter().map(|sample| sample.value).collect();
        assert_eq!(values, [1, 2, 3, 4, 5]);
        let owners: Vec<_> = timeline.samples.iter().map(|sample| sample.slice).collect();
        assert_eq!(owners, [Some(0), Some(1), Some(2), Some(1), None]);
        assert_eq!(timeline.samples[3].frame, Some(0));
        assert_eq!(timeline.samples[4].frame, None);
        assert_eq!(timeline.samples[4].track, Track::peer(1).0);
    }

    #[test]
    fn a_nesting_deeper_than_sixteen_levels_keeps_the_tree_straight() {
        let timeline = recorded(64, Track::ALL, || {
            let _frame = frame(1);
            let mut open = Vec::new();
            for _ in 0..20 {
                open.push(span(Name::Tick));
                wait(1);
            }
            counter(Name::ActiveChunks, 1);
            while let Some(innermost) = open.pop() {
                drop(innermost);
            }
            spent(Name::World, 2);
        });
        let mut depths: Vec<u8> = (0..16).collect();
        depths.push(1);
        assert_eq!(column(&timeline, |slice| slice.depth), depths);
        let mut parents: Vec<Option<usize>> = vec![None];
        parents.extend((0..15).map(Some));
        parents.push(Some(0));
        assert_eq!(column(&timeline, |slice| slice.parent), parents);
        assert_eq!(timeline.samples[0].slice, Some(14));
    }

    #[test]
    fn intervals_stand_apart_from_the_stack() {
        let timeline = recorded(64, Track::ALL, || {
            {
                let _frame = frame(1);
                let _tick = span(Name::Tick);
                interval(Track::NETWORK, Name::Stall, 100, 250);
                wait(5);
            }
            interval(Track::peer(0), Name::Order, 5, 10_000_000_005);
        });
        assert_eq!(column(&timeline, |slice| slice.parent), [None, Some(0)]);
        let intervals: Vec<_> = timeline
            .intervals
            .iter()
            .map(|one| (one.name, one.track, one.start_ns, one.duration_ns))
            .collect();
        assert_eq!(
            intervals,
            [
                (Name::Order.index(), 8, 5, 10_000_000_000),
                (Name::Stall.index(), 3, 100, 150)
            ]
        );
        assert_eq!((timeline.start_ns, timeline.end_ns), (0, 10_000_000_005));
    }

    #[test]
    fn marks_keep_their_value_and_time() {
        let timeline = recorded(64, Track::ALL, || {
            let _frame = frame(1);
            wait(3);
            mark(Name::TickNumber, 42);
            wait(4);
            mark_on(Track::peer(1), Name::TickNumber, 43);
        });
        let marks: Vec<_> = timeline
            .marks
            .iter()
            .map(|mark| (mark.at_ns, mark.value, mark.track, mark.slice, mark.frame))
            .collect();
        assert_eq!(
            marks,
            [(3, 42, 1, Some(0), Some(0)), (7, 43, 9, Some(0), Some(0))]
        );
        assert!(timeline.samples.is_empty());
    }

    #[test]
    fn a_snapshot_copies_without_stopping() {
        begin(0, Track::ALL);
        mark(Name::TickNumber, 1);
        mark(Name::TickNumber, 2);
        let copy = snapshot().expect("recording");
        assert_eq!((copy.events.len(), copy.dropped), (1, 1));
        assert_eq!(copy.events[0].value, 2);
        wait(9);
        assert_eq!(now(), Some(9));
        assert!(stop().is_some());
        assert_eq!(now(), None);
    }

    #[test]
    fn recent_frames_name_the_heaviest_item_of_the_last_late_frame() {
        begin(64, Track::ALL);
        {
            let _frame = frame(1);
            spent(Name::Tick, 5 * MS);
        }
        {
            let _frame = frame(2);
            wait(3 * MS);
            {
                let _tick = span(Name::Tick);
                wait(2 * MS);
                spent(Name::Placement, 7 * MS);
                wait(2 * MS);
                spent(Name::Placement, 5 * MS);
            }
            wait(MS);
            spent(Name::ScreenWait, 30 * MS);
        }
        {
            let _frame = frame(3);
            spent(Name::Tick, 5 * MS);
        }
        let recent = recent();
        stop();
        assert_eq!(recent.work_ns, [5 * MS, 20 * MS, 5 * MS]);
        assert_eq!(
            recent.late,
            Some(LateFrame {
                number: 2,
                work_ns: 20 * MS,
                name: Name::Placement,
                own_ns: 12 * MS,
            })
        );
    }

    #[test]
    fn a_late_frame_with_nothing_else_names_its_root() {
        begin(64, Track::ALL);
        {
            let _frame = frame(4);
            wait(18 * MS);
            spent(Name::ScreenWait, MS);
        }
        let late = recent().late;
        stop();
        assert_eq!(
            late,
            Some(LateFrame {
                number: 4,
                work_ns: 18 * MS,
                name: Name::Frame,
                own_ns: 18 * MS,
            })
        );
    }

    #[test]
    fn recent_frames_survive_a_ring_overflow_inside_the_frame() {
        begin(4, Track::ALL);
        {
            let _frame = frame(1);
            spent(Name::Tick, MS);
        }
        {
            let _frame = frame(2);
            spent(Name::ScreenWait, 30 * MS);
            for _ in 0..10 {
                spent(Name::Text, MS);
            }
            spent(Name::Placement, 12 * MS);
        }
        let recent = recent();
        stop();
        assert_eq!(recent.work_ns, [MS, 22 * MS]);
        let late = recent.late.expect("late frame");
        assert_eq!((late.name, late.own_ns), (Name::Placement, 12 * MS));
    }

    #[test]
    fn simulated_peers_do_not_count_as_frame_work() {
        begin(64, Track::ALL);
        let play = |number, peers, own| {
            let _frame = frame(number);
            spent(Name::Placement, own);
            spent(Name::SimulatedPeers, peers);
        };
        play(1, 8 * MS, 12 * MS);
        assert_eq!(recent().work_ns, [12 * MS]);
        assert_eq!(recent().late, None);
        {
            let _frame = frame(2);
            let _wait = span(Name::ScreenWait);
            wait(MS);
            spent(Name::SimulatedPeers, 3 * MS);
        }
        {
            let _frame = frame(3);
            let _peers = span(Name::SimulatedPeers);
            spent(Name::ScreenWait, 3 * MS);
            spent(Name::SimulatedPeers, 2 * MS);
            wait(MS);
        }
        play(4, 40 * MS, 18 * MS);
        let recent = recent();
        let timeline = Timeline::of(&stop().expect("recording"));
        assert_eq!(recent.work_ns, [12 * MS, 0, 0, 18 * MS]);
        assert_eq!(
            recent
                .late
                .map(|late| (late.number, late.name, late.own_ns)),
            Some((4, Name::Placement, 18 * MS))
        );
        let waits: Vec<u64> = timeline.frames.iter().map(|frame| frame.wait_ns).collect();
        assert_eq!(waits, [8 * MS, 4 * MS, 6 * MS, 40 * MS]);
        let work: Vec<u64> = timeline
            .frames
            .iter()
            .map(|frame| frame.work_ns())
            .collect();
        assert_eq!(work, recent.work_ns);
    }

    #[test]
    fn recent_frames_keep_the_last_hundred_and_twenty() {
        begin(16, Track::ALL);
        for number in 0..130 {
            let _frame = frame(number);
            wait(u64::from(number));
        }
        let recent = recent();
        stop();
        assert_eq!(recent.work_ns, (10..130).collect::<Vec<u64>>());
        assert_eq!(recent.late, None);
    }
}
