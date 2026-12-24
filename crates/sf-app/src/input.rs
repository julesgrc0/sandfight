use serde::{Deserialize, Deserializer, Serialize, Serializer};

macro_rules! keys {
    ($($variant:ident => $label:expr),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Key {
            $($variant),+
        }

        pub const ALL_KEYS: &[Key] = &[$(Key::$variant),+];

        impl Key {
            pub fn name(self) -> &'static str {
                match self {
                    $(Key::$variant => stringify!($variant)),+
                }
            }

            pub fn label(self) -> &'static str {
                match self {
                    $(Key::$variant => $label),+
                }
            }

            pub fn from_name(name: &str) -> Option<Key> {
                match name {
                    $(stringify!($variant) => Some(Key::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

keys! {
    A => "A",
    B => "B",
    C => "C",
    D => "D",
    E => "E",
    F => "F",
    G => "G",
    H => "H",
    I => "I",
    J => "J",
    K => "K",
    L => "L",
    M => "M",
    N => "N",
    O => "O",
    P => "P",
    Q => "Q",
    R => "R",
    S => "S",
    T => "T",
    U => "U",
    V => "V",
    W => "W",
    X => "X",
    Y => "Y",
    Z => "Z",
    Num0 => "0",
    Num1 => "1",
    Num2 => "2",
    Num3 => "3",
    Num4 => "4",
    Num5 => "5",
    Num6 => "6",
    Num7 => "7",
    Num8 => "8",
    Num9 => "9",
    F1 => "F1",
    F2 => "F2",
    F3 => "F3",
    F4 => "F4",
    F5 => "F5",
    F6 => "F6",
    F7 => "F7",
    F8 => "F8",
    F9 => "F9",
    F10 => "F10",
    F11 => "F11",
    F12 => "F12",
    Left => "Flèche gauche",
    Right => "Flèche droite",
    Up => "Flèche haut",
    Down => "Flèche bas",
    Space => "Espace",
    Enter => "Entrée",
    Tab => "Tab",
    Backspace => "Retour arrière",
    Delete => "Suppr",
    Insert => "Inser",
    Home => "Début",
    End => "Fin",
    PageUp => "Page préc.",
    PageDown => "Page suiv.",
    LeftShift => "Maj gauche",
    RightShift => "Maj droite",
    LeftControl => "Ctrl gauche",
    RightControl => "Ctrl droit",
    LeftAlt => "Alt gauche",
    RightAlt => "Alt droit",
    LeftSuper => "Cmd gauche",
    RightSuper => "Cmd droit",
    Escape => "Échap",
    Kp0 => "Pavé 0",
    Kp1 => "Pavé 1",
    Kp2 => "Pavé 2",
    Kp3 => "Pavé 3",
    Kp4 => "Pavé 4",
    Kp5 => "Pavé 5",
    Kp6 => "Pavé 6",
    Kp7 => "Pavé 7",
    Kp8 => "Pavé 8",
    Kp9 => "Pavé 9",
    KpAdd => "Pavé +",
    KpSubtract => "Pavé -",
    KpMultiply => "Pavé *",
    KpDivide => "Pavé /",
    KpDecimal => "Pavé .",
    KpEnter => "Pavé Entrée",
    KpEqual => "Pavé =",
    Comma => ",",
    Period => ".",
    Slash => "/",
    Semicolon => ";",
    Apostrophe => "'",
    Minus => "-",
    Equal => "=",
    LeftBracket => "[",
    RightBracket => "]",
    Backslash => "\\",
    Grave => "`",
}

impl Key {
    pub fn types_a_character(self) -> bool {
        matches!(
            self,
            Key::A
                | Key::B
                | Key::C
                | Key::D
                | Key::E
                | Key::F
                | Key::G
                | Key::H
                | Key::I
                | Key::J
                | Key::K
                | Key::L
                | Key::M
                | Key::N
                | Key::O
                | Key::P
                | Key::Q
                | Key::R
                | Key::S
                | Key::T
                | Key::U
                | Key::V
                | Key::W
                | Key::X
                | Key::Y
                | Key::Z
                | Key::Num0
                | Key::Num1
                | Key::Num2
                | Key::Num3
                | Key::Num4
                | Key::Num5
                | Key::Num6
                | Key::Num7
                | Key::Num8
                | Key::Num9
                | Key::Comma
                | Key::Period
                | Key::Slash
                | Key::Semicolon
                | Key::Apostrophe
                | Key::Minus
                | Key::Equal
                | Key::LeftBracket
                | Key::RightBracket
                | Key::Backslash
                | Key::Grave
        )
    }
}

impl Serialize for Key {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name())
    }
}

impl<'de> Deserialize<'de> for Key {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Key, D::Error> {
        let name = String::deserialize(deserializer)?;
        Key::from_name(&name).ok_or_else(|| serde::de::Error::custom("unknown key"))
    }
}

#[derive(Clone, Debug, Default)]
pub struct FrameInput {
    pub mouse: (f32, f32),
    pub mouse_delta: (f32, f32),
    pub wheel: f32,
    pub pinch: Option<f32>,
    pub left_down: bool,
    pub left_pressed: bool,
    pub right_down: bool,
    pub right_pressed: bool,
    pub right_released: bool,
    pub pressed: Vec<Key>,
    pub down: Vec<Key>,
    pub actions_down: Vec<crate::bindings::Action>,
    pub actions_pressed: Vec<crate::bindings::Action>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    TogglePause,
    Step,
    ToggleStats,
    SaveProfile,
    Zoom(f32),
    Pinch(f32),
    PanScreen(f32, f32),
    PanCells(f32, f32),
    BrushBigger,
    BrushSmaller,
    Clear,
}

pub const ARROW_PAN_CELLS: f32 = 4.0;
pub const MAX_WHEEL: f32 = 3.0;

const PRESSED_COMMANDS: [(Key, Command); 7] = [
    (Key::F3, Command::ToggleStats),
    (Key::F9, Command::SaveProfile),
    (Key::Space, Command::TogglePause),
    (Key::Enter, Command::Step),
    (Key::Delete, Command::Clear),
    (Key::PageUp, Command::BrushBigger),
    (Key::PageDown, Command::BrushSmaller),
];

const HELD_PANS: [(Key, Command); 4] = [
    (Key::Left, Command::PanCells(-ARROW_PAN_CELLS, 0.0)),
    (Key::Right, Command::PanCells(ARROW_PAN_CELLS, 0.0)),
    (Key::Up, Command::PanCells(0.0, -ARROW_PAN_CELLS)),
    (Key::Down, Command::PanCells(0.0, ARROW_PAN_CELLS)),
];

pub fn commands(input: &FrameInput, pointer_over_ui: bool) -> Vec<Command> {
    let mut commands = Vec::new();
    for (key, command) in PRESSED_COMMANDS {
        if input.pressed.contains(&key) {
            commands.push(command);
        }
    }
    for (key, command) in HELD_PANS {
        if input.down.contains(&key) {
            commands.push(command);
        }
    }
    if input.right_down && input.mouse_delta != (0.0, 0.0) {
        commands.push(Command::PanScreen(input.mouse_delta.0, input.mouse_delta.1));
    }
    if input.wheel != 0.0 && !pointer_over_ui {
        commands.push(Command::Zoom(input.wheel.clamp(-MAX_WHEEL, MAX_WHEEL)));
    }
    if let Some(ratio) = input.pinch
        && !pointer_over_ui
    {
        commands.push(Command::Pinch(ratio));
    }
    commands
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pressed(keys: &[Key]) -> FrameInput {
        FrameInput {
            pressed: keys.to_vec(),
            ..FrameInput::default()
        }
    }

    #[test]
    fn all_keys_lists_each_key_once() {
        let names: std::collections::HashSet<&str> =
            ALL_KEYS.iter().map(|key| key.name()).collect();
        assert_eq!(names.len(), ALL_KEYS.len());
        assert_eq!(ALL_KEYS.len(), 26 + 10 + 12 + 4 + 17 + 10 + 7 + 11 + 2);
        for key in ALL_KEYS {
            assert_eq!(Key::from_name(key.name()), Some(*key));
        }
        assert_eq!(Key::from_name("Nothing"), None);
    }

    #[test]
    fn labels_are_ascii_or_french() {
        let allowed = "éèêëàâäùûüîïôöçÉÈÊËÀÂÄÙÛÜÎÏÔÖÇ";
        for key in ALL_KEYS {
            assert!(!key.label().is_empty());
            assert!(
                key.label()
                    .chars()
                    .all(|c| c.is_ascii() || allowed.contains(c)),
                "{}",
                key.name()
            );
        }
        assert_eq!(Key::Space.label(), "Espace");
        assert_eq!(Key::LeftShift.label(), "Maj gauche");
        assert_eq!(Key::Kp1.label(), "Pavé 1");
        assert_eq!(Key::Left.label(), "Flèche gauche");
        assert_eq!(Key::F5.label(), "F5");
    }

    #[test]
    fn key_serializes_as_its_name() {
        assert_eq!(
            serde_json::to_string(&Key::LeftShift).unwrap(),
            "\"LeftShift\""
        );
        assert_eq!(serde_json::from_str::<Key>("\"Kp1\"").unwrap(), Key::Kp1);
        assert!(serde_json::from_str::<Key>("\"Bogus\"").is_err());
    }

    #[test]
    fn f3_toggles_stats() {
        assert_eq!(
            commands(&pressed(&[Key::F3]), false),
            [Command::ToggleStats]
        );
    }

    #[test]
    fn space_toggles_pause() {
        assert_eq!(
            commands(&pressed(&[Key::Space]), false),
            [Command::TogglePause]
        );
    }

    #[test]
    fn enter_steps() {
        assert_eq!(commands(&pressed(&[Key::Enter]), false), [Command::Step]);
    }

    #[test]
    fn arrows_pan_while_held() {
        let input = FrameInput {
            down: vec![Key::Left, Key::Down],
            ..FrameInput::default()
        };
        assert_eq!(
            commands(&input, false),
            [Command::PanCells(-4.0, 0.0), Command::PanCells(0.0, 4.0)]
        );
    }

    #[test]
    fn right_drag_pans() {
        let mut input = FrameInput {
            right_down: true,
            mouse_delta: (3.0, -2.0),
            ..FrameInput::default()
        };
        assert!(commands(&input, false).contains(&Command::PanScreen(3.0, -2.0)));
        input.right_down = false;
        assert!(commands(&input, false).is_empty());
    }

    #[test]
    fn wheel_over_ui_does_not_zoom() {
        let mut input = FrameInput {
            wheel: 1.0,
            ..FrameInput::default()
        };
        assert_eq!(commands(&input, false), [Command::Zoom(1.0)]);
        assert!(commands(&input, true).is_empty());
        input.wheel = -2.5;
        assert_eq!(commands(&input, false), [Command::Zoom(-2.5)]);
        input.wheel = 7.0;
        assert_eq!(commands(&input, false), [Command::Zoom(3.0)]);
    }

    #[test]
    fn a_pinch_follows_the_pan_and_stays_off_the_ui() {
        let input = FrameInput {
            right_down: true,
            mouse_delta: (3.0, -2.0),
            pinch: Some(1.1),
            ..FrameInput::default()
        };
        assert_eq!(
            commands(&input, false),
            [Command::PanScreen(3.0, -2.0), Command::Pinch(1.1)]
        );
        assert_eq!(commands(&input, true), [Command::PanScreen(3.0, -2.0)]);
    }

    #[test]
    fn page_keys_resize_brush() {
        assert_eq!(
            commands(&pressed(&[Key::PageUp, Key::PageDown]), false),
            [Command::BrushBigger, Command::BrushSmaller]
        );
    }

    #[test]
    fn delete_clears() {
        assert_eq!(commands(&pressed(&[Key::Delete]), false), [Command::Clear]);
    }

    #[test]
    fn command_order_is_stable() {
        assert_eq!(
            commands(&pressed(&[Key::Delete, Key::F3, Key::Space]), false),
            [Command::ToggleStats, Command::TogglePause, Command::Clear]
        );
    }
}
