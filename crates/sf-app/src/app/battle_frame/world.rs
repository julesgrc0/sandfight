use super::*;
use crate::aim_guide::{building_rings, girder_ring};
use crate::battle_view::world_text_scale;
use crate::reactions_view::BubbleSpec;
use crate::target_arrow::Sight;
use crate::time_shader::TimeLook;

struct WorldInputs<'a> {
    run: &'a mut MatchRun,
    battle: &'a BattleView,
    ui: &'a UiResources,
    scenery_view: &'a SceneryView,
    inputs: &'a FrameInputs,
    camera: &'a CameraOut,
    chat_bubbles: &'a [BubbleSpec],
    sky: Rgba,
}

pub(super) struct WorldStage<'a> {
    pub(super) pass: WorldPass<'a>,
    pub(super) future: Option<TimeLook>,
    pub(super) local_turn: bool,
    pub(super) clock: f32,
}

fn stage_world(world: WorldInputs<'_>) -> Option<WorldStage<'_>> {
    let WorldInputs {
        run,
        battle,
        ui,
        scenery_view,
        inputs,
        camera,
        chat_bubbles,
        sky,
    } = world;
    let graphics = inputs.graphics;
    let source = run.source.as_ref()?;
    let game = source.game()?;
    let local_turn = local_human_turn(&run.seats, source, game);
    let guide = run
        .aim_guide
        .refresh(game, game.settings().aim_guide, local_turn);
    let hovered = run.controls.hovered();
    let wall_preview = run.wall_preview.refresh(game, local_turn, hovered);
    let future = time_look(game.time_split());
    let pass = WorldPass {
        sky,
        grid: &run.grid,
        battle,
        ui,
        frame: WorldFrame {
            game,
            camera: &camera.view_camera,
            viewport: inputs.plan.viewport,
            effects: &run.effects,
            tracker: &run.tracker,
            particles: &run.particles,
            ambience: run.ambience.grains(),
            blend: graphics.interpolation.then_some(Blend {
                motion: &run.motion,
                alpha: camera.alpha,
            }),
            light: graphics.explosion_light,
            seconds: run.clock,
            guide,
            wall_preview,
            girder_ring: girder_ring(game, local_turn),
            building_rings: building_rings(game, local_turn, hovered),
            reticle: run.controls.reticle(),
            palette: run.grid.palette(),
            marks: &run.power_marks,
            reactions: &run.reactions,
            chat_bubbles,
            animations: graphics.animations,
            ripples: &run.ripples,
            readout: run
                .mission
                .as_ref()
                .and_then(|mission| mission.readout(game.tick())),
            fine: run.fine_aim.marks(game, local_turn, run.clock),
            pad_covers: &inputs.plan.pad_covers,
            sight: camera.mission.as_ref().map(|mission| Sight {
                works: &mission.works,
                targets: &mission.targets,
                area: inputs.plan.safe.area,
                taken: std::iter::once(mission.covered)
                    .chain(mission.chips.iter().map(|chip| chip.frame))
                    .collect(),
                scale: inputs.plan.safe.scale,
            }),
            scale: inputs.plan.scale,
            label_scale: camera
                .mission
                .as_ref()
                .map_or(world_text_scale(inputs.plan.scale), |_| {
                    inputs.plan.safe.scale
                }),
        },
        scenery: run.scenery.as_ref().map(|scenery| (scenery_view, scenery)),
    };
    Some(WorldStage {
        pass,
        future,
        local_turn,
        clock: run.clock,
    })
}

fn render_time_texture(
    rl: &mut RaylibHandle,
    thread: &RaylibThread,
    time_screen: &mut TimeScreen,
    pass: &WorldPass<'_>,
    screen: (i32, i32),
) {
    let target = time_screen.prepare(rl, thread, screen);
    let mut texture = rl.begin_texture_mode(thread, target);
    pass.draw(&mut CountingDraw::new(&mut texture));
}

fn present_world(
    d: &mut impl RaylibDraw,
    time_screen: &mut TimeScreen,
    sharp_shader: &mut SharpShader,
    stage: &WorldStage<'_>,
    inputs: &FrameInputs,
) {
    match stage.future {
        None => stage.pass.draw(d),
        Some(look) => {
            d.clear_background(color(stage.pass.sky));
            time_screen.present(
                d,
                &TimeFrame {
                    look,
                    screen: inputs.plan.screen,
                    scale: inputs.plan.scale,
                    clock: stage.clock,
                    animated: inputs.graphics.animations,
                },
            );
            sharp_shader.apply();
        }
    }
}

pub(super) struct WorldSurface<'a, 'b> {
    pub(super) rl: &'a mut RaylibHandle,
    pub(super) thread: &'b RaylibThread,
    pub(super) time_screen: &'b mut TimeScreen,
    pub(super) sharp_shader: &'b mut SharpShader,
    pub(super) battle: &'b BattleView,
    pub(super) ui: &'b UiResources,
    pub(super) scenery_view: &'b SceneryView,
}

pub(super) struct DrawnWorld<'a> {
    pub(super) raw: RaylibDrawHandle<'a>,
    pub(super) local_turn: bool,
    pub(super) future: Option<TimeLook>,
}

pub(super) fn draw_world<'a>(
    surface: WorldSurface<'a, '_>,
    run: &mut MatchRun,
    inputs: &FrameInputs,
    camera: &CameraOut,
    sky: Rgba,
    chat_bubbles: &[BubbleSpec],
) -> Option<DrawnWorld<'a>> {
    let WorldSurface {
        rl,
        thread,
        time_screen,
        sharp_shader,
        battle,
        ui,
        scenery_view,
    } = surface;
    let stage = stage_world(WorldInputs {
        run,
        battle,
        ui,
        scenery_view,
        inputs,
        camera,
        chat_bubbles,
        sky,
    })?;
    time_screen.advance(stage.future.is_some(), inputs.clock.dt);
    if stage.future.is_some() {
        render_time_texture(rl, thread, time_screen, &stage.pass, inputs.plan.screen);
    }
    let mut raw = rl.begin_drawing(thread);
    present_world(
        &mut CountingDraw::new(&mut raw),
        time_screen,
        sharp_shader,
        &stage,
        inputs,
    );
    Some(DrawnWorld {
        raw,
        local_turn: stage.local_turn,
        future: stage.future,
    })
}
