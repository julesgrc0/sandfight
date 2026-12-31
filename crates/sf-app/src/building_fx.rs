use crate::battle_view::{BattleView, WorldFrame};
use crate::building_view::{PIVOT_ROW, barrel_line};
use crate::effects::{Discharge, DischargeEnd};
use crate::gfx::{color, draw_segment, faded};
use crate::graphics::ParticleLevel;
use crate::lightning::{arc_points, arc_seed, within_zone};
use crate::live_water::{GLOW_CELLS, Part, WATER_CORE, WATER_HALO, strokes};
use crate::particles::{DUST_COLORS, Grain, Particles};
use crate::shot_fx::SMOKE_COLORS;
use crate::theme::theme;
use raylib::prelude::*;
use sf_assets::palette_color;
use sf_core::{IRect, IVec2, hash32};
use sf_game::tuning::{INTERCEPT_TICKS, TESLA_INTERVAL_TICKS, TESLA_RADIUS, TICKS_PER_SECOND};
use sf_game::{Building, BuildingKind, Facing, Game, GameEvent, Hunt, Prey, Shot};
use sf_sim::World;
use std::f32::consts::{PI, TAU};

const BARREL_TURN_DEGREES_PER_SECOND: f32 = 150.0;
const SWEEP_DEGREES: f32 = 22.0;
const SWEEP_TICKS: u64 = 300;
const BALL_ROW: f32 = 3.0;
const DASH_CELLS: f32 = 3.0;
const DASH_PERIOD: f32 = 2.0 * DASH_CELLS;
const DASH_CELLS_PER_TICK: f32 = 0.25;
const DASH_THICKNESS: f32 = 0.6;
const LASER_ALPHA: (f32, f32) = (0.25, 0.8);
const REACH_ALPHA: (f32, f32) = (0.2, 0.6);
const ELECTRIC_BLUE: char = 'v';
const GLOW_WHITE: char = 'w';
const RETICLE_HALF: (f32, f32) = (13.0, 7.0);
const HUNT_RETICLE_HALF: f32 = 5.0;
const RETICLE_ARM: f32 = 3.0;
const RETICLE_THICKNESS: f32 = 0.8;
const BULLET_CELLS: f32 = 5.0;
const BULLET_CORE: f32 = 1.2;
const BULLET_HALO: f32 = 2.2;
const ARC_HALO: f32 = 1.4;
const ARC_CORE: f32 = 0.5;
const DISCHARGE_HALO: f32 = 2.6;
const DISCHARGE_CORE: f32 = 1.1;
const CHARGE_ARCS: f32 = 4.0;
const CHARGE_RADIUS: (f32, f32) = (4.0, 9.0);
const CHARGE_REACH: f32 = 0.85;
const MISSILE_THICKNESS: f32 = 2.4;
const MISSILE_LENGTH: f32 = 5.0;
const MISSILE_LOB: f32 = 0.6;
const SMOKE_LIFE: (f32, f32) = (0.8, 1.2);
const SMOKE_DRIFT: f32 = 2.0;
const SMOKE_PER_TICK: u32 = 2;
const SMOKE_CATCH_UP_TICKS: u64 = 4;
const PUFF_GRAINS: u32 = 12;
const PUFF_SPEED: f32 = 18.0;
const PUFF_DRAG: f32 = 3.0;
const CRACKLE_WINDOW_TICKS: u64 = 24;
const CRACKLE_TICKS: u64 = 8;
const CRACKLE_RARITY: u32 = 3;
const CRACKLE_NEAR: f32 = 3.0;
const CRACKLE_FAR: f32 = 5.9;
const CRACKLE_SPARKS: u32 = 2;
const SPARK_FALL: (f32, f32) = (4.0, 14.0);
const SPARK_SCATTER: f32 = 6.0;
const SPARK_LIFE: f32 = 0.5;
const COLUMN_PERIOD_TICKS: u64 = 96;
const COLUMN_TICKS: u64 = 12;
const COLUMN_HALF_WIDTH: f32 = 1.5;
const COLUMN_PIECE: f32 = 4.0;
const ANTENNA_TURN_TICKS: u64 = 120;
const ANTENNA_REACH: f32 = 3.0;
const ANTENNA_THICKNESS: f32 = 0.6;
const BLINK_TICKS: u64 = 60;
const LIGHT_CELLS: f32 = 1.2;
const TURRET_LIGHT: Point = (2.5, 4.5);
const INTERCEPTOR_LIGHT: Point = (3.5, 7.5);
const DUST_PER_SECOND: u64 = 6;
const DUST_SPEED: (f32, f32) = (20.0, 40.0);
const DUST_LIFE: (f32, f32) = (0.6, 1.2);
const FOUNDATION_DEPTH: i32 = 10;
const IDLE_CATCH_UP_TICKS: u64 = 4;

type Point = (f32, f32);

#[derive(Copy, Clone)]
struct Barrel {
    id: u8,
    previous: f32,
    angle: f32,
}

#[derive(Default)]
pub struct Barrels {
    barrels: Vec<Barrel>,
    tick: Option<u64>,
}

impl Barrels {
    pub(crate) fn observe(&mut self, game: &Game, animations: bool) -> u64 {
        let tick = game.tick();
        let elapsed = self.tick.map_or(0, |last| tick.saturating_sub(last));
        self.tick = Some(tick);
        let turrets = || {
            game.buildings()
                .iter()
                .filter(|building| building.kind == BuildingKind::Turret)
        };
        self.barrels
            .retain(|barrel| turrets().any(|turret| turret.id == barrel.id));
        for turret in turrets() {
            let target = turret.aim.map_or_else(
                || rest_angle(turret.facing, tick, animations),
                |aim| angle_between(pivot(turret), cell_middle(aim.x, aim.y)),
            );
            self.follow(turret.id, facing_angle(turret.facing), target, elapsed);
        }
        elapsed
    }

