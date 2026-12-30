use super::*;

pub(super) fn read_input(rl: &RaylibHandle) -> FrameInput {
    let mouse = rl.get_mouse_position();
    let delta = rl.get_mouse_delta();
    FrameInput {
        mouse: (mouse.x, mouse.y),
        mouse_delta: (delta.x, delta.y),
        wheel: rl.get_mouse_wheel_move(),
        left_down: rl.is_mouse_button_down(MouseButton::MOUSE_BUTTON_LEFT),
        left_pressed: rl.is_mouse_button_pressed(MouseButton::MOUSE_BUTTON_LEFT),
        right_down: rl.is_mouse_button_down(MouseButton::MOUSE_BUTTON_RIGHT),
        right_pressed: rl.is_mouse_button_pressed(MouseButton::MOUSE_BUTTON_RIGHT),
        right_released: rl.is_mouse_button_released(MouseButton::MOUSE_BUTTON_RIGHT),
        middle_down: rl.is_mouse_button_down(MouseButton::MOUSE_BUTTON_MIDDLE),
        middle_pressed: rl.is_mouse_button_pressed(MouseButton::MOUSE_BUTTON_MIDDLE),
        pressed: ALL_KEYS
            .iter()
            .copied()
            .filter(|key| rl.is_key_pressed(keyboard_key(*key)))
            .collect(),
        down: ALL_KEYS
            .iter()
            .copied()
            .filter(|key| rl.is_key_down(keyboard_key(*key)))
            .collect(),
        ..FrameInput::default()
    }
}

pub(super) fn any_key_used(rl: &RaylibHandle) -> bool {
    ALL_KEYS.iter().any(|key| {
        let key = keyboard_key(*key);
        rl.is_key_down(key) || rl.is_key_pressed(key)
    })
}

#[cfg(target_os = "emscripten")]
pub(super) fn user_has_gestured() -> bool {
    crate::web::user_has_gestured()
}

#[cfg(not(target_os = "emscripten"))]
pub(super) fn user_has_gestured() -> bool {
    true
}

pub(super) fn screen_size(rl: &RaylibHandle) -> (i32, i32) {
    (rl.get_screen_width(), rl.get_screen_height())
}

impl App {
    pub(super) fn poll_pad(&mut self) {
        let dt = self.rl.get_frame_time();
        let mut state = self.pad.poll(&self.rl);
        if !platform::gamepad_present(state.connected) {
            state = PadState::default();
        }
        let asking = self.link_question.is_some();
        let battle = matches!(self.screen, Screen::Battle | Screen::Mission(..)) && !asking;
        let build = matches!(self.screen, Screen::Build | Screen::Lesson(_)) && !asking;
        let menu_open = battle
            && self
                .run
                .as_ref()
                .is_some_and(|run| run.controls.menu_open() || run.chat.is_open());
        let frame = self
            .pad_tracker
            .frame(&state, &self.settings.gamepad, menu_open, !build, dt);
        let capturing =
            matches!(self.screen, Screen::Settings(_)) && self.settings_state.capture.is_some();
        let cancels = matches!(
            self.screen,
            Screen::LocalSetup
                | Screen::PlayMenu
                | Screen::OnlineMenu
                | Screen::Tutorial
                | Screen::MissionEnd(..)
                | Screen::LessonEnd(_)
                | Screen::Dev
                | Screen::DevSprites
                | Screen::DevSounds
                | Screen::DevChat
                | Screen::DevBots
                | Screen::Paused(_)
                | Screen::Settings(_)
                | Screen::Skins(..)
                | Screen::HostLobby
                | Screen::JoinForm
                | Screen::NearbyList
                | Screen::ClientLobby
                | Screen::Failed(_)
        );
        self.escape_pressed |=
            pause_requested(&frame) || (frame.cancel && (cancels || asking) && !capturing);
        let discriminant = std::mem::discriminant(&self.screen);
        if self.nav_screen != Some(discriminant) {
            self.nav_screen = Some(discriminant);
            self.ui.reset_nav();
        }
        let delta = self.rl.get_mouse_delta();
        let mouse_active = delta.x != 0.0
            || delta.y != 0.0
            || self.touch.frame().touching
            || self
                .rl
                .is_mouse_button_pressed(MouseButton::MOUSE_BUTTON_LEFT);
        let navigating = asking
            || (!battle
                && !capturing
                && !matches!(
                    self.screen,
                    Screen::DevSprites | Screen::DevSounds | Screen::DevChat | Screen::DevBots
                ));
        let pointer = self.rl.get_mouse_position();
        self.ui.set_pointer(
            (pointer.x, pointer.y),
            self.rl.is_mouse_button_down(MouseButton::MOUSE_BUTTON_LEFT),
        );
        let keyboard_navigates = asking || (navigating && !build && self.join_editing.is_none());
        let key_direction = keyboard_navigates
            .then(|| self.keyboard_direction())
            .flatten();
        let key_activate = keyboard_navigates && self.keyboard_confirms();
        self.ui.begin_nav(
            NavInput {
                direction: frame.step.filter(|_| navigating),
                activate: frame.confirm && navigating && (!build || self.ui.nav_visible()),
                mouse_active,
            }
            .with_keyboard(key_direction, key_activate),
        );
        self.pad_state = state;
        self.pad_frame = frame;
    }

