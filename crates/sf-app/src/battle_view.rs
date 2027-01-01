use crate::aim_guide::{
    GuideShape, PowerMarks, gauge_rects, gauge_tint, guide_dots, power_fraction, power_percent,
    preview_strips, ring_cells, shows_crosshair,
};
use crate::aim_readout::{Readout, gauge_notches};
use crate::camera::Camera;
use crate::draw_stats::{self, Category};
use crate::effects::{Effects, RingPhase, Shade, Tone, Warp};
use crate::fast_forward::RATES;
use crate::fine_aim::FineMarks;
use crate::gfx::{color, draw_segment, faded, mixed};
use crate::held::{
    HELD_SCALE, HeldPose, Moment, carried_weapon, grip, grip_pixel, held_input, held_pose,
    passes_behind, shoulder,
};
use crate::hud::{
    HudLayout, ammo_label, asks_for_target, bar_width, cell_cover, health_label, locked_label,
    menu_weapon, power_label, team_bars, team_totals, timer_seconds, vehicle_readout, wind_bar,
};
use crate::hud_anim::{BarAnim, HudAnim};
use crate::idle;
use crate::interp::{Motion, pixel_offset};
use crate::layout::Rect as ViewRect;
use crate::lightning::shock_look;
use crate::liquids::{LiquidTints, buoy_lift, buoy_row, liquid_rows_into};
use crate::look::Look;
use crate::parachute::{
    canopy_visible, clearance, drawn_strength, load_frame, sway, sway_strength, sway_ticks,
};
use crate::particles::{Grain, Particles};
use crate::quick_chat::{ChatMenuLayout, FeedLine, row_text};
use crate::reactions::{Emote, Reactions, surroundings};
use crate::reactions_view::{
    BUBBLE_OFFSET, BUBBLE_SIZE, BubbleSpec, ICON_INSET, bubble_origin, bubble_specs, pose_offset,
};
use crate::ripples::Ripples;
use crate::scenery::PlaneSpot;
use crate::season_view::draw_indicator;
use crate::skins::{
    DISPLAYED_SEATS, default_skins, is_unit_sprite, player_color, skin_images, unit_sprites,
};
use crate::spectator::{BarHit, BarView, CameraMode, camera_label};
use crate::sprite_atlas::{Sprite, SpriteAtlas};
use crate::sprites::{
    UnitPose, UnitTracker, animation_frame, card_sprite, crate_sprite, crosshair_cells,
    held_sprite, projectile_frame, projectile_sprite, projectile_turn, turned_about, unit_sprite,
};
use crate::stack_text::StackText;
use crate::target_arrow::{Sight, TargetArrow};
use crate::theme::theme;
use crate::touch_view::{ButtonStyle, Presence, draw_plate, draw_raised};
use crate::ui::{UiResources, paint_button_body, paint_card};
use crate::widget_style::{Emphasis, WidgetState, border, button_look};
use raylib::prelude::*;
use sf_assets::look::{Look as SpriteLook, changed_sprites, styled};
use sf_assets::skin::{HEAD_ROOM, Skin};
use sf_assets::{
    Catalog, Icon, NEUTRAL_TEAM, PALETTE, Rgba, RgbaImage, SpriteId, Team, palette_color,
};
use sf_core::IRect;
use sf_core::IVec2;
use sf_game::{
    BOMBER_HEIGHT, CARGO_HEIGHT, CRATE_FALL_TICKS, CRATE_SIZE, Cargo, Emerging, Facing, Flyover,
    FlyoverKind, GIRDER_RANGE, Game, JET_HEIGHT, Motion as UnitMotion, PARACHUTE_OPEN_TICKS, Phase,
    Season, UNIT_HEIGHT, UNIT_WIDTH, Unit, Vehicle, WalkerKind, WallPreview, WeaponCategory,
    WeaponKind, cargo_bay_row, cargo_top, rope_center,
};
use sf_profile::Name;
use sf_sim::{Material, RenderPalette};
use std::cell::{Ref, RefCell};

mod effects;
mod flyovers;
mod hud;
mod idle_marks;
mod labels;
mod readout;
mod rope;
mod staging;
mod units;
mod weapon_menu;

