use crate::path::line_walk;
use crate::tuning::{
    ACID_DAMAGE, AIR_JUMP, AIR_JUMPS, BURIED_NUDGE, BURIED_RISE_TICKS, BURN_DAMAGE, BURN_TICKS,
    CLIMB_RELEASE_JUMP, CLIMB_TICKS_PER_CELL, DROWN_DAMAGE, ESCAPE_HOP, ESCAPE_HOP_TICKS,
    ESCAPE_RADIUS, FALL_DAMAGE_PER_SPEED, FIRE_DAMAGE, GRAVITY, HAZARD_INTERVAL_TICKS, JUMP_BACK,
    JUMP_FORWARD, LAVA_DAMAGE, LAVA_LAKE_CELLS, LAVA_POOL_DAMAGE, LAVA_SPLASH_CELLS,
    LAVA_SPLASH_DAMAGE, LIQUID_FALL_SPEED, LIQUID_RISE_SPEED, LIQUID_WALK_TICKS_PER_CELL,
    MAX_FALL_SPEED, MAX_LAUNCH_SPEED, MAX_STEP_UP, OUTSIDE_DAMAGE, OUTSIDE_DAMAGE_TICKS,
    OUTSIDE_PULL, PARACHUTE_DRIFT_PER_WIND, PARACHUTE_FALL_SPEED, SAFE_FALL_SPEED,
    SHORE_SLIP_TICKS, SINK_TICKS, SUFFOCATION_CELLS, SUFFOCATION_DAMAGE, SUFFOCATION_TICKS,
    UNIT_HEIGHT, UNIT_WIDTH, WALK_TICKS_PER_CELL, WIND_MACHINE_GUST,
};
use serde::{Deserialize, Serialize};
use sf_core::{Fx, FxVec2, IRect, IVec2};
use sf_sim::{Material, MaterialKind, World};

pub(crate) const LIQUID_CELLS_TO_SWIM: u32 = 23;
const NUDGE_COLUMNS: [i32; 5] = [0, -1, 1, -2, 2];
const MAX_SLIP_SUPPORT: i32 = 2;
const MIN_SLIP_LIQUID: i32 = 3;
pub(crate) const GRAB_MIN_ROWS: i32 = (UNIT_HEIGHT + 1) / 2;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Facing {
    Left,
    Right,
}

