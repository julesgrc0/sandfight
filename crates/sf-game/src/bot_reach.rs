use crate::bot_planner::OWN_SAFE_MARGIN;
use crate::bot_terrain::{
    ESCAPE_MARGIN, Environment, MIN_DESTINATION_SPACING, Posture, Reach, Retreat, Threat,
    TimedBlast, Walk, distance,
};
use crate::building::Building;
use crate::game::Game;
use crate::objects::{Mine, SupplyCrate};
use crate::unit::{Facing, Unit};
use sf_sim::World;

pub(crate) struct Scene {
    units: Vec<Unit>,
    mines: Vec<Mine>,
    crates: Vec<SupplyCrate>,
    buildings: Vec<Building>,
    unit_hp: i32,
    lava_level: i32,
    flood: i32,
    wind: i32,
    fall_damage: bool,
    bounds: (i32, i32),
    player: u8,
    retreat_ticks: u32,
    posture: Posture,
}

impl Scene {
    pub(crate) fn new(game: &Game, posture: Posture) -> Scene {
        let environment = Environment::new(game, game.world());
        Scene {
            units: environment.units.to_vec(),
            mines: environment.mines.to_vec(),
            crates: environment.crates.to_vec(),
            buildings: environment.buildings.to_vec(),
            unit_hp: environment.unit_hp,
            lava_level: environment.lava_level,
            flood: environment.flood,
            wind: environment.wind,
            fall_damage: environment.fall_damage,
            bounds: environment.bounds,
            player: environment.player,
            retreat_ticks: environment.retreat_ticks,
            posture,
        }
    }

    pub(crate) fn environment<'a>(&'a self, world: &'a World) -> Environment<'a> {
        Environment {
            world,
            units: &self.units,
            mines: &self.mines,
            crates: &self.crates,
            buildings: &self.buildings,
            unit_hp: self.unit_hp,
            lava_level: self.lava_level,
            flood: self.flood,
            wind: self.wind,
            fall_damage: self.fall_damage,
            bounds: self.bounds,
            player: self.player,
            retreat_ticks: self.retreat_ticks,
            posture: self.posture,
        }
    }
}

pub(crate) struct ReachSearch {
    start: Unit,
    walks: Vec<Walk>,
    next: usize,
    found: Vec<Reach>,
    stay_danger: i32,
    pub(crate) simulated_ticks: u32,
}

impl ReachSearch {
    pub(crate) fn new(
        environment: &Environment,
        start: &Unit,
        max_ticks: u32,
        lengths: &[u32],
        jumps: bool,
    ) -> ReachSearch {
        let stay = environment.simulate(
            start,
            Walk {
                facing: start.facing,
                ticks: 0,
                jump: false,
            },
        );
        let walks = lengths
            .iter()
            .filter(|&&ticks| ticks > 0 && ticks <= max_ticks)
            .flat_map(|&ticks| {
                [Facing::Left, Facing::Right]
                    .into_iter()
                    .flat_map(move |facing| {
                        [false, true].into_iter().map(move |jump| Walk {
                            facing,
                            ticks,
                            jump,
                        })
                    })
            })
            .filter(|walk| jumps || !walk.jump)
            .collect();
        ReachSearch {
            start: start.clone(),
            walks,
            next: 0,
            stay_danger: environment.danger(&stay.unit),
            simulated_ticks: stay.buttons.len() as u32,
            found: vec![stay],
        }
    }

    pub(crate) fn advance(&mut self, environment: &Environment, budget: &mut u32) -> bool {
        while let Some(&walk) = self.walks.get(self.next) {
            if *budget == 0 {
                return false;
            }
            self.next += 1;
            let reach = environment.simulate(&self.start, walk);
            let ticks = reach.buttons.len() as u32;
            self.simulated_ticks += ticks;
            *budget = budget.saturating_sub(ticks);
            self.weigh(environment, reach);
        }
        true
    }

    fn weigh(&mut self, environment: &Environment, reach: Reach) {
        let spot = reach.unit.center();
        let distinct = self
            .found
            .iter()
            .all(|other| distance(other.unit.center(), spot) >= MIN_DESTINATION_SPACING);
        let escapes = !self.found[0].safe
            && !reach.died
            && environment.danger(&reach.unit) + ESCAPE_MARGIN < self.stay_danger;
        let inside = (environment.bounds.0..=environment.bounds.1).contains(&spot.x);
        if (reach.safe || escapes) && distinct && inside {
            self.found.push(reach);
        }
    }

    pub(crate) fn finish(self) -> Vec<Reach> {
        self.found
    }
}

pub(crate) struct RetreatSearch {
    reach: ReachSearch,
    threats: Vec<Threat>,
    blasts: Vec<TimedBlast>,
}

impl RetreatSearch {
    pub(crate) fn new(
        environment: &Environment,
        start: &Unit,
        ticks_available: u32,
        threats: Vec<Threat>,
        simple: bool,
        blasts: Vec<TimedBlast>,
    ) -> RetreatSearch {
        let mut lengths = environment.retreat_lengths(simple).to_vec();
        lengths.push(ticks_available);
        let jumps = environment.flood > 0 || !simple;
        RetreatSearch {
            reach: ReachSearch::new(environment, start, ticks_available, &lengths, jumps),
            threats,
            blasts,
        }
    }

    pub(crate) fn simulated_ticks(&self) -> u32 {
        self.reach.simulated_ticks
    }

    pub(crate) fn advance(&mut self, environment: &Environment, budget: &mut u32) -> bool {
        self.reach.advance(environment, budget)
    }

    pub(crate) fn finish(self, environment: &Environment) -> Retreat {
        let RetreatSearch {
            reach,
            threats,
            blasts,
        } = self;
        let mut simulated_ticks = reach.simulated_ticks;
        let start = reach.start.clone();
        let mut clear = Vec::new();
        let mut caught = Vec::new();
        for reach in reach.finish() {
            let hit = blasts.iter().any(|blast| {
                let (spot, ticks) = environment.position_after(&start, &reach.buttons, blast.tick);
                simulated_ticks += ticks;
                distance(spot, blast.threat.at) <= blast.threat.radius + OWN_SAFE_MARGIN
            });
            if hit {
                caught.push(reach);
            } else {
                clear.push(reach);
            }
        }
        let options = if clear.is_empty() { caught } else { clear };
        let mut best: Option<(i32, Reach)> = None;
        for reach in options {
            let value = environment.retreat_value(&reach, &threats);
            if best.as_ref().is_none_or(|(top, _)| value > *top) {
                best = Some((value, reach));
            }
        }
        let (_, reach) = best.expect("the standing position is always an option");
        Retreat {
            safety: environment.safety(&reach.unit, &threats),
            reach,
            simulated_ticks,
        }
    }
}
