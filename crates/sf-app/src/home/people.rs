use crate::home::cycle::HomePhase;
use crate::home::ground::{
    cell, clear_body, dry_surface, jump_row, shore_side, standing_row, supports, water_row,
};
use crate::home::raid::{Blast, GRAVITY, Missile};
use crate::home::{span, unit};
use sf_assets::Team;
use sf_core::Rng;
use sf_game::spawn::land_span;
use sf_sim::{Material, World};

pub const FULL_COUNT: usize = 8;
pub const ECONOMY_COUNT: usize = 6;
pub const EDGE_MARGIN: f32 = 3.0;
pub const WALK_MIN: f32 = 8.0;
pub const WALK_MAX: f32 = 14.0;
pub const RUN_MIN: f32 = 30.0;
pub const RUN_MAX: f32 = 45.0;
pub const LULL_SPEED: f32 = 6.0;
pub const WORK_SPEED: f32 = 12.0;
pub const SWIM_SPEED: f32 = 9.0;
pub const HOP_MIN: f32 = 2.0;
pub const HOP_MAX: f32 = 4.0;
pub const SCARE_RANGE: f32 = 12.0;
pub const BLAST_MARGIN: i32 = 6;
pub const FLEE_SECONDS: f32 = 1.2;
pub const ARRIVAL: f32 = 2.0;
pub const PICKUP_REACH: f32 = 3.0;
pub const SHORE_REACH: i32 = 140;
pub const SHORE_SECONDS: f32 = 0.4;
pub const MAX_FALL_SPEED: f32 = 70.0;
pub const SPOT_SEARCH: i32 = 40;
pub const RESPAWN_TRIES: u32 = 40;
pub const CHEER_HOP: f32 = 1.5;
pub const STUCK_SECONDS: f32 = 3.0;
pub const LAND_MARGIN: i32 = 8;
pub const REFUGE_MIN: f32 = 20.0;
pub const REFUGE_MAX: f32 = 40.0;
pub const SHUFFLE_STEP: i32 = 3;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Mode {
    Ground,
    Air,
    Water,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Doing {
    Idle,
    Walk,
    Run,
    Work,
    Cheer,
}

#[derive(Clone, Debug)]
pub struct Person {
    pub x: f32,
    pub y: f32,
    pub vy: f32,
    pub dir: f32,
    pub team: Team,
    pub doing: Doing,
    pub mode: Mode,
    pub frightened: bool,
    pub moved: bool,
    pub clock: f32,
    stuck: f32,
    seeking: Option<f32>,
    walk_speed: f32,
    run_speed: f32,
    pause: f32,
    flee: f32,
    shore_timer: f32,
    refuge: Option<f32>,
    shuffle_timer: f32,
    shuffle_to: f32,
}

impl Person {
    pub fn col(&self) -> i32 {
        self.x.floor() as i32
    }

    pub fn row(&self) -> i32 {
        self.y.floor() as i32
    }

    pub fn airborne(&self) -> bool {
        self.mode == Mode::Air
    }

    fn hop(&mut self, height: f32) {
        self.mode = Mode::Air;
        self.vy = -(2.0 * GRAVITY * height).sqrt();
    }

    fn fall(&mut self) {
        self.mode = Mode::Air;
        self.vy = 0.0;
    }
}

pub struct View<'a> {
    pub targets: &'a [Option<i32>],
    pub crate_x: Option<f32>,
    pub missiles: &'a [Missile],
    pub blasts: &'a [Blast],
}

impl View<'_> {
    pub fn empty() -> View<'static> {
        View {
            targets: &[],
            crate_x: None,
            missiles: &[],
            blasts: &[],
        }
    }
}

fn spot(world: &World, x: i32) -> Option<(i32, i32)> {
    (0..=SPOT_SEARCH).find_map(|offset| {
        [offset, -offset].into_iter().find_map(|shift| {
            let column = x + shift;
            let row = dry_surface(world, column)?;
            (cell(world, column, row + 1) != Material::Wood).then_some((column, row))
        })
    })
}

fn place_on_surface(world: &World, person: &mut Person, x: i32) -> bool {
    let margin = EDGE_MARGIN as i32 + 1;
    let Some((column, row)) = spot(world, x.clamp(margin, world.width() - 1 - margin)) else {
        return false;
    };
    person.x = column as f32 + 0.5;
    person.y = row as f32;
    person.vy = 0.0;
    person.mode = Mode::Ground;
    true
}

