mod fan;
mod interceptor;
mod kit;
mod structure;
mod tesla;
mod turret;

pub(crate) use fan::gust_at;
pub use interceptor::Hunt;
pub use kit::Kit;
pub(crate) use turret::Sightings;
pub use turret::{Prey, Shot};

use crate::event::GameEvent;
use crate::explosion::falloff;
use crate::game::Game;
use crate::tuning::{
    BUILDING_CORROSION_DAMAGE, BUILDING_FALL_TICKS, HAZARD_INTERVAL_TICKS, INTERCEPTOR_HP,
    INTERCEPTOR_MISSILES, INTERCEPTOR_RADIUS, INTERCEPTOR_SIZE, MAX_BUILDINGS, TESLA_CHARGE_TICKS,
    TESLA_HP, TESLA_RADIUS, TESLA_REST_TICKS, TESLA_SIZE, TESLA_TURNS, TURRET_AIM_TICKS,
    TURRET_ALERT_TICKS, TURRET_HP, TURRET_INTERVAL_TICKS, TURRET_MUZZLE, TURRET_RANGE,
    TURRET_ROUNDS, TURRET_SIZE, WIND_MACHINE_HP, WIND_MACHINE_REACH, WIND_MACHINE_SIZE,
    WIND_MACHINE_TURNS,
};
use crate::unit::Facing;
use crate::vehicle::{Vehicle, hull_distance};
use serde::{Deserialize, Serialize};
use sf_core::{IRect, IVec2};
use sf_sim::Material;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BuildingKind {
    Turret,
    Interceptor,
    Tesla,
    Fan,
}

impl BuildingKind {
    pub fn size(self) -> (i32, i32) {
        match self {
            BuildingKind::Turret => TURRET_SIZE,
            BuildingKind::Interceptor => INTERCEPTOR_SIZE,
            BuildingKind::Tesla => TESLA_SIZE,
            BuildingKind::Fan => WIND_MACHINE_SIZE,
        }
    }

    pub fn max_hp(self) -> i32 {
        match self {
            BuildingKind::Turret => TURRET_HP,
            BuildingKind::Interceptor => INTERCEPTOR_HP,
            BuildingKind::Tesla => TESLA_HP,
            BuildingKind::Fan => WIND_MACHINE_HP,
        }
    }

    pub fn max_charges(self) -> u16 {
        match self {
            BuildingKind::Turret => TURRET_ROUNDS,
            BuildingKind::Interceptor => INTERCEPTOR_MISSILES,
            BuildingKind::Tesla | BuildingKind::Fan => 0,
        }
    }

    pub fn lifetime(self) -> u8 {
        match self {
            BuildingKind::Turret | BuildingKind::Interceptor => 0,
            BuildingKind::Tesla => TESLA_TURNS,
            BuildingKind::Fan => WIND_MACHINE_TURNS,
        }
    }

    pub fn cadence(self) -> u32 {
        match self {
            BuildingKind::Turret => TURRET_INTERVAL_TICKS,
            BuildingKind::Tesla => TESLA_REST_TICKS,
            BuildingKind::Interceptor | BuildingKind::Fan => 0,
        }
    }

    pub fn charge_ticks(self) -> u32 {
        match self {
            BuildingKind::Turret => TURRET_AIM_TICKS,
            BuildingKind::Tesla => TESLA_CHARGE_TICKS,
            BuildingKind::Interceptor | BuildingKind::Fan => 0,
        }
    }

    pub fn radius(self) -> i32 {
        match self {
            BuildingKind::Turret => TURRET_RANGE,
            BuildingKind::Interceptor => INTERCEPTOR_RADIUS,
            BuildingKind::Tesla => TESLA_RADIUS,
            BuildingKind::Fan => WIND_MACHINE_REACH,
        }
    }

