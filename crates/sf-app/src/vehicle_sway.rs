use crate::anim::{BounceSpring, damp};
use crate::vehicle_view::{HELICOPTER_FLIGHT_LEAN_DEGREES, helicopter_lean};
use sf_game::tuning::TANK_SPEED;
use sf_game::{Facing, Vehicle, VehicleKind, VehicleMotion};

pub const PITCH_MAX_DEGREES: f32 = 4.0;
pub const LIFT_FRAMES: u8 = 6;
pub const TURN_FRAMES: u8 = 8;
pub const SPIN_FRAMES: f32 = 30.0;
const PITCH_STIFFNESS: f32 = 140.0;
const PITCH_DAMPING: f32 = 12.0;
const TANK_FULL_ACCELERATION: f32 = 0.02;
const FLIGHT_FULL_ACCELERATION: f32 = 0.08;
const FLIGHT_ACCELERATION_DEGREES: f32 = 4.0;
const FLIGHT_LEAN_RATE: f32 = 8.0;
const LIFT_REACH_ROWS: i32 = 5;
const NARROWEST: f32 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sway {
    pub pitch: f32,
    pub flight_lean: Option<f32>,
    pub lift: f32,
    pub squash: f32,
    pub facing: Facing,
    pub spin: f32,
}

#[derive(Clone, Copy, Debug)]
struct Track {
    id: u8,
    tick: u64,
    speed: f32,
    acceleration: f32,
    row: i32,
    facing: Facing,
    pitch: BounceSpring,
    lean: f32,
    lift_from: f32,
    lift_left: u8,
    turn_left: u8,
    power: f32,
    spin: f32,
}

pub fn flight_lean(speed: f32, acceleration: f32) -> f32 {
    let pushed =
        (acceleration / FLIGHT_FULL_ACCELERATION).clamp(-1.0, 1.0) * FLIGHT_ACCELERATION_DEGREES;
    (helicopter_lean(speed) + pushed).clamp(
        -HELICOPTER_FLIGHT_LEAN_DEGREES,
        HELICOPTER_FLIGHT_LEAN_DEGREES,
    )
}

fn ahead(facing: Facing) -> f32 {
    if facing == Facing::Left { -1.0 } else { 1.0 }
}

fn powered(vehicle: &Vehicle) -> bool {
    match vehicle.kind {
        VehicleKind::Helicopter => {
            vehicle.driver.is_some()
                || matches!(
                    vehicle.motion,
                    VehicleMotion::Flying | VehicleMotion::Landing
                )
        }
        VehicleKind::Submarine => vehicle.vel.x.to_f32() != 0.0 || vehicle.vel.y.to_f32() != 0.0,
        VehicleKind::Tank | VehicleKind::Borer => false,
    }
}

fn wheeled(kind: VehicleKind) -> bool {
    matches!(kind, VehicleKind::Tank | VehicleKind::Borer)
}

impl Track {
    fn new(vehicle: &Vehicle, tick: u64) -> Track {
        Track {
            id: vehicle.id,
            tick,
            speed: vehicle.vel.x.to_f32(),
            acceleration: 0.0,
            row: vehicle.rect().min_y,
            facing: vehicle.facing,
            pitch: BounceSpring::default(),
            lean: helicopter_lean(vehicle.vel.x.to_f32()),
            lift_from: 0.0,
            lift_left: 0,
            turn_left: 0,
            power: if powered(vehicle) { 1.0 } else { 0.0 },
            spin: 0.0,
        }
    }

    fn lift(&self) -> f32 {
        self.lift_from * f32::from(self.lift_left) / f32::from(LIFT_FRAMES)
    }

