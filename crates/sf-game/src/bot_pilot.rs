use crate::bot::BotLevel;
use crate::bot_memory::TRACKED_PLAYERS;
use crate::bot_planner::damage_score;
use crate::bot_terrain::{Environment, Walk};
use crate::explosion::{damage_units, falloff};
use crate::game::Game;
use crate::input::Buttons;
use crate::trajectory::projectile_trajectory;
use crate::tuning::{
    HELICOPTER_ACCELERATION, SHELL_DAMAGE, SHELL_KNOCKBACK, SHELL_RADIUS, TANK_AIM_MAX,
    TANK_AIM_MIN, UNIT_WIDTH,
};
use crate::unit::{Facing, Motion, Unit};
use crate::vehicle::tank::shell;
use crate::vehicle::{Vehicle, VehicleKind, VehicleMotion, hull_distance};
use sf_core::{Fx, FxVec2, IRect, IVec2};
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

pub(crate) struct Gunnery<'a> {
    terrain: &'a World,
    units: Vec<Unit>,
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

impl<'a> Gunnery<'a> {
    pub(crate) fn new(
        game: &Game,
        terrain: &'a World,
        gunner: u8,
        priorities: [i32; TRACKED_PLAYERS],
        budget: u32,
    ) -> Gunnery<'a> {
        let mut units = game.units().to_vec();
        let shooter = &mut units[usize::from(gunner)];
        shooter.motion = Motion::Driving;
        let player = shooter.player;
        Gunnery {
            terrain,
            units,
            gunner,
            player,
            priorities,
            budget,
            spent: 0,
        }
    }

    pub(crate) fn score(&mut self, game: &Game, tank: &Vehicle) -> i32 {
        self.fire(game, tank).0
    }

    fn fire(&mut self, game: &Game, tank: &Vehicle) -> (i32, i32) {
        let mut vehicles = game.vehicles().to_vec();
        if let Some(mounted) = vehicles.iter_mut().find(|other| other.id == tank.id) {
            *mounted = tank.clone();
            mounted.driver = Some(self.gunner);
        }
        let flight = projectile_trajectory(
            self.terrain,
            &self.units,
            &vehicles,
            game.wind(),
            shell(tank, self.gunner),
            u32::MAX,
        );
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
        let score = damage_score(&self.units, &after, self.player, &self.priorities, hull);
        (score, landing)
    }

    pub(crate) fn best(
        &mut self,
        game: &Game,
        tank: &Vehicle,
        held: Option<Facing>,
    ) -> Option<TankAim> {
        let column = tank.center().x;
        let targets: Vec<i32> = targets(game, self.player)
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
        let coarse = self.budget.saturating_sub(self.spent) / 4 * 3;
        let share = coarse / facings.len().max(1) as u32;
        let mut best = None;
        let mut brackets = Vec::new();
        for &facing in &facings {
            let limit = self.spent + share;
            let mut previous: Option<i32> = None;
            for degrees in TANK_AIM_MIN..=TANK_AIM_MAX {
                if self.spent >= limit {
                    break;
                }
                let landing = self.weigh(game, tank, facing, degrees * 10, &mut best);
                let bracketed = previous.is_some_and(|before| {
                    let span = before.min(landing)..=before.max(landing);
                    targets.iter().any(|target| span.contains(target))
                });
                if bracketed {
                    brackets.push((facing, (degrees - 1) * 10));
                }
                previous = Some(landing);
            }
        }
        for (facing, start) in brackets {
            for tenths in start + 1..start + 10 {
                if self.spent >= self.budget {
                    return best;
                }
                self.weigh(game, tank, facing, tenths, &mut best);
            }
        }
        if let Some(peak) = best.filter(|aim| aim.score > 0) {
            for tenths in peak.tenths - 9..=peak.tenths + 9 {
                if self.spent >= self.budget {
                    break;
                }
                if (TANK_AIM_MIN * 10..=TANK_AIM_MAX * 10).contains(&tenths) {
                    self.weigh(game, tank, peak.facing, tenths, &mut best);
                }
            }
        }
        best
    }

    fn weigh(
        &mut self,
        game: &Game,
        tank: &Vehicle,
        facing: Facing,
        tenths: i32,
        best: &mut Option<TankAim>,
    ) -> i32 {
        let mut aimed = tank.clone();
        aimed.facing = facing;
        aimed.aim_tenths = tenths;
        let (score, landing) = self.fire(game, &aimed);
        if best.is_none_or(|held| score > held.score) {
            *best = Some(TankAim {
                facing,
                tenths,
                score,
            });
        }
        landing
    }
}

fn targets(game: &Game, player: u8) -> impl Iterator<Item = &Unit> {
    game.units()
        .iter()
        .filter(move |unit| unit.player != player && unit.alive && unit.exposed() && !unit.shielded)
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
        let reach = environment.approach(unit, walk, VEHICLE_WALK_COLUMNS, |walker| {
            game.vehicle_reached_by(walker.rect())
                .is_some_and(|near| near.id == vehicle.id)
        })?;
        *spent += reach.buttons.len() as u32;
        Some(reach.buttons)
    })
}

pub(crate) fn survey(
    game: &Game,
    terrain: &World,
    level: BotLevel,
    priorities: [i32; TRACKED_PLAYERS],
) -> (Option<Offer>, u32) {
    let Some(unit) = game
        .active_unit()
        .and_then(|id| game.units().iter().find(|unit| unit.id == id))
    else {
        return (None, 0);
    };
    let mut gunnery = Gunnery::new(game, terrain, unit.id, priorities, level.tick_budget() / 2);
    let mut walked = 0;
    let mut best: Option<Offer> = None;
    for vehicle in game.vehicles() {
        let held_by_ally = vehicle.driver.is_some_and(|driver| {
            game.units()
                .iter()
                .any(|other| other.id == driver && other.player == unit.player)
        });
        if vehicle.motion != VehicleMotion::Grounded || vehicle.hp <= 0 || held_by_ally {
            continue;
        }
        let Some(moves) = walk_to(game, terrain, unit, vehicle, &mut walked) else {
            continue;
        };
        let score = match vehicle.kind {
            VehicleKind::Tank => gunnery.best(game, vehicle, None).map_or(0, |aim| aim.score),
            VehicleKind::Helicopter => sortie_value(game, terrain, vehicle, unit.player),
        };
        if score > 0 && best.as_ref().is_none_or(|held| score > held.score) {
            best = Some(Offer {
                vehicle: vehicle.id,
                moves,
                score,
            });
        }
    }
    (best, walked + gunnery.spent)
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
    (speed * speed.abs() / (HELICOPTER_ACCELERATION * 2)).round()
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
