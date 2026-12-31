use crate::event::GameEvent;
use crate::game::{Game, Phase};
use crate::input::Buttons;
use crate::path::offset;
use crate::projectile::{Load, Projectile};
use crate::settings::GameSettings;
use crate::tuning::{
    BORER_LEAST, BORER_RATE, BORER_SPEED, CLIMB_KEEPS, CRUSH_DAMAGE, CRUSH_TICKS,
    PRECISE_AIM_TICKS, SHELL_DAMAGE, SHELL_FIRE_RADIUS, SHELL_KNOCKBACK, SHELL_RADIUS, SHELL_SPEED,
    SLOPE_DROP, SLOPE_PUSH, SLOPE_TOP, TANK_AIM_MAX, TANK_AIM_MIN, TANK_COARSE_TENTHS,
    TANK_FINE_TICKS, TANK_LEAST, TANK_RATE, TANK_SPEED, TANK_STEP_UP, TANK_SWING_TICKS,
    TRACK_DEPTH, TRACK_SHADES,
};
use crate::unit::Facing;
use crate::vehicle::{Vehicle, VehicleKind, VehicleMotion, flooded, obstructed, supported};
use crate::weapon::WeaponKind;
use sf_core::{Fx, FxVec2, IRect, IVec2, ease_toward};
use sf_sim::{Cell, Material, World};

fn climb(world: &World, rect: IRect, direction: i32, kind: VehicleKind) -> Option<IVec2> {
    (0..=TANK_STEP_UP)
        .map(|rise| IVec2 {
            x: rect.min_x + direction,
            y: rect.min_y - rise,
        })
        .find(|cell| {
            let room = IRect::from_pos_size(cell.x, cell.y, rect.width(), rect.height());
            !obstructed(world, room, kind)
        })
}

fn mark_tracks(world: &mut World, rect: IRect) {
    for x in rect.min_x..=rect.max_x {
        let surface = (1..=TRACK_DEPTH)
            .map(|depth| rect.max_y + depth)
            .find(|&y| !matches!(world.material(x, y), Material::Empty | Material::Leaves));
        let Some(y) = surface else {
            continue;
        };
        let cell = world.get(x, y);
        let mat = match cell.mat {
            Material::Grass => Material::Dirt,
            Material::Snow | Material::Sand | Material::Dirt => cell.mat,
            _ => continue,
        };
        let shade = TRACK_SHADES[x.rem_euclid(TRACK_SHADES.len() as i32) as usize];
        world.set(x, y, Cell { mat, shade, ..cell });
    }
}

pub(crate) fn barrel_step(held: u8) -> i32 {
    if held < TANK_FINE_TICKS {
        return 1;
    }
    let swung = i32::from(held - TANK_FINE_TICKS) + 1;
    (1 + (TANK_COARSE_TENTHS - 1) * swung / i32::from(TANK_SWING_TICKS)).min(TANK_COARSE_TENTHS)
}

struct Gait {
    top: Fx,
    least: Fx,
    rate: Fx,
}

impl Gait {
    fn of(kind: VehicleKind) -> Gait {
        if kind == VehicleKind::Borer {
            Gait {
                top: BORER_SPEED,
                least: BORER_LEAST,
                rate: BORER_RATE,
            }
        } else {
            Gait {
                top: TANK_SPEED,
                least: TANK_LEAST,
                rate: TANK_RATE,
            }
        }
    }
}

fn lowered(world: &World, rect: IRect, kind: VehicleKind) -> Option<i32> {
    if supported(world, rect, kind) {
        return None;
    }
    (1..=SLOPE_DROP).find(|&drop| {
        let below = offset(rect, 0, drop);
        !obstructed(world, below, kind) && supported(world, below, kind)
    })
}

fn centred(x: Fx) -> Fx {
    Fx::from_int(x.floor()) + Fx::HALF
}

pub(crate) fn shell(tank: &Vehicle, gunner: u8) -> Projectile {
    let muzzle = tank.muzzle();
    Projectile {
        weapon: WeaponKind::Rocket,
        owner: gunner,
        pos: FxVec2::from_ints(muzzle.x, muzzle.y),
        vel: tank.aim_direction().scale(SHELL_SPEED),
        age: 0,
        fuse: None,
        load: Load::Shell,
        homing: None,
        hunted: None,
    }
}

impl Game {
    pub(crate) fn run_vehicle_input(&mut self, unit: usize, buttons: Buttons) {
        let gunner = self.units[unit].id;
        let Some(index) = self
            .vehicles
            .iter()
            .position(|vehicle| vehicle.driver == Some(gunner))
        else {
            return;
        };
        match self.vehicles[index].kind {
            VehicleKind::Tank => {}
            VehicleKind::Helicopter | VehicleKind::Submarine => {
                self.take_off_on_demand(index, buttons);
                return;
            }
            VehicleKind::Borer => {
                self.start_boring_on_demand(index, buttons);
                return;
            }
        }
        self.aim_barrel(index, buttons);
        if self.pressed(buttons, Buttons::FIRE) && !self.shot_fired {
            self.fire_shell(index, gunner);
        }
    }

