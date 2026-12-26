use super::*;
use crate::follow::{followed_projectile, is_loaded_attacker};
use crate::hints::{Controls, Device, Hint, HintFade, touch_parts};
use crate::hud::HudLayout;
use crate::mission_layout::{
    ChipSize, EndCard, HintChip, MissionPanel, PanelContent, clear_rects, end_card, hint_chips,
    hint_zone, mission_panel,
};
use crate::stage_camera::{StageCamera, StageFacts, StageMode, StageView, stage_view};
use crate::touch::{PadControl, PadLayout, PadPart, PadParts};
use crate::tutorial::{EndAction, EndContent, cast_skin, end_content, goal_icon};
use crate::ui::PanelView;
use sf_game::tutorial::{Course, Goal, Mark, Outcome, PUPIL};
use sf_game::{BotLevel, WeaponKind};

const MISSION_OVER_TICKS: u32 = 60;
const STEP_FLASH_SECONDS: f32 = 0.6;
const HIGHEST_LOWEST_LEVEL: i32 = 3;
const OUTSIDE_MARGIN_CELLS: f32 = 4.0;
const STICK_USED: f32 = 0.5;

pub(super) struct MissionRun {
    camera: StageCamera,
    mode: StageMode,
    device: Device,
    fade: HintFade,
    step: usize,
    flash: f32,
    judged: bool,
}

impl MissionRun {
    fn new(gamepad: bool) -> MissionRun {
        MissionRun {
            camera: StageCamera::default(),
            mode: StageMode::Stage,
            device: if gamepad {
                Device::Gamepad
            } else {
                Device::Keyboard
            },
            fade: HintFade::default(),
            step: 0,
            flash: STEP_FLASH_SECONDS,
            judged: false,
        }
    }
}

pub(super) struct MissionScene {
    pub panel: MissionPanel,
    pub safe: SafeScreen,
    pub hud: HudLayout,
    pub view: StageView,
    hints: Vec<Hint>,
    zone: ViewRect,
    wrap: bool,
}

pub(super) struct CameraSigns {
    pub by_hand: bool,
    pub recenter: bool,
}

pub(super) struct MissionFrame {
    weapon: WeaponKind,
    title: &'static str,
    objective: &'static str,
    icon: Icon,
    progress: Option<(u32, u32)>,
    gauge: bool,
    step: usize,
    steps: usize,
    flash: bool,
    panel: MissionPanel,
    pub marks: Vec<Mark>,
    hints: Vec<Hint>,
    chips: Vec<HintChip>,
    alpha: f32,
    end: Option<(EndCard, EndContent)>,
    pub beacons: PadParts,
}

fn mission_parts(allowed: PadParts) -> PadParts {
    allowed
        .without(PadPart::Button(PadControl::Triangle))
        .without(PadPart::Button(PadControl::Chat))
}

pub(super) fn mission_pad(pad: &mut PadLayout) {
    pad.shown = mission_parts(pad.shown);
    pad.idle = mission_parts(pad.idle);
}

fn shot_outside(game: &Game, camera: &Camera, screen: (i32, i32)) -> bool {
    if game.flyovers().iter().any(is_loaded_attacker) || transport_in_view(game) {
        return true;
    }
    followed_projectile(game).is_some_and(|(x, y)| {
        let at = camera.cell_to_screen((x as i32, y as i32), screen);
        let margin = (OUTSIDE_MARGIN_CELLS * camera.zoom) as i32;
        let beyond = |point: i32, length: i32| point < margin || point >= length - margin;
        beyond(at.0, screen.0) || beyond(at.1, screen.1)
    })
}

fn current_step(course: &Course) -> usize {
    course.step().min(course.mission().steps.len() - 1)
}

impl App {
    pub(super) fn start_mission(&mut self, weapon: WeaponKind) {
        self.key_names = read_layout(&self.rl);
        let course = Box::new(Course::new(weapon));
        let actors = 1..course.game().units().len() as u8;
        let seats = std::iter::once(Seat::Human)
            .chain(actors.clone().map(|_| Seat::Bot(BotLevel::Moyen)))
            .collect();
        let skins = std::iter::once(Skin::from_code(self.settings.skins.seats[0]))
            .chain(
                actors
                    .filter_map(|player| course.role(player))
                    .map(cast_skin),
            )
            .collect();
        let settings = course.game().settings().clone();
        let source = MatchSource::Course(course);
        self.new_run(seats, skins, settings, None, Some(source), 0);
        let Some(mut run) = self.run.take() else {
            return;
        };
        let screen = screen_size(&self.rl);
        self.touch
            .settle(self.settings.touch.controls, self.rl.get_time());
        run.mission = Some(MissionRun::new(self.pad_state.connected));
        run.enter_battle(screen);
        run.controls.lock_menu(true);
        if let Some(scene) = self.mission_scene(&run, screen) {
            run.camera = Camera::at(scene.view.level as f32, scene.view.center);
            let bounded = run.settings.sea_margin() > 0;
            keep_in_view(&mut run.camera, run.settings.grid_size(), screen, bounded);
            run.follow.restart_from(run.camera.center);
        }
        self.run = Some(run);
    }

