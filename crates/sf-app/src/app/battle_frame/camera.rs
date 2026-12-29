use super::*;
use crate::app::mission::MissionFrame;
use crate::stage_camera::StageView;

pub(super) struct ViewGestures {
    pub(super) zoomed: bool,
    pub(super) panned: bool,
    pub(super) recenter: bool,
}

struct CameraFrame<'a> {
    inputs: &'a FrameInputs,
    rewound: bool,
}

pub(super) struct CameraOut {
    pub(super) view_camera: Camera,
    pub(super) alpha: f32,
    pub(super) mission: Option<MissionFrame>,
    pub(super) outcome: Option<ScreenEvent>,
}

struct ViewFacts {
    alpha: f32,
    world_size: (i32, i32),
    bounded: bool,
}

impl App {
    pub(super) fn move_camera(
        &mut self,
        run: &mut MatchRun,
        inputs: &FrameInputs,
        rewound: bool,
        outcome: Option<ScreenEvent>,
    ) -> Option<CameraOut> {
        let frame = &CameraFrame { inputs, rewound };
        let plan = &frame.inputs.plan;
        let screen = plan.screen;
        let dt = frame.inputs.clock.dt;
        let interpolate = frame.inputs.graphics.interpolation;
        let game = run.source.as_ref()?.game()?;
        let alpha = if game.phase() == Phase::TimeChoice {
            0.0
        } else {
            run.timestep.alpha()
        };
        let interpolated = interpolate && game.phase() != Phase::TimeChoice;
        sf_profile::counter(Name::Lag, profile::lag_us(alpha, interpolated));
        let world_size = (game.world().width(), game.world().height());
        let bounded = game.settings().sea_margin() > 0;
        let view = ViewFacts {
            alpha,
            world_size,
            bounded,
        };
        let advanced = self.follow_mission(run, dt);
        let outcome = outcome.or(advanced);
        let stage = Self::stage_mode(
            run,
            screen,
            CameraSigns {
                by_hand: frame.inputs.gestures.zoomed || frame.inputs.gestures.panned,
                recenter: frame.inputs.gestures.recenter || frame.rewound,
            },
        );
        let mission = plan
            .scene
            .as_ref()
            .and_then(|scene| self.mission_frame(run, scene, dt));
        let staged = plan
            .scene
            .as_ref()
            .map(|scene| scene.view)
            .filter(|_| stage == Some(StageMode::Stage));
        follow_view(run, frame, &view, staged)?;
        let view_camera = frame_view(run, frame, &view);
        settle_round(run, frame)?;
        Some(CameraOut {
            view_camera,
            alpha,
            mission,
            outcome,
        })
    }
}

fn turn_facts(
    run: &MatchRun,
    game: &Game,
    frame: &CameraFrame<'_>,
    unit_center: Option<(f32, f32)>,
) -> TurnFacts {
    let panned = frame.inputs.gestures.panned;
    let recenter = frame.inputs.gestures.recenter;
    let rewound = frame.rewound;
    let walking = frame.inputs.pace.walking;
    let own_turn = !frame.inputs.plan.watching && game.active_player().is_some();
    TurnFacts {
        own_turn,
        active: game.active_player().zip(game.active_unit()),
        shot_in_flight: shot_in_flight(game),
        transport: transport_in_view(game),
        panned,
        recenter: recenter || rewound,
        settled: unit_center.is_none_or(|center| run.follow.at_focus(center, GLIDE_ARRIVAL_CELLS)),
        walking: on_the_move(game, walking),
        unit_at: unit_center.map(|(x, y)| (x as i32, y as i32)),
    }
}

