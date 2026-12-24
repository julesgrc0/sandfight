use crate::Recording;
use crate::event::{COUNTER, FRAME_START, INTERVAL, LONG_INTERVAL, LONG_SPAN, MARK, SPAN};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Timeline {
    pub frames: Vec<Frame>,
    pub slices: Vec<Slice>,
    pub samples: Vec<Sample>,
    pub marks: Vec<Sample>,
    pub intervals: Vec<Interval>,
    pub start_ns: u64,
    pub end_ns: u64,
    pub skipped_frames: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub number: u32,
    pub root: usize,
    pub start_ns: u64,
    pub duration_ns: u64,
    pub wait_ns: u64,
}

impl Frame {
    pub fn work_ns(&self) -> u64 {
        self.duration_ns.saturating_sub(self.wait_ns)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slice {
    pub name: u16,
    pub track: u8,
    pub depth: u8,
    pub start_ns: u64,
    pub duration_ns: u64,
    pub self_ns: u64,
    pub parent: Option<usize>,
    pub frame: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub name: u16,
    pub track: u8,
    pub at_ns: u64,
    pub value: u32,
    pub slice: Option<usize>,
    pub frame: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interval {
    pub name: u16,
    pub track: u8,
    pub start_ns: u64,
    pub duration_ns: u64,
}

#[derive(Clone, Copy)]
enum Image {
    Inside,
    Root(u32),
    Unstarted,
}

struct Node {
    slice: Slice,
    image: Image,
}

#[derive(Default)]
struct Tree {
    nodes: Vec<Node>,
    samples: Vec<Sample>,
    marks: Vec<Sample>,
    intervals: Vec<Interval>,
    skipped_frames: usize,
}

impl Tree {
    fn of(recording: &Recording) -> Tree {
        let root_name = recording.index_of("image");
        let mut tree = Tree::default();
        let mut ancestors: Vec<usize> = Vec::new();
        let mut unstarted: Option<usize> = None;
        for event in recording.events.iter().rev() {
            let depth = usize::from(event.depth());
            match event.sort_of() {
                SPAN | LONG_SPAN => {
                    ancestors.truncate(depth);
                    if ancestors.len() < depth {
                        continue;
                    }
                    if ancestors
                        .last()
                        .is_some_and(|&parent| event.at_ns < tree.nodes[parent].slice.start_ns)
                    {
                        continue;
                    }
                    let index = tree.nodes.len();
                    let is_root = Some(event.name) == root_name;
                    tree.nodes.push(Node {
                        slice: Slice {
                            name: event.name,
                            track: event.track,
                            depth: event.depth(),
                            start_ns: event.at_ns,
                            duration_ns: event.duration_ns(),
                            self_ns: event.duration_ns(),
                            parent: ancestors.last().copied(),
                            frame: None,
                        },
                        image: if is_root {
                            Image::Unstarted
                        } else {
                            Image::Inside
                        },
                    });
                    ancestors.push(index);
                    if is_root && unstarted.replace(index).is_some() {
                        tree.skipped_frames += 1;
                    }
                }
                sort @ (COUNTER | MARK) => {
                    ancestors.truncate(depth);
                    if ancestors.len() < depth {
                        continue;
                    }
                    let points = if sort == COUNTER {
                        &mut tree.samples
                    } else {
                        &mut tree.marks
                    };
                    points.push(Sample {
                        name: event.name,
                        track: event.track,
                        at_ns: event.at_ns,
                        value: event.value,
                        slice: ancestors.last().copied(),
                        frame: None,
                    });
                }
                INTERVAL | LONG_INTERVAL => tree.intervals.push(Interval {
                    name: event.name,
                    track: event.track,
                    start_ns: event.at_ns,
                    duration_ns: event.duration_ns(),
                }),
                FRAME_START => {
                    ancestors.truncate(depth);
                    match unstarted.take() {
                        Some(root) => tree.nodes[root].image = Image::Root(event.value),
                        None => tree.skipped_frames += 1,
                    }
                }
                _ => {}
            }
        }
        if unstarted.is_some() {
            tree.skipped_frames += 1;
        }
        tree
    }

    fn kept(&self) -> Vec<bool> {
        let mut kept: Vec<bool> = Vec::with_capacity(self.nodes.len());
        for node in &self.nodes {
            let keep = match node.image {
                Image::Root(_) => true,
                Image::Unstarted => false,
                Image::Inside => node.slice.parent.is_none_or(|parent| kept[parent]),
            };
            kept.push(keep);
        }
        kept
    }
}

fn placed(points: Vec<Sample>, places: &[Option<usize>], slices: &[Slice]) -> Vec<Sample> {
    let mut placed: Vec<Sample> = points
        .into_iter()
        .rev()
        .filter_map(|point| {
            let slice = match point.slice {
                Some(node) => Some(places[node]?),
                None => None,
            };
            Some(Sample {
                slice,
                frame: slice.and_then(|slice| slices[slice].frame),
                ..point
            })
        })
        .collect();
    placed.sort_by_key(|point| point.at_ns);
    placed
}

impl Timeline {
    pub fn of(recording: &Recording) -> Timeline {
        let tree = Tree::of(recording);
        let kept = tree.kept();
        let mut order: Vec<usize> = (0..tree.nodes.len())
            .rev()
            .filter(|&node| kept[node])
            .collect();
        order.sort_by_key(|&node| {
            let slice = &tree.nodes[node].slice;
            (slice.start_ns, slice.depth)
        });
        let mut places = vec![None; tree.nodes.len()];
        for (place, &node) in order.iter().enumerate() {
            places[node] = Some(place);
        }

        let idle_names = ["image.attente", "reseau.simules"].map(|key| recording.index_of(key));
        let mut idle: Vec<bool> = Vec::with_capacity(order.len());
        let mut slices: Vec<Slice> = Vec::with_capacity(order.len());
        let mut frames: Vec<Frame> = Vec::new();
        for &node in &order {
            let Node { mut slice, image } = tree.nodes[node];
            slice.parent = slice.parent.and_then(|parent| places[parent]);
            slice.frame = match image {
                Image::Root(number) => {
                    frames.push(Frame {
                        number,
                        root: slices.len(),
                        start_ns: slice.start_ns,
                        duration_ns: slice.duration_ns,
                        wait_ns: 0,
                    });
                    Some(frames.len() - 1)
                }
                _ => slice.parent.and_then(|parent| slices[parent].frame),
            };
            if let Some(parent) = slice.parent {
                slices[parent].self_ns = slices[parent].self_ns.saturating_sub(slice.duration_ns);
            }
            let inside_idle = slice.parent.is_some_and(|parent| idle[parent]);
            let is_idle = idle_names.contains(&Some(slice.name));
            idle.push(inside_idle || is_idle);
            if let Some(frame) = slice.frame
                && is_idle
                && !inside_idle
            {
                frames[frame].wait_ns += slice.duration_ns;
            }
            slices.push(slice);
        }

        let samples = placed(tree.samples, &places, &slices);
        let marks = placed(tree.marks, &places, &slices);
        let mut intervals = tree.intervals;
        intervals.reverse();
        intervals.sort_by_key(|interval| interval.start_ns);

        let spans = slices
            .iter()
            .map(|slice| (slice.start_ns, slice.duration_ns))
            .chain(samples.iter().chain(&marks).map(|point| (point.at_ns, 0)))
            .chain(
                intervals
                    .iter()
                    .map(|interval| (interval.start_ns, interval.duration_ns)),
            );
        let bounds = spans
            .map(|(start_ns, duration_ns)| (start_ns, start_ns.saturating_add(duration_ns)))
            .reduce(|(start, end), (from, to)| (start.min(from), end.max(to)));
        let (start_ns, end_ns) = bounds.unwrap_or_default();

        Timeline {
            frames,
            slices,
            samples,
            marks,
            intervals,
            start_ns,
            end_ns,
            skipped_frames: tree.skipped_frames,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Event, NameInfo, Shape, Track};

    fn event(at_ns: u64, name: u16, kind: u8, value: u32) -> Event {
        Event {
            at_ns,
            value,
            name,
            track: 0,
            kind,
        }
    }

    fn small_recording() -> Recording {
        let names = [
            ("image", Shape::Span),
            ("image.attente", Shape::Span),
            ("rendu.terrain", Shape::Span),
            ("simulation.chunks", Shape::Counter),
            ("simulation.numero", Shape::Mark),
            ("reseau.blocage", Shape::Interval),
        ]
        .into_iter()
        .map(|(key, shape)| NameInfo {
            key: key.to_string(),
            track: Track::IMAGE.0,
            shape,
            unit: String::new(),
        })
        .collect();
        let events = (1..=2u32)
            .flat_map(|number| {
                let start = u64::from(number) * 1_000;
                [
                    event(start, 0, FRAME_START, number),
                    event(start + 20, 2, 0x20 | SPAN, 10),
                    event(start + 25, 3, 0x20 | COUNTER, 7),
                    event(start + 10, 1, 0x10 | SPAN, 30),
                    event(start + 50, 4, 0x10 | MARK, 1),
                    event(start + 60, 5, INTERVAL, 40),
                    event(start + 70, 5, LONG_INTERVAL, 2),
                    event(start, 0, SPAN, 100),
                ]
            })
            .collect();
        Recording {
            names,
            events,
            ..Recording::default()
        }
    }

    #[test]
    fn a_child_older_than_its_parent_is_left_out() {
        let recording = Recording {
            events: vec![event(5, 1, 0x10, 1), event(10, 1, SPAN, 5)],
            ..Recording::default()
        };
        let timeline = Timeline::of(&recording);
        assert_eq!(timeline.slices.len(), 1);
        assert_eq!(timeline.slices[0].start_ns, 10);
    }

    #[test]
    fn an_altered_byte_never_panics() {
        let recording = small_recording();
        let timeline = Timeline::of(&recording);
        assert_eq!(timeline.frames.len(), 2);
        assert_eq!(timeline.slices.len(), 6);
        assert_eq!(timeline.samples.len(), 2);
        assert_eq!(timeline.marks.len(), 2);
        assert_eq!(timeline.intervals.len(), 4);
        let bytes = recording.encode();
        for position in 0..bytes.len() {
            for mask in [0x01, 0x80, 0xFF] {
                let mut altered = bytes.clone();
                altered[position] ^= mask;
                if let Ok(recording) = Recording::parse(&altered) {
                    Timeline::of(&recording);
                }
            }
        }
    }
}