    fn advance(&mut self, vehicle: &Vehicle, tick: u64, dt: f32) {
        let ticks = tick.saturating_sub(self.tick);
        let speed = vehicle.vel.x.to_f32();
        if ticks > 0 {
            self.acceleration = (speed - self.speed) / ticks as f32;
            self.speed = speed;
            self.tick = tick;
        }
        if dt <= 0.0 {
            return;
        }
        self.lift_left = self.lift_left.saturating_sub(1);
        self.turn_left = self.turn_left.saturating_sub(1);
        let row = vehicle.rect().min_y;
        let climbed = self.row - row;
        if climbed != 0 {
            let grounded = wheeled(vehicle.kind) && vehicle.motion == VehicleMotion::Grounded;
            if grounded && climbed.abs() <= LIFT_REACH_ROWS {
                self.lift_from = self.lift() + climbed as f32;
                self.lift_left = LIFT_FRAMES;
            }
            self.row = row;
        }
        if vehicle.facing != self.facing {
            self.facing = vehicle.facing;
            self.turn_left = TURN_FRAMES;
        }
        let surge = if wheeled(vehicle.kind) && !vehicle.boring() {
            (self.acceleration * ahead(vehicle.facing) / TANK_FULL_ACCELERATION).clamp(-1.0, 1.0)
                * (speed.abs() / TANK_SPEED.to_f32())
                    .min(1.0)
                    .max(if self.acceleration == 0.0 { 0.0 } else { 0.5 })
        } else {
            0.0
        };
        let target = -surge * PITCH_MAX_DEGREES * ahead(vehicle.facing);
        self.pitch.step(target, PITCH_STIFFNESS, PITCH_DAMPING, dt);
        let flight = flight_lean(speed, self.acceleration);
        self.lean = damp(self.lean, flight, FLIGHT_LEAN_RATE, dt);
        let step = 1.0 / SPIN_FRAMES;
        self.power = if powered(vehicle) {
            (self.power + step).min(1.0)
        } else {
            (self.power - step).max(0.0)
        };
        self.spin += self.power * ticks as f32;
    }

    fn sway(&self, vehicle: &Vehicle) -> Sway {
        let turned = 1.0 - f32::from(self.turn_left) / f32::from(TURN_FRAMES);
        let squash = (std::f32::consts::PI * turned).cos().abs().max(NARROWEST);
        let facing = match (turned < 0.5, self.facing) {
            (false, facing) => facing,
            (true, Facing::Left) => Facing::Right,
            (true, Facing::Right) => Facing::Left,
        };
        let flying =
            vehicle.kind == VehicleKind::Helicopter && vehicle.motion == VehicleMotion::Flying;
        Sway {
            pitch: self
                .pitch
                .value
                .clamp(-PITCH_MAX_DEGREES, PITCH_MAX_DEGREES),
            flight_lean: flying.then_some(self.lean),
            lift: self.lift(),
            squash,
            facing,
            spin: self.spin,
        }
    }
}

#[derive(Default)]
pub struct VehicleSways {
    tracks: Vec<Track>,
    shown: Vec<(u8, Sway)>,
}

impl VehicleSways {
    pub fn settle(&mut self, vehicles: &[Vehicle], tick: u64, dt: f32, animated: bool) {
        if !animated {
            self.tracks.clear();
            self.shown.clear();
            return;
        }
        let mut tracks = Vec::with_capacity(vehicles.len());
        self.shown.clear();
        for vehicle in vehicles {
            let mut track = self
                .tracks
                .iter()
                .find(|track| track.id == vehicle.id && track.tick <= tick)
                .copied()
                .unwrap_or_else(|| Track::new(vehicle, tick));
            track.advance(vehicle, tick, dt);
            self.shown.push((vehicle.id, track.sway(vehicle)));
            tracks.push(track);
        }
        self.tracks = tracks;
    }

