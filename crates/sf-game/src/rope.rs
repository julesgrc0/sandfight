use crate::event::GameEvent;
use crate::game::{Game, Phase, aim_direction};
use crate::input::Buttons;
use crate::path::line_walk;
use crate::settings::GameSettings;
use crate::tuning::{
    GRAPPLE_RANGE, GRAVITY, ROPE_BOUNCE, ROPE_CLIMB, ROPE_DAMPING, ROPE_FRICTION, ROPE_MAX,
    ROPE_MAX_ANCHORS, ROPE_MAX_SPEED, ROPE_MIN, ROPE_SLACK_MAX, ROPE_SWING, UNIT_HEIGHT,
    UNIT_WIDTH,
};
use crate::unit::{Facing, Motion, Unit};
use crate::weapon::WeaponKind;
use serde::{Deserialize, Serialize};
use sf_core::{Fx, FxVec2, IRect, IVec2};
use sf_sim::{Material, World};

const TENSION_PASSES: u32 = 16;
const CLIMB_SLACK: Fx = Fx::from_ratio(1, 16);
const WRAP_PASSES: u32 = 4;
const CORNER_REACH: i32 = 24;
const DIRECTIONS: [(i32, i32); 4] = [(0, -1), (-1, 0), (1, 0), (0, 1)];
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

