use super::{Building, BuildingKind};
use crate::event::GameEvent;
use crate::game::Game;
use crate::projectile::{Projectile, kit_ball};
use crate::tuning::{BUILD_LIFT_MAX, BUILD_RANGE, MAX_BUILDINGS};
use crate::unit::{Facing, Unit};
use crate::vehicle::Vehicle;
use serde::{Deserialize, Serialize};
use sf_core::{IRect, IVec2};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kit {
    Stairs(Facing),
    Building(BuildingKind, Facing),
}

impl Game {
    pub fn may_build(&self, builder: &Unit, kind: BuildingKind, target: IVec2) -> bool {
        let from = builder.center();
        let (dx, dy) = (target.x - from.x, target.y - from.y);
        i64::from(dx).pow(2) + i64::from(dy).pow(2) <= i64::from(BUILD_RANGE).pow(2)
            && self.site_free(kind.site(target))
    }

    fn site_free(&self, site: IRect) -> bool {
        let taken = |other: IRect| !other.intersect(&site).is_empty();
        self.buildings.len() < MAX_BUILDINGS
            && site.intersect(&self.world.bounds()) == site
            && !self.world.rect_blocked(site)
            && !self.occupants(None).any(taken)
    }

    pub(crate) fn occupants(&self, except: Option<u8>) -> impl Iterator<Item = IRect> + '_ {
        self.units
            .iter()
            .filter(move |unit| Some(unit.id) != except)
            .chain(self.walkers.iter().map(|walker| &walker.body))
            .filter(|unit| unit.alive && unit.exposed())
            .map(Unit::rect)
            .chain(self.vehicles.iter().map(Vehicle::rect))
            .chain(self.crates.iter().map(|supply| supply.rect()))
            .chain(self.buildings.iter().map(Building::rect))
    }

    pub(crate) fn throw_building(&mut self, index: usize, target: IVec2, kind: BuildingKind) {
        let builder = &self.units[index];
        if !self.may_build(builder, kind, target) {
            self.events
                .push(GameEvent::BuildRefused { unit: builder.id });
            return;
        }
        let ball: Projectile = kit_ball(
            builder.id,
            builder.center(),
            target,
            self.selected_weapon,
            Kit::Building(kind, builder.facing),
        );
        self.projectiles.push(ball);
        self.finish_shot(index, self.selected_weapon);
    }

    pub(crate) fn raise_kit(&mut self, owner: u8, foot: IVec2, kit: Kit) {
        let Kit::Building(kind, facing) = kit else {
            return;
        };
        let spot = (0..=BUILD_LIFT_MAX)
            .map(|lift| IVec2 {
                x: foot.x,
                y: foot.y - lift,
            })
            .find(|&spot| self.site_free(kind.site(spot)));
        let placed = spot.and_then(|spot| {
            let site = kind.site(spot);
            let top_left = IVec2 {
                x: site.min_x,
                y: site.min_y,
            };
            let id = self.add_building(kind, owner, top_left, facing)?;
            Some((id, spot))
        });
        match placed {
            Some((id, spot)) => self.events.push(GameEvent::BuildingPlaced {
                id,
                x: spot.x,
                y: spot.y,
            }),
            None => {
                let at = kind.site(foot);
                self.events.push(GameEvent::BuildingDestroyed {
                    x: (at.min_x + at.max_x) / 2,
                    y: (at.min_y + at.max_y) / 2,
                    kind,
                });
            }
        }
    }
}
