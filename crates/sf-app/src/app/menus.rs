use super::*;
use crate::general_settings::GeneralOption;
use sf_lang::{fill, tr};

impl App {
    pub(super) fn dispatch(&mut self, event: ScreenEvent) {
        let starting_local = event == ScreenEvent::StartLocal;
        let starting_online = matches!(event, ScreenEvent::StartOnline | ScreenEvent::OnlineBuild);
        let opening_host = event == ScreenEvent::Menu(MenuItem::Host);
        let starting_playground = event == ScreenEvent::Menu(MenuItem::DevPlayground);
        let starting_dev_room = event == ScreenEvent::Menu(MenuItem::DevRoom);
        let opening_skins = matches!(event, ScreenEvent::OpenSkins(_));
        let resuming = event == ScreenEvent::Resume;
        let starting_mission = match event {
            ScreenEvent::StartMission(subject, level) => Some((subject, level)),
            _ => None,
        };
        let starting_lesson = match event {
            ScreenEvent::StartLesson(element) => Some(element),
            _ => None,
        };
        let experimenting = event == ScreenEvent::Experiment;
        let opening_settings = matches!(
            event,
            ScreenEvent::OpenSettings | ScreenEvent::Menu(MenuItem::Settings)
        );
        if event == ScreenEvent::Menu(MenuItem::Local) {
            self.open_setup_page(SetupTab::Map);
        }
        if event == ScreenEvent::Menu(MenuItem::Tutorial) {
            self.tutorial_scroll = PageScroll::default();
            self.tutorial_target = None;
        }
        if let Some(next) = next_screen(&self.screen, &event) {
            if next != self.screen {
                if next == Screen::OnlineMenu || self.screen == Screen::OnlineMenu {
                    self.join_editing = None;
                }
                self.restart_screen_clock();
                if next == Screen::PlayMenu {
                    self.access_watch.refresh(self.now_ms());
                }
            }
            self.screen = next;
        }
        if self.screen != Screen::DevBots {
            self.dev.end_brain_runs();
            self.trial_stage = None;
        }
        match self.screen {
            Screen::Menu | Screen::PlayMenu | Screen::OnlineMenu => {
                self.lesson = None;
                self.leave_online();
                self.end_playground();
            }
            Screen::Tutorial => {
                self.lesson = None;
                self.leave_online();
                self.end_playground();
            }
            Screen::Mission(..) if let Some((subject, level)) = starting_mission => {
                self.start_mission(subject, level);
            }
            Screen::Lesson(_) if let Some(element) = starting_lesson => self.start_lesson(element),
            Screen::Lesson(_) if experimenting => self.experiment(),
            Screen::Build if starting_playground && DEV_TOOLS => self.start_playground(),
            Screen::Build if starting_dev_room && DEV_TOOLS => self.open_dev_room(),
            Screen::Build if starting_local => self.start_match(),
            Screen::Build if starting_online => self.start_online_match(),
            Screen::HostLobby if opening_host => self.open_host_lobby(),
            Screen::JoinForm => self.join_editing = None,
            Screen::NearbyList => self.open_nearby_list(),
            Screen::Failed(_) => {
                self.close_simulated_room();
                self.close_nearby_list();
            }
            Screen::DevSprites if DEV_TOOLS => self.dev.open(&self.source),
            Screen::DevSounds if DEV_TOOLS => self.dev.open_sounds(),
            Screen::DevChat if DEV_TOOLS => self.dev.open_chat(),
            Screen::DevBots if DEV_TOOLS => self.dev.open_brains(&sf_assets::source_dir()),
            Screen::Skins(target, _) if opening_skins => self.begin_skin_edit(target),
            Screen::Settings(_) if opening_settings => {
                self.settings_state = SettingsState::default();
                self.key_names = read_layout(&self.rl);
            }
            _ => {}
        }
        if resuming && let Some(event) = self.online_resume_event() {
            self.dispatch(event);
        }
    }

    pub(super) fn open_setup_page(&mut self, tab: SetupTab) -> u64 {
        let seed = self.fresh_seed();
        self.setup.open_page(tab, seed);
        self.setup_scroll.reset();
        seed
    }

