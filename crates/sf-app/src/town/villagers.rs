use crate::town::cycle::TownPhase;
use crate::town::plan::TownPlan;
use crate::town::raid::{Blast, GRAVITY};
use crate::town::{span, unit};
use sf_assets::Team;
use sf_core::Rng;
use sf_sim::{Material, MaterialKind, World};

pub const MIN_X: f32 = 2.0;
pub const MAX_X: f32 = 318.0;
pub const WALK_MIN: f32 = 8.0;
pub const WALK_MAX: f32 = 14.0;
pub const PANIC_MIN: f32 = 30.0;
pub const PANIC_MAX: f32 = 45.0;
pub const LULL_SPEED: f32 = 6.0;
pub const WORK_SPEED: f32 = 12.0;
pub const JUMP_MIN: f32 = 2.0;
pub const JUMP_MAX: f32 = 4.0;
pub const SCARE_MARGIN: i32 = 6;
pub const FLEE_SECONDS: f32 = 1.5;
pub const ARRIVAL: f32 = 2.0;
pub const SEARCH_DEPTH: i32 = 8;
pub const FULL_COUNT: usize = 10;
pub const ECONOMY_COUNT: usize = 8;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Doing {
    Idle,
    Walk,
    Run,
    Look,
    Work,
    Cheer,
}

#[derive(Clone, Debug)]
pub struct Villager {
    pub x: f32,
    pub ground: i32,
    pub dir: f32,
    pub walk_speed: f32,
    pub panic_speed: f32,
    pub team: Team,
    pub doing: Doing,
    pub jump: f32,
    pub clock: f32,
    jump_velocity: f32,
    pause: f32,
    flee: f32,
}

impl Villager {
    pub fn feet_y(&self) -> i32 {
        self.ground - 1
    }

    pub fn speed(&self, phase: TownPhase) -> f32 {
        match phase {
            TownPhase::Calm => self.walk_speed,
            TownPhase::Raid => self.panic_speed,
            TownPhase::Lull => LULL_SPEED,
            TownPhase::Rebuild => WORK_SPEED,
            TownPhase::Alert | TownPhase::Party => 0.0,
        }
    }

    pub fn airborne(&self) -> bool {
        self.jump > 0.0 || self.jump_velocity > 0.0
    }

    fn hop(&mut self, height: f32) {
        self.jump_velocity = (2.0 * GRAVITY * height).sqrt();
    }
}

pub fn walk_y(world: &World, plan: &TownPlan, x: i32) -> i32 {
    let street = plan.street_y(x);
    (street - 1..=street + SEARCH_DEPTH)
        .find(|&y| {
            let walkable = !matches!(
                world.material(x, y).kind(),
                MaterialKind::Empty | MaterialKind::Liquid | MaterialKind::Gas | MaterialKind::Fire
            );
            walkable && (y >= street || plan.material(x, y) == Material::Empty)
        })
        .unwrap_or(street + SEARCH_DEPTH)
}

#[derive(Clone, Debug)]
pub struct Villagers {
    pub people: Vec<Villager>,
    pub active: usize,
    rng: Rng,
    last_blast: Option<f32>,
}

impl Villagers {
    pub fn new(seed: u64, count: usize, world: &World, plan: &TownPlan) -> Villagers {
        let mut rng = Rng::new(seed);
        let people: Vec<Villager> = (0..count)
            .map(|index| {
                let x = span(&mut rng, 20.0, 300.0);
                Villager {
                    x,
                    ground: walk_y(world, plan, x as i32),
                    dir: if rng.chance(1, 2) { 1.0 } else { -1.0 },
                    walk_speed: span(&mut rng, WALK_MIN, WALK_MAX),
                    panic_speed: span(&mut rng, PANIC_MIN, PANIC_MAX),
                    team: Team::ALL[index % Team::ALL.len()],
                    doing: Doing::Idle,
                    jump: 0.0,
                    clock: span(&mut rng, 0.0, 2.0),
                    jump_velocity: 0.0,
                    pause: 0.0,
                    flee: 0.0,
                }
            })
            .collect();
        Villagers {
            active: people.len(),
            people,
            rng,
            last_blast: None,
        }
    }

    pub fn visible(&self) -> impl Iterator<Item = &Villager> {
        self.people.iter().take(self.active)
    }

    pub fn positions(&self) -> Vec<f32> {
        self.visible().map(|villager| villager.x).collect()
    }

    pub fn forget_blasts(&mut self) {
        self.last_blast = None;
    }

