use super::*;
use crate::aim_readout::{AimReadout, Readout};
use crate::follow::{followed_projectile, is_loaded_attacker};
use crate::hint_bulb::{HintBubble, Hinting, hint_cap, hint_toggled};
use crate::hints::{
    Cap, Controls, Device, Hint, HintFade, hatch_action, hints_in_view, touch_parts,
};
use crate::hud::HudLayout;
use crate::input::Key;
use crate::mission_framing::{
    LessonZone, current_step, keep_weapon_button_for_sights, lesson_chips, lesson_hints,
    mission_framing, mission_layout, mission_offers_weapons,
};
use crate::mission_layout::{EndCard, HintChip, MissionPanel, Sentence, WindBox, shadowed, union};
use crate::pad_clearance::HeldShift;
use crate::stage_camera::{StageCamera, StageFacts, StageMode, StageView};
use crate::touch::{PadLayout, PadParts};
use crate::tutorial::{
    Emblem, EndAction, EndContent, cast_skin, end_content, goal_icon, limit_text, lit_stars,
    mission_status, short_limit_text, short_status,
};
use crate::ui::{PanelPress, PanelView};
use sf_game::tutorial::{Course, Goal, Level, MAX_STARS, Mark, MarkKind, Outcome, PUPIL, Subject};
use sf_game::{BotLevel, WeaponKind};
use sf_lang::tr;

const MISSION_OVER_TICKS: u32 = 60;
const STEP_FLASH_SECONDS: f32 = 0.6;
const OUTSIDE_MARGIN_CELLS: f32 = 4.0;
const STICK_USED: f32 = 0.5;
const LIMIT_SECONDS: f32 = 4.0;

pub(super) struct MissionRun {
    camera: StageCamera,
    mode: StageMode,
    device: Device,
    fade: HintFade,
    step: usize,
    flash: f32,
    judged: bool,
    stars: u8,
    limit_left: f32,
    ending: f32,
    lit: u8,
    hint_open: bool,
    held: Option<HeldShift>,
    pub(super) aim: AimReadout,
}

impl MissionRun {
    pub(super) fn readout(&self, tick: u64) -> Option<Readout> {
        self.aim.shown(tick)
    }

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
            stars: MAX_STARS,
            limit_left: LIMIT_SECONDS,
            ending: 0.0,
            lit: 0,
            hint_open: false,
            aim: AimReadout::default(),
            held: None,
        }
    }
}

pub(super) struct MissionScene {
    pub panel: MissionPanel,
    wind: Option<WindBox>,
    pub safe: SafeScreen,
    pub hud: HudLayout,
    pub view: StageView,
    hints: Vec<Hint>,
    zone: LessonZone,
    one_row: bool,
    bubble: Option<HintBubble>,
    hint_cap: Option<Cap>,
}

pub(super) struct CameraSigns {
    pub by_hand: bool,
    pub recenter: bool,
}

pub(super) struct MissionFrame {
    emblem: Emblem,
    title: &'static str,
    status: String,
    short: String,
    starred_short: bool,
    stars: u8,
    objective: &'static str,
    icon: Icon,
    progress: Option<(u32, u32)>,
    gauge: bool,
    step: usize,
    steps: usize,
    flash: bool,
    panel: MissionPanel,
    bubble: Option<HintBubble>,
    hint_cap: Option<Cap>,
    wind: Option<(WindBox, f32)>,
    pub covered: ViewRect,
    pub marks: Vec<Mark>,
    pub targets: Vec<IRect>,
    pub works: Vec<IRect>,
    hints: Vec<Hint>,
    said: Option<Sentence>,
    pub chips: Vec<HintChip>,
    alpha: f32,
    end: Option<(EndCard, EndContent)>,
    pub beacons: PadParts,
}

