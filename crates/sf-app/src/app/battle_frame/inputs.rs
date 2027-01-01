use super::*;
use crate::hint_bulb::keep_press_off_the_field;
use crate::layout::Rect;
use crate::touch_view::face_words_fit;
use sf_game::tutorial::Course;

pub(super) struct FrameInputs {
    pub(super) plan: FramePlan,
    pub(super) clock: FrameClock,
    pub(super) graphics: GraphicsSettings,
    pub(super) gestures: ViewGestures,
    pub(super) mouse: (f32, f32),
    pub(super) mouse_down: bool,
    pub(super) pace: TickPace,
}

pub(super) struct TickPace {
    pub(super) ticks: u32,
    pub(super) buttons: Buttons,
    pub(super) walking: bool,
    pub(super) rewound: bool,
}

struct FrameLayout {
    plan: FramePlan,
    input: FrameInput,
    playground_click: Option<(i32, i32)>,
    over_room: bool,
    choosing: Option<[Rect; 3]>,
}

struct FrameTimes {
    graphics: GraphicsSettings,
    frame_seconds: f32,
    dt: f32,
    anim_dt: f32,
    chat_was_open: bool,
}

struct UnitDrive {
    rate: u32,
    pace: TickPace,
}

impl App {
    pub(super) fn read_inputs(
        &mut self,
        run: &mut MatchRun,
    ) -> Option<Result<FrameInputs, ScreenEvent>> {
        let ending = matches!(self.screen, Screen::MissionEnd(..));
        if let Some(event) = self.escape_exit(run, ending) {
            return Some(Err(event));
        }
        let mut layout = self.frame_layout(run, ending);
        let times = match self.read_touch_and_chat(run, &mut layout, ending) {
            Ok(times) => times,
            Err(event) => return Some(Err(event)),
        };
        let (mut gestures, drag) = self.read_zoom_and_pan(run, &layout, &times);
        self.follow_bar_and_spectator(run, &layout, &times, drag);
        let control_input = self.read_pointer_and_keys(run, &layout, &times, &mut gestures);
        let drive = self.drive_units(run, &layout, &times, &control_input)?;
        let clock = FrameClock {
            frame_seconds: times.frame_seconds,
            dt: times.dt,
            anim_dt: times.anim_dt,
            rate: drive.rate,
        };
        Some(Ok(FrameInputs {
            mouse: layout.input.mouse,
            mouse_down: layout.input.left_down,
            plan: layout.plan,
            clock,
            graphics: times.graphics,
            gestures,
            pace: drive.pace,
        }))
    }

    fn escape_exit(&mut self, run: &mut MatchRun, ending: bool) -> Option<ScreenEvent> {
        if !(self.escape_pressed && !run.chat.is_open()) {
            return None;
        }
        run.controls.forget_taps();
        self.blank_frame();
        Some(if ending {
            ScreenEvent::Back
        } else {
            ScreenEvent::Pause
        })
    }