    fn follow(&mut self, id: u8, start: f32, target: f32, elapsed: u64) {
        let index = match self.barrels.iter().position(|barrel| barrel.id == id) {
            Some(index) => index,
            None => {
                self.barrels.push(Barrel {
                    id,
                    previous: start,
                    angle: start,
                });
                self.barrels.len() - 1
            }
        };
        if elapsed == 0 {
            return;
        }
        let step = (BARREL_TURN_DEGREES_PER_SECOND / TICKS_PER_SECOND as f32).to_radians();
        let barrel = &mut self.barrels[index];
        barrel.previous = turned(barrel.angle, target, step * (elapsed - 1) as f32);
        barrel.angle = turned(barrel.previous, target, step);
    }

    pub(crate) fn angle(&self, id: u8, blend: f32) -> Option<f32> {
        self.barrels
            .iter()
            .find(|barrel| barrel.id == id)
            .map(|barrel| {
                let step = gap(barrel.previous, barrel.angle);
                barrel.previous + step * blend.clamp(0.0, 1.0)
            })
    }
}

fn gap(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

fn turned(angle: f32, target: f32, max_step: f32) -> f32 {
    angle + gap(angle, target).clamp(-max_step, max_step)
}

pub(crate) fn facing_angle(facing: Facing) -> f32 {
    match facing {
        Facing::Right => 0.0,
        Facing::Left => PI,
    }
}

fn rest_angle(facing: Facing, tick: u64, animations: bool) -> f32 {
    let phase = if animations {
        (tick % SWEEP_TICKS) as f32 / SWEEP_TICKS as f32
    } else {
        0.0
    };
    facing_angle(facing) + SWEEP_DEGREES.to_radians() * (TAU * phase).sin()
}

fn angle_between(from: Point, to: Point) -> f32 {
    (to.1 - from.1).atan2(to.0 - from.0)
}

fn cell_middle(x: i32, y: i32) -> Point {
    (x as f32 + 0.5, y as f32 + 0.5)
}

fn pivot(building: &Building) -> Point {
    (
        building.center().x as f32 + 0.5,
        building.pos.y as f32 + PIVOT_ROW,
    )
}

pub(crate) fn muzzle_point(building: &Building, toward: Point) -> Point {
    barrel_line(building, angle_between(pivot(building), toward)).1
}

pub(crate) fn tesla_ball(tower: &Building) -> Point {
    (tower.center().x as f32 + 0.5, tower.pos.y as f32 + BALL_ROW)
}

pub(crate) fn tesla_zone(tower: &Building) -> Point {
    let center = tower.center();
    cell_middle(center.x, center.y)
}

fn zone_arc(zone: Point, halo: f32, points: &[Point]) -> Vec<Point> {
    within_zone(zone, TESLA_RADIUS as f32 - halo / 2.0, points)
}

fn in_zone(zone: Point, at: Point) -> bool {
    span(zone, at) <= TESLA_RADIUS as f32 + 1e-3
}

fn link_arc(zone: Point, from: Point, to: Point, seed: u32, halo: f32) -> Option<Vec<Point>> {
    in_zone(zone, to).then(|| zone_arc(zone, halo, &arc_points(from, to, seed)))
}

pub(crate) fn surface_strike(cells: &[IVec2], ball: Point, zone: Point) -> Option<Point> {
    cells
        .iter()
        .map(|cell| cell_middle(cell.x, cell.y))
        .filter(|&at| in_zone(zone, at))
        .min_by(|&near, &far| span(ball, near).total_cmp(&span(ball, far)))
}

pub(crate) fn water_striker(events: &[GameEvent], charged: &[IVec2]) -> Option<u8> {
    let at = events
        .iter()
        .position(|event| matches!(event, GameEvent::WaterCharged { cells } if cells == charged))?;
    events[..at].iter().rev().find_map(|event| match *event {
        GameEvent::Electrified {
            building,
            through_water: true,
            ..
        } => Some(building),
        _ => None,
    })
}

fn between(from: Point, to: Point, share: f32) -> Point {
    (
        from.0 + (to.0 - from.0) * share,
        from.1 + (to.1 - from.1) * share,
    )
}

fn span(from: Point, to: Point) -> f32 {
    (to.0 - from.0).hypot(to.1 - from.1)
}

fn dashes(from: Point, to: Point, shift: f32) -> impl Iterator<Item = (Point, Point)> {
    let length = span(from, to).max(f32::EPSILON);
    let first = shift.rem_euclid(DASH_PERIOD) - DASH_PERIOD;
    let count = ((length - first) / DASH_PERIOD).ceil().max(0.0) as u32;
    (0..count).filter_map(move |index| {
        let start = first + index as f32 * DASH_PERIOD;
        let (near, far) = (start.max(0.0), (start + DASH_CELLS).min(length));
        (far > near).then(|| {
            (
                between(from, to, near / length),
                between(from, to, far / length),
            )
        })
    })
}

fn laser_alpha(charge: f32) -> f32 {
    LASER_ALPHA.0 + (LASER_ALPHA.1 - LASER_ALPHA.0) * charge
}

fn reach_alpha(charge: f32) -> f32 {
    REACH_ALPHA.0 + (REACH_ALPHA.1 - REACH_ALPHA.0) * charge
}

fn dashed_circle(center: Point, radius: f32) -> impl Iterator<Item = (Point, Point)> {
    let count = (TAU * radius / DASH_PERIOD).floor().max(1.0) as u32;
    let at = move |turn: f32| {
        let (sin, cos) = (TAU * turn).sin_cos();
        (center.0 + radius * cos, center.1 + radius * sin)
    };
    (0..count).map(move |index| {
        let start = index as f32 / count as f32;
        (at(start), at(start + 0.5 / count as f32))
    })
}

fn reticle_half(charge: f32) -> f32 {
    RETICLE_HALF.0 + (RETICLE_HALF.1 - RETICLE_HALF.0) * charge
}

fn reticle_corners(center: Point, half: f32) -> impl Iterator<Item = (Point, Point)> {
    [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]
        .into_iter()
        .flat_map(move |(x, y): (f32, f32)| {
            let corner = (center.0 + x * half, center.1 + y * half);
            [
                (corner, (corner.0 - x * RETICLE_ARM, corner.1)),
                (corner, (corner.0, corner.1 - y * RETICLE_ARM)),
            ]
        })
}

fn aim_dashes(
    pivot: Point,
    tip: Point,
    target: Point,
    shift: f32,
) -> impl Iterator<Item = (Point, Point)> {
    let beyond = span(pivot, target) > span(pivot, tip);
    beyond
        .then(|| dashes(tip, target, shift))
        .into_iter()
        .flatten()
}

fn shot_progress(shot: Shot, alpha: f32) -> f32 {
    let flown = shot.flight.saturating_sub(shot.ticks) as f32 + alpha;
    (flown / shot.flight.max(1) as f32).clamp(0.0, 1.0)
}

fn bullet_segment(muzzle: Point, prey: Point, progress: f32) -> (Point, Point) {
    let length = span(muzzle, prey).max(f32::EPSILON);
    let back = (progress - BULLET_CELLS / length).max(0.0);
    (between(muzzle, prey, back), between(muzzle, prey, progress))
}

fn charge_share(building: &Building, alpha: f32) -> f32 {
    let full = building.kind.charge_ticks().max(1);
    let since = match building.kind {
        BuildingKind::Tesla if building.charge > 0 => {
            TESLA_INTERVAL_TICKS.saturating_sub(building.clock) as f32 + alpha
        }
        _ => 0.0,
    };
    ((building.charge as f32 + since) / full as f32).clamp(0.0, 1.0)
}

fn charge_tip(ball: Point, aim: Point, charge: f32) -> Point {
    between(ball, aim, CHARGE_REACH * charge)
}

fn crackle(from: Point, to: Point, seed: u32) -> [Point; 3] {
    let middle = between(from, to, 0.5);
    let length = span(from, to).max(f32::EPSILON);
    let lean = (hash32(seed, 3, 5) % 1024) as f32 / 1023.0 - 0.5;
    let bend = lean * length * 0.8;
    let normal = (-(to.1 - from.1) / length, (to.0 - from.0) / length);
    [
        from,
        (middle.0 + normal.0 * bend, middle.1 + normal.1 * bend),
        to,
    ]
}

pub(crate) struct Flight {
    pub(crate) tail: Point,
    pub(crate) head: Point,
}

pub(crate) fn missile_flight(tower: &Building, hunt: Hunt, target: Point, alpha: f32) -> Flight {
    let launch = (tower.center().x as f32 + 0.5, tower.pos.y as f32);
    let control = (launch.0, launch.1 - MISSILE_LOB * span(launch, target));
    let steps = INTERCEPT_TICKS.saturating_sub(1).max(1) as f32;
    let flown = INTERCEPT_TICKS.saturating_sub(hunt.ticks) as f32 + alpha;
    let share = (flown / steps).clamp(0.0, 1.0);
    let rise = between(launch, control, share);
    let fall = between(control, target, share);
    let head = between(rise, fall, share);
    let along = span(rise, fall).max(f32::EPSILON);
    let length = MISSILE_LENGTH.min(span(launch, head));
    Flight {
        tail: between(head, rise, length / along),
        head,
    }
}

fn smoke(particles: &mut Particles, at: Point, speed: f32, drag: f32, level: ParticleLevel) {
    let tint = SMOKE_COLORS[usize::from(particles.roll(0.0, 1.0) > 0.5)];
    let grain = Grain {
        x: at.0,
        y: at.1,
        vx: particles.roll(-speed, speed),
        vy: particles.roll(-speed, speed),
        age: 0.0,
        life: particles.roll(SMOKE_LIFE.0, SMOKE_LIFE.1),
        tint,
        weight: 0.0,
        drag,
        size: 1,
    };
    particles.emit(grain, level);
}

pub(crate) fn launch_puff(particles: &mut Particles, tower: &Building, level: ParticleLevel) {
    let top = (tower.center().x as f32 + 0.5, tower.pos.y as f32);
    for _ in 0..PUFF_GRAINS {
        smoke(particles, top, PUFF_SPEED, PUFF_DRAG, level);
    }
}

fn hunts(game: &Game) -> impl Iterator<Item = (&Building, Hunt, Point, usize)> {
    game.projectiles()
        .iter()
        .enumerate()
        .filter_map(|(index, projectile)| {
            let hunt = projectile.hunted?;
            let tower = game
                .buildings()
                .iter()
                .find(|building| building.id == hunt.building)?;
            let cell = projectile.pos.floor();
            Some((tower, hunt, cell_middle(cell.x, cell.y), index))
        })
}

pub(crate) fn smoke_missiles(
    game: &Game,
    elapsed: u64,
    particles: &mut Particles,
    level: ParticleLevel,
) {
    for (tower, hunt, target, _) in hunts(game) {
        for late in 0..elapsed.min(SMOKE_CATCH_UP_TICKS) {
            let flight = missile_flight(tower, hunt, target, -(late as f32));
            for _ in 0..SMOKE_PER_TICK {
                smoke(particles, flight.tail, SMOKE_DRIFT, 0.0, level);
            }
        }
    }
}

fn crackle_at(tick: u64, id: u8) -> Option<(Point, Point)> {
    let window = (tick / CRACKLE_WINDOW_TICKS) as u32;
    let id = u32::from(id);
    if tick % CRACKLE_WINDOW_TICKS >= CRACKLE_TICKS
        || !hash32(window, id, 11).is_multiple_of(CRACKLE_RARITY)
    {
        return None;
    }
    let point = |salt: u32| {
        let draw = hash32(window, id, salt);
        let angle = TAU * (draw % 360) as f32 / 360.0;
        let share = ((draw >> 10) % 1024) as f32 / 1023.0;
        let radius = CRACKLE_NEAR + (CRACKLE_FAR - CRACKLE_NEAR) * share;
        (radius * angle.cos(), radius * angle.sin())
    };
    Some((point(13), point(17)))
}

fn column_progress(tick: u64, id: u8) -> Option<f32> {
    let shifted = tick + u64::from(hash32(u32::from(id), 0, 19)) % COLUMN_PERIOD_TICKS;
    let phase = shifted % COLUMN_PERIOD_TICKS;
    (phase < COLUMN_TICKS).then(|| phase as f32 / COLUMN_TICKS as f32)
}

fn antenna_half(tick: u64, animations: bool) -> f32 {
    if !animations {
        return ANTENNA_REACH;
    }
    let turn = (tick % ANTENNA_TURN_TICKS) as f32 / ANTENNA_TURN_TICKS as f32;
    ANTENNA_REACH * (TAU * turn).cos().abs()
}

fn light_lit(tick: u64, animations: bool) -> bool {
    !animations || tick % BLINK_TICKS < BLINK_TICKS / 2
}

fn foundation_depth(world: &World, x: i32, top: i32) -> i32 {
    (0..FOUNDATION_DEPTH)
        .take_while(|&down| world.in_bounds(x, top + down) && !world.is_blocking(x, top + down))
        .count() as i32
}

fn foundations(world: &World, base: IRect) -> impl Iterator<Item = (i32, i32)> + '_ {
    (base.min_x..=base.max_x)
        .map(move |x| (x, foundation_depth(world, x, base.max_y + 1)))
        .filter(|&(_, depth)| depth > 0)
}

