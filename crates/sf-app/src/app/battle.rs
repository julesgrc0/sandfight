use super::*;
use sf_lang::{fill, tr};

pub(super) fn terrain_palette(world: &World, center: (i32, i32), radius: i32) -> Vec<Rgba> {
    let reach = radius + PALETTE_MARGIN;
    let area = IRect::new(
        center.0 - reach,
        center.1 - reach,
        center.0 + reach,
        center.1 + reach,
    );
    let mut pixels = Vec::new();
    world.write_rgba(area, &mut pixels);
    palette_from_rgba(&pixels)
}

fn viewport_screen(layout: &Layout) -> (i32, i32) {
    (layout.viewport.w, layout.viewport.h)
}

pub(super) fn backdrop_color(look: Look, underground: bool) -> Rgba {
    if underground {
        theme().background
    } else {
        look.sky()
    }
}

pub(super) fn announce_anchor(rect: IRect) -> (i32, i32) {
    ((rect.min_x + rect.max_x) / 2, rect.min_y - ANNOUNCE_LIFT)
}

pub(super) fn starts_second_action(events: &[GameEvent]) -> bool {
    events.iter().any(|event| {
        matches!(
            event,
            GameEvent::TimeRewound {
                stage: TimeStage::Second
            }
        )
    })
}

pub(super) fn local_human_turn(seats: &[Seat], source: &MatchSource, game: &Game) -> bool {
    let Some(active) = game.active_player() else {
        return false;
    };
    let human = seats.get(usize::from(active)) == Some(&Seat::Human);
    match source {
        MatchSource::Local(_) => human,
        MatchSource::Online(online) => human && online.local_index() == Some(active),
        MatchSource::Course(_) => human && active == PUPIL,
    }
}

pub(super) fn local_players(seats: &[Seat], source: &MatchSource) -> Vec<u8> {
    match source {
        MatchSource::Local(_) => seats
            .iter()
            .enumerate()
            .filter(|(_, seat)| **seat == Seat::Human)
            .map(|(index, _)| index as u8)
            .collect(),
        MatchSource::Online(online) => online.local_index().into_iter().collect(),
        MatchSource::Course(_) => vec![PUPIL],
    }
}

pub(super) fn chat_sender(run: &MatchRun) -> Option<u8> {
    match run.source.as_ref()? {
        MatchSource::Online(online) => online.local_index(),
        MatchSource::Course(_) => None,
        MatchSource::Local(local) => {
            let game = local.game();
            hotseat_sender(&run.seats, game.active_player(), game.units())
        }
    }
}

pub(super) fn player_label(source: &MatchSource, teams: &[Team], player: u8) -> String {
    if let MatchSource::Online(online) = source
        && let Some(found) = online.players().iter().find(|found| found.index == player)
    {
        return found.name.clone();
    }
    teams.get(usize::from(player)).map_or_else(
        || fill(tr("Joueur {0}"), &[&(u32::from(player) + 1)]),
        |team| tr(team.name()).to_string(),
    )
}

pub(super) fn watching_now(run: &MatchRun) -> bool {
    let Some(source) = run.source.as_ref() else {
        return false;
    };
    let Some(game) = source.game() else {
        return false;
    };
    if source.course().is_some() {
        return false;
    }
    watching(
        local_human_turn(&run.seats, source, game),
        game.active_player().is_some(),
        local_can_act(game, &local_players(&run.seats, source)),
        run.spectator.is_watching(),
    )
}

impl App {
    fn scroll_panel(
        &mut self,
        screen: (i32, i32),
        content: PanelContent,
        input: &FrameInput,
    ) -> (Layout, GestureStep) {
        let coarse = self.coarse;
        let insets = self.insets;
        let make = |view: PanelView| content_layout(screen, insets, content, coarse, view);
        let ui = make(self.panel_view);
        let track = self
            .panel_grab
            .step(&ui, input.mouse, input.left_pressed, input.left_down);
        if let Some(scroll) = track.scroll {
            self.panel_view.scroll = scroll;
        }
        let in_panel = ui.panel.contains(input.mouse) && !track.captured;
        let scrolls = ui.max_scroll > 0 && !ui.collapsed;
        let mut step = self.panel_gesture.step(
            input.mouse,
            input.left_pressed,
            input.left_down,
            in_panel,
            scrolls,
        );
        let wheel = if scrolls && in_panel {
            wheel_scroll(input.wheel, ui.scale)
        } else {
            0
        };
        self.panel_view.scroll =
            (self.panel_view.scroll + step.scroll_delta + wheel).clamp(0, ui.max_scroll);
        step.captured |= track.captured;
        (make(self.panel_view), step)
    }

