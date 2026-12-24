use anyhow::{Result, bail};
use serde_json::{Value, json};
use sf_profile::{FRAME_BUDGET_NS, Recording, Shape, Timeline};

use super::report::{WorkTimes, tick_of, track_label, work_times};

const TEMPLATE: &str = include_str!("../../assets/profile-viewer.html");
const TITLE: &str = "{{titre}}";
const DATA: &str = "{{donnees}}";
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let mut group = [0u8; 4];
        group[1..=chunk.len()].copy_from_slice(chunk);
        let bits = u32::from_be_bytes(group);
        for place in 0..4 {
            text.push(if place <= chunk.len() {
                char::from(ALPHABET[(bits >> (18 - 6 * place)) as usize & 63])
            } else {
                '='
            });
        }
    }
    text
}

fn column<const SIZE: usize>(values: impl Iterator<Item = [u8; SIZE]>) -> Value {
    Value::String(base64(&values.flatten().collect::<Vec<u8>>()))
}

fn bounded(ns: u64) -> [u8; 4] {
    u32::try_from(ns).unwrap_or(u32::MAX).to_le_bytes()
}

fn place(index: Option<usize>) -> [u8; 4] {
    index
        .and_then(|index| i32::try_from(index).ok())
        .unwrap_or(-1)
        .to_le_bytes()
}

fn since(timeline: &Timeline, at_ns: u64) -> [u8; 8] {
    (at_ns.saturating_sub(timeline.start_ns) as f64).to_le_bytes()
}

fn rows(timeline: &Timeline) -> Vec<u8> {
    let mut rows: Vec<u8> = Vec::with_capacity(timeline.slices.len());
    for slice in &timeline.slices {
        let mut ancestor = slice.parent;
        while let Some(index) = ancestor
            && timeline.slices[index].track != slice.track
        {
            ancestor = timeline.slices[index].parent;
        }
        rows.push(ancestor.map_or(0, |index| rows[index].saturating_add(1)));
    }
    rows
}

fn frames(recording: &Recording, timeline: &Timeline) -> Value {
    let frames = || timeline.frames.iter();
    let tick = |root: usize| {
        tick_of(recording, timeline, &timeline.slices[root])
            .and_then(|tick| i32::try_from(tick).ok())
            .unwrap_or(-1)
    };
    json!({
        "numero": column(frames().map(|frame| frame.number.to_le_bytes())),
        "tick": column(frames().map(|frame| tick(frame.root).to_le_bytes())),
        "racine": column(frames().map(|frame| place(Some(frame.root)))),
        "debut": column(frames().map(|frame| since(timeline, frame.start_ns))),
        "duree": column(frames().map(|frame| bounded(frame.duration_ns))),
        "travail": column(frames().map(|frame| bounded(frame.work_ns()))),
    })
}

fn spans(timeline: &Timeline, times: &WorkTimes) -> Value {
    let slices = || timeline.slices.iter();
    json!({
        "debut": column(slices().map(|slice| since(timeline, slice.start_ns))),
        "duree": column(slices().map(|slice| bounded(slice.duration_ns))),
        "propre": column(slices().map(|slice| bounded(slice.self_ns))),
        "travail": column(times.work_ns.iter().map(|&ns| bounded(ns))),
        "attente": column(times.idle.iter().map(|&idle| [u8::from(idle)])),
        "parent": column(slices().map(|slice| place(slice.parent))),
        "image": column(slices().map(|slice| place(slice.frame))),
        "nom": column(slices().map(|slice| slice.name.to_le_bytes())),
        "piste": column(slices().map(|slice| [slice.track])),
        "rangee": column(rows(timeline).into_iter().map(|row| [row])),
    })
}

fn points(timeline: &Timeline, points: &[sf_profile::Sample]) -> Value {
    let points = || points.iter();
    json!({
        "debut": column(points().map(|point| since(timeline, point.at_ns))),
        "valeur": column(points().map(|point| point.value.to_le_bytes())),
        "portee": column(points().map(|point| place(point.slice))),
        "nom": column(points().map(|point| point.name.to_le_bytes())),
        "piste": column(points().map(|point| [point.track])),
    })
}

