use super::*;
use crate::app::mission::MissionFrame;
use crate::hints::{Hatch, hatch_bubble_shown, reminder_hints};
use crate::mission_layout::{sentence, sentence_chips};
use crate::pad_clearance::veiled_parts;
use crate::quick_chat::FeedLine;
use crate::stats::FrameBars;
use crate::time_shader::TimeLook;
use crate::tutorial::EndAction;
use crate::ui::PanelPress;

pub(super) struct HudCtx<'a> {
    pub(super) ui: &'a mut UiResources,
    pub(super) battle: &'a BattleView,
    pub(super) touch: &'a TouchRuntime,
    pub(super) settings: &'a Settings,
    pub(super) key_names: &'a KeyNames,
    pub(super) stats: &'a FrameStats,
    pub(super) playground: Option<&'a mut Playground>,
    #[cfg(any(debug_assertions, feature = "profile"))]
    pub(super) simulated: &'a mut Option<SimulatedRoom>,
    pub(super) gamepad_connected: bool,
    #[cfg(any(debug_assertions, feature = "profile"))]
    pub(super) record_idle: bool,
    pub(super) plan: &'a FramePlan,
    pub(super) run: &'a MatchRun,
    pub(super) source: &'a MatchSource,
    pub(super) game: &'a Game,
    pub(super) camera: &'a Camera,
    pub(super) mission: Option<&'a MissionFrame>,
    pub(super) local_turn: bool,
    pub(super) future: Option<TimeLook>,
    pub(super) dirty_overlay: &'a [IRect],
    pub(super) feed_lines: &'a [FeedLine],
    pub(super) feed_rise: i32,
    pub(super) late_frames: Option<&'a FrameBars>,
    pub(super) notice: Option<String>,
    pub(super) mouse: (f32, f32),
    pub(super) mouse_down: bool,
    pub(super) veil: Color,
}

pub(super) struct HudOutcome {
    pub(super) pause_clicked: bool,
    pub(super) hint_clicked: bool,
    pub(super) end_action: Option<EndAction>,
}

pub(super) fn draw_hud_layer(d: &mut impl RaylibDraw, ctx: &mut HudCtx<'_>) -> HudOutcome {
    draw_flash(d, ctx);
    draw_stats::section(Category::Hud);
    let pressed = draw_mission_or_hud(d, ctx);
    draw_playground(d, ctx);
    #[cfg(any(debug_assertions, feature = "profile"))]
    draw_room(d, ctx);
    draw_banners(d, ctx);
    let hatch = draw_hatch(d, ctx);
    draw_touch(d, ctx, hatch);
    draw_statistics(d, ctx);
    let end_action = ctx
        .mission
        .and_then(|mission| mission.draw_end(d, ctx.ui, ctx.battle, ctx.plan.scale));
    draw_veil(d, ctx.plan.screen, ctx.veil);
    draw_stats::report();
    HudOutcome {
        pause_clicked: pressed == Some(PanelPress::Pause),
        hint_clicked: pressed == Some(PanelPress::Hint),
        end_action,
    }
}

fn draw_flash(d: &mut impl RaylibDraw, ctx: &mut HudCtx<'_>) {
    let plan = ctx.plan;
    let screen = plan.screen;
    let graphics = ctx.settings.graphics;
    let run = ctx.run;
    draw_stats::section(Category::Effects);
    let flash = run
        .effects
        .flash_alpha(graphics.screen_shake && graphics.animations);
    if flash > 0.0 {
        let white = Color::new(255, 255, 255, (flash * 255.0).round() as u8);
        d.draw_rectangle(0, 0, screen.0, screen.1, white);
    }
}

