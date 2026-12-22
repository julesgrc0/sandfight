use crate::event::GameEvent;
use crate::game::{Game, Phase, aim_direction};
use crate::input::Buttons;
use crate::path::line_walk;
use crate::settings::GameSettings;
use crate::tuning::{
    GRAPPLE_RANGE, GRAVITY, ROPE_BOUNCE, ROPE_CLIMB, ROPE_DAMPING, ROPE_FRICTION, ROPE_MAX,
    ROPE_MAX_ANCHORS, ROPE_MAX_SPEED, ROPE_MIN, ROPE_SWING, UNIT_HEIGHT, UNIT_WIDTH,
};
use crate::unit::{Facing, Motion, Unit};
use crate::weapon::WeaponKind;
use serde::{Deserialize, Serialize};
use sf_core::{Fx, FxVec2, IRect, IVec2};
use sf_sim::{Material, World};

const TENSION_PASSES: u32 = 16;
const NEIGHBOURS: [(i32, i32); 8] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (-1, 0),
    (1, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
];

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Anchor {
    pub cell: IVec2,
    pub hook: IVec2,
    pub side: i8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rope {
    pub unit: u8,
    pub anchors: Vec<Anchor>,
    pub length: Fx,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct RopeControl {
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
}

impl Rope {
    pub fn wound(&self) -> Fx {
        self.anchors.windows(2).fold(Fx::ZERO, |total, pair| {
            total + distance(pair[0].cell, pair[1].cell)
        })
    }

    pub fn free(&self) -> Fx {
        (self.length - self.wound()).max(Fx::ZERO)
    }
}

fn distance(from: IVec2, to: IVec2) -> Fx {
    FxVec2::from_ints(to.x - from.x, to.y - from.y).length()
}

fn anchor_point(cell: IVec2) -> FxVec2 {
    FxVec2::from_ints(cell.x, cell.y) + FxVec2::new(Fx::HALF, Fx::HALF)
}

pub fn rope_center(unit: &Unit) -> FxVec2 {
    unit.pos
        + FxVec2::new(
            Fx::from_ratio(UNIT_WIDTH, 2),
            Fx::from_ratio(UNIT_HEIGHT, 2),
        )
}

fn solid(world: &World, cell: IVec2) -> bool {
    world.in_bounds(cell.x, cell.y)
        && world.is_blocking(cell.x, cell.y)
        && world.material(cell.x, cell.y) != Material::Body
}

fn open(world: &World, cell: IVec2) -> bool {
    world.in_bounds(cell.x, cell.y) && !solid(world, cell)
}

fn clear_line(world: &World, from: IVec2, to: IVec2) -> bool {
    line_walk(from, to).all(|cell| !solid(world, cell))
}

fn first_obstacle(world: &World, from: IVec2, to: IVec2) -> Option<(IVec2, IVec2)> {
    let mut previous = from;
    for cell in line_walk(from, to) {
        if solid(world, cell) {
            return Some((previous, cell));
        }
        previous = cell;
    }
    None
}

pub fn hook_point(world: &World, from: IVec2, dir: FxVec2) -> Option<Anchor> {
    let start = FxVec2::from_ints(from.x, from.y);
    let end = (start + dir.scale(Fx::from_int(GRAPPLE_RANGE))).floor();
    let mut previous = from;
    for cell in line_walk(from, end) {
        if !world.in_bounds(cell.x, cell.y) {
            return None;
        }
        if solid(world, cell) {
            return Some(Anchor {
                cell: previous,
                hook: cell,
                side: 0,
            });
        }
        previous = cell;
    }
    None
}

fn blocked_at(world: &World, pos: FxVec2) -> bool {
    let cell = pos.floor();
    world.rect_blocked(IRect::from_pos_size(
        cell.x,
        cell.y,
        UNIT_WIDTH,
        UNIT_HEIGHT,
    ))
}

fn adjust_length(rope: &mut Rope, control: RopeControl) {
    if control.up {
        let shortest = rope.wound() + ROPE_MIN;
        rope.length = rope.length.min((rope.length - ROPE_CLIMB).max(shortest));
    }
    if control.down {
        rope.length = (rope.length + ROPE_CLIMB).min(ROPE_MAX);
    }
}

fn accelerate(unit: &mut Unit, radial: FxVec2, control: RopeControl) {
    let mut tangent = FxVec2::new(radial.y, -radial.x);
    if tangent.x < Fx::ZERO {
        tangent = -tangent;
    }
    if control.right {
        unit.vel += tangent.scale(ROPE_SWING);
        unit.facing = Facing::Right;
    }
    if control.left {
        unit.vel -= tangent.scale(ROPE_SWING);
        unit.facing = Facing::Left;
    }
    unit.vel = unit.vel.scale(ROPE_DAMPING);
    if unit.vel.length() > ROPE_MAX_SPEED {
        unit.vel = unit.vel.normalized().scale(ROPE_MAX_SPEED);
    }
}

fn ceil(value: Fx) -> i32 {
    -(-value).floor()
}

fn travel(unit: &mut Unit, world: &World) {
    let steps = ceil(unit.vel.x.abs().max(unit.vel.y.abs())).max(1);
    let stride = FxVec2::new(unit.vel.x / steps, unit.vel.y / steps);
    let mut moving_x = true;
    let mut moving_y = true;
    for _ in 0..steps {
        if moving_x {
            let target = FxVec2::new(unit.pos.x + stride.x, unit.pos.y);
            if blocked_at(world, target) {
                unit.vel.x = -unit.vel.x * ROPE_BOUNCE;
                moving_x = false;
            } else {
                unit.pos = target;
            }
        }
        if moving_y {
            let target = FxVec2::new(unit.pos.x, unit.pos.y + stride.y);
            if blocked_at(world, target) {
                unit.vel.y = -unit.vel.y * ROPE_BOUNCE;
                moving_y = false;
                if stride.y > Fx::ZERO {
                    unit.vel.x *= ROPE_FRICTION;
                }
            } else {
                unit.pos = target;
            }
        }
    }
}

fn tighten(unit: &mut Unit, world: &World, anchor: FxVec2, free: Fx) -> bool {
    let initially_taut = (rope_center(unit) - anchor).length() > free;
    for _ in 0..TENSION_PASSES {
        let offset = rope_center(unit) - anchor;
        let excess = offset.length() - free;
        if excess <= Fx::ZERO {
            break;
        }
        let back = offset.normalized().scale(excess.min(Fx::ONE));
        let target = [
            unit.pos - back,
            FxVec2::new(unit.pos.x - back.x, unit.pos.y),
            FxVec2::new(unit.pos.x, unit.pos.y - back.y),
        ]
        .into_iter()
        .find(|&target| !blocked_at(world, target));
        let Some(target) = target else {
            break;
        };
        unit.pos = target;
    }
    initially_taut
}

fn side_of(pivot: IVec2, from: IVec2, to: IVec2, hook: IVec2) -> i8 {
    let turn = cross(from, pivot, pivot, to);
    let turn = if turn == 0 {
        cross(from, pivot, pivot, hook)
    } else {
        turn
    };
    if turn == 0 { 1 } else { turn.signum() as i8 }
}

fn cross(a: IVec2, b: IVec2, c: IVec2, d: IVec2) -> i64 {
    let first = (i64::from(b.x - a.x), i64::from(b.y - a.y));
    let second = (i64::from(d.x - c.x), i64::from(d.y - c.y));
    first.0 * second.1 - first.1 * second.0
}

fn pivot_around(world: &World, from: IVec2, to: IVec2, hook: IVec2) -> Option<IVec2> {
    NEIGHBOURS
        .iter()
        .map(|&(dx, dy)| IVec2 {
            x: hook.x + dx,
            y: hook.y + dy,
        })
        .filter(|&pivot| {
            open(world, pivot)
                && pivot != from
                && clear_line(world, from, pivot)
                && clear_line(world, pivot, to)
        })
        .min_by_key(|&pivot| distance(from, pivot) + distance(pivot, to))
}

fn wrap(rope: &mut Rope, world: &World, to: IVec2) -> bool {
    let Some(last) = rope.anchors.last().map(|anchor| anchor.cell) else {
        return false;
    };
    let Some((before, hook)) = first_obstacle(world, last, to) else {
        return false;
    };
    if rope.anchors.len() >= ROPE_MAX_ANCHORS {
        return false;
    }
    let pivot = pivot_around(world, last, to, hook).or((before != last).then_some(before));
    let Some(cell) = pivot else {
        return false;
    };
    rope.anchors.push(Anchor {
        cell,
        hook,
        side: side_of(cell, last, to, hook),
    });
    true
}

fn unwind(rope: &mut Rope, world: &World, to: IVec2) {
    let [.., base, last] = rope.anchors[..] else {
        return;
    };
    let turn = cross(base.cell, last.cell, last.cell, to).signum();
    if turn * i64::from(last.side) <= 0 && clear_line(world, base.cell, to) {
        rope.anchors.pop();
    }
}

pub fn step_rope(rope: &mut Rope, unit: &mut Unit, world: &World, control: RopeControl) -> bool {
    let Some(first) = rope.anchors.first().copied() else {
        return false;
    };
    if !solid(world, first.hook) || world.rect_blocked(unit.rect()) {
        return false;
    }
    rope.anchors.retain(|anchor| solid(world, anchor.hook));
    let before = rope.length;
    let start = unit.pos;
    adjust_length(rope, control);
    let Some(last) = rope.anchors.last() else {
        return false;
    };
    let anchor = anchor_point(last.cell);
    unit.vel.y += GRAVITY;
    let radial = (rope_center(unit) - anchor).normalized();
    accelerate(unit, radial, control);
    travel(unit, world);
    let free = rope.free();
    let taut = tighten(unit, world, anchor, free);
    if (rope_center(unit) - anchor).length() > free + Fx::ONE {
        unit.pos = start;
        unit.vel = FxVec2::ZERO;
        let held = rope.wound() + (rope_center(unit) - anchor).length();
        rope.length = ROPE_MAX.min(rope.length.max(before.min(held)));
    } else if taut && unit.vel.dot(radial) > Fx::ZERO {
        unit.vel -= radial.scale(unit.vel.dot(radial));
    }
    let to = rope_center(unit).floor();
    if !wrap(rope, world, to) {
        unwind(rope, world, to);
    }
    true
}

impl Game {
    pub(crate) fn throw_hook(&mut self, index: usize) {
        let weapon = self.selected_weapon;
        let unit = &self.units[index];
        let id = unit.id;
        let hooked = hook_point(&self.world, unit.center(), aim_direction(unit));
        let Some(anchor) = hooked else {
            self.events.push(GameEvent::RopeMissed { unit: id });
            return;
        };
        let remaining = &mut self.ammo[usize::from(id)][weapon.index()];
        if *remaining > 0 {
            *remaining -= 1;
        }
        let length = (rope_center(unit) - anchor_point(anchor.cell))
            .length()
            .clamp(ROPE_MIN, ROPE_MAX);
        self.rope = Some(Rope {
            unit: id,
            anchors: vec![anchor],
            length,
        });
        self.units[index].motion = Motion::Roped;
        self.events.push(GameEvent::RopeHooked {
            unit: id,
            at: anchor.hook,
        });
        self.selected_weapon = WeaponKind::Rocket;
        self.shots_left = WeaponKind::Rocket.spec().shots;
        self.power = 0;
        self.charging = false;
        self.events.push(GameEvent::WeaponSelected {
            weapon: WeaponKind::Rocket,
        });
    }

    pub(crate) fn release_rope(&mut self) {
        let Some(rope) = self.rope.take() else {
            return;
        };
        let unit = &mut self.units[usize::from(rope.unit)];
        if unit.motion == Motion::Roped {
            unit.motion = Motion::Airborne;
        }
        self.events
            .push(GameEvent::RopeReleased { unit: rope.unit });
        if self.phase == Phase::Retreat && self.drill.is_none() {
            let retreat = GameSettings::ticks(self.settings.retreat_seconds);
            self.phase_limit = self.phase_limit.min(self.phase_elapsed + retreat);
        }
    }

    pub(crate) fn step_ropes(&mut self, buttons: Buttons) {
        let Some(id) = self.rope.as_ref().map(|rope| rope.unit) else {
            return;
        };
        let controlled =
            matches!(self.phase, Phase::Action | Phase::Retreat) && self.active_unit == Some(id);
        if controlled && self.pressed(buttons, Buttons::JUMP) {
            self.release_rope();
            return;
        }
        let control = if controlled {
            RopeControl {
                left: buttons.contains(Buttons::LEFT),
                right: buttons.contains(Buttons::RIGHT),
                up: buttons.contains(Buttons::UP) && !buttons.contains(Buttons::PRECISE),
                down: buttons.contains(Buttons::DOWN) && !buttons.contains(Buttons::PRECISE),
            }
        } else {
            RopeControl::default()
        };
        let unit = &mut self.units[usize::from(id)];
        if !unit.alive || unit.motion != Motion::Roped {
            return;
        }
        let Some(rope) = self.rope.as_mut() else {
            return;
        };
        if !step_rope(rope, unit, &self.world, control) {
            self.release_rope();
        }
    }
}
