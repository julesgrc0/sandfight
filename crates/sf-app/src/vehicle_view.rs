use crate::battle_view::{
    BattleView, Placement, WorldFrame, draw_exhaust, hp_label_rect, marker_points, outlined,
    team_of,
};
use crate::draw_stats;
use crate::idle;
use crate::interp::pixel_offset;
use crate::parachute::{sway, sway_ticks};
use crate::sprite_atlas::Sprite;
use crate::ui::UiResources;
use raylib::prelude::*;
use sf_assets::skin::HEAD_ROOM;
use sf_assets::{SpriteId, Team};
use sf_core::IRect;
use sf_game::{
    Facing, Game, GameEvent, Phase, SHELL_RADIUS, Unit, Vehicle, VehicleKind, VehicleMotion,
};
use sf_sim::{Material, World};

pub const LEAN_MAX_DEGREES: f32 = 25.0;
pub const HELICOPTER_LEAN_DEGREES: f32 = 12.0;
pub const SMOKE_BELOW_HP: i32 = 40;
const HELICOPTER_LEAN_SPEED: f32 = 1.8;
const LEAN_END_COLUMNS: i32 = 4;
const LEAN_REACH: i32 = 12;
const ROTOR_TICKS: u64 = 3;
const IDLE_ROTOR_TICKS: u64 = 9;
const LIGHT_TICKS: u64 = 24;
const TANK_TURRET_TOP: i32 = -16;
pub(crate) const TANK_BODY_AT: (i32, i32) = (-14, -12);
pub(crate) const TANK_TURRET_AT: (i32, i32) = (-7, TANK_TURRET_TOP);
pub(crate) const TANK_BARREL_MOUNT: (i32, i32) = (0, -12);
pub(crate) const HELICOPTER_BODY_AT: (i32, i32) = (-16, -7);
pub(crate) const HELICOPTER_TAIL_AT: (i32, i32) = (-15, -4);
pub(crate) const HELICOPTER_ROTOR_AT: (i32, i32) = (-16, -9);
const TANK_RIDER: Rider = Rider {
    left: -4,
    top: -21,
    rows: 5,
};
const PILOT: Rider = Rider {
    left: 4,
    top: -4,
    rows: 7,
};
const COCKPIT_GLINT: [(i32, i32); 3] = [(9, -3), (10, -2), (11, -1)];
const SMOKE_PUFFS: u64 = 3;
const SMOKE_TICKS: u64 = 36;
const SMOKE_RISE_CELLS: f32 = 10.0;
const DAMAGE_RISE_CELLS: i32 = 7;

pub fn tank_lean(world: &World, rect: IRect) -> f32 {
    let floor = rect.max_y + 1;
    let surface = |x: i32| {
        (floor..floor + LEAN_REACH)
            .find(|&y| world.is_blocking(x, y) && world.material(x, y) != Material::Leaves)
            .unwrap_or(floor + LEAN_REACH)
    };
    let under = |from: i32| {
        let rows: i32 = (from..from + LEAN_END_COLUMNS).map(surface).sum();
        rows as f32 / LEAN_END_COLUMNS as f32
    };
    let right_end = rect.max_x + 1 - LEAN_END_COLUMNS;
    let drop = under(right_end) - under(rect.min_x);
    let span = (right_end - rect.min_x) as f32;
    drop.atan2(span)
        .to_degrees()
        .clamp(-LEAN_MAX_DEGREES, LEAN_MAX_DEGREES)
}

pub fn helicopter_lean(speed: f32) -> f32 {
    (speed / HELICOPTER_LEAN_SPEED).clamp(-1.0, 1.0) * HELICOPTER_LEAN_DEGREES
}

pub fn vehicle_team(vehicle: &Vehicle, units: &[Unit], teams: &[Team]) -> usize {
    vehicle
        .driver
        .and_then(|driver| units.get(usize::from(driver)))
        .map_or(Team::ALL.len(), |unit| team_of(teams, unit.player))
}

pub fn damage_anchor(game: &Game, events: &[GameEvent], vehicle: u8) -> Option<(i32, i32)> {
    let standing = game
        .vehicles()
        .iter()
        .find(|other| other.id == vehicle)
        .map(|other| (other.center().x, other.rect().min_y));
    standing
        .or_else(|| {
            events.iter().find_map(|event| match *event {
                GameEvent::VehicleDestroyed {
                    vehicle: gone,
                    x,
                    y,
                } if gone == vehicle => Some((x, y - 3)),
                _ => None,
            })
        })
        .map(|(x, y)| (x, y - DAMAGE_RISE_CELLS))
}

