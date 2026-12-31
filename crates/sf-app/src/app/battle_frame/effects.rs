use super::engine_fx::smoulder;
use super::*;
use crate::building_fx::{emit_idle, smoke_missiles};
use crate::quick_chat::FeedLine;
use crate::reactions_view::BubbleSpec;
use crate::shot_fx::trail_of;
use crate::sprites::{projectile_sprite, projectile_tail};
use crate::stats::FrameBars;
use sf_game::TICKS_PER_SECOND;

pub(super) struct EffectsOut {
    pub(super) dirty: Vec<IRect>,
    pub(super) dirty_overlay: Vec<IRect>,
    pub(super) chat_bubbles: Vec<BubbleSpec>,
    pub(super) feed_lines: Vec<FeedLine>,
    pub(super) late_frames: Option<FrameBars>,
    pub(super) feed_rise: i32,
}

impl App {
    pub(super) fn advance_effects(
        &self,
        run: &mut MatchRun,
        inputs: &FrameInputs,
    ) -> Option<EffectsOut> {
        let graphics = inputs.graphics;
        let scale = inputs.plan.scale;
        let frame_seconds = inputs.clock.frame_seconds;
        let dt = inputs.clock.dt;
        let world_dt = inputs.clock.world_dt();
        let source = run.source.as_mut()?;
        let dirty = source.take_render_dirty();
        let dirty_overlay = self
            .playground
            .as_ref()
            .filter(|play| DEV_TOOLS && play.overlays.dirty_rects)
            .map(|_| dirty.clone())
            .unwrap_or_default();
        let game = source.game()?;
        if run.scene_round != game.round() {
            run.scene_round = game.round();
            run.whole_scene = game.scene().clone();
            run.scene = run.whole_scene.clone();
            run.foliage.rebuild(game.world());
        }
        run.foliage.refresh(game.world(), &dirty);
        for rect in &dirty {
            for sprite in run.scene.prune(game.world(), *rect) {
                if graphics.particles != ParticleLevel::None {
                    run.particles.burst(
                        (sprite.x, sprite.y - 1),
                        DECOR_DUST_RADIUS,
                        &dust_palette(&sprite, game.season()),
                        graphics.particles,
                    );
                }
            }
        }
        run.tracker.observe(game.units(), game.tick());
        run.reactions.sense(game, frame_seconds);
        let chat_bubbles = run
            .chat
            .bubbles(game.units(), game.active_player().zip(game.active_unit()));
        let feed_lines = run.chat.feed(game.units(), |player| {
            player_label(source, &run.teams, player)
        });
        let late_frames =
            (sf_profile::ENABLED && graphics.show_stats).then(|| frame_bars(&sf_profile::recent()));
        let feed_rise = if graphics.show_stats {
            let bars_rise = late_frames
                .as_ref()
                .map_or(0, |bars| self.ui.frame_bars_height(bars, scale) + 2 * scale);
            (STATS_HEIGHT + 2) * scale + bars_rise
        } else {
            0
        };
        run.effects.advance(world_dt);
        run.effects
            .settle_vehicles(game, world_dt, graphics.animations);
        let elapsed = run.effects.watch_barrels(game, graphics.animations);
        if graphics.animations {
            smoke_missiles(game, elapsed, &mut run.particles, graphics.particles);
            emit_idle(game, elapsed, &mut run.particles, graphics.particles);
        }
        smoulder(&mut run.effects, &mut run.particles, graphics.particles);
        run.particles.advance(world_dt);
        run.ripples.advance(world_dt);
        let ripple_mode = RippleMode {
            animated: graphics.animations,
            level: graphics.particles,
        };
        for unit in game.units() {
            let rect = unit.rect();
            let center_x = (rect.min_x + rect.max_x + 1) / 2;
            let surface = surface_row(game.world(), center_x, rect.max_y);
            let wet = unit.alive && surroundings(game.world(), rect).in_water;
            run.ripples.observe(
                Swimmer {
                    unit: unit.id,
                    wet,
                    floating: unit.floating(),
                    moving: run.tracker.is_moving(unit.id, game.tick()),
                    x: center_x as f32,
                    surface: surface.unwrap_or(rect.max_y) as f32,
                },
                ripple_mode,
                world_dt,
            );
        }
        run.particles.ignite(
            world_dt,
            graphics.particles,
            game.units()
                .iter()
                .filter(|unit| unit.alive && unit.burning())
                .map(|unit| {
                    let rect = unit.rect();
                    (
                        ((rect.min_x + rect.max_x + 1) / 2) as f32,
                        rect.min_y as f32 - 1.0,
                    )
                }),
        );
        run.particles.trail(
            world_dt,
            graphics.particles,
            game.projectiles().iter().map(|projectile| {
                let cells_per_second = TICKS_PER_SECOND as f32;
                let id = projectile_sprite(projectile.weapon, projectile.load);
                (
                    projectile_tail(projectile, self.battle.sprite_size(id)),
                    (
                        projectile.vel.x.to_f32() * cells_per_second,
                        projectile.vel.y.to_f32() * cells_per_second,
                    ),
                    trail_of(projectile.weapon, projectile.load),
                )
            }),
        );
        run.season_banner = run
            .season_banner
            .map(|(season, left)| (season, left - dt))
            .filter(|&(_, left)| left > 0.0);
        Some(EffectsOut {
            dirty,
            dirty_overlay,
            chat_bubbles,
            feed_lines,
            late_frames,
            feed_rise,
        })
    }
}