    pub(super) fn prepare_setup_page(
        &mut self,
        players: usize,
        lobby: Option<usize>,
    ) -> (SetupLayout, bool) {
        let screen = screen_size(&self.rl);
        let now = self.rl.get_time();
        let key = PreviewKey::of(&self.setup.settings, players, self.setup.seed);
        self.map_preview.request(key, now);
        self.map_preview.update(now);
        let metrics = MenuMetrics {
            scale: ui_scale(screen, self.coarse),
            coarse: self.coarse,
        };
        let content = SetupContent {
            tab: self.setup.tab,
            lobby,
            map_fields: self.setup.map_fields().len(),
            full_width_fields: self.setup.full_width_fields(),
            tabs: SetupTab::ALL.map(|tab| self.ui.text_width(tr(tab.label()), metrics.scale)),
            seats: self.setup.seats.len(),
        };
        let area = self.ui.menu_area(screen);
        let layout = setup_layout((area.w, area.h), metrics, &content).shifted(area.x, area.y);
        let dragged = self.scroll_setup_list(&layout);
        self.refresh_map_picture(&layout);
        (layout, dragged)
    }

    fn scroll_setup_list(&mut self, layout: &SetupLayout) -> bool {
        let frame = layout
            .scrolling(self.setup.tab)
            .filter(|_| self.setup.open.is_none())
            .and_then(|list| list.frame(layout.scale));
        self.scroll_frame(frame)
    }

    pub(super) fn scroll_frame(&mut self, frame: Option<ListFrame>) -> bool {
        let focus_step = self.ui.take_nav_scroll();
        let Some(frame) = frame else {
            return false;
        };
        let input = read_input(&self.rl);
        let pad_wheel = self.pad_wheel();
        if let Some(direction) = focus_step {
            self.setup_scroll.follow(&frame, direction);
        }
        let dragged = self.setup_scroll.step(
            &frame,
            &ScrollInput {
                pointer: input.mouse,
                pressed: input.left_pressed,
                down: input.left_down,
                wheel: input.wheel,
                pad_wheel,
                touch: self.coarse,
                locked: false,
            },
        );
        self.ui.watch_scroll(self.setup_scroll.window(&frame));
        dragged
    }

    fn refresh_map_picture(&mut self, layout: &SetupLayout) {
        let Some(map) = &layout.map else {
            return;
        };
        let (Some(image), Some(key)) = (self.map_preview.image(), self.map_preview.shown_key())
        else {
            self.map_picture = None;
            return;
        };
        let edge = 2 * layout.scale;
        let room = (map.preview.w - 2 * edge, map.preview.h - 2 * edge);
        let island = key.size.dimensions().0 as u32;
        let columns = shown_columns((island, image.height), room);
        let size = fitted((columns, image.height), room);
        if self.map_picture.as_ref().is_some_and(|picture| {
            (picture.key, picture.columns, picture.size) == (key, columns, size)
        }) {
            return;
        }
        let resized = image.middle(columns).resized(size.0, size.1);
        let pixels = RgbaImage {
            width: resized.width,
            height: resized.height,
            pixels: resized.rgba,
        };
        let texture = rgba_texture(&mut self.rl, &self.thread, &pixels);
        self.map_picture = Some(MapPicture {
            key,
            columns,
            size,
            texture,
        });
    }

    pub(super) fn follow_setup_tab(&mut self, action: SetupAction) {
        if matches!(action, SetupAction::Tab(tab) if tab != self.setup.tab) {
            self.setup_scroll.reset();
        }
    }

    pub(super) fn frame_menu(&mut self) {
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let items = menu_items(DEV_TOOLS, platform::CAN_QUIT);
        let labels: Vec<MenuButton> = items
            .iter()
            .map(|(item, label)| {
                let button = MenuButton::new(tr(label)).icon(item.icon());
                if *item == MenuItem::Play {
                    button.primary()
                } else {
                    button
                }
            })
            .collect();
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw_lively(&mut d, screen);
        let clicked = self.ui.draw_menu(&mut d, screen, scale, &labels);
        draw_veil(&mut d, screen, veil);
        drop(d);
        let Some(index) = clicked else {
            return;
        };
        if let Some(audio) = &self.audio {
            audio.click();
        }
        match items[index].0 {
            MenuItem::Quit => {
                platform::leave();
                self.quit_requested = !IS_WEB && !IS_MOBILE;
            }
            item => self.dispatch(ScreenEvent::Menu(item)),
        }
    }

    pub(super) fn frame_play_menu(&mut self) {
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let escape = self.escape_pressed;
        let items = play_items(self.online_access);
        let mut labels: Vec<MenuButton> = items
            .iter()
            .map(|(item, label)| {
                let button = MenuButton::new(tr(label)).icon(item.icon());
                if *item == MenuItem::Local {
                    button.primary()
                } else {
                    button
                }
            })
            .collect();
        labels.push(MenuButton::new(tr("Retour")).icon(Icon::ArrowLeft));
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        let clicked = self
            .ui
            .draw_buttons(&mut d, screen, scale, tr("Jouer"), &labels);
        draw_veil(&mut d, screen, veil);
        drop(d);
        if escape {
            self.dispatch(ScreenEvent::Back);
            return;
        }
        let Some(index) = clicked else {
            return;
        };
        self.play_click();
        match items.get(index) {
            Some((item, _)) => self.dispatch(ScreenEvent::Menu(*item)),
            None => self.dispatch(ScreenEvent::Back),
        }
    }

