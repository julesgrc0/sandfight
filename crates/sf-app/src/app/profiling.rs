use super::*;

#[cfg(any(debug_assertions, feature = "profile"))]
impl App {
    fn open_simulated_room(&mut self, plan: &RoomPlan) -> Result<(), String> {
        let (room, online) = SimulatedRoom::open(plan, self.now_ms())?;
        self.online = Some(online);
        self.start_online_match();
        self.simulated = Some(room);
        Ok(())
    }

    pub(super) fn open_recorded_room(
        &mut self,
        net: NetPlan,
        size: sf_game::MapSize,
        seed: u64,
    ) -> Result<(), String> {
        self.open_simulated_room(&RoomPlan {
            role: if net.host {
                LocalRole::Host
            } else {
                LocalRole::Guest
            },
            players: stress::PLAYERS,
            size,
            seed,
            link: net.link,
        })
    }

    pub(super) fn open_dev_room(&mut self) {
        self.end_playground();
        self.run = None;
        let plan = RoomPlan {
            role: LocalRole::Guest,
            players: stress::PLAYERS,
            size: sf_game::MapSize::Medium,
            seed: self.fresh_seed(),
            link: sf_net::LinkProfile::named(DEV_ROOM_LINK).unwrap_or_default(),
        };
        if let Err(reason) = self.open_simulated_room(&plan) {
            self.dispatch(ScreenEvent::Failed(reason));
        }
    }

    pub(super) fn shield_room_panel(
        &self,
        input: &mut FrameInput,
        screen: (i32, i32),
        scale: i32,
        top: i32,
    ) -> bool {
        let Some(room) = self.simulated.as_ref() else {
            return false;
        };
        if !DEV_TOOLS || self.record.is_some() {
            return false;
        }
        let text = self.ui.text_size(scale);
        let layout = room_layout(screen, scale, text, room.links(), top);
        let over = layout.panel.contains(input.mouse);
        if over {
            input.left_pressed = false;
            input.left_down = false;
            input.wheel = 0.0;
        }
        over
    }

    pub(super) fn close_simulated_room(&mut self) {
        self.simulated = None;
    }

    pub(super) fn step_simulated_room(&mut self, now_ms: u64) {
        if let Some(room) = self.simulated.as_mut() {
            room.update(now_ms);
        }
    }

    pub(super) fn gather_gestures(&mut self) {
        let playing = self.screen == Screen::Battle && self.link_question.is_none();
        let ages = profile::input_ages();
        if let Some(now) = sf_profile::now() {
            self.gestures.gather(playing, &ages, now);
        }
    }

    pub(super) fn close_gestures(&mut self, ticks: u32) {
        let starts = self.gestures.answered(ticks);
        if let Some(now) = sf_profile::now() {
            for start in starts {
                sf_profile::interval(sf_profile::Track::IMAGE, Name::Reaction, start, now);
            }
        }
    }

    pub(super) fn simulated_input(&mut self, game: &Game, given: TickInput) -> TickInput {
        match self.simulated.as_mut() {
            Some(room) if self.record.is_some() => room.local_input(game),
            _ => given,
        }
    }

    pub(super) fn observe_simulated(&mut self, events: &[GameEvent], game: &Game) {
        if let Some(room) = self.simulated.as_mut()
            && self.record.is_some()
        {
            room.local_events(events, game);
        }
    }
}

#[cfg(not(any(debug_assertions, feature = "profile")))]
impl App {
    pub(super) fn gather_gestures(&mut self) {}

    pub(super) fn close_gestures(&mut self, _ticks: u32) {}

    pub(super) fn open_recorded_room(
        &mut self,
        _net: NetPlan,
        _size: sf_game::MapSize,
        _seed: u64,
    ) -> Result<(), String> {
        Ok(())
    }

    pub(super) fn open_dev_room(&mut self) {}

    pub(super) fn shield_room_panel(
        &self,
        _input: &mut FrameInput,
        _screen: (i32, i32),
        _scale: i32,
        _top: i32,
    ) -> bool {
        false
    }

    pub(super) fn close_simulated_room(&mut self) {}

    pub(super) fn step_simulated_room(&mut self, _now_ms: u64) {}

    pub(super) fn simulated_input(&mut self, _game: &Game, given: TickInput) -> TickInput {
        given
    }

    pub(super) fn observe_simulated(&mut self, _events: &[GameEvent], _game: &Game) {}
}