#[derive(Clone, Debug)]
pub struct People {
    pub people: Vec<Person>,
    pub active: usize,
    pub puffs: Vec<(i32, i32)>,
    pub land: (i32, i32),
    rng: Rng,
    last_blast: Option<f32>,
}

pub fn bounded(land: (i32, i32), column: f32) -> f32 {
    let (low, high) = ((land.0 + LAND_MARGIN) as f32, (land.1 - LAND_MARGIN) as f32);
    if low > high {
        return (land.0 + land.1) as f32 / 2.0;
    }
    column.clamp(low, high)
}

impl People {
    pub fn bound(&self, column: f32) -> f32 {
        bounded(self.land, column)
    }

    pub fn new(seed: u64, count: usize, world: &World) -> People {
        let mut rng = Rng::new(seed);
        let land = land_span(world);
        let first = bounded(land, land.0 as f32);
        let lane = (bounded(land, land.1 as f32) - first).max(1.0) / count.max(1) as f32;
        let people: Vec<Person> = (0..count)
            .map(|index| {
                let wanted = (first
                    + lane * (index as f32 + 0.5)
                    + span(&mut rng, -lane / 4.0, lane / 4.0)) as i32;
                let mut person = Person {
                    x: wanted as f32,
                    y: 0.0,
                    vy: 0.0,
                    dir: if rng.chance(1, 2) { 1.0 } else { -1.0 },
                    team: Team::ALL[index % Team::ALL.len()],
                    doing: Doing::Idle,
                    mode: Mode::Air,
                    frightened: false,
                    moved: false,
                    clock: span(&mut rng, 0.0, 2.0),
                    stuck: 0.0,
                    seeking: None,
                    walk_speed: span(&mut rng, WALK_MIN, WALK_MAX),
                    run_speed: span(&mut rng, RUN_MIN, RUN_MAX),
                    pause: 0.0,
                    flee: 0.0,
                    shore_timer: 0.0,
                    refuge: None,
                    shuffle_timer: 0.0,
                    shuffle_to: 0.0,
                };
                place_on_surface(world, &mut person, wanted);
                person
            })
            .collect();
        People {
            active: people.len(),
            people,
            puffs: Vec::new(),
            land,
            rng,
            last_blast: None,
        }
    }

    pub fn visible(&self) -> impl Iterator<Item = &Person> {
        self.people.iter().take(self.active)
    }

    pub fn positions(&self) -> Vec<f32> {
        self.visible().map(|person| person.x).collect()
    }

    pub fn forget_blasts(&mut self) {
        self.last_blast = None;
    }

    pub fn update(&mut self, world: &World, phase: HomePhase, dt: f32, view: &View) {
        if let Some(blast) = view.blasts.last() {
            self.last_blast = Some(blast.x as f32);
        }
        let active = self.active;
        for (index, person) in self.people.iter_mut().enumerate().take(active) {
            let target = view.targets.get(index).copied().flatten();
            person.clock += dt;
            keep_inside(world, person, &mut self.rng, self.land);
            scare(person, &mut self.rng, view.blasts, self.last_blast);
            let speed = decide(person, &mut self.rng, phase, dt, target, view, self.land);
            let fleeing = phase == HomePhase::Raid;
            person.moved = false;
            match person.mode {
                Mode::Ground => walk(world, person, speed, dt, fleeing),
                Mode::Air => fly(world, person, speed, dt),
                Mode::Water => swim(world, person, dt),
            }
            warp_when_stuck(world, person, speed, dt, &mut self.puffs);
        }
    }
}

fn warp_when_stuck(
    world: &World,
    person: &mut Person,
    speed: f32,
    dt: f32,
    puffs: &mut Vec<(i32, i32)>,
) {
    let Some(column) = person.seeking else {
        person.stuck = 0.0;
        return;
    };
    if speed > 0.0 && !person.moved && person.mode == Mode::Ground {
        person.stuck += dt;
    } else {
        person.stuck = 0.0;
    }
    if person.stuck > STUCK_SECONDS {
        person.stuck = 0.0;
        puffs.push((person.col(), person.row()));
        place_on_surface(world, person, column as i32);
        puffs.push((person.col(), person.row()));
    }
}