    fn frame_layout(&mut self, run: &mut MatchRun, ending: bool) -> FrameLayout {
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
        if run
            .source
            .as_ref()
            .and_then(MatchSource::game)
            .is_some_and(|game| run.controls.stick_places_target(game))
        {
            self.pad_frame
                .release_stick(&self.pad_state, &self.settings.gamepad);
        }
        let mut input = self.read_frame_input();
        self.note_device(run);
        self.toggle_hint(run, &input.pressed);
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
        for button in scene
            .iter()
            .flat_map(|scene| [scene.panel.bulb, scene.panel.pause_tap])
        {
            keep_press_off_the_field(&mut input, button);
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
        run.controls.set_pad_aim(
            self.pad_frame.stick,
            self.pad_frame.actions_pressed.contains(&Action::Fire),
            self.rl.get_frame_time().min(MAX_ANIMATION_STEP),
        );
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
            show.dress(&mut pad);
        }
        let allowed = pad_parts(self.settings.touch.controls);
        pad.shown = pad.shown.intersection(allowed);
        pad.idle = pad.idle.intersection(allowed);
        if scene.is_some() {
            mission_pad(&mut pad, run.source.as_ref());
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
        let pad_covers = if self.touch.shown() && !ending {
            pad.parts().into_iter().map(|(_, rect)| rect).collect()
        } else {
            Vec::new()
        };
        let pad_worded = self.touch.shown() && {
            let line = self.ui.text_size(1);
            face_words_fit(pad.face.radius, scale, line, |text, size| {
                self.ui.text_width(text, size)
            })
        };
        FrameLayout {
            plan: FramePlan {
                screen,
                scale,
                viewport,
                safe,
                hud,
                bar,
                pad,
                pad_covers,
                pad_worded,
                blocked,
                chat_layout,
                playground_layout,
                ending,
                watching,
                speed_offered,
                scene,
            },
            input,
            playground_click,
            over_room,
            choosing,
        }
    }

    fn read_touch_and_chat(
        &mut self,
        run: &mut MatchRun,
        layout: &mut FrameLayout,
        ending: bool,
    ) -> Result<FrameTimes, ScreenEvent> {
        let FrameLayout { plan, input, .. } = layout;
        let pad = &plan.pad;
        let blocked = plan.blocked;
        let chat_layout = &plan.chat_layout;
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
                input,
                self.settings.touch.controls,
                (!ending).then_some(PadSpec {
                    layout: pad,
                    blocked,
                    fuse_seconds,
                    digging,
                }),
            )
            .pause_requested();
        if self.touch.frame().sights_hint {
            run.fine_aim.hint(run.clock);
        }
        let reminded = run.mission.is_none()
            && self.settings.game_help
            && self.touch.shown()
            && !plan.pad_worded
            && !ending
            && run.source.as_ref().is_some_and(|source| {
                source.game().is_some_and(|game| {
                    game.phase() == Phase::Action && local_human_turn(&run.seats, source, game)
                })
            });
        let frame = self.touch.frame();
        let acted = !frame.actions_down.is_empty() || !frame.actions_pressed.is_empty();
        run.button_reminder.step(reminded, acted, run.clock);
        #[cfg(target_os = "emscripten")]
        crate::web::publish_pads(|| {
            let panel = plan.scene.as_ref().map(|scene| &scene.panel);
            crate::pad_report::pad_report(
                pad,
                blocked.as_ref(),
                [
                    ("indice", panel.and_then(|panel| panel.bulb)),
                    ("pause-panneau", panel.and_then(|panel| panel.pause)),
                ],
            )
        });
        if ending {
            *input = FrameInput::default();
        }
        if pause_touched {
            run.controls.forget_taps();
            self.blank_frame();
            return Err(ScreenEvent::Pause);
        }
        let sender = chat_sender(run);
        let chat_was_open = run.chat.is_open();
        let picked = run.chat.update(
            &MenuInput {
                frame: input,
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
        Ok(FrameTimes {
            graphics,
            frame_seconds,
            dt,
            anim_dt,
            chat_was_open,
        })
    }

    fn read_zoom_and_pan(
        &mut self,
        run: &mut MatchRun,
        layout: &FrameLayout,
        times: &FrameTimes,
    ) -> (ViewGestures, Option<(f32, f32)>) {
        let plan = &layout.plan;
        let screen = plan.screen;
        let watching = plan.watching;
        let bar = &plan.bar;
        let playground_layout = &plan.playground_layout;
        let dt = times.dt;
        let chat_was_open = times.chat_was_open;
        let over_room = layout.over_room;
        let input = &layout.input;
        let mut panned = false;
        let mut wheel = 0.0;
        let mut pinch = None;
        self.zoom_wheel
            .follow_menu(run.controls.menu_open() || run.chat.is_open());
        for command in commands(input, false) {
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
        (
            ViewGestures {
                zoomed,
                panned,
                recenter: false,
            },
            drag,
        )
    }

    fn follow_bar_and_spectator(
        &mut self,
        run: &mut MatchRun,
        layout: &FrameLayout,
        times: &FrameTimes,
        drag: Option<(f32, f32)>,
    ) {
        let plan = &layout.plan;
        let watching = plan.watching;
        let bar = &plan.bar;
        let anim_dt = times.anim_dt;
        let chat_was_open = times.chat_was_open;
        let input = &layout.input;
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
                .held_bar_buttons(input, run.fast_forward.chosen());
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
            let mut step = run.controls.spectator_step(input);
            let mut auto = run.controls.spectator_auto(input);
            if let Some(rate) = run.controls.speed_choice(input) {
                run.fast_forward.choose(rate);
            }
            run.fast_forward.step(run.controls.speed_step(input));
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
    }

    fn read_pointer_and_keys(
        &mut self,
        run: &mut MatchRun,
        layout: &FrameLayout,
        times: &FrameTimes,
        gestures: &mut ViewGestures,
    ) -> FrameInput {
        let plan = &layout.plan;
        let screen = plan.screen;
        let watching = plan.watching;
        let hud = &plan.hud;
        let anim_dt = times.anim_dt;
        let chat_was_open = times.chat_was_open;
        let choosing = layout.choosing;
        let input = &layout.input;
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
                gestures.panned = true;
            }
            control_input.left_pressed = gesture.click.is_some();
            if let Some(point) = gesture.click {
                control_input.mouse = point;
            }
        }
        gestures.recenter = run.controls.center_requested(input);
        let key_zoom = run.controls.zoom_steps(input);
        gestures.zoomed |= key_zoom != 0;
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
        control_input
    }

    fn drive_units(
        &mut self,
        run: &mut MatchRun,
        layout: &FrameLayout,
        times: &FrameTimes,
        control_input: &FrameInput,
    ) -> Option<UnitDrive> {
        let plan = &layout.plan;
        let screen = plan.screen;
        let frame_seconds = times.frame_seconds;
        let playground_click = layout.playground_click;
        let source = run.source.as_mut()?;
        let cell = run.camera.cell_at(control_input.mouse, screen);
        let mouse_cell = Some(IVec2 {
            x: cell.0,
            y: cell.1,
        });
        run.controls
            .set_touch_pointer(self.coarse || self.touch.frame().touching);
        run.controls
            .set_swap(source.course().and_then(Course::other_weapon));
        let mut human = run
            .controls
            .input(control_input, mouse_cell, source.game()?);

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
        let walking = human.buttons.intersects(Buttons::LEFT | Buttons::RIGHT);
        let rewound = std::mem::take(&mut run.rewound);
        run.controls
            .queue_commands(std::mem::take(&mut human.commands));
        Some(UnitDrive {
            rate,
            pace: TickPace {
                ticks,
                buttons: human.buttons,
                walking,
                rewound,
            },
        })
    }
}
