use crate::flyover::{Cargo, FlyoverKind};
use crate::game::Game;
use crate::tuning::{
    GRAVITY, HELICOPTER_HEIGHT, HELICOPTER_WIDTH, LIQUID_FALL_SPEED, MAX_FALL_SPEED, MAX_VEHICLES,
    PARACHUTE_FALL_SPEED, TANK_AIM_MAX, TANK_AIM_MIN, TANK_HEIGHT, TANK_WIDTH, VEHICLE_DROP_ODDS,
    VEHICLE_HP, VEHICLE_MAX_SPEED, VERTICAL_DEGREES,
};
use crate::unit::Facing;
use serde::{Deserialize, Serialize};
use sf_core::{Fx, FxVec2, IRect, IVec2};
use sf_sim::{Material, MaterialKind, World};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VehicleKind {
    Tank,
    Helicopter,
}

impl VehicleKind {
    pub fn size(self) -> (i32, i32) {
        match self {
            VehicleKind::Tank => (TANK_WIDTH, TANK_HEIGHT),
            VehicleKind::Helicopter => (HELICOPTER_WIDTH, HELICOPTER_HEIGHT),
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
    pub aim_degrees: i32,
    pub clock: u32,
    pub rounds: u8,
    pub under: Vec<u8>,
}

impl Vehicle {
    pub fn rect(&self) -> IRect {
        let cell = self.pos.floor();
        let (width, height) = self.kind.size();
        IRect::from_pos_size(cell.x, cell.y, width, height)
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

fn supported(world: &World, rect: IRect) -> bool {
    let row = rect.max_y + 1;
    row >= world.height() || world.rect_blocked(IRect::new(rect.min_x, row, rect.max_x, row))
}

fn half_filled(world: &World, rect: IRect, matter: fn(Material) -> bool) -> bool {
    world.count_in_rect(rect, matter) * 2 >= (rect.width() * rect.height()) as u32
}

fn in_liquid(world: &World, rect: IRect) -> bool {
    half_filled(world, rect, |material| {
        material.kind() == MaterialKind::Liquid
    })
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
            hp: VEHICLE_HP,
            driver: None,
            aim_degrees: 0,
            clock: 0,
            rounds: 0,
            under: Vec::new(),
        }
    }

    fn fall(&mut self, world: &World) {
        if world.rect_blocked(self.rect()) && self.rect().min_y > 0 {
            self.pos.y -= Fx::from_int(1);
            self.vel = FxVec2::ZERO;
            return;
        }
        match self.motion {
            VehicleMotion::Grounded => {
                if supported(world, self.rect()) {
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
        while self.pos.floor().y < goal && !supported(world, self.rect()) {
            self.pos.y += Fx::from_int(1);
        }
        if supported(world, self.rect()) {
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
        let kind = if self.rng.range_i32(0, 1) == 0 {
            VehicleKind::Tank
        } else {
            VehicleKind::Helicopter
        };
        let (width, _) = kind.size();
        let x = self.supply_column(width, width);
        self.launch_from_nearest_edge(FlyoverKind::Hauler, vec![Cargo::Vehicle { kind, x }]);
        let columns = self.world.width();
        self.flyovers
            .last()
            .map(|plane| plane.release_tick(columns, x + width / 2) - plane.started)
    }

    pub(crate) fn step_vehicles(&mut self) {
        for vehicle in &mut self.vehicles {
            vehicle.fall(&self.world);
        }
    }

    pub(crate) fn vehicles_at_rest(&self) -> bool {
        self.vehicles
            .iter()
            .all(|vehicle| vehicle.motion == VehicleMotion::Grounded)
    }

    pub(crate) fn vehicles_consistent(&self) -> bool {
        self.vehicles.len() <= MAX_VEHICLES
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
            VehicleKind::Tank => TANK_AIM_MIN..=TANK_AIM_MAX,
            VehicleKind::Helicopter => -VERTICAL_DEGREES..=VERTICAL_DEGREES,
        };
        let speed = -VEHICLE_MAX_SPEED..=VEHICLE_MAX_SPEED;
        (0..=self.world.width() - width).contains(&cell.x)
            && (0..=self.world.height() - height).contains(&cell.y)
            && speed.contains(&vehicle.vel.x)
            && speed.contains(&vehicle.vel.y)
            && (0..=VEHICLE_HP).contains(&vehicle.hp)
            && aim.contains(&vehicle.aim_degrees)
            && vehicle.under.len() <= self.units.len()
            && vehicle.under.iter().enumerate().all(|(index, &unit)| {
                usize::from(unit) < self.units.len() && !vehicle.under[..index].contains(&unit)
            })
    }
}