fn keep_inside(world: &World, person: &mut Person, rng: &mut Rng, land: (i32, i32)) {
    let lost =
        person.row() >= world.height() - 2 || person.col() < 0 || person.col() >= world.width();
    if lost {
        respawn(world, person, rng, land);
    } else if person.mode != Mode::Ground && !clear_body(world, person.col(), person.row()) {
        emerge(world, person, rng, land);
    }
}

fn respawn(world: &World, person: &mut Person, rng: &mut Rng, land: (i32, i32)) {
    for _ in 0..RESPAWN_TRIES {
        let wanted = rng.range_i32(land.0, land.1.max(land.0));
        if place_on_surface(world, person, wanted) {
            return;
        }
    }
    person.x = world.width() as f32 / 2.0;
    person.y = 0.0;
    person.fall();
}

fn emerge(world: &World, person: &mut Person, rng: &mut Rng, land: (i32, i32)) {
    let column = person.col();
    let free = (0..=person.row())
        .rev()
        .find(|row| clear_body(world, column, *row) && !supports(cell(world, column, *row)));
    match free {
        Some(row) => {
            person.y = row as f32;
            person.fall();
        }
        None => respawn(world, person, rng, land),
    }
}

fn scare(person: &mut Person, rng: &mut Rng, blasts: &[Blast], last_blast: Option<f32>) {
    for blast in blasts {
        let reach = (blast.radius + BLAST_MARGIN) as f32;
        if (person.x - blast.x as f32).abs() < reach {
            if person.mode == Mode::Ground {
                person.hop(span(rng, HOP_MIN, HOP_MAX));
            }
            person.flee = FLEE_SECONDS;
            if let Some(origin) = last_blast {
                person.dir = away_from(person.x, origin);
            }
        }
    }
}

fn away_from(x: f32, danger: f32) -> f32 {
    if x >= danger { 1.0 } else { -1.0 }
}

fn face(person: &mut Person, target: f32) {
    person.dir = if target >= person.x { 1.0 } else { -1.0 };
}

