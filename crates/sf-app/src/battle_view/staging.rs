use super::*;
use crate::staging::{Cue, Staging, cast_reach, departure_column, leap};

const SILHOUETTE_ALPHA: f32 = 0.8;

impl BattleView {
    pub(super) fn draw_departures(
        &self,
        d: &mut impl RaylibDraw,
        frame: &WorldFrame,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        let zoom = frame.camera.zoom;
        for (cue, progress) in frame.effects.staging().cues() {
            let Cue::Departed { unit, left, top } = cue else {
                continue;
            };
            let Some(gone) = frame.game.units().get(usize::from(unit)) else {
                continue;
            };
            let column = departure_column(progress);
            let center_x = left + (UNIT_WIDTH + 1) / 2;
            let floor = top + UNIT_HEIGHT;
            let foot = screen_point((center_x as f32, floor as f32), zoom, to_screen);
            let head = Vector2::new(foot.x, foot.y - column.height * zoom);
            let deep = palette_color(TELEPORT_DEEP).unwrap_or(theme().accent);
            let halo = faded(deep, column.alpha * WARP_HALO_ALPHA);
            draw_segment(d, head, foot, column.width * zoom, color(halo));
            let core = faded(teleport_light(), column.alpha * WARP_CORE_ALPHA);
            draw_segment(d, head, foot, column.width * zoom / 2.0, color(core));
            let (width, height) = self.sprite_size(SpriteId::UnitIdle);
            let placement = Placement {
                team: self.team_index(gone.player),
                frame: 0,
                at: to_screen((center_x - width / 2, floor - height)),
                zoom,
                mirrored: gone.facing == Facing::Left,
            };
            let look = UnitLook {
                tint: color(faded(teleport_light(), column.alpha * SILHOUETTE_ALPHA)),
                veil: &[],
            };
            self.draw_unit(d, SpriteId::UnitIdle, gone.player, &placement, &look);
        }
    }

    pub(super) fn draw_leaps(
        &self,
        d: &mut impl RaylibDraw,
        frame: &WorldFrame,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        let zoom = frame.camera.zoom;
        for (cue, progress) in frame.effects.staging().cues() {
            let Cue::Leap {
                unit,
                vehicle,
                left,
                top,
            } = cue
            else {
                continue;
            };
            let game = frame.game;
            let seat = game.vehicles().iter().find(|other| other.id == vehicle);
            let Some((leaper, seat)) = game.units().get(usize::from(unit)).zip(seat) else {
                continue;
            };
            let hop = leap(progress);
            let from = (
                (left + (UNIT_WIDTH + 1) / 2) as f32,
                (top + UNIT_HEIGHT) as f32,
            );
            let roof = (seat.center().x as f32, seat.rect().min_y as f32);
            let foot = (
                from.0 + (roof.0 - from.0) * hop.share,
                from.1 + (roof.1 - from.1) * hop.share - hop.lift,
            );
            let (width, height) = self.sprite_size(SpriteId::UnitFall);
            let corner = screen_point(
                (foot.0 - width as f32 / 2.0, foot.1 - height as f32),
                zoom,
                to_screen,
            );
            let placement = Placement {
                team: self.team_index(leaper.player),
                frame: 0,
                at: (corner.x.round() as i32, corner.y.round() as i32),
                zoom,
                mirrored: roof.0 < from.0,
            };
            let look = UnitLook {
                tint: color(faded(Rgba::hex(0xffffff), hop.alpha)),
                veil: &[],
            };
            self.draw_unit(d, SpriteId::UnitFall, leaper.player, &placement, &look);
        }
    }

    pub(super) fn draw_casts(
        &self,
        d: &mut impl RaylibDraw,
        staging: &Staging,
        zoom: f32,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        for (cue, progress) in staging.cues() {
            let Cue::Cast { from, to } = cue else {
                continue;
            };
            let reach = cast_reach(progress);
            let tip = (
                from.0 + (to.0 - from.0) * reach,
                from.1 + (to.1 - from.1) * reach,
            );
            let start = screen_point(from, zoom, to_screen);
            let end = screen_point(tip, zoom, to_screen);
            let thickness = rope_thickness(zoom);
            let side = (HOOK_CELLS * zoom).max(HOOK_MIN_SIDE);
            for (tint, outline) in [(theme().background, ROPE_OUTLINE), (theme().text, 0.0)] {
                draw_segment(d, start, end, thickness + 2.0 * outline, color(tint));
                let size = side + 2.0 * outline;
                d.draw_rectangle_v(
                    Vector2::new(end.x - size / 2.0, end.y - size / 2.0),
                    Vector2::new(size, size),
                    color(tint),
                );
            }
        }
    }

    pub(super) fn draw_waves(
        &self,
        d: &mut impl RaylibDraw,
        staging: &Staging,
        zoom: f32,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        for (wave, look) in staging.waves() {
            let center = to_screen(wave.at);
            let tint = color(faded(wave.tint, look.alpha));
            let radius = look.radius * zoom;
            d.draw_circle_lines(center.0, center.1, radius, tint);
            d.draw_circle_lines(center.0, center.1, radius - 1.0, tint);
        }
    }
}
