use crate::bindings::displayable_glyph;
use crate::input::Key;
use std::collections::HashMap;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyNames {
    glyphs: HashMap<Key, char>,
}

impl KeyNames {
    pub fn from_names<'a>(names: impl IntoIterator<Item = (Key, &'a str)>) -> KeyNames {
        let mut glyphs = HashMap::new();
        for (key, name) in names {
            let mut letters = name.chars();
            if let (Some(typed), None) = (letters.next(), letters.next())
                && let Some(glyph) = displayable_glyph(key, typed)
            {
                glyphs.insert(key, glyph);
            }
        }
        KeyNames { glyphs }
    }

    pub fn glyph(&self, key: Key) -> Option<char> {
        self.glyphs.get(&key).copied()
    }
}

#[cfg(not(any(target_os = "emscripten", target_os = "android", target_os = "ios")))]
pub fn read_layout(rl: &raylib::RaylibHandle) -> KeyNames {
    let names: Vec<(Key, String)> = crate::input::ALL_KEYS
        .iter()
        .filter(|key| key.types_a_character())
        .filter_map(|key| {
            rl.get_key_name(crate::keymap::keyboard_key(*key))
                .map(|name| (*key, name))
        })
        .collect();
    KeyNames::from_names(names.iter().map(|(key, name)| (*key, name.as_str())))
}

#[cfg(any(target_os = "emscripten", target_os = "android", target_os = "ios"))]
pub fn read_layout(_rl: &raylib::RaylibHandle) -> KeyNames {
    KeyNames::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_characters_become_uppercase_glyphs() {
        let names = KeyNames::from_names([(Key::A, "q"), (Key::Q, "a"), (Key::Num1, "&")]);
        assert_eq!(names.glyph(Key::A), Some('Q'));
        assert_eq!(names.glyph(Key::Q), Some('A'));
        assert_eq!(names.glyph(Key::Num1), Some('&'));
    }

    #[test]
    fn empty_long_or_unprintable_names_are_ignored() {
        let names = KeyNames::from_names([
            (Key::A, ""),
            (Key::B, "Shift"),
            (Key::C, "\u{1}"),
            (Key::Space, " "),
            (Key::F1, "f"),
        ]);
        for key in [Key::A, Key::B, Key::C, Key::Space, Key::F1] {
            assert_eq!(names.glyph(key), None);
        }
    }

    #[test]
    fn accented_french_letters_are_kept() {
        let names = KeyNames::from_names([(Key::Num2, "é"), (Key::Num9, "ç")]);
        assert_eq!(names.glyph(Key::Num2), Some('É'));
        assert_eq!(names.glyph(Key::Num9), Some('Ç'));
    }
}
