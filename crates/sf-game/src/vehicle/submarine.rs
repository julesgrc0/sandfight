use crate::event::GameEvent;
use crate::game::{Game, Phase};
use crate::input::Buttons;
use crate::path::offset;
use crate::projectile::{Load, Projectile};
use crate::tuning::{
    SUBMARINE_DIVE_TICKS, SUBMARINE_DRAFT, SUBMARINE_FUSE_TICKS, SUBMARINE_LEAST, SUBMARINE_MAX_X,
    SUBMARINE_MAX_Y, SUBMARINE_RATE, SUBMARINE_RISE_TICKS, SUBMARINE_SHORE_CLIMB,
    SUBMARINE_SHORE_REACH, SUBMARINE_WATERLINE, SUBMARINE_WIDTH, UNIT_HEIGHT, UNIT_WIDTH,
};
use crate::unit::Facing;
use crate::vehicle::{Vehicle, VehicleKind, VehicleMotion, afloat, bobs_up, hull_row, scalding};
use crate::weapon::WeaponKind;
use sf_core::{Fx, FxVec2, IRect, IVec2, ease_toward};
use sf_sim::{Material, MaterialKind, World};

#[derive(Copy, Clone, Default)]
struct Column {
    deep: bool,
    shore: bool,
}

fn survey(world: &World, x: i32) -> Column {
    let surface = (0..world.height()).find(|&y| {
        !matches!(
            world.material(x, y).kind(),
            MaterialKind::Empty | MaterialKind::Gas | MaterialKind::Fire
        )
    });
    let Some(surface) = surface else {
        return Column::default();
    };
    Column {
        deep: surface + SUBMARINE_DRAFT <= world.height()
            && (surface..surface + SUBMARINE_DRAFT)
                .all(|y| world.material(x, y) == Material::Water),
        shore: matches!(
            world.material(x, surface).kind(),
            MaterialKind::Static | MaterialKind::Powder
        ),
    }
}

pub(crate) fn berths(world: &World) -> Vec<i32> {
    let columns: Vec<Column> = (0..world.width()).map(|x| survey(world, x)).collect();
    let open: Vec<i32> = (0..=world.width() - SUBMARINE_WIDTH)
        .filter(|&x| {
            columns[x as usize..(x + SUBMARINE_WIDTH) as usize]
                .iter()
                .all(|column| column.deep)
        })
        .collect();
    let dry = |from: i32, to: i32| {
        (from.max(0)..to.min(world.width())).any(|x| columns[x as usize].shore)
    };
    let near: Vec<i32> = open
        .iter()
        .copied()
        .filter(|&x| {
            let end = x + SUBMARINE_WIDTH;
            dry(x - SUBMARINE_SHORE_REACH, x) || dry(end, end + SUBMARINE_SHORE_REACH)
        })
        .collect();
    if near.is_empty() { open } else { near }
}

pub(crate) fn shore_spot(world: &World, hull: IRect) -> Option<IVec2> {
    let top = hull.min_y - UNIT_HEIGHT - SUBMARINE_SHORE_CLIMB;
    let bottom = hull.max_y - UNIT_HEIGHT + 1;
    (1..=SUBMARINE_SHORE_REACH)
        .flat_map(|gap| [hull.min_x - UNIT_WIDTH - gap, hull.max_x + 1 + gap])
        .find_map(|x| {
            (top..=bottom)
                .map(|y| IRect::from_pos_size(x, y, UNIT_WIDTH, UNIT_HEIGHT))
                .find(|&room| dry_footing(world, room))
                .map(|room| IVec2 {
                    x: room.min_x,
                    y: room.min_y,
                })
        })
}

fn dry_footing(world: &World, room: IRect) -> bool {
    let beneath = IRect::new(room.min_x, room.max_y + 1, room.max_x, room.max_y + 1);
    !world.rect_blocked(room)
        && !scalding(world, room)
        && world.rect_blocked(beneath)
        && world.count_in_rect(room, |material| material.kind() == MaterialKind::Liquid) == 0
}

pub(crate) fn submerged(world: &World, hull: IRect) -> bool {
    let wet = (hull.min_y..=hull.max_y)
        .filter(|&row| afloat(world, hull_row(hull, row)))
        .count();
    wet >= SUBMARINE_WATERLINE as usize
}

fn navigable(world: &World, hull: IRect) -> bool {
    !world.rect_blocked(hull) && submerged(world, hull)
}

fn glide(
    world: &World,
    hull: impl Fn(Fx) -> IRect,
    from: Fx,
    speed: Fx,
    (across, down): (i32, i32),
) -> Option<Fx> {
    let goal = from + speed;
    let mut at = from;
    while at.floor() != goal.floor() {
        let step = (goal.floor() - at.floor()).signum();
        if !navigable(world, offset(hull(at), across * step, down * step)) {
            return None;
        }
        at += Fx::from_int(step);
    }
    Some(goal)
}

impl Game {
    pub(crate) fn missile_under_way(&self, vehicle: u8) -> bool {
        self.projectiles
            .iter()
            .any(|projectile| projectile.load == Load::Cruise(vehicle))
    }

    pub fn dive_in_hand(&self) -> Option<&Vehicle> {
        let vehicle = self.vehicle_of(self.active_unit?)?;
        (self.phase == Phase::Action
            && vehicle.kind == VehicleKind::Submarine
            && vehicle.motion == VehicleMotion::Flying)
            .then_some(vehicle)
    }

