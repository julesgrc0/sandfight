use crate::haptics::Buzz;
use std::collections::VecDeque;

const UNKNOWN_KEYBOARD: u32 = 0;
const SCANCODE_RETURN: i32 = 40;
const SCANCODE_BACKSPACE: i32 = 42;
const SCANCODE_LEFT_SHIFT: i32 = 225;
const FIRST_RESERVED_SCANCODE: i32 = 400;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Enter,
    Erase,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoftKey {
    Typed(Key),
    Swallow,
    Pass,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Injection {
    Text(char),
    Press(Key),
    Release(Key),
}

pub const IMPACT_STYLES: usize = 3;

pub fn impact_style(buzz: Buzz) -> usize {
    match buzz {
        Buzz::Press => 0,
        Buzz::Toggle | Buzz::Shot => 1,
        Buzz::Hurt | Buzz::Blast => 2,
    }
}

pub fn soft_key(keyboard: u32, scancode: i32) -> SoftKey {
    if keyboard != UNKNOWN_KEYBOARD {
        return SoftKey::Pass;
    }
    match scancode {
        SCANCODE_RETURN => SoftKey::Typed(Key::Enter),
        SCANCODE_BACKSPACE => SoftKey::Typed(Key::Erase),
        4..=39 | 44..=56 | SCANCODE_LEFT_SHIFT | FIRST_RESERVED_SCANCODE.. => SoftKey::Swallow,
        _ => SoftKey::Pass,
    }
}

enum Stroke {
    Character(char),
    Key(Key),
}

pub struct Typing {
    pending: VecDeque<Stroke>,
    held: Option<Key>,
}

impl Typing {
    pub const fn new() -> Typing {
        Typing {
            pending: VecDeque::new(),
            held: None,
        }
    }

    pub fn text(&mut self, text: &str) {
        let typed = text.chars().filter(|character| !character.is_control());
        self.pending.extend(typed.map(Stroke::Character));
    }

    pub fn key(&mut self, key: Key) {
        self.pending.push_back(Stroke::Key(key));
    }

    pub fn clear(&mut self) {
        self.pending.clear();
    }

    pub fn next_injection(&mut self) -> Option<Injection> {
        if let Some(key) = self.held.take() {
            return Some(Injection::Release(key));
        }
        match self.pending.pop_front()? {
            Stroke::Character(character) => Some(Injection::Text(character)),
            Stroke::Key(key) => {
                self.held = Some(key);
                Some(Injection::Press(key))
            }
        }
    }
}

pub struct Dismissal {
    pending: bool,
}

impl Dismissal {
    pub const fn new() -> Dismissal {
        Dismissal { pending: false }
    }

    pub fn hidden(&mut self, requested: bool) {
        self.pending |= requested;
    }

    pub fn clear(&mut self) {
        self.pending = false;
    }

    pub fn take(&mut self) -> bool {
        std::mem::take(&mut self.pending)
    }
}

pub struct Silence {
    saved: Option<f32>,
}

impl Silence {
    pub const fn new() -> Silence {
        Silence { saved: None }
    }

    pub fn suspend(&mut self, volume: f32) -> Option<f32> {
        if self.saved.is_some() {
            return None;
        }
        self.saved = Some(volume);
        Some(0.0)
    }

    pub fn resume(&mut self) -> Option<f32> {
        self.saved.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drain(typing: &mut Typing) -> Vec<Injection> {
        std::iter::from_fn(|| typing.next_injection()).collect()
    }

    #[test]
    fn a_pasted_text_arrives_one_character_per_frame() {
        let mut typing = Typing::new();
        typing.text("é4\n\u{7f}");
        assert_eq!(
            drain(&mut typing),
            [Injection::Text('é'), Injection::Text('4')]
        );
    }

    #[test]
    fn every_key_is_released_before_the_next_stroke() {
        let mut typing = Typing::new();
        typing.key(Key::Erase);
        typing.key(Key::Erase);
        typing.text("a");
        typing.key(Key::Enter);
        assert_eq!(
            drain(&mut typing),
            [
                Injection::Press(Key::Erase),
                Injection::Release(Key::Erase),
                Injection::Press(Key::Erase),
                Injection::Release(Key::Erase),
                Injection::Text('a'),
                Injection::Press(Key::Enter),
                Injection::Release(Key::Enter),
            ]
        );
    }

    #[test]
    fn closing_the_keyboard_drops_the_strokes_but_releases_the_held_key() {
        let mut typing = Typing::new();
        typing.key(Key::Erase);
        typing.text("abc");
        assert_eq!(typing.next_injection(), Some(Injection::Press(Key::Erase)));
        typing.clear();
        assert_eq!(drain(&mut typing), [Injection::Release(Key::Erase)]);
    }

    #[test]
    fn the_on_screen_keyboard_is_told_apart_from_a_real_one() {
        assert_eq!(soft_key(0, 40), SoftKey::Typed(Key::Enter));
        assert_eq!(soft_key(0, 42), SoftKey::Typed(Key::Erase));
        for scancode in [4, 29, 30, 39, 44, 56, 225, 400] {
            assert_eq!(soft_key(0, scancode), SoftKey::Swallow, "{scancode}");
        }
        for scancode in [41, 43, 58, 79, 82] {
            assert_eq!(soft_key(0, scancode), SoftKey::Pass, "{scancode}");
        }
        for scancode in [4, 40, 42] {
            assert_eq!(soft_key(1, scancode), SoftKey::Pass, "{scancode}");
        }
    }

    #[test]
    fn a_keyboard_closed_by_the_system_is_reported_once() {
        let mut dismissal = Dismissal::new();
        dismissal.hidden(false);
        assert!(!dismissal.take());
        dismissal.hidden(true);
        assert!(dismissal.take());
        assert!(!dismissal.take());
        dismissal.hidden(true);
        dismissal.clear();
        assert!(!dismissal.take());
    }

    #[test]
    fn a_stronger_buzz_takes_a_heavier_impact() {
        let styles = [
            Buzz::Press,
            Buzz::Toggle,
            Buzz::Shot,
            Buzz::Hurt,
            Buzz::Blast,
        ]
        .map(impact_style);
        assert_eq!(styles, [0, 1, 1, 2, 2]);
        assert!(styles.iter().all(|style| *style < IMPACT_STYLES));
    }

    #[test]
    fn the_volume_comes_back_after_the_background() {
        let mut silence = Silence::new();
        assert_eq!(silence.resume(), None);
        assert_eq!(silence.suspend(0.8), Some(0.0));
        assert_eq!(silence.suspend(0.0), None);
        assert_eq!(silence.resume(), Some(0.8));
        assert_eq!(silence.resume(), None);
    }
}
