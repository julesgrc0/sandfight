#[cfg(test)]
use crate::bot::BotLevel;
use crate::bot_buildings::enemy_building_value;
use crate::bot_memory::TRACKED_PLAYERS;
use crate::bot_planner::damage_score;
use crate::bot_terrain::{Environment, Walk};
use crate::bot_weapons::Blast;
#[cfg(test)]
use crate::brain::Brains;
use crate::brain::Tuning;
use crate::building::Building;
use crate::explosion::{damage_units, falloff};
use crate::game::Game;
use crate::input::{Buttons, Command, TickInput};
use crate::projectile::Surroundings;
use crate::trajectory::projectile_trajectory;
use crate::tuning::{
    CRUISE_DAMAGE, CRUISE_RADIUS, HELICOPTER_LEAST, HELICOPTER_RATE, SHELL_DAMAGE, SHELL_KNOCKBACK,
    SHELL_RADIUS, TANK_AIM_MAX, TANK_AIM_MIN, UNIT_WIDTH,
};
use crate::unit::{Facing, Motion, Unit};
use crate::vehicle::submarine::{shore_spot, submerged};
use crate::vehicle::tank::shell;
use crate::vehicle::{Vehicle, VehicleKind, VehicleMotion, hull_distance};
use crate::weapon::WeaponKind;
use sf_core::{Fx, FxVec2, IRect, IVec2, ease_toward};
use sf_sim::{Material, MaterialKind, World};

pub const VEHICLE_WALK_COLUMNS: i32 = 60;
pub const VEHICLE_WALK_TICKS: u32 = 400;
pub const HELICOPTER_VALUE: i32 = 60;
pub const HELICOPTER_ENGAGE_GAP: i32 = 220;
pub const CRUISE_ROWS: i32 = 40;
pub const STRAFE_REACH: i32 = 6;
pub const RETURN_MARGIN_TICKS: u32 = 150;
pub const LANDING_CLEARANCE: i32 = 2;
pub const CRUISE_SLACK: i32 = 2;
pub const VEHICLE_WALK_TOLL: u32 = 800;
const FINE_STEPS: usize = 9;

#[derive(Default)]
pub(crate) enum Ride {
    #[default]
    Undecided,
    Walking {
        vehicle: u8,
        moves: Vec<Buttons>,
        next: usize,
    },
    Entering,
    Aboard(Cockpit),
    Leaving {
        waited: u32,
    },
    Declined,
}

#[derive(Default)]
pub(crate) struct Cockpit {
    pub(crate) aim: Option<TankAim>,
    pub(crate) search: Option<Box<TankSearch>>,
    pub(crate) turned: Option<Facing>,
    pub(crate) returning: bool,
}

#[derive(Copy, Clone)]
pub(crate) struct TankAim {
    pub(crate) facing: Facing,
    pub(crate) tenths: i32,
    pub(crate) score: i32,
}

pub(crate) struct Offer {
    pub(crate) vehicle: u8,
    pub(crate) moves: Vec<Buttons>,
    pub(crate) score: i32,
}

pub(crate) struct TankSearch {
    terrain: World,
    gunnery: Gunnery,
    sweep: AimSweep,
}

impl TankSearch {
    pub(crate) fn new(
        game: &Game,
        tank: &Vehicle,
        gunner: u8,
        held: Option<Facing>,
        priorities: [i32; TRACKED_PLAYERS],
        budget: u32,
        weights: Weights,
    ) -> TankSearch {
        let gunnery = Gunnery::new(game, gunner, priorities, budget, weights);
        TankSearch {
            terrain: cleared_terrain(game),
            sweep: AimSweep::new(&gunnery, tank, held),
            gunnery,
        }
    }

    pub(crate) fn advance(&mut self, budget: &mut u32) -> bool {
        self.sweep.advance(&mut self.gunnery, &self.terrain, budget)
    }

    pub(crate) fn best(&self) -> Option<TankAim> {
        self.sweep.best
    }