fn dust_due(tick: u64) -> bool {
    tick.is_multiple_of(u64::from(TICKS_PER_SECOND) / DUST_PER_SECOND)
}

pub(crate) fn emit_idle(
    game: &Game,
    elapsed: u64,
    particles: &mut Particles,
    level: ParticleLevel,
) {
    let now = game.tick();
    for tick in (0..elapsed.min(IDLE_CATCH_UP_TICKS)).map(|late| now.saturating_sub(late)) {
        for building in game.buildings() {
            match building.kind {
                BuildingKind::Tesla if tick.is_multiple_of(CRACKLE_WINDOW_TICKS) => {
                    drop_sparks(particles, building, tick, level);
                }
                BuildingKind::Fan if dust_due(tick) => {
                    blow_dust(particles, building.wind_zone(game.world()), building, level);
                }
                _ => {}
            }
        }
    }
}

fn drop_sparks(particles: &mut Particles, tower: &Building, tick: u64, level: ParticleLevel) {
    let Some(((x, y), _)) = crackle_at(tick, tower.id) else {
        return;
    };
    let Some(tint) = palette_color('u') else {
        return;
    };
    let ball = tesla_ball(tower);
    for _ in 0..CRACKLE_SPARKS {
        let grain = Grain {
            x: ball.0 + x,
            y: ball.1 + y,
            vx: particles.roll(-SPARK_SCATTER, SPARK_SCATTER),
            vy: particles.roll(SPARK_FALL.0, SPARK_FALL.1),
            age: 0.0,
            life: SPARK_LIFE,
            tint,
            weight: 1.0,
            drag: 0.0,
            size: 1,
        };
        particles.emit(grain, level);
    }
}

