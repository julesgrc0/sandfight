use super::{Building, BuildingKind};
use crate::event::GameEvent;
use crate::game::{Game, Phase};
use crate::path::line_walk;
use crate::tuning::{
    TURRET_AIM_TICKS, TURRET_ALERT_TICKS, TURRET_DAMAGE, TURRET_INTERVAL_TICKS, TURRET_SHOT_SPEED,
    TURRET_SHOT_TICKS,
};
use crate::unit::Facing;
use crate::vehicle::Vehicle;
use serde::{Deserialize, Serialize};
use sf_core::{IRect, IVec2};

const MAX_SHOTS_IN_FLIGHT: usize = 4;
const LOCK_LOSS_PER_TICK: u32 = 2;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Prey {
    Unit(u8),
    Vehicle(u8),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Shot {
    pub prey: Prey,
    pub ticks: u32,
    pub flight: u32,
}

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
            self.land_shots(index);
            let building = &self.buildings[index];
            let stirred = fighting && self.stirred(building, before);
            let paused = self.in_closing_pause();
            let building = &mut self.buildings[index];
            building.clock = building.clock.saturating_sub(1);
            building.alert = if stirred {
                TURRET_ALERT_TICKS
            } else {
                building.alert.saturating_sub(u32::from(!paused))
            };
            if fighting && building.alert > 0 && building.charges > 0 {
                self.track(index);
            } else {
                building.aim = None;
                building.charge = 0;
            }
        }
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

    fn track(&mut self, index: usize) {
        let target = self
            .visible(&self.buildings[index])
            .min_by_key(|&(_, _, distance)| distance)
            .map(|(mark, at, _)| (mark, at));
        let (width, height) = (self.world.width(), self.world.height());
        let building = &mut self.buildings[index];
        let Some((mark, at)) = target else {
            building.charge = building.charge.saturating_sub(LOCK_LOSS_PER_TICK);
            if building.charge == 0 {
                building.aim = None;
            }
            return;
        };
        let aim = IVec2 {
            x: at.x.clamp(0, width - 1),
            y: at.y.clamp(0, height - 1),
        };
        building.aim = Some(aim);
        building.facing = if at.x < building.center().x {
            Facing::Left
        } else {
            Facing::Right
        };
        if building.charge < TURRET_AIM_TICKS {
            building.charge += 1;
            if building.charge == 1 {
                self.events.push(GameEvent::BuildingAimed {
                    id: building.id,
                    at: aim,
                });
            }
        }
        if building.charge == TURRET_AIM_TICKS && building.clock == 0 {
            self.fire_turret(index, mark, at);
        }
    }

    fn fire_turret(&mut self, index: usize, mark: Mark, to: IVec2) {
        let prey = match mark {
            Mark::Unit(target) => Prey::Unit(self.units[target].id),
            Mark::Vehicle(target) => Prey::Vehicle(self.vehicles[target].id),
        };
        let building = &mut self.buildings[index];
        let from = building.muzzle();
        let flight = flight_ticks(from, to);
        building.charges -= 1;
        building.clock = TURRET_INTERVAL_TICKS;
        building.shots.push(Shot {
            prey,
            ticks: flight,
            flight,
        });
        self.events.push(GameEvent::BuildingFired {
            id: building.id,
            from,
            to,
        });
    }

    fn land_shots(&mut self, index: usize) {
        let mut landed = Vec::new();
        self.buildings[index].shots.retain_mut(|shot| {
            shot.ticks = shot.ticks.saturating_sub(1);
            if shot.ticks == 0 {
                landed.push(shot.prey);
            }
            shot.ticks > 0
        });
        for prey in landed {
            self.land_shot(index, prey);
        }
    }

    fn land_shot(&mut self, index: usize, prey: Prey) {
        let (id, owner) = (self.buildings[index].id, self.buildings[index].owner);
        let at = match prey {
            Prey::Unit(wanted) => {
                let Some(target) = self
                    .units
                    .iter()
                    .position(|unit| unit.id == wanted && unit.alive)
                else {
                    return;
                };
                let at = middle(self.units[target].rect());
                self.strike(target, TURRET_DAMAGE, Some(owner));
                at
            }
            Prey::Vehicle(wanted) => {
                let Some(target) = self
                    .vehicles
                    .iter()
                    .position(|vehicle| vehicle.id == wanted && vehicle.hp > 0)
                else {
                    return;
                };
                let at = middle(self.vehicles[target].rect());
                self.damage_vehicle(target, TURRET_DAMAGE);
                at
            }
        };
        self.events.push(GameEvent::BuildingHit { id, at });
    }

    pub(crate) fn drop_orphan_shots(&mut self) {
        let vehicles = &self.vehicles;
        for building in &mut self.buildings {
            building.shots.retain(|shot| match shot.prey {
                Prey::Unit(_) => true,
                Prey::Vehicle(wanted) => vehicles.iter().any(|vehicle| vehicle.id == wanted),
            });
        }
    }

    pub(crate) fn shots_consistent(&self, building: &Building) -> bool {
        building.shots.len() <= MAX_SHOTS_IN_FLIGHT
            && building.shots.iter().all(|shot| {
                let known = match shot.prey {
                    Prey::Unit(wanted) => self.units.iter().any(|unit| unit.id == wanted),
                    Prey::Vehicle(wanted) => {
                        self.vehicles.iter().any(|vehicle| vehicle.id == wanted)
                    }
                };
                known
                    && TURRET_SHOT_TICKS.contains(&shot.flight)
                    && (1..=shot.flight).contains(&shot.ticks)
            })
    }
}