use crate::effects::Struck;
pub(crate) use effects::draw_range_ring;
pub use effects::{BubbleFace, fog_shift, marker_points};
use effects::{draw_wall_preview, fog_image};
pub(crate) use flyovers::team_of;
use flyovers::{canopy_origin, opened_rows, screen_point};
pub use flyovers::{
    flyover_team, parachute_open, plane_center_x, plane_mirrored, plane_spots, plane_sprite,
};
use hud::Overhead;
pub(crate) use hud::draw_wind_bar;
pub use hud::{ChatMenuView, HudFrame};
pub(crate) use idle_marks::draw_exhaust;
use idle_marks::{draw_blink, draw_glint, draw_sweat};
#[cfg(test)]
pub(crate) use labels::place_block;
pub(crate) use labels::{Head, body_center, drawn_origin, stack_heads};
use labels::{OutlineStyle, draw_outlined, hp_label_style};
pub(crate) use labels::{Pending, Tag, marker_zone, place_near, place_text};
use labels::{aim_at_the_rest, floater_top};
pub(crate) use labels::{hp_label_rect, outlined, world_text_scale};
pub use rope::{
    clear_of_terrain, drawn_rope_length, rope_points, rope_reach, rope_thickness, thrown_rope,
};
pub use units::burn_tint;
use units::{UnitLook, render_sprite, teleport_light};
pub(crate) use weapon_menu::category_icon;

const FOG_SIZE: u32 = 64;
const FOG_SHADES: usize = 4;
const FOG_SCROLL_CELLS_PER_SECOND: f32 = 15.0;
const MARKER_HALF_WIDTH: i32 = 3;
const MARKER_HEIGHT: i32 = 4;
const MARKER_BOB_SECONDS: f32 = 1.0;
const MENU_RISE: i32 = 6;
const BADGE_PADDING: i32 = 1;
const TRAIL_LIGHTEN: f32 = 0.55;
pub(crate) const PLANE_FRAME_SECONDS: f32 = 0.1;
const HAULER_SPRITE_HEIGHT: f32 = 24.0;
const ATOMIC_BAY_DEPTH: i32 = 16;
const ATOMIC_BAY_DROP: i32 = 13;
const BURN_TINT: Rgba = Rgba {
    r: 255,
    g: 150,
    b: 60,
    a: 255,
};
const BURN_TINT_AMOUNT: f32 = 0.25;
const CARD_PIXELS: i32 = 24;
const CARD_MAX_LOSS_PERCENT: i32 = 20;
const ARM_OUTLINE_CELLS: f32 = 1.6;
const ARM_SLEEVE_CELLS: f32 = 0.8;
const RIPPLE_ARC_WIDTH: i32 = 3;
const ROPE_SLACK: f32 = 0.5;
const ROPE_SAG_STEPS: u32 = 8;
const ROPE_SAMPLE_CELLS: f32 = 0.25;
const ROPE_SAG_PIECES: u32 = 8;
const ROPE_MIN_THICKNESS: f32 = 2.0;
const ROPE_OUTLINE: f32 = 1.0;
const ROPE_DETOUR_DEPTH: u32 = 6;
const ROPE_PUSH_PASSES: u32 = 4;
const ROPE_CLEARANCE_SLACK: f32 = 0.01;
const ROPE_DETOUR_LEAN: f32 = 0.05;
const HOOK_CELLS: f32 = 3.0;
const HOOK_MIN_SIDE: f32 = 4.0;
const BEAM_HALO_CELLS: f32 = 3.0;
const BEAM_HALO_ALPHA: f32 = 0.4;
const AIR_EDGE_CELLS: f32 = 0.2;
const AIR_EDGE_GAIN: f32 = 1.6;
const CLONE_TINT: Rgba = Rgba {
    r: 120,
    g: 200,
    b: 110,
    a: 255,
};
const CLONE_TICKS_PER_SECOND: u32 = 60;
const BUBBLE_TINT: char = 'u';
const TELEPORT_LIGHT: char = 'u';
const TELEPORT_DEEP: char = 'v';
const WARP_HALO_ALPHA: f32 = 0.45;
const WARP_CORE_ALPHA: f32 = 0.55;
const WARP_GHOST_ALPHA: f32 = 0.35;
const WARP_RING_FLATNESS: f32 = 0.35;
const HATCH_ROOF_ROWS: i32 = 9;
const BUBBLE_VEIL_ALPHA: f32 = 0.22;
const BUBBLE_EDGE_ALPHA: f32 = 0.8;
const BUBBLE_GLINT_ALPHA: f32 = 0.6;
const BUBBLE_FLASH_ALPHA: f32 = 0.85;
const LIGHT_LAYERS: [(f32, f32); 3] = [(1.8, 0.1), (1.2, 0.14), (0.7, 0.2)];