    pub fn update(
        &mut self,
        world: &World,
        plan: &TownPlan,
        phase: TownPhase,
        dt: f32,
        blasts: &[Blast],
        targets: &[Option<i32>],
    ) {
        if let Some(blast) = blasts.last() {
            self.last_blast = Some(blast.x as f32);
        }
        let active = self.active;
        for (index, villager) in self.people.iter_mut().enumerate().take(active) {
            let target = targets.get(index).copied().flatten();
            scare(villager, &mut self.rng, blasts, self.last_blast);
            fall_or_rise(villager, dt);
            let moving = decide(villager, &mut self.rng, phase, dt, target, self.last_blast);
            if moving {
                villager.x += villager.dir * villager.speed(phase) * dt;
                if villager.x <= MIN_X || villager.x >= MAX_X {
                    villager.x = villager.x.clamp(MIN_X, MAX_X);
                    villager.dir = -villager.dir;
                }
            }
            villager.ground = walk_y(world, plan, villager.x as i32);
            villager.clock += dt;
        }
    }
}

fn scare(villager: &mut Villager, rng: &mut Rng, blasts: &[Blast], last_blast: Option<f32>) {
    for blast in blasts {
        let reach = (blast.radius + SCARE_MARGIN) as f32;
        if (villager.x - blast.x as f32).abs() < reach {
            if !villager.airborne() {
                villager.hop(span(rng, JUMP_MIN, JUMP_MAX));
            }
            villager.flee = FLEE_SECONDS;
            if let Some(origin) = last_blast {
                villager.dir = if villager.x >= origin { 1.0 } else { -1.0 };
            }
        }
    }
}

fn fall_or_rise(villager: &mut Villager, dt: f32) {
    if villager.jump_velocity == 0.0 && villager.jump <= 0.0 {
        return;
    }
    villager.jump += villager.jump_velocity * dt;
    villager.jump_velocity -= GRAVITY * dt;
    if villager.jump <= 0.0 {
        villager.jump = 0.0;
        villager.jump_velocity = 0.0;
    }
}

fn face(villager: &mut Villager, target: f32) {
    villager.dir = if target >= villager.x { 1.0 } else { -1.0 };
}