    pub(crate) fn spent(&self) -> u32 {
        self.gunnery.spent
    }
}

#[derive(Copy, Clone)]
pub(crate) struct Weights {
    pub self_damage: i32,
    pub kill_bonus: i32,
}

impl Weights {
    pub(crate) fn of(tuning: &Tuning) -> Weights {
        Weights {
            self_damage: tuning.self_damage_weight,
            kill_bonus: tuning.kill_bonus,
        }
    }
}

pub(crate) struct Gunnery {
    weights: Weights,
    units: Vec<Unit>,
    vehicles: Vec<Vehicle>,
    buildings: Vec<Building>,
    wind: i32,
    gunner: u8,
    player: u8,
    priorities: [i32; TRACKED_PLAYERS],
    budget: u32,
    pub(crate) spent: u32,
}

pub(crate) fn cleared_terrain(game: &Game) -> World {
    let mut terrain = game.world().clone();
    terrain.clear_bodies();
    terrain
}

impl Gunnery {
    pub(crate) fn new(
        game: &Game,
        gunner: u8,
        priorities: [i32; TRACKED_PLAYERS],
        budget: u32,
        weights: Weights,
    ) -> Gunnery {
        let mut units = game.units().to_vec();
        let shooter = &mut units[usize::from(gunner)];
        shooter.motion = Motion::Driving;
        let player = shooter.player;
        Gunnery {
            weights,
            units,
            vehicles: game.vehicles().to_vec(),
            buildings: game.buildings().to_vec(),
            wind: game.wind(),
            gunner,
            player,
            priorities,
            budget,
            spent: 0,
        }
    }

    pub(crate) fn score(&mut self, terrain: &World, tank: &Vehicle) -> i32 {
        self.fire(terrain, tank).0
    }

    fn fire(&mut self, terrain: &World, tank: &Vehicle) -> (i32, i32) {
        let mut vehicles = self.vehicles.clone();
        if let Some(mounted) = vehicles.iter_mut().find(|other| other.id == tank.id) {
            *mounted = tank.clone();
            mounted.driver = Some(self.gunner);
        }
        let around = Surroundings {
            vehicles: &vehicles,
            buildings: &self.buildings,
            ..Surroundings::open(terrain, &self.units, self.wind)
        };
        let flight = projectile_trajectory(&around, shell(tank, self.gunner), u32::MAX);
        self.spent += flight.points.len() as u32;
        let landing = flight
            .points
            .last()
            .map_or(tank.muzzle().x, |point| point.x);
        let Some(impact) = flight.impact else {
            return (0, landing);
        };
        let mut after = self.units.clone();
        damage_units(
            &mut after,
            impact,
            SHELL_RADIUS,
            SHELL_DAMAGE,
            SHELL_KNOCKBACK,
            Some(self.gunner),
        );
        let hull = falloff(
            hull_distance(tank.rect(), impact),
            SHELL_RADIUS,
            SHELL_DAMAGE,
        )
        .map_or(0, |(_, dealt)| dealt);
        let blast = Blast {
            at: impact,
            radius: SHELL_RADIUS,
            damage: SHELL_DAMAGE,
            knockback: SHELL_KNOCKBACK,
        };
        let razed = enemy_building_value(&self.buildings, &self.units, self.player, &[blast]);
        let score = damage_score(
            &self.units,
            &after,
            self.player,
            &self.priorities,
            hull,
            self.weights,
        ) + razed;
        (score, landing)
    }
}

enum AimStage {
    Coarse {
        side: usize,
        degrees: i32,
        limit: u32,
        previous: Option<i32>,
    },
    Fine {
        step: usize,
    },
    Polish {
        peak: TankAim,
        tenths: i32,
    },
    Done,
}

struct AimSweep {
    tank: Vehicle,
    targets: Vec<i32>,
    facings: Vec<Facing>,
    share: u32,
    brackets: Vec<(Facing, i32)>,
    stage: AimStage,
    best: Option<TankAim>,
}

