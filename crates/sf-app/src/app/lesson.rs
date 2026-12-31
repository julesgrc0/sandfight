use super::*;
use crate::brush::BrushSize;
use crate::hint_bulb::{Hinting, covered_by, hint_cap, hint_toggled};
use crate::hints::{Cap, Controls, Device, Hint, HintFade};
use crate::lesson_layout::{
    LessonScreen, LessonTools, SCENE_CENTER, free_objective, hint_place, hint_zone, lesson_hint,
    lesson_screen, opening_tool, shown_task, shown_tools, stage_level, tool_text,
};
use crate::mission_framing::{chip_size, wrapped_size};
use crate::mission_layout::{ChipSize, EndCard, HintChip, hint_chips, mark_rect};
use crate::tutorial::{Emblem, EndAction, EndContent, lesson_end_content};
use crate::ui::{BarAction, BarView, MarkView, PanelPress, PanelView};
use crate::widget_style::border;
use sf_game::WeaponKind;
use sf_game::tutorial::{LESSON_SIZE, Mark, Workshop};
use sf_lang::tr;

const LESSON_OVER_TICKS: u32 = 60;
const STEP_FLASH_SECONDS: f32 = 0.6;
const STICK_USED: f32 = 0.5;
const HINT_MARGIN: i32 = 3;

pub(super) struct LessonRun {
    element: Material,
    workshop: Workshop,
    free: bool,
    brush: Brush,
    size: BrushSize,
    grid: GridView,
    camera: Camera,
    stage: Option<ViewRect>,
    timestep: Timestep,
    census: Census,
    fade: HintFade,
    device: Device,
    drawn: bool,
    blasted: bool,
    step: usize,
    flash: f32,
    ended: u32,
    reported: bool,
    clock: f32,
    hint_open: bool,
}

fn equip(brush: &mut Brush, workshop: &Workshop) {
    if let Some(task) = workshop.current() {
        brush.tool = opening_tool(task.palette);
    }
}

fn open_task(brush: &mut Brush, workshop: &Workshop, seen: &mut usize) -> bool {
    if workshop.step() == *seen {
        return false;
    }
    *seen = workshop.step();
    brush.lift();
    equip(brush, workshop);
    true
}

fn world_rect(camera: &Camera, stage: &ViewRect) -> ViewRect {
    let size = (stage.w, stage.h);
    let from = camera.cell_to_screen((0, 0), size);
    let to = camera.cell_to_screen(LESSON_SIZE, size);
    ViewRect {
        x: stage.x + from.0,
        y: stage.y + from.1,
        w: to.0 - from.0,
        h: to.1 - from.1,
    }
}

impl LessonRun {
    pub(super) fn set_upload_interval(&mut self, interval: Option<f32>) {
        self.grid.set_upload_interval(interval);
    }

    fn restart(&mut self) {
        let workshop = if self.free {
            Workshop::free(self.element)
        } else {
            Workshop::new(self.element)
        };
        let Some(workshop) = workshop else {
            return;
        };
        self.workshop = workshop;
        self.step = self.workshop.step();
        self.ended = 0;
        self.reported = false;
        self.hint_open = false;
        self.brush.lift();
        equip(&mut self.brush, &self.workshop);
        self.grid.invalidate();
    }

    fn drawable(&self) -> bool {
        self.free || !self.workshop.is_finished()
    }
}

struct LessonImage {
    screen: LessonScreen,
    bar: BarView,
    marks: Vec<Mark>,
    hints: Vec<Hint>,
    chips: Vec<HintChip>,
    alpha: f32,
    cursor: Option<(ViewRect, bool)>,
    end: Option<(EndCard, EndContent)>,
    hint_cap: Option<Cap>,
}

