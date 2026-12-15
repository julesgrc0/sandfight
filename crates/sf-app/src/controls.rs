use crate::hud::HudLayout;
use crate::input::{FrameInput, Key};
use sf_core::IVec2;
use sf_game::{Aiming, Buttons, Command, Game, TickInput, WeaponKind};

const HELD_BUTTONS: [(Key, Buttons); 9] = [
    (Key::Left, Buttons::LEFT),
    (Key::A, Buttons::LEFT),
    (Key::Right, Buttons::RIGHT),
    (Key::D, Buttons::RIGHT),
    (Key::Up, Buttons::UP),
    (Key::W, Buttons::UP),
    (Key::Down, Buttons::DOWN),
    (Key::S, Buttons::DOWN),
    (Key::Enter, Buttons::JUMP),
];

const EXTRA_BUTTONS: [(Key, Buttons); 3] = [
    (Key::Q, Buttons::BACKFLIP),
    (Key::Backspace, Buttons::BACKFLIP),
    (Key::Space, Buttons::FIRE),
];

const FUSE_KEYS: [(Key, u8); 5] = [
    (Key::Num1, 1),
    (Key::Num2, 2),
    (Key::Num3, 3),
    (Key::Num4, 4),
    (Key::Num5, 5),
];

#[derive(Default)]
pub struct BattleControls {
    previous_active: Option<(u8, u8)>,
    waiting_for_release: bool,
    menu_open: bool,
    right_press: Option<RightPress>,
    layout: Option<HudLayout>,
}

const CLICK_SLOP: f32 = 4.0;

struct RightPress {
    origin: (f32, f32),
    dragged: bool,
}

impl RightPress {
    fn track(&mut self, mouse: (f32, f32)) {
        let distance = (mouse.0 - self.origin.0).hypot(mouse.1 - self.origin.1);
        self.dragged |= distance >= CLICK_SLOP;
    }
}

impl BattleControls {
    pub fn new() -> BattleControls {
        BattleControls::default()
    }

    pub fn reset(&mut self) {
        self.waiting_for_release = true;
        self.menu_open = false;
        self.right_press = None;
    }

    pub fn menu_open(&self) -> bool {
        self.menu_open
    }

    pub fn set_layout(&mut self, layout: HudLayout) {
        self.layout = Some(layout);
    }

    pub fn input(
        &mut self,
        frame: &FrameInput,
        mouse_cell: Option<IVec2>,
        game: &Game,
    ) -> TickInput {
        let active = game.active_player().zip(game.active_unit());
        if active != self.previous_active {
            self.previous_active = active;
            self.reset();
        }
        if self.waiting_for_release {
            if !frame.down.is_empty() || frame.left_down || frame.right_down {
                return TickInput::default();
            }
            self.waiting_for_release = false;
        }
        let mut commands = Vec::new();
        for (key, fuse) in FUSE_KEYS {
            if frame.pressed.contains(&key) {
                commands.push(Command::SetFuse(fuse));
            }
        }
        if frame.pressed.contains(&Key::Tab) {
            self.menu_open = !self.menu_open;
        }
        self.track_right_button(frame);
        if frame.left_pressed {
            self.click(frame.mouse, mouse_cell, game, &mut commands);
        }
        let mut buttons = Buttons::empty();
        for (key, button) in HELD_BUTTONS.into_iter().chain(EXTRA_BUTTONS) {
            if frame.down.contains(&key) {
                buttons |= button;
            }
        }
        if frame.down.contains(&Key::Shift) {
            buttons |= Buttons::PRECISE;
        }
        TickInput { buttons, commands }
    }

    fn track_right_button(&mut self, frame: &FrameInput) {
        if frame.right_pressed {
            self.right_press = Some(RightPress {
                origin: frame.mouse,
                dragged: false,
            });
        }
        if let Some(press) = &mut self.right_press {
            press.track(frame.mouse);
        }
        if frame.right_released
            && let Some(press) = self.right_press.take()
            && !press.dragged
        {
            self.menu_open = !self.menu_open;
        }
    }

