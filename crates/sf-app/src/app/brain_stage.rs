use super::*;
use crate::app::battle_frame::{EventMoment, EventSinks, apply_event};
use crate::dev::brain_layout::{Panels, brain_layout, trial_layout};
use crate::dev::brain_trial::BrainTrial;
use crate::interp::Motion;
use sf_game::MapSize;

pub(super) struct TrialStage {
    grid: GridView,
    camera: Camera,
    view: ViewRect,
    look: Look,
    effects: Effects,
    tracker: UnitTracker,
    particles: Particles,
    ripples: Ripples,
    reactions: Reactions,
    marks: PowerMarks,
    seconds: f32,
    banner: Option<(Season, f32)>,
    round_summary: Option<(u32, Option<u8>)>,
    winner: Option<u8>,
    blasts: Vec<(f32, f32)>,
}

fn trial_camera(view: ViewRect) -> Camera {
    let (width, height) = MapSize::Small.dimensions();
    let zoom = (view.w as f32 / width as f32).min(view.h as f32 / height as f32);
    Camera::at(zoom, (width as f32 / 2.0, height as f32 / 2.0))
}

impl App {
    pub(super) fn stage_trial(&mut self, screen: (i32, i32), scale: i32, locked: bool) {
        let Some(trial) = self.dev.trial.as_mut() else {
            self.trial_stage = None;
            return;
        };
        if let Some(brains) = self.dev.brains.as_ref().and_then(|editor| editor.brains()) {
            trial.set_brains(brains);
        }
        let dt = self.rl.get_frame_time();
        if !locked {
            let rl = &self.rl;
            trial.advance(dt, &mut || rl.get_time());
        }
        let panels = Panels {
            trial: true,
            duel: self.dev.duel.is_some(),
        };
        let text = self.ui.text_size(scale);
        let Some(band) = brain_layout(screen, scale, text, panels).trial else {
            return;
        };
        let view = trial_layout(band, scale, text).view;
        let view = ViewRect {
            x: view.x,
            y: view.y,
            w: view.w,
            h: view.h,
        };
        let camera = trial_camera(view);
        let fresh = trial.take_fresh();
        let stage = match self.trial_stage.take() {
            Some(stage) if !fresh => stage,
            _ => TrialStage {
                grid: GridView::new(
                    &mut self.rl,
                    &self.thread,
                    MapSize::Small.dimensions(),
                    camera.target_size((view.w, view.h)),
                ),
                camera,
                view,
                look: Look::resolve(trial.game().season(), self.launch_theme),
                effects: Effects::new(),
                tracker: UnitTracker::new(),
                particles: Particles::default(),
                ripples: Ripples::new(),
                reactions: Reactions::new(0),
                marks: PowerMarks::default(),
                seconds: 0.0,
                banner: None,
                round_summary: None,
                winner: None,
                blasts: Vec::new(),
            },
        };
        let stage = self.trial_stage.insert(stage);
        stage.view = view;
        stage.camera = camera;
        stage.seconds += dt;
        stage.look = Look::resolve(trial.game().season(), self.launch_theme);
        let dirty = trial.game_mut().take_render_dirty();
        let events = trial.take_events();
        let game = trial.game();
        stage.tracker.observe(game.units(), game.tick());
        stage.show(game, &events, dt, self.settings.graphics);
        stage
            .grid
            .prepare_battle(battle_grid(game.settings(), false), stage.look);
        stage
            .grid
            .sync_dirty(&mut self.rl, &self.thread, game.world(), dirty, dt);
        stage.grid.render(
            &mut self.rl,
            &self.thread,
            &stage.camera,
            &stage.view,
            stage.look.sky(),
        );
    }
}

impl TrialStage {
    fn show(&mut self, game: &Game, events: &[GameEvent], dt: f32, graphics: GraphicsSettings) {
        self.blasts.clear();
        let moment = EventMoment {
            game,
            events,
            motion: &Motion::new(),
            teams: &[],
            tick: game.tick(),
            round: game.round(),
            shelled: false,
            round_ends_screen: false,
        };
        let mut sinks = EventSinks {
            particles: &mut self.particles,
            effects: &mut self.effects,
            ripples: &mut self.ripples,
            tracker: &mut self.tracker,
            power_marks: &mut self.marks,
            season_banner: &mut self.banner,
            round_summary: &mut self.round_summary,
            match_winner: &mut self.winner,
            blasts: &mut self.blasts,
            wakes: &mut Vec::new(),
            audio: None,
            seats: &[],
            graphics,
        };
        for event in events.iter().cloned() {
            apply_event(&mut sinks, &moment, event);
        }
        self.effects.advance(dt);
        self.effects.settle_vehicles(game, dt, graphics.animations);
        self.particles.advance(dt);
        self.ripples.advance(dt);
    }

    pub(super) fn draw(
        &self,
        d: &mut impl RaylibDraw,
        trial: &BrainTrial,
        battle: &BattleView,
        ui: &UiResources,
        (scale, animations): (i32, bool),
    ) {
        let view = self.view;
        let pass = WorldPass {
            sky: self.look.sky(),
            grid: &self.grid,
            battle,
            ui,
            frame: WorldFrame {
                label_scale: crate::battle_view::world_text_scale(scale),
                game: trial.game(),
                camera: &self.camera,
                viewport: view,
                effects: &self.effects,
                tracker: &self.tracker,
                particles: &self.particles,
                ambience: &[],
                blend: None,
                light: false,
                seconds: self.seconds,
                guide: None,
                wall_preview: None,
                girder_ring: None,
                building_rings: Vec::new(),
                reticle: None,
                palette: self.grid.palette(),
                marks: &self.marks,
                reactions: &self.reactions,
                chat_bubbles: &[],
                animations,
                ripples: &self.ripples,
                readout: None,
                fine: None,
                pad_covers: &[],
                sight: None,
                scale,
            },
            scenery: None,
        };
        let mut clip = d.begin_scissor_mode(view.x, view.y, view.w, view.h);
        pass.draw(&mut clip);
    }
}