impl App {
    pub(super) fn start_lesson(&mut self, element: Material) {
        let Some(workshop) = Workshop::new(element) else {
            return;
        };
        self.key_names = read_layout(&self.rl);
        let screen = screen_size(&self.rl);
        let camera = Camera::fit(LESSON_SIZE, screen);
        let mut grid = GridView::new(
            &mut self.rl,
            &self.thread,
            LESSON_SIZE,
            camera.target_size(screen),
        );
        grid.set_upload_interval(self.settings.graphics.terrain_interval());
        let mut brush = Brush::new();
        brush.lift();
        equip(&mut brush, &workshop);
        self.touch
            .settle(self.settings.touch.controls, self.rl.get_time());
        self.zoom_wheel.reset();
        self.key_pan = PanMotion::default();
        self.stats = FrameStats::new();
        self.tutorial_target = Some(Entry::Element(element));
        self.lesson = Some(Box::new(LessonRun {
            element,
            workshop,
            free: false,
            brush,
            size: BrushSize::default(),
            grid,
            camera,
            stage: None,
            timestep: Timestep::new(),
            census: Census::new(),
            fade: HintFade::default(),
            device: if self.pad_state.connected {
                Device::Gamepad
            } else {
                Device::Keyboard
            },
            drawn: false,
            blasted: false,
            step: 0,
            flash: 0.0,
            ended: 0,
            reported: false,
            clock: 0.0,
            hint_open: false,
        }));
    }

    pub(super) fn experiment(&mut self) {
        if let Some(lesson) = self.lesson.as_mut() {
            lesson.free = true;
            lesson.brush.lift();
        }
    }

    pub(super) fn frame_lesson(&mut self) {
        let Some(mut lesson) = self.lesson.take() else {
            self.blank_frame();
            return;
        };
        let event = self.lesson_frame(&mut lesson);
        self.lesson = Some(lesson);
        if let Some(event) = event {
            self.dispatch(event);
        }
    }

    fn lesson_frame(&mut self, lesson: &mut LessonRun) -> Option<ScreenEvent> {
        let ending = matches!(self.screen, Screen::LessonEnd(_));
        if self.escape_pressed {
            self.blank_frame();
            return Some(if ending {
                ScreenEvent::Back
            } else {
                ScreenEvent::Pause
            });
        }
        let screen = screen_size(&self.rl);
        let frame_seconds = self.rl.get_frame_time();
        let dt = frame_seconds.min(MAX_ANIMATION_STEP);
        self.stats.push_frame(frame_seconds);
        lesson.clock += dt;
        lesson.flash = (lesson.flash - dt).max(0.0);
        if let Some(device) = self.used_device() {
            lesson.device = device;
        }
        if !ending {
            self.move_pad_cursor(screen, dt);
        }
        let mut input = self.read_frame_input();
        self.touch
            .read(&self.rl, &mut input, self.settings.touch.controls, None);
        if !self.ui.nav_visible() {
            input.left_down |= input.actions_down.contains(&Action::Fire);
            input.left_pressed |= input.actions_pressed.contains(&Action::Fire);
        }
        let scale = ui_scale(screen, self.coarse);
        self.ui.set_coarse(self.coarse);
        let metrics = MenuMetrics {
            scale,
            coarse: self.coarse,
        };
        let safe = SafeScreen::new(screen, self.insets, scale);
        let tools = shown_tools(&lesson.workshop, lesson.free);
        if !ending
            && hint_toggled(
                &self.settings.bindings,
                &self.settings.gamepad,
                &input.pressed,
                &self.pad_state,
            )
        {
            lesson.hint_open = !lesson.hint_open;
        }
        let device = if self.touch.shown() {
            Device::Touch
        } else {
            lesson.device
        };
        let cap = hint_cap(&Controls {
            device,
            keys: &self.settings.bindings,
            names: &self.key_names,
            pad: &self.settings.gamepad,
        });
        let hint = shown_task(&lesson.workshop, lesson.free).map_or("", |task| task.hint);
        let hinting = Hinting {
            text: if hint.is_empty() { hint } else { tr(hint) },
            open: lesson.hint_open && !ending,
        };
        let found = {
            let measure = |line: &str| self.ui.text_width(line, scale);
            let text = self.ui.text_metrics(scale, &measure);
            let described = lesson.workshop.lesson();
            lesson_screen(
                &safe,
                &metrics,
                described,
                &tools,
                lesson.free,
                &text,
                (hinting, cap.as_ref()),
            )
        };
        let stage = found.bar.stage;
        self.frame_stage(lesson, stage);
        if !ending {
            self.steer_lesson(lesson, &input, stage, dt);
        }
        lesson.camera.step(
            motion_dt(dt, self.settings.graphics.animations),
            (stage.w, stage.h),
        );
        lesson.camera.hold(LESSON_SIZE, (stage.w, stage.h));
        let inside = stage.contains(input.mouse);
        let cell = lesson.camera.cell_at(
            (
                input.mouse.0 - stage.x as f32,
                input.mouse.1 - stage.y as f32,
            ),
            (stage.w, stage.h),
        );
        if !ending {
            self.draw_in_lesson(lesson, &input, cell, inside);
        }
        let ticks = lesson.timestep.advance(frame_seconds, false);
        let (_, elapsed_ms) = {
            let workshop = &mut lesson.workshop;
            timed(&self.rl, || {
                for _ in 0..ticks {
                    workshop.tick();
                }
                ticks
            })
        };
        if ticks > 0 {
            self.stats.push_sim(elapsed_ms / ticks as f32);
        }
        let over = self.follow_lesson(lesson, ticks);
        lesson.census.advance(lesson.workshop.world());
        let look = Look::resolve(None, self.launch_theme);
        lesson.grid.set_look(look);
        lesson.grid.sync(
            &mut self.rl,
            &self.thread,
            lesson.workshop.world_mut(),
            frame_seconds,
        );
        let mut image = self.lesson_image(lesson, (found, tools), &safe, (&input, cell), dt);
        image.hint_cap = cap;
        let chosen = self.draw_lesson(lesson, &image, look, scale);
        over.or(chosen)
    }

