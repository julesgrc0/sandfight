use crate::bot::ShotPlan;
use crate::bot_planner::{Planner, STAGNATION_TURNS};
use crate::bot_terrain::distance;
use crate::bot_weapons::Blast;
use crate::building::{Building, BuildingKind};
use crate::explosion::falloff;
use crate::game::Game;
use crate::tuning::{BUILD_RANGE, TESLA_RADIUS, TURRET_RANGE};
use crate::unit::{Facing, Motion, Unit};
use crate::vehicle::hull_distance;
use crate::weapon::{Behavior, WeaponKind};
use sf_core::IVec2;
use sf_sim::Material;

pub const TURRET_PLAN_SCORE: i32 = 30;
pub const INTERCEPTOR_PLAN_SCORE: i32 = 28;
pub const TESLA_PLAN_SCORE: i32 = 36;
pub const FORT_PLAN_SCORE: i32 = 24;
pub const INTERCEPTOR_WOUNDED_HP: i32 = 50;
pub const FORT_WATCHERS: usize = 2;
pub const SITE_COLUMN_STEP: usize = 4;
pub const BUILDING_DAMAGE_DIVISOR: i32 = 3;

const PLANNED_CONSTRUCTIONS: [WeaponKind; 4] = [
    WeaponKind::Turret,
    WeaponKind::Interceptor,
    WeaponKind::Tesla,
    WeaponKind::Fort,
];

pub(crate) fn is_construction(weapon: WeaponKind) -> bool {
    matches!(
        weapon.behavior(),
        Behavior::Build(_) | Behavior::Stairs | Behavior::Fort
    )
}

pub(crate) fn enemy_building_value(
    buildings: &[Building],
    units: &[Unit],
    player: u8,
    blasts: &[Blast],
) -> i32 {
    let dealt: i32 = buildings
        .iter()
        .filter(|building| camp(units, building.owner) != Some(player))
        .map(|building| {
            blasts
                .iter()
                .filter_map(|blast| {
                    let distance = hull_distance(building.rect(), blast.at);
                    falloff(distance, blast.radius, blast.damage)
                })
                .map(|(_, dealt)| dealt)
                .sum::<i32>()
                .min(building.hp)
        })
        .sum();
    dealt / BUILDING_DAMAGE_DIVISOR
}

fn camp(units: &[Unit], unit: u8) -> Option<u8> {
    units
        .iter()
        .find(|other| other.id == unit)
        .map(|other| other.player)
}