    pub(super) fn frame_setup(&mut self) {
        let screen = screen_size(&self.rl);
        let escape = self.escape_pressed;
        let seat_skins = self.seat_skins(self.setup.seats.len());
        let look = self.preview_look();
        self.skin_previews
            .prepare(&mut self.atlas, look, &seat_skins);
        let (layout, dragged) = self.prepare_setup_page(self.setup.seats.len(), None);
        let veil = self.veil();
        let previews: Vec<Option<&Sprite>> = seat_skins
            .iter()
            .map(|skin| {
                self.skin_previews
                    .frames(skin)
                    .and_then(|frames| frames.first())
            })
            .collect();
        let view = SetupView {
            setup: &self.setup,
            lobby: None,
            previews: &previews,
            map: self.map_picture.as_ref().map(|picture| &picture.texture),
            map_ready: self.map_preview.is_current(),
            first_row: self.setup_scroll.first_row,
            dragged,
        };
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        let actions = self.ui.draw_setup(&mut d, &layout, &view);
        draw_veil(&mut d, screen, veil);
        drop(d);
        if escape {
            if !self.setup.close() {
                self.dispatch(ScreenEvent::Back);
            }
            return;
        }
        for action in actions {
            self.play_click();
            self.follow_setup_tab(action);
            if let Some(event) = self.setup.apply(action) {
                self.dispatch(event);
            }
        }
    }

    pub(super) fn pump_paused(&mut self) -> bool {
        let Some(mut run) = self.run.take() else {
            return false;
        };
        let event = self.pump_online(&mut run, true);
        self.run = Some(run);
        let Some(event) = event else {
            return false;
        };
        self.blank_frame();
        self.dispatch(event);
        true
    }

    fn preview_look(&self) -> Option<sf_assets::look::Look> {
        Some(Look::resolve(None, self.launch_theme).sprites())
    }

    fn skin_code_of(&self, target: SkinTarget) -> SkinCode {
        match target {
            SkinTarget::Seat(seat) => self
                .settings
                .skins
                .seats
                .get(seat)
                .copied()
                .unwrap_or_else(|| Skin::default_for(seat).to_code()),
            SkinTarget::Online => self.settings.skins.online,
        }
    }

    pub(super) fn begin_skin_edit(&mut self, target: SkinTarget) {
        self.skin_draft = Skin::from_code(self.skin_code_of(target));
        self.skin_pose = Pose::Standing;
    }

    fn commit_skin(&mut self, target: SkinTarget) {
        let code = self.skin_draft.to_code();
        match target {
            SkinTarget::Seat(seat) => {
                if let Some(slot) = self.settings.skins.seats.get_mut(seat) {
                    *slot = code;
                }
            }
            SkinTarget::Online => {
                self.settings.skins.online = code;
                if let Some(online) = self.online.as_mut() {
                    online.set_skin(code);
                }
            }
        }
        self.save_settings();
    }

    pub(super) fn frame_skins(&mut self, target: SkinTarget) {
        if target == SkinTarget::Online && self.online.is_some() {
            let Some(phase) = self.pump_lobby() else {
                self.blank_frame();
                return;
            };
            if matches!(phase, OnlinePhase::Build | OnlinePhase::Playing) {
                self.screen = Screen::ClientLobby;
                self.dispatch(ScreenEvent::OnlineBuild);
                return;
            }
        }
        let escape = self.escape_pressed;
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let draft = self.skin_draft;
        let look = self.preview_look();
        let pose = self.skin_pose;
        self.skin_previews
            .prepare_pose(&mut self.atlas, look, &[draft], pose);
        let frame = if self.settings.graphics.animations {
            (self.rl.get_time() * 2.0) as usize % 2
        } else {
            0
        };
        let veil = self.veil();
        let frames = self.skin_previews.pose_frames(&draft, pose).unwrap_or(&[]);
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        let view = SkinView {
            skin: draft,
            frames,
            frame,
        };
        let actions = self.ui.draw_skins(&mut d, screen, scale, &view);
        draw_veil(&mut d, screen, veil);
        drop(d);
        if escape {
            self.dispatch(ScreenEvent::Back);
            return;
        }
        for action in actions {
            self.play_click();
            match action {
                SkinAction::Edit(edit) => {
                    self.skin_draft = apply_edit(self.skin_draft, edit);
                    self.skin_pose = if shows_canopy(edit) {
                        Pose::Falling
                    } else {
                        Pose::Standing
                    };
                }
                SkinAction::Shuffle => {
                    let mut rng = XorShift::new((self.rl.get_time() * 1000.0) as u32);
                    self.skin_draft = random_skin(self.skin_draft, &mut rng);
                    self.skin_pose = Pose::Standing;
                }
                SkinAction::Confirm => {
                    self.commit_skin(target);
                    self.dispatch(ScreenEvent::Back);
                    return;
                }
                SkinAction::Back => {
                    self.dispatch(ScreenEvent::Back);
                    return;
                }
            }
        }
    }