    pub fn of(&self, vehicle: u8) -> Option<Sway> {
        self.shown
            .iter()
            .find(|&&(id, _)| id == vehicle)
            .map(|&(_, sway)| sway)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_core::{Fx, IVec2};
    use sf_game::tuning::HELICOPTER_MAX_X;

    const FRAME: f32 = 1.0 / 60.0;

    fn parked(kind: VehicleKind) -> Vehicle {
        let mut game = crate::test_game::game_in_action();
        game.spawn_vehicle(kind, IVec2 { x: 40, y: 40 });
        let mut vehicle = game.vehicles()[0].clone();
        vehicle.motion = VehicleMotion::Grounded;
        vehicle
    }

    fn frames(
        sways: &mut VehicleSways,
        vehicle: &mut Vehicle,
        tick: &mut u64,
        count: u32,
        change: impl Fn(&mut Vehicle),
    ) -> Vec<Sway> {
        (0..count)
            .map(|_| {
                change(vehicle);
                *tick += 1;
                sways.settle(std::slice::from_ref(vehicle), *tick, FRAME, true);
                sways.of(vehicle.id).expect("sway")
            })
            .collect()
    }

    fn started(kind: VehicleKind) -> (VehicleSways, Vehicle, u64) {
        let mut sways = VehicleSways::default();
        let mut vehicle = parked(kind);
        let mut tick = 0;
        frames(&mut sways, &mut vehicle, &mut tick, 1, |_| {});
        (sways, vehicle, tick)
    }

    #[test]
    fn a_tank_lifts_its_nose_to_start_and_dips_to_brake() {
        let (mut sways, mut tank, mut tick) = started(VehicleKind::Tank);
        let pull = Fx::from_ratio(1, 60);
        let start = frames(&mut sways, &mut tank, &mut tick, 20, |tank| {
            tank.vel.x += pull
        });
        assert!(start.iter().any(|sway| sway.pitch < -1.0));
        let cruise = frames(&mut sways, &mut tank, &mut tick, 120, |_| {});
        assert!(cruise[119].pitch.abs() < 0.01);
        assert!(cruise.iter().any(|sway| sway.pitch > 0.05));
        let brake = frames(&mut sways, &mut tank, &mut tick, 20, |tank| {
            tank.vel.x -= pull
        });
        assert!(brake.iter().any(|sway| sway.pitch > 1.0));
        assert!(
            start
                .iter()
                .chain(&brake)
                .all(|sway| sway.pitch.abs() <= PITCH_MAX_DEGREES)
        );
    }

    #[test]
    fn a_step_is_smoothed_over_six_frames() {
        let (mut sways, mut tank, mut tick) = started(VehicleKind::Tank);
        tank.pos.y -= Fx::from_int(3);
        let climb = frames(&mut sways, &mut tank, &mut tick, 8, |_| {});
        let lifts: Vec<f32> = climb.iter().map(|sway| sway.lift).collect();
        assert_eq!(lifts[0], 3.0);
        assert!(lifts.windows(2).all(|pair| pair[1] <= pair[0]));
        assert!(lifts[5] > 0.0);
        assert_eq!(lifts[6], 0.0);
    }

    #[test]
    fn a_turn_takes_eight_frames() {
        let (mut sways, mut tank, mut tick) = started(VehicleKind::Tank);
        tank.facing = Facing::Left;
        let turn = frames(&mut sways, &mut tank, &mut tick, 9, |_| {});
        assert_eq!(turn[0].facing, Facing::Right);
        assert!(turn[4].squash < 0.2);
        assert_eq!(turn[4].facing, Facing::Left);
        assert_eq!((turn[8].facing, turn[8].squash), (Facing::Left, 1.0));
        assert!(turn.iter().all(|sway| (0.1..=1.0).contains(&sway.squash)));
    }

    #[test]
    fn a_rotor_takes_thirty_frames_to_reach_its_pace() {
        let (mut sways, mut helicopter, mut tick) = started(VehicleKind::Helicopter);
        helicopter.driver = Some(0);
        let spin = frames(&mut sways, &mut helicopter, &mut tick, 40, |_| {});
        let pace: Vec<f32> = spin
            .windows(2)
            .map(|pair| pair[1].spin - pair[0].spin)
            .collect();
        assert!(pace[0] < 0.1);
        assert!(pace.windows(2).all(|pair| pair[1] >= pair[0] - 1.0e-3));
        assert!((pace[38] - 1.0).abs() < 1.0e-3);
        assert!(pace[27] < 1.0);
    }

    #[test]
    fn a_helicopter_leans_with_speed_and_push_up_to_sixteen_degrees() {
        let (mut sways, mut helicopter, mut tick) = started(VehicleKind::Helicopter);
        helicopter.motion = VehicleMotion::Flying;
        let pull = Fx::from_ratio(1, 10);
        let push = frames(&mut sways, &mut helicopter, &mut tick, 60, |helicopter| {
            helicopter.vel.x = (helicopter.vel.x + pull).min(HELICOPTER_MAX_X);
        });
        let leans: Vec<f32> = push.iter().filter_map(|sway| sway.flight_lean).collect();
        assert_eq!(leans.len(), 60);
        assert!(leans[0] < 3.0);
        assert!(
            leans
                .iter()
                .all(|lean| lean.abs() <= HELICOPTER_FLIGHT_LEAN_DEGREES)
        );
        assert!(leans.iter().any(|&lean| lean > 10.0), "{leans:?}");
        assert_eq!(flight_lean(1.8, 0.0), 12.0);
        assert_eq!(flight_lean(0.0, 0.08), 4.0);
        assert_eq!(flight_lean(9.0, 9.0), HELICOPTER_FLIGHT_LEAN_DEGREES);
        assert_eq!(flight_lean(-9.0, -9.0), -HELICOPTER_FLIGHT_LEAN_DEGREES);
        helicopter.vel.x = Fx::ZERO;
        let rest = frames(&mut sways, &mut helicopter, &mut tick, 120, |_| {});
        assert!(rest[119].flight_lean.expect("lean").abs() < 0.01);
    }

    #[test]
    fn nothing_sways_without_animations() {
        let (mut sways, tank, tick) = started(VehicleKind::Tank);
        sways.settle(std::slice::from_ref(&tank), tick + 1, FRAME, false);
        assert_eq!(sways.of(tank.id), None);
    }
}