impl AimSweep {
    fn new(gunnery: &Gunnery, tank: &Vehicle, held: Option<Facing>) -> AimSweep {
        let column = tank.center().x;
        let targets: Vec<i32> = exposed_enemies(&gunnery.units, gunnery.player)
            .map(|enemy| enemy.center().x)
            .collect();
        let facings: Vec<Facing> = [Facing::Right, Facing::Left]
            .into_iter()
            .filter(|&facing| held.is_none_or(|held| held == facing))
            .filter(|&facing| {
                held.is_some()
                    || targets.iter().any(|&target| match facing {
                        Facing::Right => target >= column,
                        Facing::Left => target <= column,
                    })
            })
            .collect();
        let coarse = gunnery.budget.saturating_sub(gunnery.spent) / 4 * 3;
        let share = coarse / facings.len().max(1) as u32;
        AimSweep {
            tank: tank.clone(),
            targets,
            facings,
            share,
            brackets: Vec::new(),
            stage: AimStage::Coarse {
                side: 0,
                degrees: TANK_AIM_MIN,
                limit: gunnery.spent + share,
                previous: None,
            },
            best: None,
        }
    }

    fn advance(&mut self, gunnery: &mut Gunnery, terrain: &World, budget: &mut u32) -> bool {
        while *budget > 0 {
            let before = gunnery.spent;
            if self.step(gunnery, terrain) {
                return true;
            }
            *budget = budget.saturating_sub(gunnery.spent - before);
        }
        false
    }

    fn step(&mut self, gunnery: &mut Gunnery, terrain: &World) -> bool {
        match self.stage {
            AimStage::Coarse {
                side,
                degrees,
                limit,
                previous,
            } => {
                let Some(&facing) = self.facings.get(side) else {
                    self.stage = AimStage::Fine { step: 0 };
                    return false;
                };
                if degrees > TANK_AIM_MAX || gunnery.spent >= limit {
                    self.stage = AimStage::Coarse {
                        side: side + 1,
                        degrees: TANK_AIM_MIN,
                        limit: gunnery.spent + self.share,
                        previous: None,
                    };
                    return false;
                }
                let landing = self.weigh(gunnery, terrain, facing, degrees * 10);
                let bracketed = previous.is_some_and(|before| {
                    let span = before.min(landing)..=before.max(landing);
                    self.targets.iter().any(|target| span.contains(target))
                });
                if bracketed {
                    self.brackets.push((facing, (degrees - 1) * 10));
                }
                self.stage = AimStage::Coarse {
                    side,
                    degrees: degrees + 1,
                    limit,
                    previous: Some(landing),
                };
            }
            AimStage::Fine { step } => {
                let Some(&(facing, start)) = self.brackets.get(step / FINE_STEPS) else {
                    self.stage = match self.best.filter(|aim| aim.score > 0) {
                        Some(peak) => AimStage::Polish {
                            peak,
                            tenths: peak.tenths - 9,
                        },
                        None => AimStage::Done,
                    };
                    return false;
                };
                if gunnery.spent >= gunnery.budget {
                    self.stage = AimStage::Done;
                    return true;
                }
                self.weigh(
                    gunnery,
                    terrain,
                    facing,
                    start + 1 + (step % FINE_STEPS) as i32,
                );
                self.stage = AimStage::Fine { step: step + 1 };
            }
            AimStage::Polish { peak, tenths } => {
                if tenths > peak.tenths + 9 || gunnery.spent >= gunnery.budget {
                    self.stage = AimStage::Done;
                    return true;
                }
                if (TANK_AIM_MIN * 10..=TANK_AIM_MAX * 10).contains(&tenths) {
                    self.weigh(gunnery, terrain, peak.facing, tenths);
                }
                self.stage = AimStage::Polish {
                    peak,
                    tenths: tenths + 1,
                };
            }
            AimStage::Done => return true,
        }
        false
    }