fn decide(
    villager: &mut Villager,
    rng: &mut Rng,
    phase: TownPhase,
    dt: f32,
    target: Option<i32>,
    last_blast: Option<f32>,
) -> bool {
    match phase {
        TownPhase::Calm => {
            if villager.pause > 0.0 {
                villager.pause -= dt;
                villager.doing = Doing::Idle;
                return false;
            }
            if unit(rng) < dt / 5.0 {
                villager.dir = -villager.dir;
            }
            if unit(rng) < dt / 7.0 {
                villager.pause = span(rng, 0.5, 2.0);
            }
            villager.doing = Doing::Walk;
            true
        }
        TownPhase::Alert => {
            villager.doing = Doing::Look;
            false
        }
        TownPhase::Raid => {
            villager.doing = Doing::Run;
            villager.flee = (villager.flee - dt).max(0.0);
            if villager.flee > 0.0 {
                if let Some(origin) = last_blast {
                    villager.dir = if villager.x >= origin { 1.0 } else { -1.0 };
                }
            } else if unit(rng) < dt * 0.8 {
                villager.dir = -villager.dir;
            }
            true
        }
        TownPhase::Lull => match target {
            Some(column) if (column as f32 - villager.x).abs() > ARRIVAL => {
                face(villager, column as f32);
                villager.doing = Doing::Walk;
                true
            }
            _ => {
                villager.doing = Doing::Look;
                false
            }
        },
        TownPhase::Rebuild => match target {
            Some(column) if (column as f32 - villager.x).abs() > ARRIVAL => {
                face(villager, column as f32);
                villager.doing = Doing::Walk;
                true
            }
            Some(_) => {
                villager.doing = Doing::Work;
                false
            }
            None => {
                villager.doing = Doing::Idle;
                false
            }
        },
        TownPhase::Party => {
            villager.doing = Doing::Cheer;
            if !villager.airborne() && (villager.clock * 1.5).fract() < dt * 1.5 {
                villager.hop(1.5);
            }
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::Theme;
    use crate::town::plan::{GROUND_Y, TOWN_HEIGHT, TOWN_WIDTH, town_plan};
    use sf_game::Season;

    fn town() -> (TownPlan, World) {
        let plan = town_plan(6, Theme::Season(Season::Ete));
        let mut world = World::new(TOWN_WIDTH, TOWN_HEIGHT, 2);
        plan.apply(&mut world);
        (plan, world)
    }

    const PHASES: [TownPhase; 6] = [
        TownPhase::Calm,
        TownPhase::Alert,
        TownPhase::Raid,
        TownPhase::Lull,
        TownPhase::Rebuild,
        TownPhase::Party,
    ];

    #[test]
    fn villagers_stay_inside_the_town() {
        let (plan, world) = town();
        let mut crowd = Villagers::new(1, FULL_COUNT, &world, &plan);
        let targets = vec![Some(300), Some(5), Some(160)];
        for step in 0..(60 * 60) {
            let phase = PHASES[(step / 300) % PHASES.len()];
            let blasts = if step % 90 == 0 {
                vec![Blast {
                    x: (step % 320) as i32,
                    y: 130,
                    radius: 5,
                }]
            } else {
                Vec::new()
            };
            crowd.update(&world, &plan, phase, 1.0 / 60.0, &blasts, &targets);
            for villager in &crowd.people {
                assert!((MIN_X..=MAX_X).contains(&villager.x), "{}", villager.x);
            }
        }
    }

    #[test]
    fn villagers_stand_on_the_street_not_on_roofs() {
        let (plan, world) = town();
        let mut crowd = Villagers::new(2, FULL_COUNT, &world, &plan);
        for _ in 0..(30 * 60) {
            crowd.update(&world, &plan, TownPhase::Calm, 1.0 / 60.0, &[], &[]);
            for villager in &crowd.people {
                assert!(villager.feet_y() >= GROUND_Y - 1, "{}", villager.feet_y());
            }
        }
    }

    #[test]
    fn panic_is_faster_than_walking() {
        let (plan, world) = town();
        let crowd = Villagers::new(3, FULL_COUNT, &world, &plan);
        for villager in &crowd.people {
            assert!(villager.speed(TownPhase::Raid) > villager.speed(TownPhase::Calm));
            assert!(villager.speed(TownPhase::Raid) >= PANIC_MIN);
            assert!(villager.speed(TownPhase::Calm) <= WALK_MAX);
        }
        let mut running = Villagers::new(3, 1, &world, &plan);
        running.people[0].x = 100.0;
        running.people[0].dir = 1.0;
        let started = running.people[0].x;
        for _ in 0..30 {
            running.update(&world, &plan, TownPhase::Raid, 1.0 / 60.0, &[], &[]);
        }
        let moved = (running.people[0].x - started).abs();
        assert!(moved > 10.0, "{moved}");
    }

    #[test]
    fn villagers_flee_from_explosions() {
        let (plan, world) = town();
        let mut crowd = Villagers::new(4, 2, &world, &plan);
        crowd.people[0].x = 160.0;
        crowd.people[1].x = 140.0;
        let blast = Blast {
            x: 150,
            y: 130,
            radius: 5,
        };
        crowd.update(&world, &plan, TownPhase::Raid, 1.0 / 60.0, &[blast], &[]);
        assert!(crowd.people[0].airborne());
        for _ in 0..60 {
            crowd.update(&world, &plan, TownPhase::Raid, 1.0 / 60.0, &[], &[]);
        }
        assert!(crowd.people[0].x > 165.0, "{}", crowd.people[0].x);
        assert!(crowd.people[1].x < 135.0, "{}", crowd.people[1].x);
        assert!(crowd.people[0].jump <= JUMP_MAX + 0.5);
    }

    #[test]
    fn workers_stop_at_their_target() {
        let (plan, world) = town();
        let mut crowd = Villagers::new(5, 1, &world, &plan);
        crowd.people[0].x = 100.0;
        let targets = [Some(120)];
        for _ in 0..(5 * 60) {
            crowd.update(&world, &plan, TownPhase::Rebuild, 1.0 / 60.0, &[], &targets);
        }
        assert_eq!(crowd.people[0].doing, Doing::Work);
        assert!((crowd.people[0].x - 120.0).abs() <= ARRIVAL + 0.5);
    }

    #[test]
    fn lull_heads_for_the_damage() {
        let (plan, world) = town();
        let mut crowd = Villagers::new(5, 1, &world, &plan);
        crowd.people[0].x = 200.0;
        let targets = [Some(100)];
        for _ in 0..60 {
            crowd.update(&world, &plan, TownPhase::Lull, 1.0 / 60.0, &[], &targets);
        }
        assert!(crowd.people[0].x < 200.0);
        assert_eq!(crowd.people[0].doing, Doing::Walk);
    }
}