fn draw_mission_or_hud(d: &mut impl RaylibDraw, ctx: &mut HudCtx<'_>) -> Option<PanelPress> {
    let plan = ctx.plan;
    let screen = plan.screen;
    let scale = plan.scale;
    let safe = &plan.safe;
    let hud = &plan.hud;
    let viewport = plan.viewport;
    let graphics = ctx.settings.graphics;
    let bar = &plan.bar;
    let chat_layout = &plan.chat_layout;
    let watching = plan.watching;
    let run = ctx.run;
    let game = ctx.game;
    let view_camera = ctx.camera;
    let mission = &ctx.mission;
    let feed_lines = ctx.feed_lines;
    let feed_rise = ctx.feed_rise;
    let mut pressed = None;
    if let Some(mission) = &mission {
        let mission_scale = safe.scale;
        ctx.ui.update_text_size(d, mission_scale);
        ctx.ui.draw_marks(
            d,
            &MarkView {
                marks: &mission.marks,
                labels: &ctx.battle.hp_labels(),
                arrows: &ctx.battle.target_arrows(),
                spots: &ctx.battle.mark_spots(),
                origin: (0, 0),
                camera: view_camera,
                screen: (viewport.w, viewport.h),
                area: safe.area,
                panel: mission.covered,
                clock: run.clock,
                animated: graphics.animations,
                scale: mission_scale,
            },
        );
        pressed = mission.draw_overlay(d, ctx.ui, ctx.battle, mission_scale);
        ctx.ui.update_text_size(d, scale);
    } else {
        ctx.battle.draw_hud(
            d,
            ctx.ui,
            &HudFrame {
                game,
                layout: hud,
                screen,
                scale,
                anim: &run.hud_anim,
                menu_cursor: run.controls.menu_cursor(),
                pointer: ctx.mouse,
                pointer_down: ctx.mouse_down,
                spectator: watching.then(|| BarView {
                    layout: bar.offering(living_players(game).len(), run.spectator.mode()),
                    mode: run.spectator.mode(),
                    speed: run.fast_forward.chosen(),
                    presses: run.bar_presses,
                    opacity: ctx.settings.touch.opacity,
                }),
                chat: run.chat.is_open().then(|| ChatMenuView {
                    layout: chat_layout,
                    cursor: run.chat.cursor(),
                }),
                feed: feed_lines,
                feed_origin: (
                    safe.area.x + scale * 2,
                    hud.top_bar.y + hud.top_bar.h + scale * 2 + feed_rise,
                ),
            },
        );
    }
    pressed
}

fn draw_playground(d: &mut impl RaylibDraw, ctx: &mut HudCtx<'_>) {
    let plan = ctx.plan;
    let scale = plan.scale;
    let viewport = plan.viewport;
    let playground_layout = &plan.playground_layout;
    let game = ctx.game;
    let view_camera = ctx.camera;
    let dirty_overlay = ctx.dirty_overlay;
    if let Some(play) = ctx.playground.as_mut().filter(|_| DEV_TOOLS) {
        draw_overlays(
            d,
            play.overlays,
            &OverlayFrame {
                game,
                camera: view_camera,
                viewport: (viewport.w, viewport.h),
                origin: (viewport.x, viewport.y),
                dirty: dirty_overlay,
            },
        );
        if let Some(layout) = playground_layout.as_ref() {
            draw_panel(d, ctx.ui, play, layout, scale);
        }
    }
}

#[cfg(any(debug_assertions, feature = "profile"))]
fn draw_room(d: &mut impl RaylibDraw, ctx: &mut HudCtx<'_>) {
    let plan = ctx.plan;
    let screen = plan.screen;
    let scale = plan.scale;
    let below_top_bar = plan.hud.top_bar.y + plan.hud.top_bar.h;
    let source = ctx.source;
    if DEV_TOOLS
        && ctx.record_idle
        && let Some(room) = ctx.simulated.as_mut()
        && let MatchSource::Online(online) = source
    {
        let text = ctx.ui.text_size(scale);
        let layout = room_layout(screen, scale, text, room.links(), below_top_bar);
        draw_room_panel(d, ctx.ui, room, online, &layout, scale);
    }
}