    fn toggle_panel(&mut self) {
        self.panel_view.collapsed = !self.panel_view.collapsed;
        self.panel_gesture = PanelGesture::default();
    }

    pub(super) fn play_stroke_sound(&self, stroke: Stroke, started: bool) {
        let Some(audio) = &self.audio else {
            return;
        };
        match stroke {
            Stroke::Line { .. } if started => audio.paint(),
            Stroke::Explode { radius, .. } => audio.explosion(radius),
            Stroke::Line { .. } => {}
        }
    }
}

impl App {
    pub(super) fn frame_run(&mut self, step: fn(&mut Self, &mut MatchRun) -> Option<ScreenEvent>) {
        let Some(mut run) = self.run.take() else {
            self.blank_frame();
            return;
        };
        let ticking = self.screen == Screen::RoundEnd;
        let event = match self.pump_online(&mut run, ticking) {
            Some(event) => {
                self.blank_frame();
                Some(event)
            }
            None => step(self, &mut run),
        };
        self.run = Some(run);
        if let Some(event) = event {
            self.dispatch(event);
        }
    }

    pub(super) fn pump_online(&mut self, run: &mut MatchRun, ticking: bool) -> Option<ScreenEvent> {
        let now_ms = self.now_ms();
        let frame_seconds = self.rl.get_frame_time();
        let Some(MatchSource::Online(online)) = run.source.as_mut() else {
            return None;
        };
        self.step_simulated_room(now_ms);
        online.update(now_ms);
        if online.take_resynced() {
            run.stale_view = true;
            if let Some(game) = online.game()
                && game.phase() == Phase::MatchOver
            {
                run.match_winner = game.winner();
                if let Some(audio) = &self.audio {
                    audio.play(match_end_cue(run.match_winner, &run.seats));
                }
                return Some(ScreenEvent::MatchOver);
            }
        }
        let local = online.local_index();
        for (from, text) in online.drain_chat() {
            if Some(from) != local
                && usize::from(from) < run.seats.len()
                && let Some(message) = QuickMessage::from_text(&text)
            {
                run.chat.post(from, message);
            }
        }
        if let OnlinePhase::Failed(reason) = online.phase() {
            return Some(ScreenEvent::Failed(reason));
        }
        if !ticking {
            return None;
        }
        for _ in 0..run.timestep.advance(frame_seconds, false) {
            online.tick_idle();
        }
        let round = online.game()?.round();
        let mut outcome = None;
        let events = online.drain_game_events();
        run.stale_view |= visible_from(&events) > 0;
        run.rewound |= starts_second_action(&events);
        for event in events {
            match event {
                GameEvent::RoundOver { winner } => run.round_summary = Some((round, winner)),
                GameEvent::MatchOver { winner } => {
                    run.match_winner = winner;
                    outcome = Some(ScreenEvent::MatchOver);
                }
                _ => {}
            }
        }
        outcome
    }

    pub(super) fn wheel_steps(&mut self, wheel: f32, dt: f32) -> i32 {
        let amount = zoom_amount(wheel, self.device_wheel);
        self.zoom_wheel
            .push(amount, self.settings.zoom_sensitivity, dt)
    }

    pub(super) fn play_click(&self) {
        if let Some(audio) = &self.audio {
            audio.click();
        }
    }

    fn turn_card(&mut self, teams: &[Team], player: usize) -> bool {
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let tint = player_color(teams, player as u8);
        let title = fill(tr("Tour de {0}"), &[&player_name(player as u8)]);
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        let clicked = self.ui.draw_titled(
            &mut d,
            screen,
            scale,
            (&title, tint),
            &[MenuButton::new(tr("Prêt")).primary()],
        );
        draw_veil(&mut d, screen, veil);
        drop(d);
        if clicked.is_some() {
            self.play_click();
        }
        clicked.is_some()
    }