    fn used_device(&self) -> Option<Device> {
        let stick = self.pad_state.stick;
        if any_key_used(&self.rl)
            || self
                .rl
                .is_mouse_button_pressed(MouseButton::MOUSE_BUTTON_LEFT)
        {
            Some(Device::Keyboard)
        } else if !self.pad_state.down.is_empty()
            || !self.pad_state.pressed.is_empty()
            || stick.0.hypot(stick.1) > STICK_USED
        {
            Some(Device::Gamepad)
        } else {
            None
        }
    }

    fn frame_stage(&mut self, lesson: &mut LessonRun, stage: ViewRect) {
        let size = (stage.w, stage.h);
        let level = stage_level(&stage);
        lesson.camera.set_lowest(level);
        if lesson.stage == Some(stage) {
            return;
        }
        let mut wanted = Camera::at(level as f32, SCENE_CENTER);
        wanted.hold(LESSON_SIZE, size);
        if lesson.stage.is_none() {
            wanted.set_lowest(level);
            lesson.camera = wanted;
        } else {
            lesson.camera.glide_to(wanted.center, level);
        }
        lesson.stage = Some(stage);
    }

    fn steer_lesson(
        &mut self,
        lesson: &mut LessonRun,
        input: &FrameInput,
        stage: ViewRect,
        dt: f32,
    ) {
        let size = (stage.w, stage.h);
        let point = (
            input.mouse.0 - stage.x as f32,
            input.mouse.1 - stage.y as f32,
        );
        let mut key_pan = (0.0, 0.0);
        let mut wheel = 0.0;
        let mut pinch = None;
        for command in commands(input, !stage.contains(input.mouse)) {
            match command {
                Command::Zoom(amount) => wheel = amount,
                Command::Pinch(ratio) => pinch = Some(ratio),
                Command::PanScreen(dx, dy) => lesson.camera.pan_screen((dx, dy)),
                Command::PanCells(dx, dy) => {
                    key_pan.0 += dx / ARROW_PAN_CELLS;
                    key_pan.1 += dy / ARROW_PAN_CELLS;
                }
                Command::ToggleStats => self.toggle_stats(),
                _ => {}
            }
        }
        let wheel_steps = self.wheel_steps(wheel, dt);
        if wheel_steps != 0 {
            lesson.camera.zoom_by(wheel_steps, point, size);
        }
        if let Some(ratio) = pinch {
            lesson.camera.pinch(ratio, point, size);
        }
        let key_move = self.key_pan.advance(key_pan, dt);
        if key_move != (0.0, 0.0) {
            lesson.camera.pan_cells(key_move);
        }
    }

