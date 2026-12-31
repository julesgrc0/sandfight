use crate::drill::{ahead, bites, drill_step, holds, sides, steering, strip, tunnel};
use crate::event::GameEvent;
use crate::game::{Game, Phase};
use crate::input::Buttons;
use crate::tuning::{
    BORE_BITES, BORE_CLOCK, BORE_DAMAGE, BORE_DAMAGE_TICKS, BORE_KNOCKBACK, BORE_LIFT, BORE_REACH,
    BORE_TICKS, BORER_LEAST, BORER_RATE, BORER_SPEED, VERTICAL_DEGREES,
};
use crate::unit::Facing;
use crate::vehicle::{Vehicle, VehicleKind, VehicleMotion, flooded, supported};
use sf_core::{Fx, FxVec2, IRect, ease_toward};

pub(crate) const BORE_PITCH: i32 = VERTICAL_DEGREES * 5;

fn heading(borer: &Vehicle, buttons: Buttons) -> (i32, i32) {
    match steering(buttons) {
        (0, 0) => match borer.facing {
            Facing::Left => (-1, 0),
            Facing::Right => (1, 0),
        },
        pointed => pointed,
    }
}

fn point_head(borer: &mut Vehicle, (dx, dy): (i32, i32)) {
    match dx.signum() {
        -1 => borer.facing = Facing::Left,
        1 => borer.facing = Facing::Right,
        _ => {}
    }
    let pitch = if dx == 0 { BORE_PITCH * 2 } else { BORE_PITCH };
    borer.aim_tenths = -dy * pitch;
}

impl Vehicle {
    pub fn boring(&self) -> bool {
        self.kind == VehicleKind::Borer && self.aim_held != 0
    }
}

impl Game {
    fn at_work(&self, borer: &Vehicle) -> bool {
        borer.kind == VehicleKind::Borer
            && self.phase == Phase::Action
            && self.shot_fired
            && borer.driver.is_some()
            && borer.driver == self.active_unit
    }

    pub fn boring_under_way(&self) -> bool {
        self.vehicles.iter().any(|vehicle| self.at_work(vehicle))
    }

    pub(crate) fn boring_held(&self, index: usize, buttons: Buttons) -> bool {
        let borer = &self.vehicles[index];
        self.at_work(borer)
            && buttons.contains(Buttons::FIRE)
            && !flooded(&self.world, borer.rect())
    }

    pub(crate) fn start_boring_on_demand(&mut self, index: usize, buttons: Buttons) {
        let borer = &self.vehicles[index];
        let Some(unit) = borer.driver else {
            return;
        };
        if !self.pressed(buttons, Buttons::FIRE)
            || self.shot_fired
            || borer.motion != VehicleMotion::Grounded
            || flooded(&self.world, borer.rect())
        {
            return;
        }
        let borer = &mut self.vehicles[index];
        let vehicle = borer.id;
        borer.clock = 0;
        borer.rounds = BORE_BITES;
        self.shot_fired = true;
        self.shots_left = 0;
        self.power = 0;
        self.charging = false;
        self.events.push(GameEvent::BoringStarted { vehicle, unit });
        self.enter(Phase::Action, BORE_TICKS);
    }

    pub(crate) fn bore(&mut self, index: usize, buttons: Buttons) {
        let heading = heading(&self.vehicles[index], buttons);
        let borer = &mut self.vehicles[index];
        point_head(borer, heading);
        borer.aim_held = 1;
        let rect = borer.rect();
        self.dig(rect);
        let held = supported(&self.world, rect, VehicleKind::Borer)
            || holds(&self.world, rect)
            || bites(&self.world, rect, heading);
        let borer = &mut self.vehicles[index];
        if !held {
            borer.fall(&self.world);
            return;
        }
        if borer.motion != VehicleMotion::Grounded {
            borer.vel = FxVec2::ZERO;
        }
        borer.motion = VehicleMotion::Grounded;
        borer.vel.x = ease_toward(borer.vel.x.abs(), BORER_SPEED, BORER_LEAST, BORER_RATE);
        borer.vel.y += borer.vel.x;
        borer.clock = (borer.clock + 1) % BORE_CLOCK;
        let clock = borer.clock;
        if borer.vel.y >= Fx::ONE {
            borer.vel.y -= Fx::ONE;
            self.advance_borer(index, heading);
        }
        if clock.is_multiple_of(BORE_DAMAGE_TICKS) {
            self.bite(index, heading);
        }
    }

