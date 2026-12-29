use super::*;
use crate::reactions_view::BubbleSpec;
use crate::time_shader::TimeLook;

pub(super) struct WorldInputs<'a> {
    pub(super) run: &'a mut MatchRun,
    pub(super) battle: &'a BattleView,
    pub(super) ui: &'a UiResources,
    pub(super) scenery_view: &'a SceneryView,
    pub(super) camera: &'a Camera,
    pub(super) plan: &'a FramePlan,
    pub(super) chat_bubbles: &'a [BubbleSpec],
    pub(super) sky: Rgba,
    pub(super) interpolate: bool,
    pub(super) alpha: f32,
    pub(super) graphics: GraphicsSettings,
}

pub(super) struct WorldStage<'a> {
    pub(super) pass: WorldPass<'a>,
    pub(super) future: Option<TimeLook>,
    pub(super) local_turn: bool,
    pub(super) clock: f32,
}

pub(super) fn stage_world(inputs: WorldInputs<'_>) -> Option<WorldStage<'_>> {
    let WorldInputs {
        run,
        battle,
        ui,
        scenery_view,
        camera,
        plan,
        chat_bubbles,
        sky,
        interpolate,
        alpha,
        graphics,
    } = inputs;
    let source = run.source.as_ref()?;
    let game = source.game()?;
    let local_turn = local_human_turn(&run.seats, source, game);
    let guide = run
        .aim_guide
        .refresh(game, game.settings().aim_guide, local_turn);
    let wall_preview = run.wall_preview.refresh(game, local_turn);
    let future = time_look(game.time_split());
    let pass = WorldPass {
        sky,
        grid: &run.grid,
        battle,
        ui,
        frame: WorldFrame {
            game,
            camera,
            viewport: plan.viewport,
            effects: &run.effects,
            tracker: &run.tracker,
            particles: &run.particles,
            blend: interpolate.then_some(Blend {
                motion: &run.motion,
                alpha,
            }),
            light: graphics.explosion_light,
            seconds: run.clock,
            guide,
            wall_preview,
            palette: run.grid.palette(),
            marks: &run.power_marks,
            reactions: &run.reactions,
            chat_bubbles,
            animations: graphics.animations,
            ripples: &run.ripples,
            scale: plan.scale,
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

pub(super) fn render_time_texture(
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

pub(super) struct Presentation<'a> {
    pub(super) time_screen: &'a mut TimeScreen,
    pub(super) sharp_shader: &'a mut SharpShader,
    pub(super) screen: (i32, i32),
    pub(super) scale: i32,
    pub(super) animated: bool,
}

pub(super) fn present_world(
    d: &mut impl RaylibDraw,
    presentation: Presentation<'_>,
    stage: &WorldStage<'_>,
) {
    match stage.future {
        None => stage.pass.draw(d),
        Some(look) => {
            d.clear_background(color(stage.pass.sky));
            presentation.time_screen.present(
                d,
                &TimeFrame {
                    look,
                    screen: presentation.screen,
                    scale: presentation.scale,
                    clock: stage.clock,
                    animated: presentation.animated,
                },
            );
            presentation.sharp_shader.apply();
        }
    }
}
