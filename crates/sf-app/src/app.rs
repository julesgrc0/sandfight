use crate::actions::{Effect, Selection, UiAction, apply_action};
use crate::audio::SoundBank;
use crate::battle_view::{BattleView, HudFrame, WorldFrame};
use crate::brush::{Brush, Stroke, Tool};
use crate::camera::Camera;
use crate::controls::BattleControls;
use crate::cues::{cue_for, match_end_cue, timer_cue};
use crate::effects::Effects;
use crate::follow::Follow;
use crate::gfx::{GridView, color};
use crate::hotseat::{HotSeatBuild, LocalMatch};
use crate::hud::{hud_layout, player_name, round_title, score_lines, winner_label};
use crate::input::{ALL_KEYS, Command, FrameInput, Key, commands};
use crate::layout::{Layout, Rect as ViewRect, layout, ui_scale};
use crate::sandbox::{Sandbox, SandboxSize, Scene};
use crate::screens::{MENU_ITEMS, MenuItem, Screen, ScreenEvent, next_screen};
use crate::setup::{LocalSetup, Seat};
use crate::sprites::UnitTracker;
use crate::stats::{Census, FrameStats};
use crate::theme::theme;
use crate::timestep::Timestep;
use crate::ui::{BuildAction, BuildPanelState, PanelState, ResultCard, UiResources, overlay_lines};
use raylib::prelude::*;
use sf_assets::{Rgba, Team};
use sf_core::{IRect, IVec2};
use sf_game::{GameEvent, GameSettings, TickInput};
use sf_sim::Material;

const WINDOW_SIZE: (i32, i32) = (1280, 720);
const SEED: u64 = 1;
const MANUAL_PAN_FRAMES: u32 = 120;

fn keyboard_key(key: Key) -> KeyboardKey {
    match key {
        Key::Space => KeyboardKey::KEY_SPACE,
        Key::Enter => KeyboardKey::KEY_ENTER,
        Key::F3 => KeyboardKey::KEY_F3,
        Key::Left => KeyboardKey::KEY_LEFT,
        Key::Right => KeyboardKey::KEY_RIGHT,
        Key::Up => KeyboardKey::KEY_UP,
        Key::Down => KeyboardKey::KEY_DOWN,
        Key::PageUp => KeyboardKey::KEY_PAGE_UP,
        Key::PageDown => KeyboardKey::KEY_PAGE_DOWN,
        Key::Delete => KeyboardKey::KEY_DELETE,
        Key::A => KeyboardKey::KEY_A,
        Key::D => KeyboardKey::KEY_D,
        Key::W => KeyboardKey::KEY_W,
        Key::S => KeyboardKey::KEY_S,
        Key::Q => KeyboardKey::KEY_Q,
        Key::Backspace => KeyboardKey::KEY_BACKSPACE,
        Key::Tab => KeyboardKey::KEY_TAB,
        Key::Shift => KeyboardKey::KEY_LEFT_SHIFT,
        Key::Escape => KeyboardKey::KEY_ESCAPE,
        Key::Num1 => KeyboardKey::KEY_ONE,
        Key::Num2 => KeyboardKey::KEY_TWO,
        Key::Num3 => KeyboardKey::KEY_THREE,
        Key::Num4 => KeyboardKey::KEY_FOUR,
        Key::Num5 => KeyboardKey::KEY_FIVE,
    }
}

fn read_input(rl: &RaylibHandle) -> FrameInput {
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
        pressed: ALL_KEYS
            .into_iter()
            .filter(|key| rl.is_key_pressed(keyboard_key(*key)))
            .collect(),
        down: ALL_KEYS
            .into_iter()
            .filter(|key| rl.is_key_down(keyboard_key(*key)))
            .collect(),
    }
}

#[cfg(not(target_os = "emscripten"))]
fn timed<T>(_rl: &RaylibHandle, run: impl FnOnce() -> T) -> (T, f32) {
    let start = std::time::Instant::now();
    let result = run();
    (result, start.elapsed().as_secs_f32() * 1000.0)
}

