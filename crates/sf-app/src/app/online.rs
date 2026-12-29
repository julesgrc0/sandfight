use super::*;
use sf_lang::tr;

impl App {
    pub(super) fn online_resume_event(&self) -> Option<ScreenEvent> {
        let source = self.run.as_ref()?.source.as_ref()?;
        match source {
            MatchSource::Online(online) => resume_event(online.game()?.phase()),
            MatchSource::Local(_) | MatchSource::Course(_) => None,
        }
    }

    pub(super) fn now_ms(&self) -> u64 {
        (self.rl.get_time() * 1000.0) as u64
    }

    pub(super) fn leave_online(&mut self) {
        self.close_simulated_room();
        self.close_nearby_list();
        self.room = None;
        if let Some(mut online) = self.online.take() {
            online.leave();
        }
        if let Some(mut source) = self.run.take().and_then(|run| run.source) {
            source.leave();
        }
    }

    pub(super) fn open_host_lobby(&mut self) {
        if self.online_access == Access::Bluetooth {
            self.open_nearby_lobby();
            return;
        }
        let code = net_backend::new_room_code();
        let server = net_backend::default_server();
        self.room = Some((code.clone(), server.clone()));
        let transport = net_backend::host_transport(code.clone(), server);
        let seed = self.open_setup_page(SetupTab::Players);
        let name = self.player_name();
        self.online = Some(OnlineMatch::host(
            transport,
            self.setup.settings.clone(),
            &name,
            seed,
            code,
            self.settings.skins.online,
        ));
    }

    pub(super) fn player_name(&self) -> String {
        join_form_state("", &self.join_name).name
    }

    #[cfg(not(target_os = "emscripten"))]
    fn open_nearby_lobby(&mut self) {
        let Some(radio) = nearby::new_radio() else {
            self.dispatch(ScreenEvent::Failed(NO_BLUETOOTH.to_string()));
            return;
        };
        let name = self.player_name();
        let transport = net_backend::nearby_host_transport(radio, &name);
        let seed = self.open_setup_page(SetupTab::Players);
        self.online = Some(OnlineMatch::host_nearby(
            transport,
            self.setup.settings.clone(),
            &name,
            seed,
            self.settings.skins.online,
        ));
    }

    #[cfg(not(target_os = "emscripten"))]
    pub(super) fn open_nearby_list(&mut self) {
        if self.browser.is_some() {
            return;
        }
        let Some(radio) = nearby::new_radio() else {
            self.dispatch(ScreenEvent::Failed(NO_BLUETOOTH.to_string()));
            return;
        };
        self.browser = Some(NearbyBrowser::new(radio));
        self.setup_scroll.reset();
    }

    #[cfg(not(target_os = "emscripten"))]
    pub(super) fn close_nearby_list(&mut self) {
        self.browser = None;
    }

    #[cfg(not(target_os = "emscripten"))]
    fn join_nearby(&mut self, place: &str) {
        let Some(browser) = self.browser.take() else {
            return;
        };
        self.enter_nearby(browser.into_radio(), place);
    }

    #[cfg(target_os = "emscripten")]
    fn join_nearby(&mut self, place: &str) {
        match nearby::new_radio() {
            Some(radio) => self.enter_nearby(radio, place),
            None => self.dispatch(ScreenEvent::PickFailed(NO_BLUETOOTH.to_string())),
        }
    }

    fn enter_nearby(&mut self, radio: nearby::AppRadio, place: &str) {
        let transport = net_backend::nearby_join_transport(radio, place);
        self.online = Some(OnlineMatch::join_nearby(
            transport,
            &self.player_name(),
            self.settings.skins.online,
        ));
        self.join_started_ms = self.now_ms();
        self.setup_scroll.reset();
        self.dispatch(ScreenEvent::JoinOnline);
    }