fn follow_view(
    run: &mut MatchRun,
    frame: &CameraFrame<'_>,
    view: &ViewFacts,
    staged: Option<StageView>,
) -> Option<()> {
    let watching = frame.inputs.plan.watching;
    let screen = frame.inputs.plan.screen;
    let graphics = frame.inputs.graphics;
    let interpolate = frame.inputs.graphics.interpolation;
    let dt = frame.inputs.clock.dt;
    let world_dt = frame.inputs.clock.world_dt();
    let follow_dt = frame.inputs.clock.follow_dt();
    let zoomed = frame.inputs.gestures.zoomed;
    let alpha = view.alpha;
    let world_size = view.world_size;
    let bounded = view.bounded;
    let game = run.source.as_ref()?.game()?;
    let own_turn = !watching && game.active_player().is_some();
    let unit_center = active_unit_center(game);
    let facts = turn_facts(run, game, frame, unit_center);
    if let Some(view) = staged {
        if view.level != run.camera.level {
            run.camera.set_level(view.level);
        }
        run.camera.center = run.follow.update_to(view.center, follow_dt);
        let held = TurnFacts {
            panned: true,
            ..facts
        };
        run.intent.update(held, dt);
    } else {
        let tracking = if own_turn {
            let tracking = run.intent.update(facts, dt);
            if run.intent.glide_started() {
                run.follow.restart_from(run.camera.center);
            }
            tracking
        } else {
            run.intent.update(TurnFacts::default(), dt);
            Tracking::Free
        };
        let manual_pan = if own_turn {
            tracking == Tracking::Free
        } else {
            run.pan_idle < MANUAL_PAN_SECONDS
                || (watching && run.spectator.mode() == CameraMode::Free)
        };
        let lead = if interpolate {
            run.motion.focus_lead(game, alpha)
        } else {
            (0.0, 0.0)
        };
        let watched = watching.then(|| run.spectator.focus(game)).flatten();
        let on_unit = own_turn && matches!(tracking, Tracking::Glide | Tracking::Walk);
        let auto_view = match run.spectator.mode() {
            CameraMode::Auto => true,
            CameraMode::Free => run.auto_zoom.is_framing(),
            CameraMode::Player(_) => false,
        };
        let reframes = auto_view && !on_unit;
        run.director.update(
            game,
            if graphics.animations {
                follow_dt
            } else {
                world_dt
            },
        );
        let directing = watching && run.spectator.mode() == CameraMode::Auto;
        let lowest = Camera::lowest_level(world_size, screen, bounded);
        let preferred = run.auto_zoom.preferred(run.camera.level);
        let wanted = reframes
            .then(|| {
                plane_framing(game, screen, preferred, lowest).or_else(|| {
                    run.director
                        .damage_framing(game, screen, preferred, lowest)
                        .filter(|_| directing)
                })
            })
            .flatten()
            .map(|framing| framing.level);
        if let Some(level) = run.auto_zoom.update(wanted, run.camera.level, zoomed)
            && level != run.camera.level
        {
            run.camera.set_level(level);
        }
        let framed = (reframes && !manual_pan)
            .then(|| plane_framing(game, screen, run.camera.level, run.camera.level))
            .flatten();
        let damage = (directing && !manual_pan && framed.is_none())
            .then(|| {
                run.director
                    .damage_framing(game, screen, run.camera.level, run.camera.level)
            })
            .flatten();
        let focus = match (watched, framed) {
            _ if on_unit => {
                let target = unit_center.unwrap_or(run.camera.center);
                let lead = if interpolate {
                    run.motion.active_lead(game, alpha)
                } else {
                    (0.0, 0.0)
                };
                run.follow
                    .update_to((target.0 + lead.0, target.1 + lead.1), follow_dt)
            }
            (Some(target), _) if !manual_pan => run.follow.update_to(target, follow_dt),
            (_, Some(framing)) => run.follow.frame(game, framing, follow_dt),
            _ if let Some(framing) = damage => run.follow.update_to(framing.focus, follow_dt),
            _ => run
                .follow
                .update(game, follow_dt, manual_pan, run.camera.center, lead),
        };
        if !manual_pan {
            run.camera.center = focus;
        }
    }

    Some(())
}

fn frame_view(run: &mut MatchRun, frame: &CameraFrame<'_>, view: &ViewFacts) -> Camera {
    let plan = &frame.inputs.plan;
    let screen = plan.screen;
    let graphics = frame.inputs.graphics;
    let world_size = view.world_size;
    let bounded = view.bounded;
    let limits = plan.scene.as_ref().map_or(world_size, |scene| {
        scene.view.reach(world_size, run.camera.zoom)
    });
    keep_in_view(&mut run.camera, limits, screen, bounded);
    let mut view_camera = run.camera;
    let shake = if graphics.screen_shake {
        run.effects.shake()
    } else {
        (0.0, 0.0)
    };
    view_camera.center.0 += shake.0;
    view_camera.center.1 += shake.1;
    if bounded {
        view_camera.clamp_inside(limits, screen);
    }

    view_camera
}

fn settle_round(run: &mut MatchRun, frame: &CameraFrame<'_>) -> Option<()> {
    let graphics = frame.inputs.graphics;
    let world_dt = frame.inputs.clock.world_dt();
    let game = run.source.as_ref()?.game()?;
    if game.round() != run.seen_round {
        run.seen_round = game.round();
        run.hud_anim.snap();
        run.grid.invalidate();
        run.scenery = None;
        run.motion.clear();
        run.ripples.clear();
        run.reactions.clear();
        run.director.reset();
    }
    if !graphics.animations {
        run.hud_anim.snap();
    }
    let players = game.scores().len().max(1);
    run.hud_anim.update(
        world_dt,
        &team_totals(game.units(), players),
        game.wind(),
        timer_is_urgent(game.phase_ticks_left()),
        run.controls.menu_open(),
    );

    Some(())
}