    pub fn site(self, foot: IVec2) -> IRect {
        let (width, height) = self.size();
        IRect::from_pos_size(foot.x - width / 2, foot.y - height + 1, width, height)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Building {
    pub id: u8,
    pub kind: BuildingKind,
    pub owner: u8,
    pub pos: IVec2,
    pub facing: Facing,
    pub hp: i32,
    pub charges: u16,
    pub turns_left: u8,
    pub clock: u32,
    pub alert: u32,
    pub grounded: bool,
    pub struck: Vec<u8>,
    pub aim: Option<IVec2>,
    pub charge: u32,
    pub shots: Vec<Shot>,
}

impl Building {
    pub(crate) fn new(
        id: u8,
        kind: BuildingKind,
        owner: u8,
        top_left: IVec2,
        facing: Facing,
    ) -> Building {
        Building {
            id,
            kind,
            owner,
            pos: top_left,
            facing,
            hp: kind.max_hp(),
            charges: kind.max_charges(),
            turns_left: kind.lifetime(),
            clock: 0,
            alert: 0,
            grounded: false,
            struck: Vec::new(),
            aim: None,
            charge: 0,
            shots: Vec::new(),
        }
    }

    pub fn rect(&self) -> IRect {
        let (width, height) = self.kind.size();
        IRect::from_pos_size(self.pos.x, self.pos.y, width, height)
    }

    pub fn center(&self) -> IVec2 {
        let (width, height) = self.kind.size();
        IVec2 {
            x: self.pos.x + width / 2,
            y: self.pos.y + height / 2,
        }
    }

    pub fn muzzle(&self) -> IVec2 {
        let (reach, row) = TURRET_MUZZLE;
        IVec2 {
            x: self.center().x + self.facing.sign() * reach,
            y: self.pos.y + row,
        }
    }

    pub fn radius(&self) -> i32 {
        self.kind.radius()
    }
}

impl Game {
    pub fn buildings(&self) -> &[Building] {
        &self.buildings
    }

    pub(crate) fn camp_of(&self, unit: u8) -> u8 {
        self.units
            .get(usize::from(unit))
            .map_or(u8::MAX, |unit| unit.player)
    }

    pub(crate) fn add_building(
        &mut self,
        kind: BuildingKind,
        owner: u8,
        top_left: IVec2,
        facing: Facing,
    ) -> Option<u8> {
        if self.buildings.len() >= MAX_BUILDINGS {
            return None;
        }
        let id = (0..u8::MAX).find(|id| self.buildings.iter().all(|other| other.id != *id))?;
        self.buildings
            .push(Building::new(id, kind, owner, top_left, facing));
        Some(id)
    }

    pub(crate) fn hurt_buildings(&mut self, at: IVec2, radius: i32, damage: i32) {
        for index in 0..self.buildings.len() {
            let distance = hull_distance(self.buildings[index].rect(), at);
            if let Some((_, dealt)) = falloff(distance, radius, damage) {
                self.damage_building(index, dealt);
            }
        }
    }

    pub(crate) fn strike_buildings(&mut self, amount: i32, hit: impl Fn(IRect) -> bool) {
        for index in 0..self.buildings.len() {
            if hit(self.buildings[index].rect()) {
                self.damage_building(index, amount);
            }
        }
    }

    fn damage_building(&mut self, index: usize, amount: i32) {
        let building = &mut self.buildings[index];
        if amount <= 0 || building.hp <= 0 {
            return;
        }
        building.hp = building.hp.saturating_sub(amount).max(0);
        self.events.push(GameEvent::BuildingDamaged {
            id: building.id,
            amount,
        });
    }

    pub(crate) fn step_buildings(&mut self, before: Option<Sightings>) {
        for index in 0..self.buildings.len() {
            self.settle_building(index);
            self.corrode_building(index);
        }
        if let Some(before) = before {
            self.step_turrets(&before);
        }
        self.step_interceptors();
        self.step_teslas();
        self.expire_spent_buildings();
        self.wreck_buildings();
    }

    fn settle_building(&mut self, index: usize) {
        if self.building_supported(index) {
            self.buildings[index].grounded = true;
            return;
        }
        let falls = self.tick.is_multiple_of(BUILDING_FALL_TICKS);
        let building = &mut self.buildings[index];
        building.grounded = false;
        if falls {
            building.pos.y += 1;
        }
    }

    fn building_supported(&self, index: usize) -> bool {
        let rect = self.buildings[index].rect();
        let row = rect.max_y + 1;
        let beneath = IRect::new(rect.min_x, row, rect.max_x, row);
        let ground = row < self.world.height() && self.world.rect_blocked(beneath) && row >= 0;
        let on = |other: IRect| !other.intersect(&beneath).is_empty();
        ground
            || self
                .units
                .iter()
                .filter(|unit| unit.alive && unit.exposed())
                .any(|unit| on(unit.rect()))
            || self.vehicles.iter().map(Vehicle::rect).any(on)
            || self
                .buildings
                .iter()
                .enumerate()
                .any(|(other, building)| other != index && on(building.rect()))
    }

    fn corrode_building(&mut self, index: usize) {
        let rect = self.buildings[index].rect();
        let bounds = rect.intersect(&self.world.bounds());
        let filled = (bounds.min_y..=bounds.max_y)
            .flat_map(|y| (bounds.min_x..=bounds.max_x).map(move |x| (x, y)))
            .filter(|&(x, y)| self.world.is_blocking(x, y))
            .count() as i32;
        if filled * 2 > rect.width() * rect.height() {
            let hp = self.buildings[index].hp;
            self.damage_building(index, hp);
        }
        if !self.tick.is_multiple_of(u64::from(HAZARD_INTERVAL_TICKS)) {
            return;
        }
        let caustic = self.world.count_in_rect(rect.expand(1), |material| {
            matches!(material, Material::Lava | Material::Acid)
        });
        if caustic > 0 {
            self.damage_building(index, BUILDING_CORROSION_DAMAGE);
        }
    }

    pub(crate) fn wreck_buildings(&mut self) {
        let height = self.world.height();
        let events = &mut self.events;
        self.buildings.retain(|building| {
            let lost = building.hp <= 0 || building.pos.y >= height;
            if lost {
                let at = building.center();
                events.push(GameEvent::BuildingDestroyed {
                    x: at.x,
                    y: at.y,
                    kind: building.kind,
                });
            }
            !lost
        });
        self.release_orphan_hunts();
        self.drop_orphan_shots();
    }

    pub(crate) fn expire_spent_buildings(&mut self) {
        let events = &mut self.events;
        let projectiles = &self.projectiles;
        self.buildings.retain(|building| {
            let chasing = projectiles.iter().any(|projectile| {
                projectile
                    .hunted
                    .is_some_and(|hunt| hunt.building == building.id)
            });
            let spent = building.kind.max_charges() > 0
                && building.charges == 0
                && building.hp > 0
                && !chasing
                && building.shots.is_empty();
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

    pub(crate) fn age_buildings(&mut self) {
        let events = &mut self.events;
        self.buildings.retain_mut(|building| {
            building.struck.clear();
            if building.kind.lifetime() == 0 {
                return true;
            }
            building.turns_left = building.turns_left.saturating_sub(1);
            if building.turns_left > 0 {
                return true;
            }
            let at = building.center();
            events.push(GameEvent::BuildingExpired {
                x: at.x,
                y: at.y,
                kind: building.kind,
            });
            false
        });
    }

    pub(crate) fn buildings_at_rest(&self) -> bool {
        self.buildings
            .iter()
            .all(|building| building.grounded && building.shots.is_empty())
    }

    pub(crate) fn buildings_consistent(&self) -> bool {
        let (width, height) = (self.world.width(), self.world.height());
        self.buildings.len() <= MAX_BUILDINGS
            && self.buildings.iter().enumerate().all(|(index, building)| {
                let kind = building.kind;
                self.buildings[..index]
                    .iter()
                    .all(|other| other.id != building.id)
                    && usize::from(building.owner) < self.units.len()
                    && (0..=width - kind.size().0).contains(&building.pos.x)
                    && (-height..height).contains(&building.pos.y)
                    && (0..=kind.max_hp()).contains(&building.hp)
                    && building.charges <= kind.max_charges()
                    && building.turns_left <= kind.lifetime()
                    && building.clock <= kind.cadence()
                    && building.alert <= TURRET_ALERT_TICKS
                    && building.struck.len() <= self.units.len()
                    && building
                        .struck
                        .iter()
                        .all(|&unit| usize::from(unit) < self.units.len())
                    && building.charge <= kind.charge_ticks()
                    && building
                        .aim
                        .is_none_or(|at| self.world.in_bounds(at.x, at.y))
                    && self.shots_consistent(building)
            })
    }
}