    #[cfg(not(target_os = "emscripten"))]
    pub(super) fn frame_nearby_list(&mut self) {
        let Some(browser) = self.browser.as_mut() else {
            self.blank_frame();
            self.dispatch(ScreenEvent::Back);
            return;
        };
        let before = browser.poll();
        if let Some(reason) = browser.failure() {
            let reason = reason.to_string();
            self.blank_frame();
            self.dispatch(ScreenEvent::Failed(reason));
            return;
        }
        let places = browser.places().to_vec();
        if let Some(before) = before
            && self.ui.nav_visible()
        {
            let (first_row, focus) = nearby::follow_place(
                &before,
                &places,
                self.setup_scroll.first_row,
                self.ui.nav_focus(),
            );
            self.setup_scroll.first_row = first_row;
            self.ui.refocus(focus);
        }
        let escape = self.escape_pressed;
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let list = self.ui.nearby_name_list(screen, scale, places.len());
        let dragged = self.scroll_frame(list.frame(scale));
        let view = NearbyListView {
            places: &places,
            first_row: self.setup_scroll.first_row,
            dragged,
        };
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        let action = self.ui.draw_nearby_list(&mut d, screen, scale, &view);
        draw_veil(&mut d, screen, veil);
        drop(d);
        if escape || action == Some(NearbyListAction::Back) {
            self.play_click();
            self.dispatch(ScreenEvent::Back);
        } else if action == Some(NearbyListAction::Skin) {
            self.play_click();
            self.dispatch(ScreenEvent::OpenSkins(SkinTarget::Online));
        } else if let Some(NearbyListAction::Choose(index)) = action
            && let Some(place) = places.get(index)
        {
            self.play_click();
            self.join_nearby(&place.id);
        }
    }

    #[cfg(not(target_os = "emscripten"))]
    fn choose_nearby(&mut self) {
        self.dispatch(ScreenEvent::BrowseNearby);
    }

    #[cfg(not(target_os = "emscripten"))]
    fn follow_pick(&mut self) {}

    #[cfg(not(target_os = "emscripten"))]
    pub(super) fn forget_pick(&mut self) {}

    #[cfg(not(target_os = "emscripten"))]
    pub(super) fn awaits_pick(&self) -> bool {
        false
    }

    #[cfg(target_os = "emscripten")]
    fn choose_nearby(&mut self) {
        if !self.picking {
            self.picking = true;
            crate::web::radio_pick();
        }
    }

    #[cfg(target_os = "emscripten")]
    fn follow_pick(&mut self) {
        if !self.picking {
            return;
        }
        match crate::web::radio_picked() {
            Picked::Waiting => {}
            Picked::Chosen => {
                self.picking = false;
                self.join_nearby("");
            }
            Picked::Abandoned | Picked::Nothing => self.picking = false,
            Picked::Refused => {
                self.dispatch(ScreenEvent::PickFailed(NO_BLUETOOTH.to_string()));
            }
        }
    }

    #[cfg(target_os = "emscripten")]
    pub(super) fn forget_pick(&mut self) {
        self.picking = false;
    }

    #[cfg(target_os = "emscripten")]
    pub(super) fn awaits_pick(&self) -> bool {
        self.picking
    }

    #[cfg(target_os = "emscripten")]
    fn open_nearby_lobby(&mut self) {}

    #[cfg(target_os = "emscripten")]
    pub(super) fn open_nearby_list(&mut self) {}

    #[cfg(target_os = "emscripten")]
    pub(super) fn close_nearby_list(&mut self) {}

    #[cfg(target_os = "emscripten")]
    pub(super) fn frame_nearby_list(&mut self) {
        self.screen = Screen::OnlineMenu;
    }

    pub(super) fn enter_link(&mut self, link: &sf_net::JoinLink, choice: LinkChoice) {
        self.link_question = None;
        self.lesson = None;
        self.leave_online();
        self.end_playground();
        if choice == LinkChoice::Prefill {
            self.fill_join_form(link);
        } else {
            self.open_join_link(link);
        }
    }

    fn fill_join_form(&mut self, link: &sf_net::JoinLink) {
        self.restart_screen_clock();
        self.screen = Screen::JoinForm;
        self.join_editing = None;
        self.join_code.clear();
        self.join_code.push_str(&link.to_sf_url());
    }

    pub fn open_join_link(&mut self, link: &sf_net::JoinLink) {
        self.fill_join_form(link);
        if self.start_join() {
            self.dispatch(ScreenEvent::JoinOnline);
        }
    }