impl Planner<'_> {
    pub(crate) fn construction_shots(
        &self,
        game: &Game,
        recent: &[u32; WeaponKind::COUNT],
    ) -> Vec<ShotPlan> {
        if self.stagnation >= STAGNATION_TURNS {
            return Vec::new();
        }
        PLANNED_CONSTRUCTIONS
            .into_iter()
            .filter(|&weapon| {
                self.ammo[weapon.index()] != 0 && recent[weapon.index()] == 0 && self.usable(weapon)
            })
            .filter_map(|weapon| self.construction(game, weapon))
            .filter(|plan| self.fits(plan))
            .collect()
    }

    fn construction(&self, game: &Game, weapon: WeaponKind) -> Option<ShotPlan> {
        let (facing, target, score) = match weapon.behavior() {
            Behavior::Build(kind) if !self.already_built(kind) => match kind {
                BuildingKind::Turret => {
                    let (facing, foot) = self.turret_site(game)?;
                    (facing, Some(foot), TURRET_PLAN_SCORE)
                }
                BuildingKind::Interceptor => {
                    let foot = self.shelter_site(game)?;
                    (self.shooter.facing, Some(foot), INTERCEPTOR_PLAN_SCORE)
                }
                BuildingKind::Tesla => {
                    let foot = self.tesla_site(game)?;
                    (self.shooter.facing, Some(foot), TESLA_PLAN_SCORE)
                }
                BuildingKind::Fan => return None,
            },
            Behavior::Fort
                if self.exposed_to_crossfire() && game.fort_plan(&self.shooter).allowed =>
            {
                (self.shooter.facing, None, FORT_PLAN_SCORE)
            }
            _ => return None,
        };
        let mut plan = self.shot(weapon, facing, self.shooter.aim_degrees, score);
        plan.target = target;
        Some(plan)
    }

    fn already_built(&self, kind: BuildingKind) -> bool {
        self.env.buildings.iter().any(|building| {
            building.kind == kind && camp(&self.units, building.owner) == Some(self.shooter.player)
        })
    }

    fn sites(&self, game: &Game, kind: BuildingKind) -> Vec<IVec2> {
        let world = self.env.world;
        let center = self.shooter.center();
        let columns =
            (center.x - BUILD_RANGE).max(0)..(center.x + BUILD_RANGE + 1).min(world.width());
        let top = (center.y - BUILD_RANGE).max(1);
        let bottom = (center.y + BUILD_RANGE + 1).min(world.height());
        columns
            .step_by(SITE_COLUMN_STEP)
            .filter_map(|x| {
                (top..bottom)
                    .find(|&y| world.is_blocking(x, y) && !world.is_blocking(x, y - 1))
                    .map(|y| IVec2 { x, y: y - 1 })
            })
            .filter(|&foot| game.may_build(&self.shooter, kind, foot))
            .collect()
    }

    fn turret_site(&self, game: &Game) -> Option<(Facing, IVec2)> {
        let kind = BuildingKind::Turret;
        let reach = TURRET_RANGE;
        self.sites(game, kind)
            .into_iter()
            .flat_map(|foot| {
                let site = kind.site(foot);
                let top_left = IVec2 {
                    x: site.min_x,
                    y: site.min_y,
                };
                self.enemies()
                    .filter(|enemy| enemy.exposed())
                    .filter_map(move |enemy| {
                        let at = enemy.center();
                        let facing = if at.x < foot.x {
                            Facing::Left
                        } else {
                            Facing::Right
                        };
                        let turret = Building::new(0, kind, self.shooter.id, top_left, facing);
                        let gap = distance(turret.center(), at);
                        (gap <= reach && self.env.sight_clear(turret.muzzle(), at))
                            .then_some((gap, facing, foot))
                    })
            })
            .min_by_key(|&(gap, _, _)| gap)
            .map(|(_, facing, foot)| (facing, foot))
    }

    fn tesla_site(&self, game: &Game) -> Option<IVec2> {
        let kind = BuildingKind::Tesla;
        let soaked = self
            .units
            .iter()
            .filter(|unit| unit.alive && unit.player == self.shooter.player)
            .any(|unit| {
                self.env
                    .world
                    .count_in_rect(unit.rect().expand(1), |material| {
                        material == Material::Water
                    })
                    > 0
            });
        if soaked {
            return None;
        }
        self.sites(game, kind)
            .into_iter()
            .filter_map(|foot| {
                let site = kind.site(foot);
                let center = IVec2 {
                    x: (site.min_x + site.max_x + 1) / 2,
                    y: (site.min_y + site.max_y + 1) / 2,
                };
                self.enemies()
                    .filter(|enemy| enemy.exposed() && !enemy.shielded)
                    .map(|enemy| distance(enemy.center(), center))
                    .min()
                    .filter(|&gap| gap < TESLA_RADIUS)
                    .map(|gap| (gap, foot))
            })
            .min_by_key(|&(gap, _)| gap)
            .map(|(_, foot)| foot)
    }

    fn shelter_site(&self, game: &Game) -> Option<IVec2> {
        if self.shooter.hp >= INTERCEPTOR_WOUNDED_HP {
            return None;
        }
        let center = self.shooter.center();
        self.sites(game, BuildingKind::Interceptor)
            .into_iter()
            .min_by_key(|&foot| distance(foot, center))
    }

    fn exposed_to_crossfire(&self) -> bool {
        let at = self.shooter.center();
        self.shooter.motion == Motion::Grounded
            && self
                .enemies()
                .filter(|enemy| self.env.sight_clear(enemy.center(), at))
                .count()
                >= FORT_WATCHERS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn units() -> Vec<Unit> {
        vec![
            Unit::new(0, 0, IVec2 { x: 10, y: 10 }, 100),
            Unit::new(1, 1, IVec2 { x: 200, y: 10 }, 100),
        ]
    }

    fn turret(owner: u8) -> Building {
        let top_left = IVec2 { x: 100, y: 100 };
        Building::new(0, BuildingKind::Turret, owner, top_left, Facing::Right)
    }

    fn rocket_on(at: IVec2) -> Blast {
        Blast::of(WeaponKind::Rocket, at)
    }

    #[test]
    fn a_shot_counts_a_third_of_the_damage_to_an_enemy_building() {
        let building = turret(1);
        let blast = rocket_on(building.center());
        let value = enemy_building_value(&[building], &units(), 0, &[blast]);
        assert_eq!(value, WeaponKind::Rocket.spec().damage / 3);
    }

    #[test]
    fn a_shot_counts_no_more_than_the_building_has_left() {
        let mut building = turret(1);
        building.hp = 9;
        let blast = rocket_on(building.center());
        let value = enemy_building_value(&[building], &units(), 0, &[blast, blast]);
        assert_eq!(value, 3);
    }

    #[test]
    fn a_shot_ignores_the_buildings_of_its_camp() {
        let building = turret(0);
        let blast = rocket_on(building.center());
        assert_eq!(enemy_building_value(&[building], &units(), 0, &[blast]), 0);
    }
}
