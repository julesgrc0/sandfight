use crate::aim_guide::{
    GuideShape, PowerMarks, gauge_rects, gauge_tint, guide_dots, power_fraction, power_percent,
    shows_crosshair, wall_strips,
};
use crate::camera::Camera;
use crate::draw_stats::{self, Category};
use crate::effects::{Effects, RingPhase, Shade, Tone, Warp};
use crate::fast_forward::RATES;
use crate::gfx::{color, draw_segment, faded, mixed};
use crate::held::{
    HELD_SCALE, HeldPose, Moment, carried_weapon, grip, grip_pixel, held_input, held_pose,
    passes_behind, shoulder,
};
use crate::hud::{
    AmmoLabel, HudLayout, bar_width, cell_cover, locked_label, menu_weapon, team_bars, team_totals,
    timer_seconds, vehicle_readout, wind_bar,
};
use crate::hud_anim::{BarAnim, HudAnim};
use crate::interp::{Motion, pixel_offset};
use crate::layout::{PAD, ROW, Rect as ViewRect};
use crate::liquids::{LiquidTints, buoy_lift, buoy_row, liquid_rows_into};
use crate::look::Look;
use crate::parachute::{
    canopy_visible, clearance, drawn_strength, load_frame, sway, sway_strength, sway_ticks,
};
use crate::particles::Particles;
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
    UnitPose, UnitTracker, animation_frame, card_sprite, crate_sprite, crosshair_cell, held_sprite,
    projectile_sprite, unit_sprite,
};
use crate::stack_text::StackText;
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
use sf_core::IVec2;
use sf_game::{
    Aiming, BOMBER_HEIGHT, CARGO_HEIGHT, CRATE_FALL_TICKS, CRATE_SIZE, Cargo, Emerging, Facing,
    Flyover, FlyoverKind, Game, JET_HEIGHT, Load, Motion as UnitMotion, PARACHUTE_OPEN_TICKS,
    Phase, Season, UNIT_HEIGHT, Unit, Vehicle, WeaponCategory, WeaponKind, cargo_bay_row,
    cargo_top, rope_center,
};
use sf_profile::Name;
use sf_sim::{Material, RenderPalette};
use std::cell::{Ref, RefCell};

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

pub struct BubbleFace<'a> {
    pub emote: Emote,
    pub line: Option<&'a str>,
    pub alpha: f32,
}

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

#[derive(Default)]
struct Scratch {
    rows: Vec<(i32, crate::liquids::Liquid)>,
    veil: Vec<(i32, Color)>,
    labels: Vec<ViewRect>,
    overheads: Vec<Overhead>,
}

pub fn burn_tint(burning: bool) -> Color {
    if burning {
        color(mixed(Rgba::hex(0xffffff), BURN_TINT, BURN_TINT_AMOUNT))
    } else {
        Color::WHITE
    }
}

fn teleport_light() -> Rgba {
    palette_color(TELEPORT_LIGHT).unwrap_or(theme().text)
}

struct UnitLook<'a> {
    tint: Color,
    veil: &'a [(i32, Color)],
}

fn render_sprite(
    catalog: &Catalog,
    atlas: &mut SpriteAtlas,
    id: SpriteId,
    look: Option<SpriteLook>,
    old: &[Vec<Sprite>],
) -> Vec<Vec<Sprite>> {
    let sprite = catalog.sprite(id);
    let mut teams: Vec<Option<Team>> = Team::ALL.into_iter().map(Some).collect();
    if !sprite.uses_team() {
        teams.truncate(1);
    } else if is_vehicle_sprite(id) {
        teams.push(None);
    }
    teams
        .iter()
        .enumerate()
        .map(|(index, &team)| {
            let old = old.get(index);
            (0..sprite.frames.len())
                .map(|frame| {
                    let image = match (team, look) {
                        (Some(team), Some(look)) => styled(catalog, id, frame, team, look),
                        (Some(team), None) => catalog.render(id, frame, team),
                        (None, _) => sprite.render_in(frame, NEUTRAL_TEAM),
                    };
                    atlas.store(old.and_then(|frames| frames.get(frame)), &image)
                })
                .collect()
        })
        .collect()
}

fn is_vehicle_sprite(id: SpriteId) -> bool {
    matches!(
        id,
        SpriteId::TankBody | SpriteId::TankTurret | SpriteId::HelicopterBody
    )
}

#[derive(Clone, Copy)]
pub struct Blend<'a> {
    pub motion: &'a Motion,
    pub alpha: f32,
}

pub struct WorldFrame<'a> {
    pub game: &'a Game,
    pub camera: &'a Camera,
    pub viewport: ViewRect,
    pub effects: &'a Effects,
    pub tracker: &'a UnitTracker,
    pub particles: &'a Particles,
    pub blend: Option<Blend<'a>>,
    pub light: bool,
    pub seconds: f32,
    pub guide: Option<&'a GuideShape>,
    pub wall_preview: Option<&'a [IVec2]>,
    pub palette: &'a RenderPalette,
    pub marks: &'a PowerMarks,
    pub reactions: &'a Reactions,
    pub chat_bubbles: &'a [BubbleSpec],
    pub animations: bool,
    pub ripples: &'a Ripples,
    pub scale: i32,
}

fn draw_wall_preview(
    d: &mut impl RaylibDraw,
    cells: &[IVec2],
    frame: &WorldFrame,
    to_screen: &impl Fn((i32, i32)) -> (i32, i32),
) {
    for strip in wall_strips(cells, frame.game.world().seed(), frame.palette) {
        let from = to_screen((strip.at.x, strip.at.y));
        let to = to_screen((strip.at.x + strip.length, strip.at.y + 1));
        d.draw_rectangle(
            from.0,
            from.1,
            to.0 - from.0,
            to.1 - from.1,
            color(strip.tint),
        );
    }
}

struct OutlineStyle {
    scale: i32,
    gap: i32,
    tint: Rgba,
    outline: Rgba,
}

fn hp_label_fill(team: Rgba) -> Rgba {
    mixed(team, theme().text, 0.35)
}

fn hp_label_style(team: Rgba, scale: i32) -> OutlineStyle {
    OutlineStyle {
        scale,
        gap: scale,
        tint: hp_label_fill(team),
        outline: theme().background,
    }
}

pub(crate) fn world_text_scale(interface_scale: i32) -> i32 {
    interface_scale.max(1)
}

fn outline_offsets(gap: i32) -> [(i32, i32); 4] {
    [(-gap, 0), (gap, 0), (0, -gap), (0, gap)]
}

fn draw_outlined(
    d: &mut impl RaylibDraw,
    ui: &UiResources,
    text: &str,
    at: (i32, i32),
    style: OutlineStyle,
) {
    for (dx, dy) in outline_offsets(style.gap) {
        ui.draw_text(d, text, (at.0 + dx, at.1 + dy), style.scale, style.outline);
    }
    ui.draw_text(d, text, at, style.scale, style.tint);
}

fn hp_label_top(unit_top: i32, canopy_top: Option<i32>, text_height: i32, gap: i32) -> i32 {
    canopy_top.map_or(unit_top, |canopy| canopy.min(unit_top)) - text_height - gap
}

pub(crate) fn hp_label_rect(
    origin: (i32, i32),
    unit_width: i32,
    canopy_top: Option<i32>,
    (width, height): (i32, i32),
    gap: i32,
) -> ViewRect {
    ViewRect {
        x: origin.0 + unit_width / 2 - width / 2,
        y: hp_label_top(origin.1, canopy_top, height, gap),
        w: width,
        h: height,
    }
}

pub(crate) fn outlined(rect: ViewRect, by: i32) -> ViewRect {
    ViewRect {
        x: rect.x - by,
        y: rect.y - by,
        w: rect.w + 2 * by,
        h: rect.h + 2 * by,
    }
}

struct Overhead {
    unit: u8,
    ahead: (i32, i32),
    hp_label: ViewRect,
}

pub struct HudFrame<'a> {
    pub game: &'a Game,
    pub layout: &'a HudLayout,
    pub screen: (i32, i32),
    pub scale: i32,
    pub anim: &'a HudAnim,
    pub menu_cursor: Option<usize>,
    pub pointer: (f32, f32),
    pub pointer_down: bool,
    pub spectator: Option<BarView>,
    pub chat: Option<ChatMenuView<'a>>,
    pub feed: &'a [FeedLine],
    pub feed_origin: (i32, i32),
}

pub struct ChatMenuView<'a> {
    pub layout: &'a ChatMenuLayout,
    pub cursor: Option<usize>,
}

fn fog_image() -> RgbaImage {
    let mut shades: Vec<Rgba> = PALETTE
        .iter()
        .map(|(_, shade)| *shade)
        .filter(|shade| shade.a == 255)
        .collect();
    shades.sort_by_key(|shade| shade.luma());
    shades.truncate(FOG_SHADES);
    let mut image = RgbaImage::new(FOG_SIZE, FOG_SIZE);
    for y in 0..FOG_SIZE {
        for x in 0..FOG_SIZE {
            let noise = x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663);
            let pick = (noise ^ (noise >> 7)) as usize % shades.len();
            image.set(x, y, shades[pick]);
        }
    }
    image
}

pub fn marker_points(center_x: i32, bottom_y: i32, zoom: f32, seconds: f32) -> [(i32, i32); 3] {
    let phase = std::f32::consts::TAU * seconds / MARKER_BOB_SECONDS;
    let bob = ((0.5 - 0.5 * phase.cos()) * zoom).round() as i32;
    let half = (MARKER_HALF_WIDTH as f32 * zoom).round() as i32;
    let tip = bottom_y - bob;
    let top = tip - (MARKER_HEIGHT as f32 * zoom).round() as i32;
    [
        (center_x, tip),
        (center_x + half, top),
        (center_x - half, top),
    ]
}

pub fn rope_points(
    anchors: &[(f32, f32)],
    end: (f32, f32),
    free: f32,
    blocked: impl Fn((i32, i32)) -> bool,
) -> Vec<(f32, f32)> {
    let mut points = anchors.to_vec();
    let Some(&last) = anchors.last() else {
        return points;
    };
    let slack = free - segment_length(last, end);
    if slack >= ROPE_SLACK {
        let sagging = (1..=ROPE_SAG_STEPS)
            .rev()
            .map(|step| slack / 2.0 * step as f32 / ROPE_SAG_STEPS as f32)
            .map(|depth| sag_curve(last, end, depth))
            .find(|curve| stays_clear(last, curve, &blocked));
        if let Some(curve) = sagging {
            points.extend(curve);
            return points;
        }
    }
    points.push(end);
    points
}

pub fn rope_reach(zoom: f32) -> f32 {
    (rope_thickness(zoom) / 2.0 + ROPE_OUTLINE) / zoom
}

pub fn clear_of_terrain(
    points: &[(f32, f32)],
    reach: f32,
    blocked: impl Fn((i32, i32)) -> bool,
) -> Vec<(f32, f32)> {
    let Some((&end, body)) = points.split_last() else {
        return Vec::new();
    };
    let moved: Vec<(f32, f32)> = body
        .iter()
        .map(|&point| pushed_out(point, reach, &blocked))
        .chain([end])
        .collect();
    let mut route = vec![moved[0]];
    for pair in moved.windows(2) {
        detour(
            pair[0],
            pair[1],
            reach,
            &blocked,
            ROPE_DETOUR_DEPTH,
            &mut route,
        );
    }
    route
}

fn cells_around(point: (f32, f32), reach: f32) -> impl Iterator<Item = (i32, i32)> {
    let low = move |value: f32| (value - reach).floor() as i32;
    let high = move |value: f32| (value + reach).floor() as i32;
    (low(point.1)..=high(point.1))
        .flat_map(move |y| (low(point.0)..=high(point.0)).map(move |x| (x, y)))
}

fn closest_in_cell(point: (f32, f32), cell: (i32, i32)) -> (f32, f32) {
    (
        point.0.clamp(cell.0 as f32, cell.0 as f32 + 1.0),
        point.1.clamp(cell.1 as f32, cell.1 as f32 + 1.0),
    )
}