    fn start_join(&mut self) -> bool {
        let state = join_form_state(&self.join_code, &self.join_name);
        let Some(link) = state.link else {
            return false;
        };
        self.setup_scroll.reset();
        let server = link
            .signaling
            .as_deref()
            .and_then(|spec| SignalingServer::parse(spec).ok())
            .unwrap_or_else(net_backend::default_server);
        self.room = Some((link.code.clone(), server));
        let transport = net_backend::join_transport(&link, &state.name);
        self.online = Some(OnlineMatch::join(
            transport,
            &state.name,
            self.settings.skins.online,
        ));
        self.join_started_ms = self.now_ms();
        true
    }

    fn copy_link(&mut self, code: &str) {
        let Ok(code) = sf_net::RoomCode::parse(code) else {
            return;
        };
        let link = net_backend::shared_link(code, &net_backend::default_server());
        let url = platform::invite_url(&link, platform::share_base().as_deref());
        if platform::copy_text(&url) {
            self.link_copied_until = self.rl.get_time() + LINK_COPIED_SECONDS;
        }
    }

    pub(super) fn start_online_match(&mut self) {
        let Some(online) = self.online.take() else {
            self.screen = Screen::Menu;
            return;
        };
        let settings = online.settings().unwrap_or_default().sanitized();
        let seats = vec![Seat::Human; online.players().len()];
        let skins = lobby_skins(online.players());
        let now_ms = self.now_ms();
        let source = MatchSource::Online(Box::new(online));
        let skins = resolved_skins(&skins);
        self.new_run(seats, skins, settings, None, Some(source), now_ms);
    }

    pub(super) fn pump_lobby(&mut self) -> Option<OnlinePhase> {
        let now_ms = self.now_ms();
        let online = self.online.as_mut()?;
        online.update(now_ms);
        let phase = online.phase();
        if let OnlinePhase::Failed(reason) = &phase {
            let reason = reason.clone();
            self.dispatch(ScreenEvent::Failed(reason));
            return None;
        }
        Some(phase)
    }

    pub(super) fn frame_link_question(&mut self) {
        if self.online.is_some() {
            if self.pump_lobby().is_none() {
                self.blank_frame();
                return;
            }
        } else if self.pump_paused() {
            return;
        }
        let escape = self.escape_pressed;
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let metrics = MenuMetrics {
            scale,
            coarse: self.coarse,
        };
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        draw_veil(&mut d, screen, veil);
        self.ui.update_text_size(&mut d, scale);
        let layout = link_question_layout(screen, &metrics, self.ui.text_size(scale));
        let answer = draw_choice_dialog(
            &mut d,
            &mut self.ui,
            screen,
            scale,
            &layout,
            tr(LINK_QUESTION),
            &[
                (tr(LINK_QUESTION_JOIN), true, Emphasis::Primary),
                (tr(LINK_QUESTION_STAY), false, Emphasis::Normal),
            ],
        );
        drop(d);
        match answer {
            Some(true) if !escape => {
                self.play_click();
                if let Some(link) = self.link_question.take() {
                    let choice = link_entry(&link, &net_backend::default_server());
                    self.enter_link(&link, choice);
                }
            }
            Some(false) => {
                self.play_click();
                self.link_question = None;
                self.nav_screen = None;
            }
            _ if escape => {
                self.link_question = None;
                self.nav_screen = None;
            }
            _ => {}
        }
    }

    pub(super) fn frame_host_lobby(&mut self) {
        let Some(_) = self.pump_lobby() else {
            self.blank_frame();
            return;
        };
        let now_ms = self.now_ms();
        let escape = self.escape_pressed;
        let copied = self.rl.get_time() < self.link_copied_until;
        let screen = screen_size(&self.rl);
        let Some(online) = self.online.as_ref() else {
            self.blank_frame();
            return;
        };
        let rows = lobby_rows(online.players(), online.local_index());
        let Some(invite) = online.invite().cloned() else {
            self.blank_frame();
            return;
        };
        let can_start = online.can_start();
        let players = online.players().len().max(2);
        let (layout, dragged) = self.prepare_setup_page(players, Some(rows.len()));
        let layout = match invite {
            Invite::Code(_) => layout,
            Invite::Nearby => layout.without_copy_link(),
        };
        let veil = self.veil();
        let view = SetupView {
            setup: &self.setup,
            lobby: Some(LobbyView {
                invite: &invite,
                rows: &rows,
                can_start,
                copied,
            }),
            previews: &[],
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
            match action {
                SetupAction::CopyLink => {
                    if let Invite::Code(code) = &invite {
                        self.copy_link(code.as_str());
                    }
                }
                SetupAction::Skin(_) => {
                    self.dispatch(ScreenEvent::OpenSkins(SkinTarget::Online));
                    return;
                }
                SetupAction::Start => {
                    if let Some(online) = self.online.as_mut() {
                        online.start_build(now_ms);
                    }
                    self.dispatch(ScreenEvent::StartOnline);
                    return;
                }
                SetupAction::Back => {
                    self.dispatch(ScreenEvent::Back);
                    return;
                }
                setting => self.apply_lobby_setting(setting),
            }
        }
    }