#[cfg(target_os = "emscripten")]
fn timed<T>(rl: &RaylibHandle, run: impl FnOnce() -> T) -> (T, f32) {
    let start = rl.get_time();
    let result = run();
    (result, ((rl.get_time() - start) * 1000.0) as f32)
}

fn viewport_screen(layout: &Layout) -> (i32, i32) {
    (layout.viewport.w, layout.viewport.h)
}

fn screen_size(rl: &RaylibHandle) -> (i32, i32) {
    (rl.get_screen_width(), rl.get_screen_height())
}

struct MatchRun {
    seats: Vec<Seat>,
    settings: GameSettings,
    build: Option<HotSeatBuild>,
    local: Option<LocalMatch>,
    grid: GridView,
    camera: Camera,
    brush: Brush,
    material: Material,
    timestep: Timestep,
    controls: BattleControls,
    follow: Follow,
    effects: Effects,
    tracker: UnitTracker,
    acknowledged: Option<usize>,
    frames: u64,
    frames_since_pan: u32,
    seen_round: u32,
    round_summary: Option<(u32, Option<u8>)>,
    match_winner: Option<u8>,
}

fn team_tint(winner: Option<u8>) -> Rgba {
    winner
        .and_then(|player| Team::from_index(usize::from(player)))
        .map_or(theme().text, |team| team.colors().base)
}

fn zone_camera(zone: IRect, viewport: (i32, i32)) -> Camera {
    let size = (zone.max_x - zone.min_x + 1, zone.max_y - zone.min_y + 1);
    let mut camera = Camera::fit(size, viewport);
    camera.center = (
        (zone.min_x + zone.max_x + 1) as f32 / 2.0,
        (zone.min_y + zone.max_y + 1) as f32 / 2.0,
    );
    camera
}

fn visible_part(rect: (i32, i32, i32, i32), viewport: &ViewRect) -> Option<(i32, i32, i32, i32)> {
    let left = rect.0.max(viewport.x);
    let top = rect.1.max(viewport.y);
    let right = (rect.0 + rect.2).min(viewport.x + viewport.w);
    let bottom = (rect.1 + rect.3).min(viewport.y + viewport.h);
    (right > left && bottom > top).then_some((left, top, right - left, bottom - top))
}

pub struct App {
    grid: GridView,
    sandbox: Sandbox,
    brush: Brush,
    camera: Camera,
    timestep: Timestep,
    stats: FrameStats,
    census: Census,
    show_stats: bool,
    selection: Selection,
    screen: Screen,
    setup: LocalSetup,
    run: Option<MatchRun>,
    battle: BattleView,
    quit_requested: bool,
    audio: Option<SoundBank>,
    ui: UiResources,
    pub(crate) rl: RaylibHandle,
    thread: RaylibThread,
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    pub fn new() -> Self {
        let (mut rl, thread) = raylib::init()
            .size(WINDOW_SIZE.0, WINDOW_SIZE.1)
            .title("Sand Fight")
            .resizable()
            .vsync()
            .highdpi()
            .log_level(TraceLogLevel::LOG_WARNING)
            .build();
        rl.set_exit_key(None);
        #[cfg(not(target_os = "emscripten"))]
        {
            rl.set_target_fps(60);
            rl.set_window_min_size(640, 360);
        }
        let ui_resources = UiResources::load(&mut rl, &thread);
        let battle = BattleView::load(&mut rl, &thread);
        let audio = SoundBank::new();
        let mut sandbox = Sandbox::new(SandboxSize::Moyenne, SEED);
        sandbox.load(Scene::Animee, SandboxSize::Moyenne);
        let world_size = (sandbox.world().width(), sandbox.world().height());
        let screen = screen_size(&rl);
        let ui = layout(screen, Material::paintable().count());
        let camera = Camera::fit(world_size, viewport_screen(&ui));
        let grid = GridView::new(
            &mut rl,
            &thread,
            world_size,
            camera.target_size(viewport_screen(&ui)),
        );
        Self {
            grid,
            sandbox,
            brush: Brush::new(),
            camera,
            timestep: Timestep::new(),
            stats: FrameStats::new(),
            census: Census::new(),
            show_stats: false,
            selection: Selection {
                material: Material::Sand,
                size: SandboxSize::Moyenne,
                scene: Scene::Animee,
            },
            screen: Screen::Menu,
            setup: LocalSetup::new(),
            run: None,
            battle,
            quit_requested: false,
            audio,
            ui: ui_resources,
            rl,
            thread,
        }
    }

