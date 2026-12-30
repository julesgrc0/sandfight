use super::{Building, BuildingKind};
use crate::event::GameEvent;
use crate::game::{Game, Phase};
use crate::path::line_walk;
use crate::tuning::{TURRET_ALERT_TICKS, TURRET_DAMAGE, TURRET_INTERVAL_TICKS};
use crate::unit::Facing;
use crate::vehicle::Vehicle;
use crate::weapon::WeaponKind;
use sf_core::{IRect, IVec2};

pub(crate) struct Sightings {
    units: Vec<IVec2>,
    vehicles: Vec<(u8, IVec2)>,
}

#[derive(Copy, Clone)]
enum Mark {
    Unit(usize),
    Vehicle(usize),
}

impl Game {
    pub(crate) fn sightings(&self) -> Option<Sightings> {
        (!self.buildings.is_empty()).then(|| Sightings {
            units: self.units.iter().map(|unit| unit.pos.floor()).collect(),
            vehicles: self
                .vehicles
                .iter()
                .map(|vehicle| (vehicle.id, vehicle.pos.floor()))
                .collect(),
        })
    }

    pub(super) fn step_turrets(&mut self, before: &Sightings) {
        let fighting = matches!(self.phase, Phase::Action | Phase::Retreat);
        for index in 0..self.buildings.len() {
            let building = &self.buildings[index];
            if building.kind != BuildingKind::Turret {
                continue;
            }
            let stirred = fighting && self.stirred(building, before);
            let building = &mut self.buildings[index];
            building.clock = building.clock.saturating_sub(1);
            building.alert = if stirred {
                TURRET_ALERT_TICKS
            } else {
                building.alert.saturating_sub(1)
            };
            if fighting && building.alert > 0 && building.clock == 0 && building.charges > 0 {
                self.fire_turret(index);
            }
        }
        self.expire_turrets();
    }

    fn foes<'a>(&'a self, building: &'a Building) -> impl Iterator<Item = (Mark, IRect)> + 'a {
        let camp = self.camp_of(building.owner);
        let units = self
            .units
            .iter()
            .enumerate()
            .filter(move |(_, unit)| unit.alive && unit.exposed() && unit.player != camp)
            .map(|(index, unit)| (Mark::Unit(index), unit.rect()));
        let vehicles = self
            .vehicles
            .iter()
            .enumerate()
            .filter(move |(_, vehicle)| {
                vehicle
                    .driver
                    .is_some_and(|driver| self.camp_of(driver) != camp)
            })
            .map(|(index, vehicle)| (Mark::Vehicle(index), vehicle.rect()));
        units.chain(vehicles)
    }

    fn visible<'a>(
        &'a self,
        building: &'a Building,
    ) -> impl Iterator<Item = (Mark, IVec2, i64)> + 'a {
        let reach = i64::from(building.radius()).pow(2);
        self.foes(building).filter_map(move |(mark, rect)| {
            let at = middle(rect);
            let from = building.center();
            let distance = i64::from(at.x - from.x).pow(2) + i64::from(at.y - from.y).pow(2);
            (distance <= reach && self.clear_line(building, rect)).then_some((mark, at, distance))
        })
    }

    fn clear_line(&self, building: &Building, target: IRect) -> bool {
        let own = building.rect();
        let others = |cell: IVec2| {
            self.buildings
                .iter()
                .map(Building::rect)
                .any(|rect| rect != own && rect.contains(cell.x, cell.y))
                || self
                    .vehicles
                    .iter()
                    .map(Vehicle::rect)
                    .any(|rect| rect != target && rect.contains(cell.x, cell.y))
        };
        line_walk(building.muzzle(), middle(target))
            .take_while(|cell| !target.contains(cell.x, cell.y))
            .filter(|cell| !own.contains(cell.x, cell.y))
            .all(|cell| {
                !(self.world.in_bounds(cell.x, cell.y) && self.world.is_blocking(cell.x, cell.y))
                    && !others(cell)
            })
    }

    fn stirred(&self, building: &Building, before: &Sightings) -> bool {
        self.visible(building).any(|(mark, _, _)| match mark {
            Mark::Unit(index) => before
                .units
                .get(index)
                .is_some_and(|&was| was != self.units[index].pos.floor()),
            Mark::Vehicle(index) => {
                let vehicle = &self.vehicles[index];
                before
                    .vehicles
                    .iter()
                    .any(|&(id, was)| id == vehicle.id && was != vehicle.pos.floor())
            }
        })
    }

    fn fire_turret(&mut self, index: usize) {
        let building = &self.buildings[index];
        let target = self
            .visible(building)
            .min_by_key(|&(_, _, distance)| distance)
            .map(|(mark, at, _)| (mark, at));
        let Some((mark, to)) = target else {
            return;
        };
        let (id, owner) = (building.id, building.owner);
        let building = &mut self.buildings[index];
        building.facing = if to.x < building.center().x {
            Facing::Left
        } else {
            Facing::Right
        };
        building.charges -= 1;
        building.clock = TURRET_INTERVAL_TICKS;
        let from = building.muzzle();
        self.events.push(GameEvent::BuildingFired { id, from, to });
        self.events.push(GameEvent::ShotTraced {
            from,
            to,
            weapon: WeaponKind::Turret,
        });
        match mark {
            Mark::Unit(target) => {
                self.strike(target, TURRET_DAMAGE, Some(owner));
            }
            Mark::Vehicle(target) => self.damage_vehicle(target, TURRET_DAMAGE),
        }
    }

    fn expire_turrets(&mut self) {
        let events = &mut self.events;
        self.buildings.retain(|building| {
            let spent =
                building.kind == BuildingKind::Turret && building.charges == 0 && building.hp > 0;
            if spent {
                let at = building.center();
                events.push(GameEvent::BuildingExpired {
                    x: at.x,
                    y: at.y,
                    kind: building.kind,
                });
            }
            !spent
        });
    }
}

fn middle(rect: IRect) -> IVec2 {
    IVec2 {
        x: (rect.min_x + rect.max_x + 1) / 2,
        y: (rect.min_y + rect.max_y + 1) / 2,
    }
}
