use crate::battle_view::{
    BattleView, Pending, Placement, Tag, WorldFrame, body_center, draw_exhaust, hp_label_rect,
    marker_zone, team_of,
};
use crate::draw_stats;
use crate::effects::Struck;
use crate::idle;
use crate::interp::pixel_offset;
use crate::layout::{PAD, Rect as ViewRect};
use crate::parachute::{sway, sway_ticks};
use crate::shot_fx::{Muzzle, vehicle_muzzle};
use crate::sprite_atlas::Sprite;
use crate::ui::UiResources;
use crate::vehicle_rest::{Rest, ground_rest};
use raylib::prelude::*;
use sf_assets::skin::HEAD_ROOM;
use sf_assets::{SpriteId, Team};
use sf_game::tuning::{SUBMARINE_MAX_Y, SUBMARINE_MISSILES, TICKS_PER_SECOND, TURRET_ROW};
use sf_game::{
    Facing, Game, GameEvent, Phase, SHELL_RADIUS, Unit, Vehicle, VehicleKind, VehicleMotion,
};
use sf_sim::World;

pub const LEAN_MAX_DEGREES: f32 = 42.0;
pub const HELICOPTER_LEAN_DEGREES: f32 = 12.0;
pub const HELICOPTER_FLIGHT_LEAN_DEGREES: f32 = 16.0;
pub const SMOKE_BELOW_HP: i32 = 40;
const HELICOPTER_LEAN_SPEED: f32 = 1.8;
const ROTOR_TICKS: u64 = 3;
pub const SUBMARINE_LEAN_DEGREES: f32 = 8.0;
const PROPELLER_TICKS: u64 = 3;
const BOB_TICKS: u64 = 40;
const SLOW_BLINK_TICKS: u64 = 40;
const FAST_BLINK_TICKS: u64 = 6;
const URGENT_FUSE_TICKS: u32 = 10 * TICKS_PER_SECOND;
pub(crate) const SUBMARINE_BODY_AT: (i32, i32) = (-16, -7);
pub(crate) const SUBMARINE_PROPELLER_AT: (i32, i32) = (-16, -2);
const BUBBLES: u64 = 4;
const BUBBLE_TICKS: u64 = 32;
const IDLE_BUBBLE_TICKS: u64 = 96;
const BUBBLE_RISE_CELLS: f32 = 7.0;
const MISSILE_PIP_CELLS: i32 = 3;
const IDLE_ROTOR_TICKS: u64 = 9;
const LIGHT_TICKS: u64 = 24;
const TANK_TURRET_TOP: i32 = -16;
pub(crate) const TANK_BODY_AT: (i32, i32) = (-14, -12);
pub(crate) const TANK_TURRET_AT: (i32, i32) = (-7, TANK_TURRET_TOP);
pub(crate) const TANK_BARREL_MOUNT: (i32, i32) = (0, -12);
pub(crate) const HELICOPTER_BODY_AT: (i32, i32) = (-16, -7);
pub(crate) const HELICOPTER_TAIL_AT: (i32, i32) = (-15, -4);
pub(crate) const HELICOPTER_ROTOR_AT: (i32, i32) = (-16, -9);
const TANK_EXHAUST_AT: (i32, i32) = (-13, -8);
pub(crate) const BORER_HEAD_MOUNT: (i32, i32) = (6, -6);
const BORER_RIDER: Rider = Rider {
    left: -9,
    top: -12,
    rows: 5,
};
const CAB_GLINT: [(i32, i32); 2] = [(-3, -11), (-2, -10)];
const HEAD_SPIN_TICKS: u64 = 3;
const BORE_SHAKE_TICKS: u64 = 2;
const BORE_SHAKE_CELLS: f32 = 0.5;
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