    fn weigh(
        &mut self,
        gunnery: &mut Gunnery,
        terrain: &World,
        facing: Facing,
        tenths: i32,
    ) -> i32 {
        self.tank.facing = facing;
        self.tank.aim_tenths = tenths;
        let (score, landing) = gunnery.fire(terrain, &self.tank);
        if self.best.is_none_or(|held| score > held.score) {
            self.best = Some(TankAim {
                facing,
                tenths,
                score,
            });
        }
        landing
    }
}

fn exposed_enemies(units: &[Unit], player: u8) -> impl Iterator<Item = &Unit> {
    units
        .iter()
        .filter(move |unit| unit.player != player && unit.alive && unit.exposed() && !unit.shielded)
}

fn targets(game: &Game, player: u8) -> impl Iterator<Item = &Unit> {
    exposed_enemies(game.units(), player)
}

fn open_sky(terrain: &World, helicopter: &Vehicle) -> bool {
    let rect = helicopter.rect();
    if rect.min_y <= 0 {
        return true;
    }
    !terrain.rect_blocked(IRect::new(
        rect.min_x,
        (rect.min_y - CRUISE_ROWS).max(0),
        rect.max_x,
        rect.min_y - 1,
    ))
}

pub(crate) fn sortie_value(game: &Game, terrain: &World, helicopter: &Vehicle, player: u8) -> i32 {
    let column = helicopter.center().x;
    let engaged = targets(game, player)
        .any(|enemy| (enemy.center().x - column).abs() < HELICOPTER_ENGAGE_GAP);
    if engaged && open_sky(terrain, helicopter) {
        HELICOPTER_VALUE
    } else {
        0
    }
}

fn walk_to(
    game: &Game,
    terrain: &World,
    unit: &Unit,
    vehicle: &Vehicle,
    spent: &mut u32,
) -> Option<Vec<Buttons>> {
    if game
        .vehicle_in_reach(unit.id)
        .is_some_and(|near| near.id == vehicle.id)
    {
        return Some(Vec::new());
    }
    let environment = Environment::new(game, terrain);
    let facing = if vehicle.center().x < unit.center().x {
        Facing::Left
    } else {
        Facing::Right
    };
    [false, true].into_iter().find_map(|jump| {
        let walk = Walk {
            facing,
            ticks: VEHICLE_WALK_TICKS,
            jump,
        };
        let arrived = |walker: &Unit| {
            game.vehicle_reached_by(walker.rect())
                .is_some_and(|near| near.id == vehicle.id)
        };
        let reach = if vehicle.kind == VehicleKind::Submarine {
            environment.wade(unit, walk, VEHICLE_WALK_COLUMNS, arrived)?
        } else {
            environment.approach(unit, walk, VEHICLE_WALK_COLUMNS, arrived)?
        };
        *spent += reach.buttons.len() as u32;
        Some(reach.buttons)
    })
}

pub(crate) struct Survey {
    unit: Unit,
    gunnery: Gunnery,
    vehicles: Vec<Vehicle>,
    next: usize,
    walked: u32,
    aiming: Option<(Vec<Buttons>, AimSweep)>,
    best: Option<Offer>,
}

impl Survey {
    #[cfg(test)]
    pub(crate) fn new(
        game: &Game,
        level: BotLevel,
        priorities: [i32; TRACKED_PLAYERS],
    ) -> Option<Survey> {
        let tuning = &Brains::shipped().level(level).tuning;
        Survey::informed(game, tuning.tick_budget, Weights::of(tuning), priorities)
    }