pub(super) fn mission_pad(pad: &mut PadLayout, source: Option<&MatchSource>) {
    let mission = source.and_then(MatchSource::course).map(Course::mission);
    mission_layout(pad, mission.is_some_and(mission_offers_weapons));
    keep_weapon_button_for_sights(pad, mission.is_some_and(|mission| mission.swaps_weapons()));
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

impl App {
    pub(super) fn start_mission(&mut self, subject: Subject, level: Level) {
        self.key_names = read_layout(&self.rl);
        self.defeats.enter(subject, level);
        let course = Box::new(Course::new(subject, level));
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
        self.tutorial_target = Some(Entry::Subject(subject));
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
        if let Some(scene) = self.mission_scene(&mut run, screen) {
            run.camera = Camera::at(scene.view.level as f32, scene.view.center);
            let bounded = run.settings.sea_margin() > 0;
            let grid = scene.view.reach(run.settings.grid_size(), run.camera.zoom);
            keep_in_view(&mut run.camera, grid, screen, bounded);
            run.follow.restart_from(run.camera.center);
        }
        self.run = Some(run);
    }

    pub(super) fn mission_scene(
        &self,
        run: &mut MatchRun,
        screen: (i32, i32),
    ) -> Option<MissionScene> {
        let mission = run.mission.as_mut()?;
        let course = run.source.as_ref()?.course()?;
        let scale = mission_scale(screen, self.coarse);
        let base = SafeScreen::new(screen, self.insets, scale)
            .with_world_scale(ui_scale(screen, self.coarse));
        let touch = self
            .touch
            .shown()
            .then(|| pad_parts(self.settings.touch.controls));
        let device = if touch.is_some() {
            Device::Touch
        } else {
            mission.device
        };
        let controls = Controls {
            device,
            keys: &self.settings.bindings,
            names: &self.key_names,
            pad: &self.settings.gamepad,
        };
        let measure = |line: &str| self.ui.text_width(line, scale);
        let text = self.ui.text_metrics(scale, &measure);
        let hint = course.mission().hint;
        let hinting = Hinting {
            text: if hint.is_empty() { hint } else { tr(hint) },
            open: mission.hint_open && course.outcome().is_none(),
        };
        let held = mission.held.as_ref();
        let framing = mission_framing(base, course, touch, &controls, &text, hinting, held);
        mission.held = framing.held;
        let tips = course.tips();
        let every = tips
            .iter()
            .map(|tip| controls.mission_hint(*tip, course.game()))
            .collect();
        let own_turn = course.game().active_player() == Some(PUPIL)
            && course.outcome().is_none()
            && !run.controls.menu_open()
            && !run.chat.is_open();
        let spoken = hatch_action(course.game())
            .filter(|_| touch.is_some() && own_turn)
            .map(|hatch| {
                std::iter::once(controls.hatch_sentence(hatch))
                    .chain(controls.missile(course.game()))
                    .collect()
            })
            .unwrap_or_default();
        let hints = lesson_hints(&tips, every, spoken);
        let empty = ViewRect {
            x: 0,
            y: 0,
            w: 0,
            h: 0,
        };
        let mut hud = framing.safe.hud();
        hud.top_bar = framing.panel.frame;
        hud.weapon_card = empty;
        hud.weapon_menu = empty;
        Some(MissionScene {
            panel: framing.panel,
            wind: framing.wind,
            safe: framing.safe,
            hud,
            view: framing.view,
            hints,
            zone: framing.zone,
            one_row: framing.one_row,
            bubble: framing.bubble,
            hint_cap: hint_cap(&controls),
        })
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

    pub(super) fn toggle_hint(&self, run: &mut MatchRun, pressed: &[Key]) {
        let listening = matches!(self.screen, Screen::Mission(..)) && !run.chat.is_open();
        let toggled = hint_toggled(
            &self.settings.bindings,
            &self.settings.gamepad,
            pressed,
            &self.pad_state,
        );
        if let Some(mission) = run.mission.as_mut()
            && listening
            && toggled
        {
            mission.hint_open = !mission.hint_open;
        }
    }

    pub(super) fn press_panel_hint(run: &mut MatchRun) {
        if let Some(mission) = run.mission.as_mut() {
            mission.hint_open = !mission.hint_open;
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
        mission.limit_left = (mission.limit_left - dt).max(0.0);
        if course.outcome().is_none() && course.stars() < mission.stars {
            mission.stars = course.stars();
            mission.limit_left = LIMIT_SECONDS;
        }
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
            self.defeats
                .judge(course.mission().subject, course.level(), won);
            if let Some(audio) = &self.audio {
                audio.play(if won { Sfx::Victory } else { Sfx::Defeat });
            }
            if won {
                let subject = course.mission().subject;
                let tutorial = &mut self.settings.tutorial;
                tutorial.finish(subject, course.level(), course.stars());
                self.save_settings();
            }
        }
        let over = matches!(self.screen, Screen::Mission(..))
            && course.ended_ticks() >= MISSION_OVER_TICKS;
        over.then_some(ScreenEvent::MissionOver)
    }

    pub(super) fn mission_frame(
        &mut self,
        run: &mut MatchRun,
        scene: &MissionScene,
        dt: f32,
    ) -> Option<MissionFrame> {
        let ending = matches!(self.screen, Screen::MissionEnd(..));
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
        let hints = hints_in_view(course.game(), shown.to_vec());
        let measure = |line: &str| self.ui.text_width(line, scale);
        let text = self.ui.text_metrics(scale, &measure);
        let (said, chips) = lesson_chips(&hints, &scene.zone, scene.one_row, &text);
        let steps = course.mission().steps;
        let step = &steps[current_step(course)];
        let subject = course.mission().subject;
        let end = ending.then(|| course.outcome()).flatten().map(|outcome| {
            let metrics = MenuMetrics {
                scale: ui_scale(scene.safe.screen, self.coarse),
                coarse: self.coarse,
            };
            let progress = &self.settings.tutorial;
            let earned = match outcome {
                Outcome::Won => course.stars(),
                Outcome::Lost(_) => 0,
            };
            mission.ending += dt;
            let animated = self.settings.graphics.animations;
            let lit = lit_stars(earned, mission.ending, animated);
            if lit > mission.lit {
                mission.lit = lit;
                if let Some(audio) = &self.audio {
                    audio.play(Sfx::Pickup);
                }
            }
            let mut content = end_content(
                outcome,
                progress.levels_done(),
                progress.next_level(subject, course.level()).is_some(),
                course.mission().title,
                earned,
                course.mission().par,
            );
            content.stars = Some(lit);
            let hint = course.mission().hint;
            content.hint =
                (!content.won && self.defeats.offers_hint() && !hint.is_empty()).then(|| tr(hint));
            (
                self.ui
                    .fitted_end_card(&scene.safe.area, &metrics, &content),
                content,
            )
        });
        let marks = if ending { Vec::new() } else { course.marks() };
        let works = marks
            .iter()
            .filter(|mark| mark.kind == MarkKind::Work)
            .map(|mark| mark.area)
            .collect();
        let targets = marks
            .iter()
            .filter(|mark| mark.kind == MarkKind::Target)
            .map(|mark| mark.area)
            .collect();
        let limit = (mission.limit_left > 0.0)
            .then(|| (course.mission().par, course.stars()))
            .and_then(|(par, stars)| limit_text(par, stars).zip(short_limit_text(par, stars)));
        let starred_short = limit.is_some();
        let (status, short) = limit.unwrap_or_else(|| {
            let (level, ammo, turns) = (course.level(), course.ammo_left(), course.turns_left());
            (
                mission_status(level, ammo, turns),
                short_status(level, ammo, turns),
            )
        });
        Some(MissionFrame {
            emblem: Emblem::from(subject),
            title: tr(course.mission().title),
            status,
            short,
            starred_short,
            stars: course.stars(),
            objective: tr(step.text),
            icon: goal_icon(step),
            progress: course.progress(),
            gauge: matches!(step.goal, Goal::AtLeast(..)),
            step: course.step(),
            steps: steps.len(),
            flash: mission.flash > 0.0,
            panel: scene.panel.clone(),
            bubble: scene.bubble.clone(),
            hint_cap: scene.hint_cap.clone(),
            wind: scene.wind.map(|wind| (wind, course.game().wind() as f32)),
            covered: scene
                .wind
                .map(|wind| wind.frame)
                .into_iter()
                .chain(scene.bubble.as_ref().map(|bubble| bubble.frame))
                .fold(shadowed(scene.panel.frame, scale), |covered, rect| {
                    union(&covered, &shadowed(rect, scale))
                }),
            marks,
            targets,
            works,
            chips,
            said,
            hints,
            alpha,
            end,
            beacons,
        })
    }

    pub(super) fn follow_end_card(&mut self, run: &MatchRun, action: EndAction) -> ScreenEvent {
        self.play_click();
        let first = (Subject::Weapon(WeaponKind::Rocket), Level::Easy);
        let (subject, level) = run
            .source
            .as_ref()
            .and_then(MatchSource::course)
            .map_or(first, |course| (course.mission().subject, course.level()));
        match action {
            EndAction::NextLevel => {
                let next = self.settings.tutorial.next_level(subject, level);
                ScreenEvent::StartMission(subject, next.unwrap_or(level))
            }
            EndAction::Next => self
                .settings
                .tutorial
                .next_after(subject, level)
                .map_or(ScreenEvent::Back, |(next, step)| {
                    ScreenEvent::StartMission(next, step)
                }),
            EndAction::Replay => ScreenEvent::StartMission(subject, level),
            EndAction::List | EndAction::Experiment => ScreenEvent::Back,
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
    ) -> Option<PanelPress> {
        if self.end.is_some() {
            return None;
        }
        let view = PanelView {
            title: self.title,
            status: &self.status,
            short: &self.short,
            starred_short: self.starred_short,
            stars: self.stars,
            objective: self.objective,
            icon: self.icon,
            emblem: self.emblem,
            progress: self.progress,
            gauge: self.gauge,
            step: self.step,
            steps: self.steps,
            flash: self.flash,
            hint_open: self.bubble.is_some(),
            hint_cap: self.hint_cap.as_ref(),
        };
        let pressed = ui.draw_mission_panel(d, &self.panel, &view, battle, scale);
        if let Some((wind, strength)) = &self.wind {
            ui.draw_mission_wind(d, wind, *strength, scale);
        }
        let mut plain = 0;
        if let (Some(said), Some(hint), Some(chip)) =
            (&self.said, self.hints.first(), self.chips.first())
        {
            ui.draw_sentence(d, hint, said, chip, (self.alpha, scale));
            plain = 1;
        }
        ui.draw_hints(
            d,
            &self.hints[plain..],
            &self.chips[plain..],
            self.alpha,
            scale,
        );
        if let Some(bubble) = &self.bubble {
            ui.draw_hint_bubble(d, bubble, scale);
        }
        pressed
    }

    pub(super) fn draw_end(
        &self,
        d: &mut impl RaylibDraw,
        ui: &mut UiResources,
        battle: &BattleView,
        scale: i32,
    ) -> Option<EndAction> {
        let (card, content) = self.end.as_ref()?;
        ui.draw_end_card(d, card, content, (self.emblem, battle), scale)
    }
}
