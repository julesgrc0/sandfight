use std::collections::BTreeSet;

use sf_profile::{Recording, Sample, Timeline};

use super::report::{key_of, track_label};

const INTERVAL_ROWS: u32 = 100;

fn quoted(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}

fn microseconds(ns: u64) -> String {
    format!("{}.{:03}", ns / 1_000, ns % 1_000)
}

fn event(name: &str, phase: &str, tid: u32, fields: &str) -> String {
    format!(
        "{{\"name\":{},\"ph\":\"{phase}\",\"pid\":1,\"tid\":{tid},{fields}}}",
        quoted(name)
    )
}

fn complete(name: &str, tid: u32, start_ns: u64, duration_ns: u64) -> String {
    let fields = format!(
        "\"ts\":{},\"dur\":{}",
        microseconds(start_ns),
        microseconds(duration_ns)
    );
    event(name, "X", tid, &fields)
}

fn instant(name: &str, tid: u32, at_ns: u64, value: u32) -> String {
    let fields = format!(
        "\"ts\":{},\"s\":\"t\",\"args\":{{\"value\":{value}}}",
        microseconds(at_ns)
    );
    event(name, "i", tid, &fields)
}

fn track_names(recording: &Recording, rows: &BTreeSet<u32>) -> impl Iterator<Item = String> {
    rows.iter().map(|&tid| {
        let label = track_label(recording, (tid % INTERVAL_ROWS) as u8);
        let label = if tid < INTERVAL_ROWS {
            label
        } else {
            format!("{label} (intervalles)")
        };
        let fields = format!("\"args\":{{\"name\":{}}}", quoted(&label));
        event("thread_name", "M", tid, &fields)
    })
}

fn counter_name(recording: &Recording, sample: &Sample) -> String {
    let key = key_of(recording, sample.name);
    let home = recording.names.get(usize::from(sample.name));
    if home.is_some_and(|name| name.track != sample.track) {
        format!("{key} ({})", track_label(recording, sample.track))
    } else {
        key.to_string()
    }
}

pub fn chrome_trace(recording: &Recording, timeline: &Timeline) -> String {
    let mut rows = BTreeSet::new();
    let mut row = |tid: u32| {
        rows.insert(tid);
        tid
    };
    let mut events = Vec::new();
    for slice in &timeline.slices {
        events.push(complete(
            key_of(recording, slice.name),
            row(u32::from(slice.track)),
            slice.start_ns,
            slice.duration_ns,
        ));
    }
    for interval in &timeline.intervals {
        events.push(complete(
            key_of(recording, interval.name),
            row(u32::from(interval.track) + INTERVAL_ROWS),
            interval.start_ns,
            interval.duration_ns,
        ));
    }
    for sample in &timeline.samples {
        let fields = format!(
            "\"ts\":{},\"args\":{{\"value\":{}}}",
            microseconds(sample.at_ns),
            sample.value
        );
        events.push(event(
            &counter_name(recording, sample),
            "C",
            row(u32::from(sample.track)),
            &fields,
        ));
    }
    for mark in &timeline.marks {
        events.push(instant(
            key_of(recording, mark.name),
            row(u32::from(mark.track)),
            mark.at_ns,
            mark.value,
        ));
    }
    for frame in &timeline.frames {
        events.push(instant(
            &format!("image {}", frame.number),
            row(u32::from(timeline.slices[frame.root].track)),
            frame.start_ns,
            frame.number,
        ));
    }
    let lines: Vec<String> = track_names(recording, &rows).chain(events).collect();
    format!(
        "{{\"traceEvents\": [\n{}\n], \"displayTimeUnit\": \"ms\"}}\n",
        lines.join(",\n")
    )
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::profile::sample::{self, Builder, Part, span};

    fn events(recording: &Recording) -> Vec<Value> {
        let trace = chrome_trace(recording, &Timeline::of(recording));
        let trace: Value = serde_json::from_str(&trace).expect("valid JSON");
        assert_eq!(trace["displayTimeUnit"], "ms");
        trace["traceEvents"].as_array().expect("events").clone()
    }

    fn of_phase<'a>(events: &'a [Value], phase: &str) -> Vec<&'a Value> {
        events.iter().filter(|event| event["ph"] == phase).collect()
    }

    #[test]
    fn the_trace_has_one_event_per_span_counter_and_mark() {
        let recording = sample::recording();
        let timeline = Timeline::of(&recording);
        let events = events(&recording);
        assert_eq!(of_phase(&events, "X").len(), timeline.slices.len());
        assert_eq!(of_phase(&events, "C").len(), timeline.samples.len());
        assert_eq!(
            of_phase(&events, "i").len(),
            timeline.marks.len() + timeline.frames.len()
        );
        assert_eq!(of_phase(&events, "M").len(), 4);
        assert!(events.iter().all(|event| event["pid"] == 1));
    }

    #[test]
    fn times_are_in_microseconds_with_three_decimals() {
        let recording = Builder::new()
            .frame(1, span("image", 1_500, vec![]))
            .build();
        let trace = chrome_trace(&recording, &Timeline::of(&recording));
        assert!(trace.contains("\"ts\":0.000,\"dur\":1500.000"), "{trace}");
    }

    #[test]
    fn counters_of_two_peers_stay_apart() {
        let recording = Builder::new()
            .track(8, "Hôte")
            .track(9, "Pair 1")
            .loose(Part::Count("reseau.tampon", "ticks", 1))
            .loose(Part::CountOn("reseau.tampon", 8, 2))
            .loose(Part::CountOn("reseau.tampon", 9, 3))
            .build();
        let events = events(&recording);
        let counters: Vec<(&Value, &Value)> = of_phase(&events, "C")
            .iter()
            .map(|event| (&event["name"], &event["args"]["value"]))
            .collect();
        assert_eq!(
            counters,
            [
                (&Value::from("reseau.tampon"), &Value::from(1)),
                (&Value::from("reseau.tampon (Hôte)"), &Value::from(2)),
                (&Value::from("reseau.tampon (Pair 1)"), &Value::from(3)),
            ]
        );
    }

    #[test]
    fn overlapping_intervals_get_their_own_row() {
        let events = events(&sample::without_frames());
        let intervals = of_phase(&events, "X");
        assert_eq!(intervals.len(), 3);
        assert_eq!(intervals[0]["tid"], 108);
        assert_eq!(intervals[0]["dur"], 40_000.0);
        let names: Vec<&Value> = of_phase(&events, "M")
            .iter()
            .map(|event| &event["args"]["name"])
            .collect();
        assert!(names.contains(&&Value::from("Hôte (intervalles)")));
        assert!(names.contains(&&Value::from("Réseau")));
    }
}