fn draw_banners(d: &mut impl RaylibDraw, ctx: &mut HudCtx<'_>) {
    let plan = ctx.plan;
    let screen = plan.screen;
    let scale = plan.scale;
    let safe = &plan.safe;
    let hud = &plan.hud;
    let run = ctx.run;
    let game = ctx.game;
    let source = ctx.source;
    let local_turn = ctx.local_turn;
    let future = ctx.future;
    if let Some((season, left)) = run.season_banner {
        draw_banner(
            d,
            ctx.ui,
            screen,
            hud.top_bar.y + hud.top_bar.h,
            season,
            left,
            scale,
        );
    }
    if !run.controls.menu_open() && !run.chat.is_open() {
        let time_overlay = future.map(|look| {
            let overlay = match game.time_split() {
                Some(split) if game.phase() == Phase::TimeChoice => {
                    if local_turn {
                        TimeOverlay::Choosing {
                            shown: split.shown,
                            seconds: timer_seconds(game.phase_ticks_left()),
                        }
                    } else {
                        TimeOverlay::Waiting
                    }
                }
                _ => TimeOverlay::Playing,
            };
            (look, overlay)
        });
        let choosing = matches!(time_overlay, Some((_, TimeOverlay::Choosing { .. })));
        let awaited = match source {
            MatchSource::Online(online) if !choosing => online.waiting_for(),
            _ => None,
        };
        if let Some(player) = awaited {
            let name = player_label(source, &run.teams, player);
            draw_waiting(d, ctx.ui, &safe.prompt(), &name, scale);
        } else if let Some((look, overlay)) = time_overlay {
            draw_time_overlay(
                d,
                ctx.ui,
                &TimeOverlayView {
                    overlay,
                    look,
                    area: safe.area,
                    prompt: safe.prompt(),
                    choices: safe.choices(),
                    scale,
                },
            );
        }
    }
}

fn draw_hatch(d: &mut impl RaylibDraw, ctx: &mut HudCtx<'_>) -> Option<Hatch> {
    let plan = ctx.plan;
    let safe = &plan.safe;
    let scale = safe.scale;
    let hud = &plan.hud;
    let pad = &plan.pad;
    let viewport = plan.viewport;
    let ending = plan.ending;
    let run = ctx.run;
    let game = ctx.game;
    let view_camera = ctx.camera;
    let local_turn = ctx.local_turn;
    let tutorial = ctx.mission.is_some();
    let help = ctx.settings.game_help;
    let idle = !local_turn || ending || run.controls.menu_open() || run.chat.is_open();
    let hatch = hatch_action(game).filter(|_| !idle);
    let device = if ctx.touch.shown() {
        Device::Touch
    } else if ctx.gamepad_connected {
        Device::Gamepad
    } else {
        Device::Keyboard
    };
    let controls = Controls {
        device,
        keys: &ctx.settings.bindings,
        names: ctx.key_names,
        pad: &ctx.settings.gamepad,
    };
    if tutorial && ctx.touch.shown() {
        return hatch;
    }
    let sentence_hint = hatch
        .filter(|_| hatch_bubble_shown(tutorial, help))
        .map(|hatch| controls.hatch_sentence(hatch));
    let missile = hatch
        .filter(|_| tutorial || help)
        .and_then(|_| controls.missile(game));
    let reminder = if !idle && run.button_reminder.shown() {
        reminder_hints(pad)
    } else {
        Vec::new()
    };
    let hints: Vec<_> = sentence_hint
        .iter()
        .cloned()
        .chain(missile)
        .chain(reminder)
        .collect();
    if hints.is_empty() {
        return hatch;
    }
    let top = hud.top_bar.y + hud.top_bar.h;
    let zone = ViewRect {
        x: safe.area.x,
        y: top,
        w: safe.area.w,
        h: safe.notice(0, false).1 - top,
    };
    let measure = |line: &str| ctx.ui.text_width(line, scale);
    let metrics = ctx.ui.text_metrics(scale, &measure);
    let sizes: Vec<_> = hints
        .iter()
        .map(|hint| chip_size(hint, None, &metrics))
        .collect();
    let numbers = match ctx.mission {
        Some(_) => plan.safe.scale,
        None => world_text_scale(plan.scale),
    };
    let label_height = 2 * ctx.ui.text_size(numbers);
    let bodies = ctx
        .battle
        .hatch_bodies(game, view_camera, &viewport, label_height);
    let buttons: Vec<ViewRect> = ctx
        .touch
        .shown()
        .then(|| pad.parts())
        .into_iter()
        .flatten()
        .map(|(_, rect)| rect)
        .collect();
    let raised_top = top + 2 * scale;
    let (said, chips) = match sentence_hint {
        Some(hint) => {
            let (said, chips) = sentence_chips(
                |room| sentence(hint.label, &sizes[0].caps, room, &metrics),
                &sizes[1..],
                (&zone, scale),
                &bodies,
                raised_top,
                &buttons,
            );
            (Some(said), chips)
        }
        None => {
            let chips = hatch_chip(&zone, scale, &sizes, &bodies, raised_top, &buttons);
            (None, chips)
        }
    };
    let mut plain = 0;
    if let (Some(said), Some(hint), Some(chip)) = (&said, hints.first(), chips.first()) {
        ctx.ui.draw_sentence(d, hint, said, chip, (1.0, scale));
        plain = 1;
    }
    ctx.ui
        .draw_hints(d, &hints[plain..], &chips[plain..], 1.0, scale);
    hatch
}