    pub fn load(&mut self, scene: Scene, size: SandboxSize) {
        self.sandbox.load(scene, size);
        self.census.reset();
        self.grid.invalidate();
        let world = self.sandbox.world();
        let ui = layout(screen_size(&self.rl), Material::paintable().count());
        self.camera = Camera::fit((world.width(), world.height()), viewport_screen(&ui));
    }

    fn clear(&mut self) {
        self.sandbox.clear();
        self.census.reset();
        self.grid.invalidate();
    }

    fn play_stroke_sound(&self, stroke: Stroke, started: bool) {
        let Some(audio) = &self.audio else {
            return;
        };
        match stroke {
            Stroke::Line { .. } if started => audio.paint(),
            Stroke::Explode { radius, .. } => audio.explosion(radius),
            Stroke::Line { .. } => {}
        }
    }

    fn handle_action(&mut self, action: UiAction) {
        if let Some(audio) = &self.audio {
            audio.click();
        }
        let effect = apply_action(
            action,
            &mut self.selection,
            &mut self.brush,
            &mut self.sandbox,
        );
        match effect {
            Effect::None => {}
            Effect::Reload(scene, size) => self.load(scene, size),
            Effect::Cleared => {
                self.census.reset();
                self.grid.invalidate();
            }
        }
    }

    pub fn quit_requested(&self) -> bool {
        self.quit_requested
    }

    fn dispatch(&mut self, event: ScreenEvent) {
        let starting = event == ScreenEvent::StartLocal;
        if let Some(next) = next_screen(&self.screen, &event) {
            self.screen = next;
        }
        match self.screen {
            Screen::Menu => self.run = None,
            Screen::Build if starting => self.start_match(),
            _ => {}
        }
    }

    fn start_match(&mut self) {
        let seed = SEED ^ (self.rl.get_time() * 1000.0) as u64;
        let settings = self.setup.settings.sanitized();
        let world_size = settings.map_size.dimensions();
        let screen = screen_size(&self.rl);
        let camera = Camera::fit(world_size, screen);
        let grid = GridView::new(
            &mut self.rl,
            &self.thread,
            world_size,
            camera.target_size(screen),
        );
        let material = settings
            .materials
            .first()
            .copied()
            .unwrap_or(Material::Sand);
        let mut brush = Brush::new();
        brush.tool = Tool::Paint(material);
        self.run = Some(MatchRun {
            seats: self.setup.seats.clone(),
            settings,
            build: Some(HotSeatBuild::new(&self.setup, seed)),
            local: None,
            grid,
            camera,
            brush,
            material,
            timestep: Timestep::new(),
            controls: BattleControls::new(),
            follow: Follow::new(),
            effects: Effects::new(),
            tracker: UnitTracker::new(),
            acknowledged: None,
            frames: 0,
            frames_since_pan: MANUAL_PAN_FRAMES,
            seen_round: 1,
            round_summary: None,
            match_winner: None,
        });
    }

    fn blank_frame(&mut self) {
        let mut d = self.rl.begin_drawing(&self.thread);
        d.clear_background(color(theme().background));
    }

    pub fn frame(&mut self) {
        match self.screen.clone() {
            Screen::Menu => self.frame_menu(),
            Screen::LocalSetup => self.frame_setup(),
            Screen::Sandbox => self.frame_sandbox(),
            Screen::Paused(_) => self.frame_paused(),
            Screen::Build => self.frame_run(Self::build_frame),
            Screen::Battle => self.frame_run(Self::battle_frame),
            Screen::RoundEnd => self.frame_run(Self::round_end_frame),
            Screen::MatchEnd => self.frame_run(Self::match_end_frame),
        }
    }