    fn draw_in_lesson(
        &mut self,
        lesson: &mut LessonRun,
        input: &FrameInput,
        cell: (i32, i32),
        inside: bool,
    ) {
        lesson.brush.set_radius(lesson.size.radius());
        lesson.brush.set_explosion_radius(lesson.size.blast());
        if input.left_down && !(inside && lesson.drawable()) {
            lesson.brush.interrupt();
            return;
        }
        let Some(stroke) = lesson
            .brush
            .stroke(cell, input.left_down, input.left_pressed)
        else {
            return;
        };
        let changed = match stroke {
            Stroke::Line {
                from,
                to,
                radius,
                mat,
            } => {
                let painted = lesson.workshop.paint(from, to, radius, mat) > 0;
                lesson.drawn |= painted;
                painted
            }
            Stroke::Explode { at, radius } => {
                let dug = lesson.workshop.blast(at, radius) > 0;
                lesson.blasted |= dug;
                dug
            }
        };
        if changed {
            self.play_stroke_sound(stroke, input.left_pressed);
        }
    }

    fn follow_lesson(&mut self, lesson: &mut LessonRun, ticks: u32) -> Option<ScreenEvent> {
        if open_task(&mut lesson.brush, &lesson.workshop, &mut lesson.step) {
            lesson.flash = STEP_FLASH_SECONDS;
            lesson.hint_open = false;
            let finished = lesson.workshop.is_finished();
            if finished {
                self.settings.tutorial.finish_lesson(lesson.element);
                self.save_settings();
            }
            if let Some(audio) = &self.audio {
                audio.play(if finished { Sfx::Victory } else { Sfx::Pickup });
            }
        }
        if lesson.free || !lesson.workshop.is_finished() || lesson.reported {
            return None;
        }
        lesson.ended = lesson.ended.saturating_add(ticks);
        lesson.reported = lesson.ended >= LESSON_OVER_TICKS;
        lesson.reported.then_some(ScreenEvent::LessonOver)
    }

    fn lesson_image(
        &mut self,
        lesson: &mut LessonRun,
        (screen, tools): (LessonScreen, LessonTools),
        safe: &SafeScreen,
        (input, cell): (&FrameInput, (i32, i32)),
        dt: f32,
    ) -> LessonImage {
        let metrics = MenuMetrics {
            scale: safe.scale,
            coarse: self.coarse,
        };
        let ending = matches!(self.screen, Screen::LessonEnd(_));
        let scale = safe.scale;
        let stage = screen.bar.stage;
        let touch = self.touch.shown();
        let tool = lesson.brush.tool;
        let learned = if tool == Tool::Explode {
            lesson.blasted
        } else {
            lesson.drawn
        };
        let wanted = if ending || learned || !lesson.drawable() {
            Vec::new()
        } else {
            let device = if touch { Device::Touch } else { lesson.device };
            let caps = match device {
                Device::Touch => vec![Cap::Icon(Icon::Pointer)],
                Device::Keyboard => vec![Cap::Icon(Icon::MouseLeft)],
                Device::Gamepad => {
                    let controls = Controls {
                        device,
                        keys: &self.settings.bindings,
                        names: &self.key_names,
                        pad: &self.settings.gamepad,
                    };
                    controls
                        .hint(sf_game::tutorial::Tip::Fire, WeaponKind::Rocket)
                        .caps
                }
            };
            vec![Hint {
                caps,
                label: lesson_hint(tool, device),
            }]
        };
        let fade_dt = if self.settings.graphics.animations {
            dt
        } else {
            INSTANT_SECONDS
        };
        let (shown, alpha) = lesson.fade.update(wanted, fade_dt);
        let hints = shown.to_vec();
        let drawing = world_rect(&lesson.camera, &stage);
        let inset = HINT_MARGIN * scale + border(scale);
        let zone = hint_zone(&stage, &drawing, inset);
        let sizes: Vec<ChipSize> = {
            let measure = |line: &str| self.ui.text_width(line, scale);
            let text = self.ui.text_metrics(scale, &measure);
            hints
                .iter()
                .map(|hint| {
                    let single = chip_size(hint, None, &text);
                    if single.width(scale) > zone.w {
                        wrapped_size(hint, zone.w, &text)
                    } else {
                        single
                    }
                })
                .collect()
        };
        let cursor =
            (!ending && !touch && stage.contains(input.mouse) && lesson.drawable()).then(|| {
                let radius = if tool == Tool::Explode {
                    lesson.size.blast()
                } else {
                    lesson.size.radius()
                };
                let size = (stage.w, stage.h);
                let from = lesson
                    .camera
                    .cell_to_screen((cell.0 - radius, cell.1 - radius), size);
                let to = lesson
                    .camera
                    .cell_to_screen((cell.0 + radius + 1, cell.1 + radius + 1), size);
                let square = ViewRect {
                    x: stage.x + from.0,
                    y: stage.y + from.1,
                    w: to.0 - from.0,
                    h: to.1 - from.1,
                };
                (
                    square,
                    lesson.workshop.brush_area().contains(cell.0, cell.1),
                )
            });
        let end = ending.then(|| {
            let content = lesson_end_content(self.settings.tutorial.lessons_done(), lesson.element);
            (
                self.ui.fitted_end_card(&safe.area, &metrics, &content),
                content,
            )
        });
        let bar = BarView {
            palette: shown_task(&lesson.workshop, lesson.free)
                .map_or_else(|| lesson.workshop.palette(), |task| task.palette),
            erase: tools.erase,
            blast: tools.blast,
            tool,
            size: lesson.size,
        };
        let marks = if ending {
            Vec::new()
        } else {
            lesson.workshop.marks()
        };
        let zones: Vec<ViewRect> = marks
            .iter()
            .map(|mark| {
                mark_rect(&lesson.camera, (stage.w, stage.h), mark.area, 0)
                    .shifted(stage.x, stage.y)
            })
            .collect();
        let top = zone.y + inset;
        LessonImage {
            hint_cap: None,
            marks,
            screen,
            bar,
            chips: hint_place(hint_chips(&zone, scale, &sizes), top, &zones),
            hints,
            alpha,
            cursor,
            end,
        }
    }