#[derive(Clone, Copy)]
pub(crate) struct Placement {
    pub(crate) team: usize,
    pub(crate) frame: usize,
    pub(crate) at: (i32, i32),
    pub(crate) zoom: f32,
    pub(crate) mirrored: bool,
}

impl Placement {
    pub(crate) fn neutral(frame: usize, at: (i32, i32), zoom: f32) -> Placement {
        Placement {
            team: 0,
            frame,
            at,
            zoom,
            mirrored: false,
        }
    }
}

pub struct BattleView {
    catalog: Catalog,
    sprites: Vec<Vec<Vec<Sprite>>>,
    look: Option<SpriteLook>,
    fog: Sprite,
    skins: Vec<Skin>,
    teams: Vec<Team>,
    unit_sprites: Vec<Vec<Vec<Sprite>>>,
    liquids: LiquidTints,
    scratch: RefCell<Scratch>,
}

pub(crate) type Anchors = Vec<(Struck, ViewRect, i32)>;

struct UnitTag {
    unit: u8,
    ahead: (i32, i32),
    hp_label: ViewRect,
    text: i32,
    tint: Rgba,
    marker: Option<i32>,
    aim: Option<(i32, i32)>,
}

#[derive(Default)]
struct Scratch {
    anchors: Anchors,
    pending: Vec<Pending>,
    rows: Vec<(i32, crate::liquids::Liquid)>,
    veil: Vec<(i32, Color)>,
    labels: Vec<ViewRect>,
    overheads: Vec<Overhead>,
    arrows: Vec<TargetArrow>,
    spots: Vec<(IRect, ViewRect)>,
}

#[derive(Clone, Copy)]
pub struct Blend<'a> {
    pub motion: &'a Motion,
    pub alpha: f32,
}

pub struct WorldFrame<'a> {
    pub game: &'a Game,
    pub label_scale: i32,
    pub camera: &'a Camera,
    pub viewport: ViewRect,
    pub effects: &'a Effects,
    pub tracker: &'a UnitTracker,
    pub particles: &'a Particles,
    pub ambience: &'a [Grain],
    pub blend: Option<Blend<'a>>,
    pub light: bool,
    pub seconds: f32,
    pub guide: Option<&'a GuideShape>,
    pub wall_preview: Option<&'a WallPreview>,
    pub girder_ring: Option<IVec2>,
    pub building_rings: Vec<(IVec2, i32)>,
    pub reticle: Option<IVec2>,
    pub palette: &'a RenderPalette,
    pub marks: &'a PowerMarks,
    pub reactions: &'a Reactions,
    pub chat_bubbles: &'a [BubbleSpec],
    pub animations: bool,
    pub ripples: &'a Ripples,
    pub readout: Option<Readout>,
    pub fine: Option<FineMarks>,
    pub pad_covers: &'a [ViewRect],
    pub sight: Option<Sight<'a>>,
    pub scale: i32,
}

fn emote_of_frame(emote: Emote) -> usize {
    emote as usize
}

impl BattleView {
    pub fn load(atlas: &mut SpriteAtlas, catalog: Catalog) -> Self {
        let sprites = SpriteId::ALL
            .into_iter()
            .map(|id| render_sprite(&catalog, atlas, id, None, &[]))
            .collect();
        let fog = atlas.insert(&fog_image());
        let mut view = Self {
            catalog,
            sprites,
            look: None,
            fog,
            skins: Vec::new(),
            teams: Vec::new(),
            unit_sprites: Vec::new(),
            liquids: LiquidTints::of(Look {
                season: Season::Printemps,
                holiday: None,
            }),
            scratch: RefCell::new(Scratch::default()),
        };
        view.set_skins(atlas, &default_skins(DISPLAYED_SEATS));
        view
    }

