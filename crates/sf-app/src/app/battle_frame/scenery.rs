use super::*;
use crate::ambience::Air;
use crate::cloud::projectile_wakes;
use crate::foliage::Breeze;
use crate::look::Look;

pub(super) struct Terrain {
    pub(super) look: Look,
    pub(super) upload_ms: f32,
}

pub(super) struct SceneryFrame<'a> {
    pub(super) inputs: &'a FrameInputs,
    pub(super) terrain: &'a Terrain,
    pub(super) camera: &'a CameraOut,
    pub(super) blasts: &'a [(f32, f32)],
    pub(super) sim_ms: Option<f32>,
}

impl App {
    pub(super) fn prepare_terrain(
        &mut self,
        run: &mut MatchRun,
        dirty: Vec<IRect>,
        dt: f32,
    ) -> Option<Terrain> {
        let game = run.source.as_ref()?.game()?;
        let upload_started = self.rl.get_time();
        let look = Look::resolve(game.season(), self.launch_theme);
        run.grid
            .prepare_battle(battle_grid(game.settings(), self.bench_scenery), look);
        run.grid
            .sync_dirty(&mut self.rl, &self.thread, game.world(), dirty, dt);
        let upload_ms = ((self.rl.get_time() - upload_started) * 1000.0) as f32;
        Some(Terrain { look, upload_ms })
    }

    pub(super) fn stage_scenery(
        &mut self,
        run: &mut MatchRun,
        frame: &SceneryFrame<'_>,
    ) -> Option<Rgba> {
        let underground = run.source.as_ref()?.game()?.settings().is_underground();
        let sky = backdrop_color(frame.terrain.look, underground);
        let measure = crate::bench::measures_scenery(self.probe.is_some());
        self.ready_scenery(run, frame, underground)?;
        let advance_ms = self.advance_scenery(run, frame, measure)?;
        self.draw_scenery(run, frame, sky, measure, advance_ms)?;
        Some(sky)
    }

    fn ready_scenery(
        &mut self,
        run: &mut MatchRun,
        frame: &SceneryFrame<'_>,
        underground: bool,
    ) -> Option<()> {
        let game = run.source.as_ref()?.game()?;
        let look = frame.terrain.look;
        let upload_ms = frame.terrain.upload_ms;
        let graphics = frame.inputs.graphics;
        self.battle.set_look(&mut self.atlas, look.sprites());
        self.battle.set_liquids(LiquidTints::of(look));
        if self.bench_scenery && !underground && run.scenery.is_none() {
            let seed = game.world().seed() ^ u64::from(game.round());
            if self.logs_launch() {
                crate::launch_log::report("first upload", f64::from(upload_ms));
            }
            let started = self.rl.get_time();
            self.scenery_view.set_seed(&mut self.atlas, seed);
            self.log_launch_since("scenery set_seed", started);
            let started = self.rl.get_time();
            let config = SceneryConfig::of_map(game.settings(), seed);
            let mut scenery = Scenery::new(config, look.sprites(), graphics.particles);
            self.log_launch_since("scenery new", started);
            let started = self.rl.get_time();
            let runs = open_sea_runs(game.world(), config.sea_level);
            self.log_launch_since("open_sea_runs", started);
            let started = self.rl.get_time();
            scenery.place_floaters(&runs);
            self.log_launch_since("place_floaters", started);
            run.scenery = Some(scenery);
        }
        Some(())
    }

    fn advance_scenery(
        &mut self,
        run: &mut MatchRun,
        frame: &SceneryFrame<'_>,
        measure: bool,
    ) -> Option<f32> {
        let game = run.source.as_ref()?.game()?;
        let look = frame.terrain.look;
        let graphics = frame.inputs.graphics;
        let (dt, blasts, interpolate, alpha) = (
            frame.inputs.clock.dt,
            frame.blasts,
            frame.inputs.graphics.interpolation,
            frame.camera.alpha,
        );
        let viewport = frame.inputs.plan.viewport;
        let screen_cells = (viewport.w, viewport.h);
        let view_origin = frame.camera.view_camera.target_origin_cell(screen_cells);
        let view_size = frame.camera.view_camera.covering_size(screen_cells);
        let (world_width, world_height) = (game.world().width(), game.world().height());
        let greens = run
            .grid
            .palette()
            .colors(Material::Leaves)
            .map(|[r, g, b, a]| Rgba { r, g, b, a });
        let visible = IRect::from_pos_size(view_origin.0, view_origin.1, view_size.0, view_size.1);
        run.ambience.advance(&Air {
            world: game.world(),
            view: visible,
            wind: game.wind() as f32 / WIND_MAX as f32,
            season: game.season(),
            level: graphics.particles,
            animated: graphics.animations,
            dt,
        });
        run.foliage.advance(
            game.world(),
            &Breeze {
                dt,
                wind: game.wind() as f32 / WIND_MAX as f32,
                view: visible,
                season: game.season(),
                greens: &greens,
                level: graphics.particles,
                animated: graphics.animations,
            },
        );
        if run.scenery.is_some() {
            run.weather.set_kind(WeatherKind::of_look(look));
            run.weather.advance(
                dt,
                game.wind() as f32 / WIND_MAX as f32 * WEATHER_WIND,
                (view_size.0 as f32, view_size.1 as f32),
                if graphics.animations {
                    graphics.particles
                } else {
                    ParticleLevel::None
                },
                WEATHER_GAME_DENSITY,
            );
        }
        let mut wakes = std::mem::take(&mut run.wakes);
        let played = game.tick().saturating_sub(run.wake_tick);
        run.wake_tick = game.tick();
        wakes.extend(projectile_wakes(game.projectiles(), played));
        let mut advance = || {
            let Some(scenery) = run.scenery.as_mut() else {
                return;
            };
            scenery.advance(&SceneryInput {
                dt,
                wind: game.wind() as f32 / WIND_MAX as f32,
                planes: &plane_spots(
                    game.flyovers(),
                    game.tick(),
                    world_width,
                    world_height,
                    if interpolate { alpha } else { 0.0 },
                ),
                blasts,
                wakes: &wakes,
                view: (
                    view_origin.0 as f32,
                    view_origin.1 as f32,
                    view_size.0 as f32,
                    view_size.1 as f32,
                ),
                look: look.sprites(),
                level: graphics.particles,
                animated: graphics.animations,
            });
        };
        let advance_ms = if measure {
            timed(&self.rl, advance).1
        } else {
            advance();
            0.0
        };
        Some(advance_ms)
    }