fn flight_ticks(from: IVec2, to: IVec2) -> u32 {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let distance = (i64::from(dx).pow(2) + i64::from(dy).pow(2)).isqrt() as i32;
    let ticks = (distance / TURRET_SHOT_SPEED).max(0) as u32;
    ticks.clamp(*TURRET_SHOT_TICKS.start(), *TURRET_SHOT_TICKS.end())
}

fn middle(rect: IRect) -> IVec2 {
    IVec2 {
        x: (rect.min_x + rect.max_x + 1) / 2,
        y: (rect.min_y + rect.max_y + 1) / 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GameEvent;
    use crate::input::TickInput;
    use crate::settings::{CrateRate, GameSettings};
    use crate::tuning::{TURRET_AIM_TICKS, TURRET_ROUNDS, UNIT_HEIGHT};
    use crate::unit::Motion;
    use sf_core::FxVec2;
    use sf_sim::{Material, World};

    const SITE: IVec2 = IVec2 { x: 195, y: 88 };
    const FOE: usize = 1;

    fn armed() -> Game {
        let mut map = World::new(600, 200, 1);
        for y in 100..200 {
            for x in 0..600 {
                map.place(x, y, Material::Rock);
            }
        }
        let settings = GameSettings {
            units_per_player: 1,
            crates: CrateRate::Off,
            wind: false,
            ..GameSettings::default()
        };
        let spawns = [40, 260].map(|x| IVec2 { x, y: 0 });
        let mut game = Game::with_spawns(settings, 2, &map, 1, &spawns);
        for _ in 0..4000 {
            if game.phase() == Phase::Action {
                break;
            }
            game.step(&TickInput::default());
        }
        game.add_building(BuildingKind::Turret, 0, SITE, Facing::Right)
            .unwrap();
        game.buildings[0].grounded = true;
        game.units[FOE].pos = FxVec2::from_ints(260, 100 - UNIT_HEIGHT);
        game.units[FOE].motion = Motion::Grounded;
        game.events.clear();
        game
    }

    fn turn(game: &mut Game, moving: bool) {
        let mut before = game.sightings().unwrap();
        if moving {
            before.units[FOE].x += 1;
        }
        game.step_turrets(&before);
    }

    fn until_shot(game: &mut Game) {
        for _ in 0..200 {
            turn(game, true);
            if !game.buildings[0].shots.is_empty() {
                return;
            }
        }
        panic!("the turret never fired");
    }

    fn fired(game: &Game) -> usize {
        game.events
            .iter()
            .filter(|event| matches!(event, GameEvent::BuildingFired { .. }))
            .count()
    }

    fn lost(game: &Game) -> i32 {
        game.settings.unit_hp - game.units[FOE].hp
    }

    fn wall(game: &mut Game) {
        for y in 60..100 {
            for x in 230..233 {
                game.world.place(x, y, Material::Rock);
            }
        }
    }

    #[test]
    fn the_turret_aims_before_its_first_shot() {
        let mut game = armed();
        turn(&mut game, true);
        assert!(matches!(
            game.events.first(),
            Some(GameEvent::BuildingAimed { id: 0, .. })
        ));
        assert_eq!(game.buildings[0].aim, Some(middle(game.units[FOE].rect())));
        for _ in 2..TURRET_AIM_TICKS {
            turn(&mut game, true);
        }
        assert_eq!(fired(&game), 0);
        turn(&mut game, true);
        assert_eq!(fired(&game), 1);
    }

    #[test]
    fn a_shot_hurts_only_when_it_lands() {
        let mut game = armed();
        until_shot(&mut game);
        let shot = game.buildings[0].shots[0];
        assert_eq!((shot.ticks, lost(&game)), (shot.flight, 0));
        assert!(TURRET_SHOT_TICKS.contains(&shot.flight));
        for _ in 1..shot.flight {
            turn(&mut game, true);
        }
        assert_eq!(lost(&game), 0);
        turn(&mut game, true);
        assert_eq!(lost(&game), 8);
        assert!(game.events.contains(&GameEvent::BuildingHit {
            id: 0,
            at: middle(game.units[FOE].rect())
        }));
        assert!(
            !game
                .events
                .iter()
                .any(|event| matches!(event, GameEvent::ShotTraced { .. }))
        );
    }

    #[test]
    fn shots_leave_every_thirty_six_ticks() {
        let mut game = armed();
        until_shot(&mut game);
        for _ in 1..36 {
            turn(&mut game, true);
        }
        assert_eq!(fired(&game), 1);
        turn(&mut game, true);
        assert_eq!(fired(&game), 2);
        assert_eq!(game.buildings[0].charges, TURRET_ROUNDS - 2);
    }

    #[test]
    fn hiding_breaks_the_lock() {
        let mut game = armed();
        for _ in 0..TURRET_AIM_TICKS {
            turn(&mut game, true);
        }
        let seen = game.buildings[0].aim;
        wall(&mut game);
        for _ in 0..20 {
            turn(&mut game, true);
        }
        assert_eq!((game.buildings[0].charge, game.buildings[0].aim), (2, seen));
        turn(&mut game, true);
        assert_eq!((game.buildings[0].charge, game.buildings[0].aim), (0, None));
    }

    #[test]
    fn a_still_foe_is_left_alone() {
        let mut game = armed();
        for _ in 0..200 {
            turn(&mut game, false);
        }
        assert!(game.events.is_empty());
        assert_eq!(game.buildings[0].aim, None);
    }

    #[test]
    fn nothing_is_aimed_at_while_the_turn_resolves_but_shots_land() {
        let mut game = armed();
        until_shot(&mut game);
        game.phase = Phase::Resolve;
        for _ in 0..30 {
            turn(&mut game, true);
        }
        assert_eq!((game.buildings[0].charge, game.buildings[0].aim), (0, None));
        assert_eq!(lost(&game), 8);
    }

    #[test]
    fn the_last_shot_lands_before_the_turret_leaves() {
        let mut game = armed();
        game.buildings[0].charges = 1;
        until_shot(&mut game);
        game.expire_spent_buildings();
        assert!(!game.buildings_at_rest());
        assert_eq!(game.buildings.len(), 1);
        for _ in 0..30 {
            turn(&mut game, true);
        }
        game.expire_spent_buildings();
        assert!(game.buildings.is_empty());
        assert_eq!(lost(&game), 8);
    }

    #[test]
    fn the_shots_die_with_the_turret() {
        let mut game = armed();
        until_shot(&mut game);
        game.buildings[0].hp = 0;
        game.wreck_buildings();
        assert!(game.buildings.is_empty() && game.buildings_at_rest());
        assert_eq!(lost(&game), 0);
    }

    #[test]
    fn a_shot_at_a_vanished_vehicle_is_forgotten() {
        let mut game = armed();
        game.buildings[0].shots.push(Shot {
            prey: Prey::Vehicle(9),
            ticks: 8,
            flight: 8,
        });
        assert!(!game.buildings_consistent());
        game.wreck_buildings();
        assert!(game.buildings[0].shots.is_empty() && game.buildings_consistent());
    }

    #[test]
    fn a_shot_in_flight_survives_a_save_and_is_bounded_on_load() {
        let mut game = armed();
        until_shot(&mut game);
        let mut back = Game::load(&game.save()).unwrap();
        assert_eq!(back.buildings, game.buildings);
        assert_eq!(back.checksum(), game.checksum());
        for _ in 0..30 {
            turn(&mut game, true);
            turn(&mut back, true);
            assert_eq!(back.checksum(), game.checksum());
        }
        until_shot(&mut game);
        let shot = game.buildings[0].shots[0];
        let broken: [fn(&mut Building); 6] = [
            |building| building.charge = TURRET_AIM_TICKS + 1,
            |building| building.aim = Some(IVec2 { x: -1, y: 0 }),
            |building| building.shots[0].ticks = 0,
            |building| building.shots[0].flight = 29,
            |building| building.shots[0].prey = Prey::Unit(9),
            |building| building.shots = vec![building.shots[0]; 5],
        ];
        for breaking in broken {
            let mut bad = game.clone();
            breaking(&mut bad.buildings[0]);
            assert!(Game::load(&bad.save()).is_err(), "{shot:?}");
        }
    }
}