    pub fn set_liquids(&mut self, liquids: LiquidTints) {
        self.liquids = liquids;
    }

    pub fn reload(&mut self, atlas: &mut SpriteAtlas, catalog: Catalog) {
        self.catalog = catalog;
        for id in SpriteId::ALL {
            let old = std::mem::take(&mut self.sprites[id as usize]);
            self.sprites[id as usize] = render_sprite(&self.catalog, atlas, id, self.look, &old);
        }
        self.rebuild_unit_sprites(atlas, &unit_sprites());
    }

    pub fn set_skins(&mut self, atlas: &mut SpriteAtlas, skins: &[Skin]) {
        self.skins = skins.to_vec();
        self.teams = skins.iter().map(|skin| skin.color).collect();
        let seats = self.unit_sprites.len().max(skins.len());
        self.unit_sprites
            .resize_with(seats, || vec![Vec::new(); SpriteId::ALL.len()]);
        self.rebuild_unit_sprites(atlas, &unit_sprites());
    }

    fn rebuild_unit_sprites(&mut self, atlas: &mut SpriteAtlas, ids: &[SpriteId]) {
        for (player, id, images) in skin_images(&self.catalog, &self.skins, self.look, ids) {
            let old = std::mem::take(&mut self.unit_sprites[player][id as usize]);
            self.unit_sprites[player][id as usize] = images
                .iter()
                .enumerate()
                .map(|(frame, image)| atlas.store(old.get(frame), image))
                .collect();
        }
    }

    pub(crate) fn teams(&self) -> &[Team] {
        &self.teams
    }

    pub(crate) fn team_color(&self, player: u8) -> Rgba {
        player_color(&self.teams, player)
    }

    pub(crate) fn team_index(&self, player: u8) -> usize {
        team_of(&self.teams, player)
    }

    pub fn set_look(&mut self, atlas: &mut SpriteAtlas, look: SpriteLook) {
        if self.look == Some(look) {
            return;
        }
        let mut ids = changed_sprites(look);
        if let Some(previous) = self.look {
            ids.extend(changed_sprites(previous));
        }
        sf_core::sort_by_rank(&mut ids, |id| [*id as i64, 0, 0, 0]);
        ids.dedup();
        for &id in &ids {
            let old = std::mem::take(&mut self.sprites[id as usize]);
            self.sprites[id as usize] = render_sprite(&self.catalog, atlas, id, Some(look), &old);
        }
        self.look = Some(look);
        let unit_ids: Vec<SpriteId> = ids.into_iter().filter(|&id| is_unit_sprite(id)).collect();
        self.rebuild_unit_sprites(atlas, &unit_ids);
    }

    pub(crate) fn frames(&self, id: SpriteId, team: usize) -> &[Sprite] {
        let per_team = &self.sprites[id as usize];
        &per_team[team.min(per_team.len() - 1)]
    }

    fn draw_veil(
        d: &mut impl RaylibDraw,
        frames: &[Sprite],
        frame: usize,
        (at, zoom, mirrored): ((i32, i32), f32, bool),
        veil: &[(i32, Color)],
    ) {
        let sprite = &frames[frame % frames.len()];
        let (width, height) = (sprite.width() as f32, sprite.height());
        for &(from_bottom, tint) in veil {
            let row = height - from_bottom;
            if !(0..height).contains(&row) {
                continue;
            }
            let top = (row as f32 * zoom).round() as i32;
            let bottom = ((row + 1) as f32 * zoom).round() as i32;
            let part = Rectangle::new(0.0, row as f32, width, 1.0);
            let target = Rectangle::new(
                at.0 as f32,
                (at.1 + top) as f32,
                width * zoom,
                (bottom - top) as f32,
            );
            sprite.draw_part(d, part, target, mirrored, tint);
        }
    }

    pub(crate) fn animation(&self, id: SpriteId, tick: u64) -> usize {
        animation_frame(tick, self.catalog.timing(id), self.frames(id, 0).len())
    }

