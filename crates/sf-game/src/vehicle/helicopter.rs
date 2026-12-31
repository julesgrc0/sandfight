use crate::event::GameEvent;
use crate::explosion::{ExplosionOutcome, damage_units};
use crate::game::{Game, Phase};
use crate::input::Buttons;
use crate::path::offset;
use crate::projectile::{Load, Projectile};
use crate::tuning::{
    BULLET_DAMAGE, BULLET_KNOCKBACK, BULLET_RADIUS, BULLET_SPEED, BULLET_TICKS, FLIGHT_TICKS,
    HELICOPTER_FLARE_ROWS, HELICOPTER_FLARE_SPEED, HELICOPTER_LANDING_SPEED, HELICOPTER_LEAST,
    HELICOPTER_MAX_X, HELICOPTER_MAX_Y, HELICOPTER_RATE, HELICOPTER_ROUNDS, LANDING_DAMAGE,
    SUBMARINE_RISE_TICKS,
};
use crate::unit::Facing;
use crate::vehicle::{Vehicle, VehicleKind, VehicleMotion, obstructed, supported};
use crate::weapon::WeaponKind;
use sf_core::{Fx, FxVec2, IRect, IVec2, ease_toward};
use sf_sim::{Material, SPECK_SIZE, World};

const BULLET_DRIFT_SHARE: i32 = 4;

const TAKE_OFF_BUTTONS: [Buttons; 5] = [
    Buttons::LEFT,
    Buttons::RIGHT,
    Buttons::UP,
    Buttons::DOWN,
    Buttons::FIRE,
];

fn glide_across(helicopter: &mut Vehicle, world: &World) {
    let goal = helicopter.pos.x + helicopter.vel.x;
    let column = goal.floor();
    while helicopter.pos.x.floor() != column {
        let step = (column - helicopter.pos.x.floor()).signum();
        if obstructed(world, offset(helicopter.rect(), step, 0), helicopter.kind) {
            helicopter.pos.x = Fx::from_int(helicopter.pos.x.floor());
            helicopter.vel.x = Fx::ZERO;
            return;
        }
        helicopter.pos.x += Fx::from_int(step);
    }
    helicopter.pos.x = goal;
}

fn glide_along(helicopter: &mut Vehicle, world: &World) {
    let goal = helicopter.pos.y + helicopter.vel.y;
    let row = goal.floor();
    while helicopter.pos.y.floor() != row {
        let step = (row - helicopter.pos.y.floor()).signum();
        let rect = helicopter.rect();
        let landed = step > 0 && supported(world, rect, helicopter.kind);
        if landed || obstructed(world, offset(rect, 0, step), helicopter.kind) {
            helicopter.pos.y = Fx::from_int(helicopter.pos.y.floor());
            helicopter.vel.y = Fx::ZERO;
            return;
        }
        helicopter.pos.y += Fx::from_int(step);
    }
    helicopter.pos.y = goal;
}

fn crush_foliage(world: &mut World, rect: IRect) {
    let center = IVec2 {
        x: (rect.min_x + rect.max_x) / 2,
        y: rect.min_y,
    };
    let mut crushed = false;
    for y in rect.min_y..=rect.max_y {
        for x in rect.min_x..=rect.max_x {
            if matches!(world.material(x, y), Material::Leaves | Material::Wood) {
                world.crumble(center.x, center.y, x, y);
                crushed = true;
            }
        }
    }
    if crushed {
        world.loosen_specks(rect.expand(SPECK_SIZE as i32 + 1));
    }
}

fn flare_speed(world: &World, rect: IRect) -> Fx {
    let gap = (0..HELICOPTER_FLARE_ROWS)
        .find(|&rows| supported(world, offset(rect, 0, rows), VehicleKind::Helicopter))
        .unwrap_or(HELICOPTER_FLARE_ROWS);
    let slowed = HELICOPTER_LANDING_SPEED - HELICOPTER_FLARE_SPEED;
    HELICOPTER_FLARE_SPEED + slowed * gap / HELICOPTER_FLARE_ROWS
}

fn below(rect: IRect) -> IRect {
    IRect::new(rect.min_x, rect.max_y + 1, rect.max_x, rect.max_y + 1)
}

impl Game {
    pub fn flight_ticks_left(&self) -> Option<u32> {
        self.vehicles
            .iter()
            .any(|vehicle| vehicle.motion == VehicleMotion::Flying)
            .then(|| self.phase_ticks_left())
    }

    pub(crate) fn take_off(&mut self, index: usize) {
        if self.vehicles[index].kind == VehicleKind::Submarine {
            self.dive(index);
            return;
        }
        let helicopter = &mut self.vehicles[index];
        let Some(unit) = helicopter.driver else {
            return;
        };
        let vehicle = helicopter.id;
        helicopter.motion = VehicleMotion::Flying;
        helicopter.vel = FxVec2::ZERO;
        helicopter.clock = 0;
        helicopter.rounds = HELICOPTER_ROUNDS;
        helicopter.under.clear();
        self.shot_fired = true;
        self.shots_left = 0;
        self.power = 0;
        self.charging = false;
        self.events.push(GameEvent::FlightStarted { vehicle, unit });
        self.enter(Phase::Action, FLIGHT_TICKS);
    }

