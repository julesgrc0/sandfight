use crate::layout::Rect;
use serde::ser::{SerializeMap, Serializer};
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
pub struct NativeField<'a> {
    #[serde(flatten, serialize_with = "serialize_rect")]
    pub rect: Rect,
    pub label: &'a str,
    pub value: &'a str,
    #[serde(rename = "maxLength")]
    pub max_length: usize,
}

fn serialize_rect<S: Serializer>(rect: &Rect, serializer: S) -> Result<S::Ok, S::Error> {
    let mut map = serializer.serialize_map(Some(4))?;
    map.serialize_entry("x", &rect.x)?;
    map.serialize_entry("y", &rect.y)?;
    map.serialize_entry("width", &rect.w)?;
    map.serialize_entry("height", &rect.h)?;
    map.end()
}

#[derive(Debug, PartialEq, Eq)]
pub struct NativeText {
    pub focused: Option<usize>,
    pub values: Vec<String>,
    pub submitted: bool,
}

#[derive(Deserialize)]
struct Reply {
    focused: i64,
    values: Vec<String>,
    submitted: bool,
}

pub fn encode_fields(fields: &[NativeField]) -> String {
    serde_json::to_string(fields).unwrap_or_default()
}

pub fn decode_text(reply: &str) -> Option<NativeText> {
    let reply: Reply = serde_json::from_str(reply).ok()?;
    let focused = usize::try_from(reply.focused)
        .ok()
        .filter(|index| *index < reply.values.len());
    Some(NativeText {
        focused,
        values: reply.values,
        submitted: reply.submitted,
    })
}

pub fn merge(current: &mut String, incoming: &str, max_length: usize) -> bool {
    let mut end = incoming.len().min(max_length);
    while !incoming.is_char_boundary(end) {
        end -= 1;
    }
    let kept = &incoming[..end];
    if current == kept {
        return false;
    }
    current.clear();
    current.push_str(kept);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_survive_quotes_and_accents() {
        let rect = Rect {
            x: 1,
            y: 2,
            w: 30,
            h: 4,
        };
        let encoded = encode_fields(&[NativeField {
            rect,
            label: "Code \"ou\" lien",
            value: "été \\ \"sable\"",
            max_length: 159,
        }]);
        let parsed: serde_json::Value = serde_json::from_str(&encoded).unwrap();
        assert_eq!(
            parsed,
            serde_json::json!([{
                "x": 1,
                "y": 2,
                "width": 30,
                "height": 4,
                "label": "Code \"ou\" lien",
                "value": "été \\ \"sable\"",
                "maxLength": 159
            }])
        );
    }

    #[test]
    fn a_reply_is_read() {
        assert_eq!(
            decode_text(r#"{"focused":1,"values":["a","é"],"submitted":true}"#),
            Some(NativeText {
                focused: Some(1),
                values: vec!["a".to_string(), "é".to_string()],
                submitted: true,
            })
        );
        assert_eq!(
            decode_text(r#"{"focused":-1,"values":[],"submitted":false}"#).map(|text| text.focused),
            Some(None)
        );
    }

    #[test]
    fn a_broken_reply_is_ignored() {
        assert_eq!(decode_text(""), None);
        assert_eq!(decode_text("{\"focused\":0"), None);
        assert_eq!(decode_text("{\"focused\":0,\"values\":3}"), None);
    }

    #[test]
    fn the_value_is_cut_on_a_character_boundary() {
        let mut current = String::with_capacity(160);
        assert!(merge(&mut current, "abété", 4));
        assert_eq!(current, "abé");
        assert!(current.capacity() >= 160);
        assert!(merge(&mut current, "abété", 3));
        assert_eq!(current, "ab");
    }

    #[test]
    fn an_unchanged_value_reports_no_change() {
        let mut current = "sable".to_string();
        assert!(!merge(&mut current, "sable", 32));
        assert!(!merge(&mut current, "sable fin", 5));
    }
}
