use std::fmt;

use crate::{Event, Shape};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Recording {
    pub info: Vec<(String, String)>,
    pub names: Vec<NameInfo>,
    pub tracks: Vec<(u8, String)>,
    pub events: Vec<Event>,
    pub dropped: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NameInfo {
    pub key: String,
    pub track: u8,
    pub shape: Shape,
    pub unit: String,
}

impl Recording {
    pub fn set(&mut self, key: &str, value: &str) {
        match self.info.iter_mut().find(|(known, _)| known == key) {
            Some((_, old)) => *old = value.to_string(),
            None => self.info.push((key.to_string(), value.to_string())),
        }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.info
            .iter()
            .find(|(known, _)| known == key)
            .map(|(_, value)| value.as_str())
    }

    pub fn index_of(&self, key: &str) -> Option<u16> {
        let index = self.names.iter().position(|name| name.key == key)?;
        u16::try_from(index).ok()
    }
}

const MAGIC: &str = "sandfight-profil ";
const VERSION: &str = "1";
const EVENT_BYTES: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseError {
    Foreign,
    Version(String),
    Truncated,
    Line(String),
}

impl fmt::Display for ParseError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::Foreign => {
                out.write_str("ce fichier n'est pas un enregistrement Sand Fight")
            }
            ParseError::Version(version) => write!(
                out,
                "enregistrement de version {version}, version attendue : {VERSION}"
            ),
            ParseError::Truncated => out.write_str("enregistrement tronqué"),
            ParseError::Line(line) => write!(out, "ligne illisible : {line}"),
        }
    }
}

impl std::error::Error for ParseError {}

fn shape_word(shape: Shape) -> &'static str {
    match shape {
        Shape::Span => "portee",
        Shape::Interval => "intervalle",
        Shape::Counter => "compteur",
        Shape::Mark => "marque",
    }
}

fn shape_of(word: &str) -> Option<Shape> {
    [Shape::Span, Shape::Interval, Shape::Counter, Shape::Mark]
        .into_iter()
        .find(|&shape| shape_word(shape) == word)
}

fn one_line(text: &str) -> String {
    text.replace(['\n', '\r'], " ")
}

fn one_word(text: &str) -> String {
    text.replace(char::is_whitespace, "_")
}

fn split_line(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let end = bytes.iter().position(|&byte| byte == b'\n')?;
    Some((&bytes[..end], &bytes[end + 1..]))
}

fn name_of(fields: &str) -> Option<NameInfo> {
    let mut fields = fields.split(' ');
    let key = fields.next()?.to_string();
    let track = fields.next()?.parse().ok()?;
    let shape = shape_of(fields.next()?)?;
    let unit = match fields.next()? {
        "-" => String::new(),
        unit => unit.to_string(),
    };
    fields.next().is_none().then_some(NameInfo {
        key,
        track,
        shape,
        unit,
    })
}

fn track_of(fields: &str) -> Option<(u8, String)> {
    let (number, label) = fields.split_once(' ')?;
    Some((number.parse().ok()?, label.to_string()))
}

fn event_of(bytes: &[u8; EVENT_BYTES]) -> Event {
    let [
        a0,
        a1,
        a2,
        a3,
        a4,
        a5,
        a6,
        a7,
        n0,
        n1,
        track,
        kind,
        v0,
        v1,
        v2,
        v3,
    ] = *bytes;
    Event {
        at_ns: u64::from_le_bytes([a0, a1, a2, a3, a4, a5, a6, a7]),
        value: u32::from_le_bytes([v0, v1, v2, v3]),
        name: u16::from_le_bytes([n0, n1]),
        track,
        kind,
    }
}