fn draw_touch(d: &mut impl RaylibDraw, ctx: &mut HudCtx<'_>, hatch: Option<Hatch>) {
    let plan = ctx.plan;
    let scale = plan.scale;
    let pad = &plan.pad;
    let graphics = ctx.settings.graphics;
    let ending = plan.ending;
    let blocked = plan.blocked;
    let run = ctx.run;
    let game = ctx.game;
    let mission = &ctx.mission;
    if ctx.touch.shown() && !ending {
        let numbers = match mission {
            Some(_) => plan.safe.scale,
            None => world_text_scale(scale),
        };
        let measure = |line: &str| ctx.ui.text_width(line, numbers);
        let text = ctx.ui.text_metrics(numbers, &measure);
        let veiled = veiled_parts(pad, ctx.camera, plan.screen, game.units(), &text);
        draw_pad(
            d,
            ctx.ui,
            &PadView {
                layout: pad,
                anim: ctx.touch.anim(),
                blocked,
                opacity: ctx.settings.touch.opacity,
                fuse_seconds: game.fuse_seconds(),
                hatch,
                scale,
                veiled,
                solid: mission.is_some(),
            },
        );
        if let Some(mission) = &mission {
            draw_beacons(
                d,
                (pad, blocked.as_ref()),
                ctx.touch.anim().beacons(mission.beacons),
                run.clock,
                graphics.animations,
                scale,
            );
        }
    }
}

fn draw_statistics(d: &mut impl RaylibDraw, ctx: &mut HudCtx<'_>) {
    let plan = ctx.plan;
    let scale = plan.scale;
    let safe = &plan.safe;
    let hud = &plan.hud;
    let graphics = ctx.settings.graphics;
    let speed_offered = plan.speed_offered;
    let run = ctx.run;
    let late_frames = ctx.late_frames;
    let notice = &ctx.notice;
    if graphics.show_stats {
        let mut lines = battle_lines(
            ctx.stats.fps(),
            ctx.stats.frame_ms(),
            ctx.stats.sim_ms(),
            run.particles.len(),
        );
        lines.extend(draw_stats::last_frame().lines());
        let origin = (
            safe.area.x + scale * 2,
            hud.top_bar.y + hud.top_bar.h + scale * 2,
        );
        ctx.ui.draw_overlay(d, origin, scale, &lines);
        if let Some(bars) = &late_frames {
            let panel = ctx.ui.overlay_height(lines.len(), scale);
            let below = (origin.0, origin.1 + panel + 2 * scale);
            ctx.ui.draw_frame_bars(d, below, scale, bars);
        }
    }
    if let Some(text) = &notice {
        let origin = safe.notice(ctx.ui.overlay_height(1, scale), speed_offered);
        ctx.ui
            .draw_overlay(d, origin, scale, std::slice::from_ref(text));
    }
}
