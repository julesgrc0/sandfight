use super::*;
use crate::aim_guide::RING_ALPHA;
use crate::chat_table::table;

pub struct BubbleFace<'a> {
    pub emote: Emote,
    pub line: Option<&'a str>,
    pub alpha: f32,
}

pub(crate) fn draw_range_ring(
    d: &mut impl RaylibDraw,
    (center, radius): (IVec2, i32),
    zoom: f32,
    to_screen: &impl Fn((i32, i32)) -> (i32, i32),
) {
    let dot = zoom.round().max(1.0) as i32;
    let tint = color(Rgba {
        a: RING_ALPHA,
        ..theme().text
    });
    for cell in ring_cells(center, radius) {
        let at = to_screen((cell.x, cell.y));
        d.draw_rectangle(at.0, at.1, dot, dot, tint);
    }
}

pub(super) fn draw_wall_preview(
    d: &mut impl RaylibDraw,
    preview: &WallPreview,
    frame: &WorldFrame,
    to_screen: &impl Fn((i32, i32)) -> (i32, i32),
) {
    for strip in preview_strips(preview, frame.game.world().seed(), frame.palette) {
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

pub(super) fn fog_image() -> RgbaImage {
    let mut shades: Vec<Rgba> = PALETTE
        .iter()
        .map(|(_, shade)| *shade)
        .filter(|shade| shade.a == 255)
        .collect();
    sf_core::sort_by_rank(&mut shades, |shade| [i64::from(shade.luma()), 0, 0, 0]);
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

pub fn fog_shift(seconds: f32, zoom: f32, tile: i32) -> i32 {
    ((seconds * FOG_SCROLL_CELLS_PER_SECOND * zoom).floor() as i32).rem_euclid(tile.max(1))
}

impl BattleView {
    pub(super) fn draw_ripples(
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

    pub(super) fn draw_beams(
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

    pub(super) fn draw_air_trails(
        &self,
        d: &mut impl RaylibDraw,
        effects: &Effects,
        zoom: f32,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        let edge = (zoom * AIR_EDGE_CELLS).max(1.0);
        for trail in effects.air_trails() {
            let [from, to] = [trail.from, trail.to].map(|at| screen_point(at, zoom, to_screen));
            let haze = color(faded(theme().text, trail.alpha));
            draw_segment(d, from, to, trail.width * zoom, haze);
            let (dx, dy) = (to.x - from.x, to.y - from.y);
            let length = dx.hypot(dy).max(1.0);
            let reach = trail.width * zoom / 2.0;
            let (side_x, side_y) = (-dy / length * reach, dx / length * reach);
            let rim = color(faded(theme().text, trail.alpha * AIR_EDGE_GAIN));
            for sign in [-1.0, 1.0] {
                let shift = |at: Vector2| Vector2::new(at.x + side_x * sign, at.y + side_y * sign);
                draw_segment(d, shift(from), shift(to), edge, rim);
            }
        }
    }

    pub(super) fn draw_warps(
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

    pub(super) fn draw_bubbles(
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
            let line = &table().shown(line);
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

    pub(super) fn draw_grains(
        &self,
        d: &mut impl RaylibDraw,
        particles: &Particles,
        zoom: f32,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        for grain in particles.grains() {
            let side = (zoom * f32::from(grain.size)).round().max(1.0) as i32;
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

    pub(super) fn draw_shields(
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

    pub(super) fn draw_lights(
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

    pub(super) fn draw_mines(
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

    pub(super) fn draw_guide(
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

    pub(super) fn draw_crosshair(
        &self,
        d: &mut impl RaylibDraw,
        game: &Game,
        reticle: Option<IVec2>,
        zoom: f32,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        let (width, height) = self.sprite_size(SpriteId::Crosshair);
        for cell in crosshair_cells(game, reticle).into_iter().flatten() {
            let origin = to_screen((cell.x - width / 2, cell.y - height / 2));
            self.draw_sprite(d, SpriteId::Crosshair, &Placement::neutral(0, origin, zoom));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