    pub(crate) fn informed(
        game: &Game,
        tick_budget: u32,
        weights: Weights,
        priorities: [i32; TRACKED_PLAYERS],
    ) -> Option<Survey> {
        let active = game.active_unit()?;
        let unit = game.units().iter().find(|unit| unit.id == active)?.clone();
        let vehicles = game
            .vehicles()
            .iter()
            .filter(|vehicle| {
                let held_by_ally = vehicle.driver.is_some_and(|driver| {
                    game.units()
                        .iter()
                        .any(|other| other.id == driver && other.player == unit.player)
                });
                vehicle.kind != VehicleKind::Borer
                    && vehicle.motion == VehicleMotion::Grounded
                    && vehicle.hp > 0
                    && !held_by_ally
            })
            .cloned()
            .collect();
        Some(Survey {
            gunnery: Gunnery::new(game, unit.id, priorities, tick_budget / 2, weights),
            unit,
            vehicles,
            next: 0,
            walked: 0,
            aiming: None,
            best: None,
        })
    }

    pub(crate) fn spent(&self) -> u32 {
        self.walked + self.gunnery.spent
    }

    pub(crate) fn finish(self) -> Option<Offer> {
        self.best
    }

    pub(crate) fn advance(&mut self, game: &Game, terrain: &World, budget: &mut u32) -> bool {
        loop {
            if let Some((moves, mut sweep)) = self.aiming.take() {
                if !sweep.advance(&mut self.gunnery, terrain, budget) {
                    self.aiming = Some((moves, sweep));
                    return false;
                }
                let score = sweep.best.map_or(0, |aim| aim.score);
                self.offer(sweep.tank.id, moves, score);
            }
            if self.next >= self.vehicles.len() {
                return true;
            }
            if *budget == 0 {
                return false;
            }
            let vehicle = self.vehicles[self.next].clone();
            self.next += 1;
            *budget = budget.saturating_sub(VEHICLE_WALK_TOLL);
            let Some(moves) = walk_to(game, terrain, &self.unit, &vehicle, &mut self.walked) else {
                continue;
            };
            match vehicle.kind {
                VehicleKind::Tank => {
                    self.aiming = Some((moves, AimSweep::new(&self.gunnery, &vehicle, None)));
                }
                VehicleKind::Borer => {}
                VehicleKind::Submarine => {
                    let score = patrol_value(terrain, &vehicle, &self.gunnery);
                    self.offer(vehicle.id, moves, score);
                }
                VehicleKind::Helicopter => {
                    let score = sortie_value(game, terrain, &vehicle, self.unit.player);
                    self.offer(vehicle.id, moves, score);
                }
            }
        }
    }

    fn offer(&mut self, vehicle: u8, moves: Vec<Buttons>, score: i32) {
        if score > 0 && self.best.as_ref().is_none_or(|held| score > held.score) {
            self.best = Some(Offer {
                vehicle,
                moves,
                score,
            });
        }
    }
}

pub(crate) fn safe_exit(game: &Game, unit: &Unit, spot: IVec2) -> bool {
    let terrain = cleared_terrain(game);
    let environment = Environment::new(game, &terrain);
    let mut outside = unit.clone();
    outside.pos = FxVec2::from_ints(spot.x, spot.y);
    outside.vel = FxVec2::ZERO;
    outside.motion = Motion::Airborne;
    let landing = Walk {
        facing: outside.facing,
        ticks: 0,
        jump: false,
    };
    environment.simulate(&outside, landing).safe
}

fn solid_matter(material: Material) -> bool {
    !matches!(material, Material::Empty | Material::Body) && material.kind() != MaterialKind::Gas
}

fn surface(world: &World, column: i32) -> i32 {
    (0..world.height())
        .find(|&y| solid_matter(world.material(column, y)))
        .unwrap_or(world.height())
}

fn firm_ground(world: &World, column: i32) -> bool {
    (0..world.height())
        .map(|y| world.material(column, y))
        .filter(|&material| !matches!(material, Material::Leaves | Material::Wood))
        .find(|&material| solid_matter(material))
        .is_some_and(|material| material.kind() != MaterialKind::Liquid)
}

