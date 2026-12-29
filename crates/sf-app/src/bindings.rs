use crate::input::Key;
use crate::key_names::KeyNames;
use serde::{Deserialize, Serialize};
use sf_lang::tr;
use std::collections::BTreeMap;

pub const SLOTS: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Action {
    Left,
    Right,
    AimUp,
    AimDown,
    Jump,
    Backflip,
    Fire,
    Precise,
    WeaponMenu,
    Fuse1,
    Fuse2,
    Fuse3,
    Fuse4,
    Fuse5,
    ZoomIn,
    ZoomOut,
    QuickChat,
    CenterOnUnit,
}

pub const ALL_ACTIONS: [Action; 18] = [
    Action::Left,
    Action::Right,
    Action::AimUp,
    Action::AimDown,
    Action::Jump,
    Action::Backflip,
    Action::Fire,
    Action::Precise,
    Action::WeaponMenu,
    Action::Fuse1,
    Action::Fuse2,
    Action::Fuse3,
    Action::Fuse4,
    Action::Fuse5,
    Action::ZoomIn,
    Action::ZoomOut,
    Action::QuickChat,
    Action::CenterOnUnit,
];

impl Action {
    pub fn name(self) -> &'static str {
        match self {
            Action::Left => "Left",
            Action::Right => "Right",
            Action::AimUp => "AimUp",
            Action::AimDown => "AimDown",
            Action::Jump => "Jump",
            Action::Backflip => "Backflip",
            Action::Fire => "Fire",
            Action::Precise => "Precise",
            Action::WeaponMenu => "WeaponMenu",
            Action::Fuse1 => "Fuse1",
            Action::Fuse2 => "Fuse2",
            Action::Fuse3 => "Fuse3",
            Action::Fuse4 => "Fuse4",
            Action::Fuse5 => "Fuse5",
            Action::ZoomIn => "ZoomIn",
            Action::ZoomOut => "ZoomOut",
            Action::QuickChat => "QuickChat",
            Action::CenterOnUnit => "CenterOnUnit",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Action::Left => "Gauche",
            Action::Right => "Droite",
            Action::AimUp => "Viser plus haut",
            Action::AimDown => "Viser plus bas",
            Action::Jump => "Sauter",
            Action::Backflip => "Saut arrière",
            Action::Fire => "Tirer",
            Action::Precise => "Visée précise",
            Action::WeaponMenu => "Menu des armes",
            Action::Fuse1 => "Mèche 1",
            Action::Fuse2 => "Mèche 2",
            Action::Fuse3 => "Mèche 3",
            Action::Fuse4 => "Mèche 4",
            Action::Fuse5 => "Mèche 5",
            Action::ZoomIn => "Zoom avant",
            Action::ZoomOut => "Zoom arrière",
            Action::QuickChat => "Messages rapides",
            Action::CenterOnUnit => "Centrer sur l'unité",
        }
    }

    pub fn from_name(name: &str) -> Option<Action> {
        ALL_ACTIONS.into_iter().find(|action| action.name() == name)
    }

    pub(crate) fn index(self) -> usize {
        ALL_ACTIONS
            .iter()
            .position(|action| *action == self)
            .unwrap_or(0)
    }

    fn defaults(self) -> [Option<Key>; SLOTS] {
        match self {
            Action::Left => [Some(Key::Left), Some(Key::A)],
            Action::Right => [Some(Key::Right), Some(Key::D)],
            Action::AimUp => [Some(Key::Up), Some(Key::W)],
            Action::AimDown => [Some(Key::Down), Some(Key::S)],
            Action::Jump => [Some(Key::Enter), None],
            Action::Backflip => [Some(Key::Q), Some(Key::Backspace)],
            Action::Fire => [Some(Key::Space), None],
            Action::Precise => [Some(Key::LeftShift), Some(Key::RightShift)],
            Action::WeaponMenu => [Some(Key::Tab), None],
            Action::Fuse1 => [Some(Key::Num1), None],
            Action::Fuse2 => [Some(Key::Num2), None],
            Action::Fuse3 => [Some(Key::Num3), None],
            Action::Fuse4 => [Some(Key::Num4), None],
            Action::Fuse5 => [Some(Key::Num5), None],
            Action::ZoomIn => [Some(Key::Equal), Some(Key::KpAdd)],
            Action::ZoomOut => [Some(Key::Minus), Some(Key::KpSubtract)],
            Action::QuickChat => [Some(Key::T), None],
            Action::CenterOnUnit => [Some(Key::C), None],
        }
    }
}