fn intervals(timeline: &Timeline) -> Value {
    let intervals = || timeline.intervals.iter();
    json!({
        "debut": column(intervals().map(|interval| since(timeline, interval.start_ns))),
        "duree": column(intervals().map(|interval| (interval.duration_ns as f64).to_le_bytes())),
        "nom": column(intervals().map(|interval| interval.name.to_le_bytes())),
        "piste": column(intervals().map(|interval| [interval.track])),
    })
}

fn tracks(recording: &Recording, timeline: &Timeline) -> Vec<(u8, String)> {
    let mut numbers: Vec<u8> = recording.tracks.iter().map(|track| track.0).collect();
    numbers.extend(timeline.slices.iter().map(|slice| slice.track));
    numbers.extend(timeline.samples.iter().map(|sample| sample.track));
    numbers.extend(timeline.intervals.iter().map(|interval| interval.track));
    numbers.sort_unstable();
    numbers.dedup();
    numbers
        .into_iter()
        .map(|number| (number, track_label(recording, number)))
        .collect()
}

fn shape_word(shape: Shape) -> &'static str {
    match shape {
        Shape::Span => "portee",
        Shape::Interval => "intervalle",
        Shape::Counter => "compteur",
        Shape::Mark => "marque",
    }
}

fn profile(name: &str, recording: &Recording) -> Value {
    let timeline = Timeline::of(recording);
    let times = work_times(recording, &timeline);
    let names: Vec<Value> = recording
        .names
        .iter()
        .map(|name| {
            json!({
                "cle": name.key,
                "piste": name.track,
                "forme": shape_word(name.shape),
                "unite": name.unit,
            })
        })
        .collect();
    json!({
        "nom": name,
        "info": recording.info,
        "noms": names,
        "pistes": tracks(recording, &timeline),
        "duree": timeline.end_ns.saturating_sub(timeline.start_ns),
        "images": frames(recording, &timeline),
        "portees": spans(&timeline, &times),
        "compteurs": points(&timeline, &timeline.samples),
        "marques": points(&timeline, &timeline.marks),
        "intervalles": intervals(&timeline),
        "ignorees": timeline.skipped_frames,
        "perdus": recording.dropped,
    })
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn filled(template: &str, title: &str, data: &str) -> Result<String> {
    let parts = template
        .split_once(TITLE)
        .and_then(|(head, rest)| Some((head, rest.split_once(DATA)?)));
    let Some((head, (middle, tail))) = parts else {
        bail!("gabarit sans les repères {TITLE} puis {DATA}");
    };
    Ok([head, title, middle, data, tail].concat())
}

pub fn page(recordings: &[(String, Recording)]) -> Result<String> {
    if !(1..=2).contains(&recordings.len()) {
        bail!("la page montre un ou deux enregistrements");
    }
    let names: Vec<&str> = recordings.iter().map(|(name, _)| name.as_str()).collect();
    let profiles: Vec<Value> = recordings
        .iter()
        .map(|(name, recording)| profile(name, recording))
        .collect();
    let data = json!({ "budget": FRAME_BUDGET_NS, "profils": profiles });
    filled(
        TEMPLATE,
        &escaped(&names.join(" et ")),
        &data.to_string().replace('<', "\\u003c"),
    )
}

#[cfg(test)]
mod tests {
    use super::super::sample::{Builder, Part, recording, span};
    use super::*;

    const LONG_INTERVAL: u8 = 3;
    const OPENING: &str = r#"<script type="application/json" id="donnees">"#;

    fn embedded(page: &str) -> Value {
        let (_, after) = page.split_once(OPENING).expect("data tag");
        let (data, _) = after.split_once("</script>").expect("closed data tag");
        serde_json::from_str(data).expect("valid data")
    }

    #[test]
    fn the_page_embeds_the_data_once() {
        let page = page(&[("partie.sfprof".to_string(), recording())]).expect("page");
        assert_eq!(page.matches(OPENING).count(), 1);
        assert!(!page.contains(TITLE) && !page.contains(DATA));
        let data = embedded(&page);
        assert_eq!(data["profils"].as_array().map(Vec::len), Some(1));
        assert_eq!(data["profils"][0]["nom"], "partie.sfprof");
        let numbers = data["profils"][0]["images"]["numero"].as_str();
        assert_eq!(numbers.map(str::len), Some((121 * 4_usize).div_ceil(3) * 4));
    }

    #[test]
    fn a_hostile_value_cannot_close_the_script_tag() {
        let hostile = "</script><script>alert(1)</script>";
        let recording = Builder::new().info("jeu", hostile).build();
        let page = page(&[("<b>.sfprof".to_string(), recording)]).expect("page");
        assert!(!page.contains(hostile));
        assert!(!page.contains("<b>"));
        assert!(page.contains("&lt;b&gt;.sfprof"));
        assert_eq!(embedded(&page)["profils"][0]["info"][0][1], hostile);
    }

    #[test]
    fn rows_count_only_ancestors_of_the_same_track() {
        let recording = Builder::new()
            .frame(
                1,
                span(
                    "image",
                    100,
                    vec![span(
                        "image.ticks",
                        80,
                        vec![span(
                            "simulation.tick",
                            60,
                            vec![
                                span("simulation.monde", 20, vec![]),
                                Part::Span("image.effets", 1_000, vec![]),
                            ],
                        )],
                    )],
                ),
            )
            .build();
        let timeline = Timeline::of(&recording);
        let keys: Vec<(&str, u8)> = timeline
            .slices
            .iter()
            .map(|slice| super::super::report::key_of(&recording, slice.name))
            .zip(rows(&timeline))
            .collect();
        for expected in [
            ("image", 0),
            ("image.ticks", 1),
            ("simulation.tick", 0),
            ("simulation.monde", 1),
            ("image.effets", 2),
        ] {
            assert!(keys.contains(&expected), "{expected:?} in {keys:?}");
        }
    }

    #[test]
    fn a_long_interval_keeps_its_duration() {
        let mut recording = Builder::new().interval("reseau.blocage", 9, 0, 1).build();
        let event = recording.events.last_mut().expect("interval event");
        event.kind = LONG_INTERVAL;
        event.value = 6_000_000;
        let page = page(&[("coupure.sfprof".to_string(), recording)]).expect("page");
        assert_eq!(
            embedded(&page)["profils"][0]["intervalles"]["duree"],
            base64(&6e9_f64.to_le_bytes())
        );
    }

    #[test]
    fn two_recordings_share_one_page() {
        let page = page(&[
            ("avant.sfprof".to_string(), recording()),
            ("apres.sfprof".to_string(), recording()),
        ])
        .expect("page");
        assert!(page.contains("<title>avant.sfprof et apres.sfprof</title>"));
        assert_eq!(page.matches(OPENING).count(), 1);
        let data = embedded(&page);
        assert_eq!(data["profils"][0]["nom"], "avant.sfprof");
        assert_eq!(data["profils"][1]["nom"], "apres.sfprof");
    }

    #[test]
    fn the_template_has_every_marker_exactly_once() {
        assert_eq!(TEMPLATE.matches(TITLE).count(), 1);
        assert_eq!(TEMPLATE.matches(DATA).count(), 1);
    }

    #[test]
    fn columns_are_written_in_standard_base64() {
        for (bytes, text) in [
            (&b""[..], ""),
            (b"f", "Zg=="),
            (b"fo", "Zm8="),
            (b"foo", "Zm9v"),
            (b"foobar", "Zm9vYmFy"),
            (&[251, 255], "+/8="),
        ] {
            assert_eq!(base64(bytes), text);
        }
    }
}
