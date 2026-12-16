pub mod cycle;
pub mod decor;
pub mod plan;
pub mod raid;
pub mod rebuild;
pub mod villagers;

use crate::calendar::Theme;
use cycle::{TownCycle, TownPhase};
use plan::{TOWN_HEIGHT, TOWN_WIDTH, TownPlan, town_plan};
use raid::{Blast, Raid};
use rebuild::{CELLS_PER_TICK, ECONOMY_CELLS_PER_TICK, Rebuild};
use sf_core::Rng;
use sf_sim::World;
use villagers::{ECONOMY_COUNT, FULL_COUNT, Villagers};

pub fn unit(rng: &mut Rng) -> f32 {
    (rng.next_u32() >> 8) as f32 / 16_777_216.0
}

pub fn span(rng: &mut Rng, low: f32, high: f32) -> f32 {
    low + (high - low) * unit(rng)
}

pub struct Town {
    pub theme: Theme,
    pub world: World,
    pub plan: TownPlan,
    pub cycle: TownCycle,
    pub raid: Raid,
    pub crowd: Villagers,
    pub clock: f32,
    rebuild: Rebuild,
    targets: Vec<Option<i32>>,
    economy: bool,
}

impl Town {
    pub fn new(seed: u64, theme: Theme, economy: bool) -> Town {
        let plan = town_plan((seed ^ (seed >> 32)) as u32, theme);
        let mut world = World::new(TOWN_WIDTH, TOWN_HEIGHT, seed);
        plan.apply(&mut world);
        let mut crowd = Villagers::new(seed ^ 0x0511_1A6E, FULL_COUNT, &world, &plan);
        crowd.active = if economy { ECONOMY_COUNT } else { FULL_COUNT };
        Town {
            theme,
            world,
            plan,
            cycle: TownCycle::new(),
            raid: Raid::new(seed ^ 0xB0AB_5EED),
            crowd,
            clock: 0.0,
            rebuild: Rebuild::new(),
            targets: Vec::new(),
            economy,
        }
    }

    pub fn phase(&self) -> TownPhase {
        self.cycle.phase()
    }

    pub fn set_economy(&mut self, economy: bool) {
        self.economy = economy;
        self.crowd.active = if economy { ECONOMY_COUNT } else { FULL_COUNT };
    }

    pub fn is_rebuilt(&self) -> bool {
        self.rebuild.is_rebuilt()
    }

    pub fn tick(&mut self, dt: f32) -> Vec<Blast> {
        self.clock += dt;
        let phase = self.cycle.phase();
        let blasts = self
            .raid
            .step(&mut self.world, dt, phase == TownPhase::Raid);
        if matches!(phase, TownPhase::Lull | TownPhase::Rebuild) && self.rebuild.refresh_due(dt) {
            self.survey();
        }
        if phase == TownPhase::Rebuild {
            self.work();
        }
        self.crowd
            .update(&self.world, &self.plan, phase, dt, &blasts, &self.targets);
        self.world.step();
        if let Some(started) = self.cycle.advance(dt, self.rebuild.is_rebuilt()) {
            self.begin(started);
        }
        blasts
    }

    fn survey(&mut self) {
        self.rebuild.refresh(&self.world, &self.plan);
        self.targets = self.rebuild.assign(&self.crowd.positions());
    }

    fn work(&mut self) {
        let budget = if self.economy {
            ECONOMY_CELLS_PER_TICK
        } else {
            CELLS_PER_TICK
        };
        for (index, target) in self.targets.iter().enumerate() {
            let Some(column) = target else {
                continue;
            };
            let Some(worker) = self.crowd.people.get(index) else {
                continue;
            };
            if (worker.x - *column as f32).abs() <= villagers::ARRIVAL + 1.0 {
                self.rebuild.restore(&mut self.world, worker.x, budget);
            }
        }
    }

    fn begin(&mut self, phase: TownPhase) {
        match phase {
            TownPhase::Raid => {
                self.raid.start();
                self.crowd.forget_blasts();
            }
            TownPhase::Lull => self.survey(),
            TownPhase::Rebuild => {
                self.raid.clear();
                self.survey();
            }
            TownPhase::Party => {
                if !self.rebuild.is_rebuilt() {
                    self.rebuild.refresh(&self.world, &self.plan);
                    self.rebuild.restore_all(&mut self.world);
                }
                self.targets.clear();
            }
            TownPhase::Calm | TownPhase::Alert => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_game::Season;

    const SUMMER: Theme = Theme::Season(Season::Ete);

    fn run(town: &mut Town, seconds: f32) -> Vec<TownPhase> {
        let mut seen = vec![town.phase()];
        for _ in 0..(seconds * 60.0) as usize {
            town.tick(1.0 / 60.0);
            if seen.last() != Some(&town.phase()) {
                seen.push(town.phase());
            }
        }
        seen
    }

    #[test]
    fn town_goes_through_the_whole_cycle_and_heals() {
        let mut town = Town::new(31, SUMMER, false);
        let seen = run(&mut town, 70.0);
        assert!(seen.starts_with(&[
            TownPhase::Calm,
            TownPhase::Alert,
            TownPhase::Raid,
            TownPhase::Lull,
            TownPhase::Rebuild,
            TownPhase::Party,
            TownPhase::Calm,
        ]));
        assert!(town.raid.bombs().is_empty());
        let worst = rebuild::differences(&town.world, &town.plan);
        assert!(worst.len() < 400, "{}", worst.len());
    }

    #[test]
    fn raid_damages_the_town_before_the_rebuild() {
        let mut town = Town::new(32, SUMMER, false);
        let mut explosions = 0;
        let mut worst = 0;
        for _ in 0..(40 * 60) {
            explosions += town.tick(1.0 / 60.0).len();
            if town.phase() == TownPhase::Lull {
                worst = worst.max(rebuild::differences(&town.world, &town.plan).len());
            }
        }
        assert!(explosions >= 15, "{explosions}");
        assert!(worst > 100, "{worst}");
    }

    #[test]
    fn town_is_deterministic_per_seed() {
        let checksum = |seed| {
            let mut town = Town::new(seed, SUMMER, false);
            run(&mut town, 25.0);
            town.world.checksum()
        };
        assert_eq!(checksum(5), checksum(5));
        assert_ne!(checksum(5), checksum(6));
    }

    #[test]
    fn economy_keeps_fewer_villagers() {
        let mut town = Town::new(1, SUMMER, true);
        assert_eq!(town.crowd.visible().count(), ECONOMY_COUNT);
        town.set_economy(false);
        assert_eq!(town.crowd.visible().count(), FULL_COUNT);
    }
}
