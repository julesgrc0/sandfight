use super::*;
use sf_lang::tr;

impl App {
    pub(super) fn frame_dev(&mut self) {
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let escape = self.escape_pressed;
        let mut labels: Vec<MenuButton> = DEV_ITEMS
            .iter()
            .map(|(item, label)| MenuButton::new(tr(label)).icon(item.icon()))
            .collect();
        labels.push(MenuButton::new(tr("Retour")).icon(Icon::ArrowLeft));
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        let clicked = self
            .ui
            .draw_buttons(&mut d, screen, scale, tr("Développement"), &labels);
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
        match DEV_ITEMS.get(index) {
            Some((item, _)) => self.dispatch(ScreenEvent::Menu(*item)),
            None => self.dispatch(ScreenEvent::Back),
        }
    }

    pub(super) fn frame_dev_sprites(&mut self) {
        self.dev.open(&self.source);
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let input = read_input(&self.rl);
        let seconds = self.rl.get_frame_time();
        let escape = self.escape_pressed;
        let confirming = self.dev.confirm_leave;
        let (events, choice) = {
            let DevSession {
                editor,
                view,
                status,
                ..
            } = &mut self.dev;
            let Some(editor) = editor.as_mut() else {
                return;
            };
            let context = FrameContext {
                input: &input,
                screen,
                scale,
                seconds,
                status,
                locked: confirming,
            };
            let mut d = self.rl.begin_drawing(&self.thread);
            let events = view.frame(&mut d, &mut self.ui, editor, &context);
            let choice = if confirming {
                draw_leave_dialog(&mut d, &mut self.ui, screen, scale)
            } else {
                None
            };
            (events, choice)
        };
        let mut leave = false;
        if confirming {
            match choice {
                Some(LeaveChoice::Save) => {
                    self.save_sprites();
                    leave = !self.dev.is_dirty();
                    self.dev.confirm_leave = false;
                }
                Some(LeaveChoice::Discard) => leave = true,
                Some(LeaveChoice::Cancel) => self.dev.confirm_leave = false,
                None if escape => self.dev.confirm_leave = false,
                None => {}
            }
        } else {
            let mut back = escape && !self.dev.view.close_help();
            for event in events {
                match event {
                    ViewEvent::Save => self.save_sprites(),
                    ViewEvent::Back => back = true,
                }
            }
            if back {
                leave = self.dev.request_leave();
            }
        }
        if leave {
            self.dev.close();
            self.dispatch(ScreenEvent::Back);
        }
    }

    pub(super) fn frame_dev_sounds(&mut self) {
        self.dev.open_sounds();
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let input = read_input(&self.rl);
        let seconds = self.rl.get_frame_time();
        let escape = self.escape_pressed;
        let confirming = self.dev.confirm_leave;
        let (events, choice) = {
            let DevSession {
                sounds,
                sound_view,
                status,
                ..
            } = &mut self.dev;
            let Some(editor) = sounds.as_mut() else {
                return;
            };
            let context = FrameContext {
                input: &input,
                screen,
                scale,
                seconds,
                status,
                locked: confirming,
            };
            let mut d = self.rl.begin_drawing(&self.thread);
            let events = sound_view.frame(&mut d, &mut self.ui, editor, &context);
            let choice = if confirming {
                draw_leave_dialog(&mut d, &mut self.ui, screen, scale)
            } else {
                None
            };
            (events, choice)
        };
        let mut leave = false;
        if confirming {
            match choice {
                Some(LeaveChoice::Save) => {
                    self.save_sounds();
                    leave = !self.dev.is_dirty();
                    self.dev.confirm_leave = false;
                }
                Some(LeaveChoice::Discard) => leave = true,
                Some(LeaveChoice::Cancel) => self.dev.confirm_leave = false,
                None if escape => self.dev.confirm_leave = false,
                None => {}
            }
        } else {
            let mut back = escape;
            for event in events {
                match event {
                    SoundEvent::Play => self.preview_sound(),
                    SoundEvent::Save => self.save_sounds(),
                    SoundEvent::Back => back = true,
                }
            }
            if back {
                leave = self.dev.request_leave();
            }
        }
        if leave {
            self.dev.close();
            self.dispatch(ScreenEvent::Back);
        }
    }