fn blow_dust(particles: &mut Particles, zone: IRect, fan: &Building, level: ParticleLevel) {
    if zone.is_empty() {
        return;
    }
    let grain = Grain {
        x: particles.roll(zone.min_x as f32, zone.max_x as f32 + 1.0),
        y: particles.roll(zone.min_y as f32, zone.max_y as f32 + 1.0),
        vx: fan.facing.sign() as f32 * particles.roll(DUST_SPEED.0, DUST_SPEED.1),
        vy: 0.0,
        age: 0.0,
        life: particles.roll(DUST_LIFE.0, DUST_LIFE.1),
        tint: DUST_COLORS[usize::from(particles.roll(0.0, 1.0) > 0.5)],
        weight: 0.0,
        drag: 0.0,
        size: 1,
    };
    particles.emit(grain, level);
}

struct Canvas<'a, D: RaylibDraw, F: Fn(Point) -> Vector2> {
    d: &'a mut D,
    zoom: f32,
    on_screen: &'a F,
}

impl<D: RaylibDraw, F: Fn(Point) -> Vector2> Canvas<'_, D, F> {
    fn line(&mut self, from: Point, to: Point, cells: f32, tint: Color) {
        let (from, to) = ((self.on_screen)(from), (self.on_screen)(to));
        draw_segment(self.d, from, to, (cells * self.zoom).max(1.0), tint);
    }

    fn arc(&mut self, points: &[Point], halo: f32, core: f32) {
        for (key, thickness) in [('v', halo), ('w', core)] {
            let Some(tint) = palette_color(key) else {
                continue;
            };
            for pair in points.windows(2) {
                self.line(pair[0], pair[1], thickness, color(tint));
            }
        }
    }

    fn reticle(&mut self, center: Point, half: f32, tint: Color) {
        for (from, to) in reticle_corners(center, half) {
            self.line(from, to, RETICLE_THICKNESS, tint);
        }
    }
}

fn prey_center(frame: &WorldFrame, prey: Prey) -> Option<Point> {
    let game = frame.game;
    let (rect, lead) = match prey {
        Prey::Unit(id) => {
            let unit = game.units().iter().find(|unit| unit.id == id)?;
            let lead = frame.blend.map_or((0.0, 0.0), |blend| {
                blend.motion.unit_lead(unit, blend.alpha)
            });
            (unit.rect(), lead)
        }
        Prey::Vehicle(id) => {
            let vehicle = game.vehicles().iter().find(|vehicle| vehicle.id == id)?;
            let lead = frame.blend.map_or((0.0, 0.0), |blend| {
                blend.motion.vehicle_lead(vehicle, blend.alpha)
            });
            (vehicle.rect(), lead)
        }
    };
    Some((
        (rect.min_x + rect.max_x + 1) as f32 / 2.0 + lead.0,
        (rect.min_y + rect.max_y + 1) as f32 / 2.0 + lead.1,
    ))
}