    fn aim_barrel(&mut self, index: usize, buttons: Buttons) {
        let delta =
            i32::from(buttons.contains(Buttons::UP)) - i32::from(buttons.contains(Buttons::DOWN));
        let precise = buttons.contains(Buttons::PRECISE);
        let same = match delta {
            1 => self.previous_buttons.contains(Buttons::UP),
            -1 => self.previous_buttons.contains(Buttons::DOWN),
            _ => false,
        };
        let paced = !precise || self.phase_elapsed.is_multiple_of(PRECISE_AIM_TICKS);
        let tank = &mut self.vehicles[index];
        if !same || precise {
            tank.aim_held = 0;
        }
        if delta == 0 || !paced {
            return;
        }
        let step = barrel_step(tank.aim_held);
        if !precise {
            tank.aim_held = tank
                .aim_held
                .saturating_add(1)
                .min(TANK_FINE_TICKS + TANK_SWING_TICKS);
        }
        tank.aim_tenths =
            (tank.aim_tenths + delta * step).clamp(TANK_AIM_MIN * 10, TANK_AIM_MAX * 10);
    }

    fn fire_shell(&mut self, index: usize, gunner: u8) {
        let tank = &self.vehicles[index];
        let vehicle = tank.id;
        self.projectiles.push(shell(tank, gunner));
        self.events.push(GameEvent::VehicleFired {
            vehicle,
            unit: gunner,
        });
        self.shot_fired = true;
        self.shots_left = 0;
        self.power = 0;
        self.charging = false;
        let limit = GameSettings::ticks(self.settings.retreat_seconds);
        self.enter(Phase::Retreat, limit);
    }

    pub(crate) fn detonate_shell(&mut self, at: IVec2, by: Option<u8>) {
        self.explode_at(at, SHELL_RADIUS, SHELL_DAMAGE, SHELL_KNOCKBACK, by);
        self.world
            .spawn_blob(at.x, at.y, SHELL_FIRE_RADIUS, Material::Fire);
    }

    pub(crate) fn run_over(&mut self, index: usize, rolled: bool) {
        let tank = &self.vehicles[index];
        let rect = tank.rect();
        let (vehicle, driver) = (tank.id, tank.driver);
        let beneath: Vec<u8> = self
            .units
            .iter()
            .filter(|unit| unit.alive && unit.exposed() && !unit.rect().intersect(&rect).is_empty())
            .map(|unit| unit.id)
            .collect();
        let before = std::mem::replace(&mut self.vehicles[index].under, beneath);
        if !rolled {
            return;
        }
        let fresh: Vec<u8> = self.vehicles[index]
            .under
            .iter()
            .copied()
            .filter(|id| !before.contains(id))
            .collect();
        for unit in fresh {
            self.crush(vehicle, driver, unit);
        }
    }

    fn crush(&mut self, vehicle: u8, by: Option<u8>, unit: u8) {
        self.squash(vehicle, by, unit, CRUSH_DAMAGE);
        if self.phase == Phase::Action {
            self.shot_fired = true;
            self.shots_left = 0;
            self.power = 0;
            self.charging = false;
            self.enter(Phase::Retreat, CRUSH_TICKS);
        }
    }

    pub(crate) fn drive_tank(&mut self, index: usize, buttons: Buttons) {
        let direction = i32::from(buttons.contains(Buttons::RIGHT))
            - i32::from(buttons.contains(Buttons::LEFT));
        let tank = &mut self.vehicles[index];
        let moving = tank.vel.x.signum();
        if direction != 0 && moving * direction >= 0 {
            tank.facing = if direction < 0 {
                Facing::Left
            } else {
                Facing::Right
            };
        }
        let rect = tank.rect();
        if tank.motion != VehicleMotion::Grounded {
            return;
        }
        if flooded(&self.world, rect) {
            tank.vel.x = Fx::ZERO;
            return;
        }
        let gait = Gait::of(tank.kind);
        if direction != 0 && tank.kind == VehicleKind::Borer {
            tank.aim_tenths = 0;
        }
        let goal = if moving * direction < 0 {
            Fx::ZERO
        } else {
            gait.top * direction
        };
        if moving == 0 {
            if direction == 0 {
                return;
            }
            tank.pos.x = centred(tank.pos.x);
        }
        tank.vel.x = ease_toward(tank.vel.x, goal, gait.least, gait.rate);
        if tank.vel.x == Fx::ZERO {
            tank.pos.x = centred(tank.pos.x);
            return;
        }
        self.roll(index, direction != 0);
    }

    fn roll(&mut self, index: usize, driven: bool) {
        let tank = &mut self.vehicles[index];
        let rect = tank.rect();
        let kind = tank.kind;
        let next = tank.pos.x + tank.vel.x;
        let step = next.floor() - rect.min_x;
        if step == 0 {
            tank.pos.x = next;
            return;
        }
        let Some(cell) = climb(&self.world, rect, step, kind) else {
            tank.vel.x = Fx::ZERO;
            tank.pos.x = centred(tank.pos.x);
            if kind == VehicleKind::Tank {
                self.topple(rect, step);
            }
            return;
        };
        tank.pos = FxVec2::new(next, Fx::from_int(cell.y));
        for _ in cell.y..rect.min_y {
            tank.vel.x *= CLIMB_KEEPS;
        }
        if let Some(drop) = lowered(&self.world, tank.rect(), kind) {
            tank.pos.y += Fx::from_int(drop);
            if driven {
                let top = Gait::of(kind).top;
                let pushed = tank.vel.x.abs() + top * SLOPE_PUSH * drop;
                tank.vel.x = pushed.min(top * SLOPE_TOP).max(tank.vel.x.abs()) * step;
            }
        }
        let moved = tank.rect();
        mark_tracks(&mut self.world, moved);
    }
}