pub fn shell_blast(event: &GameEvent, shelled: bool) -> Option<(i32, i32)> {
    match *event {
        GameEvent::Explosion { x, y, radius } if shelled && radius == SHELL_RADIUS => Some((x, y)),
        _ => None,
    }
}

#[derive(Clone, Copy)]
struct Rider {
    left: i32,
    top: i32,
    rows: i32,
}

#[derive(Clone, Copy)]
struct Rig {
    pivot: Vector2,
    zoom: f32,
    lean: f32,
    mirrored: bool,
}

impl Rig {
    fn point(&self, (x, y): (f32, f32)) -> Vector2 {
        let x = if self.mirrored { -x } else { x };
        let (sin, cos) = self.lean.to_radians().sin_cos();
        Vector2::new(
            self.pivot.x + (x * cos - y * sin) * self.zoom,
            self.pivot.y + (x * sin + y * cos) * self.zoom,
        )
    }

    fn glint(&self, d: &mut impl RaylibDraw, (x, y): (i32, i32)) {
        let left = if self.mirrored { x + 1 } else { x };
        let at = self.point((left as f32, y as f32));
        draw_stats::record_shape();
        d.draw_rectangle_pro(
            Rectangle::new(at.x, at.y, self.zoom, self.zoom),
            Vector2::zero(),
            self.lean,
            crate::gfx::color(crate::theme::theme().text),
        );
    }

    fn part(&self, d: &mut impl RaylibDraw, sprite: &Sprite, (left, top): (f32, f32), rows: i32) {
        let width = sprite.width() as f32;
        let left = if self.mirrored { -left - width } else { left };
        let dest = Rectangle::new(
            self.pivot.x,
            self.pivot.y,
            width * self.zoom,
            rows as f32 * self.zoom,
        );
        let origin = Vector2::new(-left * self.zoom, -top * self.zoom);
        sprite.draw_about(
            d,
            rows,
            dest,
            (origin, self.lean),
            self.mirrored,
            Color::WHITE,
        );
    }

    fn barrel(&self, d: &mut impl RaylibDraw, sprite: &Sprite, mount: (f32, f32), aim: f32) {
        let at = self.point(mount);
        let (width, height) = (sprite.width() as f32, sprite.height() as f32);
        let half = height * self.zoom / 2.0;
        let dest = Rectangle::new(at.x, at.y, width * self.zoom, height * self.zoom);
        let (origin, turn) = if self.mirrored {
            (Vector2::new(width * self.zoom, half), aim)
        } else {
            (Vector2::new(0.0, half), -aim)
        };
        sprite.draw_about(
            d,
            sprite.height(),
            dest,
            (origin, turn + self.lean),
            self.mirrored,
            Color::WHITE,
        );
    }
}

fn cells((x, y): (i32, i32)) -> (f32, f32) {
    (x as f32, y as f32)
}

struct Pose {
    team: usize,
    aim_degrees: f32,
    tracks: usize,
    active: bool,
    tick: u64,
    rider: Option<u8>,
    rotor_ticks: u64,
}

pub fn idle_engine(vehicle: &Vehicle) -> bool {
    vehicle.driver.is_some() && vehicle.motion == VehicleMotion::Grounded
}

fn spinning(vehicle: &Vehicle) -> bool {
    vehicle.driver.is_some()
        || matches!(
            vehicle.motion,
            VehicleMotion::Flying | VehicleMotion::Landing
        )
}

fn rig_of(kind: VehicleKind, origin: (i32, i32), zoom: f32) -> Rig {
    let (width, height) = kind.size();
    let drop = match kind {
        VehicleKind::Tank => height as f32,
        VehicleKind::Helicopter => height as f32 / 2.0,
    };
    Rig {
        pivot: Vector2::new(
            origin.0 as f32 + (width / 2) as f32 * zoom,
            origin.1 as f32 + drop * zoom,
        ),
        zoom,
        lean: 0.0,
        mirrored: false,
    }
}

fn roof_rows(vehicle: &Vehicle) -> i32 {
    match (vehicle.kind, vehicle.motion, vehicle.driver) {
        (VehicleKind::Tank, VehicleMotion::Parachute, _) => 15,
        (VehicleKind::Helicopter, VehicleMotion::Parachute, _) => 14,
        (VehicleKind::Tank, _, Some(_)) => 7,
        (VehicleKind::Tank, _, None) => 3,
        (VehicleKind::Helicopter, _, _) => 2,
    }
}