fn draw_tesla_idle<D: RaylibDraw, F: Fn(Point) -> Vector2>(
    canvas: &mut Canvas<D, F>,
    tower: &Building,
    tick: u64,
) {
    let ball = tesla_ball(tower);
    if let Some((from, to)) = crackle_at(tick, tower.id) {
        let from = (ball.0 + from.0, ball.1 + from.1);
        let to = (ball.0 + to.0, ball.1 + to.1);
        let seed = arc_seed(tick, true);
        canvas.arc(&crackle(from, to, seed), ARC_CORE * 2.0, ARC_CORE);
    }
    if let Some(progress) = column_progress(tick, tower.id) {
        let foot = tower.rect().max_y as f32;
        let top = ball.1 + (foot - ball.1 - COLUMN_PIECE) * progress;
        let lean = if arc_seed(tick, true).is_multiple_of(2) {
            COLUMN_HALF_WIDTH
        } else {
            -COLUMN_HALF_WIDTH
        };
        let points = [
            (ball.0, top),
            (ball.0 + lean, top + COLUMN_PIECE / 2.0),
            (ball.0, top + COLUMN_PIECE),
        ];
        canvas.arc(&points, ARC_CORE * 2.0, ARC_CORE);
    }
}

fn draw_idle<D: RaylibDraw, F: Fn(Point) -> Vector2>(
    canvas: &mut Canvas<D, F>,
    frame: &WorldFrame,
    building: &Building,
) {
    let tick = frame.game.tick();
    let lit = light_lit(tick, frame.animations);
    let corner = (building.pos.x as f32, building.pos.y as f32);
    let light = |at: Point| (corner.0 + at.0, corner.1 + at.1);
    match building.kind {
        BuildingKind::Turret if lit => {
            if let Some(green) = palette_color('b') {
                let (x, y) = light(TURRET_LIGHT);
                canvas.line((x, y), (x + LIGHT_CELLS, y), LIGHT_CELLS, color(green));
            }
        }
        BuildingKind::Interceptor => {
            let middle = building.center().x as f32 + 0.5;
            let half = antenna_half(tick, frame.animations);
            let top = corner.1 - 1.0;
            let ink = color(theme().text);
            canvas.line((middle, top), (middle, corner.1), ANTENNA_THICKNESS, ink);
            canvas.line(
                (middle - half, top),
                (middle + half, top),
                ANTENNA_THICKNESS,
                ink,
            );
            if lit {
                let (x, y) = light(INTERCEPTOR_LIGHT);
                let tint = color(theme().accent);
                canvas.line((x, y), (x + LIGHT_CELLS, y), LIGHT_CELLS, tint);
            }
        }
        BuildingKind::Tesla if frame.animations => draw_tesla_idle(canvas, building, tick),
        BuildingKind::Turret | BuildingKind::Tesla | BuildingKind::Fan => {}
    }
}

impl BattleView {
    pub(crate) fn draw_foundations(
        &self,
        d: &mut impl RaylibDraw,
        frame: &WorldFrame,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        let (Some(fill), Some(edge)) = (palette_color('o'), palette_color('k')) else {
            return;
        };
        let zoom = frame.camera.zoom;
        let origin = to_screen((0, 0));
        let on_screen =
            |(x, y): Point| Vector2::new(origin.0 as f32 + x * zoom, origin.1 as f32 + y * zoom);
        let mut canvas = Canvas {
            d,
            zoom,
            on_screen: &on_screen,
        };
        let grounded = frame.game.buildings().iter().filter(|b| b.grounded);
        for building in grounded {
            for (x, depth) in foundations(frame.game.world(), building.rect()) {
                let middle = x as f32 + 0.5;
                let top = (building.rect().max_y + 1) as f32;
                let foot = top + depth as f32;
                canvas.line((middle, top), (middle, foot), 1.0, color(fill));
                canvas.line((middle, foot - 1.0), (middle, foot), 1.0, color(edge));
            }
        }
    }

    pub(crate) fn draw_building_attacks(
        &self,
        d: &mut impl RaylibDraw,
        frame: &WorldFrame,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        let zoom = frame.camera.zoom;
        let origin = to_screen((0, 0));
        let on_screen =
            |(x, y): Point| Vector2::new(origin.0 as f32 + x * zoom, origin.1 as f32 + y * zoom);
        let mut canvas = Canvas {
            d,
            zoom,
            on_screen: &on_screen,
        };
        let alpha = frame.blend.map_or(0.0, |blend| blend.alpha);
        for building in frame.game.buildings() {
            draw_idle(&mut canvas, frame, building);
            match building.kind {
                BuildingKind::Turret => draw_turret_attack(&mut canvas, frame, building, alpha),
                BuildingKind::Tesla => draw_tesla_attack(&mut canvas, frame, building, alpha),
                BuildingKind::Interceptor | BuildingKind::Fan => {}
            }
        }
        for discharge in frame.effects.discharges() {
            draw_discharge(&mut canvas, frame, discharge);
        }
        draw_live_water(&mut canvas, frame);
        draw_missiles(&mut canvas, frame, alpha);
    }
}

fn draw_turret_attack<D: RaylibDraw, F: Fn(Point) -> Vector2>(
    canvas: &mut Canvas<D, F>,
    frame: &WorldFrame,
    turret: &Building,
    alpha: f32,
) {
    if let Some(aim) = turret.aim {
        let target = cell_middle(aim.x, aim.y);
        let charge = charge_share(turret, alpha);
        let angle = barrel_angle(frame, turret);
        let (pivot, tip) = barrel_line(turret, angle);
        let shift = if frame.animations {
            (frame.game.tick() as f32 + alpha) * DASH_CELLS_PER_TICK
        } else {
            0.0
        };
        let tint = color(faded(theme().danger, laser_alpha(charge)));
        for (from, to) in aim_dashes(pivot, tip, target, shift) {
            canvas.line(from, to, DASH_THICKNESS, tint);
        }
        canvas.reticle(target, reticle_half(charge), color(theme().danger));
    }
    for &shot in &turret.shots {
        let Some(prey) = prey_center(frame, shot.prey) else {
            continue;
        };
        let muzzle = muzzle_point(turret, prey);
        let (tail, head) = bullet_segment(muzzle, prey, shot_progress(shot, alpha));
        canvas.line(tail, head, BULLET_HALO, color(theme().accent));
        canvas.line(tail, head, BULLET_CORE, color(theme().text));
    }
}