impl Recording {
    fn header(&self) -> String {
        let info = self
            .info
            .iter()
            .map(|(key, value)| format!("info {} {}", one_word(key), one_line(value)));
        let names = self.names.iter().map(|name| {
            let unit = if name.unit.is_empty() {
                "-".to_string()
            } else {
                one_word(&name.unit)
            };
            format!(
                "nom {} {} {} {unit}",
                one_word(&name.key),
                name.track,
                shape_word(name.shape)
            )
        });
        let tracks = self
            .tracks
            .iter()
            .map(|(number, label)| format!("piste {number} {}", one_line(label)));
        let lines: Vec<String> = std::iter::once(format!("{MAGIC}{VERSION}"))
            .chain(info)
            .chain(names)
            .chain(tracks)
            .chain([
                format!("perdus {}", self.dropped),
                format!("evenements {}\n", self.events.len()),
            ])
            .collect();
        lines.join("\n")
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = self.header().into_bytes();
        bytes.reserve(self.events.len() * EVENT_BYTES);
        for event in &self.events {
            bytes.extend_from_slice(&event.at_ns.to_le_bytes());
            bytes.extend_from_slice(&event.name.to_le_bytes());
            bytes.push(event.track);
            bytes.push(event.kind);
            bytes.extend_from_slice(&event.value.to_le_bytes());
        }
        bytes
    }

    pub fn parse(bytes: &[u8]) -> Result<Recording, ParseError> {
        let rest = bytes
            .strip_prefix(MAGIC.as_bytes())
            .ok_or(ParseError::Foreign)?;
        let (version, mut rest) = split_line(rest).ok_or(ParseError::Truncated)?;
        if version != VERSION.as_bytes() {
            return Err(ParseError::Version(
                String::from_utf8_lossy(version).into_owned(),
            ));
        }
        let mut recording = Recording::default();
        loop {
            let (line, after) = split_line(rest).ok_or(ParseError::Truncated)?;
            rest = after;
            let unreadable = || ParseError::Line(String::from_utf8_lossy(line).into_owned());
            let text = std::str::from_utf8(line).map_err(|_| unreadable())?;
            let (word, fields) = text.split_once(' ').ok_or_else(unreadable)?;
            match word {
                "info" => {
                    let (key, value) = fields.split_once(' ').unwrap_or((fields, ""));
                    recording.info.push((key.to_string(), value.to_string()));
                }
                "nom" => recording
                    .names
                    .push(name_of(fields).ok_or_else(unreadable)?),
                "piste" => recording
                    .tracks
                    .push(track_of(fields).ok_or_else(unreadable)?),
                "perdus" => recording.dropped = fields.parse().map_err(|_| unreadable())?,
                "evenements" => {
                    let count: u64 = fields.parse().map_err(|_| unreadable())?;
                    recording.events = events_of(rest, count, recording.names.len())?;
                    return Ok(recording);
                }
                _ => return Err(unreadable()),
            }
        }
    }
}