    fn draw_lesson(
        &mut self,
        lesson: &mut LessonRun,
        image: &LessonImage,
        look: Look,
        scale: i32,
    ) -> Option<ScreenEvent> {
        let screen = screen_size(&self.rl);
        let ending = image.end.is_some();
        let LessonScreen { panel, bubble, bar } = &image.screen;
        let covered = covered_by(panel.frame, bubble.as_ref());
        let stage = bar.stage;
        let view = PanelView {
            hint_open: bubble.is_some(),
            hint_cap: image.hint_cap.as_ref(),
            ..panel_view(lesson, panel.title.is_some())
        };
        let world = world_rect(&lesson.camera, &stage);
        let visible = visible_part((world.x, world.y, world.w, world.h), &stage);
        let lines = self.settings.graphics.show_stats.then(|| {
            overlay_lines(
                self.stats.fps(),
                self.stats.sim_ms(),
                lesson.workshop.world().active_chunks(),
                lesson.census.counts(),
            )
        });
        let colors = theme();
        lesson.grid.render(
            &mut self.rl,
            &self.thread,
            &lesson.camera,
            &stage,
            look.sky(),
        );
        let veil = self.veil();
        let animated = self.settings.graphics.animations;
        let mut d = self.rl.begin_drawing(&self.thread);
        self.ui.update_text_size(&mut d, scale);
        d.clear_background(color(colors.background));
        if let Some((x, y, w, h)) = visible {
            {
                let mut clipped = d.begin_scissor_mode(x, y, w, h);
                lesson.grid.draw(&mut clipped, &lesson.camera, &stage);
            }
            let around = ViewRect { x, y, w, h };
            self.ui
                .frame_of(&mut d, &around, border(scale), colors.text_dim);
        }
        {
            let mut clipped = d.begin_scissor_mode(stage.x, stage.y, stage.w, stage.h);
            if let Some((square, within)) = image.cursor {
                let tint = if within { colors.text } else { colors.text_dim };
                self.ui.draw_corners(&mut clipped, &square, scale, tint);
            }
            self.ui.draw_marks(
                &mut clipped,
                &MarkView {
                    marks: &image.marks,
                    labels: &[],
                    arrows: &[],
                    spots: &[],
                    camera: &lesson.camera,
                    screen: (stage.w, stage.h),
                    origin: (stage.x, stage.y),
                    area: stage,
                    panel: covered,
                    clock: lesson.clock,
                    animated,
                    scale,
                },
            );
        }
        let mut asked = None;
        let mut pressed = None;
        if !ending {
            asked = self
                .ui
                .draw_mission_panel(&mut d, panel, &view, &self.battle, scale);
            if let Some(bubble) = bubble {
                self.ui.draw_hint_bubble(&mut d, bubble, scale);
            }
            pressed = self.ui.draw_lesson_bar(&mut d, bar, &image.bar, scale);
        }
        self.ui
            .draw_hints(&mut d, &image.hints, &image.chips, image.alpha, scale);
        if let Some(lines) = &lines {
            self.ui
                .draw_overlay(&mut d, (stage.x, stage.y), scale, lines);
        }
        let chosen = image.end.as_ref().and_then(|(card, content)| {
            let emblem = (Emblem::Element(lesson.element), &self.battle);
            self.ui.draw_end_card(&mut d, card, content, emblem, scale)
        });
        draw_veil(&mut d, screen, veil);
        drop(d);
        match asked {
            Some(PanelPress::Pause) => {
                self.play_click();
                return Some(ScreenEvent::Pause);
            }
            Some(PanelPress::Hint) => {
                self.play_click();
                lesson.hint_open = !lesson.hint_open;
            }
            None => {}
        }
        if let Some(action) = pressed {
            self.play_click();
            lesson.brush.lift();
            match action {
                BarAction::Select(element) => lesson.brush.tool = Tool::Paint(element),
                BarAction::Erase => lesson.brush.tool = Tool::Erase,
                BarAction::Blast => lesson.brush.tool = Tool::Explode,
                BarAction::Size => lesson.size = lesson.size.next(),
                BarAction::Restart => lesson.restart(),
            }
        }
        chosen.map(|action| {
            self.play_click();
            match action {
                EndAction::Next | EndAction::NextLevel => ScreenEvent::StartLesson(
                    self.settings.tutorial.next_lesson_after(lesson.element),
                ),
                EndAction::Replay => ScreenEvent::StartLesson(lesson.element),
                EndAction::Experiment => ScreenEvent::Experiment,
                EndAction::List => ScreenEvent::Back,
            }
        })
    }
}

