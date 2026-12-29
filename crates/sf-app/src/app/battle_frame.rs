use super::*;

impl App {
    pub(super) fn battle_frame(&mut self, run: &mut MatchRun) -> Option<ScreenEvent> {
        let mut part = sf_profile::phase(Name::Inputs);
        let ending = matches!(self.screen, Screen::MissionEnd(_));
        if self.escape_pressed && !run.chat.is_open() {
            run.controls.forget_taps();
            self.blank_frame();
            return Some(if ending {
                ScreenEvent::Back
            } else {
                ScreenEvent::Pause
            });
        }
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let viewport = ViewRect {
            x: 0,
            y: 0,
            w: screen.0,
            h: screen.1,
        };
        let watching = watching_now(run);
        run.spectator.update_watching(watching);
        run.controls.set_watching(watching);
        let bots: Vec<_> = match run.source.as_ref() {
            Some(MatchSource::Local(local)) => (0..run.seats.len() as u8)
                .filter_map(|player| Some((player, local.personality(player)?)))
                .collect(),
            _ => Vec::new(),
        };
        run.reactions.set_bots(&bots);
        run.reactions.set_teams(&run.teams);
        run.reactions.set_player_bubbles(
            self.settings.player_bubbles || (DEV_TOOLS && self.playground.is_some()),
        );
        let mut input = self.read_frame_input();
        self.note_device(run);
        let scene = self.mission_scene(run, screen);
        let (safe, hud) = match &scene {
            Some(scene) => (scene.safe, scene.hud.clone()),
            None => {
                let safe =
                    SafeScreen::new(screen, self.insets, scale).with_players(run.seats.len());
                (safe, safe.hud())
            }
        };
        let speed_offered = run.source.as_ref().is_some_and(|source| {
            let online = matches!(source, MatchSource::Online(_));
            source.course().is_none()
                && source
                    .game()
                    .is_some_and(|game| FastForward::offered(game, &run.seats, online))
        });
        run.fast_forward.update(speed_offered);
        let bar = safe.bar(speed_offered);
        let mut playground_click = None;
        let playground_layout = self.playground.as_ref().filter(|_| DEV_TOOLS).map(|play| {
            playground_layout(
                screen,
                scale,
                self.ui.text_size(scale),
                play.tab,
                hud.top_bar.y + hud.top_bar.h,
            )
        });
        if let (Some(play), Some(layout)) = (self.playground.as_ref(), playground_layout.as_ref()) {
            if layout.panel.contains(input.mouse) {
                input.left_pressed = false;
                input.left_down = false;
                input.wheel = 0.0;
            } else if play.tool.is_some()
                && input.left_pressed
                && !hud.top_bar.contains(input.mouse)
            {
                playground_click = Some(run.camera.cell_at(input.mouse, screen));
                input.left_pressed = false;
                input.left_down = false;
            }
        }
        let below_top_bar = hud.top_bar.y + hud.top_bar.h;
        let over_room = self.shield_room_panel(&mut input, screen, scale, below_top_bar);
        run.controls.set_layout(hud.clone());
        let choosing = run
            .source
            .as_ref()
            .and_then(|source| Some((source, source.game()?)))
            .filter(|(source, game)| {
                game.phase() == Phase::TimeChoice && local_human_turn(&run.seats, source, game)
            })
            .map(|_| safe.choices());
        run.controls.set_choice_buttons(choosing);
        run.controls.pad_menu_step(self.pad_frame.step);
        let mut pad = safe.pad();
        if let Some(source) = run.source.as_ref()
            && let Some(game) = source.game()
        {
            let show = pad_show(&PadNeeds::of(
                game,
                PadMoment {
                    local_turn: local_human_turn(&run.seats, source, game),
                    menu_open: run.controls.menu_open(),
                    chat_available: chat_sender(run).is_some(),
                    zoom: run.camera.level,
                    zoom_range: run.camera.levels(),
                    choosing: choosing.is_some(),
                },
            ));
            pad.shown = show.shown;
            pad.idle = show.idle;
        }
        let allowed = pad_parts(self.settings.touch.controls);
        pad.shown = pad.shown.intersection(allowed);
        pad.idle = pad.idle.intersection(allowed);
        if scene.is_some() {
            mission_pad(&mut pad);
        }
        pad.absorbing = self.touch.absorbing(self.rl.get_time(), pad.shown);
        let label_width = (0..message_count())
            .map(|index| self.ui.text_width(&row_text(index), scale))
            .max()
            .unwrap_or(0);
        let chat_layout = safe.chat(self.coarse, label_width);
        let blocked = if run.chat.is_open() {
            Some(chat_layout.panel)
        } else {
            run.controls.menu_open().then_some(hud.weapon_menu)
        };
        let fuse_seconds = run
            .source
            .as_ref()
            .and_then(|source| source.game())
            .map_or(3, |game| game.fuse_seconds());
        let digging = run.source.as_ref().is_some_and(|source| {
            source.game().is_some_and(|game| {
                game.drill().is_some() && local_human_turn(&run.seats, source, game)
            })
        });
        let pause_touched = self
            .touch
            .read(
                &self.rl,
                &mut input,
                self.settings.touch.controls,
                (!ending).then_some(PadSpec {
                    layout: &pad,
                    blocked,
                    fuse_seconds,
                    digging,
                }),
            )
            .pause_requested();
        if ending {
            input = FrameInput::default();
        }
        if pause_touched {
            run.controls.forget_taps();
            self.blank_frame();
            return Some(ScreenEvent::Pause);
        }
        let sender = chat_sender(run);
        let chat_was_open = run.chat.is_open();
        let picked = run.chat.update(
            &MenuInput {
                frame: &input,
                bindings: &self.settings.bindings,
                step: self.pad_frame.step,
                escape: self.escape_pressed,
                rows: &chat_layout.rows,
            },
            sender.is_some(),
        );
        if let (Some(message), Some(player)) = (picked, sender)
            && run.chat.post(player, message)
            && let Some(MatchSource::Online(online)) = run.source.as_mut()
        {
            online.send_chat(message.text);
        }
        run.controls.set_chat_open(run.chat.is_open());
        let graphics = self.settings.graphics;
        let frame_seconds = self.rl.get_frame_time();
        let dt = frame_seconds.min(MAX_ANIMATION_STEP);
        run.chat.advance(dt);
        let anim_dt = motion_dt(dt, graphics.animations);
        self.touch.animate(anim_dt);
        self.stats.push_frame(frame_seconds);
        run.clock += dt;
        run.pan_idle += dt;
        let mut panned = false;
        let mut wheel = 0.0;
        let mut pinch = None;
        self.zoom_wheel
            .follow_menu(run.controls.menu_open() || run.chat.is_open());
        for command in commands(&input, false) {
            match command {
                Command::Zoom(amount) => wheel = amount,
                Command::Pinch(ratio) => pinch = Some(ratio),
                Command::PanScreen(dx, dy) => {
                    run.camera.pan_screen((dx, dy));
                    run.pan_idle = 0.0;
                    panned = true;
                    if watching {
                        run.spectator.free();
                    }
                }
                Command::ToggleStats => self.toggle_stats(),
                Command::SaveProfile => self.save_black_box(run),
                _ => {}
            }
        }
        let wheel_steps = self.wheel_steps(wheel, dt);
        let mut zoomed = wheel_steps != 0;
        let source = ZoomSource::Wheel;
        if zoom_camera(&mut run.camera, wheel_steps, source, input.mouse, screen) {
            run.pan_idle = 0.0;
        }
        let over_playground = playground_layout
            .as_ref()
            .is_some_and(|layout| layout.panel.contains(input.mouse));
        if let Some(ratio) = pinch.filter(|_| !over_playground && !over_room) {
            run.camera.pinch(ratio, input.mouse, screen);
            zoomed = true;
            run.pan_idle = 0.0;
        }
        let over_bar = bar.contains(input.mouse) || chat_was_open;
        let drag = run
            .drag
            .update(input.left_pressed, input.left_down, input.mouse, over_bar);
        let living_count = run
            .source
            .as_ref()
            .and_then(MatchSource::game)
            .map_or(0, |game| living_players(game).len());
        let offered_bar = bar.offering(living_count, run.spectator.mode());
        if watching && !chat_was_open {
            let clicked = offered_bar.hit(input.mouse).filter(|_| input.left_pressed);
            let keys = run
                .controls
                .held_bar_buttons(&input, run.fast_forward.chosen());
            run.bar_presses
                .update(clicked, input.left_down, &keys, anim_dt);
        } else {
            run.bar_presses = BarPresses::default();
        }
        if watching
            && !chat_was_open
            && let Some(game) = run.source.as_ref().and_then(MatchSource::game)
        {
            let living = living_players(game);
            run.spectator.drop_dead(&living);
            let mut step = run.controls.spectator_step(&input);
            let mut auto = run.controls.spectator_auto(&input);
            if let Some(rate) = run.controls.speed_choice(&input) {
                run.fast_forward.choose(rate);
            }
            run.fast_forward.step(run.controls.speed_step(&input));
            if input.left_pressed {
                match offered_bar.hit(input.mouse) {
                    Some(BarHit::Previous) => step = -1,
                    Some(BarHit::Next) => step = 1,
                    Some(BarHit::Auto) => auto = true,
                    Some(BarHit::Speed(rate)) => run.fast_forward.choose(rate),
                    None => {}
                }
            }
            if step != 0 {
                run.spectator
                    .cycle(&living, game.active_player(), step.signum());
            }
            if auto {
                run.spectator.auto();
            }
            if let Some(delta) = drag {
                run.camera.pan_screen(delta);
                run.spectator.free();
                run.pan_idle = 0.0;
            }
        }
        let mut control_input = input.clone();
        if watching {
            run.pointer = PointerGesture::default();
        } else {
            let over_hud = chat_was_open
                || choosing.is_some_and(|buttons| {
                    buttons.iter().any(|button| button.contains(input.mouse))
                })
                || run.controls.menu_open()
                || hud.top_bar.contains(input.mouse)
                || hud.weapon_card.contains(input.mouse);
            let gesture =
                run.pointer
                    .update(input.left_down, input.mouse, over_hud, input.right_down);
            if let Some(delta) = gesture.pan {
                run.camera.pan_screen(delta);
                panned = true;
            }
            control_input.left_pressed = gesture.click.is_some();
            if let Some(point) = gesture.click {
                control_input.mouse = point;
            }
        }
        let recenter = run.controls.center_requested(&input);
        let key_zoom = run.controls.zoom_steps(&input);
        zoomed |= key_zoom != 0;
        zoom_camera(
            &mut run.camera,
            key_zoom,
            ZoomSource::Keys,
            input.mouse,
            screen,
        );
        run.camera.step(anim_dt, screen);
        if std::mem::take(&mut run.stale_view) {
            run.reset_view();
        }
        let mut source = run.source.as_mut()?;
        let cell = run.camera.cell_at(control_input.mouse, screen);
        let mouse_cell = Some(IVec2 {
            x: cell.0,
            y: cell.1,
        });
        let mut human = run
            .controls
            .input(&control_input, mouse_cell, source.game()?);

        if DEV_TOOLS
            && let (Some(play), MatchSource::Local(local)) =
                (self.playground.as_mut(), &mut *source)
        {
            if let Some(cell) = playground_click {
                play.click(cell);
            }
            for command in play.take_commands() {
                local.game_mut().apply_dev(command);
            }
            if let Some(mood) = play.take_mood() {
                let game = local.game();
                let target = game
                    .active_unit()
                    .and_then(|id| game.units().get(usize::from(id)))
                    .filter(|unit| unit.alive)
                    .or_else(|| game.units().iter().find(|unit| unit.alive));
                if let Some(unit) = target {
                    run.reactions.trigger(unit, mood);
                }
            }
            if let Some(theme) = play.take_theme() {
                self.launch_theme = theme;
            }
        }
        let speed = self
            .playground
            .as_ref()
            .filter(|_| DEV_TOOLS)
            .map_or(1.0, Playground::speed);
        let rate = source
            .game()
            .map_or(1, |game| run.fast_forward.rate(game.phase()));
        let ticks = run.timestep.advance_scaled(frame_seconds * speed, rate);
        let interpolate = graphics.interpolation;
        let mut outcome = None;
        let mut sim_seconds = 0.0;
        let walking = human.buttons.intersects(Buttons::LEFT | Buttons::RIGHT);
        let mut blasts: Vec<(f32, f32)> = Vec::new();
        let mut rewound = std::mem::take(&mut run.rewound);
        run.controls
            .queue_commands(std::mem::take(&mut human.commands));
        part.next(Name::Ticks);
        let ticks_started = self.rl.get_time();
        let mut ran = 0;
        for _ in 0..ticks {
            let elapsed = self.rl.get_time() - ticks_started;
            if ran > 0 && out_of_budget(rate, elapsed, source.game()?.phase()) {
                break;
            }
            ran += 1;
            let commands = run.controls.tick_commands();
            run.motion.capture(source.game()?);
            let started = self.rl.get_time();
            let mut given = TickInput {
                buttons: run.controls.tick_buttons(human.buttons),
                commands,
            };
            if sf_profile::ENABLED {
                given = self.simulated_input(source.game()?, given);
            }
            if ending {
                given = TickInput::default();
            }
            let tick_before = source.game()?.tick();
            let shelled = source
                .game()?
                .projectiles()
                .iter()
                .any(|projectile| projectile.load == Load::Shell);
            source.advance(given);
            sim_seconds += self.rl.get_time() - started;
            let game = source.game()?;
            run.motion.settle(game);
            if let Some(probe) = self.probe.as_mut() {
                probe.observe_tick(game.tick(), || game.world().checksum());
            }
            if game.tick() != tick_before
                && let Some(cue) = timer_cue(game.phase(), game.phase_ticks_left())
                && let Some(audio) = &self.audio
            {
                audio.play(cue);
            }
            run.power_marks.observe(game);
            let tick = game.tick();
            let round = game.round();
            let events = source.drain_events();
            if sf_profile::ENABLED {
                self.observe_simulated(&events, source.game()?);
            }
            let hum = run.vehicle_hum.observe(source.game()?);
            if let Some(audio) = &self.audio {
                for cue in cues_for_tick(&events, source.game()?.vehicles())
                    .into_iter()
                    .chain(hum)
                {
                    audio.play(cue);
                }
            }
            let visible = visible_from(&events);
            if visible > 0 {
                run.reset_view();
                blasts.clear();
                source = run.source.as_mut()?;
                rewound |= starts_second_action(&events);
            }
            run.reactions.observe(&events[visible..], source.game()?);
            run.director.observe(&events[visible..], source.game()?);
            let events = &events[visible..];
            for event in events.iter().cloned() {
                if let Some(at) = shell_blast(&event, shelled) {
                    run.particles
                        .burst(at, SHELL_FIRE_RADIUS, &FLAME_COLORS, graphics.particles);
                }
                match event {
                    GameEvent::Toppled { x, y, cells } => {
                        let radius = cells.isqrt().clamp(4, 14) as i32;
                        run.particles
                            .burst((x, y), radius, &DUST_COLORS, graphics.particles);
                    }
                    GameEvent::VehicleDestroyed { .. } => run.effects.jolt(WRECK_SHAKE),
                    GameEvent::VehicleDamaged { vehicle, amount } => {
                        if let Some((x, y)) = damage_anchor(source.game()?, events, vehicle) {
                            run.effects.hurt_vehicle(vehicle, x, y, amount);
                        }
                    }
                    GameEvent::VehicleFired { vehicle, .. } => {
                        let fired = source.game()?.vehicles().iter().find(|v| v.id == vehicle);
                        if fired.is_some_and(|v| v.kind == VehicleKind::Tank) {
                            run.effects.recoil(vehicle);
                        }
                    }
                    GameEvent::Beam { from, to, .. } => {
                        run.effects.beam((from.x, from.y), (to.x, to.y));
                    }
                    GameEvent::AtomicImpact { .. } => run.effects.flash(),
                    GameEvent::ShieldRaised { unit } => run.effects.raise_bubble(unit),
                    GameEvent::ShieldHit { unit } => run.effects.strike_bubble(unit),
                    GameEvent::ShieldFaded { unit } => {
                        if let Some(faded) = source.game()?.units().get(usize::from(unit)) {
                            let center = faded.center();
                            run.effects.pop_bubble(unit, center.x, center.y);
                        }
                    }
                    GameEvent::Teleported { unit } | GameEvent::Arrived { unit } => {
                        if let Some(arrived) = source.game()?.units().get(usize::from(unit)) {
                            let rect = arrived.rect();
                            let x = (rect.min_x + rect.max_x) / 2;
                            run.effects
                                .teleport(Some(unit), x, rect.max_y, graphics.animations);
                        }
                    }
                    GameEvent::CrateArrived { x, y, .. } => {
                        run.effects.teleport(
                            None,
                            x,
                            y + sf_game::CRATE_SIZE / 2,
                            graphics.animations,
                        );
                    }
                    GameEvent::RopeHooked { .. } if graphics.animations => {
                        run.effects.throw_rope();
                    }
                    GameEvent::Explosion { x, y, radius } => {
                        blasts.push((x as f32, y as f32));
                        run.effects.explode(x, y, radius);
                        if let Some(row) = blast_surface(source.game()?.world(), x, y, radius) {
                            run.ripples.splash(
                                x as f32,
                                row as f32,
                                RippleMode {
                                    animated: graphics.animations,
                                    level: graphics.particles,
                                },
                            );
                        }
                        if graphics.particles != ParticleLevel::None {
                            let palette = terrain_palette(source.game()?.world(), (x, y), radius);
                            run.particles
                                .burst((x, y), radius, &palette, graphics.particles);
                        }
                    }
                    GameEvent::UnitDamaged { unit, amount, .. } => {
                        run.tracker.mark_hurt(unit, tick);
                        if let Some(hurt) = source.game()?.units().get(usize::from(unit)) {
                            let (x, y) = announce_anchor(hurt.rect());
                            run.effects.hurt(unit, x, y, amount);
                        }
                    }
                    GameEvent::SeasonChanged { season } => {
                        run.season_banner = Some((season, BANNER_SECONDS));
                    }
                    GameEvent::WeaponSelected { .. } | GameEvent::TurnStarted { .. } => {
                        run.tracker.mark_drawn(tick);
                    }
                    GameEvent::WeaponFired { unit, weapon } => {
                        run.tracker.mark_fired(unit, tick);
                        if weapon.spec().aiming.charges()
                            && let Some(shooter) = source.game()?.units().get(usize::from(unit))
                        {
                            run.power_marks.fired(shooter.player);
                        }
                    }
                    GameEvent::CratePicked { unit, kind } => {
                        if let Some(picker) = source.game()?.units().get(usize::from(unit)) {
                            let (x, y) = announce_anchor(picker.rect());
                            run.effects.announce(x, y, crate_message(kind));
                        }
                    }
                    GameEvent::RoundOver { winner } => {
                        run.round_summary = Some((round, winner));
                        if !sf_profile::ENABLED || self.record.is_none() {
                            outcome = Some(ScreenEvent::RoundOver);
                        }
                    }
                    GameEvent::MatchOver { winner } => {
                        run.match_winner = winner;
                        if let Some(audio) = &self.audio {
                            audio.play(match_end_cue(winner, &run.seats));
                        }
                        outcome = Some(ScreenEvent::MatchOver);
                    }
                    _ => {}
                }
            }
            if outcome.is_some() {
                break;
            }
        }
        if ran > 0 {
            self.stats
                .push_sim(sim_seconds as f32 * 1000.0 / ran as f32);
        }
        sf_profile::counter(Name::TicksPerFrame, ran);
        part.next(Name::Effects);
        let dirty = source.take_render_dirty();
        let dirty_overlay = self
            .playground
            .as_ref()
            .filter(|play| DEV_TOOLS && play.overlays.dirty_rects)
            .map(|_| dirty.clone())
            .unwrap_or_default();
        let game = source.game()?;
        if run.scene_round != game.round() {
            run.scene_round = game.round();
            run.whole_scene = game.scene().clone();
            run.scene = run.whole_scene.clone();
        }
        for rect in &dirty {
            for sprite in run.scene.prune(game.world(), *rect) {
                if graphics.particles != ParticleLevel::None {
                    run.particles.burst(
                        (sprite.x, sprite.y - 1),
                        DECOR_DUST_RADIUS,
                        &dust_palette(&sprite, game.season()),
                        graphics.particles,
                    );
                }
            }
        }
        run.tracker.observe(game.units(), game.tick());
        run.reactions.sense(game, frame_seconds);
        let chat_bubbles = run
            .chat
            .bubbles(game.units(), game.active_player().zip(game.active_unit()));
        let feed_lines = run.chat.feed(game.units(), |player| {
            player_label(source, &run.teams, player)
        });
        let late_frames =
            (sf_profile::ENABLED && graphics.show_stats).then(|| frame_bars(&sf_profile::recent()));
        let feed_rise = if graphics.show_stats {
            let bars_rise = late_frames
                .as_ref()
                .map_or(0, |bars| self.ui.frame_bars_height(bars, scale) + 2 * scale);
            (STATS_HEIGHT + 2) * scale + bars_rise
        } else {
            0
        };
        let world_dt = dt * rate as f32;
        let follow_dt = anim_dt * rate as f32;
        run.effects.advance(world_dt);
        run.particles.advance(world_dt);
        run.ripples.advance(world_dt);
        let ripple_mode = RippleMode {
            animated: graphics.animations,
            level: graphics.particles,
        };
        for unit in game.units() {
            let rect = unit.rect();
            let center_x = (rect.min_x + rect.max_x + 1) / 2;
            let surface = surface_row(game.world(), center_x, rect.max_y);
            let wet = unit.alive && surroundings(game.world(), rect).in_water;
            run.ripples.observe(
                Swimmer {
                    unit: unit.id,
                    wet,
                    floating: unit.floating(),
                    moving: run.tracker.is_moving(unit.id, game.tick()),
                    x: center_x as f32,
                    surface: surface.unwrap_or(rect.max_y) as f32,
                },
                ripple_mode,
                world_dt,
            );
        }
        run.particles.ignite(
            world_dt,
            graphics.particles,
            game.units()
                .iter()
                .filter(|unit| unit.alive && unit.burning())
                .map(|unit| {
                    let rect = unit.rect();
                    (
                        ((rect.min_x + rect.max_x + 1) / 2) as f32,
                        rect.min_y as f32 - 1.0,
                    )
                }),
        );
        run.season_banner = run
            .season_banner
            .map(|(season, left)| (season, left - dt))
            .filter(|&(_, left)| left > 0.0);
        part.next(Name::Camera);
        let alpha = if game.phase() == Phase::TimeChoice {
            0.0
        } else {
            run.timestep.alpha()
        };
        let interpolated = interpolate && game.phase() != Phase::TimeChoice;
        sf_profile::counter(Name::Lag, profile::lag_us(alpha, interpolated));
        let world_size = (game.world().width(), game.world().height());
        let bounded = game.settings().sea_margin() > 0;
        let advanced = self.follow_mission(run, dt);
        outcome = outcome.or(advanced);
        let stage = Self::stage_mode(
            run,
            screen,
            CameraSigns {
                by_hand: zoomed || panned,
                recenter: recenter || rewound,
            },
        );
        let mission = scene
            .as_ref()
            .and_then(|scene| self.mission_frame(run, scene, dt));
        let source = run.source.as_ref()?;
        let game = source.game()?;
        let own_turn = !watching && game.active_player().is_some();
        let unit_center = active_unit_center(game);
        let facts = TurnFacts {
            own_turn,
            active: game.active_player().zip(game.active_unit()),
            shot_in_flight: shot_in_flight(game),
            transport: transport_in_view(game),
            panned,
            recenter: recenter || rewound,
            settled: unit_center
                .is_none_or(|center| run.follow.at_focus(center, GLIDE_ARRIVAL_CELLS)),
            walking: on_the_move(game, walking),
            unit_at: unit_center.map(|(x, y)| (x as i32, y as i32)),
        };
        if let Some(view) = scene
            .as_ref()
            .map(|scene| scene.view)
            .filter(|_| stage == Some(StageMode::Stage))
        {
            if view.level != run.camera.level {
                run.camera.set_level(view.level);
            }
            run.camera.center = run.follow.update_to(view.center, follow_dt);
            let held = TurnFacts {
                panned: true,
                ..facts
            };
            run.intent.update(held, dt);
        } else {
            let tracking = if own_turn {
                let tracking = run.intent.update(facts, dt);
                if run.intent.glide_started() {
                    run.follow.restart_from(run.camera.center);
                }
                tracking
            } else {
                run.intent.update(TurnFacts::default(), dt);
                Tracking::Free
            };
            let manual_pan = if own_turn {
                tracking == Tracking::Free
            } else {
                run.pan_idle < MANUAL_PAN_SECONDS
                    || (watching && run.spectator.mode() == CameraMode::Free)
            };
            let lead = if interpolate {
                run.motion.focus_lead(game, alpha)
            } else {
                (0.0, 0.0)
            };
            let watched = watching.then(|| run.spectator.focus(game)).flatten();
            let on_unit = own_turn && matches!(tracking, Tracking::Glide | Tracking::Walk);
            let auto_view = match run.spectator.mode() {
                CameraMode::Auto => true,
                CameraMode::Free => run.auto_zoom.is_framing(),
                CameraMode::Player(_) => false,
            };
            let reframes = auto_view && !on_unit;
            run.director.update(
                game,
                if graphics.animations {
                    follow_dt
                } else {
                    world_dt
                },
            );
            let directing = watching && run.spectator.mode() == CameraMode::Auto;
            let lowest = Camera::lowest_level(world_size, screen, bounded);
            let preferred = run.auto_zoom.preferred(run.camera.level);
            let wanted = reframes
                .then(|| {
                    plane_framing(game, screen, preferred, lowest).or_else(|| {
                        run.director
                            .damage_framing(game, screen, preferred, lowest)
                            .filter(|_| directing)
                    })
                })
                .flatten()
                .map(|framing| framing.level);
            if let Some(level) = run.auto_zoom.update(wanted, run.camera.level, zoomed)
                && level != run.camera.level
            {
                run.camera.set_level(level);
            }
            let framed = (reframes && !manual_pan)
                .then(|| plane_framing(game, screen, run.camera.level, run.camera.level))
                .flatten();
            let damage = (directing && !manual_pan && framed.is_none())
                .then(|| {
                    run.director
                        .damage_framing(game, screen, run.camera.level, run.camera.level)
                })
                .flatten();
            let focus = match (watched, framed) {
                _ if on_unit => {
                    let target = unit_center.unwrap_or(run.camera.center);
                    let lead = if interpolate {
                        run.motion.active_lead(game, alpha)
                    } else {
                        (0.0, 0.0)
                    };
                    run.follow
                        .update_to((target.0 + lead.0, target.1 + lead.1), follow_dt)
                }
                (Some(target), _) if !manual_pan => run.follow.update_to(target, follow_dt),
                (_, Some(framing)) => run.follow.frame(game, framing, follow_dt),
                _ if let Some(framing) = damage => run.follow.update_to(framing.focus, follow_dt),
                _ => run
                    .follow
                    .update(game, follow_dt, manual_pan, run.camera.center, lead),
            };
            if !manual_pan {
                run.camera.center = focus;
            }
        }
        let limits = scene.as_ref().map_or(world_size, |scene| {
            scene.view.reach(world_size, run.camera.zoom)
        });
        keep_in_view(&mut run.camera, limits, screen, bounded);
        let mut view_camera = run.camera;
        let shake = if graphics.screen_shake {
            run.effects.shake()
        } else {
            (0.0, 0.0)
        };
        view_camera.center.0 += shake.0;
        view_camera.center.1 += shake.1;
        if bounded {
            view_camera.clamp_inside(limits, screen);
        }
        if game.round() != run.seen_round {
            run.seen_round = game.round();
            run.hud_anim.snap();
            run.grid.invalidate();
            run.scenery = None;
            run.motion.clear();
            run.ripples.clear();
            run.reactions.clear();
            run.director.reset();
        }
        if !graphics.animations {
            run.hud_anim.snap();
        }
        let players = game.scores().len().max(1);
        run.hud_anim.update(
            world_dt,
            &team_totals(game.units(), players),
            game.wind(),
            timer_is_urgent(game.phase_ticks_left()),
            run.controls.menu_open(),
        );
        part.next(Name::Terrain);
        let upload_started = self.rl.get_time();
        let look = Look::resolve(game.season(), self.launch_theme);
        run.grid
            .prepare_battle(battle_grid(game.settings(), self.bench_scenery), look);
        run.grid
            .sync_dirty(&mut self.rl, &self.thread, game.world(), dirty, dt);
        let upload_ms = ((self.rl.get_time() - upload_started) * 1000.0) as f32;
        part.next(Name::Scenery);
        self.battle.set_look(&mut self.atlas, look.sprites());
        self.battle.set_liquids(LiquidTints::of(look));
        let underground = game.settings().is_underground();
        let sky = backdrop_color(look, underground);
        let screen_cells = (viewport.w, viewport.h);
        let view_origin = view_camera.target_origin_cell(screen_cells);
        let view_size = view_camera.covering_size(screen_cells);
        let (world_width, world_height) = world_size;
        if self.bench_scenery && !underground && run.scenery.is_none() {
            let seed = game.world().seed() ^ u64::from(game.round());
            if self.logs_launch() {
                crate::launch_log::report("first upload", f64::from(upload_ms));
            }
            let started = self.rl.get_time();
            self.scenery_view.set_seed(&mut self.atlas, seed);
            self.log_launch_since("scenery set_seed", started);
            let started = self.rl.get_time();
            let config = SceneryConfig::of_map(game.settings(), seed);
            let mut scenery = Scenery::new(config, look.sprites(), graphics.particles);
            self.log_launch_since("scenery new", started);
            let started = self.rl.get_time();
            let runs = open_sea_runs(game.world(), config.sea_level);
            self.log_launch_since("open_sea_runs", started);
            let started = self.rl.get_time();
            scenery.place_floaters(&runs);
            self.log_launch_since("place_floaters", started);
            run.scenery = Some(scenery);
        }
        if run.scenery.is_some() {
            run.weather.set_kind(WeatherKind::of_look(look));
            run.weather.advance(
                dt,
                game.wind() as f32 / WIND_MAX as f32 * WEATHER_WIND,
                (view_size.0 as f32, view_size.1 as f32),
                if graphics.animations {
                    graphics.particles
                } else {
                    ParticleLevel::None
                },
                WEATHER_GAME_DENSITY,
            );
        }
        let measure = crate::bench::measures_scenery(self.probe.is_some());
        let mut advance = || {
            let Some(scenery) = run.scenery.as_mut() else {
                return;
            };
            scenery.advance(&SceneryInput {
                dt,
                wind: game.wind() as f32 / WIND_MAX as f32,
                planes: &plane_spots(
                    game.flyovers(),
                    game.tick(),
                    world_width,
                    world_height,
                    if interpolate { alpha } else { 0.0 },
                ),
                blasts: &blasts,
                view: (
                    view_origin.0 as f32,
                    view_origin.1 as f32,
                    view_size.0 as f32,
                    view_size.1 as f32,
                ),
                look: look.sprites(),
                level: graphics.particles,
                animated: graphics.animations,
            });
        };
        let advance_ms = if measure {
            timed(&self.rl, advance).1
        } else {
            advance();
            0.0
        };
        self.scenery_view
            .set_look(&mut self.atlas, look.sprites(), look.water());
        let scenery_seconds = if graphics.animations { run.clock } else { 0.0 };
        let scenery_view = &self.scenery_view;
        let scenery = run.scenery.as_ref();
        let map_scene = &run.scene;
        let match_season = game.season();
        let weather = &run.weather;
        let mut draw_ms = 0.0;
        let base_row = scene.is_some().then_some(world_height);
        draw_stats::begin_frame();
        run.grid.render_with(
            &mut self.rl,
            &self.thread,
            &view_camera,
            &viewport,
            sky,
            (
                |mode, mapping| {
                    draw_stats::section(Category::Scenery);
                    let mut counted = CountingDraw::new(mode);
                    if let Some(scenery) = scenery {
                        let started = measure.then(std::time::Instant::now);
                        scenery_view.draw(&mut counted, scenery, &mapping, scenery_seconds);
                        draw_stats::section(Category::Particles);
                        weather.draw(
                            &mut counted,
                            &|x, y| (x - mapping.origin_cell.0, y - mapping.origin_cell.1),
                            1,
                        );
                        draw_stats::section(Category::Scenery);
                        if let Some(started) = started {
                            draw_ms = started.elapsed().as_secs_f32() * 1000.0;
                        }
                    }
                    let mut blended = mode.begin_blend_mode(BlendMode::BLEND_ALPHA_PREMULTIPLY);
                    draw_bridge(&mut CountingDraw::new(&mut blended), &mapping, map_scene);
                },
                |mode, mapping| {
                    draw_stats::section(Category::Scenery);
                    let mut counted = CountingDraw::new(mode);
                    if let Some(row) = base_row {
                        scenery_view.draw_base(&mut counted, &mapping, row);
                    }
                    let mut blended = mode.begin_blend_mode(BlendMode::BLEND_ALPHA_PREMULTIPLY);
                    draw_decor(
                        &mut CountingDraw::new(&mut blended),
                        scenery_view,
                        &mapping,
                        map_scene,
                        match_season,
                    );
                },
            ),
        );
        if let Some(probe) = self.probe.as_mut() {
            probe.record(FrameSample {
                seconds: frame_seconds,
                sim_ms: (ran > 0).then(|| sim_seconds as f32 * 1000.0 / ran as f32),
                upload_ms,
                scenery_ms: advance_ms + draw_ms,
                particles: run.particles.len(),
                camera_px: (
                    run.camera.center.0 * run.camera.zoom,
                    run.camera.center.1 * run.camera.zoom,
                ),
                draw: draw_stats::last_frame(),
            });
        }
        draw_stats::report();
        part.next(Name::WorldDraw);
        let local_turn = local_human_turn(&run.seats, source, game);
        let guide = run
            .aim_guide
            .refresh(game, game.settings().aim_guide, local_turn);
        let wall_preview = run.wall_preview.refresh(game, local_turn);
        let veil = self.veil();
        let future = time_look(game.time_split());
        self.time_screen.advance(future.is_some(), dt);
        let world = WorldPass {
            sky,
            grid: &run.grid,
            battle: &self.battle,
            ui: &self.ui,
            frame: WorldFrame {
                game,
                camera: &view_camera,
                viewport,
                effects: &run.effects,
                tracker: &run.tracker,
                particles: &run.particles,
                blend: interpolate.then_some(Blend {
                    motion: &run.motion,
                    alpha,
                }),
                light: graphics.explosion_light,
                seconds: run.clock,
                guide,
                wall_preview,
                palette: run.grid.palette(),
                marks: &run.power_marks,
                reactions: &run.reactions,
                chat_bubbles: &chat_bubbles,
                animations: graphics.animations,
                ripples: &run.ripples,
                scale,
            },
            scenery: scenery.map(|scenery| (scenery_view, scenery)),
        };
        if future.is_some() {
            let target = self.time_screen.prepare(&mut self.rl, &self.thread, screen);
            let mut texture = self.rl.begin_texture_mode(&self.thread, target);
            world.draw(&mut CountingDraw::new(&mut texture));
        }
        let notice = if sf_profile::ENABLED {
            self.live_notice()
        } else {
            None
        };
        let mut raw = self.rl.begin_drawing(&self.thread);
        let mut d = CountingDraw::new(&mut raw);
        match future {
            None => world.draw(&mut d),
            Some(look) => {
                d.clear_background(color(sky));
                self.time_screen.present(
                    &mut d,
                    &TimeFrame {
                        look,
                        screen,
                        scale,
                        clock: run.clock,
                        animated: graphics.animations,
                    },
                );
                self.sharp_shader.apply();
            }
        }
        draw_stats::report();
        part.next(Name::Hud);
        draw_stats::section(Category::Effects);
        let flash = run
            .effects
            .flash_alpha(graphics.screen_shake && graphics.animations);
        if flash > 0.0 {
            let white = Color::new(255, 255, 255, (flash * 255.0).round() as u8);
            d.draw_rectangle(0, 0, screen.0, screen.1, white);
        }
        draw_stats::section(Category::Hud);
        let mut pause_clicked = false;
        if let Some(mission) = &mission {
            let pause_button = (self.touch.shown() && !ending)
                .then(|| {
                    pad.parts()
                        .into_iter()
                        .find(|(part, _)| *part == PadPart::Button(PadControl::Options))
                        .map(|(_, rect)| rect)
                })
                .flatten();
            self.ui.update_text_size(&mut d, scale);
            self.ui.draw_marks(
                &mut d,
                &MarkView {
                    marks: &mission.marks,
                    labels: &self.battle.hp_labels(),
                    origin: (0, 0),
                    camera: &view_camera,
                    screen: (viewport.w, viewport.h),
                    area: safe.area,
                    panel: hud.top_bar,
                    pause: pause_button,
                    clock: run.clock,
                    animated: graphics.animations,
                    scale,
                },
            );
            pause_clicked = mission.draw_overlay(&mut d, &self.ui, &self.battle, scale);
        } else {
            self.battle.draw_hud(
                &mut d,
                &self.ui,
                &HudFrame {
                    game,
                    layout: &hud,
                    screen,
                    scale,
                    anim: &run.hud_anim,
                    menu_cursor: run.controls.menu_cursor(),
                    pointer: input.mouse,
                    pointer_down: input.left_down,
                    spectator: watching.then(|| BarView {
                        layout: bar.offering(living_players(game).len(), run.spectator.mode()),
                        mode: run.spectator.mode(),
                        speed: run.fast_forward.chosen(),
                        presses: run.bar_presses,
                        opacity: self.settings.touch.opacity,
                    }),
                    chat: run.chat.is_open().then(|| ChatMenuView {
                        layout: &chat_layout,
                        cursor: run.chat.cursor(),
                    }),
                    feed: &feed_lines,
                    feed_origin: (
                        safe.area.x + scale * 2,
                        hud.top_bar.y + hud.top_bar.h + scale * 2 + feed_rise,
                    ),
                },
            );
        }
        if let Some(play) = self.playground.as_mut().filter(|_| DEV_TOOLS) {
            draw_overlays(
                &mut d,
                play.overlays,
                &OverlayFrame {
                    game,
                    camera: &view_camera,
                    viewport: (viewport.w, viewport.h),
                    origin: (viewport.x, viewport.y),
                    dirty: &dirty_overlay,
                },
            );
            if let Some(layout) = playground_layout.as_ref() {
                draw_panel(&mut d, &self.ui, play, layout, scale);
            }
        }
        #[cfg(any(debug_assertions, feature = "profile"))]
        if DEV_TOOLS
            && self.record.is_none()
            && let Some(room) = self.simulated.as_mut()
            && let MatchSource::Online(online) = source
        {
            let text = self.ui.text_size(scale);
            let layout = room_layout(screen, scale, text, room.links(), below_top_bar);
            draw_room_panel(&mut d, &self.ui, room, online, &layout, scale);
        }
        if let Some((season, left)) = run.season_banner {
            draw_banner(
                &mut d,
                &self.ui,
                screen,
                hud.top_bar.y + hud.top_bar.h,
                season,
                left,
                scale,
            );
        }
        if !run.controls.menu_open() && !run.chat.is_open() {
            let time_overlay = future.map(|look| {
                let overlay = match game.time_split() {
                    Some(split) if game.phase() == Phase::TimeChoice => {
                        if local_turn {
                            TimeOverlay::Choosing {
                                shown: split.shown,
                                seconds: timer_seconds(game.phase_ticks_left()),
                            }
                        } else {
                            TimeOverlay::Waiting
                        }
                    }
                    _ => TimeOverlay::Playing,
                };
                (look, overlay)
            });
            let choosing = matches!(time_overlay, Some((_, TimeOverlay::Choosing { .. })));
            let awaited = match source {
                MatchSource::Online(online) if !choosing => online.waiting_for(),
                _ => None,
            };
            if let Some(player) = awaited {
                let name = player_label(source, &run.teams, player);
                draw_waiting(&mut d, &self.ui, &safe.prompt(), &name, scale);
            } else if let Some((look, overlay)) = time_overlay {
                draw_time_overlay(
                    &mut d,
                    &self.ui,
                    &TimeOverlayView {
                        overlay,
                        look,
                        area: safe.area,
                        prompt: safe.prompt(),
                        choices: safe.choices(),
                        scale,
                    },
                );
            }
        }
        let hatch = hatch_action(game)
            .filter(|_| local_turn && !ending && !run.controls.menu_open() && !run.chat.is_open());
        if let Some(hatch) = hatch {
            let device = if self.touch.shown() {
                Device::Touch
            } else if self.pad_state.connected {
                Device::Gamepad
            } else {
                Device::Keyboard
            };
            let hint = Controls {
                device,
                keys: &self.settings.bindings,
                names: &self.key_names,
                pad: &self.settings.gamepad,
            }
            .hatch(hatch);
            let top = hud.top_bar.y + hud.top_bar.h;
            let zone = ViewRect {
                x: safe.area.x,
                y: top,
                w: safe.area.w,
                h: safe.notice(0, false).1 - top,
            };
            let measure = |line: &str| self.ui.text_width(line, scale);
            let size = chip_size(&hint, None, &self.ui.text_metrics(scale, &measure));
            let label_height = 2 * self.ui.text_size(world_text_scale(scale));
            let bodies = self
                .battle
                .hatch_bodies(game, &view_camera, &viewport, label_height);
            let buttons: Vec<ViewRect> = self
                .touch
                .shown()
                .then(|| pad.parts())
                .into_iter()
                .flatten()
                .filter(|(part, _)| matches!(part, PadPart::Button(_)))
                .map(|(_, rect)| rect)
                .collect();
            let raised_top = top + 2 * scale;
            let chips = hatch_chip(&zone, scale, size, &bodies, raised_top, &buttons);
            self.ui.draw_hints(&mut d, &[hint], &chips, 1.0, scale);
        }
        if self.touch.shown() && !ending {
            draw_pad(
                &mut d,
                &self.ui,
                &PadView {
                    layout: &pad,
                    anim: self.touch.anim(),
                    blocked,
                    opacity: self.settings.touch.opacity,
                    fuse_seconds: game.fuse_seconds(),
                    hatch,
                    scale,
                },
            );
            if let Some(mission) = &mission {
                draw_beacons(
                    &mut d,
                    &pad,
                    mission.beacons,
                    run.clock,
                    graphics.animations,
                    scale,
                );
            }
        }
        if graphics.show_stats {
            let mut lines = battle_lines(
                self.stats.fps(),
                self.stats.frame_ms(),
                self.stats.sim_ms(),
                run.particles.len(),
            );
            lines.extend(draw_stats::last_frame().lines());
            let origin = (
                safe.area.x + scale * 2,
                hud.top_bar.y + hud.top_bar.h + scale * 2,
            );
            self.ui.draw_overlay(&mut d, origin, scale, &lines);
            if let Some(bars) = &late_frames {
                let panel = self.ui.overlay_height(lines.len(), scale);
                let below = (origin.0, origin.1 + panel + 2 * scale);
                self.ui.draw_frame_bars(&mut d, below, scale, bars);
            }
        }
        if let Some(text) = &notice {
            let origin = safe.notice(self.ui.overlay_height(1, scale), speed_offered);
            self.ui
                .draw_overlay(&mut d, origin, scale, std::slice::from_ref(text));
        }
        let end_action = mission
            .as_ref()
            .and_then(|mission| mission.draw_end(&mut d, &mut self.ui, &self.battle, scale));
        draw_veil(&mut d, screen, veil);
        draw_stats::report();
        part.next(Name::Batches);
        if sf_profile::ENABLED {
            drop(raw.begin_scissor_mode(0, 0, screen.0, screen.1));
        }
        part.next(END_OF_IMAGE);
        drop(raw);
        self.close_gestures(ran);
        if pause_clicked {
            self.play_click();
            run.controls.forget_taps();
            outcome = Some(ScreenEvent::Pause);
        }
        if let Some(action) = end_action {
            outcome = Some(self.follow_end_card(run, action));
        }
        outcome
    }
}