    pub fn submarine_afloat(&self, vehicle: &Vehicle) -> bool {
        submerged(&self.world, vehicle.rect())
    }

    pub(crate) fn dive(&mut self, index: usize) {
        let submarine = &mut self.vehicles[index];
        let Some(unit) = submarine.driver else {
            return;
        };
        if !submerged(&self.world, submarine.rect()) {
            return;
        }
        let vehicle = submarine.id;
        submarine.motion = VehicleMotion::Flying;
        submarine.vel = FxVec2::ZERO;
        self.shot_fired = true;
        self.shots_left = 0;
        self.power = 0;
        self.charging = false;
        self.events.push(GameEvent::FlightStarted { vehicle, unit });
        self.enter(Phase::Action, SUBMARINE_DIVE_TICKS);
    }

    pub(crate) fn steer_submarine(&mut self, index: usize, buttons: Buttons) {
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
        let submarine = &mut self.vehicles[index];
        if !submerged(&self.world, submarine.rect()) {
            if !self.world.rect_blocked(offset(submarine.rect(), 0, 1)) {
                submarine.pos.y += Fx::from_int(1);
            }
            submarine.vel = FxVec2::ZERO;
            return;
        }
        let goal_x = SUBMARINE_MAX_X * across;
        let goal_y = SUBMARINE_MAX_Y * along;
        submarine.vel.x = ease_toward(submarine.vel.x, goal_x, SUBMARINE_LEAST, SUBMARINE_RATE);
        submarine.vel.y = ease_toward(submarine.vel.y, goal_y, SUBMARINE_LEAST, SUBMARINE_RATE);
        if across != 0 {
            submarine.facing = if across < 0 {
                Facing::Left
            } else {
                Facing::Right
            };
        }
        drift(submarine, &self.world);
        if self.pressed(buttons, Buttons::FIRE) {
            self.launch_missile(index);
        }
    }

    fn launch_missile(&mut self, index: usize) {
        let submarine = &self.vehicles[index];
        let (Some(owner), Some(target)) = (submarine.driver, self.target) else {
            return;
        };
        let vehicle = submarine.id;
        if submarine.rounds == 0 || self.missile_under_way(vehicle) {
            return;
        }
        let pos = FxVec2::from_ints(submarine.center().x, submarine.rect().min_y - 1);
        self.vehicles[index].rounds -= 1;
        self.projectiles.push(Projectile {
            weapon: WeaponKind::HomingMissile,
            owner,
            pos,
            vel: FxVec2::new(Fx::ZERO, Fx::from_int(-1)),
            age: 0,
            fuse: None,
            load: Load::Cruise(vehicle),
            homing: Some(target),
            hunted: None,
        });
        self.events.push(GameEvent::VehicleFired {
            vehicle,
            unit: owner,
        });
    }

    pub(crate) fn surface_submarine(&mut self, index: usize) {
        let submarine = &mut self.vehicles[index];
        if bobs_up(&self.world, submarine.rect(), VehicleKind::Submarine) {
            if self.tick.is_multiple_of(SUBMARINE_RISE_TICKS) {
                submarine.pos.y -= Fx::from_int(1);
            }
            submarine.vel = FxVec2::ZERO;
            return;
        }
        let rect = submarine.rect();
        submarine.pos = FxVec2::from_ints(rect.min_x, rect.min_y);
        submarine.vel = FxVec2::ZERO;
        submarine.motion = VehicleMotion::Grounded;
    }

    pub(crate) fn burn_fuses(&mut self) {
        for index in 0..self.vehicles.len() {
            let vehicle = &self.vehicles[index];
            if vehicle.kind != VehicleKind::Submarine {
                continue;
            }
            let id = vehicle.id;
            if vehicle.clock > 0 {
                let submarine = &mut self.vehicles[index];
                submarine.clock -= 1;
                if submarine.clock == 0 {
                    submarine.hp = 0;
                }
            } else if vehicle.rounds == 0 && !self.missile_under_way(id) {
                self.vehicles[index].clock = SUBMARINE_FUSE_TICKS;
                self.events
                    .push(GameEvent::SelfDestructArmed { vehicle: id });
            }
        }
    }

    pub(crate) fn scuttled(&self, vehicle: &Vehicle) -> bool {
        vehicle.kind == VehicleKind::Submarine
            && vehicle.clock == 0
            && vehicle.rounds == 0
            && !self.missile_under_way(vehicle.id)
    }
}

fn drift(submarine: &mut Vehicle, world: &World) {
    let (width, height) = submarine.kind.size();
    let cell = submarine.pos.floor();
    let along_row = |x: Fx| IRect::from_pos_size(x.floor(), cell.y, width, height);
    match glide(world, along_row, submarine.pos.x, submarine.vel.x, (1, 0)) {
        Some(x) => submarine.pos.x = x,
        None => {
            submarine.pos.x = Fx::from_int(submarine.pos.x.floor());
            submarine.vel.x = Fx::ZERO;
        }
    }
    let column = submarine.pos.floor().x;
    let along_column = |y: Fx| IRect::from_pos_size(column, y.floor(), width, height);
    match glide(
        world,
        along_column,
        submarine.pos.y,
        submarine.vel.y,
        (0, 1),
    ) {
        Some(y) => submarine.pos.y = y,
        None => {
            submarine.pos.y = Fx::from_int(submarine.pos.y.floor());
            submarine.vel.y = Fx::ZERO;
        }
    }
}