fn events_of(bytes: &[u8], count: u64, names: usize) -> Result<Vec<Event>, ParseError> {
    let length = usize::try_from(count)
        .ok()
        .and_then(|count| count.checked_mul(EVENT_BYTES))
        .filter(|&length| length <= bytes.len())
        .ok_or(ParseError::Truncated)?;
    let (chunks, _) = bytes[..length].as_chunks::<EVENT_BYTES>();
    chunks
        .iter()
        .map(event_of)
        .map(|event| {
            if usize::from(event.name) < names {
                Ok(event)
            } else {
                Err(ParseError::Line(format!(
                    "evenement au nom inconnu {}",
                    event.name
                )))
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Track;

    fn name(key: &str, track: Track, shape: Shape, unit: &str) -> NameInfo {
        NameInfo {
            key: key.to_string(),
            track: track.0,
            shape,
            unit: unit.to_string(),
        }
    }

    fn event(at_ns: u64, name: u16, kind: u8, value: u32) -> Event {
        Event {
            at_ns,
            value,
            name,
            track: 9,
            kind,
        }
    }

    fn sample() -> Recording {
        let mut recording = Recording {
            names: vec![
                name("image", Track::IMAGE, Shape::Span, ""),
                name("reseau.blocage", Track::NETWORK, Shape::Interval, ""),
                name(
                    "simulation.chunks",
                    Track::SIMULATION,
                    Shape::Counter,
                    "chunks",
                ),
                name("simulation.numero", Track::SIMULATION, Shape::Mark, ""),
            ],
            tracks: vec![
                (0, Track::IMAGE.label()),
                (Track::peer(1).0, Track::peer(1).label()),
            ],
            events: vec![
                event(1, 0, 6, 7),
                event(2, 1, 2, 30),
                event(3, 2, 0x14, 12),
                event(4, 3, 0x15, u32::MAX),
                event(u64::MAX - 1, 0, 1, 5),
            ],
            dropped: 3,
            ..Recording::default()
        };
        recording.set("commit", "739254b");
        recording.set("machine", "  un été très chargé  ");
        recording
    }

    fn file(header: &str) -> Vec<u8> {
        header.as_bytes().to_vec()
    }

    #[test]
    fn a_recording_survives_an_encode_and_parse_round_trip() {
        let mut recording = sample();
        assert_eq!(Recording::parse(&recording.encode()), Ok(recording.clone()));
        recording.set("note", "deux\nlignes");
        let parsed = Recording::parse(&recording.encode()).expect("valid file");
        assert_eq!(parsed.get("note"), Some("deux lignes"));
        assert_eq!(parsed.get("machine"), Some("  un été très chargé  "));
        assert_eq!(parsed.events, recording.events);
    }

    #[test]
    fn the_header_is_readable_text() {
        let mut recording = Recording {
            names: vec![
                name("image", Track::IMAGE, Shape::Span, ""),
                name(
                    "simulation.chunks",
                    Track::SIMULATION,
                    Shape::Counter,
                    "chunks",
                ),
            ],
            tracks: vec![(0, "Image".to_string())],
            events: vec![event(0, 0, 0, 0); 12345],
            ..Recording::default()
        };
        recording.set("commit", "739254b");
        let header = "sandfight-profil 1\n\
                      info commit 739254b\n\
                      nom image 0 portee -\n\
                      nom simulation.chunks 1 compteur chunks\n\
                      piste 0 Image\n\
                      perdus 0\n\
                      evenements 12345\n";
        let bytes = recording.encode();
        assert!(bytes.starts_with(header.as_bytes()));
        assert_eq!(bytes.len(), header.len() + 12345 * 16);
    }

    #[test]
    fn a_truncated_or_foreign_file_is_refused() {
        assert_eq!(Recording::parse(b""), Err(ParseError::Foreign));
        assert_eq!(
            Recording::parse(b"bonjour\ntout le monde\n"),
            Err(ParseError::Foreign)
        );
        assert_eq!(
            Recording::parse(b"sandfight-profil 2\nautre chose"),
            Err(ParseError::Version("2".to_string()))
        );
        assert_eq!(
            Recording::parse(&file("sandfight-profil 1\nsurprise 1\n")),
            Err(ParseError::Line("surprise 1".to_string()))
        );
        assert_eq!(
            Recording::parse(&file("sandfight-profil 1\nnom image 0 rond -\n")),
            Err(ParseError::Line("nom image 0 rond -".to_string()))
        );
        assert_eq!(
            Recording::parse(&file("sandfight-profil 1\nevenements 1\n0123456789abcdef")),
            Err(ParseError::Line(
                "evenement au nom inconnu 14648".to_string()
            ))
        );
        let bytes = sample().encode();
        assert!(bytes.len() > 200);
        for length in 0..bytes.len() {
            assert!(
                Recording::parse(&bytes[..length]).is_err(),
                "prefix of {length} bytes accepted"
            );
        }
        assert_eq!(
            ParseError::Version("2".to_string()).to_string(),
            "enregistrement de version 2, version attendue : 1"
        );
        assert_eq!(ParseError::Truncated.to_string(), "enregistrement tronqué");
    }

    #[test]
    fn an_absurd_event_count_is_refused_without_allocating() {
        for count in ["18446744073709551615", "1152921504606846976", "1"] {
            let bytes = file(&format!("sandfight-profil 1\nevenements {count}\n"));
            assert_eq!(Recording::parse(&bytes), Err(ParseError::Truncated));
        }
    }

    #[test]
    fn a_name_unknown_to_this_version_is_kept() {
        let mut recording = sample();
        recording
            .names
            .push(name("nouveau.nom", Track::RENDER, Shape::Span, ""));
        recording.events.push(event(10, 4, 0, 2));
        let parsed = Recording::parse(&recording.encode()).expect("valid file");
        assert_eq!(parsed.index_of("nouveau.nom"), Some(4));
        assert_eq!(parsed, recording);
    }
}