impl BattleView {
    fn first_frame(&self, id: SpriteId, frame: usize, team: usize) -> &Sprite {
        let frames = self.frames(id, team);
        &frames[frame % frames.len()]
    }

    pub(crate) fn draw_dropped_vehicle(
        &self,
        d: &mut impl RaylibDraw,
        kind: VehicleKind,
        origin: (i32, i32),
        zoom: f32,
    ) {
        let pose = Pose {
            team: Team::ALL.len(),
            aim_degrees: 0.0,
            tracks: 0,
            active: false,
            tick: 0,
            rider: None,
            rotor_ticks: ROTOR_TICKS,
        };
        self.draw_hull(d, kind, rig_of(kind, origin, zoom), &pose, &[]);
    }

    fn draw_hull(
        &self,
        d: &mut impl RaylibDraw,
        kind: VehicleKind,
        rig: Rig,
        pose: &Pose,
        players: &[u8],
    ) {
        match kind {
            VehicleKind::Tank => {
                let barrel = self.first_frame(SpriteId::TankBarrel, 0, 0);
                rig.barrel(d, barrel, cells(TANK_BARREL_MOUNT), pose.aim_degrees);
                let body = self.first_frame(SpriteId::TankBody, pose.tracks, pose.team);
                rig.part(d, body, cells(TANK_BODY_AT), body.height());
                self.draw_rider(d, rig, pose, TANK_RIDER, players);
                let turret = self.first_frame(SpriteId::TankTurret, 0, pose.team);
                rig.part(d, turret, cells(TANK_TURRET_AT), turret.height());
            }
            VehicleKind::Helicopter => {
                let spin = if pose.active {
                    (pose.tick / pose.rotor_ticks) as usize
                } else {
                    0
                };
                let light = if pose.active {
                    (pose.tick / LIGHT_TICKS) as usize
                } else {
                    0
                };
                let body = self.first_frame(SpriteId::HelicopterBody, light, pose.team);
                rig.part(d, body, cells(HELICOPTER_BODY_AT), body.height());
                if self.draw_rider(d, rig, pose, PILOT, players) {
                    for cell in COCKPIT_GLINT {
                        rig.glint(d, cell);
                    }
                }
                let tail = self.first_frame(SpriteId::HelicopterTail, spin, 0);
                rig.part(d, tail, cells(HELICOPTER_TAIL_AT), tail.height());
                let rotor = self.first_frame(SpriteId::HelicopterRotor, spin, 0);
                rig.part(d, rotor, cells(HELICOPTER_ROTOR_AT), rotor.height());
            }
        }
    }

    fn draw_rider(
        &self,
        d: &mut impl RaylibDraw,
        rig: Rig,
        pose: &Pose,
        rider: Rider,
        players: &[u8],
    ) -> bool {
        let Some(&player) = pose.rider.and_then(|unit| players.get(usize::from(unit))) else {
            return false;
        };
        let (frames, lift) = match self.skinned_frames(player, SpriteId::UnitAim) {
            Some(frames) => (frames, HEAD_ROOM as i32),
            None => (self.frames(SpriteId::UnitAim, pose.team), 0),
        };
        let at = (rider.left as f32, (rider.top - lift) as f32);
        rig.part(d, &frames[0], at, lift + rider.rows);
        true
    }