    pub(crate) fn take_off_on_demand(&mut self, index: usize, buttons: Buttons) {
        let asked = TAKE_OFF_BUTTONS
            .into_iter()
            .any(|button| self.pressed(buttons, button));
        if asked
            && !self.shot_fired
            && !buttons.contains(Buttons::BACKFLIP)
            && self.vehicles[index].motion == VehicleMotion::Grounded
        {
            self.take_off(index);
        }
    }

    pub(crate) fn end_flight(&mut self, index: usize) {
        let helicopter = &mut self.vehicles[index];
        if helicopter.motion != VehicleMotion::Flying {
            return;
        }
        helicopter.motion = VehicleMotion::Landing;
        helicopter.vel = FxVec2::ZERO;
        helicopter.under.clear();
        self.events.push(GameEvent::FlightEnded {
            vehicle: helicopter.id,
        });
    }

    pub(crate) fn end_flights(&mut self) {
        for index in 0..self.vehicles.len() {
            self.end_flight(index);
        }
    }

    pub(crate) fn landing_ticks_left(&self) -> u32 {
        self.vehicles
            .iter()
            .filter(|vehicle| vehicle.motion == VehicleMotion::Landing)
            .map(|vehicle| {
                if vehicle.kind == VehicleKind::Submarine {
                    return vehicle.rect().min_y.max(0) as u32 * SUBMARINE_RISE_TICKS as u32;
                }
                let drop = self.world.height() - vehicle.rect().max_y;
                let flare = Fx::from_int(HELICOPTER_FLARE_ROWS) / HELICOPTER_FLARE_SPEED;
                (Fx::from_int(drop) / HELICOPTER_LANDING_SPEED + flare)
                    .round()
                    .max(0) as u32
            })
            .max()
            .unwrap_or(0)
    }

    pub(crate) fn fly(&mut self, index: usize, buttons: Buttons) {
        let pilot = self.vehicles[index].driver;
        if self.phase != Phase::Action || pilot.is_none() || pilot != self.active_unit {
            self.end_flight(index);
            return;
        }
        if self.pressed(buttons, Buttons::BACKFLIP) {
            self.enter_resolve();
            return;
        }
        let across = i32::from(buttons.contains(Buttons::RIGHT))
            - i32::from(buttons.contains(Buttons::LEFT));
        let along =
            i32::from(buttons.contains(Buttons::DOWN)) - i32::from(buttons.contains(Buttons::UP));
        let helicopter = &mut self.vehicles[index];
        let goal_x = HELICOPTER_MAX_X * across;
        let goal_y = HELICOPTER_MAX_Y * along;
        helicopter.vel.x = ease_toward(helicopter.vel.x, goal_x, HELICOPTER_LEAST, HELICOPTER_RATE);
        helicopter.vel.y = ease_toward(helicopter.vel.y, goal_y, HELICOPTER_LEAST, HELICOPTER_RATE);
        if across != 0 {
            helicopter.facing = if across < 0 {
                Facing::Left
            } else {
                Facing::Right
            };
        }
        glide_across(helicopter, &self.world);
        glide_along(helicopter, &self.world);
        helicopter.clock = helicopter.clock.saturating_sub(1);
        if buttons.contains(Buttons::FIRE) {
            self.fire_bullet(index);
        }
    }

    fn fire_bullet(&mut self, index: usize) {
        let helicopter = &mut self.vehicles[index];
        let Some(gunner) = helicopter.driver else {
            return;
        };
        if helicopter.clock > 0 || helicopter.rounds == 0 {
            return;
        }
        helicopter.clock = BULLET_TICKS;
        helicopter.rounds -= 1;
        let vehicle = helicopter.id;
        let pos = FxVec2::from_ints(helicopter.center().x, helicopter.rect().max_y + 1);
        let vel = FxVec2::new(helicopter.vel.x / BULLET_DRIFT_SHARE, BULLET_SPEED);
        self.projectiles.push(Projectile {
            weapon: WeaponKind::Rifle,
            owner: gunner,
            pos,
            vel,
            age: 0,
            fuse: None,
            load: Load::Bullet,
            homing: None,
            hunted: None,
        });
        self.events.push(GameEvent::VehicleFired {
            vehicle,
            unit: gunner,
        });
    }