fn draw_tesla_attack<D: RaylibDraw, F: Fn(Point) -> Vector2>(
    canvas: &mut Canvas<D, F>,
    frame: &WorldFrame,
    tower: &Building,
    alpha: f32,
) {
    let game = frame.game;
    let ball = tesla_ball(tower);
    let zone = tesla_zone(tower);
    let seed = arc_seed(game.tick(), frame.animations);
    let victims = game
        .units()
        .iter()
        .filter(|unit| unit.alive && unit.shocked() && tower.struck.contains(&unit.id));
    for unit in victims {
        let center = unit.center();
        let to = cell_middle(center.x, center.y);
        if let Some(arc) = link_arc(zone, ball, to, seed ^ u32::from(unit.id), ARC_HALO) {
            canvas.arc(&arc, ARC_HALO, ARC_CORE);
        }
    }
    let Some(aim) = tower.aim else {
        return;
    };
    let charge = charge_share(tower, alpha);
    let count = 1 + (CHARGE_ARCS * charge).round() as u32;
    let radius = CHARGE_RADIUS.0 + (CHARGE_RADIUS.1 - CHARGE_RADIUS.0) * charge;
    for index in 0..count {
        let draw = hash32(seed, index, u32::from(tower.id));
        let angle = TAU * (draw % 360) as f32 / 360.0;
        let to = (ball.0 + radius * angle.cos(), ball.1 + radius * angle.sin());
        canvas.arc(
            &zone_arc(zone, ARC_HALO, &crackle(ball, to, draw)),
            ARC_HALO,
            ARC_CORE,
        );
    }
    let target = cell_middle(aim.x, aim.y);
    let tip = charge_tip(ball, target, charge);
    let feeler = zone_arc(zone, ARC_CORE, &arc_points(ball, tip, seed));
    canvas.arc(&feeler, ARC_CORE, ARC_CORE / 2.0);
    let Some(blue) = palette_color(ELECTRIC_BLUE) else {
        return;
    };
    canvas.reticle(target, reticle_half(charge), color(blue));
    let tint = color(faded(blue, reach_alpha(charge)));
    for (from, to) in dashed_circle(zone, TESLA_RADIUS as f32) {
        canvas.line(from, to, DASH_THICKNESS, tint);
    }
}

fn draw_discharge<D: RaylibDraw, F: Fn(Point) -> Vector2>(
    canvas: &mut Canvas<D, F>,
    frame: &WorldFrame,
    discharge: &Discharge,
) {
    let seed = arc_seed(frame.game.tick(), frame.animations);
    let arc = match discharge.to {
        DischargeEnd::Unit(id) => {
            let victim = frame.game.units().iter().find(|unit| unit.id == id);
            let linked = victim.is_some_and(|unit| {
                let center = unit.center();
                in_zone(discharge.zone, cell_middle(center.x, center.y))
            });
            prey_center(frame, Prey::Unit(id))
                .filter(|_| linked)
                .map(|to| {
                    let points = arc_points(discharge.from, to, seed);
                    zone_arc(discharge.zone, DISCHARGE_HALO, &points)
                })
        }
        DischargeEnd::Water(to) => {
            link_arc(discharge.zone, discharge.from, to, seed, DISCHARGE_HALO)
        }
    };
    if let Some(arc) = arc {
        canvas.arc(&arc, DISCHARGE_HALO, DISCHARGE_CORE);
    }
}

fn draw_live_water<D: RaylibDraw, F: Fn(Point) -> Vector2>(
    canvas: &mut Canvas<D, F>,
    frame: &WorldFrame,
) {
    let Some(white) = palette_color(GLOW_WHITE) else {
        return;
    };
    let seed = arc_seed(frame.game.tick(), frame.animations);
    for charge in frame.effects.live_water() {
        for stroke in strokes(charge, seed, frame.animations) {
            match stroke.part {
                Part::Glow => {
                    let tint = color(faded(white, stroke.alpha));
                    canvas.line(stroke.from, stroke.to, GLOW_CELLS, tint);
                }
                Part::Current => {
                    canvas.arc(&[stroke.from, stroke.to], WATER_HALO, WATER_CORE);
                }
                Part::Spark => {
                    canvas.arc(&[stroke.from, stroke.to], ARC_HALO, ARC_CORE);
                }
            }
        }
    }
}

fn draw_missiles<D: RaylibDraw, F: Fn(Point) -> Vector2>(
    canvas: &mut Canvas<D, F>,
    frame: &WorldFrame,
    alpha: f32,
) {
    for (tower, hunt, cell, index) in hunts(frame.game) {
        let lead = frame.blend.map_or((0.0, 0.0), |blend| {
            blend
                .motion
                .projectile_lead(&frame.game.projectiles()[index], blend.alpha)
        });
        let target = (cell.0 + lead.0, cell.1 + lead.1);
        let flight = missile_flight(tower, hunt, target, alpha);
        let outline = MISSILE_THICKNESS + 2.0 / canvas.zoom;
        let edge = color(theme().background);
        canvas.line(flight.tail, flight.head, outline, edge);
        let fire = color(theme().accent);
        canvas.line(flight.tail, flight.head, MISSILE_THICKNESS, fire);
        canvas.reticle(target, HUNT_RETICLE_HALF, color(theme().danger));
    }
}