    fn frame_menu(&mut self) {
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen);
        let items: Vec<(MenuItem, &str, bool)> = MENU_ITEMS
            .iter()
            .copied()
            .filter(|(item, _, _)| !(cfg!(target_os = "emscripten") && *item == MenuItem::Quit))
            .collect();
        let labels: Vec<(&str, bool)> = items.iter().map(|(_, label, on)| (*label, *on)).collect();
        let mut d = self.rl.begin_drawing(&self.thread);
        d.clear_background(color(theme().background));
        let clicked = self.ui.draw_menu(&mut d, screen, scale, &labels);
        drop(d);
        let Some(index) = clicked else {
            return;
        };
        if let Some(audio) = &self.audio {
            audio.click();
        }
        match items[index].0 {
            MenuItem::Quit => self.quit_requested = true,
            item => self.dispatch(ScreenEvent::Menu(item)),
        }
    }

    fn frame_setup(&mut self) {
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen);
        let escape = self.rl.is_key_pressed(KeyboardKey::KEY_ESCAPE);
        let mut d = self.rl.begin_drawing(&self.thread);
        d.clear_background(color(theme().background));
        let actions = self.ui.draw_setup(&mut d, screen, scale, &self.setup);
        drop(d);
        if escape {
            self.dispatch(ScreenEvent::Back);
        }
        for action in actions {
            if let Some(audio) = &self.audio {
                audio.click();
            }
            if let Some(event) = self.setup.apply(action) {
                self.dispatch(event);
            }
        }
    }

    fn frame_paused(&mut self) {
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen);
        let escape = self.rl.is_key_pressed(KeyboardKey::KEY_ESCAPE);
        let mut d = self.rl.begin_drawing(&self.thread);
        d.clear_background(color(theme().background));
        let clicked = self.ui.draw_buttons(
            &mut d,
            screen,
            scale,
            "Pause",
            &[("Reprendre", true), ("Abandonner", true)],
        );
        drop(d);
        match (clicked, escape) {
            (Some(1), _) => self.dispatch(ScreenEvent::Abandon),
            (Some(_), _) | (None, true) => self.dispatch(ScreenEvent::Resume),
            (None, false) => {}
        }
    }

    fn frame_sandbox(&mut self) {
        if self.rl.is_key_pressed(KeyboardKey::KEY_ESCAPE) {
            self.dispatch(ScreenEvent::Back);
            return;
        }
        let screen = screen_size(&self.rl);
        let frame_seconds = self.rl.get_frame_time();
        self.stats.push_frame(frame_seconds);
        let ui = layout(screen, Material::paintable().count());
        let viewport_size = viewport_screen(&ui);
        let input = read_input(&self.rl);
        let over_ui = ui.over_ui(input.mouse, self.show_stats);
        let viewport_mouse = (
            input.mouse.0 - ui.viewport.x as f32,
            input.mouse.1 - ui.viewport.y as f32,
        );
        let grid_size = (self.sandbox.world().width(), self.sandbox.world().height());

        for command in commands(&input, over_ui) {
            match command {
                Command::Zoom(steps) => self.camera.zoom_by(steps, viewport_mouse, viewport_size),
                Command::PanScreen(dx, dy) => self.camera.pan_screen((dx, dy)),
                Command::PanCells(dx, dy) => self.camera.pan_cells((dx, dy)),
                Command::TogglePause => self.sandbox.toggle_pause(),
                Command::Step => self.sandbox.request_step(),
                Command::Clear => self.clear(),
                Command::ToggleStats => self.show_stats = !self.show_stats,
                Command::BrushBigger => self.brush.bigger(),
                Command::BrushSmaller => self.brush.smaller(),
            }
        }
        self.camera.clamp_to(grid_size);

        let cell = self.camera.cell_at(viewport_mouse, viewport_size);
        let stroke = self.brush.stroke(
            cell,
            input.left_down && !over_ui,
            input.left_pressed && !over_ui,
        );
        if let Some(stroke) = stroke {
            self.play_stroke_sound(stroke, input.left_pressed);
            self.sandbox.apply(stroke);
        }

        let ticks = self.timestep.advance(frame_seconds, self.sandbox.paused);
        let sandbox = &mut self.sandbox;
        let (ran, elapsed_ms) = timed(&self.rl, || sandbox.run(ticks));
        if ran > 0 {
            self.stats.push_sim(elapsed_ms / ran as f32);
        }
        self.census.advance(self.sandbox.world());
        self.grid
            .sync(&mut self.rl, &self.thread, self.sandbox.world_mut());

        let colors = theme();
        self.grid.render(
            &mut self.rl,
            &self.thread,
            &self.camera,
            &ui.viewport,
            colors.background,
        );
        let fps = self.stats.fps();
        let sim_ms = self.stats.sim_ms();
        let chunks = self.sandbox.world().active_chunks();
        let state = PanelState {
            selection: self.selection,
            tool: self.brush.tool,
            radius: self.brush.radius(),
            explosion_radius: self.brush.explosion_radius(),
            paused: self.sandbox.paused,
        };
        let lines = self
            .show_stats
            .then(|| overlay_lines(fps, sim_ms, chunks, self.census.counts()));
        let mut d = self.rl.begin_drawing(&self.thread);
        d.clear_background(color(colors.background));
        self.grid.draw(&mut d, &self.camera, &ui.viewport);
        let actions = self.ui.draw_panel(&mut d, &ui, &state);
        if let Some(lines) = &lines {
            self.ui.draw_stats(&mut d, &ui, lines);
        }
        drop(d);
        for action in actions {
            self.handle_action(action);
        }
    }
}