fn landing_column(game: &Game, helicopter: &Vehicle, player: u8) -> Option<i32> {
    let world = game.world();
    let width = helicopter.rect().width();
    let allies: Vec<IRect> = game
        .units()
        .iter()
        .filter(|unit| unit.player == player && unit.alive && unit.exposed())
        .map(Unit::rect)
        .collect();
    let mut firm: Vec<Option<bool>> = vec![None; world.width() as usize];
    let mut safe = |left: i32| {
        let first = (left - LANDING_CLEARANCE).max(0);
        let last = (left + width - 1 + LANDING_CLEARANCE).min(world.width() - 1);
        allies
            .iter()
            .all(|ally| ally.max_x < first || ally.min_x > last)
            && (first..=last).all(|column| {
                *firm[column as usize].get_or_insert_with(|| firm_ground(world, column))
            })
    };
    let here = helicopter.rect().min_x;
    let columns = 0..=world.width() - width;
    (0..world.width())
        .flat_map(|offset| [here - offset, here + offset])
        .find(|left| columns.contains(left) && safe(*left))
}

fn ally_below(game: &Game, helicopter: &Vehicle, player: u8, column: i32) -> bool {
    game.units().iter().any(|unit| {
        unit.player == player
            && unit.alive
            && unit.exposed()
            && unit.rect().max_y > helicopter.rect().max_y
            && (unit.center().x - column).abs() <= STRAFE_REACH + UNIT_WIDTH
    })
}

fn stopping(speed: Fx) -> i32 {
    let mut speed = speed;
    let mut travel = Fx::ZERO;
    while speed != Fx::ZERO {
        speed = ease_toward(speed, Fx::ZERO, HELICOPTER_LEAST, HELICOPTER_RATE);
        travel += speed;
    }
    travel.round()
}

fn steer(predicted: i32, goal: i32, slack: i32, short: Buttons, past: Buttons) -> Buttons {
    if predicted < goal - slack {
        short
    } else if predicted > goal + slack {
        past
    } else {
        Buttons::empty()
    }
}

fn flight_towards(game: &Game, helicopter: &Vehicle, left: i32) -> Buttons {
    let world = game.world();
    let rect = helicopter.rect();
    let first = (rect.min_x.min(left) - LANDING_CLEARANCE).max(0);
    let last = (rect.max_x.max(left + rect.width() - 1) + LANDING_CLEARANCE).min(world.width() - 1);
    let relief = (first..=last)
        .map(|column| surface(world, column))
        .min()
        .unwrap_or(world.height());
    let top = (relief - CRUISE_ROWS - rect.height()).max(0);
    let climb = steer(
        rect.min_y + stopping(helicopter.vel.y),
        top,
        CRUISE_SLACK,
        Buttons::DOWN,
        Buttons::UP,
    );
    if rect.max_y >= relief - CRUISE_SLACK && rect.min_y > 0 {
        return climb;
    }
    climb
        | steer(
            rect.min_x + stopping(helicopter.vel.x),
            left,
            1,
            Buttons::RIGHT,
            Buttons::LEFT,
        )
}

pub(crate) fn flight_buttons(
    game: &Game,
    helicopter: &Vehicle,
    player: u8,
    cockpit: &mut Cockpit,
) -> Buttons {
    let center = helicopter.center().x;
    let half = center - helicopter.rect().min_x;
    let quarry = targets(game, player)
        .filter(|enemy| !ally_below(game, helicopter, player, enemy.center().x))
        .map(|enemy| enemy.center().x)
        .min_by_key(|column| (column - center).abs());
    let spot = landing_column(game, helicopter, player);
    let due = spot.is_some_and(|left| {
        let travel = (left - helicopter.rect().min_x).unsigned_abs() * 10 / 18;
        game.phase_ticks_left() <= travel + RETURN_MARGIN_TICKS
    });
    cockpit.returning |= due || helicopter.rounds == 0 || quarry.is_none();
    if cockpit.returning
        && let Some(left) = spot
    {
        let settled = (helicopter.rect().min_x - left).abs() <= 1
            && helicopter.vel.x.abs() <= Fx::from_ratio(1, 10);
        return if settled {
            Buttons::BACKFLIP
        } else {
            flight_towards(game, helicopter, left)
        };
    }
    let Some(column) = quarry else {
        return Buttons::empty();
    };
    let mut buttons = flight_towards(game, helicopter, column - half);
    if (center - column).abs() <= STRAFE_REACH
        && helicopter.rounds > 0
        && !ally_below(game, helicopter, player, center)
    {
        buttons |= Buttons::FIRE;
    }
    buttons
}