    pub(super) fn follow_access(&mut self) {
        if self.screen != Screen::OnlineMenu {
            self.forget_pick();
        }
        let watching = matches!(
            self.screen,
            Screen::Menu | Screen::PlayMenu | Screen::OnlineMenu
        ) && self.record.is_none()
            && self.probe.is_none()
            && self.menu_probe.is_none();
        self.access_watch.update(self.now_ms(), watching);
        let access = self.access_watch.access();
        if !watching
            || self.awaits_pick()
            || access == self.online_access
            || (self.screen == Screen::OnlineMenu
                && (access == Access::Nothing
                    || self.join_editing.is_some()
                    || self.native_focus.is_some()))
        {
            return;
        }
        if self.screen == Screen::PlayMenu && self.link_question.is_none() {
            let pressing = self.ui.nav_activating()
                || self.rl.is_mouse_button_down(MouseButton::MOUSE_BUTTON_LEFT)
                || self
                    .rl
                    .is_mouse_button_released(MouseButton::MOUSE_BUTTON_LEFT);
            if pressing {
                return;
            }
            let before = play_items(self.online_access);
            let after = play_items(access);
            self.ui
                .refocus(play_focus(&before, &after, self.ui.nav_focus()));
        }
        if self.screen == Screen::OnlineMenu {
            let before = online_items(self.online_access, platform::CAN_HOST_NEARBY);
            let after = online_items(access, platform::CAN_HOST_NEARBY);
            self.ui
                .refocus(play_focus(&before, &after, self.ui.nav_focus()));
        }
        self.online_access = access;
    }

    pub(super) fn detect_hardware(&mut self) {
        let key_used = any_key_used(&self.rl) && !platform::typing();
        let attached = platform::hardware();
        let touched = self.rl.get_touch_point_count() > 0;
        let keyboard = self.keyboard.update(attached.keyboard, key_used, touched);
        self.touch.set_hardware(Hardware {
            gamepad: self.pad_state.connected || attached.gamepad,
            keyboard,
        });
    }

    fn keyboard_direction(&self) -> Option<Dir> {
        [
            (KeyboardKey::KEY_UP, Dir::Up),
            (KeyboardKey::KEY_DOWN, Dir::Down),
            (KeyboardKey::KEY_LEFT, Dir::Left),
            (KeyboardKey::KEY_RIGHT, Dir::Right),
        ]
        .into_iter()
        .find(|(key, _)| self.rl.is_key_pressed(*key) || self.rl.is_key_pressed_repeat(*key))
        .map(|(_, direction)| direction)
    }

    fn keyboard_confirms(&self) -> bool {
        [
            KeyboardKey::KEY_ENTER,
            KeyboardKey::KEY_KP_ENTER,
            KeyboardKey::KEY_SPACE,
        ]
        .into_iter()
        .any(|key| self.rl.is_key_pressed(key))
    }

    pub(super) fn read_frame_input(&self) -> FrameInput {
        let mut input = read_input(&self.rl);
        input.actions_down = self.pad_frame.actions_down.clone();
        input.actions_pressed = self.pad_frame.actions_pressed.clone();
        input
    }

    pub(super) fn move_pad_cursor(&mut self, screen: (i32, i32), dt: f32) {
        let stick = self.pad_frame.stick;
        let position = self.rl.get_mouse_position();
        let next = cursor_step(
            (position.x, position.y),
            stick,
            dt,
            PAD_CURSOR_SPEED,
            (screen.0 as f32, screen.1 as f32),
        );
        if next != (position.x, position.y) {
            self.rl.set_mouse_position(Vector2::new(next.0, next.1));
        }
    }

    pub(super) fn pad_wheel(&self) -> f32 {
        if self.pad_frame.pressed.contains(&crate::gamepad::Button::L1) {
            1.0
        } else if self.pad_frame.pressed.contains(&crate::gamepad::Button::R1) {
            -1.0
        } else {
            0.0
        }
    }
}
