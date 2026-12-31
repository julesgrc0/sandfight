pub(crate) mod borer;
#[cfg(test)]
mod hatch_tests;
mod helicopter;
pub(crate) mod submarine;
#[cfg(test)]
mod submarine_tests;
pub(crate) mod tank;
mod topple;

use crate::event::GameEvent;
use crate::explosion::falloff;
use crate::flyover::{Cargo, FlyoverKind};
use crate::game::{Game, Phase};
use crate::input::Buttons;
use crate::tuning::{
    BARREL_LENGTH, BORE_BITES, BORE_CLOCK, BORER_HEIGHT, BORER_WIDTH, BULLET_TICKS, EJECT_VELOCITY,
    EXIT_RISE, EXIT_SHIFT, GRAVITY, HAZARD_INTERVAL_TICKS, HELICOPTER_HEIGHT, HELICOPTER_ROUNDS,
    HELICOPTER_WIDTH, LIQUID_FALL_SPEED, MAX_FALL_SPEED, MAX_VEHICLES, PARACHUTE_FALL_SPEED,
    SUBMARINE_BLAST_DAMAGE, SUBMARINE_BLAST_RADIUS, SUBMARINE_FUSE_TICKS, SUBMARINE_HEIGHT,
    SUBMARINE_HP, SUBMARINE_MISSILES, SUBMARINE_WATERLINE, SUBMARINE_WIDTH, TANK_AIM_MAX,
    TANK_AIM_MIN, TANK_FINE_TICKS, TANK_HEIGHT, TANK_SWING_TICKS, TANK_WIDTH, TURRET_ROW,
    UNIT_HEIGHT, UNIT_WIDTH, VEHICLE_CORROSION_DAMAGE, VEHICLE_DROP_ODDS, VEHICLE_DROWN_DAMAGE,
    VEHICLE_HP, VEHICLE_MAX_SPEED, VEHICLE_REACH, VERTICAL_DEGREES, WRECK_DAMAGE, WRECK_KNOCKBACK,
    WRECK_RADIUS,
};
use crate::unit::{Facing, Motion};
use serde::{Deserialize, Serialize};
use sf_core::{Angle, Fx, FxVec2, IRect, IVec2};
use sf_sim::{Material, MaterialKind, SPECK_SIZE, World};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VehicleKind {
    Tank,
    Helicopter,
    Borer,
    Submarine,
}

const DROPPED_KINDS: [VehicleKind; 3] = [
    VehicleKind::Tank,
    VehicleKind::Helicopter,
    VehicleKind::Borer,
];

impl VehicleKind {
    pub fn max_hp(self) -> i32 {
        match self {
            VehicleKind::Tank | VehicleKind::Helicopter | VehicleKind::Borer => VEHICLE_HP,
            VehicleKind::Submarine => SUBMARINE_HP,
        }
    }

    fn draught(self) -> Option<i32> {
        match self {
            VehicleKind::Tank | VehicleKind::Borer => None,
            VehicleKind::Helicopter => Some(0),
            VehicleKind::Submarine => Some(SUBMARINE_WATERLINE),
        }
    }