    pub(crate) fn draw_vehicles(
        &self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        frame: &WorldFrame,
        labels: &mut Vec<crate::layout::Rect>,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        let game = frame.game;
        let zoom = frame.camera.zoom;
        let tick = game.tick();
        let players: Vec<u8> = game.units().iter().map(|unit| unit.player).collect();
        for vehicle in game.vehicles() {
            let rect = vehicle.rect();
            let alpha = frame.blend.map_or(0.0, |blend| blend.alpha);
            let lead = frame.blend.map_or((0.0, 0.0), |blend| {
                blend.motion.vehicle_lead(vehicle, blend.alpha)
            });
            let ahead = pixel_offset(lead, zoom);
            let base = to_screen((rect.min_x, rect.min_y));
            let origin = (base.0 + ahead.0, base.1 + ahead.1);
            let mirrored = vehicle.facing == Facing::Left;
            let mut rig = rig_of(vehicle.kind, origin, zoom);
            rig.mirrored = mirrored;
            rig.lean = match (vehicle.kind, vehicle.motion) {
                (VehicleKind::Tank, VehicleMotion::Grounded) => tank_lean(game.world(), rect),
                (VehicleKind::Helicopter, VehicleMotion::Flying) => {
                    helicopter_lean(vehicle.vel.x.to_f32())
                }
                _ => 0.0,
            };
            let recoil = frame.effects.recoil_of(vehicle.id) * zoom;
            rig.pivot.x += if mirrored { recoil } else { -recoil };
            let idling = idle_engine(vehicle);
            let running = idling && vehicle.kind == VehicleKind::Tank;
            if running {
                rig.pivot.y -= idle::engine_shake(frame.seconds, frame.animations) * zoom;
            }
            let pose = Pose {
                team: vehicle_team(vehicle, game.units(), self.teams()),
                aim_degrees: vehicle.aim_tenths as f32 / 10.0,
                tracks: vehicle.pos.x.floor().rem_euclid(4) as usize,
                active: spinning(vehicle) && (!idling || frame.animations),
                tick,
                rider: vehicle.driver,
                rotor_ticks: if idling {
                    IDLE_ROTOR_TICKS
                } else {
                    ROTOR_TICKS
                },
            };
            let width = (rect.width() as f32 * zoom).round() as i32;
            let roof = origin.1 - (roof_rows(vehicle) as f32 * zoom).round() as i32;
            if vehicle.motion == VehicleMotion::Parachute {
                let swing = sway(sway_ticks(tick, alpha), vehicle.id, 1.0, frame.animations);
                let id = SpriteId::ParachuteLarge;
                let canopy = self.sprite_size(id).0;
                let at = (origin.0 + (width - (canopy as f32 * zoom) as i32) / 2, roof);
                self.draw_sprite(d, id, &Placement::neutral(swing.frame, at, zoom));
            }
            self.draw_hull(d, vehicle.kind, rig, &pose, &players);
            if running {
                let back = if mirrored { width } else { 0 };
                let floor = (rect.height() as f32 * zoom).round() as i32;
                let rear = (origin.0 + back, origin.1 + floor);
                let time = (frame.seconds, frame.animations);
                draw_exhaust(d, (rear, vehicle.facing), zoom, time);
            }
            if vehicle.hp < SMOKE_BELOW_HP {
                self.draw_smoke(d, tick, (origin.0 + width / 2, origin.1), zoom);
            }
            let scale = frame.scale.max(1);
            let gap = zoom.round() as i32;
            let tint = vehicle
                .driver
                .and_then(|driver| game.units().get(usize::from(driver)))
                .map_or(sf_assets::NEUTRAL_TEAM.light, |unit| {
                    self.team_color(unit.player)
                });
            let text = vehicle.hp.to_string();
            let size = (ui.text_width(&text, scale), ui.text_size(scale));
            let label = hp_label_rect(origin, width, Some(roof), size, gap);
            labels.push(outlined(label, scale));
            self.draw_tag(d, ui, &text, (label.x, label.y), tint, scale);
            let marked = vehicle.driver.is_some()
                && vehicle.driver == game.active_unit()
                && matches!(game.phase(), Phase::TurnIntro | Phase::Action);
            if marked {
                let center = origin.0 + width / 2;
                let [tip, right, left] = marker_points(center, label.y - gap, zoom, frame.seconds);
                d.draw_triangle(
                    Vector2::new(tip.0 as f32, tip.1 as f32),
                    Vector2::new(right.0 as f32, right.1 as f32),
                    Vector2::new(left.0 as f32, left.1 as f32),
                    crate::gfx::color(tint),
                );
            }
            if vehicle.motion == VehicleMotion::Flying {
                let rounds = vehicle.rounds.to_string();
                let under = origin.1 + (rect.height() as f32 * zoom).round() as i32 + gap;
                let left = origin.0 + (width - ui.text_width(&rounds, scale)) / 2;
                let color = crate::theme::theme().text;
                self.draw_tag(d, ui, &rounds, (left, under), color, scale);
            }
        }
    }