    fn apply_lobby_setting(&mut self, action: SetupAction) {
        self.follow_setup_tab(action);
        let settings = self.setup.settings.clone();
        let seed = self.setup.seed;
        self.setup.apply(action);
        let Some(online) = self.online.as_mut() else {
            return;
        };
        if self.setup.settings != settings {
            online.set_settings(self.setup.settings.clone());
        }
        if self.setup.seed != seed {
            online.set_seed(self.setup.seed);
        }
    }

    pub(super) fn shows_text_fields(&self) -> bool {
        match self.screen {
            Screen::JoinForm => true,
            Screen::OnlineMenu => self.online_access == Access::Bluetooth,
            _ => false,
        }
    }

    fn follow_text_fields(&mut self) -> bool {
        if platform::take_keyboard_dismissed() {
            self.join_editing = None;
        }
        let native = self.coarse && platform::text_fields_available();
        if native {
            self.join_editing = None;
            self.read_native_fields();
        }
        native
    }

    fn place_text_entry(&mut self, native: bool, rects: &[ViewRect]) {
        if native {
            self.publish_native_fields(rects);
        }
        platform::set_keyboard(
            self.join_editing
                .and_then(|index| rects.get(index).copied()),
        );
    }

    fn read_native_fields(&mut self) {
        let Some(text) = platform::read_text_fields() else {
            return;
        };
        let previous = std::mem::replace(&mut self.native_focus, text.focused);
        merge_fields(
            (&mut self.join_code, JOIN_TEXT_CAPACITY - 1),
            (&mut self.join_name, NAME_TEXT_CAPACITY - 1),
            &text,
            previous,
        );
    }

    fn publish_native_fields(&mut self, rects: &[ViewRect]) {
        let fields = form_fields(
            rects,
            (&self.join_code, JOIN_TEXT_CAPACITY - 1),
            (&self.join_name, NAME_TEXT_CAPACITY - 1),
        );
        let encoded = encode_fields(&fields);
        if self.native_fields.as_ref() != Some(&encoded) {
            platform::show_text_fields(&fields);
            self.native_fields = Some(encoded);
        }
    }

    pub(super) fn hide_native_fields(&mut self) {
        if self.native_fields.take().is_some() {
            self.native_focus = None;
            platform::hide_text_fields();
        }
    }

    pub(super) fn frame_join_form(&mut self) {
        let native = self.follow_text_fields();
        let escape = self.escape_pressed && self.join_editing.is_none();
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let can_join = join_form_state(&self.join_code, &self.join_name)
            .link
            .is_some();
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        let drawn = self.ui.draw_join_form(
            &mut d,
            screen,
            scale,
            JoinFormView {
                code: &mut self.join_code,
                name: &mut self.join_name,
                editing: &mut self.join_editing,
                can_join,
                native,
                native_focus: self.native_focus,
                paste: paste_offered(platform::IS_MOBILE, platform::text_fields_available()),
            },
        );
        draw_veil(&mut d, screen, veil);
        drop(d);
        self.place_text_entry(native, &drawn.fields);
        if escape {
            self.dispatch(ScreenEvent::Back);
            return;
        }
        match drawn.action {
            Some(JoinFormAction::Join) => {
                self.play_click();
                if self.start_join() {
                    self.dispatch(ScreenEvent::JoinOnline);
                }
            }
            Some(JoinFormAction::Paste) => {
                self.play_click();
                self.paste_join_code();
            }
            Some(JoinFormAction::Skin) => {
                self.play_click();
                self.dispatch(ScreenEvent::OpenSkins(SkinTarget::Online));
            }
            Some(JoinFormAction::Back) => {
                self.play_click();
                self.dispatch(ScreenEvent::Back);
            }
            None => {}
        }
    }