    pub fn draw_world(&self, d: &mut impl RaylibDraw, ui: &UiResources, frame: &WorldFrame) {
        let game = frame.game;
        let zoom = frame.camera.zoom;
        let viewport = &frame.viewport;
        let to_screen = |cell: (i32, i32)| {
            let point = frame.camera.cell_to_screen(cell, (viewport.w, viewport.h));
            (point.0 + viewport.x, point.1 + viewport.y)
        };
        let tick = game.tick();
        let gap = zoom.round() as i32;
        let label_scale = frame.label_scale;
        let mut scratch = self.scratch.borrow_mut();
        let scratch = &mut *scratch;
        draw_stats::section(Category::Particles);
        self.draw_grains(d, frame.ambience, zoom, &to_screen);
        draw_stats::section(Category::Effects);
        self.draw_ripples(d, frame.ripples, zoom, &to_screen);
        draw_stats::section(Category::Units);
        let bay_row = cargo_bay_row(game.world().height());
        self.draw_crates(d, frame, &to_screen);
        scratch.labels.clear();
        scratch.anchors.clear();
        scratch.arrows.clear();
        scratch.spots.clear();
        self.draw_vehicles(d, ui, frame, &mut scratch.pending, &to_screen);
        self.draw_mines(d, game, tick, zoom, &to_screen);
        self.draw_rope(d, frame, &to_screen);
        self.draw_warps(d, frame.effects, zoom, &to_screen);
        self.draw_departures(d, frame, &to_screen);
        self.draw_leaps(d, frame, &to_screen);
        self.draw_casts(d, frame.effects.staging(), zoom, &to_screen);
        scratch.overheads.clear();
        let mut tags: Vec<UnitTag> = Vec::new();
        self.draw_foundations(d, frame, &to_screen);
        self.draw_buildings(d, ui, frame, &mut scratch.pending, &to_screen);
        if let Some(preview) = frame.wall_preview {
            draw_wall_preview(d, preview, frame, &to_screen);
        }
        let sight = frame.sight.as_ref();
        let units_draw = sf_profile::span(Name::UnitsDraw);
        for unit in game.units() {
            if !unit.exposed() {
                continue;
            }
            let active = game.active_unit() == Some(unit.id) && game.phase() == Phase::Action;
            let reaction = frame.reactions.of(unit.id).filter(|_| unit.alive);
            let mood = reaction.map(|reaction| reaction.mood);
            let rect = unit.rect();
            liquid_rows_into(game.world(), rect, &mut scratch.rows);
            let buoy = buoy_row(unit, &scratch.rows);
            let pose = UnitPose {
                alive: unit.alive,
                motion: unit.motion,
                rising: unit.vel.y.signum() < 0,
                moving: frame.tracker.is_moving(unit.id, tick),
                aiming: active,
                hurt: frame.tracker.is_hurt(unit.id, tick),
                in_water: unit.alive && surroundings(game.world(), rect).in_water,
                floating: buoy.is_some(),
                mood,
            };
            let alpha = frame.blend.map_or(0.0, |blend| blend.alpha);
            let moment = Moment {
                tracker: frame.tracker,
                alpha,
                seconds: frame.seconds,
                animated: frame.animations,
            };
            let shock = (unit.alive && unit.shocked()).then(|| shock_look(tick, frame.animations));
            let held = carried_weapon(game, unit, buoy.is_some())
                .filter(|_| shock.is_none())
                .map(|weapon| (weapon, held_pose(&held_input(game, unit, weapon, &moment))));
            let mut id = unit_sprite(&pose);
            let body_frame = held
                .filter(|_| matches!(id, SpriteId::UnitIdle | SpriteId::UnitAim))
                .map(|(_, held)| {
                    id = held.body;
                    held.body_frame
                });
            let skeleton = shock.and_then(|shock| shock.skeleton);
            if skeleton.is_some() {
                id = SpriteId::UnitShocked;
            }
            let (width, height) = self.sprite_size(id);
            let center_x = (rect.min_x + rect.max_x + 1) / 2;
            let lead = frame.blend.map_or((0.0, 0.0), |blend| {
                blend.motion.unit_lead(unit, blend.alpha)
            });
            let fraction = if unit.motion == UnitMotion::Parachute {
                let (x, y) = (unit.pos.x.to_f32(), unit.pos.y.to_f32());
                (x - x.floor(), y - y.floor())
            } else {
                (0.0, 0.0)
            };
            let drift = (lead.0 + fraction.0, lead.1 + fraction.1);
            let swing = canopy_visible(unit.motion, unit.alive, rect.min_y, bay_row).then(|| {
                let strength = drawn_strength(
                    opened_rows(rect.min_y, bay_row),
                    clearance(game.world(), center_x, rect.max_y + 1),
                    drift.1,
                );
                sway(sway_ticks(tick, alpha), unit.id, strength, frame.animations)
            });
            let offset = swing.map_or((0.0, 0.0), |swing| swing.offset);
            let ahead = pixel_offset((drift.0 + offset.0, drift.1 + offset.1), zoom);
            let base = to_screen((center_x - width / 2, rect.max_y + 1 - height));
            let wall_shift = if unit.motion == UnitMotion::Climbing {
                unit.facing.sign() * zoom.round() as i32
            } else {
                0
            };
            let lift = buoy.map_or(0, |surface| buoy_lift(rect, surface));
            let origin = drawn_origin(base, ahead, wall_shift, lift, zoom);
            let team = self.team_index(unit.player);
            let shake = match (reaction, frame.animations) {
                (Some(reaction), true) => pose_offset(reaction.mood, reaction.age),
                _ => (0.0, 0.0),
            };
            let weary = unit.alive && idle::weary(unit.hp, game.settings().unit_hp);
            let resting = id == SpriteId::UnitIdle;
            let gaze = (resting && game.active_unit() != Some(unit.id))
                .then(|| {
                    let watched = game
                        .active_unit()
                        .and_then(|active| game.units().get(usize::from(active)))
                        .map(|active| active.pos.x.floor());
                    let still = frame.tracker.still_seconds(unit.id, tick);
                    idle::gaze(
                        unit.id,
                        (unit.pos.x.floor(), watched),
                        still,
                        frame.animations,
                    )
                })
                .flatten();
            let mirrored = gaze.unwrap_or(unit.facing) == Facing::Left;
            let pose_frame = match swing {
                Some(swing) if id == SpriteId::UnitFall => load_frame(swing.frame, mirrored),
                _ => skeleton.or(body_frame).unwrap_or_else(|| {
                    if resting {
                        idle::breath(unit.id, frame.seconds, weary, frame.animations)
                    } else {
                        self.animation(id, tick)
                    }
                }),
            };
            let tremor = shock.map_or(0, |shock| shock.jitter) * zoom.round() as i32;
            let placement = Placement {
                team,
                frame: pose_frame,
                at: (
                    origin.0 + (shake.0 * zoom).round() as i32 + tremor,
                    origin.1 + (shake.1 * zoom).round() as i32,
                ),
                zoom,
                mirrored,
            };
            let canopy_top = swing.map(|swing| {
                self.draw_canopy(d, swing.frame, placement.at, width, zoom, Some(unit.player))
            });
            let bottom_row = rect.max_y + 1 + lift;
            scratch.veil.clear();
            scratch.veil.extend(
                scratch
                    .rows
                    .iter()
                    .map(|&(row, liquid)| (bottom_row - row, color(self.liquids.veil(liquid)))),
            );
            let arriving = frame.effects.materialising(unit.id);
            if let Some(fill) = arriving {
                let rows = self
                    .skinned_frames(unit.player, id)
                    .unwrap_or_else(|| self.frames(id, team))[0]
                    .height();
                let filled = (fill * rows as f32).ceil() as i32;
                let tint = teleport_light();
                scratch.veil.clear();
                scratch
                    .veil
                    .extend((1..=filled).map(|row| (row, color(tint))));
            }
            let look = UnitLook {
                tint: match arriving {
                    Some(_) => color(faded(teleport_light(), WARP_GHOST_ALPHA)),
                    None => burn_tint(unit.alive && unit.burning()),
                },
                veil: &scratch.veil,
            };
            let in_hand = held.filter(|(_, held)| held.visible && arriving.is_none());
            let behind =
                in_hand.is_some_and(|(weapon, held)| passes_behind(weapon, &held, unit.facing));
            if let Some((weapon, held)) = in_hand.filter(|_| behind) {
                self.draw_held(d, (unit.player, weapon), &held, &placement, look.tint);
            }
            if shock.is_some() {
                self.draw_tinted(d, id, &placement, look.tint);
            } else {
                self.draw_unit(d, id, unit.player, &placement, &look);
            }
            if let Some((weapon, held)) = in_hand.filter(|_| !behind) {
                self.draw_held(d, (unit.player, weapon), &held, &placement, look.tint);
            }
            let upright = matches!(id, SpriteId::UnitIdle | SpriteId::UnitHold);
            if upright && arriving.is_none() {
                if idle::blinking(unit.id, frame.seconds, frame.animations) {
                    draw_blink(d, &placement, width);
                }
                if let Some(fallen) =
                    idle::sweat_drop(unit.id, frame.seconds, weary, frame.animations)
                {
                    draw_sweat(d, &placement, width, fallen);
                }
            }
            if active && game.charging() && game.selected_weapon().spec().aiming.charges() {
                let center = origin.0 + (width as f32 * zoom / 2.0).round() as i32;
                let top = origin.1 + (height as f32 * zoom).round() as i32 + gap;
                let rects = gauge_rects(
                    center,
                    top,
                    zoom,
                    game.power(),
                    frame.marks.mark(unit.player),
                );
                for (rect, tint) in [
                    (&rects.frame, theme().background),
                    (&rects.track, theme().button),
                    (&rects.fill, gauge_tint(power_fraction(game.power()))),
                ] {
                    d.draw_rectangle(rect.x, rect.y, rect.w, rect.h, color(tint));
                }
                if frame.readout.is_some() {
                    for notch in gauge_notches(&rects.track, zoom) {
                        let tint = color(theme().background);
                        d.draw_rectangle(notch.x, notch.y, notch.w, notch.h, tint);
                    }
                }
                if let Some(mark) = &rects.mark {
                    d.draw_rectangle(mark.x, mark.y, mark.w, mark.h, color(theme().text));
                }
            }
            let marked = game.active_unit() == Some(unit.id)
                && matches!(game.phase(), Phase::TurnIntro | Phase::Action);
            if unit.alive {
                let label = StackText::<12>::of(format_args!("{}", unit.hp));
                let label = label.as_str();
                let label_width = ui.text_width(label, label_scale);
                let hp_label = hp_label_rect(
                    origin,
                    (width as f32 * zoom).round() as i32,
                    canopy_top,
                    (label_width, ui.text_size(label_scale)),
                    gap,
                );
                tags.push(UnitTag {
                    unit: unit.id,
                    ahead,
                    hp_label,
                    text: unit.hp,
                    tint: self.team_color(unit.player),
                    marker: marked.then(|| origin.0 + (width as f32 * zoom / 2.0).round() as i32),
                    aim: sight
                        .filter(|sight| sight.aims_at(rect))
                        .map(|_| body_center(origin, (width, height), zoom)),
                });
            }
        }
        drop(units_draw);
        let outline_gap = hp_label_style(theme().text, label_scale).gap;
        let heads: Vec<Head> = tags
            .iter()
            .map(|tag| Head {
                unit: tag.unit,
                number: outlined(tag.hp_label, outline_gap),
                marker: tag
                    .marker
                    .map(|center| marker_zone(center, tag.hp_label.y - gap, zoom)),
                aim: tag.aim,
            })
            .collect();
        let stacked = stack_heads(&heads, game.active_unit(), sight, &mut scratch.labels);
        for (tag, stacked) in tags.iter().zip(&stacked) {
            let lift = stacked.lift;
            scratch.arrows.extend(stacked.arrow);
            let hp_label = tag.hp_label.shifted(0, -lift);
            let position = (hp_label.x, hp_label.y);
            let label = StackText::<12>::of(format_args!("{}", tag.text));
            let style = hp_label_style(tag.tint, label_scale);
            draw_outlined(d, ui, label.as_str(), position, style);
            scratch.overheads.push(Overhead {
                unit: tag.unit,
                ahead: tag.ahead,
            });
            scratch
                .anchors
                .push((Struck::Unit(tag.unit), hp_label, lift));
            if let Some(center_x) = tag.marker.filter(|_| tag.aim.is_none()) {
                let at = (center_x, position.1 - gap);
                self.draw_marker(d, at, (zoom, frame.seconds), tag.tint);
            }
        }
        let walker_tags = (&mut scratch.rows, &mut scratch.labels);
        self.draw_walkers(d, ui, frame, walker_tags, &to_screen);
        let tags_into = (&mut scratch.labels, &mut scratch.anchors);
        let aimed_into = (sight, &mut scratch.arrows, &mut scratch.spots);
        self.draw_pending(d, ui, frame, &mut scratch.pending, tags_into, aimed_into);
        if let Some(sight) = sight {
            aim_at_the_rest(
                sight,
                game,
                &mut scratch.labels,
                &mut scratch.arrows,
                &|area| {
                    let from = to_screen((area.min_x, area.min_y));
                    let to = to_screen((area.max_x + 1, area.max_y + 1));
                    ViewRect {
                        x: from.0,
                        y: from.1,
                        w: to.0 - from.0,
                        h: to.1 - from.1,
                    }
                },
            );
        }
        self.draw_shields(d, frame, &to_screen);
        for projectile in game.projectiles() {
            let id = projectile_sprite(projectile.weapon, projectile.load);
            let (width, height) = self.sprite_size(id);
            let cell = projectile.pos.floor();
            let ahead = frame.blend.map_or((0, 0), |blend| {
                pixel_offset(blend.motion.projectile_lead(projectile, blend.alpha), zoom)
            });
            let base = to_screen((cell.x - width / 2, cell.y - height / 2));
            let origin = (base.0 + ahead.0, base.1 + ahead.1);
            let frame_index =
                projectile_frame(id, tick, self.catalog.timing(id), self.frames(id, 0).len());
            let placement = Placement::neutral(frame_index, origin, zoom);
            self.draw_turned(d, id, &placement, projectile_turn(projectile));
        }
        self.draw_building_attacks(d, frame, &to_screen);
        self.draw_flyovers(d, frame, &to_screen);
        draw_stats::section(Category::Effects);
        self.draw_air_trails(d, frame.effects, zoom, &to_screen);
        self.draw_beams(d, frame.effects, zoom, &to_screen);
        if let Some(guide) = frame.guide {
            self.draw_guide(d, guide, zoom, &to_screen);
        }
        if let Some(center) = frame.girder_ring {
            draw_range_ring(d, (center, GIRDER_RANGE), zoom, &to_screen);
        }
        for &ring in &frame.building_rings {
            draw_range_ring(d, ring, zoom, &to_screen);
        }
        if shows_crosshair(frame.wall_preview) {
            self.draw_crosshair(d, game, frame.reticle, zoom, &to_screen);
        }
        draw_stats::section(Category::Particles);
        self.draw_grains(d, frame.particles.grains(), zoom, &to_screen);
        draw_stats::section(Category::Effects);
        if frame.light {
            self.draw_lights(d, frame.effects, zoom, &to_screen);
        }
        self.draw_waves(d, frame.effects.staging(), zoom, &to_screen);
        self.draw_readout(d, ui, frame, &mut scratch.labels, &to_screen);
        let above = (scratch.overheads.as_slice(), scratch.labels.as_slice());
        self.draw_bubbles(d, ui, frame, above, &to_screen);
        for floater in frame.effects.floaters() {
            let (x, y) = to_screen((floater.x, floater.y.round() as i32));
            let scale = label_scale + i32::from(floater.large);
            let size = ui.text_width(floater.text, scale);
            let label = floater.struck.and_then(|struck| {
                scratch
                    .anchors
                    .iter()
                    .find(|(target, ..)| *target == struck)
                    .map(|&(_, label, lift)| (label, lift))
            });
            let height = ui.text_size(scale);
            let at = (x - size / 2, floater_top(y - height, height, label));
            let tint = match floater.tone {
                Tone::Gain => theme().accent,
                Tone::Damage => theme().danger,
            };
            draw_outlined(
                d,
                ui,
                floater.text,
                at,
                OutlineStyle {
                    scale,
                    gap: scale,
                    tint: faded(tint, floater.alpha),
                    outline: faded(theme().background, floater.alpha),
                },
            );
        }
        for ring in frame.effects.rings() {
            let center = to_screen((ring.x, ring.y));
            let tint = match ring.phase {
                RingPhase::White => theme().text,
                RingPhase::Orange => theme().button_pressed,
            };
            let radius = ring.radius * zoom;
            d.draw_circle_lines(center.0, center.1, radius, color(tint));
            d.draw_circle_lines(center.0, center.1, radius - 1.0, color(tint));
        }
    }
}