    fn draw_smoke(&self, d: &mut impl RaylibDraw, tick: u64, at: (i32, i32), zoom: f32) {
        let (width, height) = self.sprite_size(SpriteId::Smoke);
        let frames = self.frames(SpriteId::Smoke, 0).len() as u64;
        for puff in 0..SMOKE_PUFFS {
            let age = (tick + puff * SMOKE_TICKS / SMOKE_PUFFS) % SMOKE_TICKS;
            let rise = SMOKE_RISE_CELLS * age as f32 / SMOKE_TICKS as f32;
            let drift = puff as i32 * 3 - 3;
            let spot = (
                at.0 + ((drift - width / 2) as f32 * zoom).round() as i32,
                at.1 - ((rise + height as f32 / 2.0) * zoom).round() as i32,
            );
            let frame = (age * frames / SMOKE_TICKS) as usize;
            self.draw_sprite(d, SpriteId::Smoke, &Placement::neutral(frame, spot, zoom));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_core::IRect;
    use sf_sim::{Material, World};

    fn ground(surface: impl Fn(i32) -> i32) -> World {
        let mut world = World::new(120, 100, 1);
        for x in 0..120 {
            for y in surface(x)..100 {
                world.place(x, y, Material::Rock);
            }
        }
        world
    }

    fn standing(bottom: i32) -> IRect {
        IRect::from_pos_size(40, bottom - 12, 24, 13)
    }

    #[test]
    fn the_tank_leans_with_the_ground() {
        let flat = ground(|_| 60);
        assert_eq!(tank_lean(&flat, standing(59)), 0.0);
        let rising = ground(|x| 60 - (x - 52) / 4);
        let up = tank_lean(&rising, standing(56));
        assert!(up < -10.0 && up > -18.0, "{up}");
        let sinking = ground(|x| 60 + (x - 52) / 4);
        assert_eq!(tank_lean(&sinking, standing(56)), -up);
        let cliff = ground(|x| 60 - (x - 52).max(-4));
        assert_eq!(tank_lean(&cliff, standing(51)), -LEAN_MAX_DEGREES);
    }

    #[test]
    fn the_helicopter_noses_into_its_speed() {
        assert_eq!(helicopter_lean(0.0), 0.0);
        assert_eq!(helicopter_lean(1.8), HELICOPTER_LEAN_DEGREES);
        assert_eq!(helicopter_lean(-9.0), -HELICOPTER_LEAN_DEGREES);
        assert!(helicopter_lean(0.9) > 0.0);
    }

    #[test]
    fn damage_shows_above_the_vehicle_even_on_the_killing_blow() {
        let mut game = crate::test_game::game_in_action();
        game.spawn_vehicle(VehicleKind::Tank, sf_core::IVec2 { x: 10, y: 10 });
        let id = game.vehicles()[0].id;
        assert_eq!(damage_anchor(&game, &[], id), Some((22, 3)));
        let wreck = GameEvent::VehicleDestroyed {
            vehicle: 9,
            x: 50,
            y: 60,
        };
        assert_eq!(damage_anchor(&game, &[wreck], 9), Some((50, 50)));
        assert_eq!(damage_anchor(&game, &[], 9), None);
    }

    #[test]
    fn only_the_helmet_of_the_driver_shows_above_the_turret() {
        assert_eq!(TANK_RIDER.top + TANK_RIDER.rows, TANK_TURRET_TOP);
        assert_eq!(TANK_RIDER.rows, 5);
    }

    #[test]
    fn a_driver_lends_his_colour_to_the_vehicle() {
        let mut game = crate::test_game::game_in_action();
        game.spawn_vehicle(VehicleKind::Tank, sf_core::IVec2 { x: 10, y: 10 });
        let teams = [Team::Green, Team::Blue];
        let mut vehicle = game.vehicles()[0].clone();
        assert_eq!(
            vehicle_team(&vehicle, game.units(), &teams),
            Team::ALL.len()
        );
        vehicle.driver = Some(0);
        let player = usize::from(game.units()[0].player);
        assert_eq!(
            vehicle_team(&vehicle, game.units(), &teams),
            teams[player].index()
        );
    }

    #[test]
    fn only_a_shell_blast_burns_at_its_heart() {
        let blast = |radius| GameEvent::Explosion { x: 7, y: 8, radius };
        assert_eq!(
            shell_blast(&blast(sf_game::SHELL_RADIUS), true),
            Some((7, 8))
        );
        assert_eq!(shell_blast(&blast(sf_game::SHELL_RADIUS), false), None);
        assert_eq!(shell_blast(&blast(sf_game::SHELL_RADIUS + 1), true), None);
    }
}
