use crate::bot::TurnPlan;
use crate::bot_planner::kill_score;
use crate::bot_terrain::{Environment, distance};
use crate::brain_graph::Fact;
use crate::game::Game;
use crate::unit::Unit;
use sf_core::IVec2;

pub(crate) struct Facts<'a> {
    pub game: &'a Game,
    pub player: u8,
    pub fruitless: u32,
    pub kill_bonus: i32,
    pub plans: &'a [TurnPlan],
}

impl Facts<'_> {
    pub fn read(&self, fact: Fact) -> i32 {
        let game = self.game;
        match fact {
            Fact::OwnHealthPercent => self
                .shooter()
                .map_or(0, |unit| unit.hp * 100 / game.settings().unit_hp.max(1)),
            Fact::UnitsLeft => self
                .living()
                .filter(|unit| unit.player == self.player)
                .count() as i32,
            Fact::EnemyCount => self
                .living()
                .filter(|unit| unit.player != self.player)
                .count() as i32,
            Fact::NearestEnemy => self.nearest(
                self.living()
                    .filter(|unit| unit.player != self.player)
                    .map(Unit::center),
            ),
            Fact::NearestCrate => self.nearest(game.crates().iter().map(|supply| {
                let rect = supply.rect();
                IVec2 {
                    x: (rect.min_x + rect.max_x) / 2,
                    y: (rect.min_y + rect.max_y) / 2,
                }
            })),
            Fact::Danger => self
                .shooter()
                .map_or(0, |unit| Environment::new(game, game.world()).danger(unit)),
            Fact::Flood => Environment::new(game, game.world()).flood,
            Fact::FruitlessTurns => i32::try_from(self.fruitless).unwrap_or(i32::MAX),
            Fact::HealthLead => self.health_lead(),
            Fact::Ammo(weapon) => self.shooter().map_or(0, |unit| {
                let ammo = game.ammo(unit.id, weapon);
                if ammo < 0 { i32::MAX } else { i32::from(ammo) }
            }),
            Fact::BestScore => self.plans.iter().map(|plan| plan.score).max().unwrap_or(0),
            Fact::KillAvailable => {
                let lethal = kill_score(game, self.player, self.kill_bonus);
                i32::from(
                    self.plans
                        .iter()
                        .any(|plan| plan.shot.is_some_and(|shot| shot.score >= lethal)),
                )
            }
        }
    }

    fn living(&self) -> impl Iterator<Item = &Unit> {
        self.game.units().iter().filter(|unit| unit.alive)
    }

    fn shooter(&self) -> Option<&Unit> {
        let active = self.game.active_unit()?;
        self.game.units().iter().find(|unit| unit.id == active)
    }

    fn nearest(&self, places: impl Iterator<Item = IVec2>) -> i32 {
        let Some(from) = self.shooter().map(Unit::center) else {
            return i32::MAX;
        };
        places
            .map(|place| distance(from, place))
            .min()
            .unwrap_or(i32::MAX)
    }

    fn health_lead(&self) -> i32 {
        let health = |player: u8| -> i32 {
            self.living()
                .filter(|unit| unit.player == player)
                .map(|unit| unit.hp)
                .sum()
        };
        let strongest = self
            .living()
            .filter(|unit| unit.player != self.player)
            .map(|unit| health(unit.player))
            .max()
            .unwrap_or(0);
        health(self.player) - strongest
    }
}