fn adjust_length(rope: &mut Rope, control: RopeControl, unit: &Unit) {
    if control.up {
        let shortest = rope.wound() + ROPE_MIN;
        rope.length = rope.length.min((rope.length - ROPE_CLIMB).max(shortest));
    }
    if control.down
        && let Some(last) = rope.anchors.last()
    {
        let reach = (rope_center(unit) - anchor_point(last.cell)).length();
        let taut = rope.wound() + reach + ROPE_SLACK_MAX;
        let paid = (rope.length + ROPE_CLIMB).min(taut).min(ROPE_MAX);
        rope.length = rope.length.max(paid);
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

fn shifted(cell: IVec2, dx: i32, dy: i32) -> IVec2 {
    IVec2 {
        x: cell.x + dx,
        y: cell.y + dy,
    }
}

fn wall_ends(world: &World, hook: IVec2) -> impl Iterator<Item = IVec2> + '_ {
    DIRECTIONS.into_iter().flat_map(move |(dx, dy)| {
        (1..=CORNER_REACH)
            .map(|reach| shifted(hook, dx * reach, dy * reach))
            .find(|&cell| !solid(world, cell))
            .into_iter()
            .flat_map(move |end| [shifted(end, -dy, -dx), end, shifted(end, dy, dx)])
    })
}

fn pivot_around(world: &World, from: IVec2, to: IVec2, hook: IVec2) -> Option<IVec2> {
    let visible: Vec<IVec2> = NEIGHBOURS
        .into_iter()
        .map(|(dx, dy)| shifted(hook, dx, dy))
        .chain(wall_ends(world, hook))
        .filter(|&cell| cell != from && open(world, cell) && clear_line(world, from, cell))
        .collect();
    let direct = visible
        .iter()
        .copied()
        .filter(|&cell| clear_line(world, cell, to))
        .min_by_key(|&cell| distance(from, cell) + distance(cell, to));
    direct.or_else(|| {
        visible
            .into_iter()
            .filter(|&cell| distance(cell, to) < distance(from, to))
            .min_by_key(|&cell| distance(cell, to))
    })
}

fn wrap_once(rope: &mut Rope, world: &World, to: IVec2) -> bool {
    if rope.anchors.len() >= ROPE_MAX_ANCHORS {
        return false;
    }
    let Some(last) = rope.anchors.last().map(|anchor| anchor.cell) else {
        return false;
    };
    let Some(hook) = line_walk(last, to).find(|&cell| solid(world, cell)) else {
        return false;
    };
    let Some(cell) = pivot_around(world, last, to, hook) else {
        return false;
    };
    if rope
        .anchors
        .iter()
        .rev()
        .nth(1)
        .is_some_and(|base| base.cell == cell)
    {
        rope.anchors.pop();
        return true;
    }
    rope.anchors.push(Anchor {
        cell,
        hook,
        side: side_of(cell, last, to, hook),
    });
    true
}

fn wrap(rope: &mut Rope, world: &World, to: IVec2) -> bool {
    let known = rope.anchors.len();
    for _ in 0..WRAP_PASSES {
        if !wrap_once(rope, world, to) {
            break;
        }
    }
    rope.anchors.len() > known
}

fn runs_clear(rope: &Rope, world: &World, to: IVec2) -> bool {
    let cells = rope.anchors.iter().map(|anchor| anchor.cell);
    cells
        .clone()
        .zip(cells.skip(1).chain([to]))
        .all(|(from, next)| clear_line(world, from, next))
}

fn drop_lost_anchors(rope: &mut Rope, world: &World) {
    let mut first = true;
    rope.anchors.retain(|anchor| {
        let kept = solid(world, anchor.hook) && (first || !solid(world, anchor.cell));
        first = false;
        kept
    });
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
    drop_lost_anchors(rope, world);
    let before = rope.length;
    let start = unit.pos;
    adjust_length(rope, control, unit);
    let Some(last) = rope.anchors.last() else {
        return false;
    };
    let anchor = anchor_point(last.cell);
    unit.vel.y += GRAVITY;
    let radial = (rope_center(unit) - anchor).normalized();
    accelerate(unit, radial, control);
    travel(unit, world);
    let mut free = rope.free();
    let taut = tighten(unit, world, anchor, free);
    let reach = (rope_center(unit) - anchor).length();
    if rope.length < before && reach > free + CLIMB_SLACK {
        rope.length = before;
        free = rope.free();
    }
    if (rope_center(unit) - anchor).length() > free + Fx::ONE {
        unit.pos = start;
        unit.vel = FxVec2::ZERO;
        let held = rope.wound() + (rope_center(unit) - anchor).length();
        rope.length = ROPE_MAX.min(rope.length.max(held));
    } else if taut && unit.vel.dot(radial) > Fx::ZERO {
        unit.vel -= radial.scale(unit.vel.dot(radial));
    }
    let to = rope_center(unit).floor();
    if !wrap(rope, world, to) {
        unwind(rope, world, to);
    }
    runs_clear(rope, world, to)
}

pub(crate) fn hook(world: &World, unit: &Unit) -> Option<Rope> {
    if world.rect_blocked(unit.rect()) {
        return None;
    }
    let anchor = hook_point(world, unit.center(), aim_direction(unit))?;
    let length = (rope_center(unit) - anchor_point(anchor.cell))
        .length()
        .clamp(ROPE_MIN, ROPE_MAX);
    Some(Rope {
        unit: unit.id,
        anchors: vec![anchor],
        length,
    })
}

impl Game {
    pub(crate) fn throw_hook(&mut self, index: usize) {
        let weapon = self.selected_weapon;
        let unit = &self.units[index];
        let id = unit.id;
        let Some(rope) = hook(&self.world, unit) else {
            self.events.push(GameEvent::RopeMissed { unit: id });
            return;
        };
        let remaining = &mut self.ammo[usize::from(id)][weapon.index()];
        if *remaining > 0 {
            *remaining -= 1;
        }
        let at = rope.anchors[0].hook;
        self.rope = Some(rope);
        self.units[index].motion = Motion::Roped;
        self.events.push(GameEvent::RopeHooked { unit: id, at });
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

#[cfg(test)]
mod tests {
    use super::{Anchor, Rope, RopeControl, clear_line, rope_center, step_rope, wrap};
    use crate::input::{Buttons, Command, TickInput};
    use crate::{Game, GameSettings, Motion, Phase, Unit, WeaponKind};
    use sf_core::{Fx, FxVec2, IVec2};
    use sf_sim::{Material, World};

    #[test]
    fn the_rope_goes_around_the_foot_of_a_pillar() {
        let mut world = World::new(480, 270, 11);
        for y in 95..=165 {
            for x in 262..=265 {
                world.place(x, y, Material::Rock);
            }
        }
        let mut unit = Unit::new(0, 0, IVec2 { x: 258, y: 164 }, 100);
        unit.motion = Motion::Roped;
        unit.pos = FxVec2::new(Fx::from_raw(16908287), Fx::from_raw(10771856));
        let mut rope = Rope {
            unit: 0,
            anchors: vec![Anchor {
                cell: IVec2 { x: 266, y: 161 },
                hook: IVec2 { x: 265, y: 162 },
                side: 1,
            }],
            length: Fx::from_ratio(19, 2),
        };
        for _ in 0..600 {
            assert!(step_rope(
                &mut rope,
                &mut unit,
                &world,
                RopeControl::default()
            ));
            let cells: Vec<IVec2> = rope.anchors.iter().map(|anchor| anchor.cell).collect();
            assert_eq!(cells, [IVec2 { x: 266, y: 161 }, IVec2 { x: 266, y: 166 }]);
            assert!(clear_line(&world, cells[1], rope_center(&unit).floor()));
        }
        assert!(rope.length > Fx::from_int(11) && rope.length < Fx::from_int(12));
        let down = RopeControl {
            down: true,
            ..RopeControl::default()
        };
        for _ in 0..30 {
            assert!(step_rope(&mut rope, &mut unit, &world, down));
        }
        assert!(unit.pos.y > Fx::from_int(180), "{unit:?}");
    }

    #[test]
    fn the_rope_never_returns_to_the_previous_anchor() {
        let mut world = World::new(480, 270, 11);
        world.place(115, 110, Material::Rock);
        let base = Anchor {
            cell: IVec2 { x: 115, y: 109 },
            hook: IVec2 { x: 115, y: 110 },
            side: 0,
        };
        let last = Anchor {
            cell: IVec2 { x: 110, y: 110 },
            hook: IVec2 { x: 109, y: 110 },
            side: 1,
        };
        let mut rope = Rope {
            unit: 0,
            anchors: vec![base, last],
            length: Fx::from_int(40),
        };
        wrap(&mut rope, &world, IVec2 { x: 120, y: 110 });
        assert_eq!(rope.anchors, [base]);
    }

    #[test]
    fn a_buried_throw_costs_nothing() {
        let mut map = World::new(480, 270, 11);
        for y in 200..270 {
            for x in 0..480 {
                map.place(x, y, Material::Rock);
            }
        }
        let mut settings = GameSettings {
            units_per_player: 1,
            wind: false,
            ..GameSettings::default()
        };
        settings.ammo[WeaponKind::Grapple.index()] = 2;
        let spawns = [IVec2 { x: 200, y: 0 }, IVec2 { x: 300, y: 0 }];
        let mut game = Game::with_spawns(settings, 2, &map, 1, &spawns);
        for _ in 0..5000 {
            if game.phase() == Phase::Action {
                break;
            }
            game.step(&TickInput::default());
        }
        game.step(&TickInput {
            buttons: Buttons::empty(),
            commands: vec![Command::SelectWeapon(WeaponKind::Grapple)],
        });
        let index = usize::from(game.active_unit().expect("active unit"));
        let rect = game.units[index].rect();
        game.world.clear_bodies();
        for y in rect.min_y - 2..=rect.max_y {
            for x in rect.min_x - 2..=rect.max_x + 2 {
                game.world.place(x, y, Material::Sand);
            }
        }
        game.units[index].buried_ticks = 5;
        game.step(&TickInput {
            buttons: Buttons::FIRE,
            commands: Vec::new(),
        });
        assert!(game.rope().is_none());
        assert_eq!(game.ammo(index as u8, WeaponKind::Grapple), 2);
        assert_eq!(game.units[index].buried_ticks, 6);
    }
}