    pub(crate) fn detonate_bullet(&mut self, at: IVec2, gunner: u8) {
        let by = Some(gunner);
        self.world.explode(at.x, at.y, BULLET_RADIUS);
        self.world.drain_events();
        let mut outcome = ExplosionOutcome::default();
        for unit in self.units.iter_mut().filter(|unit| {
            unit.id != gunner && unit.alive && unit.exposed() && unit.rect().contains(at.x, at.y)
        }) {
            let center = unit.center();
            let hit = damage_units(
                std::slice::from_mut(unit),
                center,
                BULLET_RADIUS,
                BULLET_DAMAGE,
                BULLET_KNOCKBACK,
                by,
            );
            outcome.hits.extend(hit.hits);
            outcome.kills.extend(hit.kills);
            outcome.blocked.extend(hit.blocked);
        }
        for walker in &mut self.walkers {
            if walker.body.rect().contains(at.x, at.y) {
                let center = walker.body.center();
                damage_units(
                    std::slice::from_mut(&mut walker.body),
                    center,
                    BULLET_RADIUS,
                    BULLET_DAMAGE,
                    BULLET_KNOCKBACK,
                    by,
                );
            }
        }
        self.report_explosion(at, BULLET_RADIUS, &outcome, by);
        self.strike_vehicles_but(gunner, BULLET_DAMAGE, |rect| rect.contains(at.x, at.y));
        self.strike_buildings(BULLET_DAMAGE, |rect| rect.contains(at.x, at.y));
    }

    pub(crate) fn land(&mut self, index: usize) {
        let kind = VehicleKind::Helicopter;
        let rect = self.vehicles[index].rect();
        crush_foliage(&mut self.world, rect);
        if obstructed(&self.world, rect, kind) && rect.min_y > 0 {
            self.vehicles[index].pos.y -= Fx::from_int(1);
            self.hurt_beneath(index);
            return;
        }
        let start = self.vehicles[index].pos.y;
        let speed = flare_speed(&self.world, self.vehicles[index].rect());
        let goal = (start + speed).floor();
        while self.vehicles[index].pos.y.floor() < goal && !self.touches_down(index) {
            self.vehicles[index].pos.y += Fx::from_int(1);
        }
        let settled = self.touches_down(index);
        let helicopter = &mut self.vehicles[index];
        if settled {
            helicopter.pos.y = Fx::from_int(helicopter.pos.y.floor());
            helicopter.vel = FxVec2::ZERO;
            helicopter.motion = VehicleMotion::Grounded;
        } else {
            helicopter.pos.y = start + speed;
            helicopter.vel = FxVec2::new(Fx::ZERO, speed);
        }
        self.hurt_beneath(index);
    }

    fn touches_down(&mut self, index: usize) -> bool {
        let rect = self.vehicles[index].rect();
        crush_foliage(&mut self.world, below(rect));
        supported(&self.world, rect, VehicleKind::Helicopter)
    }

    fn hurt_beneath(&mut self, index: usize) {
        let helicopter = &self.vehicles[index];
        let rect = helicopter.rect();
        let (vehicle, pilot) = (helicopter.id, helicopter.driver);
        let fresh: Vec<u8> = self
            .units
            .iter()
            .filter(|unit| unit.alive && unit.exposed() && !unit.rect().intersect(&rect).is_empty())
            .map(|unit| unit.id)
            .filter(|id| !helicopter.under.contains(id))
            .collect();
        for unit in fresh {
            self.vehicles[index].under.push(unit);
            self.squash(vehicle, pilot, unit, LANDING_DAMAGE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::TickInput;
    use crate::settings::GameSettings;
    use crate::walker::WalkerKind;

    #[test]
    fn a_bullet_hurts_a_clone() {
        let mut map = World::new(480, 270, 11);
        for y in 200..270 {
            for x in 0..480 {
                map.place(x, y, Material::Rock);
            }
        }
        let settings = GameSettings {
            units_per_player: 1,
            wind: false,
            ..GameSettings::default()
        };
        let spawns = [IVec2 { x: 200, y: 0 }, IVec2 { x: 300, y: 0 }];
        let mut game = Game::with_spawns(settings, 2, &map, 1, &spawns);
        for _ in 0..5000 {
            if game.phase == Phase::Action {
                break;
            }
            game.step(&TickInput::default());
        }
        let owner = game.active_unit.expect("active unit");
        game.spawn_walker(usize::from(owner), WalkerKind::Clone);
        for _ in 0..30 {
            game.step(&TickInput::default());
        }
        let clone = &game.walkers[0].body;
        let (hp, center, top) = (clone.hp, clone.center(), clone.rect().min_y);
        game.projectiles.push(Projectile {
            weapon: WeaponKind::Rifle,
            owner: 1 - owner,
            pos: FxVec2::from_ints(center.x, top - 3),
            vel: FxVec2::new(Fx::ZERO, BULLET_SPEED),
            age: 0,
            fuse: None,
            load: Load::Bullet,
            homing: None,
            hunted: None,
        });
        game.step(&TickInput::default());
        assert!(game.projectiles.is_empty());
        assert_eq!(game.walkers[0].body.hp, hp - BULLET_DAMAGE);
    }
}