fn nearest_missile(person: &Person, missiles: &[Missile]) -> Option<(f32, f32)> {
    let body_y = person.y - 4.0;
    missiles
        .iter()
        .map(|missile| {
            let distance = (missile.x - person.x).hypot(missile.y - body_y);
            (distance, missile.x)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

fn seek(person: &mut Person, column: f32, speed: f32) -> f32 {
    person.seeking = Some(column);
    face(person, column);
    if (column - person.x).abs() > ARRIVAL - 0.5 {
        person.doing = Doing::Walk;
        speed
    } else {
        person.doing = Doing::Idle;
        0.0
    }
}

fn decide(
    person: &mut Person,
    rng: &mut Rng,
    phase: HomePhase,
    dt: f32,
    target: Option<i32>,
    view: &View,
    land: (i32, i32),
) -> f32 {
    person.frightened = false;
    person.seeking = None;
    if phase != HomePhase::Raid {
        person.refuge = None;
    }
    match phase {
        HomePhase::Calm => match view.crate_x {
            Some(column) => seek(person, column, person.walk_speed),
            None => wander(person, rng, dt, land),
        },
        HomePhase::Alert => {
            person.doing = Doing::Idle;
            person.frightened = true;
            0.0
        }
        HomePhase::Raid => flee(person, rng, dt, view, land),
        HomePhase::Lull => match (target, view.crate_x) {
            (Some(column), _) if (column as f32 - person.x).abs() > ARRIVAL => {
                seek(person, column as f32, LULL_SPEED)
            }
            (None, Some(column)) => seek(person, column, LULL_SPEED),
            _ => {
                person.doing = Doing::Idle;
                0.0
            }
        },
        HomePhase::Rebuild => match target {
            Some(column) if (column as f32 - person.x).abs() > ARRIVAL => {
                person.seeking = Some(column as f32);
                face(person, column as f32);
                person.doing = Doing::Walk;
                WORK_SPEED
            }
            Some(_) => {
                person.doing = Doing::Work;
                0.0
            }
            None => match view.crate_x {
                Some(column) => seek(person, column, WORK_SPEED),
                None => {
                    person.doing = Doing::Idle;
                    0.0
                }
            },
        },
        HomePhase::Party => {
            person.doing = Doing::Cheer;
            if person.mode == Mode::Ground && (person.clock * 1.5).fract() < dt * 1.5 {
                person.hop(CHEER_HOP);
            }
            0.0
        }
    }
}

fn flee(person: &mut Person, rng: &mut Rng, dt: f32, view: &View, land: (i32, i32)) -> f32 {
    person.doing = Doing::Run;
    person.flee = (person.flee - dt).max(0.0);
    let nearest = nearest_missile(person, view.missiles);
    if let Some(blast) = view.blasts.last()
        && (person.x - blast.x as f32).abs() < REFUGE_MAX
    {
        let side = away_from(person.x, blast.x as f32);
        let distance = span(rng, REFUGE_MIN, REFUGE_MAX);
        person.refuge = Some(bounded(land, blast.x as f32 + side * distance));
    }
    person.frightened = nearest.is_some_and(|(distance, _)| distance <= SCARE_RANGE);
    if let Some(refuge) = person.refuge {
        if (refuge - person.x).abs() > ARRIVAL {
            face(person, refuge);
            return person.run_speed;
        }
        return shuffle(person, rng, dt, refuge, land);
    }
    let (low, high) = (bounded(land, f32::MIN), bounded(land, f32::MAX));
    let Some((_, danger)) = nearest else {
        if person.flee <= 0.0 && unit(rng) < dt * 0.8 {
            person.dir = -person.dir;
        }
        turn_back(person, (low, high));
        return person.run_speed;
    };
    person.dir = away_from(person.x, danger);
    person.flee = FLEE_SECONDS;
    let cornered = (person.dir > 0.0 && person.x >= high) || (person.dir < 0.0 && person.x <= low);
    if cornered {
        person.frightened = true;
        person.doing = Doing::Idle;
        return 0.0;
    }
    person.run_speed
}

fn shuffle(person: &mut Person, rng: &mut Rng, dt: f32, refuge: f32, land: (i32, i32)) -> f32 {
    person.frightened = true;
    person.doing = Doing::Idle;
    person.shuffle_timer -= dt;
    if person.shuffle_timer <= 0.0 {
        person.shuffle_timer = span(rng, 0.4, 0.9);
        let offset = rng.range_i32(-SHUFFLE_STEP, SHUFFLE_STEP) as f32;
        person.shuffle_to = bounded(land, refuge + offset);
    }
    if (person.shuffle_to - person.x).abs() > 0.5 {
        face(person, person.shuffle_to);
        person.walk_speed * 0.5
    } else {
        0.0
    }
}

fn turn_back(person: &mut Person, (low, high): (f32, f32)) {
    if person.x <= low {
        person.dir = 1.0;
    } else if person.x >= high {
        person.dir = -1.0;
    }
}

fn wander(person: &mut Person, rng: &mut Rng, dt: f32, land: (i32, i32)) -> f32 {
    turn_back(person, (bounded(land, f32::MIN), bounded(land, f32::MAX)));
    if person.pause > 0.0 {
        person.pause -= dt;
        person.doing = Doing::Idle;
        return 0.0;
    }
    if unit(rng) < dt / 5.0 {
        person.dir = -person.dir;
    }
    if unit(rng) < dt / 7.0 {
        person.pause = span(rng, 0.5, 2.0);
    }
    person.doing = Doing::Walk;
    person.walk_speed
}

fn next_x(world: &World, person: &Person, speed: f32, dt: f32) -> f32 {
    let low = EDGE_MARGIN;
    let high = world.width() as f32 - 1.0 - EDGE_MARGIN;
    (person.x + person.dir * speed * dt).clamp(low, high)
}

fn walk(world: &World, person: &mut Person, speed: f32, dt: f32, fleeing: bool) {
    match standing_row(world, person.col(), person.row()) {
        Some(row) => person.y = row as f32,
        None => {
            person.fall();
            return;
        }
    }
    if speed <= 0.0 {
        return;
    }
    let target_x = next_x(world, person, speed, dt);
    let column = target_x.floor() as i32;
    if let Some(row) = standing_row(world, column, person.row()) {
        person.moved = (target_x - person.x).abs() > f32::EPSILON;
        person.x = target_x;
        person.y = row as f32;
    } else if clear_body(world, column, person.row()) {
        person.x = target_x;
        person.moved = true;
        person.fall();
    } else if let Some(row) = jump_row(world, column, person.row()) {
        let height = (person.row() - row) as f32 + 2.0;
        person.hop(height);
    } else if !fleeing {
        person.dir = -person.dir;
    }
    let edge = target_x <= EDGE_MARGIN || target_x >= world.width() as f32 - 1.0 - EDGE_MARGIN;
    if edge && !fleeing {
        person.dir = -person.dir;
    }
}

fn fly(world: &World, person: &mut Person, speed: f32, dt: f32) {
    person.vy = (person.vy + GRAVITY * dt).min(MAX_FALL_SPEED);
    if speed > 0.0 {
        let target_x = next_x(world, person, speed, dt);
        if clear_body(world, target_x.floor() as i32, person.row()) {
            person.moved = (target_x - person.x).abs() > f32::EPSILON;
            person.x = target_x;
        }
    }
    let column = person.col();
    let target_y = person.y + person.vy * dt;
    if person.vy < 0.0 {
        if clear_body(world, column, target_y.floor() as i32) {
            person.y = target_y;
        } else {
            person.vy = 0.0;
        }
        return;
    }
    let from = person.row();
    let to = target_y.floor() as i32;
    for row in from..=to {
        let below = cell(world, column, row + 1);
        if supports(below) {
            person.y = row as f32;
            person.vy = 0.0;
            person.mode = Mode::Ground;
            return;
        }
        if below.kind() == sf_sim::MaterialKind::Liquid {
            person.y = row as f32;
            person.vy = 0.0;
            person.mode = Mode::Water;
            return;
        }
    }
    person.y = target_y;
}

fn swim(world: &World, person: &mut Person, dt: f32) {
    match water_row(world, person.col(), person.row()) {
        Some(row) => person.y = row as f32,
        None => {
            person.fall();
            return;
        }
    }
    person.shore_timer -= dt;
    if person.shore_timer <= 0.0 {
        person.shore_timer = SHORE_SECONDS;
        if let Some(side) = shore_side(world, person.col(), person.row(), SHORE_REACH) {
            person.dir = side;
        }
    }
    let target_x = next_x(world, person, SWIM_SPEED, dt);
    let column = target_x.floor() as i32;
    if let Some(row) = standing_row(world, column, person.row()) {
        person.x = target_x;
        person.y = row as f32;
        person.mode = Mode::Ground;
        person.moved = true;
        return;
    }
    match water_row(world, column, person.row()) {
        Some(row) if (row - person.row()).abs() <= 3 && clear_body(world, column, row) => {
            person.x = target_x;
            person.y = row as f32;
            person.moved = true;
        }
        _ => person.dir = -person.dir,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::generated_map;

    fn flat_world() -> World {
        let mut world = World::new(320, 180, 2);
        for y in 120..180 {
            for x in 0..320 {
                world.place(x, y, Material::Dirt);
            }
        }
        world
    }

    fn lake_world() -> World {
        let mut world = flat_world();
        for y in 120..140 {
            for x in 100..160 {
                world.place(x, y, Material::Water);
            }
        }
        world
    }

    fn lone_person(world: &World, x: f32) -> People {
        let mut crowd = People::new(1, 1, world);
        crowd.people[0].x = x;
        crowd.people[0].dir = 1.0;
        crowd.people[0].y = 119.0;
        crowd.people[0].mode = Mode::Ground;
        crowd
    }

    fn missile(x: f32, y: f32) -> Missile {
        Missile {
            x,
            y,
            vx: 0.0,
            vy: 0.0,
        }
    }

    #[test]
    fn people_flee_from_falling_missiles() {
        let world = flat_world();
        let mut crowd = People::new(4, 2, &world);
        crowd.people[0].x = 160.0;
        crowd.people[1].x = 140.0;
        let missiles = [missile(150.0, 112.0)];
        let view = View {
            missiles: &missiles,
            ..View::empty()
        };
        crowd.update(&world, HomePhase::Raid, 1.0 / 60.0, &view);
        assert!(crowd.people.iter().all(|person| person.frightened));
        for _ in 0..60 {
            crowd.update(&world, HomePhase::Raid, 1.0 / 60.0, &view);
        }
        assert!(crowd.people[0].x > 165.0, "{}", crowd.people[0].x);
        assert!(crowd.people[1].x < 135.0, "{}", crowd.people[1].x);
    }

    #[test]
    fn distant_missiles_do_not_frighten() {
        let world = flat_world();
        let mut crowd = lone_person(&world, 60.0);
        let missiles = [missile(200.0, 20.0)];
        let view = View {
            missiles: &missiles,
            ..View::empty()
        };
        crowd.update(&world, HomePhase::Raid, 1.0 / 60.0, &view);
        assert!(!crowd.people[0].frightened);
        assert_eq!(crowd.people[0].dir, -1.0);
    }

    #[test]
    fn people_swim_out_of_water() {
        let world = lake_world();
        let mut crowd = lone_person(&world, 130.0);
        crowd.people[0].mode = Mode::Water;
        crowd.people[0].y = 119.0;
        let mut swam = false;
        for _ in 0..(30 * 60) {
            crowd.update(&world, HomePhase::Alert, 1.0 / 60.0, &View::empty());
            swam |= crowd.people[0].mode == Mode::Water;
            if crowd.people[0].mode == Mode::Ground {
                break;
            }
        }
        let person = &crowd.people[0];
        assert!(swam);
        assert_eq!(person.mode, Mode::Ground);
        assert!(!(101.0..159.0).contains(&person.x), "{}", person.x);
    }

    #[test]
    fn people_falling_into_a_lake_end_up_on_the_shore() {
        let world = lake_world();
        let mut crowd = lone_person(&world, 120.0);
        crowd.people[0].mode = Mode::Air;
        crowd.people[0].y = 60.0;
        let mut entered = false;
        for _ in 0..(40 * 60) {
            crowd.update(&world, HomePhase::Calm, 1.0 / 60.0, &View::empty());
            entered |= crowd.people[0].mode == Mode::Water;
        }
        assert!(entered);
        assert!(
            !(100.0..160.0).contains(&crowd.people[0].x) || crowd.people[0].mode != Mode::Water
        );
    }

    #[test]
    fn people_climb_small_steps_and_turn_back_at_walls() {
        let mut world = flat_world();
        for y in 117..120 {
            for x in 200..320 {
                world.place(x, y, Material::Dirt);
            }
        }
        for y in 80..120 {
            for x in 250..320 {
                world.place(x, y, Material::Rock);
            }
        }
        let mut crowd = lone_person(&world, 190.0);
        let mut highest = 119.0f32;
        for _ in 0..(20 * 60) {
            crowd.update(&world, HomePhase::Calm, 1.0 / 60.0, &View::empty());
            highest = highest.min(crowd.people[0].y);
        }
        assert!(highest <= 116.0);
        assert!(crowd.people[0].x < 252.0);
    }

    #[test]
    fn people_never_leave_the_map_or_die() {
        let mut world = generated_map(11);
        let width = world.width() as f32;
        let height = world.height() as f32;
        let mut crowd = People::new(7, FULL_COUNT, &world);
        let phases = [
            HomePhase::Calm,
            HomePhase::Alert,
            HomePhase::Raid,
            HomePhase::Lull,
            HomePhase::Rebuild,
            HomePhase::Party,
        ];
        let seconds = [10.0, 2.0, 12.0, 3.0, 16.0, 3.0];
        let mut rng = Rng::new(3);
        let mut elapsed = 0.0;
        let mut cycle = 0;
        let mut phase_left = seconds[0];
        let step = 1.0 / 60.0;
        for tick in 0..(600 * 60) {
            if phase_left <= 0.0 {
                cycle = (cycle + 1) % phases.len();
                phase_left = seconds[cycle];
            }
            phase_left -= step;
            elapsed += step;
            if tick % 40 == 0 {
                world.explode(rng.range_i32(10, 310), rng.range_i32(60, 140), 5);
            }
            let missiles = [missile(
                rng.range_i32(0, 320) as f32,
                rng.range_i32(0, 90) as f32,
            )];
            let targets = [Some(rng.range_i32(0, 319)); FULL_COUNT];
            let view = View {
                targets: &targets,
                crate_x: None,
                missiles: if phases[cycle] == HomePhase::Raid {
                    &missiles
                } else {
                    &[]
                },
                blasts: &[],
            };
            crowd.update(&world, phases[cycle], step, &view);
            for person in crowd.visible() {
                assert!(
                    person.x >= 0.0 && person.x < width,
                    "{} at {elapsed}",
                    person.x
                );
                assert!(
                    person.y >= 0.0 && person.y < height,
                    "{} at {elapsed}",
                    person.y
                );
            }
        }
        assert_eq!(crowd.visible().count(), FULL_COUNT);
    }

    #[test]
    fn people_stand_on_generated_ground() {
        let world = generated_map(5);
        let crowd = People::new(2, FULL_COUNT, &world);
        for person in crowd.visible() {
            assert_eq!(person.mode, Mode::Ground);
            assert!(supports(cell(&world, person.col(), person.row() + 1)));
            assert!(clear_body(&world, person.col(), person.row()));
        }
    }

    #[test]
    fn workers_stop_at_their_target_and_keep_working() {
        let world = flat_world();
        let mut crowd = lone_person(&world, 100.0);
        let targets = [Some(120)];
        for _ in 0..(5 * 60) {
            crowd.update(
                &world,
                HomePhase::Rebuild,
                1.0 / 60.0,
                &View {
                    targets: &targets,
                    ..View::empty()
                },
            );
        }
        assert_eq!(crowd.people[0].doing, Doing::Work);
        assert!((crowd.people[0].x - 120.0).abs() <= ARRIVAL + 0.5);
    }

    #[test]
    fn people_head_for_a_landed_crate() {
        let world = flat_world();
        let mut crowd = lone_person(&world, 200.0);
        let view = View {
            crate_x: Some(150.0),
            ..View::empty()
        };
        for _ in 0..(3 * 60) {
            crowd.update(&world, HomePhase::Calm, 1.0 / 60.0, &view);
        }
        assert!(crowd.people[0].x < 195.0);
    }

    #[test]
    fn stuck_people_hop_before_warping() {
        let mut world = flat_world();
        for y in 112..120 {
            for x in 150..153 {
                world.place(x, y, Material::Rock);
            }
        }
        let mut crowd = lone_person(&world, 140.0);
        let targets = [Some(200)];
        let view = View {
            targets: &targets,
            ..View::empty()
        };
        let mut hopped = false;
        let mut previous = crowd.people[0].x;
        for _ in 0..(10 * 60) {
            crowd.update(&world, HomePhase::Rebuild, 1.0 / 60.0, &view);
            let person = &crowd.people[0];
            hopped |= person.mode == Mode::Air;
            assert!((person.x - previous).abs() < 2.0);
            previous = person.x;
        }
        assert!(hopped);
        assert!(crowd.people[0].x > 190.0);
        assert!(crowd.puffs.is_empty());
    }

    #[test]
    fn people_warp_after_three_seconds_of_blockage_with_sand_puffs() {
        let mut world = flat_world();
        for y in 40..120 {
            for x in 150..170 {
                world.place(x, y, Material::Rock);
            }
        }
        let mut crowd = lone_person(&world, 146.0);
        let targets = [Some(250)];
        let view = View {
            targets: &targets,
            ..View::empty()
        };
        for _ in 0..(2 * 60 + 30) {
            crowd.update(&world, HomePhase::Rebuild, 1.0 / 60.0, &view);
        }
        assert!(crowd.people[0].x < 150.0);
        assert!(crowd.puffs.is_empty());
        for _ in 0..(3 * 60) {
            crowd.update(&world, HomePhase::Rebuild, 1.0 / 60.0, &view);
        }
        assert_eq!(crowd.puffs.len(), 2);
        assert!(crowd.people[0].x > 200.0);
    }

    #[test]
    fn people_blocked_by_a_cliff_reach_their_target() {
        let mut world = flat_world();
        for y in 40..120 {
            for x in 150..170 {
                world.place(x, y, Material::Rock);
            }
        }
        let mut crowd = lone_person(&world, 100.0);
        let targets = [Some(250)];
        for _ in 0..(12 * 60) {
            crowd.update(
                &world,
                HomePhase::Rebuild,
                1.0 / 60.0,
                &View {
                    targets: &targets,
                    ..View::empty()
                },
            );
        }
        assert!(crowd.people[0].x > 200.0, "{}", crowd.people[0].x);
    }
}