    pub(super) fn commit_settings(&mut self) {
        self.save_settings();
        crate::language::apply(self.settings.language);
        if let Some(run) = self.run.as_mut() {
            run.controls.set_bindings(self.settings.bindings.clone());
        }
        self.apply_graphics();
        if let Some(audio) = &self.audio {
            audio.set_volume(self.settings.volume);
        }
    }

    pub(super) fn frame_settings(&mut self) {
        if self.pump_paused() {
            return;
        }
        let now = self.rl.get_time();
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let keyboard_tab = !IS_MOBILE || platform::hardware().keyboard;
        if !keyboard_tab && self.settings_state.tab == SettingsTab::Keyboard {
            self.settings_state.tab = SettingsTab::General;
        }
        let tab = self.settings_state.tab;
        let area = self.ui.menu_area(screen);
        let mut layout = settings_layout(tab, (area.w, area.h), scale, self.coarse, IS_WEB)
            .shifted(area.x, area.y);
        if !keyboard_tab {
            layout = layout.without_tab(SettingsTab::Keyboard);
        }
        let input = read_input(&self.rl);
        let mut typed = Vec::new();
        while let Some(character) = self.rl.get_char_pressed() {
            typed.push(character);
        }
        if self.escape_pressed {
            if self.settings_state.capture.take().is_none() {
                self.blank_frame();
                self.dispatch(ScreenEvent::Back);
                return;
            }
        } else if let Some((action, slot)) = self.settings_state.capture {
            let released = match tab {
                SettingsTab::Gamepad => match captured_button(&self.pad_frame.pressed) {
                    Capture::Bind(button) => {
                        Some(self.settings.gamepad.assign(action, slot, button))
                    }
                    Capture::Nothing | Capture::Cancel => None,
                },
                _ => captured(&input.pressed, &typed)
                    .map(|(key, glyph)| self.settings.bindings.assign(action, slot, key, glyph)),
            };
            if let Some(released) = released {
                self.settings_state.capture = None;
                self.settings_state.notice =
                    released_notice(&released).map(|text| (text, now + NOTICE_SECONDS));
                self.commit_settings();
            }
        }
        let total = layout.total_rows;
        let visible = layout.visible_rows;
        let frame = ListFrame {
            list: layout.list,
            bar: layout.bar,
            bar_hit: layout.bar_hit,
            pitch: layout.row_pitch,
            total,
            visible,
        };
        let pad_wheel = self.pad_wheel();
        let scroll_input = ScrollInput {
            pointer: input.mouse,
            pressed: input.left_pressed,
            down: input.left_down,
            wheel: input.wheel,
            pad_wheel,
            touch: false,
            locked: false,
        };
        let mut before_drag = self.settings_state.scroll;
        before_drag.step(&frame, &scroll_input);
        let zoom_track = zoom_slider_track(tab, &layout, before_drag.first_row);
        let slider = self.settings_state.slider.step(
            zoom_track.as_ref(),
            input.mouse,
            input.left_pressed,
            input.left_down,
        );
        let sliding = self.settings_state.slider.held() || slider.released;
        let list_dragged = self.settings_state.scroll.step(
            &frame,
            &ScrollInput {
                touch: self.coarse,
                locked: sliding,
                ..scroll_input
            },
        );
        let view = SettingsView {
            layout: &layout,
            tab: self.settings_state.tab,
            bindings: &self.settings.bindings,
            key_names: &self.key_names,
            pad: &self.settings.gamepad,
            pad_connected: self.pad_state.connected,
            capture: self.settings_state.capture,
            first_row: self.settings_state.scroll.first_row,
            notice: self.settings_state.notice_at(now),
            mouse: input.mouse,
            right_pressed: input.right_pressed,
            settings: &self.settings,
            web: IS_WEB,
        };
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        if list_dragged || sliding {
            d.gui_lock();
        }
        let mut actions = self.ui.draw_settings(&mut d, screen, scale, &view);
        d.gui_unlock();
        draw_veil(&mut d, screen, veil);
        drop(d);
        actions.extend(
            slider
                .value
                .filter(|&value| value != self.settings.zoom_sensitivity)
                .map(SettingsAction::SetZoomSensitivity),
        );
        for action in actions {
            if !matches!(action, SettingsAction::SetZoomSensitivity(_)) {
                self.play_click();
            }
            match action {
                SettingsAction::SetZoomSensitivity(value) => {
                    self.settings.zoom_sensitivity = value;
                }
                SettingsAction::Tab(tab) => {
                    self.settings_state.tab = tab;
                    self.settings_state.scroll.reset();
                    self.settings_state.capture = None;
                }
                SettingsAction::ChoosePreset(preset) => {
                    self.settings.graphics.choose_preset(preset, IS_WEB);
                    self.commit_settings();
                }
                SettingsAction::StepOption(option, direction) => {
                    self.settings.graphics.step(option, direction, IS_WEB);
                    self.commit_settings();
                }
                SettingsAction::StepGeneral(option, direction) => {
                    self.settings.step_general(option, direction);
                    self.commit_settings();
                    if option == GeneralOption::Vibration && self.settings.vibration {
                        platform::vibrate(Buzz::Toggle);
                    }
                }
                SettingsAction::Capture(action, slot) => {
                    self.settings_state.capture = Some((action, slot));
                    self.settings_state.notice = None;
                }
                SettingsAction::Clear(action, slot) => {
                    match tab {
                        SettingsTab::Gamepad => self.settings.gamepad.clear(action, slot),
                        _ => self.settings.bindings.clear(action, slot),
                    }
                    self.settings_state.capture = None;
                    self.commit_settings();
                }
                SettingsAction::Defaults => {
                    match tab {
                        SettingsTab::General => self.settings.reset_general(),
                        SettingsTab::Graphics => self.settings.reset_graphics(),
                        SettingsTab::Keyboard => self.settings.bindings.reset(),
                        SettingsTab::Gamepad => self.settings.gamepad.reset(),
                    }
                    self.settings_state.capture = None;
                    self.settings_state.notice = None;
                    self.commit_settings();
                }
                SettingsAction::Back => {
                    self.dispatch(ScreenEvent::Back);
                    return;
                }
            }
        }
        if slider.released {
            self.commit_settings();
        }
    }