impl Facing {
    pub fn sign(self) -> i32 {
        match self {
            Facing::Left => -1,
            Facing::Right => 1,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Motion {
    Grounded,
    Airborne,
    Parachute,
    Climbing,
    Aboard,
    Drilling,
    Roped,
    Driving,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Unit {
    pub id: u8,
    pub player: u8,
    pub pos: FxVec2,
    pub vel: FxVec2,
    pub hp: i32,
    pub alive: bool,
    pub facing: Facing,
    pub motion: Motion,
    pub aim_degrees: i32,
    pub walk_clock: u32,
    pub hazard_clock: u32,
    pub sink_ticks: u32,
    pub burning_ticks: u32,
    pub escape_clock: u32,
    pub watched_hp: i32,
    pub at_surface: bool,
    pub outside_clock: u32,
    pub air_jumps: u8,
    pub last_attacker: Option<u8>,
    pub buried_ticks: u32,
    pub shielded: bool,
    pub shocked_ticks: u32,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct UnitControl {
    pub left: bool,
    pub right: bool,
    pub jump: bool,
    pub backflip: bool,
    pub steered: bool,
}

impl UnitControl {
    fn commands(self) -> bool {
        self.left || self.right || self.jump || self.backflip
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct UnitStep {
    pub landed: bool,
    pub jumped: bool,
    pub damage: i32,
    pub fall_damage: i32,
    pub died: bool,
}

impl Unit {
    pub fn new(id: u8, player: u8, top_left: IVec2, hp: i32) -> Unit {
        Unit {
            id,
            player,
            pos: FxVec2::from_ints(top_left.x, top_left.y),
            vel: FxVec2::ZERO,
            hp,
            alive: true,
            facing: Facing::Right,
            motion: Motion::Parachute,
            aim_degrees: 0,
            walk_clock: 0,
            hazard_clock: 0,
            sink_ticks: 0,
            burning_ticks: 0,
            escape_clock: 0,
            watched_hp: hp,
            at_surface: false,
            outside_clock: 0,
            air_jumps: 0,
            last_attacker: None,
            buried_ticks: 0,
            shielded: false,
            shocked_ticks: 0,
        }
    }

    pub fn exposed(&self) -> bool {
        !matches!(self.motion, Motion::Aboard | Motion::Driving)
    }

    pub fn floating(&self) -> bool {
        self.at_surface
    }

    pub fn shocked(&self) -> bool {
        self.shocked_ticks > 0
    }

    pub fn burning(&self) -> bool {
        self.burning_ticks > 0
    }

    pub fn rect(&self) -> IRect {
        let cell = self.pos.floor();
        rect_at(cell)
    }

    pub fn center(&self) -> IVec2 {
        let rect = self.rect();
        IVec2 {
            x: rect.min_x + UNIT_WIDTH / 2,
            y: rect.min_y + UNIT_HEIGHT / 2,
        }
    }

    pub fn is_grounded(&self, world: &World) -> bool {
        is_grounded_at(world, self.pos.floor())
    }

    pub fn apply_damage(&mut self, amount: i32) -> bool {
        if amount <= 0 || !self.alive || self.shielded {
            return false;
        }
        self.hp = self.hp.saturating_sub(amount);
        if self.hp <= 0 {
            self.hp = 0;
            self.alive = false;
            return true;
        }
        false
    }

    pub fn knock(&mut self, vel: FxVec2) {
        self.vel = vel;
        self.motion = Motion::Airborne;
    }
}

fn rect_at(cell: IVec2) -> IRect {
    IRect::from_pos_size(cell.x, cell.y, UNIT_WIDTH, UNIT_HEIGHT)
}

fn is_free(world: &World, cell: IVec2) -> bool {
    !world.rect_blocked(rect_at(cell))
}

fn is_grounded_at(world: &World, cell: IVec2) -> bool {
    let rect = rect_at(cell);
    let row = IRect::new(rect.min_x, rect.max_y + 1, rect.max_x, rect.max_y + 1);
    world.rect_blocked(row)
}

fn is_liquid(material: Material) -> bool {
    material.kind() == MaterialKind::Liquid
}

pub fn step_unit(
    unit: &mut Unit,
    world: &World,
    control: UnitControl,
    wind: i32,
    fall_damage: bool,
) -> UnitStep {
    let bounds = (0, world.width() - 1);
    step_unit_within(unit, world, control, wind, fall_damage, bounds)
}

pub fn step_unit_within(
    unit: &mut Unit,
    world: &World,
    control: UnitControl,
    wind: i32,
    fall_damage: bool,
    bounds: (i32, i32),
) -> UnitStep {
    let air = Air { wind, gust: 0 };
    step_unit_in(unit, world, control, air, fall_damage, bounds)
}

#[derive(Copy, Clone)]
pub(crate) struct Air {
    pub(crate) wind: i32,
    pub(crate) gust: i32,
}

pub(crate) fn step_unit_in(
    unit: &mut Unit,
    world: &World,
    control: UnitControl,
    air: Air,
    fall_damage: bool,
    bounds: (i32, i32),
) -> UnitStep {
    let mut step = UnitStep::default();
    if !unit.exposed() {
        return step;
    }
    if !unit.alive {
        step_grave(unit, world);
        return step;
    }
    if matches!(unit.motion, Motion::Drilling | Motion::Roped) {
        return step_exposed(unit, world, bounds);
    }
    unit.sink_ticks = unit.sink_ticks.saturating_sub(1);
    unit.at_surface = false;
    if world.rect_blocked(unit.rect()) && !(unit.buried_ticks == 0 && nudge_free(unit, world)) {
        step_buried(unit, world, &mut step);
        return step;
    }
    unit.buried_ticks = 0;
    let in_water = count_water(world, unit.rect()) >= LIQUID_CELLS_TO_SWIM;
    note_water_damage(unit, in_water);
    let liquid = world.count_in_rect(unit.rect(), is_liquid) >= LIQUID_CELLS_TO_SWIM;
    if flees(unit, world, control) {
        escape_hop(unit, world, liquid);
    } else {
        unit.escape_clock = 0;
    }
    if floats(unit, in_water) {
        step_floating(unit, world, control, &mut step);
    } else {
        step_on_foot_or_air(unit, world, control, air, fall_damage, liquid, &mut step);
    }
    note_water_damage(unit, in_water);
    if unit.alive {
        apply_hazards(unit, world, &mut step);
    }
    if unit.alive {
        apply_current(unit, world, bounds, &mut step);
    }
    unit.watched_hp = unit.hp;
    step
}

fn step_exposed(unit: &mut Unit, world: &World, bounds: (i32, i32)) -> UnitStep {
    let mut step = UnitStep::default();
    unit.buried_ticks = 0;
    unit.escape_clock = 0;
    unit.sink_ticks = 0;
    unit.at_surface = false;
    apply_hazards(unit, world, &mut step);
    if unit.alive {
        apply_current(unit, world, bounds, &mut step);
    }
    unit.watched_hp = unit.hp;
    step
}

fn step_grave(unit: &mut Unit, world: &World) {
    if grave_rests(world, unit.rect()) {
        settle_grave(unit);
        return;
    }
    let speed = (unit.vel.y.max(Fx::ZERO) + GRAVITY).min(MAX_FALL_SPEED);
    unit.vel = FxVec2::new(Fx::ZERO, speed);
    unit.motion = Motion::Airborne;
    let goal = unit.pos.y + speed;
    while unit.pos.y.floor() < goal.floor() {
        unit.pos.y += Fx::from_int(1);
        if grave_rests(world, unit.rect()) {
            settle_grave(unit);
            return;
        }
    }
    unit.pos.y = goal;
}

fn grave_rests(world: &World, rect: IRect) -> bool {
    let row = rect.max_y + 1;
    row >= 0 && (rect.min_x + 1..rect.max_x).any(|x| world.is_blocking(x, row))
}

fn settle_grave(unit: &mut Unit) {
    unit.pos.y = Fx::from_int(unit.pos.y.floor());
    unit.vel = FxVec2::ZERO;
    unit.motion = Motion::Grounded;
}

fn nudge_free(unit: &mut Unit, world: &World) -> bool {
    let cell = unit.pos.floor();
    let target = (0..=BURIED_NUDGE)
        .flat_map(|rise| {
            NUDGE_COLUMNS.map(|shift| IVec2 {
                x: cell.x + shift,
                y: cell.y - rise,
            })
        })
        .find(|&candidate| is_free(world, candidate));
    if let Some(free) = target {
        unit.pos = FxVec2::from_ints(free.x, free.y);
    }
    target.is_some()
}

fn step_buried(unit: &mut Unit, world: &World, step: &mut UnitStep) {
    unit.buried_ticks += 1;
    unit.vel = FxVec2::ZERO;
    unit.motion = Motion::Airborne;
    let at_ceiling = unit.rect().min_y <= 0;
    if unit.buried_ticks.is_multiple_of(SUFFOCATION_TICKS)
        && (at_ceiling || count_blocking(world, unit.rect()) >= SUFFOCATION_CELLS)
    {
        hurt(unit, SUFFOCATION_DAMAGE, step);
    }
    if unit.buried_ticks.is_multiple_of(BURIED_RISE_TICKS) && !at_ceiling {
        unit.pos.y -= Fx::from_int(1);
    }
    if unit.alive {
        apply_hazards(unit, world, step);
    }
    unit.watched_hp = unit.hp;
}

fn count_blocking(world: &World, rect: IRect) -> u32 {
    (rect.min_y..=rect.max_y)
        .flat_map(|y| (rect.min_x..=rect.max_x).map(move |x| (x, y)))
        .filter(|&(x, y)| world.is_blocking(x, y))
        .count() as u32
}

fn apply_current(unit: &mut Unit, world: &World, bounds: (i32, i32), step: &mut UnitStep) {
    let x = unit.center().x;
    let (first, last) = bounds;
    if (first..=last).contains(&x) {
        unit.outside_clock = 0;
        return;
    }
    let sign = if x < first { 1 } else { -1 };
    let moved = FxVec2::new(unit.pos.x + OUTSIDE_PULL * sign, unit.pos.y);
    let cell = moved.floor();
    if !world.rect_blocked(rect_at(cell)) {
        unit.pos = moved;
    }
    unit.outside_clock += 1;
    if unit.outside_clock >= OUTSIDE_DAMAGE_TICKS {
        unit.outside_clock = 0;
        hurt(unit, OUTSIDE_DAMAGE, step);
    }
}

fn step_on_foot_or_air(
    unit: &mut Unit,
    world: &World,
    control: UnitControl,
    air: Air,
    fall_damage: bool,
    liquid: bool,
    step: &mut UnitStep,
) {
    if unit.motion == Motion::Grounded {
        step_grounded(unit, world, control, liquid, step);
    }
    if unit.motion == Motion::Climbing {
        step_climbing(unit, world, control);
        if unit.motion == Motion::Airborne && (control.jump || control.backflip) {
            step.jumped = true;
        }
    }
    if matches!(unit.motion, Motion::Airborne | Motion::Parachute) {
        step_flying(unit, world, control, air, fall_damage, liquid, step);
    }
}

fn is_walking_motion(motion: Motion) -> bool {
    matches!(motion, Motion::Grounded | Motion::Airborne)
}

fn count_water(world: &World, rect: IRect) -> u32 {
    world.count_in_rect(rect, |material| material == Material::Water)
}

fn note_water_damage(unit: &mut Unit, in_water: bool) {
    if unit.hp < unit.watched_hp && in_water {
        unit.sink_ticks = SINK_TICKS;
        if unit.motion == Motion::Grounded {
            unit.motion = Motion::Airborne;
            unit.vel = FxVec2::ZERO;
        }
    }
    unit.watched_hp = unit.hp;
}

fn floats(unit: &Unit, in_water: bool) -> bool {
    in_water
        && unit.sink_ticks == 0
        && match unit.motion {
            Motion::Grounded => true,
            Motion::Airborne => unit.vel.y >= Fx::ZERO,
            _ => false,
        }
}

fn step_floating(unit: &mut Unit, world: &World, control: UnitControl, step: &mut UnitStep) {
    unit.motion = Motion::Grounded;
    unit.air_jumps = AIR_JUMPS;
    let rect = unit.rect();
    let head = IRect::new(rect.min_x, rect.min_y, rect.max_x, rect.min_y + 2);
    let rising = count_water(world, head) > 0;
    unit.vel = if rising {
        FxVec2::new(Fx::ZERO, -LIQUID_RISE_SPEED)
    } else {
        FxVec2::ZERO
    };
    if rising {
        fly(unit, world);
    }
    unit.vel = FxVec2::ZERO;
    unit.at_surface = !rising;
    let direction = i32::from(control.right) - i32::from(control.left);
    if control.jump && direction != 0 {
        unit.facing = facing_of(direction);
    }
    if launch(unit, control, step) {
        return;
    }
    if !step_walk_clock(unit, direction, LIQUID_WALK_TICKS_PER_CELL) {
        return;
    }
    if let Some(target) = sideways_target(world, unit.pos.floor(), direction) {
        unit.pos = FxVec2::from_ints(target.x, target.y);
    }
}

fn launch(unit: &mut Unit, control: UnitControl, step: &mut UnitStep) -> bool {
    if !(control.jump || control.backflip) {
        return false;
    }
    let launch = if control.jump {
        JUMP_FORWARD
    } else {
        JUMP_BACK
    };
    unit.vel = FxVec2::new(launch.x * unit.facing.sign(), launch.y);
    unit.motion = Motion::Airborne;
    step.jumped = true;
    true
}

fn step_walk_clock(unit: &mut Unit, direction: i32, ticks_per_cell: u32) -> bool {
    if direction == 0 {
        unit.walk_clock = 0;
        return false;
    }
    unit.facing = facing_of(direction);
    unit.walk_clock += 1;
    if unit.walk_clock < ticks_per_cell {
        return false;
    }
    unit.walk_clock = 0;
    true
}

fn flees(unit: &Unit, world: &World, control: UnitControl) -> bool {
    let in_lava = count_lava(world, unit.rect().expand(1)) > 0;
    if control.steered {
        in_lava && !control.commands()
    } else {
        unit.burning() || in_lava
    }
}

fn count_lava(world: &World, rect: IRect) -> u32 {
    world.count_in_rect(rect, |material| material == Material::Lava)
}

fn escape_hop(unit: &mut Unit, world: &World, liquid: bool) {
    let eligible = match unit.motion {
        Motion::Grounded => true,
        Motion::Airborne => liquid,
        _ => false,
    };
    if !eligible {
        return;
    }
    unit.escape_clock += 1;
    if unit.escape_clock < ESCAPE_HOP_TICKS {
        return;
    }
    unit.escape_clock = 0;
    let direction = escape_direction_in(world, unit);
    unit.vel = FxVec2::new(ESCAPE_HOP.x * direction, ESCAPE_HOP.y);
    unit.motion = Motion::Airborne;
    if direction != 0 {
        unit.facing = facing_of(direction);
    }
}

pub fn escape_direction(world: &World, unit: &Unit) -> i32 {
    escape_direction_in(world, unit)
}

fn escape_direction_in(world: &World, unit: &Unit) -> i32 {
    let rect = unit.rect();
    let center = rect.min_x + UNIT_WIDTH / 2;
    if is_safe_column(world, rect, center) {
        return 0;
    }
    for distance in 1..=ESCAPE_RADIUS {
        for sign in [-1, 1] {
            if is_safe_column(world, rect, center + sign * distance) {
                return sign;
            }
        }
    }
    0
}

fn is_safe_column(world: &World, rect: IRect, x: i32) -> bool {
    if !world.in_bounds(x, rect.max_y + 1) || !world.is_blocking(x, rect.max_y + 1) {
        return false;
    }
    let reach = UNIT_WIDTH / 2 + 1;
    (x - reach..=x + reach)
        .filter(|&column| world.in_bounds(column, rect.min_y))
        .all(|column| {
            (rect.min_y..=rect.max_y)
                .all(|y| !matches!(world.material(column, y), Material::Lava | Material::Fire))
        })
}

fn shore_slip_direction(world: &World, cell: IVec2) -> i32 {
    let rect = rect_at(cell);
    let row = rect.max_y + 1;
    let mut supported = 0;
    let mut liquid_left = 0_i32;
    let mut liquid_right = 0_i32;
    let mut liquid_total = 0;
    for x in rect.min_x..=rect.max_x {
        if world.is_blocking(x, row) {
            supported += 1;
        } else if is_liquid(world.material(x, row)) {
            liquid_total += 1;
            match (x - rect.min_x).cmp(&(UNIT_WIDTH / 2)) {
                std::cmp::Ordering::Less => liquid_left += 1,
                std::cmp::Ordering::Greater => liquid_right += 1,
                std::cmp::Ordering::Equal => {}
            }
        }
    }
    if supported > MAX_SLIP_SUPPORT || liquid_total < MIN_SLIP_LIQUID {
        return 0;
    }
    (liquid_right - liquid_left).signum()
}

fn slip_off_shore(unit: &mut Unit, world: &World, direction: i32) {
    unit.walk_clock += 1;
    if unit.walk_clock < SHORE_SLIP_TICKS {
        return;
    }
    unit.walk_clock = 0;
    let target = IVec2 {
        x: unit.pos.floor().x + direction,
        y: unit.pos.floor().y,
    };
    if is_free(world, target) {
        unit.pos = FxVec2::from_ints(target.x, target.y);
    }
}

fn slip_override(world: &World, cell: IVec2, direction: i32) -> Option<i32> {
    let slip = shore_slip_direction(world, cell);
    (slip != 0 && direction != -slip).then_some(slip)
}

pub(crate) fn can_turn(unit: &Unit, world: &World, towards: Facing) -> bool {
    if unit.facing == towards {
        return true;
    }
    if unit.buried_ticks > 0 || !(is_walking_motion(unit.motion) || unit.motion == Motion::Climbing)
    {
        return false;
    }
    if is_walking_motion(unit.motion) && count_lava(world, unit.rect().expand(1)) > 0 {
        return false;
    }
    let in_water = count_water(world, unit.rect()) >= LIQUID_CELLS_TO_SWIM;
    if floats(unit, in_water) || unit.motion != Motion::Grounded {
        return true;
    }
    slip_override(world, unit.pos.floor(), towards.sign()).is_none()
}

fn step_grounded(
    unit: &mut Unit,
    world: &World,
    control: UnitControl,
    liquid: bool,
    step: &mut UnitStep,
) {
    if !is_grounded_at(world, unit.pos.floor()) {
        unit.motion = Motion::Airborne;
        return;
    }
    unit.air_jumps = AIR_JUMPS;
    let direction = i32::from(control.right) - i32::from(control.left);
    if control.jump && direction != 0 {
        unit.facing = facing_of(direction);
    }
    if launch(unit, control, step) {
        return;
    }
    if let Some(slip) = slip_override(world, unit.pos.floor(), direction) {
        slip_off_shore(unit, world, slip);
        return;
    }
    let ticks_per_cell = if liquid {
        LIQUID_WALK_TICKS_PER_CELL
    } else {
        WALK_TICKS_PER_CELL
    };
    if step_walk_clock(unit, direction, ticks_per_cell) {
        walk_one_cell(unit, world, direction);
    }
}

fn facing_of(direction: i32) -> Facing {
    if direction < 0 {
        Facing::Left
    } else {
        Facing::Right
    }
}

fn wall_ahead(world: &World, rect: IRect, sign: i32, required_rows: i32) -> bool {
    let x = if sign > 0 {
        rect.max_x + 1
    } else {
        rect.min_x - 1
    };
    let blocked = (rect.min_y..=rect.max_y)
        .filter(|&y| world.is_blocking(x, y))
        .count() as i32;
    blocked >= required_rows
}

fn step_climbing(unit: &mut Unit, world: &World, control: UnitControl) {
    let sign = unit.facing.sign();
    if control.jump || control.backflip {
        unit.vel = FxVec2::new(CLIMB_RELEASE_JUMP.x * -sign, CLIMB_RELEASE_JUMP.y);
        unit.facing = facing_of(-sign);
        unit.motion = Motion::Airborne;
        return;
    }
    let direction = i32::from(control.right) - i32::from(control.left);
    if direction != sign {
        release_wall(unit);
        return;
    }
    let cell = unit.pos.floor();
    if let Some(ledge) = sideways_target(world, cell, sign) {
        unit.pos = FxVec2::from_ints(ledge.x, ledge.y);
        unit.vel = FxVec2::ZERO;
        unit.walk_clock = 0;
        unit.motion = if is_grounded_at(world, ledge) {
            Motion::Grounded
        } else {
            Motion::Airborne
        };
        return;
    }
    if !wall_ahead(world, unit.rect(), sign, 1) {
        release_wall(unit);
        return;
    }
    unit.walk_clock += 1;
    if unit.walk_clock < CLIMB_TICKS_PER_CELL {
        return;
    }
    unit.walk_clock = 0;
    let above = IVec2 {
        x: cell.x,
        y: cell.y - 1,
    };
    if is_free(world, above) {
        unit.pos = FxVec2::from_ints(above.x, above.y);
    }
}

fn release_wall(unit: &mut Unit) {
    unit.motion = Motion::Airborne;
    unit.vel = FxVec2::ZERO;
    unit.walk_clock = 0;
}

fn walk_one_cell(unit: &mut Unit, world: &World, direction: i32) {
    let cell = unit.pos.floor();
    let Some(target) = sideways_target(world, cell, direction) else {
        return;
    };
    unit.pos = FxVec2::from_ints(target.x, target.y);
    if is_grounded_at(world, target) {
        return;
    }
    let snapped = (1..=MAX_STEP_UP)
        .map(|k| IVec2 {
            x: target.x,
            y: target.y + k,
        })
        .find(|&below| is_free(world, below) && is_grounded_at(world, below));
    match snapped {
        Some(below) => unit.pos = FxVec2::from_ints(below.x, below.y),
        None => {
            unit.motion = Motion::Airborne;
            unit.vel = FxVec2::ZERO;
        }
    }
}

fn sideways_target(world: &World, cell: IVec2, direction: i32) -> Option<IVec2> {
    let flat = IVec2 {
        x: cell.x + direction,
        y: cell.y,
    };
    if is_free(world, flat) {
        return Some(flat);
    }
    (1..=MAX_STEP_UP)
        .map(|k| IVec2 {
            x: cell.x + direction,
            y: cell.y - k,
        })
        .find(|&raised| is_free(world, raised))
}

fn air_jump(unit: &mut Unit, control: UnitControl, liquid: bool, step: &mut UnitStep) -> bool {
    if unit.motion != Motion::Airborne
        || liquid
        || step.jumped
        || !(control.jump || control.backflip)
        || unit.air_jumps == 0
    {
        return false;
    }
    let direction = i32::from(control.right) - i32::from(control.left);
    if direction != 0 {
        unit.facing = facing_of(direction);
    }
    unit.vel = FxVec2::new(AIR_JUMP.x * unit.facing.sign(), AIR_JUMP.y);
    unit.air_jumps -= 1;
    step.jumped = true;
    true
}

fn step_flying(
    unit: &mut Unit,
    world: &World,
    control: UnitControl,
    air: Air,
    fall_damage: bool,
    liquid: bool,
    step: &mut UnitStep,
) {
    air_jump(unit, control, liquid, step);
    let parachute = unit.motion == Motion::Parachute;
    if parachute {
        unit.vel.y = (unit.vel.y + GRAVITY).min(PARACHUTE_FALL_SPEED);
        unit.vel.x = PARACHUTE_DRIFT_PER_WIND * air.wind;
    } else {
        let cap = if liquid {
            LIQUID_FALL_SPEED
        } else {
            MAX_FALL_SPEED
        };
        unit.vel.y = (unit.vel.y + GRAVITY).min(cap);
        if liquid {
            unit.vel.x = unit.vel.x * 9 / 10;
        }
    }
    blow(unit, world, air.gust);
    let impact_speed = unit.vel.y;
    let landed = fly(unit, world);
    let direction = i32::from(control.right) - i32::from(control.left);
    if !landed
        && unit.motion == Motion::Airborne
        && direction == unit.facing.sign()
        && wall_ahead(world, unit.rect(), direction, GRAB_MIN_ROWS)
    {
        unit.motion = Motion::Climbing;
        unit.vel = FxVec2::ZERO;
        unit.walk_clock = 0;
        return;
    }
    if landed {
        unit.motion = Motion::Grounded;
        unit.vel = FxVec2::ZERO;
        step.landed = true;
        if fall_damage && !parachute && !unit.shielded {
            step.fall_damage = impact_damage(impact_speed);
            hurt(unit, step.fall_damage, step);
        }
    }
}

fn blow(unit: &mut Unit, world: &World, gust: i32) {
    let side = gust.signum();
    let cell = unit.pos.floor();
    let beside = IVec2 {
        x: cell.x + side,
        y: cell.y,
    };
    if side == 0 || !is_free(world, beside) {
        return;
    }
    unit.vel.x = (unit.vel.x + WIND_MACHINE_GUST * gust).clamp(-MAX_LAUNCH_SPEED, MAX_LAUNCH_SPEED);
}

pub(crate) struct Flight {
    pub(crate) pos: FxVec2,
    pub(crate) vel: FxVec2,
    pub(crate) landed: bool,
}

pub(crate) fn impact_damage(speed: Fx) -> i32 {
    ((speed - SAFE_FALL_SPEED) * FALL_DAMAGE_PER_SPEED)
        .floor()
        .max(0)
}

pub(crate) fn fly_through(pos: FxVec2, vel: FxVec2, mut free: impl FnMut(IVec2) -> bool) -> Flight {
    let mut flight = Flight {
        pos: pos + vel,
        vel,
        landed: false,
    };
    let mut at = pos.floor();
    for next in line_walk(at, flight.pos.floor()) {
        if free(next) {
            at = next;
            continue;
        }
        let dx = next.x - at.x;
        let dy = next.y - at.y;
        let vertical = IVec2 { x: at.x, y: next.y };
        let horizontal = IVec2 { x: next.x, y: at.y };
        let mut horizontal_blocked = dx != 0;
        let mut vertical_blocked = dy != 0;
        if dx != 0 && dy != 0 {
            if free(vertical) {
                at = vertical;
                vertical_blocked = false;
            } else if free(horizontal) {
                at = horizontal;
                horizontal_blocked = false;
            }
        }
        if horizontal_blocked {
            flight.vel.x = Fx::ZERO;
        }
        if vertical_blocked {
            if dy > 0 {
                flight.landed = true;
            } else {
                flight.vel.y = Fx::ZERO;
            }
        }
        flight.pos = FxVec2::from_ints(at.x, at.y);
        break;
    }
    flight
}

fn fly(unit: &mut Unit, world: &World) -> bool {
    let flight = fly_through(unit.pos, unit.vel, |cell| is_free(world, cell));
    unit.pos = flight.pos;
    unit.vel = flight.vel;
    flight.landed
}

fn hurt(unit: &mut Unit, amount: i32, step: &mut UnitStep) {
    if amount <= 0 || unit.shielded {
        return;
    }
    step.damage += amount;
    if unit.apply_damage(amount) {
        step.died = true;
    }
}

fn apply_hazards(unit: &mut Unit, world: &World, step: &mut UnitStep) {
    if unit.shielded {
        unit.burning_ticks = 0;
        return;
    }
    let around = unit.rect().expand(1);
    let touching = |material: Material| world.count_in_rect(around, |m| m == material) > 0;
    if unit.burning_ticks > 0 {
        unit.burning_ticks = if touching(Material::Water) {
            0
        } else {
            unit.burning_ticks - 1
        };
    }
    unit.hazard_clock += 1;
    if unit.hazard_clock < HAZARD_INTERVAL_TICKS {
        return;
    }
    unit.hazard_clock = 0;
    let rect = unit.rect();
    let top_row = IRect::new(rect.min_x, rect.min_y, rect.max_x, rect.min_y);
    let submerged = count_water(world, top_row) == UNIT_WIDTH as u32;
    let lava = count_lava(world, around);
    let fire = touching(Material::Fire);
    if lava > 0 || fire {
        unit.burning_ticks = BURN_TICKS;
    }
    let amount = if lava > 0 {
        lava_damage(lava)
    } else if touching(Material::Acid) {
        ACID_DAMAGE
    } else if fire {
        FIRE_DAMAGE
    } else if unit.burning() {
        BURN_DAMAGE
    } else if submerged {
        DROWN_DAMAGE
    } else {
        0
    };
    hurt(unit, amount, step);
}

fn lava_damage(cells: u32) -> i32 {
    if cells <= LAVA_SPLASH_CELLS {
        LAVA_SPLASH_DAMAGE
    } else if cells < LAVA_LAKE_CELLS {
        LAVA_POOL_DAMAGE
    } else {
        LAVA_DAMAGE
    }
}