    fn paste_join_code(&mut self) {
        if let Some(clipboard) = platform::paste_text() {
            paste_invitation(&mut self.join_code, &clipboard, JOIN_TEXT_CAPACITY - 1);
            self.join_editing = None;
        }
    }

    pub(super) fn frame_client_lobby(&mut self) {
        let Some(phase) = self.pump_lobby() else {
            self.blank_frame();
            return;
        };
        if matches!(phase, OnlinePhase::Build | OnlinePhase::Playing) {
            self.dispatch(ScreenEvent::OnlineBuild);
            return;
        }
        let now_ms = self.now_ms();
        let escape = self.escape_pressed;
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let rows = self
            .online
            .as_ref()
            .map(|online| lobby_rows(online.players(), online.local_index()))
            .unwrap_or_default();
        let list = self.ui.client_name_list(screen, scale, rows.len().max(1));
        let dragged = self.scroll_frame(list.frame(scale));
        let view = ClientLobbyView {
            connecting: phase == OnlinePhase::Connecting,
            slow: connect_hint_due(self.join_started_ms, now_ms),
            nearby: self.online.as_ref().is_some_and(OnlineMatch::is_nearby),
            rows: &rows,
            first_row: self.setup_scroll.first_row,
            dragged,
        };
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        let action = self.ui.draw_client_lobby(&mut d, screen, scale, &view);
        draw_veil(&mut d, screen, veil);
        drop(d);
        if escape || action == Some(ClientLobbyAction::Back) {
            self.play_click();
            self.dispatch(ScreenEvent::Back);
        } else if action == Some(ClientLobbyAction::Skin) {
            self.play_click();
            self.dispatch(ScreenEvent::OpenSkins(SkinTarget::Online));
        }
    }

    pub(super) fn frame_failed(&mut self, reason: &str) {
        let escape = self.escape_pressed;
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let lines = [tr(reason).to_string()];
        let card = ResultCard {
            title: tr("Erreur"),
            headline: ("", theme().text),
            lines: &lines,
            button: tr("Retour"),
        };
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        let clicked = self.ui.draw_result(&mut d, screen, scale, &card);
        draw_veil(&mut d, screen, veil);
        drop(d);
        if clicked || escape {
            self.play_click();
            self.dispatch(ScreenEvent::Back);
        }
    }

    pub(super) fn frame_online_menu(&mut self) {
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let nearby = self.online_access == Access::Bluetooth;
        let native = nearby && self.follow_text_fields();
        let editing = self.join_editing.is_some();
        let escape = self.escape_pressed && !editing;
        if self.escape_pressed && editing {
            self.join_editing = None;
        }
        let items = online_items(self.online_access, platform::CAN_HOST_NEARBY);
        let mut labels: Vec<MenuButton> = items
            .iter()
            .map(|(item, label)| MenuButton::new(tr(label)).icon(item.icon()))
            .collect();
        labels.push(MenuButton::new(tr("Retour")).icon(Icon::ArrowLeft));
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        let (clicked, field) = if nearby {
            let title = ("Bluetooth", Icon::Bluetooth);
            let entry = TextEntry {
                editing: &mut self.join_editing,
                native,
                native_focus: self.native_focus,
            };
            let name = (&mut self.join_name, entry);
            let (clicked, field) = self
                .ui
                .draw_named_menu(&mut d, screen, scale, title, name, &labels);
            (clicked, Some(field))
        } else {
            let clicked = self
                .ui
                .draw_buttons(&mut d, screen, scale, tr("En ligne"), &labels);
            (clicked, None)
        };
        draw_veil(&mut d, screen, veil);
        drop(d);
        if let Some(field) = field {
            self.place_text_entry(native, &[field]);
        }
        if escape {
            self.dispatch(ScreenEvent::Back);
            return;
        }
        let Some(index) = clicked else {
            self.follow_pick();
            return;
        };
        self.play_click();
        match items.get(index) {
            Some((MenuItem::Join, _)) if nearby => self.choose_nearby(),
            Some((item, _)) => self.dispatch(ScreenEvent::Menu(*item)),
            None => self.dispatch(ScreenEvent::Back),
        }
    }
}