fn panel_view(lesson: &LessonRun, titled: bool) -> PanelView<'static> {
    let flash = lesson.flash > 0.0;
    if lesson.free {
        let tool = lesson.brush.tool;
        let (title, _) = tool_text(tool);
        let objective = free_objective(tool, titled);
        let (icon, emblem) = match tool {
            Tool::Paint(element) => (Icon::Paintbrush, Emblem::Element(element)),
            Tool::Erase => (Icon::Eraser, Emblem::Tool(Icon::Eraser)),
            Tool::Explode => (Icon::Bomb, Emblem::Tool(Icon::Bomb)),
        };
        return PanelView {
            title,
            status: "",
            short: "",
            starred_short: false,
            stars: 0,
            objective,
            icon,
            emblem,
            progress: None,
            gauge: false,
            step: 0,
            steps: 0,
            flash,
            hint_open: false,
            hint_cap: None,
        };
    }
    let described = lesson.workshop.lesson();
    PanelView {
        title: tr(described.title),
        status: "",
        short: "",
        starred_short: false,
        stars: 0,
        objective: shown_task(&lesson.workshop, false).map_or("", |task| tr(task.text)),
        icon: Icon::Crosshair,
        emblem: Emblem::Element(lesson.element),
        progress: lesson.workshop.progress().or(Some((1, 1))),
        gauge: true,
        step: lesson.workshop.step(),
        steps: described.tasks.len(),
        flash,
        hint_open: false,
        hint_cap: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill(workshop: &mut Workshop) {
        for y in 84..100 {
            workshop.paint((40, y), (79, y), 0, Material::Dirt);
        }
    }

    #[test]
    fn a_new_task_takes_its_tool_and_waits_for_a_release() {
        let mut workshop = Workshop::new(Material::Dirt).unwrap();
        let mut brush = Brush::new();
        equip(&mut brush, &workshop);
        assert_eq!(brush.tool, Tool::Paint(Material::Dirt));
        let mut seen = 0;
        assert!(brush.stroke((45, 90), true, true).is_some());
        fill(&mut workshop);
        for _ in 0..600 {
            workshop.tick();
        }
        assert_eq!(workshop.step(), 1);
        assert!(open_task(&mut brush, &workshop, &mut seen));
        assert_eq!(brush.tool, Tool::Explode);
        assert_eq!(brush.stroke((120, 70), true, true), None);
        assert_eq!(brush.stroke((120, 70), false, false), None);
        assert!(brush.stroke((120, 70), true, true).is_some());
        assert!(!open_task(&mut brush, &workshop, &mut seen));
    }
}