pub(crate) fn barrel_angle(frame: &WorldFrame, building: &Building) -> f32 {
    let blend = frame.blend.map_or(1.0, |blend| blend.alpha);
    frame
        .effects
        .barrels()
        .angle(building.id, blend)
        .unwrap_or_else(|| facing_angle(building.facing))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_core::IVec2;
    use sf_sim::Material;

    fn tower(kind: BuildingKind) -> Building {
        Building {
            id: 0,
            kind,
            owner: 0,
            pos: IVec2 { x: 100, y: 50 },
            facing: Facing::Right,
            hp: 50,
            charges: 5,
            turns_left: 0,
            clock: 0,
            alert: 0,
            grounded: true,
            struck: Vec::new(),
            aim: None,
            charge: 0,
            shots: Vec::new(),
        }
    }

    #[test]
    fn the_crackles_stay_by_the_ball_and_change_over_time() {
        let mut seen = Vec::new();
        for tick in 0..2400 {
            let Some((from, to)) = crackle_at(tick, 0) else {
                continue;
            };
            for point in [from, to] {
                assert!(span((0.0, 0.0), point) < 6.0);
                assert!(span((0.0, 0.0), point) >= CRACKLE_NEAR - 1e-3);
            }
            if !seen.contains(&(from, to)) {
                seen.push((from, to));
            }
        }
        assert!(seen.len() > 10);
        assert!((0..COLUMN_PERIOD_TICKS).any(|tick| column_progress(tick, 0).is_some()));
    }

    fn far(from: Point, degrees: u32, distance: f32) -> Point {
        let (sin, cos) = (degrees as f32).to_radians().sin_cos();
        (from.0 + distance * cos, from.1 + distance * sin)
    }

    #[test]
    fn no_arc_leaves_the_zone() {
        let tesla = tower(BuildingKind::Tesla);
        let (zone, ball) = (tesla_zone(&tesla), tesla_ball(&tesla));
        let centre = tesla.center();
        assert_eq!(zone, cell_middle(centre.x, centre.y));
        let reach = TESLA_RADIUS as f32;
        let mut victims: Vec<Point> = (0..360)
            .step_by(15)
            .map(|degrees| far(zone, degrees, reach))
            .collect();
        victims.extend([
            (zone.0, zone.1 - reach),
            (zone.0, zone.1 + reach),
            (zone.0 + 80.0, zone.1),
        ]);
        for (seed, halo) in (0..200).flat_map(|seed| [(seed, ARC_HALO), (seed, DISCHARGE_HALO)]) {
            for &victim in &victims {
                let arcs = [
                    link_arc(zone, ball, victim, seed, halo),
                    Some(zone_arc(zone, halo, &arc_points(ball, victim, seed))),
                    Some(zone_arc(zone, halo, &crackle(ball, victim, seed))),
                ];
                for point in arcs.into_iter().flatten().flatten() {
                    let outer = span(zone, point) + halo / 2.0;
                    assert!(outer <= reach + 0.01, "{seed} {victim:?} {point:?}");
                }
            }
        }
    }

    #[test]
    fn a_victim_out_of_the_zone_is_no_longer_linked() {
        let tesla = tower(BuildingKind::Tesla);
        let (zone, ball) = (tesla_zone(&tesla), tesla_ball(&tesla));
        let near = (zone.0 + 30.0, zone.1);
        let arc = link_arc(zone, ball, near, 3, ARC_HALO).expect("a victim in the zone");
        assert_eq!((arc.first(), arc.last()), (Some(&ball), Some(&near)));
        assert_eq!(
            link_arc(zone, ball, (zone.0 + 45.5, zone.1), 3, ARC_HALO),
            None
        );
        assert_eq!(
            link_arc(zone, ball, (zone.0 + 80.0, zone.1), 3, ARC_HALO),
            None
        );
    }

    #[test]
    fn a_strike_through_water_lands_on_the_surface() {
        let tesla = tower(BuildingKind::Tesla);
        let (zone, ball) = (tesla_zone(&tesla), tesla_ball(&tesla));
        let cell = |x, y| IVec2 { x, y };
        let cells = [cell(160, 66), cell(130, 66), cell(115, 66), cell(70, 40)];
        assert_eq!(surface_strike(&cells, ball, zone), Some((115.5, 66.5)));
        assert_eq!(surface_strike(&[cell(200, 66)], ball, zone), None);
        assert_eq!(surface_strike(&[], ball, zone), None);
    }

    #[test]
    fn each_charged_water_belongs_to_the_tower_that_struck_it() {
        let zapped = |building, through_water| GameEvent::Electrified {
            building,
            unit: building,
            through_water,
        };
        let charged = |x| GameEvent::WaterCharged {
            cells: vec![IVec2 { x, y: 0 }],
        };
        let events = [
            zapped(1, true),
            charged(1),
            zapped(2, true),
            zapped(3, false),
            charged(2),
        ];
        assert_eq!(water_striker(&events, &[IVec2 { x: 1, y: 0 }]), Some(1));
        assert_eq!(water_striker(&events, &[IVec2 { x: 2, y: 0 }]), Some(2));
        assert_eq!(water_striker(&events[3..], &[IVec2 { x: 2, y: 0 }]), None);
    }

    #[test]
    fn a_target_closer_than_the_muzzle_draws_no_backward_dash() {
        let (pivot, tip) = ((10.0, 10.0), (21.0, 10.0));
        for target in [(14.0, 10.0), (21.0, 10.0), (10.0, 10.0), (10.0, 18.0)] {
            assert_eq!(aim_dashes(pivot, tip, target, 0.0).count(), 0, "{target:?}");
        }
        let far: Vec<_> = aim_dashes(pivot, tip, (60.0, 10.0), 0.0).collect();
        assert!(!far.is_empty());
        assert!(
            far.iter()
                .all(|(from, to)| from.0 >= tip.0 && to.0 > from.0)
        );
    }

    #[test]
    fn nothing_idles_without_animations() {
        for tick in 0..400 {
            assert_eq!(antenna_half(tick, false), ANTENNA_REACH);
            assert!(light_lit(tick, false));
        }
        assert_ne!(antenna_half(0, true), antenna_half(30, true));
        assert_ne!(light_lit(0, true), light_lit(30, true));
        assert_eq!((0..60).filter(|&tick| dust_due(tick)).count(), 6);
    }

    #[test]
    fn the_foundations_fill_the_gap_of_a_slope_up_to_ten_cells() {
        let mut world = World::new(40, 60, 1);
        for x in 0..6 {
            for y in 20 + 3 * x..60 {
                world.place(10 + x, y, Material::Rock);
            }
        }
        let base = IRect::new(10, 8, 16, 19);
        let filled: Vec<(i32, i32)> = foundations(&world, base).collect();
        assert_eq!(
            filled,
            [(11, 3), (12, 6), (13, 9), (14, 10), (15, 10), (16, 10)]
        );
    }

    #[test]
    fn the_barrel_turns_slowly_and_ends_on_its_target() {
        let mut barrels = Barrels::default();
        let target = 2.5;
        let mut before = 0.0;
        for _ in 0..TICKS_PER_SECOND {
            barrels.follow(0, 0.0, target, 1);
            let now = barrels.angle(0, 1.0).unwrap();
            let most = BARREL_TURN_DEGREES_PER_SECOND.to_radians() / TICKS_PER_SECOND as f32;
            assert!(now - before <= most + 1e-4);
            before = now;
        }
        assert!((before - target).abs() < 1e-4);
    }

    #[test]
    fn the_barrel_takes_the_shortest_way_around() {
        assert!(turned(3.0, -3.0, 0.1) > 3.0);
    }

    #[test]
    fn a_resting_barrel_sweeps_around_its_facing() {
        let limit = SWEEP_DEGREES.to_radians() + 1e-4;
        for facing in [Facing::Right, Facing::Left] {
            for tick in 0..SWEEP_TICKS {
                assert!((rest_angle(facing, tick, true) - facing_angle(facing)).abs() <= limit);
                assert_eq!(rest_angle(facing, tick, false), facing_angle(facing));
            }
        }
        assert_ne!(
            rest_angle(Facing::Right, 0, true),
            rest_angle(Facing::Right, SWEEP_TICKS / 4, true)
        );
    }

    #[test]
    fn the_dashes_stay_between_their_ends_and_scroll() {
        for shift in [0.0, 1.5, 4.0, 17.0] {
            for (from, to) in dashes((10.0, 0.0), (41.0, 0.0), shift) {
                assert!(from.0 >= 10.0 && to.0 <= 41.0 + 1e-3 && from.0 < to.0);
            }
        }
        let first = |shift| dashes((0.0, 0.0), (30.0, 0.0), shift).next();
        assert_ne!(first(0.0), first(1.0));
    }

    #[test]
    fn the_reticle_closes_in_as_the_lock_builds() {
        assert_eq!((reticle_half(0.0), reticle_half(1.0)), (13.0, 7.0));
        assert!(reticle_half(0.5) < reticle_half(0.25));
        assert!(laser_alpha(1.0) > laser_alpha(0.0));
        assert_eq!(reticle_corners((0.0, 0.0), 7.0).count(), 8);
    }

    #[test]
    fn a_bullet_leaves_the_muzzle_and_reaches_its_prey() {
        let (muzzle, prey) = ((0.0, 0.0), (40.0, 0.0));
        let shot = |ticks| Shot {
            prey: Prey::Unit(0),
            ticks,
            flight: 10,
        };
        let start = bullet_segment(muzzle, prey, shot_progress(shot(10), 0.0));
        assert_eq!(start, (muzzle, muzzle));
        let end = bullet_segment(muzzle, prey, shot_progress(shot(1), 1.0));
        assert_eq!(end, ((35.0, 0.0), prey));
    }

    #[test]
    fn the_reach_of_a_charging_tower_shows_stronger_as_it_charges() {
        assert_eq!(reach_alpha(0.0), 0.2);
        assert!((reach_alpha(0.5) - 0.4).abs() < 1e-5);
        assert!((reach_alpha(1.0) - 0.6).abs() < 1e-5);
        let dashes: Vec<_> = dashed_circle((10.0, 20.0), 45.0).collect();
        assert_eq!(dashes.len(), 47);
        for (from, to) in dashes {
            for point in [from, to] {
                assert!((span((10.0, 20.0), point) - 45.0).abs() < 1e-3);
            }
            assert!(span(from, to) > 2.0 && span(from, to) < DASH_CELLS + 0.2);
        }
    }

    #[test]
    fn the_charging_arc_never_passes_most_of_the_way() {
        let mut tesla = tower(BuildingKind::Tesla);
        assert_eq!(charge_share(&tesla, 0.5), 0.0);
        tesla.charge = 48;
        assert_eq!(charge_share(&tesla, 1.0), 1.0);
        let tip = charge_tip((0.0, 0.0), (100.0, 0.0), charge_share(&tesla, 1.0));
        assert_eq!(tip, (85.0, 0.0));
    }

    #[test]
    fn the_missile_leaves_the_tower_and_ends_on_its_target() {
        let defence = tower(BuildingKind::Interceptor);
        let target = (150.0, 20.0);
        let hunt = |ticks| Hunt { building: 0, ticks };
        let start = missile_flight(&defence, hunt(INTERCEPT_TICKS), target, 0.0);
        assert_eq!(start.head, (105.5, 50.0));
        let end = missile_flight(&defence, hunt(1), target, 0.0);
        assert!(span(end.head, target) < 1e-3);
        assert!((span(end.tail, end.head) - MISSILE_LENGTH).abs() < 0.5);
        let midway = missile_flight(&defence, hunt(INTERCEPT_TICKS / 2), target, 0.0);
        assert!(midway.head.1 < between((105.5, 50.0), target, 0.5).1);
    }
}