    pub(super) fn mission_scene(&self, run: &MatchRun, screen: (i32, i32)) -> Option<MissionScene> {
        let mission = run.mission.as_ref()?;
        let course = run.source.as_ref()?.course()?;
        let scale = ui_scale(screen, self.coarse);
        let base = SafeScreen::new(screen, self.insets, scale);
        let steps = course.mission().steps;
        let touch = self.touch.shown();
        let panel = mission_panel(
            &base,
            PanelContent {
                widest_objective: steps
                    .iter()
                    .map(|step| self.ui.text_width(step.text, scale))
                    .max()
                    .unwrap_or(0),
                title_width: self.ui.text_width(course.mission().title, scale),
                steps: steps.len(),
                measured: steps
                    .iter()
                    .any(|step| matches!(step.goal, Goal::Destroy | Goal::AtLeast(..))),
                pausable: !touch,
            },
        );
        let bottom = panel.frame.y + panel.frame.h;
        let safe = base.under_panel(bottom);
        let empty = ViewRect {
            x: 0,
            y: 0,
            w: 0,
            h: 0,
        };
        let mut hud = safe.hud();
        hud.top_bar = panel.frame;
        hud.weapon_card = empty;
        hud.weapon_menu = empty;
        let pad = touch.then(|| {
            let mut pad = safe.pad();
            pad.shown = mission_parts(pad_parts(self.settings.touch.controls));
            pad
        });
        let device = if touch { Device::Touch } else { mission.device };
        let controls = Controls {
            device,
            keys: &self.settings.bindings,
            names: &self.key_names,
            pad: &self.settings.gamepad,
        };
        let weapon = course.game().selected_weapon();
        let tips = steps[current_step(course)].tips;
        let every: Vec<Hint> = tips.iter().map(|tip| controls.hint(*tip, weapon)).collect();
        let mut sizes: Vec<ChipSize> = every
            .iter()
            .map(|hint| self.ui.chip_size(hint, scale, None))
            .collect();
        let widest = sizes
            .iter()
            .map(|size| size.width(scale))
            .max()
            .unwrap_or(0);
        let zone = hint_zone(&safe, pad.as_ref(), widest);
        let wrap = widest > zone.w;
        if wrap {
            sizes = every
                .iter()
                .map(|hint| self.wrapped_size(hint, scale, zone.w))
                .collect();
        }
        let band = hint_chips(&zone, scale, &sizes)
            .iter()
            .map(|chip| chip.frame.y)
            .min()
            .unwrap_or(zone.y + zone.h);
        let clear = clear_rects(&safe, pad.as_ref(), bottom, band);
        let center = course.pupil().center();
        let view = stage_view(
            course.stage(),
            (center.x as f32, center.y as f32),
            screen,
            &clear,
            scale.min(HIGHEST_LOWEST_LEVEL),
        );
        let hints = course
            .tips()
            .into_iter()
            .map(|tip| controls.hint(tip, weapon))
            .collect();
        Some(MissionScene {
            panel,
            safe,
            hud,
            view,
            hints,
            zone,
            wrap,
        })
    }

    fn wrapped_size(&self, hint: &Hint, scale: i32, width: i32) -> ChipSize {
        let single = self.ui.chip_size(hint, scale, None);
        let room = width - (single.width(scale) - single.label.0);
        self.ui.chip_size(hint, scale, Some(room.max(1)))
    }

    pub(super) fn note_device(&mut self, run: &mut MatchRun) {
        let Some(mission) = run.mission.as_mut() else {
            return;
        };
        let stick = self.pad_state.stick;
        if any_key_used(&self.rl)
            || self
                .rl
                .is_mouse_button_pressed(MouseButton::MOUSE_BUTTON_LEFT)
        {
            mission.device = Device::Keyboard;
        } else if !self.pad_state.down.is_empty()
            || !self.pad_state.pressed.is_empty()
            || stick.0.hypot(stick.1) > STICK_USED
        {
            mission.device = Device::Gamepad;
        }
    }

    pub(super) fn stage_mode(
        run: &mut MatchRun,
        screen: (i32, i32),
        signs: CameraSigns,
    ) -> Option<StageMode> {
        let mission = run.mission.as_mut()?;
        let course = run.source.as_ref()?.course()?;
        let game = course.game();
        let mode = mission.camera.update(StageFacts {
            step: current_step(course),
            own_turn: game.active_player() == Some(PUPIL),
            by_hand: signs.by_hand,
            recenter: signs.recenter,
            shot: shot_in_flight(game) || transport_in_view(game),
            shot_outside: shot_outside(game, &run.camera, screen),
        });
        if mode == StageMode::Stage && mission.mode != StageMode::Stage {
            run.follow.restart_from(run.camera.center);
        }
        mission.mode = mode;
        Some(mode)
    }

