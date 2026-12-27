use crate::tuning::{EXPLOSION_FALLOFF_MARGIN, MIN_KNOCKBACK_LIFT};
use crate::unit::Unit;
use sf_core::{Fx, FxVec2, IVec2};
use sf_sim::World;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExplosionOutcome {
    pub cells_removed: u32,
    pub hits: Vec<(u8, i32)>,
    pub kills: Vec<u8>,
    pub blocked: Vec<u8>,
}

pub(crate) fn falloff(distance: Fx, radius: i32, damage: i32) -> Option<(Fx, i32)> {
    let influence = Fx::from_int(radius.saturating_add(EXPLOSION_FALLOFF_MARGIN));
    if distance >= influence {
        return None;
    }
    let factor = (influence - distance) / influence;
    Some((factor, (Fx::from_int(damage) * factor).round()))
}

pub fn damage_units(
    units: &mut [Unit],
    at: IVec2,
    radius: i32,
    damage: i32,
    knockback: Fx,
    by: Option<u8>,
) -> ExplosionOutcome {
    let mut outcome = ExplosionOutcome::default();
    for unit in units.iter_mut().filter(|unit| unit.alive && unit.exposed()) {
        let center = unit.center();
        let offset = FxVec2::from_ints(center.x - at.x, center.y - at.y);
        let distance = offset.length();
        let Some((factor, dealt)) = falloff(distance, radius, damage) else {
            continue;
        };
        if unit.shielded {
            if dealt > 0 || knockback > Fx::ZERO {
                outcome.blocked.push(unit.id);
            }
            continue;
        }
        unit.last_attacker = by.or(unit.last_attacker);
        if dealt > 0 {
            unit.apply_damage(dealt);
            outcome.hits.push((unit.id, dealt));
            if !unit.alive {
                outcome.kills.push(unit.id);
            }
        }
        if knockback > Fx::ZERO {
            unit.knock(knockback_velocity(offset, distance, knockback, factor));
        }
    }
    outcome
}

fn knockback_velocity(offset: FxVec2, distance: Fx, knockback: Fx, factor: Fx) -> FxVec2 {
    let lift = -(MIN_KNOCKBACK_LIFT * factor);
    if distance == Fx::ZERO {
        return FxVec2::new(Fx::ZERO, lift.min(-(knockback * factor)));
    }
    let push = offset.normalized().scale(knockback * factor);
    FxVec2::new(push.x, push.y.min(lift))
}

pub fn apply_explosion(
    world: &mut World,
    units: &mut [Unit],
    at: IVec2,
    radius: i32,
    damage: i32,
    knockback: Fx,
    by: Option<u8>,
) -> ExplosionOutcome {
    let removed = if radius > 0 {
        world.explode(at.x, at.y, radius).removed
    } else {
        0
    };
    let mut outcome = damage_units(units, at, radius, damage, knockback, by);
    outcome.cells_removed = removed;
    outcome
}