fn clear_above(terrain: &World, rect: IRect) -> bool {
    rect.min_y <= 0 || !terrain.rect_blocked(IRect::new(rect.min_x, 0, rect.max_x, rect.min_y - 1))
}

fn best_cruise(
    units: &[Unit],
    terrain: &World,
    submarine: &Vehicle,
    pilot: u8,
    priorities: &[i32; TRACKED_PLAYERS],
    weights: Weights,
) -> Option<(IVec2, i32)> {
    let player = units[usize::from(pilot)].player;
    let knockback = WeaponKind::HomingMissile.spec().knockback;
    exposed_enemies(units, player)
        .filter(|enemy| clear_above(terrain, enemy.rect()))
        .map(|enemy| {
            let at = enemy.center();
            let mut after = units.to_vec();
            damage_units(
                &mut after,
                at,
                CRUISE_RADIUS,
                CRUISE_DAMAGE,
                knockback,
                Some(pilot),
            );
            let distance = hull_distance(submarine.rect(), at);
            let hull =
                falloff(distance, CRUISE_RADIUS, CRUISE_DAMAGE).map_or(0, |(_, dealt)| dealt);
            let score = damage_score(units, &after, player, priorities, hull, weights);
            (at, score)
        })
        .filter(|&(_, score)| score > 0)
        .max_by_key(|&(at, score)| (score, -at.x))
}

fn patrol_value(terrain: &World, submarine: &Vehicle, gunnery: &Gunnery) -> i32 {
    if submarine.rounds == 0 || !submerged(terrain, submarine.rect()) {
        return 0;
    }
    best_cruise(
        &gunnery.units,
        terrain,
        submarine,
        gunnery.gunner,
        &gunnery.priorities,
        gunnery.weights,
    )
    .map_or(0, |(_, score)| score * i32::from(submarine.rounds))
}

fn shore_side(world: &World, submarine: &Vehicle) -> Buttons {
    let center = submarine.center().x;
    let dry = |column: i32| (0..world.width()).contains(&column) && firm_ground(world, column);
    (1..world.width())
        .find_map(|reach| {
            if dry(center - reach) {
                Some(Buttons::LEFT)
            } else {
                dry(center + reach).then_some(Buttons::RIGHT)
            }
        })
        .unwrap_or_default()
}

pub(crate) fn dive_orders(
    game: &Game,
    submarine: &Vehicle,
    pilot: u8,
    priorities: &[i32; TRACKED_PLAYERS],
    weights: Weights,
) -> TickInput {
    let idle = TickInput::default();
    if game.missile_under_way(submarine.id) {
        return idle;
    }
    let terrain = cleared_terrain(game);
    let quarry = (submarine.rounds > 0 && clear_above(&terrain, submarine.rect()))
        .then(|| {
            best_cruise(
                game.units(),
                &terrain,
                submarine,
                pilot,
                priorities,
                weights,
            )
        })
        .flatten();
    let pressed = |button| game.previous_buttons.contains(button);
    if let Some((target, _)) = quarry {
        if game.target() != Some(target) {
            return TickInput {
                commands: vec![Command::SetTarget(target)],
                ..idle
            };
        }
        return TickInput {
            buttons: if pressed(Buttons::FIRE) {
                Buttons::empty()
            } else {
                Buttons::FIRE
            },
            ..idle
        };
    }
    let buttons = if shore_spot(&terrain, submarine.rect()).is_some() {
        Buttons::BACKFLIP
    } else {
        shore_side(&terrain, submarine) | Buttons::UP
    };
    TickInput { buttons, ..idle }
}