    pub fn size(self) -> (i32, i32) {
        match self {
            VehicleKind::Tank => (TANK_WIDTH, TANK_HEIGHT),
            VehicleKind::Helicopter => (HELICOPTER_WIDTH, HELICOPTER_HEIGHT),
            VehicleKind::Borer => (BORER_WIDTH, BORER_HEIGHT),
            VehicleKind::Submarine => (SUBMARINE_WIDTH, SUBMARINE_HEIGHT),
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VehicleMotion {
    Parachute,
    Falling,
    Grounded,
    Flying,
    Landing,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Vehicle {
    pub id: u8,
    pub kind: VehicleKind,
    pub pos: FxVec2,
    pub vel: FxVec2,
    pub facing: Facing,
    pub motion: VehicleMotion,
    pub hp: i32,
    pub driver: Option<u8>,
    pub aim_tenths: i32,
    pub aim_held: u8,
    pub clock: u32,
    pub rounds: u8,
    pub under: Vec<u8>,
    pub leaving: bool,
}

impl Vehicle {
    pub fn rect(&self) -> IRect {
        let cell = self.pos.floor();
        let (width, height) = self.kind.size();
        IRect::from_pos_size(cell.x, cell.y, width, height)
    }

    pub fn muzzle(&self) -> IVec2 {
        let turret = FxVec2::from_ints(self.center().x, self.rect().min_y + TURRET_ROW);
        (turret + self.aim_direction().scale(Fx::from_int(BARREL_LENGTH))).floor()
    }

    pub(crate) fn aim_direction(&self) -> FxVec2 {
        let aim = Angle::from_tenths(self.aim_tenths);
        let angle = match self.facing {
            Facing::Right => aim,
            Facing::Left => aim.mirrored(),
        };
        angle.dir()
    }

    pub fn center(&self) -> IVec2 {
        let rect = self.rect();
        let (width, height) = self.kind.size();
        IVec2 {
            x: rect.min_x + width / 2,
            y: rect.min_y + height / 2,
        }
    }
}

pub(crate) fn flooded(world: &World, rect: IRect) -> bool {
    half_filled(world, rect, |material| material == Material::Water)
}

fn gap(a: IRect, b: IRect) -> i32 {
    let across = (b.min_x - a.max_x).max(a.min_x - b.max_x);
    let down = (b.min_y - a.max_y).max(a.min_y - b.max_y);
    across.max(down).max(0)
}

pub(crate) fn hull_distance(rect: IRect, at: IVec2) -> Fx {
    let x = at.x.clamp(rect.min_x, rect.max_x);
    let y = at.y.clamp(rect.min_y, rect.max_y);
    FxVec2::from_ints(x - at.x, y - at.y).length()
}

fn seat(vehicle: &Vehicle) -> IVec2 {
    let center = vehicle.center();
    IVec2 {
        x: center.x - UNIT_WIDTH / 2,
        y: center.y - UNIT_HEIGHT / 2,
    }
}

pub(crate) fn obstructed(world: &World, rect: IRect, kind: VehicleKind) -> bool {
    match kind {
        VehicleKind::Helicopter | VehicleKind::Submarine => world.rect_blocked(rect),
        VehicleKind::Tank | VehicleKind::Borer => {
            rect.intersect(&world.bounds()) != rect
                || (rect.min_y..=rect.max_y).any(|y| {
                    (rect.min_x..=rect.max_x).any(|x| {
                        world.is_blocking(x, y) && world.material(x, y) != Material::Leaves
                    })
                })
        }
    }
}

pub(super) fn afloat(world: &World, row: IRect) -> bool {
    half_filled(world, row, |material| material == Material::Water)
}

pub(crate) fn supported(world: &World, rect: IRect, kind: VehicleKind) -> bool {
    let row = rect.max_y + 1;
    let beneath = hull_row(rect, row);
    row >= world.height()
        || obstructed(world, beneath, kind)
        || kind
            .draught()
            .is_some_and(|draught| afloat(world, hull_row(rect, row - draught)))
}

pub(super) fn hull_row(rect: IRect, row: i32) -> IRect {
    IRect::new(rect.min_x, row, rect.max_x, row)
}

pub(super) fn bobs_up(world: &World, rect: IRect, kind: VehicleKind) -> bool {
    let ceiling = hull_row(rect, rect.min_y - 1);
    let capped = kind == VehicleKind::Submarine && obstructed(world, ceiling, kind);
    rect.min_y > 0
        && !capped
        && kind
            .draught()
            .is_some_and(|draught| afloat(world, hull_row(rect, rect.max_y - draught)))
}

fn crush_leaves(world: &mut World, rect: IRect) {
    let mut crushed = false;
    for y in rect.min_y..=rect.max_y {
        for x in rect.min_x..=rect.max_x {
            if world.material(x, y) == Material::Leaves {
                world.place(x, y, Material::Empty);
                crushed = true;
            }
        }
    }
    if crushed {
        world.loosen_specks(rect.expand(SPECK_SIZE as i32 + 1));
    }
}

fn half_filled(world: &World, rect: IRect, matter: fn(Material) -> bool) -> bool {
    world.count_in_rect(rect, matter) * 2 >= (rect.width() * rect.height()) as u32
}

pub(super) fn scalding(world: &World, room: IRect) -> bool {
    world.count_in_rect(room, |material| {
        matches!(material, Material::Lava | Material::Fire | Material::Acid)
    }) > 0
}

pub(super) fn fall_from(world: &World, room: IRect) -> IRect {
    let landing = (room.max_y + 1..world.height())
        .find(|&y| world.rect_blocked(IRect::new(room.min_x, y, room.max_x, y)))
        .unwrap_or(world.height());
    IRect::new(room.min_x, room.min_y, room.max_x, landing - 1)
}

fn in_liquid_cells(world: &World, rect: IRect) -> u32 {
    world.count_in_rect(rect, |material| material.kind() == MaterialKind::Liquid)
}

fn in_liquid(world: &World, rect: IRect) -> bool {
    in_liquid_cells(world, rect) * 2 >= (rect.width() * rect.height()) as u32
}

impl Vehicle {
    fn new(id: u8, kind: VehicleKind, top_left: IVec2) -> Vehicle {
        Vehicle {
            id,
            kind,
            pos: FxVec2::from_ints(top_left.x, top_left.y),
            vel: FxVec2::ZERO,
            facing: Facing::Right,
            motion: VehicleMotion::Parachute,
            hp: kind.max_hp(),
            driver: None,
            aim_tenths: 0,
            aim_held: 0,
            clock: 0,
            rounds: if kind == VehicleKind::Submarine {
                SUBMARINE_MISSILES
            } else {
                0
            },
            under: Vec::new(),
            leaving: false,
        }
    }

    fn fall(&mut self, world: &World) {
        let buried = obstructed(world, self.rect(), self.kind) && self.rect().min_y > 0;
        if buried
            || (self.motion == VehicleMotion::Grounded && bobs_up(world, self.rect(), self.kind))
        {
            self.pos.y -= Fx::from_int(1);
            self.vel = FxVec2::ZERO;
            return;
        }
        match self.motion {
            VehicleMotion::Grounded => {
                if supported(world, self.rect(), self.kind) {
                    return;
                }
                self.motion = VehicleMotion::Falling;
                self.vel = FxVec2::ZERO;
                self.accelerate_fall(world);
            }
            VehicleMotion::Parachute => {
                if in_liquid(world, self.rect()) {
                    self.motion = VehicleMotion::Falling;
                }
                self.vel = FxVec2::new(Fx::ZERO, PARACHUTE_FALL_SPEED);
            }
            VehicleMotion::Falling => self.accelerate_fall(world),
            VehicleMotion::Flying | VehicleMotion::Landing => return,
        }
        self.descend(world);
    }

    fn accelerate_fall(&mut self, world: &World) {
        let cap = if in_liquid(world, self.rect()) {
            LIQUID_FALL_SPEED
        } else {
            MAX_FALL_SPEED
        };
        self.vel = FxVec2::new(Fx::ZERO, (self.vel.y + GRAVITY).min(cap));
    }

    fn descend(&mut self, world: &World) {
        let start = self.pos.y;
        let goal = FxVec2::new(self.pos.x, start + self.vel.y).floor().y;
        while self.pos.floor().y < goal && !supported(world, self.rect(), self.kind) {
            self.pos.y += Fx::from_int(1);
        }
        if supported(world, self.rect(), self.kind) {
            self.pos = FxVec2::from_ints(self.rect().min_x, self.rect().min_y);
            self.vel = FxVec2::ZERO;
            self.motion = VehicleMotion::Grounded;
        } else {
            self.pos.y = start + self.vel.y;
        }
    }
}

impl Game {
    pub fn vehicles(&self) -> &[Vehicle] {
        &self.vehicles
    }

    pub fn vehicle_of(&self, unit: u8) -> Option<&Vehicle> {
        self.vehicles
            .iter()
            .find(|vehicle| vehicle.driver == Some(unit))
    }

    pub fn vehicle_in_reach(&self, unit: u8) -> Option<&Vehicle> {
        let unit = self.units.get(usize::from(unit))?;
        if !unit.alive || !matches!(unit.motion, Motion::Grounded | Motion::Airborne) {
            return None;
        }
        self.vehicle_reached_by(unit.rect())
    }

    pub(crate) fn vehicle_reached_by(&self, rect: IRect) -> Option<&Vehicle> {
        self.vehicles
            .iter()
            .filter(|vehicle| vehicle.motion == VehicleMotion::Grounded && vehicle.hp > 0)
            .map(|vehicle| (gap(rect, vehicle.rect()), vehicle))
            .filter(|&(gap, _)| gap <= VEHICLE_REACH)
            .min_by_key(|&(gap, vehicle)| (gap, vehicle.id))
            .map(|(_, vehicle)| vehicle)
    }

    pub(crate) fn use_hatch(&mut self, buttons: Buttons) -> bool {
        if !self.pressed(buttons, Buttons::BACKFLIP) {
            return false;
        }
        let Some(unit) = self.active_unit.map(usize::from) else {
            return false;
        };
        let riding = self
            .vehicles
            .iter()
            .position(|vehicle| vehicle.driver == self.active_unit);
        match riding {
            Some(vehicle) => self.ask_to_leave(vehicle),
            None => self.board_vehicle(unit),
        }
    }

    pub fn can_board(&self) -> bool {
        self.phase == Phase::Action && !self.shot_fired && !self.boarded
    }

    fn board_vehicle(&mut self, unit: usize) -> bool {
        if !self.can_board() {
            return false;
        }
        let id = self.units[unit].id;
        let Some(target) = self.vehicle_in_reach(id).map(|vehicle| vehicle.id) else {
            return false;
        };
        let Some(vehicle) = self.vehicles.iter().position(|other| other.id == target) else {
            return false;
        };
        let side = if self.units[unit].center().x <= self.vehicles[vehicle].center().x {
            1
        } else {
            -1
        };
        self.eject_driver(vehicle, side);
        let rider = &mut self.units[unit];
        rider.motion = Motion::Driving;
        rider.vel = FxVec2::ZERO;
        rider.buried_ticks = 0;
        rider.burning_ticks = 0;
        rider.sink_ticks = 0;
        rider.escape_clock = 0;
        rider.at_surface = false;
        self.vehicles[vehicle].driver = Some(id);
        self.vehicles[vehicle].aim_held = 0;
        self.vehicles[vehicle].leaving = false;
        self.seat_drivers();
        self.boarded = true;
        self.charging = false;
        self.power = 0;
        self.events.push(GameEvent::VehicleEntered {
            vehicle: target,
            unit: id,
        });
        if self.vehicles[vehicle].kind == VehicleKind::Submarine {
            self.target = None;
        }
        if matches!(
            self.vehicles[vehicle].kind,
            VehicleKind::Helicopter | VehicleKind::Submarine
        ) {
            self.take_off(vehicle);
        }
        true
    }

    fn ask_to_leave(&mut self, vehicle: usize) -> bool {
        if !matches!(self.phase, Phase::Action | Phase::Retreat) {
            return false;
        }
        self.vehicles[vehicle].leaving = true;
        self.try_leaving(vehicle)
    }

    fn try_leaving(&mut self, vehicle: usize) -> bool {
        let parked = &self.vehicles[vehicle];
        if !parked.leaving || parked.motion != VehicleMotion::Grounded {
            return false;
        }
        let Some(unit) = parked.driver.map(usize::from) else {
            return false;
        };
        let id = parked.id;
        let spot = self.exit_spot(parked, -1);
        self.vehicles[vehicle].leaving = false;
        let Some(spot) = spot else {
            self.events.push(GameEvent::HatchBlocked {
                vehicle: id,
                unit: self.units[unit].id,
            });
            return false;
        };
        self.vehicles[vehicle].driver = None;
        let working =
            self.vehicles[vehicle].kind == VehicleKind::Borer && self.phase == Phase::Action;
        self.step_out(unit, spot, FxVec2::ZERO);
        self.events.push(GameEvent::VehicleLeft {
            vehicle: id,
            unit: self.units[unit].id,
        });
        if working && self.shot_fired {
            self.halt_borer(vehicle);
            self.enter_resolve();
        }
        true
    }

    fn halt_borer(&mut self, vehicle: usize) {
        let borer = &mut self.vehicles[vehicle];
        borer.aim_held = 0;
        borer.vel = FxVec2::ZERO;
    }

    pub(crate) fn hatch_exit(&self, unit: u8) -> Option<IVec2> {
        let parked = self.vehicle_of(unit)?;
        let open = matches!(self.phase, Phase::Action | Phase::Retreat)
            && parked.motion == VehicleMotion::Grounded;
        open.then(|| self.exit_spot(parked, -1)).flatten()
    }

    pub fn hatch_stuck(&self, unit: u8) -> bool {
        self.vehicle_of(unit).is_some_and(|parked| {
            parked.motion == VehicleMotion::Grounded
                && !parked.leaving
                && !self.boring_under_way()
                && self.exit_spot(parked, -1).is_none()
        })
    }

    fn eject_driver(&mut self, vehicle: usize, side: i32) {
        let parked = &self.vehicles[vehicle];
        let Some(unit) = parked.driver.map(usize::from) else {
            return;
        };
        let spot = self.exit_spot(parked, side).unwrap_or_else(|| seat(parked));
        let id = parked.id;
        self.vehicles[vehicle].driver = None;
        self.vehicles[vehicle].leaving = false;
        let throw = FxVec2::new(EJECT_VELOCITY.x * side, EJECT_VELOCITY.y);
        self.step_out(unit, spot, throw);
        self.events.push(GameEvent::UnitEjected {
            vehicle: id,
            unit: self.units[unit].id,
        });
    }

    fn step_out(&mut self, unit: usize, spot: IVec2, vel: FxVec2) {
        let rider = &mut self.units[unit];
        rider.pos = FxVec2::from_ints(spot.x, spot.y);
        rider.vel = vel;
        rider.motion = Motion::Airborne;
        rider.watched_hp = rider.hp;
    }

    fn exit_spot(&self, vehicle: &Vehicle, side: i32) -> Option<IVec2> {
        let rect = vehicle.rect();
        let above = IVec2 {
            x: seat(vehicle).x,
            y: rect.min_y - UNIT_HEIGHT,
        };
        let above = |dry: bool| {
            Some(above).filter(|&spot| (!dry || self.dry(spot)) && self.climbs_to(vehicle, spot))
        };
        let beside = |dry: bool| {
            [side, -side]
                .into_iter()
                .find_map(|side| self.spot_beside(vehicle, side, dry))
        };
        if vehicle.kind == VehicleKind::Submarine {
            return submarine::shore_spot(&self.world, rect)
                .or_else(|| above(true))
                .or_else(|| beside(true))
                .or_else(|| above(false))
                .or_else(|| beside(false));
        }
        beside(true)
            .or_else(|| above(true))
            .or_else(|| beside(false))
            .or_else(|| above(false))
    }

    fn dry(&self, spot: IVec2) -> bool {
        in_liquid_cells(
            &self.world,
            IRect::from_pos_size(spot.x, spot.y, UNIT_WIDTH, UNIT_HEIGHT),
        ) == 0
    }

    fn spot_beside(&self, vehicle: &Vehicle, side: i32, dry: bool) -> Option<IVec2> {
        let rect = vehicle.rect();
        let near = if side < 0 {
            rect.min_x - UNIT_WIDTH - 1
        } else {
            rect.max_x + 2
        };
        let floor = rect.max_y - UNIT_HEIGHT + 1;
        (0..=EXIT_SHIFT + EXIT_RISE)
            .flat_map(|reach| {
                (0..=EXIT_RISE.min(reach))
                    .filter(move |rise| reach - rise <= EXIT_SHIFT)
                    .map(move |rise| IVec2 {
                        x: near + side * (reach - rise),
                        y: floor - rise,
                    })
            })
            .find(|&spot| (!dry || self.dry(spot)) && self.climbs_to(vehicle, spot))
    }

    fn climbs_to(&self, vehicle: &Vehicle, spot: IVec2) -> bool {
        let room = |x: i32, y: i32| IRect::from_pos_size(x, y, UNIT_WIDTH, UNIT_HEIGHT);
        let hull = vehicle.rect();
        let from = seat(vehicle);
        let clear = |room: IRect| {
            (room.min_y..=room.max_y).all(|y| {
                (room.min_x..=room.max_x)
                    .all(|x| hull.contains(x, y) || !self.world.is_blocking(x, y))
            })
        };
        !self.world.rect_blocked(room(spot.x, spot.y))
            && !scalding(&self.world, fall_from(&self.world, room(spot.x, spot.y)))
            && (from.y.min(spot.y)..=from.y.max(spot.y)).all(|y| clear(room(from.x, y)))
            && (from.x.min(spot.x)..=from.x.max(spot.x)).all(|x| clear(room(x, spot.y)))
    }

    pub(crate) fn float_vehicles(&mut self) {
        for vehicle in &mut self.vehicles {
            while vehicle.pos.y > Fx::ZERO && bobs_up(&self.world, vehicle.rect(), vehicle.kind) {
                vehicle.pos.y -= Fx::from_int(1);
            }
        }
    }

    pub(crate) fn release_controls(&mut self) {
        for vehicle in &mut self.vehicles {
            vehicle.aim_held = 0;
            vehicle.leaving &= vehicle.motion == VehicleMotion::Landing;
        }
    }

    fn seat_drivers(&mut self) {
        for vehicle in &self.vehicles {
            if let Some(unit) = vehicle
                .driver
                .and_then(|id| self.units.get_mut(usize::from(id)))
            {
                let spot = seat(vehicle);
                unit.pos = FxVec2::from_ints(spot.x, spot.y);
                unit.vel = FxVec2::ZERO;
            }
        }
    }

    pub(crate) fn release_dead_drivers(&mut self) {
        for index in 0..self.vehicles.len() {
            let Some(unit) = self.vehicles[index]
                .driver
                .and_then(|id| self.units.get_mut(usize::from(id)))
            else {
                continue;
            };
            if !unit.alive {
                unit.motion = Motion::Airborne;
                self.vehicles[index].driver = None;
                self.vehicles[index].leaving = false;
                self.end_flight(index);
            }
        }
    }

    pub fn spawn_vehicle(&mut self, kind: VehicleKind, top_left: IVec2) -> Option<u8> {
        let (width, height) = kind.size();
        let inside = (0..=self.world.width() - width).contains(&top_left.x)
            && (0..=self.world.height() - height).contains(&top_left.y);
        if inside {
            self.add_vehicle(kind, top_left)
        } else {
            None
        }
    }

    pub(crate) fn add_vehicle(&mut self, kind: VehicleKind, top_left: IVec2) -> Option<u8> {
        if self.vehicles.len() >= MAX_VEHICLES {
            return None;
        }
        let id = (0..=u8::MAX).find(|&id| self.vehicles.iter().all(|other| other.id != id))?;
        self.vehicles.push(Vehicle::new(id, kind, top_left));
        Some(id)
    }

    fn pending_vehicles(&self) -> usize {
        self.flyovers
            .iter()
            .flat_map(|flyover| &flyover.cargo)
            .filter(|item| matches!(item, Cargo::Vehicle { .. }))
            .count()
    }

    pub(crate) fn drop_vehicle(&mut self) -> Option<u64> {
        if !self.settings.vehicles
            || self.settings.is_underground()
            || self.vehicles.len() + self.pending_vehicles() >= MAX_VEHICLES
            || self.rng.range_i32(0, VEHICLE_DROP_ODDS - 1) != 0
        {
            return None;
        }
        let berths = submarine::berths(&self.world);
        let choices = DROPPED_KINDS.len() + usize::from(!berths.is_empty());
        let pick = self.rng.range_i32(0, choices as i32 - 1) as usize;
        let kind = DROPPED_KINDS
            .get(pick)
            .copied()
            .unwrap_or(VehicleKind::Submarine);
        let (width, _) = kind.size();
        let x = if kind == VehicleKind::Submarine {
            berths[self.rng.range_i32(0, berths.len() as i32 - 1) as usize]
        } else {
            self.supply_column(width, width)
        };
        self.launch_from_nearest_edge(FlyoverKind::Hauler, vec![Cargo::Vehicle { kind, x }]);
        let columns = self.world.width();
        self.flyovers
            .last()
            .map(|plane| plane.release_tick(columns, x + width / 2) - plane.started)
    }

    pub(crate) fn step_vehicles(&mut self, buttons: Buttons) {
        self.release_dead_drivers();
        for index in 0..self.vehicles.len() {
            let from = self.vehicles[index].pos.floor();
            let diver = self.vehicles[index].kind == VehicleKind::Submarine;
            let boring = self.boring_held(index, buttons);
            match self.vehicles[index].motion {
                _ if boring => self.bore(index, buttons),
                VehicleMotion::Landing if diver => self.surface_submarine(index),
                VehicleMotion::Landing => self.land(index),
                VehicleMotion::Flying if diver => self.steer_submarine(index, buttons),
                VehicleMotion::Flying => {
                    self.vehicles[index].fall(&self.world);
                    self.fly(index, buttons);
                }
                _ => self.vehicles[index].fall(&self.world),
            }
            if !boring && self.vehicles[index].boring() {
                self.halt_borer(index);
            }
            let steered = !boring && self.steered(&self.vehicles[index]);
            let wheeled = matches!(
                self.vehicles[index].kind,
                VehicleKind::Tank | VehicleKind::Borer
            );
            if wheeled && !boring {
                let throttle = if steered { buttons } else { Buttons::empty() };
                self.drive_tank(index, throttle);
            }
            let moved = self.vehicles[index].pos.floor() != from;
            if moved
                && matches!(
                    self.vehicles[index].kind,
                    VehicleKind::Tank | VehicleKind::Borer
                )
            {
                crush_leaves(&mut self.world, self.vehicles[index].rect());
            }
            if self.vehicles[index].kind == VehicleKind::Tank {
                self.run_over(index, steered && moved);
            }
            self.try_leaving(index);
            self.corrode(index);
        }
        self.seat_drivers();
        self.collect_crates_aboard();
    }

    pub(crate) fn vehicle_near(&self, at: IVec2, radius: i32) -> bool {
        self.vehicles.iter().any(|vehicle| {
            vehicle.driver.is_some() && hull_distance(vehicle.rect(), at) <= Fx::from_int(radius)
        })
    }

    pub(crate) fn hurt_vehicles(&mut self, at: IVec2, radius: i32, damage: i32) {
        for index in 0..self.vehicles.len() {
            let distance = hull_distance(self.vehicles[index].rect(), at);
            if let Some((_, dealt)) = falloff(distance, radius, damage) {
                self.damage_vehicle(index, dealt);
            }
        }
    }

    pub(crate) fn strike_vehicles(&mut self, amount: i32, hit: impl Fn(IRect) -> bool) {
        for index in 0..self.vehicles.len() {
            if hit(self.vehicles[index].rect()) {
                self.damage_vehicle(index, amount);
            }
        }
    }

    pub(crate) fn strike_vehicles_but(
        &mut self,
        gunner: u8,
        amount: i32,
        hit: impl Fn(IRect) -> bool,
    ) {
        for index in 0..self.vehicles.len() {
            let vehicle = &self.vehicles[index];
            if vehicle.driver != Some(gunner) && hit(vehicle.rect()) {
                self.damage_vehicle(index, amount);
            }
        }
    }

    pub(crate) fn squash(&mut self, vehicle: u8, by: Option<u8>, unit: u8, amount: i32) {
        let victim = &mut self.units[usize::from(unit)];
        if victim.shielded {
            self.events.push(GameEvent::ShieldHit { unit });
            return;
        }
        victim.last_attacker = by;
        let died = victim.apply_damage(amount);
        self.events
            .push(GameEvent::UnitDamaged { unit, amount, by });
        self.events.push(GameEvent::UnitCrushed { vehicle, unit });
        if died {
            self.events.push(GameEvent::UnitDied { unit, by });
        }
    }

    pub(crate) fn damage_vehicle(&mut self, index: usize, amount: i32) {
        let vehicle = &mut self.vehicles[index];
        if amount <= 0 || vehicle.hp <= 0 {
            return;
        }
        vehicle.hp = vehicle.hp.saturating_sub(amount).max(0);
        self.events.push(GameEvent::VehicleDamaged {
            vehicle: vehicle.id,
            amount,
        });
    }

    fn corrode(&mut self, index: usize) {
        if !self.tick.is_multiple_of(u64::from(HAZARD_INTERVAL_TICKS)) {
            return;
        }
        let rect = self.vehicles[index].rect();
        let amphibious = self.vehicles[index].kind == VehicleKind::Submarine;
        if !amphibious && flooded(&self.world, rect) {
            self.damage_vehicle(index, VEHICLE_DROWN_DAMAGE);
        }
        let caustic = self.world.count_in_rect(rect.expand(1), |material| {
            matches!(material, Material::Lava | Material::Acid)
        });
        if caustic > 0 {
            self.damage_vehicle(index, VEHICLE_CORROSION_DAMAGE);
        }
    }

    fn aloft(&self, vehicle: &Vehicle) -> bool {
        vehicle.kind == VehicleKind::Helicopter
            && !supported(&self.world, vehicle.rect(), vehicle.kind)
    }

    fn eject_pilot_of(&mut self, index: usize) {
        let spot = seat(&self.vehicles[index]);
        let vehicle = &mut self.vehicles[index];
        let id = vehicle.id;
        vehicle.leaving = false;
        if let Some(unit) = vehicle.driver.take().map(usize::from) {
            self.step_out(unit, spot, FxVec2::ZERO);
            self.events.push(GameEvent::UnitEjected {
                vehicle: id,
                unit: self.units[unit].id,
            });
        }
    }

    fn abort_flight(&mut self, index: usize) {
        let vehicle = &mut self.vehicles[index];
        if vehicle.motion != VehicleMotion::Flying {
            return;
        }
        vehicle.motion = VehicleMotion::Falling;
        vehicle.vel = FxVec2::ZERO;
        self.events.push(GameEvent::FlightEnded {
            vehicle: vehicle.id,
        });
        if self.phase == Phase::Action {
            self.enter_resolve();
        }
    }

    fn drop_doomed(&mut self) {
        for index in 0..self.vehicles.len() {
            let vehicle = &self.vehicles[index];
            if vehicle.hp > 0 || !self.aloft(vehicle) {
                continue;
            }
            self.eject_pilot_of(index);
            self.abort_flight(index);
            let vehicle = &mut self.vehicles[index];
            if vehicle.motion != VehicleMotion::Falling {
                vehicle.motion = VehicleMotion::Falling;
                vehicle.vel = FxVec2::ZERO;
            }
        }
    }

    pub(crate) fn wreck_vehicles(&mut self) {
        self.drop_doomed();
        while let Some(index) = self
            .vehicles
            .iter()
            .position(|vehicle| vehicle.hp <= 0 && !self.aloft(vehicle))
        {
            self.eject_pilot_of(index);
            self.abort_flight(index);
            let vehicle = self.vehicles.remove(index);
            let center = vehicle.center();
            let (radius, damage) = if self.scuttled(&vehicle) {
                (SUBMARINE_BLAST_RADIUS, SUBMARINE_BLAST_DAMAGE)
            } else {
                (WRECK_RADIUS, WRECK_DAMAGE)
            };
            self.events.push(GameEvent::VehicleDestroyed {
                vehicle: vehicle.id,
                x: center.x,
                y: center.y,
            });
            self.explode_at(center, radius, damage, WRECK_KNOCKBACK, self.active_unit);
            self.drop_doomed();
        }
    }

    fn steered(&self, vehicle: &Vehicle) -> bool {
        matches!(vehicle.kind, VehicleKind::Tank | VehicleKind::Borer)
            && matches!(self.phase, Phase::Action | Phase::Retreat)
            && vehicle.driver.is_some()
            && vehicle.driver == self.active_unit
    }

    pub(crate) fn vehicles_at_rest(&self) -> bool {
        self.vehicles
            .iter()
            .all(|vehicle| vehicle.motion == VehicleMotion::Grounded && vehicle.vel.x == Fx::ZERO)
    }

    pub(crate) fn vehicles_consistent(&self) -> bool {
        let seated = self.units.iter().all(|unit| {
            let seats = self
                .vehicles
                .iter()
                .filter(|vehicle| vehicle.driver == Some(unit.id))
                .count();
            seats == usize::from(unit.motion == Motion::Driving)
        });
        let manned = self.vehicles.iter().all(|vehicle| {
            vehicle.driver.is_none_or(|id| {
                self.units
                    .get(usize::from(id))
                    .is_some_and(|unit| unit.alive)
            })
        });
        seated
            && manned
            && self.vehicles.len() <= MAX_VEHICLES
            && self.vehicles.iter().enumerate().all(|(index, vehicle)| {
                self.vehicles[..index]
                    .iter()
                    .all(|other| other.id != vehicle.id)
                    && self.vehicle_consistent(vehicle)
            })
    }

    fn vehicle_consistent(&self, vehicle: &Vehicle) -> bool {
        let (width, height) = vehicle.kind.size();
        let cell = vehicle.pos.floor();
        let aim = match vehicle.kind {
            VehicleKind::Tank => TANK_AIM_MIN * 10..=TANK_AIM_MAX * 10,
            VehicleKind::Helicopter | VehicleKind::Borer => {
                -VERTICAL_DEGREES * 10..=VERTICAL_DEGREES * 10
            }
            VehicleKind::Submarine => 0..=0,
        };
        let speed = -VEHICLE_MAX_SPEED..=VEHICLE_MAX_SPEED;
        let works = match vehicle.kind {
            VehicleKind::Tank => {
                !matches!(
                    vehicle.motion,
                    VehicleMotion::Flying | VehicleMotion::Landing
                ) && vehicle.clock == 0
                    && vehicle.rounds == 0
                    && vehicle.aim_held <= TANK_FINE_TICKS + TANK_SWING_TICKS
            }
            VehicleKind::Borer => {
                !matches!(
                    vehicle.motion,
                    VehicleMotion::Flying | VehicleMotion::Landing
                ) && vehicle.clock < BORE_CLOCK
                    && vehicle.rounds <= BORE_BITES
                    && vehicle.aim_held <= 1
                    && vehicle.aim_tenths % borer::BORE_PITCH == 0
            }
            VehicleKind::Helicopter => {
                (vehicle.motion != VehicleMotion::Flying || vehicle.driver.is_some())
                    && vehicle.clock <= BULLET_TICKS
                    && vehicle.rounds <= HELICOPTER_ROUNDS
                    && vehicle.aim_held == 0
            }
            VehicleKind::Submarine => {
                (vehicle.motion != VehicleMotion::Flying || vehicle.driver.is_some())
                    && vehicle.clock <= SUBMARINE_FUSE_TICKS
                    && (vehicle.clock == 0 || vehicle.rounds == 0)
                    && vehicle.rounds <= SUBMARINE_MISSILES
                    && vehicle.aim_held == 0
            }
        };
        works
            && (!vehicle.leaving || vehicle.driver.is_some())
            && (0..=self.world.width() - width).contains(&cell.x)
            && (0..=self.world.height() - height).contains(&cell.y)
            && speed.contains(&vehicle.vel.x)
            && speed.contains(&vehicle.vel.y)
            && (0..=vehicle.kind.max_hp()).contains(&vehicle.hp)
            && aim.contains(&vehicle.aim_tenths)
            && vehicle.under.len() <= self.units.len()
            && vehicle.under.iter().enumerate().all(|(index, &unit)| {
                usize::from(unit) < self.units.len() && !vehicle.under[..index].contains(&unit)
            })
    }
}