pub fn resting_target(world: &World, vehicle: &Vehicle) -> Rest {
    if vehicle.boring() {
        return Rest::default();
    }
    match (vehicle.kind, vehicle.motion) {
        (VehicleKind::Tank | VehicleKind::Borer, VehicleMotion::Grounded) => {
            ground_rest(world, vehicle.rect(), LEAN_MAX_DEGREES)
        }
        (VehicleKind::Helicopter, VehicleMotion::Grounded) => {
            ground_rest(world, vehicle.rect(), HELICOPTER_LEAN_DEGREES)
        }
        (VehicleKind::Helicopter, VehicleMotion::Flying) => Rest {
            lean: helicopter_lean(vehicle.vel.x.to_f32()),
            sink: 0.0,
        },
        (VehicleKind::Submarine, VehicleMotion::Flying) => Rest {
            lean: submarine_lean(vehicle.vel.y.to_f32(), vehicle.facing),
            sink: 0.0,
        },
        _ => Rest::default(),
    }
}

pub fn submarine_lean(speed: f32, facing: Facing) -> f32 {
    let toward = if facing == Facing::Left { -1.0 } else { 1.0 };
    (speed / SUBMARINE_MAX_Y.to_f32()).clamp(-1.0, 1.0) * SUBMARINE_LEAN_DEGREES * toward
}

fn submarine_bob(tick: u64, id: u8) -> f32 {
    ((tick / BOB_TICKS + u64::from(id)) % 2) as f32
}

fn blink_frame(vehicle: &Vehicle, tick: u64) -> usize {
    let period = if (1..URGENT_FUSE_TICKS).contains(&vehicle.clock) {
        FAST_BLINK_TICKS
    } else {
        SLOW_BLINK_TICKS
    };
    (tick / period % 2) as usize
}

pub fn fuse_label(clock: u32) -> Option<(String, bool)> {
    (clock > 0).then(|| {
        let seconds = clock.div_ceil(TICKS_PER_SECOND);
        (format!("{seconds} s"), clock < URGENT_FUSE_TICKS)
    })
}

pub fn shown_muzzle(vehicle: &Vehicle, rest: Rest, recoil: f32) -> Muzzle {
    let rect = vehicle.rect();
    let rig = placed_rig(
        vehicle,
        (rect.min_x as f32, rect.min_y as f32),
        1.0,
        rest,
        recoil,
    );
    let upright = Rig {
        mirrored: false,
        ..rig
    };
    let sim = vehicle.muzzle();
    let turret = (vehicle.center().x, rect.min_y + TURRET_ROW);
    let (dx, dy) = ((sim.x - turret.0) as f32, (sim.y - turret.1) as f32);
    let (mount_x, mount_y) = cells(TANK_BARREL_MOUNT);
    let tip = upright.point((mount_x + dx, mount_y + dy));
    let mut muzzle = vehicle_muzzle(vehicle);
    let (sin, cos) = rest.lean.to_radians().sin_cos();
    let (x, y) = muzzle.aim;
    muzzle.at = (tip.x, tip.y);
    muzzle.aim = (x * cos - y * sin, x * sin + y * cos);
    muzzle
}

fn placed_rig(
    vehicle: &Vehicle,
    (left, top): (f32, f32),
    zoom: f32,
    rest: Rest,
    recoil: f32,
) -> Rig {
    let (width, height) = vehicle.kind.size();
    let drop = match vehicle.kind {
        VehicleKind::Tank | VehicleKind::Borer => height as f32,
        VehicleKind::Helicopter | VehicleKind::Submarine => height as f32 / 2.0,
    };
    let mirrored = vehicle.facing == Facing::Left;
    let kick = if mirrored { recoil } else { -recoil };
    Rig {
        pivot: Vector2::new(
            left + ((width / 2) as f32 + kick) * zoom,
            top + (drop + rest.sink) * zoom,
        ),
        zoom,
        lean: rest.lean,
        mirrored,
        squash: 1.0,
    }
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
    squash: f32,
}