    fn draw_scenery(
        &mut self,
        run: &mut MatchRun,
        frame: &SceneryFrame<'_>,
        sky: Rgba,
        measure: bool,
        advance_ms: f32,
    ) -> Option<()> {
        let game = run.source.as_ref()?.game()?;
        let look = frame.terrain.look;
        let upload_ms = frame.terrain.upload_ms;
        let graphics = frame.inputs.graphics;
        let view_camera = &frame.camera.view_camera;
        let viewport = frame.inputs.plan.viewport;
        let frame_seconds = frame.inputs.clock.frame_seconds;
        let world_height = game.world().height();
        self.scenery_view
            .set_look(&mut self.atlas, look.sprites(), look.water());
        let scenery_seconds = if graphics.animations { run.clock } else { 0.0 };
        let scenery_view = &self.scenery_view;
        let scenery = run.scenery.as_ref();
        let map_scene = &run.scene;
        let match_season = game.season();
        let weather = &run.weather;
        let foliage = &run.foliage;
        let mut draw_ms = 0.0;
        let base_row = frame.inputs.plan.scene.is_some().then_some(world_height);
        draw_stats::begin_frame();
        run.grid.render_with(
            &mut self.rl,
            &self.thread,
            view_camera,
            &viewport,
            sky,
            (
                |mode, mapping| {
                    draw_stats::section(Category::Scenery);
                    let mut counted = CountingDraw::new(mode);
                    if let Some(scenery) = scenery {
                        let started = measure.then(std::time::Instant::now);
                        scenery_view.draw(&mut counted, scenery, &mapping, scenery_seconds);
                        draw_stats::section(Category::Particles);
                        weather.draw(
                            &mut counted,
                            &|x, y| (x - mapping.origin_cell.0, y - mapping.origin_cell.1),
                            1,
                        );
                        draw_stats::section(Category::Scenery);
                        if let Some(started) = started {
                            draw_ms = started.elapsed().as_secs_f32() * 1000.0;
                        }
                    }
                    let mut blended = mode.begin_blend_mode(BlendMode::BLEND_ALPHA_PREMULTIPLY);
                    draw_bridge(&mut CountingDraw::new(&mut blended), &mapping, map_scene);
                },
                |mode, mapping, terrain| {
                    draw_stats::section(Category::Scenery);
                    let mut counted = CountingDraw::new(mode);
                    if let Some(row) = base_row {
                        scenery_view.draw_base(&mut counted, &mapping, row);
                    }
                    foliage.draw(
                        &mut counted,
                        terrain,
                        mapping.origin_cell,
                        mapping.size_cells,
                    );
                    let mut blended = mode.begin_blend_mode(BlendMode::BLEND_ALPHA_PREMULTIPLY);
                    draw_decor(
                        &mut CountingDraw::new(&mut blended),
                        scenery_view,
                        &mapping,
                        map_scene,
                        match_season,
                    );
                },
            ),
        );
        if let Some(probe) = self.probe.as_mut() {
            probe.record(FrameSample {
                seconds: frame_seconds,
                sim_ms: frame.sim_ms,
                upload_ms,
                scenery_ms: advance_ms + draw_ms,
                particles: run.particles.len(),
                camera_px: (
                    run.camera.center.0 * run.camera.zoom,
                    run.camera.center.1 * run.camera.zoom,
                ),
                draw: draw_stats::last_frame(),
            });
        }
        draw_stats::report();
        Some(())
    }
}