fn lenient_key<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<Key>, D::Error> {
    let name = Option::<String>::deserialize(deserializer)?;
    Ok(name.and_then(|name| Key::from_name(&name)))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Slot {
    #[serde(deserialize_with = "lenient_key")]
    pub key: Option<Key>,
    pub glyph: Option<char>,
}

impl Slot {
    fn bound(key: Key) -> Slot {
        Slot {
            key: Some(key),
            glyph: None,
        }
    }

    pub fn label(&self) -> String {
        self.label_in(&KeyNames::default())
    }

    pub fn label_in(&self, names: &KeyNames) -> String {
        let Some(key) = self.key else {
            return tr("Aucune").to_string();
        };
        let glyph = match self.glyph {
            Some(glyph) if key.types_a_character() => Some(glyph),
            Some(_) => None,
            None => names.glyph(key),
        };
        glyph.map_or_else(|| tr(key.label()).to_string(), |glyph| glyph.to_string())
    }
}

pub fn displayable_glyph(key: Key, typed: char) -> Option<char> {
    if !key.types_a_character() {
        return None;
    }
    let upper = typed.to_uppercase().next()?;
    let accepted = upper.is_ascii_graphic() || "ÉÈÊËÀÂÄÙÛÜÎÏÔÖÇ".contains(upper);
    accepted.then_some(upper)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bindings {
    slots: [[Slot; SLOTS]; ALL_ACTIONS.len()],
}

impl Default for Bindings {
    fn default() -> Self {
        let mut slots = [[Slot::default(); SLOTS]; ALL_ACTIONS.len()];
        for action in ALL_ACTIONS {
            for (slot, key) in slots[action.index()].iter_mut().zip(action.defaults()) {
                *slot = key.map_or_else(Slot::default, Slot::bound);
            }
        }
        Bindings { slots }
    }
}

impl Bindings {
    pub fn slot(&self, action: Action, slot: usize) -> Slot {
        self.slots[action.index()][slot.min(SLOTS - 1)]
    }

    pub fn keys(&self, action: Action) -> impl Iterator<Item = Key> + '_ {
        self.slots[action.index()]
            .iter()
            .filter_map(|slot| slot.key)
    }

    pub fn is_down(&self, action: Action, down: &[Key]) -> bool {
        self.keys(action).any(|key| down.contains(&key))
    }

    pub fn label(&self, action: Action) -> String {
        let labels: Vec<String> = self.slots[action.index()]
            .iter()
            .filter(|slot| slot.key.is_some())
            .map(Slot::label)
            .collect();
        if labels.is_empty() {
            tr("Aucune").to_string()
        } else {
            labels.join(" / ")
        }
    }

    pub fn assign(
        &mut self,
        action: Action,
        slot: usize,
        key: Key,
        typed: Option<char>,
    ) -> Vec<Action> {
        let slot = slot.min(SLOTS - 1);
        let mut released = Vec::new();
        for other in ALL_ACTIONS {
            let row = &mut self.slots[other.index()];
            for (index, entry) in row.iter_mut().enumerate() {
                if (other, index) != (action, slot) && entry.key == Some(key) {
                    *entry = Slot::default();
                    if other != action && !released.contains(&other) {
                        released.push(other);
                    }
                }
            }
        }
        self.slots[action.index()][slot] = Slot {
            key: Some(key),
            glyph: typed.and_then(|typed| displayable_glyph(key, typed)),
        };
        released
    }

    pub fn clear(&mut self, action: Action, slot: usize) {
        self.slots[action.index()][slot.min(SLOTS - 1)] = Slot::default();
    }

    pub fn reset(&mut self) {
        *self = Bindings::default();
    }
}

#[derive(Serialize, Deserialize)]
struct BindingsFile(BTreeMap<String, Vec<Slot>>);

impl Serialize for Bindings {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let table = ALL_ACTIONS
            .into_iter()
            .map(|action| {
                (
                    action.name().to_string(),
                    self.slots[action.index()].to_vec(),
                )
            })
            .collect();
        BindingsFile(table).serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Bindings {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Bindings, D::Error> {
        let BindingsFile(table) = BindingsFile::deserialize(deserializer)?;
        let mut bindings = Bindings::default();
        for (name, slots) in table {
            let Some(action) = Action::from_name(&name) else {
                continue;
            };
            let mut loaded = [Slot::default(); SLOTS];
            for (target, source) in loaded.iter_mut().zip(slots) {
                *target = source;
            }
            bindings.slots[action.index()] = loaded;
        }
        Ok(bindings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_original_controls() {
        let bindings = Bindings::default();
        let keys = |action| bindings.keys(action).collect::<Vec<_>>();
        assert_eq!(keys(Action::Left), [Key::Left, Key::A]);
        assert_eq!(keys(Action::Jump), [Key::Enter]);
        assert_eq!(keys(Action::Backflip), [Key::Q, Key::Backspace]);
        assert_eq!(keys(Action::Precise), [Key::LeftShift, Key::RightShift]);
        assert_eq!(keys(Action::ZoomIn), [Key::Equal, Key::KpAdd]);
        assert_eq!(keys(Action::ZoomOut), [Key::Minus, Key::KpSubtract]);
    }

    #[test]
    fn center_on_unit_defaults_to_c_and_l3() {
        let bindings = Bindings::default();
        assert_eq!(
            bindings.keys(Action::CenterOnUnit).collect::<Vec<_>>(),
            [Key::C]
        );
        assert_eq!(Action::CenterOnUnit.name(), "CenterOnUnit");
        let pad = crate::gamepad::PadBindings::default();
        assert_eq!(
            pad.buttons(Action::CenterOnUnit).collect::<Vec<_>>(),
            [crate::gamepad::Button::L3]
        );
    }

    #[test]
    fn quick_chat_defaults_to_t_and_r3() {
        let bindings = Bindings::default();
        assert_eq!(
            bindings.keys(Action::QuickChat).collect::<Vec<_>>(),
            [Key::T]
        );
        assert_eq!(Action::QuickChat.name(), "QuickChat");
        assert_eq!(Action::QuickChat.label(), "Messages rapides");
        let pad = crate::gamepad::PadBindings::default();
        assert_eq!(
            pad.buttons(Action::QuickChat).collect::<Vec<_>>(),
            [crate::gamepad::Button::R3]
        );
    }

    #[test]
    fn old_bindings_get_the_quick_chat_default() {
        let old: Bindings = serde_json::from_str(r#"{"Left":[{"key":"A"}]}"#).unwrap();
        assert_eq!(old.keys(Action::QuickChat).collect::<Vec<_>>(), [Key::T]);
        assert_eq!(old.keys(Action::Left).collect::<Vec<_>>(), [Key::A]);
        let pad: crate::gamepad::PadBindings =
            serde_json::from_str(r#"{"Left":[null,null]}"#).unwrap();
        assert!(pad.buttons(Action::QuickChat).next().is_some());
    }

    #[test]
    fn assigning_a_used_key_takes_it_from_the_other_action() {
        let mut bindings = Bindings::default();
        let released = bindings.assign(Action::Jump, 1, Key::Space, None);
        assert_eq!(released, [Action::Fire]);
        assert_eq!(bindings.keys(Action::Fire).count(), 0);
        assert_eq!(
            bindings.keys(Action::Jump).collect::<Vec<_>>(),
            [Key::Enter, Key::Space]
        );
    }

    #[test]
    fn assigning_the_same_key_twice_to_one_action_keeps_one_slot() {
        let mut bindings = Bindings::default();
        let released = bindings.assign(Action::Left, 1, Key::Left, None);
        assert!(released.is_empty());
        assert_eq!(bindings.keys(Action::Left).collect::<Vec<_>>(), [Key::Left]);
        assert_eq!(bindings.slot(Action::Left, 0), Slot::default());
    }

    #[test]
    fn layout_glyph_replaces_the_default_label_only_without_a_typed_glyph() {
        let names = KeyNames::from_names([(Key::A, "q"), (Key::Space, " ")]);
        let mut bindings = Bindings::default();
        assert_eq!(bindings.slot(Action::Left, 1).label_in(&names), "Q");
        assert_eq!(bindings.slot(Action::Left, 1).label(), "A");
        assert_eq!(bindings.slot(Action::Fire, 0).label_in(&names), "Espace");
        bindings.assign(Action::Left, 0, Key::A, Some('w'));
        assert_eq!(bindings.slot(Action::Left, 0).label_in(&names), "W");
    }

    #[test]
    fn clear_and_reset() {
        let mut bindings = Bindings::default();
        bindings.clear(Action::Fire, 0);
        assert_eq!(bindings.label(Action::Fire), "Aucune");
        bindings.reset();
        assert_eq!(bindings, Bindings::default());
    }

    #[test]
    fn glyph_replaces_the_label_of_character_keys_only() {
        let mut bindings = Bindings::default();
        bindings.assign(Action::Left, 0, Key::Q, Some('a'));
        assert_eq!(bindings.slot(Action::Left, 0).label(), "A");
        bindings.assign(Action::Fire, 0, Key::Space, Some(' '));
        assert_eq!(bindings.slot(Action::Fire, 0).label(), "Espace");
        bindings.assign(Action::Jump, 0, Key::Kp1, Some('1'));
        assert_eq!(bindings.slot(Action::Jump, 0).label(), "Pavé 1");
    }

    #[test]
    fn glyphs_are_limited_to_ascii_and_french_letters() {
        assert_eq!(displayable_glyph(Key::Num2, 'é'), Some('É'));
        assert_eq!(displayable_glyph(Key::Num7, 'è'), Some('È'));
        assert_eq!(displayable_glyph(Key::A, 'q'), Some('Q'));
        assert_eq!(displayable_glyph(Key::Grave, '\u{b2}'), None);
        assert_eq!(displayable_glyph(Key::Left, 'a'), None);
    }

    #[test]
    fn label_joins_both_slots() {
        let bindings = Bindings::default();
        assert_eq!(bindings.label(Action::Left), "Flèche gauche / A");
        assert_eq!(bindings.label(Action::Fire), "Espace");
    }

    #[test]
    fn json_round_trip_keeps_glyphs() {
        let mut bindings = Bindings::default();
        bindings.assign(Action::Left, 1, Key::Q, Some('a'));
        bindings.clear(Action::Fire, 0);
        let text = serde_json::to_string(&bindings).unwrap();
        let loaded: Bindings = serde_json::from_str(&text).unwrap();
        assert_eq!(loaded, bindings);
    }

    #[test]
    fn partial_and_unknown_entries_fall_back_to_defaults() {
        let text = r#"{"Fire":[{"key":"Tab"}],"Nothing":[],"Left":[{"key":"Bogus"},{"key":"J"}]}"#;
        let loaded: Bindings = serde_json::from_str(text).unwrap();
        assert_eq!(loaded.keys(Action::Fire).collect::<Vec<_>>(), [Key::Tab]);
        assert_eq!(loaded.keys(Action::Left).collect::<Vec<_>>(), [Key::J]);
        assert_eq!(loaded.keys(Action::Jump).collect::<Vec<_>>(), [Key::Enter]);
    }
}
