use super::*;
use crate::sprites::{PLANE_TICKS, timed_frame};
use sf_game::tuning::TICKS_PER_SECOND;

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

pub(super) fn screen_point(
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
    let cells = |tick| flyover.center_hundredths(tick, width) as f32 / 100.0;
    let (now, next) = (cells(tick), cells(tick + 1));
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

pub(super) fn opened_rows(top_y: i32, bay_row: i32) -> i32 {
    top_y - bay_row - (PARACHUTE_OPEN_TICKS / CRATE_FALL_TICKS) as i32
}

pub fn parachute_open(top_y: i32, bay_row: i32) -> bool {
    opened_rows(top_y, bay_row) >= 0
}

pub(super) fn canopy_origin(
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

impl BattleView {
    pub(super) fn draw_flyovers(
        &self,
        d: &mut impl RaylibDraw,
        frame: &WorldFrame,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        let game = frame.game;
        let alpha = frame.blend.map_or(0.0, |blend| blend.alpha);
        let width = game.world().width();
        let plane_frame = (frame.seconds / PLANE_FRAME_SECONDS) as usize;
        let plane_tick = (frame.seconds * TICKS_PER_SECOND as f32) as u64;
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
                frame: match self.catalog.timing(id) {
                    [] => plane_frame,
                    timing => timed_frame(plane_tick, timing, timing.len(), PLANE_TICKS),
                },
                at: origin,
                zoom: frame.camera.zoom,
                mirrored: plane_mirrored(flyover),
            };
            self.draw_sprite(d, id, &placement);
        }
    }

    pub(super) fn draw_crates(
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
            let phase = idle::phase_of(supply.pos.x.rem_euclid(256) as u8);
            if let Some(progress) = idle::glint(phase, frame.seconds, animations) {
                draw_glint(d, origin, (width, height), zoom, progress);
            }
            if let Some(swing) = swing {
                self.draw_canopy(d, swing.frame, origin, width, zoom, None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_game::Cargo;
    use sf_game::tuning::{BOMBER_HEIGHT, cargo_top, jet_top};

    fn flyover(from_left: bool) -> Flyover {
        Flyover {
            kind: FlyoverKind::Transport,
            started: 0,
            from_left,
            cargo: Vec::<Cargo>::new(),
            released_at: None,
            slow_from: 0,
            slow_to: 0,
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
