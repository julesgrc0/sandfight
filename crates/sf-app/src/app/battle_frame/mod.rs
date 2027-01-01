use super::*;
use crate::app::mission::MissionScene;
use crate::dev::playground_view::PlaygroundLayout;
use crate::hud::HudLayout;
use crate::quick_chat::ChatMenuLayout;
use crate::safe_layout::SafeScreen;
use crate::spectator::BarLayout;
use crate::touch::PadLayout;
use crate::touch_settings::TouchControls;

mod camera;
mod effects;
mod engine_fx;
mod event_fx;
mod events;
mod hud;
mod inputs;
mod scenery;
mod ticks;
mod world;

use camera::{CameraOut, ViewGestures};
pub(in crate::app) use events::{EventMoment, EventSinks, apply_event};
use hud::{HudCtx, HudOutcome, draw_hud_layer};
use inputs::FrameInputs;
use scenery::SceneryFrame;
use world::{DrawnWorld, WorldSurface, draw_world};

pub(super) struct FrameClock {
    pub(super) frame_seconds: f32,
    pub(super) dt: f32,
    pub(super) anim_dt: f32,
    pub(super) rate: u32,
}

impl FrameClock {
    pub(super) fn world_dt(&self) -> f32 {
        self.dt * self.rate as f32
    }

    pub(super) fn follow_dt(&self) -> f32 {
        self.anim_dt * self.rate as f32
    }
}

pub(super) struct FramePlan {
    pub(super) screen: (i32, i32),
    pub(super) scale: i32,
    pub(super) viewport: ViewRect,
    pub(super) safe: SafeScreen,
    pub(super) hud: HudLayout,
    pub(super) bar: BarLayout,
    pub(super) pad: PadLayout,
    pub(super) pad_covers: Vec<ViewRect>,
    pub(super) blocked: Option<ViewRect>,
    pub(super) chat_layout: ChatMenuLayout,
    pub(super) playground_layout: Option<PlaygroundLayout>,
    pub(super) ending: bool,
    pub(super) watching: bool,
    pub(super) speed_offered: bool,
    pub(super) scene: Option<MissionScene>,
}

#[cfg(all(target_os = "emscripten", any(debug_assertions, feature = "profile")))]
fn report_scene(run: &MatchRun, camera: &Camera, viewport: &ViewRect) {
    let Some(MatchSource::Local(local)) = run.source.as_ref() else {
        return;
    };
    let Some(state) = local.scene_state() else {
        return;
    };
    let focus = (state.focus.x, state.focus.y);
    let at = camera.cell_to_screen(focus, (viewport.w, viewport.h));
    crate::web::publish_scene(&state, (at.0 + viewport.x, at.1 + viewport.y));
}

#[cfg(all(
    not(target_os = "emscripten"),
    any(debug_assertions, feature = "profile")
))]
fn report_scene(_run: &MatchRun, _camera: &Camera, _viewport: &ViewRect) {}

impl App {
    fn buzz(&mut self, run: &mut MatchRun, watching: bool, rate: u32) {
        let hearing = Hearing {
            enabled: self.settings.vibration,
            pad_shown: self.settings.touch.controls != TouchControls::Never && self.touch.shown(),
            watching,
            hurried: rate > 1,
        };
        if let Some(buzz) = run.haptics.emit(self.rl.get_time(), hearing.allows()) {
            platform::vibrate(buzz);
        }
    }

    pub(super) fn battle_frame(&mut self, run: &mut MatchRun) -> Option<ScreenEvent> {
        let mut part = sf_profile::phase(Name::Inputs);
        let inputs = match self.read_inputs(run)? {
            Ok(inputs) => inputs,
            Err(event) => {
                self.buzz(run, watching_now(run), 1);
                return Some(event);
            }
        };
        let plan = &inputs.plan;
        part.next(Name::Ticks);
        let mut ticked = self.run_ticks(run, &inputs)?;
        self.buzz(run, plan.watching, inputs.clock.rate);
        part.next(Name::Effects);
        let effects = self.advance_effects(run, &inputs)?;
        part.next(Name::Camera);
        let camera = self.move_camera(run, &inputs, ticked.rewound, ticked.outcome.take())?;
        part.next(Name::Terrain);
        let terrain = self.prepare_terrain(run, effects.dirty, inputs.clock.dt)?;
        part.next(Name::Scenery);
        let sky = self.stage_scenery(
            run,
            &SceneryFrame {
                inputs: &inputs,
                terrain: &terrain,
                camera: &camera,
                blasts: &ticked.blasts,
                sim_ms: ticked.sim_ms(),
            },
        )?;
        part.next(Name::WorldDraw);
        let veil = self.veil();
        let notice = if sf_profile::ENABLED {
            self.live_notice()
        } else {
            None
        };
        let DrawnWorld {
            mut raw,
            local_turn,
            future,
        } = draw_world(
            WorldSurface {
                rl: &mut self.rl,
                thread: &self.thread,
                time_screen: &mut self.time_screen,
                sharp_shader: &mut self.sharp_shader,
                battle: &self.battle,
                ui: &self.ui,
                scenery_view: &self.scenery_view,
            },
            run,
            &inputs,
            &camera,
            sky,
            &effects.chat_bubbles,
        )?;
        let mut d = CountingDraw::new(&mut raw);
        draw_stats::report();
        let source = run.source.as_ref()?;
        part.next(Name::Hud);
        let mut hud_ctx = HudCtx {
            ui: &mut self.ui,
            battle: &self.battle,
            touch: &self.touch,
            settings: &self.settings,
            key_names: &self.key_names,
            stats: &self.stats,
            playground: self.playground.as_mut(),
            #[cfg(any(debug_assertions, feature = "profile"))]
            simulated: &mut self.simulated,
            gamepad_connected: self.pad_state.connected,
            #[cfg(any(debug_assertions, feature = "profile"))]
            record_idle: self.record.is_none(),
            plan,
            run: &*run,
            source,
            game: source.game()?,
            camera: &camera.view_camera,
            mission: camera.mission.as_ref(),
            local_turn,
            future,
            dirty_overlay: &effects.dirty_overlay,
            feed_lines: &effects.feed_lines,
            feed_rise: effects.feed_rise,
            late_frames: effects.late_frames.as_ref(),
            notice,
            mouse: inputs.mouse,
            mouse_down: inputs.mouse_down,
            veil,
        };
        let HudOutcome {
            pause_clicked,
            hint_clicked,
            end_action,
        } = draw_hud_layer(&mut d, &mut hud_ctx);
        part.next(Name::Batches);
        if sf_profile::ENABLED {
            drop(raw.begin_scissor_mode(0, 0, plan.screen.0, plan.screen.1));
        }
        part.next(END_OF_IMAGE);
        drop(raw);
        self.close_gestures(ticked.ran);
        #[cfg(any(debug_assertions, feature = "profile"))]
        report_scene(run, &camera.view_camera, &plan.viewport);
        let mut outcome = camera.outcome;
        if hint_clicked {
            self.play_click();
            run.controls.forget_taps();
            Self::press_panel_hint(run);
        }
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
