use crate::brush::Brush;
use crate::camera::Camera;
use crate::gfx::{GridView, color};
use crate::input::{ALL_KEYS, Command, FrameInput, Key, commands};
use crate::layout::{Layout, layout};
use crate::sandbox::{Sandbox, SandboxSize, Scene};
use crate::stats::{Census, FrameStats};
use crate::theme::theme;
use crate::timestep::Timestep;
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
            rl,
            thread,
        }
    }

    pub fn load(&mut self, scene: Scene, size: SandboxSize) {
        self.sandbox.load(scene, size);
        self.census.reset();
        let world = self.sandbox.world();
        let ui = layout(screen_size(&self.rl), Material::paintable().count());
        self.camera = Camera::fit((world.width(), world.height()), viewport_screen(&ui));
    }

    pub fn frame(&mut self) {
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
                Command::Clear => self.sandbox.clear(),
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
        let mut d = self.rl.begin_drawing(&self.thread);
        d.clear_background(color(colors.background));
        self.grid.draw(&mut d, &self.camera, &ui.viewport);
        d.draw_rectangle(
            ui.panel.x,
            ui.panel.y,
            ui.panel.w,
            ui.panel.h,
            color(colors.panel),
        );
        if self.show_stats {
            let rect = ui.stats;
            d.draw_rectangle(rect.x, rect.y, rect.w, rect.h, color(colors.panel));
            let lines = [
                format!("fps {fps:.0}"),
                format!("sim {sim_ms:.2} ms"),
                format!("chunks {chunks}"),
            ];
            for (index, line) in lines.iter().enumerate() {
                d.draw_text(
                    line,
                    rect.x + 2 * ui.scale,
                    rect.y + (2 + 16 * index as i32) * ui.scale,
                    10 * ui.scale,
                    color(colors.text),
                );
            }
        }
    }
}