fn pushed_out(
    mut point: (f32, f32),
    reach: f32,
    blocked: &impl Fn((i32, i32)) -> bool,
) -> (f32, f32) {
    for _ in 0..ROPE_PUSH_PASSES {
        let mut low = (0.0f32, 0.0f32);
        let mut high = (0.0f32, 0.0f32);
        for cell in cells_around(point, reach).filter(|&cell| blocked(cell)) {
            let near = closest_in_cell(point, cell);
            let gap = segment_length(near, point);
            if gap > 0.0 && gap < reach {
                let share = (reach - gap) / gap;
                let push = ((point.0 - near.0) * share, (point.1 - near.1) * share);
                low = (low.0.min(push.0), low.1.min(push.1));
                high = (high.0.max(push.0), high.1.max(push.1));
            }
        }
        if low == (0.0, 0.0) && high == (0.0, 0.0) {
            break;
        }
        point = (point.0 + low.0 + high.0, point.1 + low.1 + high.1);
    }
    point
}

fn distance_to_segment(point: (f32, f32), from: (f32, f32), to: (f32, f32)) -> f32 {
    let along = (to.0 - from.0, to.1 - from.1);
    let length = along.0 * along.0 + along.1 * along.1;
    let t = if length > 0.0 {
        (((point.0 - from.0) * along.0 + (point.1 - from.1) * along.1) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    segment_length(point, (from.0 + along.0 * t, from.1 + along.1 * t))
}

fn crosses_cell(from: (f32, f32), to: (f32, f32), cell: (i32, i32)) -> bool {
    let mut span = (0.0f32, 1.0f32);
    for (start, delta, low) in [
        (from.0, to.0 - from.0, cell.0 as f32),
        (from.1, to.1 - from.1, cell.1 as f32),
    ] {
        if delta == 0.0 {
            if start < low || start > low + 1.0 {
                return false;
            }
        } else {
            let first = (low - start) / delta;
            let second = (low + 1.0 - start) / delta;
            span = (span.0.max(first.min(second)), span.1.min(first.max(second)));
        }
    }
    span.0 <= span.1
}

fn segment_gap(from: (f32, f32), to: (f32, f32), cell: (i32, i32)) -> f32 {
    if crosses_cell(from, to, cell) {
        return 0.0;
    }
    let ends = [from, to]
        .into_iter()
        .map(|end| segment_length(end, closest_in_cell(end, cell)));
    let (x, y) = (cell.0 as f32, cell.1 as f32);
    let corners = [(x, y), (x + 1.0, y), (x, y + 1.0), (x + 1.0, y + 1.0)]
        .into_iter()
        .map(|corner| distance_to_segment(corner, from, to));
    ends.chain(corners).fold(f32::MAX, f32::min)
}

fn intruders(
    from: (f32, f32),
    to: (f32, f32),
    reach: f32,
    blocked: &impl Fn((i32, i32)) -> bool,
) -> Vec<((i32, i32), f32)> {
    let steps = segment_length(from, to).ceil().max(1.0) as u32;
    let mut found: Vec<((i32, i32), f32)> = Vec::new();
    for step in 0..=steps {
        let t = step as f32 / steps as f32;
        let sample = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
        for cell in cells_around(sample, reach + 0.5) {
            if found.iter().any(|&(known, _)| known == cell) || !blocked(cell) {
                continue;
            }
            let ends = [from, to].map(|end| segment_length(end, closest_in_cell(end, cell)));
            let allowed = reach.min(ends[0]).min(ends[1]);
            let gap = segment_gap(from, to, cell);
            if gap < allowed - ROPE_CLEARANCE_SLACK {
                found.push((cell, gap));
            }
        }
    }
    found
}

fn detour_point(
    from: (f32, f32),
    to: (f32, f32),
    reach: f32,
    cells: &[((i32, i32), f32)],
    blocked: &impl Fn((i32, i32)) -> bool,
) -> Option<(f32, f32)> {
    let length = segment_length(from, to);
    if length <= 0.0 {
        return None;
    }
    let normal = ((from.1 - to.1) / length, (to.0 - from.0) / length);
    let center = |cell: (i32, i32)| (cell.0 as f32 + 0.5, cell.1 as f32 + 0.5);
    let &(deepest, _) = cells.iter().min_by(|a, b| a.1.total_cmp(&b.1))?;
    let inside = center(deepest);
    let offset = (from.0 - inside.0) * normal.0 + (from.1 - inside.1) * normal.1;
    let side = if offset < 0.0 { -1.0 } else { 1.0 };
    let outward = (normal.0 * side, normal.1 * side);
    let height = |cell: (i32, i32)| {
        let at = center(cell);
        at.0 * outward.0 + at.1 * outward.1
    };
    let &(extreme, _) = cells
        .iter()
        .max_by(|a, b| height(a.0).total_cmp(&height(b.0)))?;
    let lean = |value: f32| {
        if value.abs() < ROPE_DETOUR_LEAN {
            0.0
        } else {
            value.signum()
        }
    };
    let corner = center(extreme);
    let away = 0.5 + reach;
    let point = pushed_out(
        (
            corner.0 + lean(outward.0) * away,
            corner.1 + lean(outward.1) * away,
        ),
        reach,
        blocked,
    );
    let moved = segment_length(point, from) > ROPE_CLEARANCE_SLACK
        && segment_length(point, to) > ROPE_CLEARANCE_SLACK;
    moved.then_some(point)
}

fn detour(
    from: (f32, f32),
    to: (f32, f32),
    reach: f32,
    blocked: &impl Fn((i32, i32)) -> bool,
    depth: u32,
    route: &mut Vec<(f32, f32)>,
) {
    let cells = intruders(from, to, reach, blocked);
    let around = (depth > 0 && !cells.is_empty())
        .then(|| detour_point(from, to, reach, &cells, blocked))
        .flatten();
    match around {
        Some(point) => {
            detour(from, point, reach, blocked, depth - 1, route);
            detour(point, to, reach, blocked, depth - 1, route);
        }
        None => route.push(to),
    }
}

fn sag_curve(from: (f32, f32), to: (f32, f32), depth: f32) -> Vec<(f32, f32)> {
    (1..=ROPE_SAG_PIECES)
        .map(|piece| {
            let t = piece as f32 / ROPE_SAG_PIECES as f32;
            (
                from.0 + (to.0 - from.0) * t,
                from.1 + (to.1 - from.1) * t + depth * 4.0 * t * (1.0 - t),
            )
        })
        .collect()
}

fn stays_clear(
    start: (f32, f32),
    curve: &[(f32, f32)],
    blocked: impl Fn((i32, i32)) -> bool,
) -> bool {
    let mut from = start;
    curve.iter().all(|&to| {
        let samples = (segment_length(from, to) / ROPE_SAMPLE_CELLS)
            .ceil()
            .max(1.0) as u32;
        let clear = (1..=samples).all(|sample| {
            let t = sample as f32 / samples as f32;
            let x = from.0 + (to.0 - from.0) * t;
            let y = from.1 + (to.1 - from.1) * t;
            !blocked((x.floor() as i32, y.floor() as i32))
        });
        from = to;
        clear
    })
}

fn segment_length(from: (f32, f32), to: (f32, f32)) -> f32 {
    (to.0 - from.0).hypot(to.1 - from.1)
}

pub fn rope_thickness(zoom: f32) -> f32 {
    zoom.max(ROPE_MIN_THICKNESS)
}

pub fn drawn_rope_length(free: f32, last: (f32, f32), body: (f32, f32), end: (f32, f32)) -> f32 {
    free - segment_length(last, body) + segment_length(last, end)
}

pub fn thrown_rope(points: &[(f32, f32)], progress: f32) -> Vec<(f32, f32)> {
    let total: f32 = points
        .windows(2)
        .map(|pair| segment_length(pair[0], pair[1]))
        .sum();
    let mut left = total * progress.clamp(0.0, 1.0);
    let mut from_unit = points.iter().rev();
    let Some(&start) = from_unit.next() else {
        return Vec::new();
    };
    let mut drawn = vec![start];
    let mut previous = start;
    for &point in from_unit {
        let length = segment_length(previous, point);
        if length >= left {
            let t = if length > 0.0 { left / length } else { 0.0 };
            drawn.push((
                previous.0 + (point.0 - previous.0) * t,
                previous.1 + (point.1 - previous.1) * t,
            ));
            break;
        }
        drawn.push(point);
        left -= length;
        previous = point;
    }
    drawn
}

pub(crate) fn team_of(teams: &[Team], player: u8) -> usize {
    teams
        .get(usize::from(player))
        .map_or(usize::from(player), |team| team.index())
}

pub fn flyover_team(kind: FlyoverKind, units: &[Unit], teams: &[Team]) -> usize {
    match kind {
        FlyoverKind::Transport | FlyoverKind::Supply | FlyoverKind::Hauler => 0,
        FlyoverKind::Strike { owner } | FlyoverKind::Bomber { owner } => units
            .get(usize::from(owner))
            .map_or(0, |unit| team_of(teams, unit.player)),
    }
}

fn screen_point(
    point: (f32, f32),
    zoom: f32,
    to_screen: &impl Fn((i32, i32)) -> (i32, i32),
) -> Vector2 {
    let origin = to_screen((0, 0));
    Vector2::new(
        origin.0 as f32 + point.0 * zoom,
        origin.1 as f32 + point.1 * zoom,
    )
}

pub fn plane_center_x(flyover: &Flyover, tick: u64, width: i32, alpha: f32) -> f32 {
    let now = flyover.center_x(tick, width) as f32;
    let next = flyover.center_x(tick + 1, width) as f32;
    now + (next - now) * alpha.clamp(0.0, 1.0)
}

pub fn plane_spots(
    flyovers: &[Flyover],
    tick: u64,
    width: i32,
    world_height: i32,
    alpha: f32,
) -> Vec<PlaneSpot> {
    flyovers
        .iter()
        .map(|flyover| {
            let sprite_height = match flyover.kind {
                FlyoverKind::Transport | FlyoverKind::Supply => CARGO_HEIGHT as f32,
                FlyoverKind::Strike { .. } => JET_HEIGHT as f32,
                FlyoverKind::Bomber { .. } => BOMBER_HEIGHT as f32,
                FlyoverKind::Hauler => HAULER_SPRITE_HEIGHT,
            };
            PlaneSpot {
                x: plane_center_x(flyover, tick, width, alpha),
                y: flyover.top(world_height) as f32 + sprite_height / 2.0,
            }
        })
        .collect()
}

pub fn plane_sprite(kind: FlyoverKind, bay_open: bool) -> SpriteId {
    match kind {
        FlyoverKind::Transport | FlyoverKind::Supply if bay_open => SpriteId::PlaneCargoOpen,
        FlyoverKind::Transport | FlyoverKind::Supply => SpriteId::PlaneCargo,
        FlyoverKind::Strike { .. } => SpriteId::PlaneJet,
        FlyoverKind::Bomber { .. } if bay_open => SpriteId::PlaneBomberOpen,
        FlyoverKind::Bomber { .. } => SpriteId::PlaneBomber,
        FlyoverKind::Hauler if bay_open => SpriteId::PlaneHaulerOpen,
        FlyoverKind::Hauler => SpriteId::PlaneHauler,
    }
}

fn opened_rows(top_y: i32, bay_row: i32) -> i32 {
    top_y - bay_row - (PARACHUTE_OPEN_TICKS / CRATE_FALL_TICKS) as i32
}

pub fn parachute_open(top_y: i32, bay_row: i32) -> bool {
    opened_rows(top_y, bay_row) >= 0
}

fn canopy_origin(
    load: (i32, i32),
    load_width: i32,
    (width, height): (i32, i32),
    zoom: f32,
) -> (i32, i32) {
    (
        load.0 + ((load_width - width) as f32 / 2.0 * zoom).round() as i32,
        load.1 - (height as f32 * zoom).round() as i32,
    )
}

pub fn plane_mirrored(flyover: &Flyover) -> bool {
    !flyover.from_left
}

pub fn fog_shift(seconds: f32, zoom: f32, tile: i32) -> i32 {
    ((seconds * FOG_SCROLL_CELLS_PER_SECOND * zoom).floor() as i32).rem_euclid(tile.max(1))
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

    pub(crate) fn draw_tag(
        &self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        text: &str,
        at: (i32, i32),
        tint: Rgba,
        scale: i32,
    ) {
        draw_outlined(d, ui, text, at, hp_label_style(tint, scale));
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
        ids.sort_by_key(|id| *id as usize);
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

    pub(crate) fn draw_sprite(&self, d: &mut impl RaylibDraw, id: SpriteId, placement: &Placement) {
        self.draw_tinted(d, id, placement, Color::WHITE);
    }

    fn draw_tinted(
        &self,
        d: &mut impl RaylibDraw,
        id: SpriteId,
        placement: &Placement,
        tint: Color,
    ) {
        let Placement {
            team,
            frame,
            at,
            zoom,
            mirrored,
        } = *placement;
        let zoom = zoom / id.density() as f32;
        self.draw_frames(d, self.frames(id, team), frame, (at, zoom, mirrored), tint);
    }

    fn draw_frames(
        &self,
        d: &mut impl RaylibDraw,
        frames: &[Sprite],
        frame: usize,
        (at, zoom, mirrored): ((i32, i32), f32, bool),
        tint: Color,
    ) {
        let sprite = &frames[frame % frames.len()];
        let (width, height) = (sprite.width() as f32, sprite.height() as f32);
        let target = Rectangle::new(at.0 as f32, at.1 as f32, width * zoom, height * zoom);
        sprite.draw(d, target, mirrored, tint);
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

    pub(crate) fn skinned_frames(&self, player: u8, id: SpriteId) -> Option<&[Sprite]> {
        self.unit_sprites
            .get(..self.skins.len())
            .and_then(|seats| seats.get(usize::from(player)))
            .map(|per_sprite| per_sprite[id as usize].as_slice())
            .filter(|frames| !frames.is_empty())
    }

    fn draw_unit(
        &self,
        d: &mut impl RaylibDraw,
        id: SpriteId,
        player: u8,
        placement: &Placement,
        look: &UnitLook,
    ) {
        let Some(frames) = self.skinned_frames(player, id) else {
            self.draw_tinted(d, id, placement, look.tint);
            let shape = (placement.at, placement.zoom, placement.mirrored);
            Self::draw_veil(
                d,
                self.frames(id, placement.team),
                placement.frame,
                shape,
                look.veil,
            );
            return;
        };
        let lift = (HEAD_ROOM as f32 * placement.zoom).round() as i32;
        let at = (placement.at.0, placement.at.1 - lift);
        let shape = (at, placement.zoom, placement.mirrored);
        self.draw_frames(d, frames, placement.frame, shape, look.tint);
        Self::draw_veil(d, frames, placement.frame, shape, look.veil);
    }

    fn draw_held(
        &self,
        d: &mut impl RaylibDraw,
        (player, weapon): (u8, WeaponKind),
        held: &HeldPose,
        body: &Placement,
        tint: Color,
    ) {
        let zoom = body.zoom;
        let (width, _) = self.sprite_size(SpriteId::UnitHold);
        let center = body.at.0 as f32 + width as f32 * zoom / 2.0;
        let on_screen =
            |(x, y): (f32, f32)| Vector2::new(center + x * zoom, body.at.1 as f32 + y * zoom);
        let facing = if body.mirrored {
            Facing::Left
        } else {
            Facing::Right
        };
        let joint = on_screen(shoulder(grip(weapon), facing));
        let hand = on_screen((held.hand.0 + held.kick.0, held.hand.1 + held.kick.1));
        let sleeve = self
            .skins
            .get(usize::from(player))
            .map(|skin| skin.sleeve());
        if let Some(sleeve) = sleeve {
            let outline = color(theme().background);
            draw_stats::record_shape();
            draw_segment(d, joint, hand, ARM_OUTLINE_CELLS * zoom, outline);
            draw_stats::record_shape();
            draw_segment(d, joint, hand, ARM_SLEEVE_CELLS * zoom, color(sleeve));
        }
        let id = held_sprite(weapon);
        let frames = self.frames(id, body.team);
        let sprite = &frames[held.frame % frames.len()];
        let scale = zoom * HELD_SCALE / id.density() as f32;
        let (pixels_wide, pixels_high) = (sprite.width() as f32, sprite.height() as f32);
        let (grip_x, grip_y) = grip_pixel(weapon);
        let grip_x = if body.mirrored {
            pixels_wide - grip_x
        } else {
            grip_x
        };
        let dest = Rectangle::new(hand.x, hand.y, pixels_wide * scale, pixels_high * scale);
        let pivot = Vector2::new(grip_x * scale, grip_y * scale);
        sprite.draw_about(
            d,
            sprite.height(),
            dest,
            (pivot, held.angle),
            body.mirrored,
            tint,
        );
    }

    fn draw_ripples(
        &self,
        d: &mut impl RaylibDraw,
        ripples: &Ripples,
        zoom: f32,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        let side = zoom.round().max(1.0) as i32;
        for wave in ripples.waves() {
            let tint = color(faded(self.liquids.surface, wave.alpha()));
            for direction in [-1.0, 1.0] {
                let column = (wave.x + direction * wave.reach()).round() as i32;
                let at = to_screen((column - RIPPLE_ARC_WIDTH / 2, wave.y.round() as i32 - 1));
                d.draw_rectangle(at.0, at.1, RIPPLE_ARC_WIDTH * side, side, tint);
            }
        }
    }

    pub(crate) fn sprite_size(&self, id: SpriteId) -> (i32, i32) {
        let sprite = &self.frames(id, 0)[0];
        (
            sprite.width() / id.density(),
            sprite.height() / id.density(),
        )
    }

    pub(crate) fn animation(&self, id: SpriteId, tick: u64) -> usize {
        animation_frame(tick, self.frames(id, 0).len())
    }

    pub fn draw_fog(&self, d: &mut impl RaylibDraw, viewport: &ViewRect, zoom: f32, seconds: f32) {
        let tile = FOG_SIZE as f32 * zoom;
        let shift = fog_shift(seconds, zoom, tile.round() as i32) as f32;
        let right = (viewport.x + viewport.w) as f32;
        let bottom = (viewport.y + viewport.h) as f32;
        let mut y = viewport.y as f32 - shift;
        while y < bottom {
            let mut x = viewport.x as f32 - shift;
            while x < right {
                self.fog
                    .draw_scaled(d, Vector2::new(x, y), zoom, Color::WHITE);
                x += tile;
            }
            y += tile;
        }
    }

    pub fn hp_labels(&self) -> Ref<'_, [ViewRect]> {
        Ref::map(self.scratch.borrow(), |scratch| scratch.labels.as_slice())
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
        let label_scale = world_text_scale(frame.scale);
        let mut scratch = self.scratch.borrow_mut();
        let scratch = &mut *scratch;
        draw_stats::section(Category::Effects);
        self.draw_ripples(d, frame.ripples, zoom, &to_screen);
        draw_stats::section(Category::Units);
        let bay_row = cargo_bay_row(game.world().height());
        self.draw_crates(d, frame, &to_screen);
        self.draw_vehicles(d, ui, frame, &mut scratch.labels, &to_screen);
        self.draw_mines(d, game, tick, zoom, &to_screen);
        self.draw_rope(d, frame, &to_screen);
        self.draw_warps(d, frame.effects, zoom, &to_screen);
        scratch.overheads.clear();
        scratch.labels.clear();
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
            let held = carried_weapon(game, unit, buoy.is_some())
                .map(|weapon| (weapon, held_pose(&held_input(game, unit, weapon, &moment))));
            let mut id = unit_sprite(&pose);
            let body_frame = held
                .filter(|_| matches!(id, SpriteId::UnitIdle | SpriteId::UnitAim))
                .map(|(_, held)| {
                    id = held.body;
                    held.body_frame
                });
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
            let origin = (
                base.0 + ahead.0 + wall_shift,
                base.1 + ahead.1 + (lift as f32 * zoom).round() as i32,
            );
            let team = self.team_index(unit.player);
            let shake = match (reaction, frame.animations) {
                (Some(reaction), true) => pose_offset(reaction.mood, reaction.age),
                _ => (0.0, 0.0),
            };
            let mirrored = unit.facing == Facing::Left;
            let pose_frame = match swing {
                Some(swing) if id == SpriteId::UnitFall => load_frame(swing.frame, mirrored),
                _ => body_frame.unwrap_or_else(|| self.animation(id, tick)),
            };
            let placement = Placement {
                team,
                frame: pose_frame,
                at: (
                    origin.0 + (shake.0 * zoom).round() as i32,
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
            self.draw_unit(d, id, unit.player, &placement, &look);
            if let Some((weapon, held)) = in_hand.filter(|_| !behind) {
                self.draw_held(d, (unit.player, weapon), &held, &placement, look.tint);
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
                let position = (hp_label.x, hp_label.y);
                let style = hp_label_style(self.team_color(unit.player), label_scale);
                scratch.labels.push(outlined(hp_label, style.gap));
                draw_outlined(d, ui, label, position, style);
                scratch.overheads.push(Overhead {
                    unit: unit.id,
                    ahead,
                    hp_label,
                });
                if marked {
                    let label_top = position.1 - gap;
                    let center_x = origin.0 + (width as f32 * zoom / 2.0).round() as i32;
                    let [tip, right, left] =
                        marker_points(center_x, label_top, zoom, frame.seconds);
                    d.draw_triangle(
                        Vector2::new(tip.0 as f32, tip.1 as f32),
                        Vector2::new(right.0 as f32, right.1 as f32),
                        Vector2::new(left.0 as f32, left.1 as f32),
                        color(self.team_color(unit.player)),
                    );
                }
            }
        }
        drop(units_draw);
        self.draw_walkers(d, ui, frame, &mut scratch.rows, &to_screen);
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
            let placement = Placement {
                mirrored: projectile.load == Load::Shell && projectile.vel.x.signum() < 0,
                ..Placement::neutral(self.animation(id, tick), origin, zoom)
            };
            self.draw_sprite(d, id, &placement);
        }
        self.draw_flyovers(d, frame, &to_screen);
        draw_stats::section(Category::Effects);
        self.draw_beams(d, frame.effects, zoom, &to_screen);
        if let Some(guide) = frame.guide {
            self.draw_guide(d, guide, zoom, &to_screen);
        }
        if let Some(cells) = frame.wall_preview {
            draw_wall_preview(d, cells, frame, &to_screen);
        }
        if shows_crosshair(frame.wall_preview) {
            self.draw_crosshair(d, game, zoom, &to_screen);
        }
        draw_stats::section(Category::Particles);
        self.draw_grains(d, frame.particles, zoom, &to_screen);
        draw_stats::section(Category::Effects);
        if frame.light {
            self.draw_lights(d, frame.effects, zoom, &to_screen);
        }
        self.draw_bubbles(d, ui, frame, &scratch.overheads, &to_screen);
        for floater in frame.effects.floaters() {
            let (x, y) = to_screen((floater.x, floater.y.round() as i32));
            let scale = label_scale + i32::from(floater.large);
            let size = ui.text_width(floater.text, scale);
            let at = (x - size / 2, y - ui.text_size(scale));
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

    fn draw_rope(
        &self,
        d: &mut impl RaylibDraw,
        frame: &WorldFrame,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        let game = frame.game;
        let Some(rope) = game.rope() else {
            return;
        };
        let Some(unit) = game.units().get(usize::from(rope.unit)) else {
            return;
        };
        let zoom = frame.camera.zoom;
        let anchors: Vec<(f32, f32)> = rope
            .anchors
            .iter()
            .map(|anchor| (anchor.cell.x as f32 + 0.5, anchor.cell.y as f32 + 0.5))
            .collect();
        let Some(&last) = anchors.last() else {
            return;
        };
        let center = rope_center(unit);
        let body = (center.x.to_f32(), center.y.to_f32());
        let ahead = frame.blend.map_or((0.0, 0.0), |blend| {
            blend.motion.unit_lead(unit, blend.alpha)
        });
        let end = (body.0 + ahead.0, body.1 + ahead.1);
        let length = drawn_rope_length(rope.free().to_f32(), last, body, end);
        let world = game.world();
        let ground = |(x, y): (i32, i32)| {
            world.in_bounds(x, y)
                && world.is_blocking(x, y)
                && world.material(x, y) != Material::Body
        };
        let sagging = rope_points(&anchors, end, length, ground);
        let mut points = clear_of_terrain(&sagging, rope_reach(zoom), ground);
        let progress = frame.effects.rope_progress();
        if progress < 1.0 {
            points = thrown_rope(&points, progress);
        }
        let thickness = rope_thickness(zoom);
        let hook = (progress >= 1.0).then(|| screen_point(anchors[0], zoom, to_screen));
        let side = (HOOK_CELLS * zoom).max(HOOK_MIN_SIDE);
        for (tint, outline) in [(theme().background, ROPE_OUTLINE), (theme().text, 0.0)] {
            for pair in points.windows(2) {
                draw_segment(
                    d,
                    screen_point(pair[0], zoom, to_screen),
                    screen_point(pair[1], zoom, to_screen),
                    thickness + 2.0 * outline,
                    color(tint),
                );
            }
            if let Some(center) = hook {
                let size = side + 2.0 * outline;
                d.draw_rectangle_v(
                    Vector2::new(center.x - size / 2.0, center.y - size / 2.0),
                    Vector2::new(size, size),
                    color(tint),
                );
            }
        }
    }

    fn draw_walkers(
        &self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        frame: &WorldFrame,
        rows: &mut Vec<(i32, crate::liquids::Liquid)>,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        let game = frame.game;
        let zoom = frame.camera.zoom;
        let gap = zoom.round() as i32;
        let label_scale = world_text_scale(frame.scale);
        for (index, walker) in game.walkers().iter().enumerate() {
            let body = &walker.body;
            let rect = body.rect();
            liquid_rows_into(game.world(), rect, rows);
            let buoy = buoy_row(body, rows);
            let id = unit_sprite(&UnitPose {
                alive: body.alive,
                motion: body.motion,
                rising: body.vel.y.signum() < 0,
                moving: true,
                aiming: false,
                hurt: false,
                in_water: surroundings(game.world(), rect).in_water,
                floating: buoy.is_some(),
                mood: None,
            });
            let (width, height) = self.sprite_size(id);
            let ahead = frame.blend.map_or((0, 0), |blend| {
                pixel_offset(blend.motion.walker_lead(index, body, blend.alpha), zoom)
            });
            let center_x = (rect.min_x + rect.max_x + 1) / 2;
            let base = to_screen((center_x - width / 2, rect.max_y + 1 - height));
            let lift = buoy.map_or(0, |surface| buoy_lift(rect, surface));
            let origin = (
                base.0 + ahead.0,
                base.1 + ahead.1 + (lift as f32 * zoom).round() as i32,
            );
            let placement = Placement {
                team: self.team_index(body.player),
                frame: self.animation(id, game.tick()),
                at: origin,
                zoom,
                mirrored: body.facing == Facing::Left,
            };
            let look = UnitLook {
                tint: color(CLONE_TINT),
                veil: &[],
            };
            self.draw_unit(d, id, body.player, &placement, &look);
            let label = StackText::<12>::of(format_args!(
                "{}",
                walker.ticks_left.div_ceil(CLONE_TICKS_PER_SECOND)
            ));
            let label = label.as_str();
            let position = (
                origin.0 + (width as f32 * zoom).round() as i32 / 2
                    - ui.text_width(label, label_scale) / 2,
                origin.1 - 2 * (ui.text_size(label_scale) + gap),
            );
            draw_outlined(
                d,
                ui,
                label,
                position,
                OutlineStyle {
                    scale: label_scale,
                    gap: label_scale,
                    tint: theme().accent,
                    outline: theme().background,
                },
            );
        }
    }

    fn draw_beams(
        &self,
        d: &mut impl RaylibDraw,
        effects: &Effects,
        zoom: f32,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        for beam in effects.beams() {
            let [from, to] = [beam.from, beam.to].map(|cell| {
                screen_point((cell.0 as f32 + 0.5, cell.1 as f32 + 0.5), zoom, to_screen)
            });
            let halo = faded(theme().accent, beam.alpha * BEAM_HALO_ALPHA);
            draw_segment(d, from, to, BEAM_HALO_CELLS * zoom, color(halo));
            draw_segment(d, from, to, zoom, color(faded(theme().text, beam.alpha)));
        }
    }

    fn draw_warps(
        &self,
        d: &mut impl RaylibDraw,
        effects: &Effects,
        zoom: f32,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        for warp in effects.warps() {
            match warp {
                Warp::Beam {
                    x,
                    y,
                    width,
                    height,
                    rings,
                    sparks,
                    alpha,
                } => {
                    let foot = screen_point((x as f32 + 0.5, y as f32 + 1.0), zoom, to_screen);
                    let top = Vector2::new(foot.x, foot.y - height * zoom);
                    let light = teleport_light();
                    let deep = palette_color(TELEPORT_DEEP).unwrap_or(theme().accent);
                    let halo = faded(deep, alpha * WARP_HALO_ALPHA);
                    draw_segment(d, top, foot, width * zoom, color(halo));
                    let core = faded(light, alpha * WARP_CORE_ALPHA);
                    draw_segment(d, top, foot, width * zoom / 2.0, color(core));
                    for ring in rings.into_iter().flatten() {
                        let center = (foot.x as i32, (foot.y - ring.lift * zoom) as i32);
                        let radius = ring.radius * zoom;
                        for (inset, tint) in [(0.0, theme().text), (1.0, light), (2.0, deep)] {
                            d.draw_ellipse_lines(
                                center.0,
                                center.1,
                                radius - inset,
                                radius * WARP_RING_FLATNESS - inset,
                                color(faded(tint, alpha)),
                            );
                        }
                    }
                    let side = zoom.round().max(1.0) as i32;
                    for (dx, dy) in sparks {
                        let at = (foot.x + dx * zoom, foot.y + dy * zoom);
                        let tint = color(faded(theme().text, alpha));
                        d.draw_rectangle(at.0 as i32, at.1 as i32, side, side, tint);
                    }
                }
                Warp::Blip {
                    x,
                    y,
                    radius,
                    alpha,
                } => {
                    let center = to_screen((x, y));
                    let tint = faded(theme().text, alpha);
                    d.draw_circle(center.0, center.1, radius * zoom, color(tint));
                }
            }
        }
    }

    fn draw_bubbles(
        &self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        frame: &WorldFrame,
        overheads: &[Overhead],
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        let game = frame.game;
        let zoom = frame.camera.zoom;
        let gap = zoom.round() as i32;
        let label_scale = world_text_scale(frame.scale);
        let specs = bubble_specs(
            game.units(),
            |unit| frame.reactions.of(unit),
            |unit| frame.reactions.bubbles_for(unit.player),
            frame.chat_bubbles,
        );
        for spec in specs {
            let (Some(unit), Some(over)) = (
                game.units().get(usize::from(spec.unit)),
                overheads.iter().find(|over| over.unit == spec.unit),
            ) else {
                continue;
            };
            let rect = unit.rect();
            let corner = to_screen((rect.max_x + BUBBLE_OFFSET.0, rect.min_y + BUBBLE_OFFSET.1));
            let size = (BUBBLE_SIZE as f32 * zoom).round() as i32;
            let (x, y) = bubble_origin(
                (corner.0 + over.ahead.0, corner.1 + over.ahead.1),
                size,
                &over.hp_label,
                gap,
            );
            self.draw_bubble(
                d,
                ui,
                &BubbleFace {
                    emote: spec.emote,
                    line: spec.line,
                    alpha: spec.alpha,
                },
                (x, y),
                (zoom, label_scale),
            );
        }
    }

    pub fn draw_bubble(
        &self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        spec: &BubbleFace,
        (x, y): (i32, i32),
        (zoom, label_scale): (f32, i32),
    ) {
        let gap = zoom.round() as i32;
        let size = (BUBBLE_SIZE as f32 * zoom).round() as i32;
        let tint = Color::new(255, 255, 255, (spec.alpha * 255.0).round() as u8);
        self.draw_tinted(
            d,
            SpriteId::EmoteBubble,
            &Placement::neutral(0, (x, y), zoom),
            tint,
        );
        let icon_at = (
            x + (ICON_INSET.0 as f32 * zoom).round() as i32,
            y + (ICON_INSET.1 as f32 * zoom).round() as i32,
        );
        self.draw_tinted(
            d,
            SpriteId::EmoteIcon,
            &Placement::neutral(emote_of_frame(spec.emote), icon_at, zoom),
            tint,
        );
        if let Some(line) = spec.line {
            let text_width = ui.text_width(line, label_scale);
            let text_height = ui.text_size(label_scale);
            let pad = gap * 2;
            let box_width = text_width + 2 * pad;
            let box_height = text_height + 2 * pad;
            let left = x + size / 2 - box_width / 2;
            let top = y - gap - box_height;
            let outline = faded(palette_color('k').unwrap_or(theme().background), spec.alpha);
            d.draw_rectangle(
                left - gap,
                top - gap,
                box_width + 2 * gap,
                box_height + 2 * gap,
                color(outline),
            );
            d.draw_rectangle(
                left,
                top,
                box_width,
                box_height,
                color(faded(theme().panel, spec.alpha)),
            );
            ui.draw_text(
                d,
                line,
                (left + pad, top + pad),
                label_scale,
                faded(theme().text, spec.alpha),
            );
        }
    }

    fn draw_grains(
        &self,
        d: &mut impl RaylibDraw,
        particles: &Particles,
        zoom: f32,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        let side = zoom.round().max(1.0) as i32;
        for grain in particles.grains() {
            let at = to_screen((grain.x.floor() as i32, grain.y.floor() as i32));
            d.draw_rectangle(
                at.0,
                at.1,
                side,
                side,
                color(faded(grain.tint, grain.alpha())),
            );
        }
    }

    fn draw_shields(
        &self,
        d: &mut impl RaylibDraw,
        frame: &WorldFrame,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        let zoom = frame.camera.zoom;
        let side = zoom.round().max(1.0) as i32;
        let water = palette_color(BUBBLE_TINT).unwrap_or(theme().accent);
        let seconds = if frame.animations { frame.seconds } else { 0.0 };
        for unit in frame
            .game
            .units()
            .iter()
            .filter(|unit| unit.shielded && unit.exposed())
        {
            let center = unit.center();
            let lead = frame.blend.map_or((0, 0), |blend| {
                pixel_offset(blend.motion.unit_lead(unit, blend.alpha), zoom)
            });
            let look = frame.effects.bubble(unit.id);
            for ((dx, dy), shade) in look.cells(seconds) {
                let at = to_screen((center.x + dx, center.y + dy));
                let (tint, alpha) = match shade {
                    Shade::Veil => (water, BUBBLE_VEIL_ALPHA),
                    Shade::Edge => (theme().text, BUBBLE_EDGE_ALPHA),
                    Shade::Glint => (theme().text, BUBBLE_GLINT_ALPHA),
                };
                let tint = mixed(tint, theme().text, look.flash);
                let alpha = alpha + (BUBBLE_FLASH_ALPHA - alpha).max(0.0) * look.flash;
                d.draw_rectangle(
                    at.0 + lead.0,
                    at.1 + lead.1,
                    side,
                    side,
                    color(faded(tint, alpha)),
                );
            }
        }
        for drop in frame.effects.drops() {
            let at = to_screen((drop.x.floor() as i32, drop.y.floor() as i32));
            d.draw_rectangle(at.0, at.1, side, side, color(faded(water, drop.alpha)));
        }
    }

    fn draw_lights(
        &self,
        d: &mut impl RaylibDraw,
        effects: &Effects,
        zoom: f32,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        if effects.lights().is_empty() {
            return;
        }
        draw_stats::record_state_change();
        let mut additive = d.begin_blend_mode(BlendMode::BLEND_ADDITIVE);
        for light in effects.lights() {
            let center = to_screen((light.x, light.y));
            for (scale, strength) in LIGHT_LAYERS {
                draw_stats::record_shape();
                let radius = (light.radius * scale * zoom).round();
                let alpha = (strength * light.intensity * 255.0).round() as u8;
                additive.draw_circle(center.0, center.1, radius, Color::new(255, 150, 60, alpha));
            }
        }
        draw_stats::record_state_change();
    }

    fn draw_flyovers(
        &self,
        d: &mut impl RaylibDraw,
        frame: &WorldFrame,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        let game = frame.game;
        let alpha = frame.blend.map_or(0.0, |blend| blend.alpha);
        let width = game.world().width();
        let plane_frame = (frame.seconds / PLANE_FRAME_SECONDS) as usize;
        for flyover in game.flyovers() {
            let bay = game.bay(flyover);
            let id = plane_sprite(flyover.kind, bay.open);
            let team = flyover_team(flyover.kind, game.units(), &self.teams);
            let (sprite_width, _) = self.sprite_size(id);
            let center = plane_center_x(flyover, game.tick(), width, alpha);
            if let Some(emerging) = bay.emerging {
                self.draw_emerging(d, frame, emerging, center, to_screen);
            }
            let left = (center - sprite_width as f32 / 2.0).round() as i32;
            let origin = to_screen((left, flyover.top(game.world().height())));
            let placement = Placement {
                team,
                frame: plane_frame,
                at: origin,
                zoom: frame.camera.zoom,
                mirrored: plane_mirrored(flyover),
            };
            self.draw_sprite(d, id, &placement);
        }
    }

    fn draw_emerging(
        &self,
        d: &mut impl RaylibDraw,
        frame: &WorldFrame,
        emerging: Emerging,
        center: f32,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        let game = frame.game;
        let zoom = frame.camera.zoom;
        let row = cargo_bay_row(game.world().height());
        let column = center.round() as i32;
        let tick = game.tick();
        match emerging.cargo {
            Cargo::Unit(id) => {
                let Some(unit) = game.units().get(usize::from(id)) else {
                    return;
                };
                let sprite = SpriteId::UnitFall;
                let (width, height) = self.sprite_size(sprite);
                let bottom = row + emerging.percent * UNIT_HEIGHT / 100;
                let placement = Placement {
                    team: self.team_index(unit.player),
                    frame: self.animation(sprite, tick),
                    at: to_screen((column - width / 2, bottom - height)),
                    zoom,
                    mirrored: false,
                };
                let look = UnitLook {
                    tint: burn_tint(false),
                    veil: &[],
                };
                self.draw_unit(d, sprite, unit.player, &placement, &look);
            }
            Cargo::Crate { kind, .. } => {
                let sprite = crate_sprite(kind);
                let (width, height) = self.sprite_size(sprite);
                let bottom = row + emerging.percent * CRATE_SIZE / 100;
                let origin = to_screen((column - width / 2, bottom - height));
                self.draw_sprite(
                    d,
                    sprite,
                    &Placement::neutral(self.animation(sprite, tick), origin, zoom),
                );
            }
            Cargo::Missile { .. } => {}
            Cargo::Vehicle { kind, .. } => {
                let (width, height) = kind.size();
                let bottom = row + emerging.percent * height / 100;
                let top_left = (column - width / 2, bottom - height);
                self.draw_dropped_vehicle(d, kind, to_screen(top_left), zoom);
            }
            Cargo::Atomic { .. } => {
                let sprite = SpriteId::ProjAtomic;
                let (width, height) = self.sprite_size(sprite);
                let bottom = cargo_top(game.world().height())
                    + ATOMIC_BAY_DEPTH
                    + emerging.percent * ATOMIC_BAY_DROP / 100;
                let origin = to_screen((column - width / 2, bottom - height));
                self.draw_sprite(
                    d,
                    sprite,
                    &Placement::neutral(self.animation(sprite, tick), origin, zoom),
                );
            }
        }
    }

    fn canopy_sprite(&self, player: Option<u8>) -> SpriteId {
        player
            .and_then(|player| self.skins.get(usize::from(player)))
            .map_or(SpriteId::Parachute, |skin| skin.canopy.sprite())
    }

    fn draw_canopy(
        &self,
        d: &mut impl RaylibDraw,
        frame: usize,
        load: (i32, i32),
        load_width: i32,
        zoom: f32,
        player: Option<u8>,
    ) -> i32 {
        let id = self.canopy_sprite(player);
        let size = self.sprite_size(id);
        let origin = canopy_origin(load, load_width, size, zoom);
        let team = player.map_or(0, |player| self.team_index(player));
        let placement = Placement {
            team,
            ..Placement::neutral(frame, origin, zoom)
        };
        self.draw_sprite(d, id, &placement);
        origin.1
    }

    fn draw_crates(
        &self,
        d: &mut impl RaylibDraw,
        frame: &WorldFrame,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        let game = frame.game;
        let tick = game.tick();
        let zoom = frame.camera.zoom;
        let animations = frame.animations;
        let alpha = frame.blend.map_or(0.0, |blend| blend.alpha);
        let bay_row = cargo_bay_row(game.world().height());
        for supply in game.crates() {
            let id = crate_sprite(supply.kind);
            let (width, height) = self.sprite_size(id);
            let swing = (!supply.grounded && parachute_open(supply.pos.y, bay_row)).then(|| {
                let column = supply.pos.x + CRATE_SIZE / 2;
                let strength = sway_strength(
                    opened_rows(supply.pos.y, bay_row),
                    clearance(game.world(), column, supply.pos.y + CRATE_SIZE),
                );
                let phase = supply.pos.x.rem_euclid(256) as u8;
                sway(sway_ticks(tick, alpha), phase, strength, animations)
            });
            let offset = swing.map_or((0.0, 0.0), |swing| swing.offset);
            let ahead = pixel_offset(offset, zoom);
            let base = to_screen((
                supply.pos.x + (CRATE_SIZE - width) / 2,
                supply.pos.y + CRATE_SIZE - height,
            ));
            let origin = (base.0 + ahead.0, base.1 + ahead.1);
            self.draw_sprite(
                d,
                id,
                &Placement::neutral(self.animation(id, tick), origin, zoom),
            );
            if let Some(swing) = swing {
                self.draw_canopy(d, swing.frame, origin, width, zoom, None);
            }
        }
    }

    fn draw_mines(
        &self,
        d: &mut impl RaylibDraw,
        game: &Game,
        tick: u64,
        zoom: f32,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        let (width, height) = self.sprite_size(SpriteId::ProjMineArmed);
        for mine in game.mines() {
            let origin = to_screen((mine.pos.x - width / 2, mine.pos.y - height + 1));
            let frame = self.animation(SpriteId::ProjMineArmed, tick);
            self.draw_sprite(
                d,
                SpriteId::ProjMineArmed,
                &Placement::neutral(frame, origin, zoom),
            );
        }
    }

    fn draw_guide(
        &self,
        d: &mut impl RaylibDraw,
        guide: &GuideShape,
        zoom: f32,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        let dot = zoom.round().max(1.0) as i32;
        let tint = color(theme().text);
        for cell in guide_dots(guide) {
            let at = to_screen(cell);
            d.draw_rectangle(at.0, at.1, dot, dot, tint);
        }
    }

    fn draw_crosshair(
        &self,
        d: &mut impl RaylibDraw,
        game: &Game,
        zoom: f32,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        if game.phase() != Phase::Action {
            return;
        }
        let Some(unit) = game
            .active_unit()
            .filter(|&id| game.vehicle_of(id).is_none())
            .and_then(|id| game.units().get(usize::from(id)))
        else {
            return;
        };
        let cell = match game.selected_weapon().spec().aiming {
            Aiming::None | Aiming::Power => return,
            Aiming::Target => match game.target() {
                Some(target) => (target.x, target.y),
                None => return,
            },
            Aiming::Angle | Aiming::AngleAndPower => {
                let aim = crosshair_cell(unit);
                (aim.x, aim.y)
            }
        };
        let (width, height) = self.sprite_size(SpriteId::Crosshair);
        let origin = to_screen((cell.0 - width / 2, cell.1 - height / 2));
        self.draw_sprite(d, SpriteId::Crosshair, &Placement::neutral(0, origin, zoom));
    }

    pub fn draw_hud(&self, d: &mut impl RaylibDraw, ui: &UiResources, frame: &HudFrame) {
        let colors = theme();
        let game = frame.game;
        let layout = frame.layout;
        let scale = frame.scale;
        d.draw_rectangle(
            layout.top_bar.x,
            layout.top_bar.y,
            layout.top_bar.w,
            layout.top_bar.h,
            color(colors.panel),
        );
        self.draw_teams(d, ui, frame);
        let ticks_left = game.phase_ticks_left();
        let timer_tint = mixed(colors.text, colors.danger, frame.anim.urgency());
        ui.draw_centered(
            d,
            StackText::<12>::of(format_args!("{}", timer_seconds(ticks_left))).as_str(),
            &layout.timer,
            scale,
            timer_tint,
        );
        let wind = &layout.wind;
        d.draw_rectangle(wind.x, wind.y, wind.w, wind.h, color(colors.button));
        let fill = wind_bar(frame.anim.wind(), wind);
        d.draw_rectangle(fill.x, fill.y, fill.w, fill.h, color(colors.accent));
        d.draw_rectangle(
            wind.x + wind.w / 2,
            wind.y,
            scale,
            wind.h,
            color(colors.text),
        );
        if let Some(season) = game.season() {
            draw_indicator(d, ui, &layout.season, season, scale);
        }
        if let Some(bar) = &frame.spectator {
            self.draw_spectator_bar(d, ui, bar, scale);
        } else {
            self.draw_selected_weapon(d, ui, frame);
        }
        if frame.anim.menu_visible() {
            self.draw_weapon_menu(d, ui, frame);
        }
        if let Some(menu) = &frame.chat {
            Self::draw_chat_menu(d, ui, menu, scale);
        }
        self.draw_feed(d, ui, frame, scale);
    }

    fn draw_chat_menu(d: &mut impl RaylibDraw, ui: &UiResources, menu: &ChatMenuView, scale: i32) {
        let colors = theme();
        let panel = &menu.layout.panel;
        d.draw_rectangle(panel.x, panel.y, panel.w, panel.h, color(colors.panel));
        for (index, row) in menu.layout.rows.iter().enumerate() {
            let selected = menu.cursor == Some(index);
            let body = if selected {
                colors.button_pressed
            } else {
                colors.button
            };
            d.draw_rectangle(row.x, row.y, row.w, row.h, color(body));
            if selected {
                d.draw_rectangle_lines(row.x, row.y, row.w, row.h, color(colors.accent));
            }
            let text_area = ViewRect {
                x: row.x + 2 * scale,
                w: (row.w - 2 * scale).max(0),
                ..*row
            };
            ui.draw_label(d, &row_text(index), &text_area, scale, colors.text);
        }
    }

    fn draw_feed(&self, d: &mut impl RaylibDraw, ui: &UiResources, frame: &HudFrame, scale: i32) {
        let step = ui.text_size(scale) + scale;
        for (index, line) in frame.feed.iter().enumerate() {
            let tint = self.team_color(line.player);
            let at = (
                frame.feed_origin.0,
                frame.feed_origin.1 + index as i32 * step,
            );
            draw_outlined(
                d,
                ui,
                &line.text,
                at,
                OutlineStyle {
                    scale,
                    gap: scale,
                    tint: faded(tint, line.alpha),
                    outline: faded(theme().background, line.alpha),
                },
            );
        }
    }

    fn draw_spectator_bar<D: RaylibDraw>(
        &self,
        d: &mut D,
        ui: &UiResources,
        bar: &BarView,
        scale: i32,
    ) {
        let colors = theme();
        let layout = &bar.layout;
        let style = ButtonStyle {
            opacity: bar.opacity,
            scale,
            presence: Presence::Live,
        };
        for (shown, rect, icon, hit) in [
            (
                layout.cycles,
                layout.previous,
                Icon::ChevronLeft,
                BarHit::Previous,
            ),
            (layout.cycles, layout.next, Icon::ChevronRight, BarHit::Next),
            (layout.recenters, layout.eye, Icon::Eye, BarHit::Auto),
        ] {
            if !shown {
                continue;
            }
            let press = bar.presses.press(hit);
            draw_raised(d, rect, press, false, style, |d, body, glyph| {
                ui.draw_glyph(d, body, icon, glyph, scale);
            });
        }
        draw_plate(d, &layout.label, style);
        let tint = match bar.mode {
            CameraMode::Player(player) => self.team_color(player),
            CameraMode::Auto | CameraMode::Free => colors.text,
        };
        ui.draw_centered(d, &camera_label(bar.mode), &layout.label, scale, tint);
        for (rect, rate) in layout.speeds.iter().flatten().zip(RATES) {
            let press = bar.presses.press(BarHit::Speed(rate));
            let chosen = rate == bar.speed;
            draw_raised(d, *rect, press, chosen, style, |d, body, glyph| {
                let label = StackText::<12>::of(format_args!("x{rate}"));
                ui.draw_centered(d, label.as_str(), body, scale, glyph);
            });
        }
    }

    fn draw_teams(&self, d: &mut impl RaylibDraw, ui: &UiResources, frame: &HudFrame) {
        let colors = theme();
        let game = frame.game;
        let teams = &frame.layout.teams;
        let players = game.scores().len().max(1);
        let settings = game.settings();
        let maximum = i32::from(settings.units_per_player) * settings.unit_hp;
        let bars = team_bars(teams, players, frame.scale);
        for ((player, total), bar) in team_totals(game.units(), players)
            .into_iter()
            .enumerate()
            .zip(bars)
        {
            d.draw_rectangle(bar.x, bar.y, bar.w, bar.h, color(colors.button));
            let shown = frame.anim.bar(player).map_or(total as f32, BarAnim::shown);
            let trail = frame.anim.bar(player).map_or(total as f32, BarAnim::trail);
            let tint = self.team_color(player as u8);
            let trail_width = bar_width(trail, maximum, bar.w);
            d.draw_rectangle(
                bar.x,
                bar.y,
                trail_width,
                bar.h,
                color(mixed(tint, colors.text, TRAIL_LIGHTEN)),
            );
            let fill = bar_width(shown, maximum, bar.w);
            d.draw_rectangle(bar.x, bar.y, fill, bar.h, color(tint));
            let label = StackText::<32>::of(format_args!("J{} {total}", player + 1));
            ui.draw_centered(d, label.as_str(), &bar, frame.scale, colors.text);
        }
    }

    fn draw_selected_weapon(&self, d: &mut impl RaylibDraw, ui: &UiResources, frame: &HudFrame) {
        let colors = theme();
        let game = frame.game;
        let Some(unit) = game.active_unit() else {
            return;
        };
        let scale = frame.scale;
        let weapon = game.selected_weapon();
        let side = ROW * 2 * scale;
        let pad = PAD * scale;
        let band = &frame.layout.weapon_card;
        let card = ViewRect {
            x: band.x + pad,
            y: band.y + band.h - side - pad,
            w: side,
            h: side,
        };
        if let Some(vehicle) = game.vehicle_of(unit) {
            self.draw_ridden_vehicle(d, ui, frame, vehicle, &card);
            return;
        }
        self.draw_card(d, weapon, &card, None, 1.0);
        let text_x = card.x + side + pad;
        ui.draw_text(
            d,
            weapon.spec().name_fr,
            (text_x, card.y),
            scale,
            colors.text,
        );
        let ammo = StackText::<40>::of(format_args!(
            "Munitions : {}",
            AmmoLabel(game.ammo(unit, weapon))
        ));
        ui.draw_text(
            d,
            ammo.as_str(),
            (text_x, card.y + ui.text_size(scale)),
            scale,
            colors.text_dim,
        );
        if game.charging() && weapon.spec().aiming.charges() {
            let percent = StackText::<32>::of(format_args!(
                "Puissance : {} %",
                power_percent(game.power())
            ));
            let tint = gauge_tint(power_fraction(game.power()));
            ui.draw_text(
                d,
                percent.as_str(),
                (text_x, card.y + 2 * ui.text_size(scale)),
                scale,
                tint,
            );
        }
    }

    fn draw_ridden_vehicle(
        &self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        frame: &HudFrame,
        vehicle: &Vehicle,
        card: &ViewRect,
    ) {
        let colors = theme();
        let scale = frame.scale;
        let (width, height) = vehicle.kind.size();
        let origin = (
            card.x + (card.w - width * scale) / 2,
            card.y + (card.h - height * scale) / 2,
        );
        self.draw_dropped_vehicle(d, vehicle.kind, origin, scale as f32);
        let readout = vehicle_readout(vehicle.kind, frame.game.shot_fired(), vehicle.rounds);
        let text_x = card.x + card.w + PAD * scale;
        ui.draw_text(d, readout.name, (text_x, card.y), scale, colors.text);
        ui.draw_text(
            d,
            &readout.stock,
            (text_x, card.y + ui.text_size(scale)),
            scale,
            colors.text_dim,
        );
    }

    pub fn hatch_bodies(
        &self,
        game: &Game,
        camera: &Camera,
        viewport: &ViewRect,
        label_height: i32,
    ) -> Vec<ViewRect> {
        let Some(unit) = game.active_unit() else {
            return Vec::new();
        };
        let on_screen = |left: i32, top: i32, right: i32, bottom: i32| {
            let size = (viewport.w, viewport.h);
            let from = camera.cell_to_screen((left, top), size);
            let to = camera.cell_to_screen((right, bottom), size);
            ViewRect {
                x: from.0 + viewport.x,
                y: from.1 + viewport.y - label_height,
                w: to.0 - from.0,
                h: to.1 - from.1 + label_height,
            }
        };
        let body = game.units().get(usize::from(unit)).map(|unit| {
            let rect = unit.rect();
            let (width, height) = self.sprite_size(SpriteId::UnitIdle);
            let left = (rect.min_x + rect.max_x + 1) / 2 - width / 2;
            let bottom = rect.max_y + 1;
            on_screen(left, bottom - height, left + width, bottom)
        });
        let engine = game
            .vehicle_of(unit)
            .or_else(|| game.vehicle_in_reach(unit))
            .map(|vehicle| {
                let rect = vehicle.rect();
                on_screen(
                    rect.min_x,
                    rect.min_y - HATCH_ROOF_ROWS,
                    rect.max_x + 1,
                    rect.max_y + 1,
                )
            });
        body.into_iter().chain(engine).collect()
    }

    pub(crate) fn draw_card(
        &self,
        d: &mut impl RaylibDraw,
        weapon: WeaponKind,
        rect: &ViewRect,
        shade: Option<u8>,
        alpha: f32,
    ) {
        let card = card_rect(rect);
        let target = Rectangle::new(card.x as f32, card.y as f32, card.w as f32, card.h as f32);
        let tint = color(faded(Rgba::hex(0xffffff), alpha));
        self.frames(card_sprite(weapon), 0)[0].draw(d, target, false, tint);
        if let Some(strength) = shade {
            let veil = Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: strength,
            };
            d.draw_rectangle(rect.x, rect.y, rect.w, rect.h, color(faded(veil, alpha)));
        }
    }

    fn draw_weapon_menu(&self, d: &mut impl RaylibDraw, ui: &UiResources, frame: &HudFrame) {
        let progress = frame.anim.menu_progress();
        let rise = ((1.0 - progress) * (MENU_RISE * frame.scale) as f32).round() as i32;
        let slide = |rect: &ViewRect| ViewRect {
            y: rect.y + rise,
            ..*rect
        };
        paint_card(d, &slide(&frame.layout.weapon_menu), frame.scale, progress);
        for (category, label) in WeaponCategory::ALL
            .into_iter()
            .zip(&frame.layout.weapon_labels)
        {
            Self::draw_category(d, ui, frame, category, &slide(label));
        }
        for (slot, cell) in frame.layout.weapon_cells.iter().enumerate() {
            if let Some(weapon) = menu_weapon(slot) {
                self.draw_menu_cell(d, ui, frame, (slot, weapon), &slide(cell));
            }
        }
        Self::draw_locked_label(d, ui, frame, &slide);
    }

    fn draw_locked_label(
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        frame: &HudFrame,
        slide: &impl Fn(&ViewRect) -> ViewRect,
    ) {
        let cells = &frame.layout.weapon_cells;
        let pointed = cells
            .iter()
            .position(|cell| cell.contains(frame.pointer))
            .or(frame.menu_cursor);
        let Some((cell, label)) = pointed.and_then(|slot| {
            let weapon = menu_weapon(slot)?;
            let label = locked_label(frame.game.settings(), weapon)?;
            Some((slide(&cells[slot]), label))
        }) else {
            return;
        };
        let scale = frame.scale;
        let pad = scale * BADGE_PADDING;
        let width = ui.text_width(label, scale) + 2 * pad;
        let height = ui.text_size(scale) + 2 * pad;
        let panel = slide(&frame.layout.weapon_menu);
        let x = (cell.x + cell.w / 2 - width / 2).clamp(panel.x, panel.x + panel.w - width);
        let y = cell.y - height;
        let progress = frame.anim.menu_progress();
        let edge = border(scale);
        d.draw_rectangle(
            x - edge,
            y - edge,
            width + 2 * edge,
            height + 2 * edge,
            color(faded(theme().danger, progress)),
        );
        d.draw_rectangle(
            x,
            y,
            width,
            height,
            color(faded(theme().background, progress)),
        );
        ui.draw_text(
            d,
            label,
            (x + pad, y + pad),
            scale,
            faded(theme().text, progress),
        );
    }

    fn draw_category(
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        frame: &HudFrame,
        category: WeaponCategory,
        label: &ViewRect,
    ) {
        let tint = faded(theme().text_dim, frame.anim.menu_progress());
        if frame.layout.weapon_label_icons {
            ui.draw_glyph(d, label, category_icon(category), tint, frame.scale);
        } else {
            let top = label.y + (label.h - ui.text_size(frame.scale)) / 2;
            ui.draw_text(d, category.name_fr(), (label.x, top), frame.scale, tint);
        }
    }

    fn draw_menu_cell(
        &self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        frame: &HudFrame,
        (slot, weapon): (usize, WeaponKind),
        cell: &ViewRect,
    ) {
        let colors = theme();
        let game = frame.game;
        let scale = frame.scale;
        let progress = frame.anim.menu_progress();
        let ammo = game
            .active_unit()
            .map_or(-1, |unit| game.ammo(unit, weapon));
        let state = menu_cell_state(
            &frame.layout.weapon_cells[slot],
            ammo == 0,
            frame.menu_cursor == Some(slot),
            (frame.pointer, frame.pointer_down),
        );
        let emphasis = if weapon == game.selected_weapon() {
            Emphasis::Selected
        } else {
            Emphasis::Normal
        };
        let look = button_look(state, emphasis, scale, &colors);
        let body = paint_button_body(d, cell, &look, scale, progress);
        let edge = border(scale);
        let inner = ViewRect {
            x: body.x + edge,
            y: body.y + edge,
            w: body.w - 2 * edge,
            h: body.h - 2 * edge,
        };
        let locked = locked_label(game.settings(), weapon).is_some();
        let cover = cell_cover(ammo == 0, locked);
        self.draw_card(d, weapon, &inner, cover.shade, progress);
        if let Some(icon) = cover.icon {
            let shadow = ViewRect {
                x: inner.x + scale,
                y: inner.y + scale,
                ..inner
            };
            let ink = faded(colors.background, progress);
            ui.draw_glyph(d, &shadow, icon, ink, scale);
            ui.draw_glyph(d, &inner, icon, faded(colors.danger, progress), scale);
        }
        if ammo >= 0 && !locked {
            let label = StackText::<12>::of(format_args!("{ammo}"));
            let label = label.as_str();
            let badge = ammo_badge(
                &inner,
                ui.text_width(label, scale),
                ui.text_size(scale),
                scale,
            );
            let fill = color(faded(colors.background, progress));
            d.draw_rectangle(badge.x, badge.y, badge.w, badge.h, fill);
            let position = (badge.x + scale * BADGE_PADDING, badge.y);
            ui.draw_text(d, label, position, scale, faded(colors.text, progress));
        }
    }
}

fn card_rect(rect: &ViewRect) -> ViewRect {
    let room = rect.w.min(rect.h);
    let side = room / CARD_PIXELS * CARD_PIXELS;
    if side == 0 || (room - side) * 100 > room * CARD_MAX_LOSS_PERCENT {
        return *rect;
    }
    ViewRect {
        x: rect.x + (rect.w - side) / 2,
        y: rect.y + (rect.h - side) / 2,
        w: side,
        h: side,
    }
}

pub(crate) fn category_icon(category: WeaponCategory) -> Icon {
    match category {
        WeaponCategory::Shots => Icon::Swords,
        WeaponCategory::Explosives => Icon::Alert,
        WeaponCategory::Materials => Icon::Wind,
        WeaponCategory::Tools => Icon::Settings,
    }
}

fn menu_cell_state(
    cell: &ViewRect,
    empty: bool,
    cursor: bool,
    (pointer, down): ((f32, f32), bool),
) -> WidgetState {
    let inside = cell.contains(pointer);
    if empty {
        WidgetState::Disabled
    } else if inside && down {
        WidgetState::Pressed
    } else if inside || cursor {
        WidgetState::Hover
    } else {
        WidgetState::Idle
    }
}

fn ammo_badge(inner: &ViewRect, text_width: i32, text_size: i32, scale: i32) -> ViewRect {
    let w = text_width + 2 * BADGE_PADDING * scale;
    ViewRect {
        x: inner.x + inner.w - w,
        y: inner.y + inner.h - text_size,
        w,
        h: text_size,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_assets::skin::Canopy;
    use sf_core::{Fx, IRect, IVec2};
    use sf_game::tuning::{BOMBER_HEIGHT, cargo_top, jet_top};
    use sf_game::{Anchor, Cargo, Rope, RopeControl, step_rope};
    use sf_sim::World;

    #[test]
    fn a_smaller_match_forgets_the_extra_skins() {
        let mut atlas = SpriteAtlas::without_window();
        let mut view = BattleView::load(&mut atlas, Catalog::load());
        view.set_skins(&mut atlas, &default_skins(4));
        assert!(view.skinned_frames(3, SpriteId::UnitIdle).is_some());
        view.set_skins(&mut atlas, &default_skins(2));
        assert!(view.skinned_frames(1, SpriteId::UnitIdle).is_some());
        assert!(view.skinned_frames(2, SpriteId::UnitIdle).is_none());
        assert!(view.skinned_frames(3, SpriteId::UnitIdle).is_none());
    }

    #[test]
    fn crates_keep_the_classic_canopy() {
        let mut atlas = SpriteAtlas::without_window();
        let mut view = BattleView::load(&mut atlas, Catalog::load());
        let mut skins = default_skins(2);
        skins[0].canopy = Canopy::Requin;
        view.set_skins(&mut atlas, &skins);
        assert_eq!(view.canopy_sprite(Some(0)), SpriteId::CanopyRequin);
        assert_eq!(view.canopy_sprite(Some(1)), SpriteId::Parachute);
        assert_eq!(view.canopy_sprite(None), SpriteId::Parachute);
    }

    #[test]
    fn detailed_sprites_keep_their_size_on_the_battlefield() {
        let mut atlas = SpriteAtlas::without_window();
        let view = BattleView::load(&mut atlas, Catalog::load());
        assert_eq!(view.sprite_size(SpriteId::ProjRocket), (6, 3));
        assert_eq!(view.sprite_size(SpriteId::ProjAtomic), (5, 9));
        assert_eq!(view.sprite_size(SpriteId::WeaponGrenade), (4, 4));
        assert_eq!(view.sprite_size(SpriteId::ProjShell), (6, 3));
        assert_eq!(view.sprite_size(SpriteId::Crosshair), (7, 7));
    }

    #[test]
    fn a_card_sits_on_a_whole_multiple_of_its_pixels() {
        let square = |side| ViewRect {
            x: 10,
            y: 20,
            w: side,
            h: side,
        };
        for (side, drawn) in [(28, 24), (56, 48), (60, 48), (40, 40), (20, 20), (48, 48)] {
            let card = card_rect(&square(side));
            assert_eq!((card.w, card.h), (drawn, drawn), "{side}");
            let inset = (side - drawn) / 2;
            assert_eq!((card.x, card.y), (10 + inset, 20 + inset), "{side}");
        }
    }

    #[test]
    fn menu_cells_follow_the_button_states() {
        let cell = ViewRect {
            x: 10,
            y: 10,
            w: 20,
            h: 20,
        };
        let inside = (15.0, 15.0);
        let outside = (40.0, 40.0);
        let state =
            |empty, cursor, pointer, down| menu_cell_state(&cell, empty, cursor, (pointer, down));
        assert_eq!(state(false, false, outside, false), WidgetState::Idle);
        assert_eq!(state(false, false, outside, true), WidgetState::Idle);
        assert_eq!(state(false, true, outside, false), WidgetState::Hover);
        assert_eq!(state(false, false, inside, false), WidgetState::Hover);
        assert_eq!(state(false, false, inside, true), WidgetState::Pressed);
        assert_eq!(state(true, true, inside, true), WidgetState::Disabled);
    }

    #[test]
    fn the_ammo_badge_sits_in_the_bottom_right_of_the_cell() {
        let inner = ViewRect {
            x: 100,
            y: 50,
            w: 40,
            h: 40,
        };
        let badge = ammo_badge(&inner, 12, 18, 2);
        assert_eq!((badge.w, badge.h), (16, 18));
        assert_eq!((badge.x + badge.w, badge.y + badge.h), (140, 90));
    }

    #[test]
    fn every_category_has_its_own_icon() {
        assert_eq!(
            WeaponCategory::ALL.map(category_icon),
            [Icon::Swords, Icon::Alert, Icon::Wind, Icon::Settings]
        );
    }

    #[test]
    fn outline_surrounds_text_on_four_sides() {
        assert_eq!(outline_offsets(1), [(-1, 0), (1, 0), (0, -1), (0, 1)]);
        assert_eq!(outline_offsets(3), [(-3, 0), (3, 0), (0, -3), (0, 3)]);
    }

    #[test]
    fn hp_label_outline_does_not_grow_with_zoom() {
        let team = Rgba {
            r: 40,
            g: 90,
            b: 200,
            a: 255,
        };
        let style = hp_label_style(team, 1);
        assert_eq!(style.gap, style.scale);
        assert_eq!(outline_offsets(style.gap), outline_offsets(1));
    }

    #[test]
    fn hp_label_scales_with_the_interface() {
        let team = Rgba {
            r: 40,
            g: 90,
            b: 200,
            a: 255,
        };
        for scale in [1, 2, 3] {
            let style = hp_label_style(team, scale);
            assert_eq!(style.scale, scale);
            assert_eq!(style.gap, scale);
        }
        assert_eq!(world_text_scale(0), 1);
        assert_eq!(world_text_scale(-2), 1);
        assert_eq!(world_text_scale(3), 3);
    }

    #[test]
    fn hp_label_fill_is_lighter_than_the_team_color() {
        let team = Rgba {
            r: 40,
            g: 90,
            b: 200,
            a: 255,
        };
        let fill = hp_label_fill(team);
        assert!(fill.r > team.r && fill.g > team.g && fill.b > team.b);
        assert_eq!(fill.a, 255);
    }

    fn flyover(from_left: bool) -> Flyover {
        Flyover {
            kind: FlyoverKind::Transport,
            started: 0,
            from_left,
            cargo: Vec::<Cargo>::new(),
            released_at: None,
        }
    }

    #[test]
    fn cargo_door_opens_before_release() {
        assert_eq!(
            plane_sprite(FlyoverKind::Transport, false),
            SpriteId::PlaneCargo
        );
        assert_eq!(
            plane_sprite(FlyoverKind::Transport, true),
            SpriteId::PlaneCargoOpen
        );
        assert_eq!(
            plane_sprite(FlyoverKind::Supply, true),
            SpriteId::PlaneCargoOpen
        );
        assert_eq!(
            plane_sprite(FlyoverKind::Strike { owner: 0 }, true),
            SpriteId::PlaneJet
        );
        assert_eq!(
            plane_sprite(FlyoverKind::Bomber { owner: 0 }, false),
            SpriteId::PlaneBomber
        );
        assert_eq!(
            plane_sprite(FlyoverKind::Bomber { owner: 0 }, true),
            SpriteId::PlaneBomberOpen
        );
        assert_eq!(
            plane_sprite(FlyoverKind::Hauler, false),
            SpriteId::PlaneHauler
        );
        assert_eq!(
            plane_sprite(FlyoverKind::Hauler, true),
            SpriteId::PlaneHaulerOpen
        );
    }

    #[test]
    fn the_canopy_strings_end_in_the_hands_at_every_zoom() {
        let (unit_width, canopy) = (8, (14, 8));
        for zoom in [1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0, 2.4] {
            for x in [0, 1, 37, 250] {
                let body = (x, 400);
                let origin = canopy_origin(body, unit_width, canopy, zoom);
                for (string, hand) in [(3, 0), (10, 7)] {
                    let string_px = origin.0 as f32 + string as f32 * zoom;
                    let hand_px = body.0 as f32 + hand as f32 * zoom;
                    assert!((string_px - hand_px).abs() <= 1.0, "{zoom} {x}");
                }
                let bottom = origin.1 as f32 + canopy.1 as f32 * zoom;
                assert!((bottom - body.1 as f32).abs() <= 0.5, "{zoom} {x}");
            }
        }
    }

    #[test]
    fn the_health_label_stays_above_an_open_canopy() {
        let (text, gap) = (8, 2);
        assert_eq!(hp_label_top(100, None, text, gap), 90);
        for zoom in 1..=6 {
            let body = (50 * zoom, 30 * zoom);
            let canopy = canopy_origin(body, 8, (14, 8), zoom as f32).1;
            let top = hp_label_top(body.1, Some(canopy), text, gap);
            assert_eq!(top + text + gap, canopy);
        }
    }

    #[test]
    fn parachutes_open_a_few_cells_below_the_bay() {
        assert!(!parachute_open(40, 40));
        assert!(!parachute_open(43, 40));
        assert!(parachute_open(44, 40));
        assert!(parachute_open(90, 40));
    }

    #[test]
    fn plane_spots_follow_the_flyovers() {
        let cargo = flyover(true);
        let jet = Flyover {
            kind: FlyoverKind::Strike { owner: 0 },
            ..flyover(false)
        };
        let flyovers = [cargo.clone(), jet.clone()];
        let spots = plane_spots(&flyovers, 40, 400, 300, 0.0);
        assert_eq!(spots.len(), 2);
        assert_eq!(spots[0].x, plane_center_x(&cargo, 40, 400, 0.0));
        assert_eq!(
            spots[0].y,
            cargo_top(300) as f32 + CARGO_HEIGHT as f32 / 2.0
        );
        assert_eq!(spots[1].x, plane_center_x(&jet, 40, 400, 0.0));
        assert_eq!(spots[1].y, jet_top(300) as f32 + JET_HEIGHT as f32 / 2.0);
        let bomber = Flyover {
            kind: FlyoverKind::Bomber { owner: 0 },
            ..flyover(true)
        };
        let spots = plane_spots(&[bomber], 40, 400, 300, 0.0);
        assert_eq!(
            spots[0].y,
            cargo_top(300) as f32 + BOMBER_HEIGHT as f32 / 2.0
        );
        assert!(plane_spots(&[], 40, 400, 300, 0.0).is_empty());
    }

    #[test]
    fn plane_position_interpolates_between_ticks() {
        let plane = flyover(true);
        let now = plane.center_x(40, 400) as f32;
        let next = plane.center_x(41, 400) as f32;
        assert!(next > now);
        assert_eq!(plane_center_x(&plane, 40, 400, 0.0), now);
        assert_eq!(plane_center_x(&plane, 40, 400, 1.0), next);
        let half = plane_center_x(&plane, 40, 400, 0.5);
        assert!((half - (now + next) / 2.0).abs() < 1e-3);
        assert_eq!(plane_center_x(&plane, 40, 400, 3.0), next);
    }

    #[test]
    fn planes_mirror_when_flying_left() {
        assert!(!plane_mirrored(&flyover(true)));
        assert!(plane_mirrored(&flyover(false)));
        let leftward = flyover(false);
        assert!(plane_center_x(&leftward, 41, 400, 0.0) < plane_center_x(&leftward, 40, 400, 0.0));
    }

    #[test]
    fn marker_points_down_above_the_given_line() {
        let [tip, right, left] = marker_points(100, 50, 2.0, 0.0);
        assert_eq!(tip, (100, 50));
        assert_eq!(right, (106, 42));
        assert_eq!(left, (94, 42));
    }

    #[test]
    fn marker_bobs_by_one_cell_and_comes_back() {
        let still = marker_points(100, 50, 2.0, 0.0);
        let lifted = marker_points(100, 50, 2.0, MARKER_BOB_SECONDS / 2.0);
        let back = marker_points(100, 50, 2.0, MARKER_BOB_SECONDS);
        assert_eq!(lifted[0].1, still[0].1 - 2);
        assert_eq!(back, still);
    }

    #[test]
    fn marker_bob_is_smooth() {
        let mut previous = marker_points(0, 100, 4.0, 0.0)[0].1;
        for step in 1..=120 {
            let tip = marker_points(0, 100, 4.0, step as f32 / 120.0)[0].1;
            assert!((tip - previous).abs() <= 1);
            previous = tip;
        }
    }

    #[test]
    fn marker_scales_with_fractional_zoom() {
        let [tip, right, left] = marker_points(100, 50, 1.5, 0.0);
        assert_eq!(tip, (100, 50));
        assert_eq!(right.0 - 100, 100 - left.0);
        assert!(right.1 < tip.1);
    }

    #[test]
    fn fog_scrolls_with_time_not_with_frames() {
        let tile = 64 * 4;
        assert_eq!(fog_shift(0.0, 4.0, tile), 0);
        assert_eq!(fog_shift(1.0, 4.0, tile), 60);
        let wrapped = fog_shift(64.0 / FOG_SCROLL_CELLS_PER_SECOND + 0.001, 4.0, tile);
        assert!(wrapped < 8);
    }

    #[test]
    fn fog_shift_moves_in_small_steps() {
        let tile = 64 * 3;
        let mut previous = fog_shift(0.0, 3.0, tile);
        for step in 1..600 {
            let shift = fog_shift(step as f32 / 144.0, 3.0, tile);
            assert!((shift - previous).rem_euclid(tile) <= 1);
            previous = shift;
        }
    }

    #[test]
    fn rope_points_follow_the_anchors() {
        let anchors = [(10.5, 5.5), (20.5, 5.5)];
        let taut = rope_points(&anchors, (20.5, 15.5), 10.2, |_| false);
        assert_eq!(taut, [(10.5, 5.5), (20.5, 5.5), (20.5, 15.5)]);
        let slack = rope_points(&anchors, (28.5, 5.5), 14.0, |_| false);
        assert_eq!(slack.len(), 10);
        assert_eq!(&slack[..2], &anchors);
        assert_eq!(slack[5], (24.5, 8.5));
        assert_eq!(slack[9], (28.5, 5.5));
        assert!(slack[3].1 > 5.5 && slack[3].1 < 8.5);
    }

    #[test]
    fn the_sag_stays_out_of_the_ground() {
        let anchors = [(10.5, 5.5)];
        let end = (30.5, 5.5);
        let free = rope_points(&anchors, end, 40.0, |_| false);
        assert!(free.iter().any(|point| point.1 > 12.0));
        let floor = |(_, y): (i32, i32)| y >= 9;
        let held = rope_points(&anchors, end, 40.0, floor);
        assert!(held.len() > 2);
        assert!(held.iter().any(|point| point.1 > 6.0));
        for pair in held.windows(2) {
            for sample in 0..=20 {
                let t = sample as f32 / 20.0;
                let y = pair[0].1 + (pair[1].1 - pair[0].1) * t;
                assert!(y < 9.0, "{held:?}");
            }
        }
        let tight = rope_points(&anchors, end, 40.0, |(_, y)| y >= 6);
        assert_eq!(tight, [(10.5, 5.5), end]);
    }

    const SCENE_PIVOT: IVec2 = IVec2 { x: 120, y: 24 };

    fn scene(rock: Option<IRect>) -> World {
        let mut world = World::new(240, 160, 11);
        for rect in [Some(IRect::new(0, 20, 239, 23)), rock]
            .into_iter()
            .flatten()
        {
            for y in rect.min_y..=rect.max_y {
                for x in rect.min_x..=rect.max_x {
                    world.place(x, y, Material::Rock);
                }
            }
        }
        world
    }

    fn hanging(x: i32, y: i32) -> (Unit, Rope) {
        let mut unit = Unit::new(0, 0, IVec2 { x, y }, 100);
        unit.motion = UnitMotion::Roped;
        let center = rope_center(&unit);
        let span = (
            center.x.to_f32() - SCENE_PIVOT.x as f32 - 0.5,
            center.y.to_f32() - SCENE_PIVOT.y as f32 - 0.5,
        );
        let rope = Rope {
            unit: 0,
            anchors: vec![Anchor {
                cell: SCENE_PIVOT,
                hook: IVec2 {
                    x: SCENE_PIVOT.x,
                    y: SCENE_PIVOT.y - 1,
                },
                side: 0,
            }],
            length: Fx::from_ratio((span.0.hypot(span.1) * 256.0) as i32, 256),
        };
        (unit, rope)
    }

    fn gap_to_cell(from: (f32, f32), to: (f32, f32), cell: (i32, i32)) -> f32 {
        let steps = (segment_length(from, to) * 16.0).ceil().max(1.0) as u32;
        (0..=steps)
            .map(|step| {
                let t = step as f32 / steps as f32;
                let x = from.0 + (to.0 - from.0) * t;
                let y = from.1 + (to.1 - from.1) * t;
                let dx = (cell.0 as f32 - x).max(x - cell.0 as f32 - 1.0).max(0.0);
                let dy = (cell.1 as f32 - y).max(y - cell.1 as f32 - 1.0).max(0.0);
                dx.hypot(dy)
            })
            .fold(f32::MAX, f32::min)
    }

    fn assert_stroke_clear(points: &[(f32, f32)], reach: f32, world: &World, label: &str) {
        for pair in points.windows(2) {
            let span = |a: f32, b: f32, size: i32| {
                let low = (a.min(b) - reach - 1.0).floor().max(0.0) as i32;
                let high = (a.max(b) + reach + 1.0).ceil() as i32;
                low..high.min(size)
            };
            for y in span(pair[0].1, pair[1].1, world.height()) {
                for x in span(pair[0].0, pair[1].0, world.width()) {
                    if world.is_blocking(x, y) {
                        let gap = gap_to_cell(pair[0], pair[1], (x, y));
                        assert!(
                            gap >= reach - 0.05,
                            "{label}: {pair:?} passes {gap} from ({x}, {y}), needs {reach}"
                        );
                    }
                }
            }
        }
    }

    fn drawn(rope: &Rope, unit: &Unit, world: &World, zoom: f32) -> Vec<(f32, f32)> {
        let anchors: Vec<(f32, f32)> = rope
            .anchors
            .iter()
            .map(|anchor| (anchor.cell.x as f32 + 0.5, anchor.cell.y as f32 + 0.5))
            .collect();
        let center = rope_center(unit);
        let end = (center.x.to_f32(), center.y.to_f32());
        let blocked = |(x, y): (i32, i32)| world.in_bounds(x, y) && world.is_blocking(x, y);
        let points = rope_points(&anchors, end, rope.free().to_f32(), blocked);
        clear_of_terrain(&points, rope_reach(zoom), blocked)
    }

    #[test]
    fn the_drawn_rope_stays_off_the_ground() {
        let corner = IRect::new(128, 40, 132, 44);
        let column = IRect::new(118, 49, 118, 50);
        let swing = RopeControl::default();
        let climb = RopeControl {
            up: true,
            ..RopeControl::default()
        };
        let scenes = [
            ("swing", None, (66, 50), swing),
            ("corner", Some(corner), (90, 73), swing),
            ("column", Some(column), (118, 80), climb),
        ];
        for (name, rock, start, control) in scenes {
            let world = scene(rock);
            let (mut unit, mut rope) = hanging(start.0, start.1);
            let mut wrapped = 1;
            for tick in 0..200 {
                assert!(step_rope(&mut rope, &mut unit, &world, control));
                wrapped = wrapped.max(rope.anchors.len());
                if tick % 4 != 0 {
                    continue;
                }
                let center = rope_center(&unit);
                let end = (center.x.to_f32(), center.y.to_f32());
                for zoom in 1..=6 {
                    let reach = rope_reach(zoom as f32);
                    let points = drawn(&rope, &unit, &world, zoom as f32);
                    assert_eq!(points.last(), Some(&end), "{name}");
                    let hook = (
                        rope.anchors[0].cell.x as f32 + 0.5,
                        rope.anchors[0].cell.y as f32 + 0.5,
                    );
                    assert!(
                        segment_length(points[0], hook) <= reach,
                        "{name}: {points:?}"
                    );
                    assert_stroke_clear(&points, reach, &world, name);
                }
            }
            if name == "corner" {
                assert!(wrapped > 1);
            }
        }
    }

    #[test]
    fn a_rope_in_the_open_is_drawn_as_it_is() {
        let points = [(10.5, 5.5), (20.5, 5.5), (20.5, 15.5)];
        assert_eq!(clear_of_terrain(&points, 2.0, |_| false), points);
    }

    #[test]
    fn the_drawn_slack_is_that_of_the_simulated_position() {
        let last = (10.0, 0.0);
        let body = (10.0, 8.0);
        assert_eq!(drawn_rope_length(8.0, last, body, body), 8.0);
        assert_eq!(drawn_rope_length(8.0, last, body, (10.0, 7.25)), 7.25);
        assert_eq!(drawn_rope_length(11.0, last, body, (10.0, 7.25)), 10.25);
        let taut = drawn_rope_length(8.0, last, body, (10.0, 7.25));
        assert_eq!(
            rope_points(&[last], (10.0, 7.25), taut, |_| false),
            [last, (10.0, 7.25)]
        );
    }

    #[test]
    fn the_rope_stays_thick_enough_to_be_seen() {
        for (zoom, thickness) in [(0.5, 2.0), (1.0, 2.0), (2.0, 2.0), (4.0, 4.0)] {
            assert_eq!(rope_thickness(zoom), thickness, "{zoom}");
        }
    }

    #[test]
    fn a_thrown_rope_grows_from_the_unit() {
        let rope = [(0.0, 0.0), (0.0, 10.0), (10.0, 10.0)];
        assert_eq!(thrown_rope(&rope, 0.0), [(10.0, 10.0), (10.0, 10.0)]);
        assert_eq!(thrown_rope(&rope, 0.25), [(10.0, 10.0), (5.0, 10.0)]);
        assert_eq!(
            thrown_rope(&rope, 0.75),
            [(10.0, 10.0), (0.0, 10.0), (0.0, 5.0)]
        );
        assert_eq!(
            thrown_rope(&rope, 1.0),
            [(10.0, 10.0), (0.0, 10.0), (0.0, 0.0)]
        );
    }

    #[test]
    fn the_bomber_wears_the_team_colours() {
        let game = crate::test_game::game_in_action();
        let teams = [Team::ALL[2], Team::ALL[3]];
        for unit in game.units() {
            let expected = teams[usize::from(unit.player)].index();
            let kind = FlyoverKind::Bomber { owner: unit.id };
            assert_eq!(flyover_team(kind, game.units(), &teams), expected);
        }
        assert_eq!(
            flyover_team(FlyoverKind::Transport, game.units(), &teams),
            0
        );
    }
}