    pub(super) fn build_frame(&mut self, run: &mut MatchRun) -> Option<ScreenEvent> {
        if self.escape_pressed {
            self.blank_frame();
            return Some(ScreenEvent::Pause);
        }
        let screen = screen_size(&self.rl);
        let skyline = run.settings.terrain == TerrainMode::Shaped;
        let content = if skyline {
            PanelContent::Skyline
        } else {
            PanelContent::Brushes(run.settings.materials.len())
        };
        let ui = content_layout(
            screen,
            Insets::default(),
            content,
            self.coarse,
            self.panel_view,
        );
        let viewport_size = viewport_screen(&ui);
        let now_ms = self.now_ms();
        let online_phase = match run.source.as_ref() {
            Some(MatchSource::Online(online)) => Some((online.phase(), online.local_index())),
            _ => None,
        };
        let is_online = online_phase.is_some();
        let current = if let Some((phase, index)) = online_phase {
            match phase {
                OnlinePhase::Build => usize::from(index?),
                OnlinePhase::Playing => {
                    if sf_profile::ENABLED {
                        self.begin_recorded_match(None);
                    }
                    run.enter_battle(screen);
                    self.blank_frame();
                    return Some(ScreenEvent::BuildDone);
                }
                _ => {
                    self.blank_frame();
                    return None;
                }
            }
        } else {
            let Some(current) = run.build.as_ref().and_then(HotSeatBuild::current) else {
                let started = self.rl.get_time();
                let mut clock = || self.rl.get_time();
                let (mut local, steps) = run.build.take()?.into_match_timed(&mut clock);
                if self.logs_launch() {
                    for step in &steps {
                        crate::launch_log::report(
                            &format!("into_match {}", step.name),
                            step.millis,
                        );
                    }
                }
                self.log_launch_since("into_match", started);
                if sf_profile::ENABLED {
                    self.begin_recorded_match(Some(&mut local));
                }
                run.source = Some(MatchSource::Local(Box::new(local)));
                run.enter_battle(screen);
                self.blank_frame();
                return Some(ScreenEvent::BuildDone);
            };
            current
        };
        if run.acknowledged != Some(current) {
            self.zoom_wheel.reset();
            if run.card_for != Some(current) {
                run.card_for = Some(current);
                self.panel_view = PanelView::default();
                self.panel_gesture = PanelGesture::default();
                self.restart_screen_clock();
            }
            if is_online || self.turn_card(&run.teams, current) {
                let first_zone = run.acknowledged.is_none();
                run.acknowledged = Some(current);
                run.timestep = Timestep::new();
                run.grid.invalidate();
                let zone = canvas_of(&mut run.build, &mut run.source)?.zone();
                let framing = zone_camera(zone, viewport_size);
                if first_zone {
                    run.camera = framing;
                } else {
                    run.camera.glide_to(framing.center, framing.level);
                }
            }
            return None;
        }
        let dt = self.rl.get_frame_time().min(MAX_ANIMATION_STEP);
        run.clock += dt;
        self.move_pad_cursor(screen, dt);
        let mut input = self.read_frame_input();
        self.touch
            .read(&self.rl, &mut input, self.settings.touch.controls, None);
        if !self.ui.nav_visible() {
            input.left_down |= input.actions_down.contains(&Action::Fire);
            input.left_pressed |= input.actions_pressed.contains(&Action::Fire);
        }
        let (ui, gesture) = self.scroll_panel(screen, content, &input);
        let viewport_size = viewport_screen(&ui);
        let over_ui = ui.over_ui(input.mouse) || ui.over_floating(input.mouse) || gesture.captured;
        let viewport_mouse = (
            input.mouse.0 - ui.viewport.x as f32,
            input.mouse.1 - ui.viewport.y as f32,
        );
        let mut wheel = 0.0;
        let mut pinch = None;
        for command in commands(&input, over_ui) {
            match command {
                Command::Zoom(amount) => wheel = amount,
                Command::Pinch(ratio) => pinch = Some(ratio),
                Command::PanScreen(dx, dy) => run.camera.pan_screen((dx, dy)),
                Command::ToggleStats => self.toggle_stats(),
                _ => {}
            }
        }
        let wheel_steps = self.wheel_steps(wheel, dt);
        if wheel_steps != 0 {
            run.camera
                .zoom_by(wheel_steps, viewport_mouse, viewport_size);
        }
        if let Some(ratio) = pinch {
            run.camera.pinch(ratio, viewport_mouse, viewport_size);
        }
        let key_zoom = run.controls.zoom_steps(&input);
        if key_zoom != 0 {
            run.camera.zoom_by(key_zoom, viewport_mouse, viewport_size);
        }
        let graphics = self.settings.graphics;
        run.camera
            .step(motion_dt(dt, graphics.animations), viewport_size);
        run.camera.clamp_to(run.settings.grid_size());
        let cell = run.camera.cell_at(viewport_mouse, viewport_size);
        let stroke = run.brush.stroke(
            cell,
            input.left_down && !over_ui,
            input.left_pressed && !over_ui,
        );
        let ticks = run.timestep.advance(self.rl.get_frame_time(), false);
        if let (
            Some(Stroke::Line {
                from,
                to,
                radius,
                mat,
            }),
            Some(canvas),
        ) = (stroke, canvas_of(&mut run.build, &mut run.source))
        {
            let from = IVec2 {
                x: from.0,
                y: from.1,
            };
            let to = IVec2 { x: to.0, y: to.1 };
            if canvas.is_skyline() {
                canvas.trace(from, to);
            } else {
                canvas.stroke(from, to, radius, mat);
            }
            if input.left_pressed
                && let Some(audio) = &self.audio
            {
                audio.paint();
            }
        }
        if let Some(build) = run.build.as_mut() {
            for _ in 0..ticks {
                build.tick();
            }
            if build.current() != Some(current) {
                self.blank_frame();
                return None;
            }
        }
        let seconds_left = match run.build.as_ref() {
            Some(build) => build.ticks_left().div_ceil(60),
            None => run.build_ends_ms.saturating_sub(now_ms).div_ceil(1000) as u32,
        };
        let canvas = canvas_of(&mut run.build, &mut run.source)?;
        let zone = canvas.zone();
        let dirty = canvas.take_render_dirty();
        run.grid.set_cave_wall(false);
        run.grid.set_look(Look::resolve(None, self.launch_theme));
        run.grid
            .sync_dirty(&mut self.rl, &self.thread, canvas.world(), dirty, dt);
        let budget = canvas.remaining_budget();
        run.grid.render(
            &mut self.rl,
            &self.thread,
            &run.camera,
            &ui.viewport,
            theme().background,
        );
        let state = BuildPanelState {
            material: run.material,
            erasing: run.brush.tool == Tool::Erase,
            radius: run.brush.radius(),
            player: current as u8,
            seconds_left,
            budget,
            skyline,
        };
        let guides = skyline.then(|| {
            let height = run.settings.grid_size().1;
            let row = |row: i32| {
                run.camera
                    .cell_to_screen((zone.min_x, row), viewport_size)
                    .1
                    + ui.viewport.y
            };
            let left = run
                .camera
                .cell_to_screen((zone.min_x, zone.min_y), viewport_size)
                .0
                + ui.viewport.x;
            let right = run
                .camera
                .cell_to_screen((zone.max_x + 1, zone.min_y), viewport_size)
                .0
                + ui.viewport.x;
            SkylineGuides {
                left,
                width: right - left,
                sea: row(sea_level(height)),
                limits: [SHAPE_TOP_PERCENT, SHAPE_BOTTOM_PERCENT]
                    .map(|percent| row(height * percent / 100)),
            }
        });
        let zoom = run.camera.zoom;
        let origin = run
            .camera
            .cell_to_screen((zone.min_x, zone.min_y), viewport_size);
        let far_corner = run
            .camera
            .cell_to_screen((zone.max_x + 1, zone.max_y + 1), viewport_size);
        let zone_pixels = (
            origin.0 + ui.viewport.x,
            origin.1 + ui.viewport.y,
            far_corner.0 - origin.0,
            far_corner.1 - origin.1,
        );
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        d.clear_background(color(theme().background));
        let fog_seconds = if graphics.animated_fog {
            run.clock
        } else {
            0.0
        };
        self.battle
            .draw_fog(&mut d, &ui.viewport, zoom, fog_seconds);
        if let Some((x, y, w, h)) = visible_part(zone_pixels, &ui.viewport) {
            let mut clipped = d.begin_scissor_mode(x, y, w, h);
            run.grid.draw(&mut clipped, &run.camera, &ui.viewport);
            if let Some(guides) = &guides {
                self.ui.draw_skyline_guides(&mut clipped, guides, ui.scale);
            }
        }
        let actions = self.ui.draw_build_panel(
            &mut d,
            &ui,
            &state,
            &run.settings.materials,
            gesture.dragged,
        );
        let floating = self
            .ui
            .draw_build_floating(&mut d, &ui, &state, gesture.dragged);
        let fold_clicked = self.ui.draw_panel_chrome(&mut d, &ui, gesture.dragged);
        draw_veil(&mut d, screen, veil);
        drop(d);
        if fold_clicked {
            self.toggle_panel();
        }
        for action in actions.into_iter().chain(floating) {
            self.play_click();
            match action {
                BuildAction::Select(material) => {
                    run.material = material;
                    run.brush.tool = Tool::Paint(material);
                }
                BuildAction::Paint => run.brush.tool = Tool::Paint(run.material),
                BuildAction::Erase => run.brush.tool = Tool::Erase,
                BuildAction::Reshape => {
                    canvas_of(&mut run.build, &mut run.source)?.reshape(now_ms ^ current as u64);
                }
                BuildAction::Level => canvas_of(&mut run.build, &mut run.source)?.level(),
                BuildAction::SetBrush(radius) => run.brush.set_radius(radius),
                BuildAction::Pause => return Some(ScreenEvent::Pause),
                BuildAction::Done => match run.source.as_mut() {
                    Some(MatchSource::Online(online)) => online.submit_zone(),
                    _ => run.build.as_mut()?.finish_current(),
                },
            }
        }
        None
    }