    pub(super) fn follow_mission(&mut self, run: &mut MatchRun, dt: f32) -> Option<ScreenEvent> {
        let mission = run.mission.as_mut()?;
        let course = run.source.as_ref()?.course()?;
        mission.flash = (mission.flash - dt).max(0.0);
        if course.step() != mission.step {
            mission.step = course.step();
            mission.flash = STEP_FLASH_SECONDS;
            if course.outcome().is_none()
                && let Some(audio) = &self.audio
            {
                audio.play(Sfx::Pickup);
            }
        }
        if !mission.judged
            && let Some(outcome) = course.outcome()
        {
            mission.judged = true;
            let won = outcome == Outcome::Won;
            if let Some(audio) = &self.audio {
                audio.play(if won { Sfx::Victory } else { Sfx::Defeat });
            }
            if won {
                self.settings.tutorial.finish(course.mission().weapon);
                self.save_settings();
            }
        }
        let over =
            matches!(self.screen, Screen::Mission(_)) && course.ended_ticks() >= MISSION_OVER_TICKS;
        over.then_some(ScreenEvent::MissionOver)
    }

    pub(super) fn mission_frame(
        &mut self,
        run: &mut MatchRun,
        scene: &MissionScene,
        dt: f32,
    ) -> Option<MissionFrame> {
        let ending = matches!(self.screen, Screen::MissionEnd(_));
        let mission = run.mission.as_mut()?;
        let course = run.source.as_ref()?.course()?;
        let scale = scene.safe.scale;
        let wanted = if ending {
            Vec::new()
        } else {
            scene.hints.clone()
        };
        let beacons = touch_parts(&if ending { Vec::new() } else { course.tips() });
        let fade_dt = if self.settings.graphics.animations {
            dt
        } else {
            INSTANT_SECONDS
        };
        let (shown, alpha) = mission.fade.update(wanted, fade_dt);
        let hints = shown.to_vec();
        let sizes: Vec<ChipSize> = hints
            .iter()
            .map(|hint| {
                if scene.wrap {
                    self.wrapped_size(hint, scale, scene.zone.w)
                } else {
                    self.ui.chip_size(hint, scale, None)
                }
            })
            .collect();
        let steps = course.mission().steps;
        let step = &steps[current_step(course)];
        let weapon = course.mission().weapon;
        let end = ending.then(|| course.outcome()).flatten().map(|outcome| {
            let metrics = MenuMetrics {
                scale,
                coarse: self.coarse,
            };
            let content = end_content(
                outcome,
                self.settings.tutorial.done(),
                course.mission().title,
            );
            (end_card(&scene.safe.area, &metrics), content)
        });
        Some(MissionFrame {
            weapon,
            title: course.mission().title,
            objective: step.text,
            icon: goal_icon(step),
            progress: course.progress(),
            gauge: matches!(step.goal, Goal::AtLeast(..)),
            step: course.step(),
            steps: steps.len(),
            flash: mission.flash > 0.0,
            panel: scene.panel.clone(),
            marks: if ending { Vec::new() } else { course.marks() },
            chips: hint_chips(&scene.zone, scale, &sizes),
            hints,
            alpha,
            end,
            beacons,
        })
    }

    pub(super) fn follow_end_card(&mut self, run: &MatchRun, action: EndAction) -> ScreenEvent {
        self.play_click();
        let weapon = run
            .source
            .as_ref()
            .and_then(MatchSource::course)
            .map_or(WeaponKind::Rocket, |course| course.mission().weapon);
        match action {
            EndAction::Next => ScreenEvent::StartMission(self.settings.tutorial.next_after(weapon)),
            EndAction::Replay => ScreenEvent::StartMission(weapon),
            EndAction::Missions => ScreenEvent::Back,
        }
    }
}

impl MissionFrame {
    pub(super) fn draw_overlay(
        &self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        battle: &BattleView,
        scale: i32,
    ) -> bool {
        let view = PanelView {
            title: self.title,
            objective: self.objective,
            icon: self.icon,
            weapon: self.weapon,
            progress: self.progress,
            gauge: self.gauge,
            step: self.step,
            steps: self.steps,
            flash: self.flash,
            pausable: self.end.is_none(),
        };
        let paused = ui.draw_mission_panel(d, &self.panel, &view, battle, scale);
        ui.draw_hints(d, &self.hints, &self.chips, self.alpha, scale);
        paused
    }

    pub(super) fn draw_end(
        &self,
        d: &mut impl RaylibDraw,
        ui: &mut UiResources,
        battle: &BattleView,
        scale: i32,
    ) -> Option<EndAction> {
        let (card, content) = self.end.as_ref()?;
        ui.draw_end_card(d, card, content, (self.weapon, battle), scale)
    }
}