    pub(super) fn frame_paused(&mut self) {
        if self.pump_paused() {
            return;
        }
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let escape = self.escape_pressed;
        let veil = self.veil();
        let lesson = matches!(
            &self.screen,
            Screen::Paused(previous) if matches!(**previous, Screen::Lesson(_))
        );
        let mission = match &self.screen {
            Screen::Paused(previous) => match **previous {
                Screen::Mission(subject, level) => Some((subject, level)),
                _ => None,
            },
            _ => None,
        };
        let mut buttons = vec![MenuButton::new(tr("Reprendre")).icon(Icon::Play).primary()];
        let mut events = vec![ScreenEvent::Resume];
        if let Some((subject, level)) = mission {
            buttons.push(MenuButton::new(tr("Recommencer")).icon(Icon::Refresh));
            events.push(ScreenEvent::StartMission(subject, level));
        }
        buttons.push(MenuButton::new(tr("Réglages")).icon(Icon::Settings));
        events.push(ScreenEvent::OpenSettings);
        let quit = if mission.is_some() {
            "Quitter la mission"
        } else if lesson {
            "Quitter la leçon"
        } else {
            "Abandonner"
        };
        buttons.push(MenuButton::new(tr(quit)).icon(Icon::LogOut));
        events.push(ScreenEvent::Abandon);
        let note = self
            .run
            .as_ref()
            .and_then(|run| run.source.as_ref())
            .and_then(MatchSource::table_code)
            .map(|code| fill(tr("Code de table : {0}"), &[&code]));
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        let title = tr("Pause");
        let clicked = match &note {
            Some(note) => self
                .ui
                .draw_noted_menu(&mut d, screen, scale, title, note, &buttons),
            None => self.ui.draw_buttons(&mut d, screen, scale, title, &buttons),
        };
        draw_veil(&mut d, screen, veil);
        drop(d);
        let chosen = clicked.and_then(|index| events.get(index).cloned());
        if let Some(event) = chosen.or(escape.then_some(ScreenEvent::Resume)) {
            self.dispatch(event);
        }
    }
}