    pub(super) fn round_end_frame(&mut self, run: &mut MatchRun) -> Option<ScreenEvent> {
        if self.escape_pressed {
            self.blank_frame();
            return Some(ScreenEvent::Pause);
        }
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let (round, winner) = run.round_summary.unwrap_or((1, None));
        let lines = score_lines(&run.scores());
        let headline = winner_label(winner);
        let card = ResultCard {
            title: &round_title(round),
            headline: (&headline, winner_color(&run.teams, winner)),
            lines: &lines,
            button: tr("Continuer"),
        };
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        let clicked = self.ui.draw_result(&mut d, screen, scale, &card);
        draw_veil(&mut d, screen, veil);
        drop(d);
        if !clicked {
            return None;
        }
        self.play_click();
        run.controls.reset();
        run.timestep = Timestep::new();
        Some(ScreenEvent::Continue)
    }

    pub(super) fn match_end_frame(&mut self, run: &mut MatchRun) -> Option<ScreenEvent> {
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let lines = score_lines(&run.scores());
        let headline = winner_label(run.match_winner);
        let card = ResultCard {
            title: tr("Fin de la partie"),
            headline: (&headline, winner_color(&run.teams, run.match_winner)),
            lines: &lines,
            button: tr("Menu principal"),
        };
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        let clicked = self.ui.draw_result(&mut d, screen, scale, &card);
        draw_veil(&mut d, screen, veil);
        drop(d);
        if !clicked {
            return None;
        }
        self.play_click();
        Some(ScreenEvent::Continue)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_second_departure_recenters_the_camera() {
        let rewound = |stage| GameEvent::TimeRewound { stage };
        assert!(starts_second_action(&[
            GameEvent::UnitJumped { unit: 0 },
            rewound(TimeStage::Second),
        ]));
        assert!(!starts_second_action(&[rewound(TimeStage::Choice)]));
        assert!(!starts_second_action(&[]));
    }
}