impl Rig {
    fn point(&self, (x, y): (f32, f32)) -> Vector2 {
        let x = if self.mirrored { -x } else { x } * self.squash;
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
        let across = self.zoom * self.squash;
        let dest = Rectangle::new(
            self.pivot.x,
            self.pivot.y,
            width * across,
            rows as f32 * self.zoom,
        );
        let origin = Vector2::new(-left * across, -top * self.zoom);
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
        let across = self.zoom * self.squash;
        let dest = Rectangle::new(at.x, at.y, width * across, height * self.zoom);
        let (origin, turn) = if self.mirrored {
            (Vector2::new(width * across, half), aim)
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
    spin: u64,
    rider: Option<u8>,
    blink: usize,
    rotor_ticks: u64,
    head_frame: usize,
}

pub fn bore_shake(tick: u64, animated: bool) -> f32 {
    if animated && (tick / BORE_SHAKE_TICKS) % 2 == 1 {
        BORE_SHAKE_CELLS
    } else {
        0.0
    }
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

pub fn dropped_span(kind: VehicleKind, width_of: impl Fn(SpriteId) -> i32) -> (i32, i32) {
    let part = |id, left: i32| (left, left + width_of(id));
    let parts = match kind {
        VehicleKind::Tank => vec![
            part(SpriteId::TankBarrel, TANK_BARREL_MOUNT.0),
            part(SpriteId::TankBody, TANK_BODY_AT.0),
            part(SpriteId::TankTurret, TANK_TURRET_AT.0),
        ],
        VehicleKind::Borer => vec![
            part(SpriteId::BorerBody, TANK_BODY_AT.0),
            part(SpriteId::BorerHead, BORER_HEAD_MOUNT.0),
        ],
        VehicleKind::Helicopter => vec![
            part(SpriteId::HelicopterBody, HELICOPTER_BODY_AT.0),
            part(SpriteId::HelicopterTail, HELICOPTER_TAIL_AT.0),
            part(SpriteId::HelicopterRotor, HELICOPTER_ROTOR_AT.0),
        ],
        VehicleKind::Submarine => vec![
            part(SpriteId::SubmarineBody, SUBMARINE_BODY_AT.0),
            part(SpriteId::SubmarinePropeller, SUBMARINE_PROPELLER_AT.0),
        ],
    };
    parts
        .into_iter()
        .fold((i32::MAX, i32::MIN), |(left, right), (from, to)| {
            (left.min(from), right.max(to))
        })
}

pub fn ridden_icon_places(
    kind: VehicleKind,
    card: &ViewRect,
    scale: i32,
    width_of: impl Fn(SpriteId) -> i32,
) -> ((i32, i32), i32) {
    let (width, height) = kind.size();
    let (left, right) = dropped_span(kind, width_of);
    let drawn = (right - left) * scale;
    let column = card.w.max(drawn);
    let origin = (
        card.x + (column - drawn) / 2 - (width / 2 + left) * scale,
        card.y + (card.h - height * scale) / 2,
    );
    (origin, card.x + column + PAD * scale)
}

fn rig_of(kind: VehicleKind, origin: (i32, i32), zoom: f32) -> Rig {
    let (width, height) = kind.size();
    let drop = match kind {
        VehicleKind::Tank | VehicleKind::Borer => height as f32,
        VehicleKind::Helicopter | VehicleKind::Submarine => height as f32 / 2.0,
    };
    Rig {
        pivot: Vector2::new(
            origin.0 as f32 + (width / 2) as f32 * zoom,
            origin.1 as f32 + drop * zoom,
        ),
        zoom,
        lean: 0.0,
        mirrored: false,
        squash: 1.0,
    }
}

fn roof_rows(vehicle: &Vehicle) -> i32 {
    match (vehicle.kind, vehicle.motion, vehicle.driver) {
        (VehicleKind::Tank | VehicleKind::Borer, VehicleMotion::Parachute, _) => 15,
        (VehicleKind::Helicopter, VehicleMotion::Parachute, _) => 14,
        (VehicleKind::Tank | VehicleKind::Borer, _, Some(_)) => 7,
        (VehicleKind::Tank | VehicleKind::Borer, _, None) => 3,
        (VehicleKind::Helicopter, _, _) => 2,
        (VehicleKind::Submarine, VehicleMotion::Parachute, _) => 13,
        (VehicleKind::Submarine, _, _) => 1,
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
            spin: 0,
            rider: None,
            blink: 0,
            rotor_ticks: ROTOR_TICKS,
            head_frame: 0,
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
            VehicleKind::Borer => {
                let body = self.first_frame(SpriteId::BorerBody, pose.tracks, pose.team);
                rig.part(d, body, cells(TANK_BODY_AT), body.height());
                if self.draw_rider(d, rig, pose, BORER_RIDER, players) {
                    for cell in CAB_GLINT {
                        rig.glint(d, cell);
                    }
                }
                let head = self.first_frame(SpriteId::BorerHead, pose.head_frame, pose.team);
                rig.barrel(d, head, cells(BORER_HEAD_MOUNT), pose.aim_degrees);
            }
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
                    (pose.spin / pose.rotor_ticks) as usize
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
            VehicleKind::Submarine => {
                let body = self.first_frame(SpriteId::SubmarineBody, pose.blink, pose.team);
                rig.part(d, body, cells(SUBMARINE_BODY_AT), body.height());
                let propeller = self.first_frame(SpriteId::SubmarinePropeller, pose.tracks, 0);
                rig.part(
                    d,
                    propeller,
                    cells(SUBMARINE_PROPELLER_AT),
                    propeller.height(),
                );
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
        pending: &mut Vec<Pending>,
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
            let smoothed = frame
                .effects
                .sway_of(vehicle.id)
                .is_some_and(|sway| sway.lift != 0.0);
            let lead = (lead.0, if smoothed { 0.0 } else { lead.1 });
            let ahead = pixel_offset(lead, zoom);
            let base = to_screen((rect.min_x, rect.min_y));
            let level = (base.0 + ahead.0, base.1 + ahead.1);
            let rest = frame
                .effects
                .rest_of(vehicle.id)
                .unwrap_or_else(|| resting_target(game.world(), vehicle));
            let diver = vehicle.kind == VehicleKind::Submarine;
            let afloat = diver && game.submarine_afloat(vehicle);
            let resting = afloat && vehicle.motion == VehicleMotion::Grounded;
            let rest = Rest {
                sink: rest.sink
                    + if resting && frame.animations {
                        submarine_bob(tick, vehicle.id)
                    } else {
                        0.0
                    },
                ..rest
            };
            let thrust = diver && (vehicle.vel.x.to_f32() != 0.0 || vehicle.vel.y.to_f32() != 0.0);
            let mut rig = placed_rig(
                vehicle,
                (level.0 as f32, level.1 as f32),
                zoom,
                rest,
                frame.effects.recoil_of(vehicle.id),
            );
            rig.pivot.y += frame.effects.staging().sinking(vehicle.id) * zoom;
            let origin = (level.0, level.1 + (rest.sink * zoom).round() as i32);
            let weight = frame.effects.sway_of(vehicle.id);
            if let Some(weight) = weight {
                rig.mirrored = weight.facing == Facing::Left;
                rig.squash = weight.squash;
            }
            let idling = idle_engine(vehicle);
            let boring = vehicle.boring();
            let running =
                idling && !boring && matches!(vehicle.kind, VehicleKind::Tank | VehicleKind::Borer);
            if running {
                rig.pivot.y -= idle::engine_shake(frame.seconds, frame.animations) * zoom;
            }
            if boring {
                rig.pivot.x += bore_shake(tick, frame.animations) * zoom;
            }
            let spin = weight.map_or(tick as f32, |weight| weight.spin) as u64;
            let pose = Pose {
                team: vehicle_team(vehicle, game.units(), self.teams()),
                aim_degrees: frame
                    .effects
                    .head_of(vehicle.id)
                    .filter(|_| vehicle.kind == VehicleKind::Borer)
                    .unwrap_or(vehicle.aim_tenths as f32 / 10.0),
                tracks: if thrust {
                    (spin / PROPELLER_TICKS % 4) as usize
                } else if diver {
                    0
                } else {
                    vehicle.pos.x.floor().rem_euclid(4) as usize
                },
                active: spinning(vehicle) && (!idling || frame.animations),
                tick,
                spin,
                rider: vehicle.driver,
                blink: blink_frame(vehicle, tick),
                rotor_ticks: if idling {
                    IDLE_ROTOR_TICKS
                } else {
                    ROTOR_TICKS
                },
                head_frame: if boring && frame.animations {
                    (tick / HEAD_SPIN_TICKS) as usize
                } else {
                    0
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
            if afloat && frame.animations {
                draw_bubbles(d, rig, tick, thrust);
            }
            if running {
                let nozzle = rig.point(cells(TANK_EXHAUST_AT));
                let rear = (nozzle.x.round() as i32, nozzle.y.round() as i32);
                let time = (frame.seconds, frame.animations);
                draw_exhaust(d, (rear, vehicle.facing), zoom, time);
            }
            if vehicle.hp < SMOKE_BELOW_HP {
                self.draw_smoke(d, tick, (origin.0 + width / 2, origin.1), zoom);
            }
            let scale = frame.label_scale;
            let gap = zoom.round() as i32;
            let tint = vehicle
                .driver
                .and_then(|driver| game.units().get(usize::from(driver)))
                .map_or(sf_assets::NEUTRAL_TEAM.light, |unit| {
                    self.team_color(unit.player)
                });
            let text = vehicle.hp.to_string();
            let size = (ui.text_width(&text, scale), ui.text_size(scale));
            let wanted = hp_label_rect(origin, width, Some(roof), size, gap);
            let marked = vehicle.driver.is_some()
                && vehicle.driver == game.active_unit()
                && matches!(game.phase(), Phase::TurnIntro | Phase::Action);
            let marker = marked.then_some(origin.0 + width / 2);
            let crown = marker.map_or(wanted.y, |center| {
                marker_zone(center, wanted.y - gap, zoom).y
            });
            let above = fuse_label(vehicle.clock)
                .filter(|_| diver)
                .map(|(countdown, urgent)| {
                    let tint = if urgent {
                        crate::theme::theme().danger
                    } else {
                        crate::theme::theme().text
                    };
                    let size = (ui.text_width(&countdown, scale), ui.text_size(scale));
                    let rect = crate::layout::Rect {
                        x: origin.0 + (width - size.0) / 2,
                        y: crown - size.1 - gap.max(2 * scale),
                        w: size.0,
                        h: size.1,
                    };
                    Tag {
                        text: countdown.to_string(),
                        rect,
                        tint,
                    }
                });
            pending.push(Pending {
                target: Struck::Vehicle(vehicle.id),
                number: Tag {
                    text,
                    rect: wanted,
                    tint,
                },
                above,
                marker,
                stock: None,
                work: frame
                    .sight
                    .as_ref()
                    .filter(|sight| sight.owns(vehicle.rect()))
                    .map(|_| vehicle.rect()),
                aim: frame
                    .sight
                    .as_ref()
                    .filter(|sight| sight.aims_at(vehicle.rect()))
                    .map(|_| {
                        let size = (rect.width(), rect.height());
                        body_center(origin, size, zoom)
                    }),
            });
            if diver && vehicle.motion == VehicleMotion::Flying {
                let under = origin.1 + (rect.height() as f32 * zoom).round() as i32 + gap;
                draw_missile_pips(d, vehicle.rounds, (origin.0 + width / 2, under), zoom);
            } else if vehicle.motion == VehicleMotion::Flying || boring {
                let rounds = vehicle.rounds.to_string();
                let under = origin.1 + (rect.height() as f32 * zoom).round() as i32 + gap;
                let left = origin.0 + (width - ui.text_width(&rounds, scale)) / 2;
                let color = crate::theme::theme().text;
                self.draw_tag(d, ui, &rounds, (left, under), color, scale);
            }
        }
    }

    pub(crate) fn draw_missile_stock(
        &self,
        d: &mut impl RaylibDraw,
        rounds: u8,
        (left, top): (i32, i32),
        scale: i32,
    ) {
        let width = self.sprite_size(SpriteId::ProjCruiseMissile).0 * scale;
        for slot in 0..SUBMARINE_MISSILES {
            let at = (left + i32::from(slot) * (width + scale), top);
            if slot < rounds {
                let placement = Placement::neutral(0, at, scale as f32);
                self.draw_sprite(d, SpriteId::ProjCruiseMissile, &placement);
            } else {
                draw_stats::record_shape();
                d.draw_rectangle_lines(
                    at.0,
                    at.1,
                    width,
                    scale * MISSILE_PIP_CELLS,
                    crate::gfx::color(crate::theme::theme().text_dim),
                );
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

fn draw_missile_pips(d: &mut impl RaylibDraw, rounds: u8, (center, top): (i32, i32), zoom: f32) {
    let side = ((MISSILE_PIP_CELLS as f32 * zoom).round() as i32).max(3);
    let step = side + side / 2;
    let left = center - (step * i32::from(SUBMARINE_MISSILES) - side / 2) / 2;
    for slot in 0..SUBMARINE_MISSILES {
        let x = left + i32::from(slot) * step;
        let color = if slot < rounds {
            crate::theme::theme().accent
        } else {
            crate::theme::theme().button
        };
        draw_stats::record_shape();
        d.draw_rectangle(x, top, side, side, crate::gfx::color(color));
    }
}

fn draw_bubbles(d: &mut impl RaylibDraw, rig: Rig, tick: u64, thrust: bool) {
    let (period, count) = if thrust {
        (BUBBLE_TICKS, BUBBLES)
    } else {
        (IDLE_BUBBLE_TICKS, BUBBLES / 2)
    };
    for bubble in 0..count {
        let age = (tick + bubble * period / count) % period;
        let share = age as f32 / period as f32;
        let back = if thrust { 8.0 * share } else { 0.0 };
        let at = rig.point((
            -15.0 - back - bubble as f32 * 1.5,
            3.0 - BUBBLE_RISE_CELLS * share,
        ));
        draw_stats::record_shape();
        d.draw_rectangle_lines(
            at.x as i32,
            at.y as i32,
            (2.0 * rig.zoom) as i32,
            (2.0 * rig.zoom) as i32,
            crate::gfx::color(crate::theme::theme().text),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ridden_vehicle_keeps_to_its_column_before_the_text() {
        let catalog = sf_assets::Catalog::load();
        let width_of = |id: SpriteId| catalog.sprite(id).width as i32 / id.density();
        let kinds = [
            VehicleKind::Tank,
            VehicleKind::Helicopter,
            VehicleKind::Borer,
            VehicleKind::Submarine,
        ];
        for kind in kinds {
            for scale in 1..=4 {
                let card = ViewRect {
                    x: 4 * scale,
                    y: 100,
                    w: 28 * scale,
                    h: 28 * scale,
                };
                let (origin, text_x) = ridden_icon_places(kind, &card, scale, width_of);
                let (left, right) = dropped_span(kind, width_of);
                let pivot = origin.0 + kind.size().0 / 2 * scale;
                assert!(pivot + left * scale >= card.x, "{kind:?} {scale}");
                assert!(pivot + right * scale + 3 <= text_x, "{kind:?} {scale}");
            }
        }
    }
    #[test]
    fn the_exhaust_leaves_the_rear_of_the_drawn_hull() {
        let mut game = crate::test_game::game_in_action();
        game.spawn_vehicle(VehicleKind::Tank, sf_core::IVec2 { x: 10, y: 10 });
        let mut vehicle = game.vehicles()[0].clone();
        let nozzle = |vehicle: &Vehicle, lean, sink| {
            let rest = Rest { lean, sink };
            placed_rig(vehicle, (0.0, 0.0), 1.0, rest, 0.0).point(cells(TANK_EXHAUST_AT))
        };
        for (facing, side) in [(Facing::Right, -1.0), (Facing::Left, 1.0)] {
            vehicle.facing = facing;
            let level = nozzle(&vehicle, 0.0, 0.0);
            assert_eq!((level.x, level.y), (12.0 + side * 13.0, 5.0));
            assert_eq!(nozzle(&vehicle, 0.0, 3.0).y, level.y + 3.0);
            let leaning = nozzle(&vehicle, 20.0, 0.0);
            assert!(
                (leaning.y - level.y) * side > 3.0,
                "{facing:?} {}",
                leaning.y
            );
        }
    }

    #[test]
    fn the_cannon_flashes_at_the_end_of_the_barrel_as_shown() {
        let mut game = crate::test_game::game_in_action();
        game.spawn_vehicle(VehicleKind::Tank, sf_core::IVec2 { x: 60, y: 40 });
        let mut tank = game.vehicles()[0].clone();
        for facing in [Facing::Right, Facing::Left] {
            tank.facing = facing;
            let level = shown_muzzle(&tank, Rest::default(), 0.0);
            assert!((level.at.0 - tank.muzzle().x as f32).abs() < 0.01);
            assert!((level.at.1 - tank.muzzle().y as f32).abs() < 0.01);
            assert_eq!(level.aim, vehicle_muzzle(&tank).aim);
            let sunk = Rest {
                lean: 0.0,
                sink: 3.0,
            };
            assert_eq!(shown_muzzle(&tank, sunk, 0.0).at.1, level.at.1 + 3.0);
        }
        tank.facing = Facing::Right;
        let level = shown_muzzle(&tank, Rest::default(), 0.0);
        let tipped = Rest {
            lean: 20.0,
            sink: 0.0,
        };
        let down = shown_muzzle(&tank, tipped, 0.0);
        assert!(down.at.1 > level.at.1 + 2.0, "{:?} {:?}", down.at, level.at);
        assert!(down.aim.1 > level.aim.1);
    }

    #[test]
    fn the_helicopter_noses_into_its_speed() {
        assert_eq!(helicopter_lean(0.0), 0.0);
        assert_eq!(helicopter_lean(1.8), HELICOPTER_LEAN_DEGREES);
        assert_eq!(helicopter_lean(-9.0), -HELICOPTER_LEAN_DEGREES);
        assert!(helicopter_lean(0.9) > 0.0);
    }

    #[test]
    fn a_submarine_noses_up_and_down_with_its_speed() {
        assert_eq!(submarine_lean(0.0, Facing::Right), 0.0);
        assert_eq!(submarine_lean(5.0, Facing::Right), SUBMARINE_LEAN_DEGREES);
        assert_eq!(submarine_lean(5.0, Facing::Left), -SUBMARINE_LEAN_DEGREES);
        assert!(submarine_lean(-0.4, Facing::Right) < 0.0);
    }

    #[test]
    fn the_fuse_counts_in_seconds_and_turns_urgent() {
        assert_eq!(fuse_label(0), None);
        assert_eq!(fuse_label(1800), Some(("30 s".to_string(), false)));
        assert_eq!(fuse_label(1590), Some(("27 s".to_string(), false)));
        assert_eq!(fuse_label(599), Some(("10 s".to_string(), true)));
        assert_eq!(fuse_label(1), Some(("1 s".to_string(), true)));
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
