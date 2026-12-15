use crate::actions::{Effect, Selection, UiAction, apply_action};
use crate::audio::SoundBank;
use crate::brush::{Brush, Stroke};
use crate::camera::Camera;
use crate::gfx::{GridView, color};
use crate::input::{ALL_KEYS, Command, FrameInput, Key, commands};
use crate::layout::{Layout, layout, ui_scale};
use crate::sandbox::{Sandbox, SandboxSize, Scene};
use crate::screens::{MENU_ITEMS, MenuItem, Screen, ScreenEvent, next_screen};
use crate::setup::LocalSetup;
use crate::stats::{Census, FrameStats};
use crate::theme::theme;
use crate::timestep::Timestep;
use crate::ui::{PanelState, UiResources, overlay_lines};
use raylib::prelude::*;
use sf_sim::Material;

const WINDOW_SIZE: (i32, i32) = (1280, 720);
const SEED: u64 = 1;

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
        if let Some(next) = next_screen(&self.screen, &event) {
            self.screen = next;
        }
    }

    pub fn frame(&mut self) {
        match self.screen.clone() {
            Screen::Menu => self.frame_menu(),
            Screen::LocalSetup => self.frame_setup(),
            Screen::Sandbox => self.frame_sandbox(),
            Screen::Paused(_) => self.frame_paused(),
            other => self.frame_placeholder(&other),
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

    fn frame_placeholder(&mut self, screen_kind: &Screen) {
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen);
        let escape = self.rl.is_key_pressed(KeyboardKey::KEY_ESCAPE);
        let title = match screen_kind {
            Screen::Build => "Construction",
            Screen::Battle => "Combat",
            Screen::RoundEnd => "Fin de manche",
            _ => "Fin de partie",
        };
        let mut d = self.rl.begin_drawing(&self.thread);
        d.clear_background(color(theme().background));
        self.ui.draw_buttons(&mut d, screen, scale, title, &[]);
        drop(d);
        if escape {
            self.dispatch(ScreenEvent::Pause);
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
