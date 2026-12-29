use crate::layout::Rect;
use serde::ser::{SerializeMap, Serializer};
use serde::{Deserialize, Serialize};
use sf_lang::tr;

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
}

#[derive(Deserialize)]
struct Reply {
    focused: i64,
    values: Vec<String>,
}

pub fn form_fields<'a>(
    rects: &[Rect],
    code: (&'a str, usize),
    name: (&'a str, usize),
) -> Vec<NativeField<'a>> {
    let texts = [(tr("Code ou lien"), code), (tr("Votre nom"), name)];
    let first = texts.len().saturating_sub(rects.len());
    texts
        .into_iter()
        .skip(first)
        .zip(rects)
        .map(|((label, (value, max_length)), &rect)| NativeField {
            rect,
            label,
            value,
            max_length,
        })
        .collect()
}

pub fn merge_fields(
    code: (&mut String, usize),
    name: (&mut String, usize),
    text: &NativeText,
    previous: Option<usize>,
) {
    let mut buffers = [code, name];
    let first = buffers.len().saturating_sub(text.values.len());
    for (index, ((buffer, max_length), value)) in
        buffers[first..].iter_mut().zip(&text.values).enumerate()
    {
        if text.focused == Some(index) || previous == Some(index) {
            merge(buffer, value, *max_length);
        }
    }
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

    fn boxed(x: i32) -> Rect {
        Rect {
            x,
            y: 0,
            w: 10,
            h: 4,
        }
    }

    #[test]
    fn a_lone_field_is_the_player_name() {
        let fields = form_fields(&[boxed(5)], ("ABC", 159), ("Zoé", 32));
        assert_eq!(fields.len(), 1);
        assert_eq!(
            (fields[0].label, fields[0].value, fields[0].max_length),
            ("Votre nom", "Zoé", 32)
        );
        assert_eq!(fields[0].rect, boxed(5));
        let both = form_fields(&[boxed(1), boxed(2)], ("ABC", 159), ("Zoé", 32));
        let shown: Vec<(&str, &str)> = both.iter().map(|f| (f.label, f.value)).collect();
        assert_eq!(shown, [("Code ou lien", "ABC"), ("Votre nom", "Zoé")]);
    }

    fn merged(
        focused: Option<usize>,
        previous: Option<usize>,
        values: &[&str],
    ) -> (String, String) {
        let (mut code, mut name) = ("code".to_string(), "nom".to_string());
        let text = NativeText {
            focused,
            values: values.iter().map(|value| value.to_string()).collect(),
        };
        merge_fields((&mut code, 8), (&mut name, 8), &text, previous);
        (code, name)
    }

    #[test]
    fn a_lone_reply_is_read_into_the_name_while_it_has_the_focus() {
        let pair = |code: &str, name: &str| (code.to_string(), name.to_string());
        assert_eq!(merged(Some(0), None, &["Ana"]), pair("code", "Ana"));
        assert_eq!(merged(None, Some(0), &["Ana"]), pair("code", "Ana"));
        assert_eq!(merged(None, None, &["Ana"]), pair("code", "nom"));
        assert_eq!(merged(Some(0), None, &["K7", "Ana"]), pair("K7", "nom"));
        assert_eq!(merged(Some(1), None, &["K7", "Ana"]), pair("code", "Ana"));
    }

    #[test]
    fn a_reply_is_read() {
        assert_eq!(
            decode_text(r#"{"focused":1,"values":["a","é"]}"#),
            Some(NativeText {
                focused: Some(1),
                values: vec!["a".to_string(), "é".to_string()],
            })
        );
        assert_eq!(
            decode_text(r#"{"focused":-1,"values":[]}"#).map(|text| text.focused),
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