impl App {
    fn frame_run(&mut self, step: fn(&mut Self, &mut MatchRun) -> Option<ScreenEvent>) {
        let Some(mut run) = self.run.take() else {
            self.blank_frame();
            return;
        };
        let event = step(self, &mut run);
        self.run = Some(run);
        if let Some(event) = event {
            self.dispatch(event);
        }
    }

    fn play_click(&self) {
        if let Some(audio) = &self.audio {
            audio.click();
        }
    }

    fn turn_card(&mut self, player: usize) -> bool {
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen);
        let tint = team_tint(Some(player as u8));
        let title = format!("Au tour de {}", player_name(player as u8));
        let mut d = self.rl.begin_drawing(&self.thread);
        d.clear_background(color(theme().background));
        let clicked = self
            .ui
            .draw_titled(&mut d, screen, scale, (&title, tint), &[("Prêt", true)]);
        drop(d);
        if clicked.is_some() {
            self.play_click();
        }
        clicked.is_some()
    }

    fn build_frame(&mut self, run: &mut MatchRun) -> Option<ScreenEvent> {
        if self.rl.is_key_pressed(KeyboardKey::KEY_ESCAPE) {
            return Some(ScreenEvent::Pause);
        }
        let screen = screen_size(&self.rl);
        let ui = layout(screen, run.settings.materials.len());
        let viewport_size = viewport_screen(&ui);
        let Some(current) = run.build.as_ref().and_then(HotSeatBuild::current) else {
            let local = run.build.take()?.into_match();
            run.local = Some(local);
            run.camera = Camera::fit(run.settings.map_size.dimensions(), screen);
            run.grid.invalidate();
            run.timestep = Timestep::new();
            run.controls.reset();
            return Some(ScreenEvent::BuildDone);
        };
        if run.acknowledged != Some(current) {
            if self.turn_card(current) {
                run.acknowledged = Some(current);
                run.timestep = Timestep::new();
                run.grid.invalidate();
                let zone = run.build.as_ref()?.visible_cells()?;
                run.camera = zone_camera(zone, viewport_size);
            }
            return None;
        }
        run.frames += 1;
        let input = read_input(&self.rl);
        let over_ui = ui.over_ui(input.mouse, false);
        let viewport_mouse = (
            input.mouse.0 - ui.viewport.x as f32,
            input.mouse.1 - ui.viewport.y as f32,
        );
        for command in commands(&input, over_ui) {
            match command {
                Command::Zoom(steps) => run.camera.zoom_by(steps, viewport_mouse, viewport_size),
                Command::PanScreen(dx, dy) => run.camera.pan_screen((dx, dy)),
                _ => {}
            }
        }
        let (map_width, map_height) = run.settings.map_size.dimensions();
        run.camera.clamp_to((map_width, map_height));
        let cell = run.camera.cell_at(viewport_mouse, viewport_size);
        let stroke = run.brush.stroke(
            cell,
            input.left_down && !over_ui,
            input.left_pressed && !over_ui,
        );
        let ticks = run.timestep.advance(self.rl.get_frame_time(), false);
        let build = run.build.as_mut()?;
        if let (
            Some(Stroke::Line {
                from,
                to,
                radius,
                mat,
            }),
            Some(canvas),
        ) = (stroke, build.canvas_mut())
        {
            canvas.stroke(
                IVec2 {
                    x: from.0,
                    y: from.1,
                },
                IVec2 { x: to.0, y: to.1 },
                radius,
                mat,
            );
            if input.left_pressed
                && let Some(audio) = &self.audio
            {
                audio.paint();
            }
        }
        for _ in 0..ticks {
            build.tick();
        }
        if build.current() != Some(current) {
            self.blank_frame();
            return None;
        }
        let zone = build.visible_cells()?;
        let seconds_left = build.ticks_left().div_ceil(60);
        let canvas = build.canvas_mut()?;
        let dirty = canvas.take_render_dirty();
        run.grid
            .sync_dirty(&mut self.rl, &self.thread, canvas.world(), dirty);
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
        };
        let zoom = run.camera.zoom;
        let origin = run
            .camera
            .cell_to_screen((zone.min_x, zone.min_y), viewport_size);
        let zone_pixels = (
            origin.0 + ui.viewport.x,
            origin.1 + ui.viewport.y,
            (zone.max_x - zone.min_x + 1) * zoom,
            (zone.max_y - zone.min_y + 1) * zoom,
        );
        let mut d = self.rl.begin_drawing(&self.thread);
        d.clear_background(color(theme().background));
        self.battle.draw_fog(&mut d, &ui.viewport, zoom, run.frames);
        if let Some((x, y, w, h)) = visible_part(zone_pixels, &ui.viewport) {
            let mut clipped = d.begin_scissor_mode(x, y, w, h);
            run.grid.draw(&mut clipped, &run.camera, &ui.viewport);
        }
        let actions = self
            .ui
            .draw_build_panel(&mut d, &ui, &state, &run.settings.materials);
        drop(d);
        for action in actions {
            self.play_click();
            match action {
                BuildAction::Select(material) => {
                    run.material = material;
                    run.brush.tool = Tool::Paint(material);
                }
                BuildAction::Paint => run.brush.tool = Tool::Paint(run.material),
                BuildAction::Erase => run.brush.tool = Tool::Erase,
                BuildAction::SetBrush(radius) => run.brush.set_radius(radius),
                BuildAction::Done => run.build.as_mut()?.finish_current(),
            }
        }
        None
    }

    fn battle_frame(&mut self, run: &mut MatchRun) -> Option<ScreenEvent> {
        if self.rl.is_key_pressed(KeyboardKey::KEY_ESCAPE) {
            return Some(ScreenEvent::Pause);
        }
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen);
        let viewport = ViewRect {
            x: 0,
            y: 0,
            w: screen.0,
            h: screen.1,
        };
        let input = read_input(&self.rl);
        let hud = hud_layout(screen, scale);
        run.controls.set_layout(hud.clone());
        run.frames += 1;
        run.frames_since_pan = run.frames_since_pan.saturating_add(1);
        for command in commands(&input, false) {
            match command {
                Command::Zoom(steps) => run.camera.zoom_by(steps, input.mouse, screen),
                Command::PanScreen(dx, dy) => {
                    run.camera.pan_screen((dx, dy));
                    run.frames_since_pan = 0;
                }
                _ => {}
            }
        }
        let local = run.local.as_mut()?;
        let cell = run.camera.cell_at(input.mouse, screen);
        let mouse_cell = Some(IVec2 {
            x: cell.0,
            y: cell.1,
        });
        let mut human = run.controls.input(&input, mouse_cell, local.game());
        let ticks = run.timestep.advance(self.rl.get_frame_time(), false);
        let mut outcome = None;
        for _ in 0..ticks {
            let commands = std::mem::take(&mut human.commands);
            local.tick(TickInput {
                buttons: human.buttons,
                commands,
            });
            let game = local.game_mut();
            if let Some(cue) = timer_cue(game.phase(), game.phase_ticks_left())
                && let Some(audio) = &self.audio
            {
                audio.play(cue);
            }
            let tick = game.tick();
            let round = game.round();
            for event in game.drain_events() {
                if let Some(cue) = cue_for(&event)
                    && let Some(audio) = &self.audio
                {
                    audio.play(cue);
                }
                match event {
                    GameEvent::Explosion { x, y, radius } => run.effects.explode(x, y, radius),
                    GameEvent::UnitDamaged { unit, .. } => run.tracker.mark_hurt(unit, tick),
                    GameEvent::RoundOver { winner } => {
                        run.round_summary = Some((round, winner));
                        outcome = Some(ScreenEvent::RoundOver);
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
        run.tracker
            .observe(local.game().units(), local.game().tick());
        run.effects.advance();
        let world_size = (local.game().world().width(), local.game().world().height());
        let manual_pan = run.frames_since_pan < MANUAL_PAN_FRAMES;
        let focus = run.follow.update(local.game(), manual_pan);
        if !manual_pan {
            run.camera.center = (focus.0 as f32, focus.1 as f32);
        }
        run.camera.clamp_to(world_size);
        let mut view_camera = run.camera;
        let shake = run.effects.shake();
        view_camera.center.0 += shake.0 as f32;
        view_camera.center.1 += shake.1 as f32;
        if local.game().round() != run.seen_round {
            run.seen_round = local.game().round();
            run.grid.invalidate();
        }
        let dirty = local.game_mut().take_render_dirty();
        run.grid
            .sync_dirty(&mut self.rl, &self.thread, local.game().world(), dirty);
        run.grid.render(
            &mut self.rl,
            &self.thread,
            &view_camera,
            &viewport,
            theme().background,
        );
        let mut d = self.rl.begin_drawing(&self.thread);
        d.clear_background(color(theme().background));
        run.grid.draw(&mut d, &view_camera, &viewport);
        self.battle.draw_world(
            &mut d,
            &self.ui,
            &WorldFrame {
                game: local.game(),
                camera: &view_camera,
                viewport,
                effects: &run.effects,
                tracker: &run.tracker,
            },
        );
        self.battle.draw_hud(
            &mut d,
            &self.ui,
            &HudFrame {
                game: local.game(),
                layout: &hud,
                screen,
                scale,
                menu_open: run.controls.menu_open(),
            },
        );
        outcome
    }

    fn round_end_frame(&mut self, run: &mut MatchRun) -> Option<ScreenEvent> {
        if self.rl.is_key_pressed(KeyboardKey::KEY_ESCAPE) {
            return Some(ScreenEvent::Pause);
        }
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen);
        let (round, winner) = run.round_summary.unwrap_or((1, None));
        let scores = run
            .local
            .as_ref()
            .map(|local| local.game().scores().to_vec());
        let lines = score_lines(&scores.unwrap_or_default());
        let headline = winner_label(winner);
        let card = ResultCard {
            title: &round_title(round),
            headline: (&headline, team_tint(winner)),
            lines: &lines,
            button: "Continuer",
        };
        let mut d = self.rl.begin_drawing(&self.thread);
        d.clear_background(color(theme().background));
        let clicked = self.ui.draw_result(&mut d, screen, scale, &card);
        drop(d);
        if !clicked {
            return None;
        }
        self.play_click();
        run.controls.reset();
        run.timestep = Timestep::new();
        Some(ScreenEvent::Continue)
    }

    fn match_end_frame(&mut self, run: &mut MatchRun) -> Option<ScreenEvent> {
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen);
        let scores = run
            .local
            .as_ref()
            .map(|local| local.game().scores().to_vec());
        let lines = score_lines(&scores.unwrap_or_default());
        let headline = winner_label(run.match_winner);
        let card = ResultCard {
            title: "Fin de la partie",
            headline: (&headline, team_tint(run.match_winner)),
            lines: &lines,
            button: "Menu principal",
        };
        let mut d = self.rl.begin_drawing(&self.thread);
        d.clear_background(color(theme().background));
        let clicked = self.ui.draw_result(&mut d, screen, scale, &card);
        drop(d);
        if !clicked {
            return None;
        }
        self.play_click();
        Some(ScreenEvent::Continue)
    }
}