    fn advance_borer(&mut self, index: usize, heading: (i32, i32)) {
        let rect = self.vehicles[index].rect();
        let Some((step, target)) = drill_step(&self.world, rect, heading) else {
            return;
        };
        let dug = self.dig(tunnel(target, step));
        self.vehicles[index].pos = FxVec2::from_ints(target.min_x, target.min_y);
        if let Some(unit) = self.vehicles[index].driver.filter(|_| dug) {
            self.report_drilled(unit, target, step);
        }
    }

    fn bite(&mut self, index: usize, heading: (i32, i32)) {
        let borer = &self.vehicles[index];
        if borer.rounds == 0 {
            return;
        }
        let (vehicle, driver, rect) = (borer.id, borer.driver, borer.rect());
        let reach: Vec<IRect> = sides(heading)
            .map(|side| strip(rect, side, BORE_REACH))
            .collect();
        let within = |other: IRect| reach.iter().any(|zone| !zone.intersect(&other).is_empty());
        let push = FxVec2::new(BORE_KNOCKBACK * heading.0, -BORE_LIFT);
        let mut touched = false;
        for target in 0..self.units.len() {
            let unit = &self.units[target];
            if Some(unit.id) == driver || !unit.alive || !unit.exposed() || !within(unit.rect()) {
                continue;
            }
            touched = true;
            if self.strike(target, BORE_DAMAGE, driver) {
                self.units[target].knock(push);
            }
        }
        for walker in &mut self.walkers {
            let body = &mut walker.body;
            if body.alive && within(body.rect()) {
                touched = true;
                body.apply_damage(BORE_DAMAGE);
                body.knock(push);
            }
        }
        for other in 0..self.vehicles.len() {
            if other != index && within(self.vehicles[other].rect()) {
                touched = true;
                self.damage_vehicle(other, BORE_DAMAGE);
            }
        }
        if self
            .buildings
            .iter()
            .any(|building| within(building.rect()))
        {
            touched = true;
            self.strike_buildings(BORE_DAMAGE, within);
        }
        if touched {
            self.vehicles[index].rounds -= 1;
            let at = ahead(rect, heading);
            self.events.push(GameEvent::BoreBit {
                vehicle,
                x: at.x,
                y: at.y,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building::BuildingKind;
    use crate::input::TickInput;
    use crate::settings::GameSettings;
    use crate::walker::WalkerKind;
    use sf_core::IVec2;
    use sf_sim::{Material, World};

    fn manned() -> Game {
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
        let spawns = [IVec2 { x: 200, y: 0 }, IVec2 { x: 420, y: 0 }];
        let mut game = Game::with_spawns(settings, 2, &map, 1, &spawns);
        for _ in 0..5000 {
            if game.phase == Phase::Action {
                break;
            }
            game.step(&TickInput::default());
        }
        game.spawn_vehicle(VehicleKind::Borer, IVec2 { x: 206, y: 187 });
        game.units[0].motion = crate::unit::Motion::Driving;
        game.vehicles[0].driver = Some(0);
        game.vehicles[0].motion = VehicleMotion::Grounded;
        game.active_unit = Some(0);
        game.vehicles[0].rounds = BORE_BITES;
        game
    }

    #[test]
    fn a_bite_hurts_a_building_and_a_clone() {
        let mut game = manned();
        game.spawn_walker(0, WalkerKind::Clone);
        let clone = &mut game.walkers[0].body;
        clone.pos = FxVec2::from_ints(229, 191);
        let hp = clone.hp;
        game.add_building(
            BuildingKind::Turret,
            1,
            IVec2 { x: 229, y: 188 },
            Facing::Left,
        );
        let built = game.buildings[0].hp;
        game.bite(0, (1, 0));
        assert_eq!(game.walkers[0].body.hp, hp - BORE_DAMAGE);
        assert_eq!(game.buildings[0].hp, built - BORE_DAMAGE);
        assert_eq!(game.vehicles[0].rounds, BORE_BITES - 1);
    }
}
