#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Space,
    Enter,
    F3,
    Left,
    Right,
    Up,
    Down,
    PageUp,
    PageDown,
    Delete,
    A,
    D,
    W,
    S,
    Q,
    Backspace,
    Tab,
    Shift,
    Escape,
    Num1,
    Num2,
    Num3,
    Num4,
    Num5,
}

pub const ALL_KEYS: [Key; 24] = [
    Key::Space,
    Key::Enter,
    Key::F3,
    Key::Left,
    Key::Right,
    Key::Up,
    Key::Down,
    Key::PageUp,
    Key::PageDown,
    Key::Delete,
    Key::A,
    Key::D,
    Key::W,
    Key::S,
    Key::Q,
    Key::Backspace,
    Key::Tab,
    Key::Shift,
    Key::Escape,
    Key::Num1,
    Key::Num2,
    Key::Num3,
    Key::Num4,
    Key::Num5,
];

#[derive(Clone, Debug, Default)]
pub struct FrameInput {
    pub mouse: (f32, f32),
    pub mouse_delta: (f32, f32),
    pub wheel: f32,
    pub left_down: bool,
    pub left_pressed: bool,
    pub right_down: bool,
    pub right_pressed: bool,
    pub right_released: bool,
    pub pressed: Vec<Key>,
    pub down: Vec<Key>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    TogglePause,
    Step,
    ToggleStats,
    Zoom(i32),
    PanScreen(f32, f32),
    PanCells(f32, f32),
    BrushBigger,
    BrushSmaller,
    Clear,
}

pub const ARROW_PAN_CELLS: f32 = 4.0;

const PRESSED_COMMANDS: [(Key, Command); 6] = [
    (Key::F3, Command::ToggleStats),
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
        commands.push(Command::Zoom(input.wheel.signum() as i32));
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
        assert_eq!(commands(&input, false), [Command::Zoom(1)]);
        assert!(commands(&input, true).is_empty());
        input.wheel = -2.5;
        assert_eq!(commands(&input, false), [Command::Zoom(-1)]);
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