    pub(super) fn frame_dev_chat(&mut self) {
        self.dev.open_chat();
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let input = read_input(&self.rl);
        let seconds = self.rl.get_frame_time();
        let escape = self.escape_pressed;
        let confirming = self.dev.confirm_leave;
        let (events, choice) = {
            let DevSession {
                chat,
                chat_view,
                status,
                ..
            } = &mut self.dev;
            let Some(editor) = chat.as_mut() else {
                return;
            };
            let context = FrameContext {
                input: &input,
                screen,
                scale,
                seconds,
                status,
                locked: confirming,
            };
            let mut d = self.rl.begin_drawing(&self.thread);
            let events = chat_view.frame(&mut d, &mut self.ui, &self.battle, editor, &context);
            let choice = if confirming {
                draw_leave_dialog(&mut d, &mut self.ui, screen, scale)
            } else {
                None
            };
            (events, choice)
        };
        let mut leave = false;
        if confirming {
            match choice {
                Some(LeaveChoice::Save) => {
                    self.dev.save_chat(&sf_assets::source_dir());
                    leave = !self.dev.is_dirty();
                    self.dev.confirm_leave = false;
                }
                Some(LeaveChoice::Discard) => leave = true,
                Some(LeaveChoice::Cancel) => self.dev.confirm_leave = false,
                None if escape => self.dev.confirm_leave = false,
                None => {}
            }
        } else {
            let mut back = escape;
            for event in events {
                match event {
                    ChatEvent::Save => {
                        self.dev.save_chat(&sf_assets::source_dir());
                    }
                    ChatEvent::Back => back = true,
                }
            }
            if back {
                leave = self.dev.request_leave();
            }
        }
        if leave {
            self.dev.close();
            self.dispatch(ScreenEvent::Back);
        }
    }

    pub(super) fn frame_dev_bots(&mut self) {
        let assets = sf_assets::source_dir();
        self.dev.open_brains(&assets);
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let input = read_input(&self.rl);
        let seconds = self.rl.get_frame_time();
        let escape = self.escape_pressed;
        let confirming = self.dev.confirm_leave;
        if let Some(duel) = self.dev.duel.as_mut() {
            duel.poll();
        }
        self.stage_trial(screen, scale, confirming);
        let animations = self.settings.graphics.animations;
        let (events, choice) = {
            let DevSession {
                brains,
                brain_view,
                status,
                trial,
                duel,
                ..
            } = &mut self.dev;
            let Some(editor) = brains.as_mut() else {
                return;
            };
            let context = FrameContext {
                input: &input,
                screen,
                scale,
                seconds,
                status,
                locked: confirming,
            };
            let mut d = self.rl.begin_drawing(&self.thread);
            let mut events = crate::dev::brain_view::frame(
                &mut d,
                &mut self.ui,
                brain_view,
                editor,
                trial.as_mut(),
                duel.as_ref(),
                &context,
            );
            if let Some((stage, trial)) = self.trial_stage.as_ref().zip(trial.as_ref()) {
                stage.draw(&mut d, trial, &self.battle, &self.ui, (scale, animations));
            }
            if escape && !confirming && !brain_view.escape(editor) {
                events.push(BrainEvent::Back);
            }
            let choice = if confirming {
                draw_leave_dialog(&mut d, &mut self.ui, screen, scale)
            } else {
                None
            };
            (events, choice)
        };
        let mut leave = false;
        if confirming {
            match choice {
                Some(LeaveChoice::Save) => {
                    self.dev.save_brains(&assets);
                    leave = !self.dev.is_dirty();
                    self.dev.confirm_leave = false;
                }
                Some(LeaveChoice::Discard) => leave = true,
                Some(LeaveChoice::Cancel) => self.dev.confirm_leave = false,
                None if escape => self.dev.confirm_leave = false,
                None => {}
            }
        } else {
            let mut back = false;
            for event in events {
                self.dev.brain_view.notice = "";
                match event {
                    BrainEvent::Save => {
                        self.dev.save_brains(&assets);
                    }
                    BrainEvent::OpenSource(source) => self.dev.open_source(&assets, source),
                    BrainEvent::Back => back = true,
                    BrainEvent::ToggleTrial => self.dev.toggle_trial(),
                    BrainEvent::ToggleDuel => self.dev.toggle_duel(&assets),
                    BrainEvent::StopDuel => {
                        if let Some(duel) = self.dev.duel.as_mut() {
                            duel.stop();
                        }
                    }
                }
            }
            if back {
                leave = self.dev.request_leave();
            }
        }
        if leave {
            self.dev.close();
            self.dispatch(ScreenEvent::Back);
        }
    }

    fn preview_sound(&mut self) {
        let Some(params) = self
            .dev
            .sounds
            .as_ref()
            .map(|editor| editor.params().clone())
        else {
            return;
        };
        if let Some(bank) = self.audio.as_mut() {
            bank.preview(&params);
        }
    }

    fn save_sounds(&mut self) {
        let changed = self.dev.save_sounds(&sf_assets::source_dir());
        if let Some(bank) = self.audio.as_mut() {
            for (sfx, params) in &changed {
                bank.replace(*sfx, params);
            }
        }
    }

    fn save_sprites(&mut self) {
        if self.dev.save(&mut self.source, &sf_assets::source_dir()) {
            let catalog = self.source.catalog();
            self.scenery_view
                .reload(&mut self.atlas, self.source.catalog());
            self.battle.reload(&mut self.atlas, catalog);
            self.backdrop
                .reload_sprites(&mut self.atlas, &self.source.catalog());
        }
    }
}