    fn click(
        &mut self,
        mouse: (f32, f32),
        mouse_cell: Option<IVec2>,
        game: &Game,
        commands: &mut Vec<Command>,
    ) {
        if self.menu_open {
            let clicked = self.layout.as_ref().and_then(|layout| {
                layout
                    .weapon_cells
                    .iter()
                    .position(|cell| cell.contains(mouse))
            });
            if let Some(weapon) = clicked.and_then(WeaponKind::from_index) {
                commands.push(Command::SelectWeapon(weapon));
                self.menu_open = false;
            }
            return;
        }
        if game.selected_weapon().spec().aiming == Aiming::Target
            && let Some(cell) = mouse_cell
        {
            commands.push(Command::SetTarget(cell));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::hud_layout;
    use crate::test_game::game_in_action;

    fn held(keys: &[Key]) -> FrameInput {
        FrameInput {
            down: keys.to_vec(),
            ..FrameInput::default()
        }
    }

    fn pressed(keys: &[Key]) -> FrameInput {
        FrameInput {
            pressed: keys.to_vec(),
            down: keys.to_vec(),
            ..FrameInput::default()
        }
    }

    fn controls_for(game: &Game) -> BattleControls {
        let mut controls = BattleControls::new();
        controls.input(&FrameInput::default(), None, game);
        controls
    }

    fn game_with_target_weapon() -> Game {
        let mut game = game_in_action();
        let select = TickInput {
            buttons: Buttons::empty(),
            commands: vec![Command::SelectWeapon(WeaponKind::Airstrike)],
        };
        game.step(&select);
        assert_eq!(game.selected_weapon().spec().aiming, Aiming::Target);
        game
    }

    fn click_at(point: (f32, f32)) -> FrameInput {
        FrameInput {
            mouse: point,
            left_pressed: true,
            left_down: true,
            ..FrameInput::default()
        }
    }

    fn right_press(point: (f32, f32)) -> FrameInput {
        FrameInput {
            mouse: point,
            right_pressed: true,
            right_down: true,
            ..FrameInput::default()
        }
    }

    fn right_hold(point: (f32, f32)) -> FrameInput {
        FrameInput {
            mouse: point,
            right_down: true,
            ..FrameInput::default()
        }
    }

    fn right_release(point: (f32, f32)) -> FrameInput {
        FrameInput {
            mouse: point,
            right_released: true,
            ..FrameInput::default()
        }
    }

    #[test]
    fn right_click_toggles_menu_on_release_only() {
        let game = game_in_action();
        let mut controls = controls_for(&game);
        controls.input(&right_press((100.0, 100.0)), None, &game);
        assert!(!controls.menu_open());
        controls.input(&right_release((102.0, 101.0)), None, &game);
        assert!(controls.menu_open());
        controls.input(&right_press((100.0, 100.0)), None, &game);
        controls.input(&right_release((100.0, 100.0)), None, &game);
        assert!(!controls.menu_open());
    }

    #[test]
    fn right_drag_never_toggles_menu() {
        let game = game_in_action();
        let mut controls = controls_for(&game);
        controls.input(&right_press((100.0, 100.0)), None, &game);
        controls.input(&right_hold((110.0, 100.0)), None, &game);
        controls.input(&right_release((100.0, 100.0)), None, &game);
        assert!(!controls.menu_open());
        controls.input(&right_press((100.0, 100.0)), None, &game);
        controls.input(&right_release((140.0, 100.0)), None, &game);
        assert!(!controls.menu_open());
    }

    #[test]
    fn keys_map_to_buttons() {
        let game = game_in_action();
        let mut controls = controls_for(&game);
        let cases = [
            (Key::Left, Buttons::LEFT),
            (Key::A, Buttons::LEFT),
            (Key::Right, Buttons::RIGHT),
            (Key::D, Buttons::RIGHT),
            (Key::Up, Buttons::UP),
            (Key::W, Buttons::UP),
            (Key::Down, Buttons::DOWN),
            (Key::S, Buttons::DOWN),
            (Key::Enter, Buttons::JUMP),
            (Key::Q, Buttons::BACKFLIP),
            (Key::Backspace, Buttons::BACKFLIP),
            (Key::Space, Buttons::FIRE),
            (Key::Shift, Buttons::PRECISE),
        ];
        for (key, button) in cases {
            assert_eq!(controls.input(&held(&[key]), None, &game).buttons, button);
        }
        let both = controls.input(&held(&[Key::Left, Key::Space]), None, &game);
        assert_eq!(both.buttons, Buttons::LEFT | Buttons::FIRE);
    }

    #[test]
    fn fuse_and_select_are_sent_once() {
        let game = game_in_action();
        let mut controls = controls_for(&game);
        let first = controls.input(&pressed(&[Key::Num3]), None, &game);
        assert_eq!(first.commands, [Command::SetFuse(3)]);
        let second = controls.input(&held(&[Key::Num3]), None, &game);
        assert!(second.commands.is_empty());
        controls.set_layout(hud_layout((1280, 720), 2));
        let layout = hud_layout((1280, 720), 2);
        let tab = controls.input(&pressed(&[Key::Tab]), None, &game);
        assert!(tab.commands.is_empty());
        assert!(controls.menu_open());
        let cell = layout.weapon_cells[2];
        let point = ((cell.x + 1) as f32, (cell.y + 1) as f32);
        let click = controls.input(&click_at(point), None, &game);
        assert_eq!(click.commands, [Command::SelectWeapon(WeaponKind::Rifle)]);
        assert!(!controls.menu_open());
        let again = controls.input(&held(&[]), None, &game);
        assert!(again.commands.is_empty());
    }

    #[test]
    fn menu_clicks_never_set_targets() {
        let game = game_with_target_weapon();
        let mut controls = controls_for(&game);
        controls.set_layout(hud_layout((1280, 720), 2));
        let cell = Some(IVec2 { x: 40, y: 20 });
        let open = controls.input(&click_at((1.0, 1.0)), cell, &game);
        assert_eq!(open.commands, [Command::SetTarget(IVec2 { x: 40, y: 20 })]);
        controls.input(&right_press((0.0, 0.0)), cell, &game);
        controls.input(&right_release((0.0, 0.0)), cell, &game);
        assert!(controls.menu_open());
        let blocked = controls.input(&click_at((1.0, 1.0)), cell, &game);
        assert!(blocked.commands.is_empty());
        assert!(controls.menu_open());
    }

    #[test]
    fn held_keys_reset_on_turn_change() {
        let mut game = game_in_action();
        let mut controls = controls_for(&game);
        let fire = held(&[Key::Space]);
        assert_eq!(controls.input(&fire, None, &game).buttons, Buttons::FIRE);
        let idle = TickInput::default();
        let first_player = game.active_player();
        for _ in 0..20_000 {
            game.step(&idle);
            if game.active_player().is_some() && game.active_player() != first_player {
                break;
            }
        }
        assert_ne!(game.active_player(), first_player);
        assert_eq!(controls.input(&fire, None, &game), TickInput::default());
        assert_eq!(controls.input(&fire, None, &game), TickInput::default());
        assert_eq!(
            controls.input(&FrameInput::default(), None, &game),
            TickInput::default()
        );
        assert_eq!(controls.input(&fire, None, &game).buttons, Buttons::FIRE);
    }
}
