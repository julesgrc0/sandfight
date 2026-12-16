use crate::town::plan::TownPlan;
use sf_sim::{Material, MaterialKind, World};

pub const REACH: i32 = 18;
pub const REFRESH_SECONDS: f32 = 0.5;
pub const CELLS_PER_TICK: usize = 6;
pub const ECONOMY_CELLS_PER_TICK: usize = 12;
pub const MOVING_TOLERANCE: usize = 8;
pub const CLEAN_REFRESHES: u32 = 2;
pub const WORKER_SPACING: i32 = 12;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Fix {
    pub x: i32,
    pub y: i32,
    pub target: Material,
    pub found: Material,
    pub done: bool,
}

pub fn needs_fix(planned: Material, found: Material) -> bool {
    if planned == found {
        return false;
    }
    let transient = matches!(found.kind(), MaterialKind::Gas | MaterialKind::Fire);
    if planned == Material::Empty && transient {
        return false;
    }
    !matches!(
        (planned, found),
        (Material::Snow, Material::Empty) | (Material::Empty, Material::Snow)
    )
}

pub fn differences(world: &World, plan: &TownPlan) -> Vec<Fix> {
    let mut fixes = Vec::new();
    for y in 0..world.height() {
        for x in 0..world.width() {
            let planned = plan.material(x, y);
            let found = world.material(x, y);
            if needs_fix(planned, found) {
                fixes.push(Fix {
                    x,
                    y,
                    target: planned,
                    found,
                    done: false,
                });
            }
        }
    }
    fixes.sort_by_key(|fix| (-fix.y, fix.x));
    fixes
}

#[derive(Clone, Debug, Default)]
pub struct Rebuild {
    fixes: Vec<Fix>,
    since_refresh: f32,
    clean_refreshes: u32,
}

impl Rebuild {
    pub fn new() -> Rebuild {
        Rebuild::default()
    }

    pub fn fixes(&self) -> &[Fix] {
        &self.fixes
    }

    pub fn pending(&self) -> usize {
        self.fixes.iter().filter(|fix| !fix.done).count()
    }

    pub fn refresh_due(&mut self, dt: f32) -> bool {
        self.since_refresh += dt;
        self.since_refresh >= REFRESH_SECONDS
    }

    pub fn refresh(&mut self, world: &World, plan: &TownPlan) {
        self.since_refresh = 0.0;
        self.fixes = differences(world, plan);
        let moving = self
            .fixes
            .iter()
            .filter(|fix| matches!(fix.found, Material::Sand | Material::Water))
            .count();
        let solid_work = self.fixes.len() - moving;
        if solid_work == 0 && moving < MOVING_TOLERANCE {
            self.clean_refreshes += 1;
        } else {
            self.clean_refreshes = 0;
        }
    }

    pub fn is_rebuilt(&self) -> bool {
        self.clean_refreshes >= CLEAN_REFRESHES
    }

    pub fn damaged_columns(&self) -> Vec<i32> {
        let mut columns: Vec<i32> = self
            .fixes
            .iter()
            .filter(|fix| !fix.done)
            .map(|fix| fix.x)
            .collect();
        columns.sort_unstable();
        columns.dedup();
        columns
    }

    pub fn nearest_damage(&self, from: f32) -> Option<i32> {
        self.damaged_columns()
            .into_iter()
            .min_by_key(|column| (*column as f32 - from).abs() as i32)
    }

    pub fn assign(&self, positions: &[f32]) -> Vec<Option<i32>> {
        let columns = self.damaged_columns();
        let mut claimed: Vec<i32> = Vec::new();
        let mut targets = Vec::new();
        for position in positions {
            let distance = |column: &i32| (*column as f32 - position).abs() as i32;
            let free = columns
                .iter()
                .filter(|column| {
                    claimed
                        .iter()
                        .all(|taken| (**column - taken).abs() > WORKER_SPACING)
                })
                .min_by_key(|column| distance(column));
            let choice = free
                .or_else(|| columns.iter().min_by_key(|column| distance(column)))
                .copied();
            if let Some(column) = choice {
                claimed.push(column);
            }
            targets.push(choice);
        }
        targets
    }

    pub fn restore_all(&mut self, world: &mut World) {
        for fix in self.fixes.iter_mut().filter(|fix| !fix.done) {
            world.place(fix.x, fix.y, fix.target);
            fix.done = true;
        }
    }

    pub fn restore(&mut self, world: &mut World, around: f32, budget: usize) -> usize {
        let mut restored = 0;
        for fix in self.fixes.iter_mut().filter(|fix| !fix.done) {
            if restored >= budget {
                break;
            }
            if (fix.x as f32 - around).abs() <= REACH as f32 {
                world.place(fix.x, fix.y, fix.target);
                fix.done = true;
                restored += 1;
            }
        }
        restored
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::Theme;
    use crate::town::plan::{TOWN_HEIGHT, TOWN_WIDTH, town_plan};
    use sf_game::Season;

    fn damaged_world() -> (TownPlan, World) {
        let plan = town_plan(2, Theme::Season(Season::Ete));
        let mut world = World::new(TOWN_WIDTH, TOWN_HEIGHT, 5);
        plan.apply(&mut world);
        for (x, y, radius) in [(60, 130, 6), (150, 110, 6), (250, 125, 6), (150, 100, 5)] {
            world.explode(x, y, radius);
        }
        for _ in 0..150 {
            world.step();
        }
        (plan, world)
    }

    fn work_until_rebuilt(plan: &TownPlan, world: &mut World, rebuild: &mut Rebuild) -> bool {
        let mut positions: Vec<f32> = (0..10).map(|index| 16.0 + 32.0 * index as f32).collect();
        rebuild.refresh(world, plan);
        for _ in 0..(40 * 60) {
            if rebuild.refresh_due(1.0 / 60.0) {
                rebuild.refresh(world, plan);
            }
            if rebuild.is_rebuilt() {
                return true;
            }
            let targets = rebuild.assign(&positions);
            for (index, target) in targets.into_iter().enumerate() {
                if let Some(column) = target {
                    positions[index] = column as f32;
                    rebuild.restore(world, column as f32, CELLS_PER_TICK);
                }
            }
            world.step();
        }
        false
    }

    #[test]
    fn rebuild_restores_the_plan() {
        let (plan, mut world) = damaged_world();
        let mut rebuild = Rebuild::new();
        rebuild.refresh(&world, &plan);
        assert!(rebuild.pending() > 20);
        assert!(work_until_rebuilt(&plan, &mut world, &mut rebuild));
        assert!(differences(&world, &plan).len() < MOVING_TOLERANCE);
    }

    #[test]
    fn rebuild_clears_debris() {
        let plan = town_plan(2, Theme::Season(Season::Ete));
        let mut world = World::new(TOWN_WIDTH, TOWN_HEIGHT, 5);
        plan.apply(&mut world);
        for x in 100..110 {
            world.place(x, 90, Material::Rock);
        }
        let mut rebuild = Rebuild::new();
        rebuild.refresh(&world, &plan);
        assert_eq!(rebuild.pending(), 10);
        assert!(
            rebuild
                .fixes()
                .iter()
                .all(|fix| fix.target == Material::Empty)
        );
        let restored = rebuild.restore(&mut world, 105.0, 100);
        assert!(rebuild.fixes().iter().all(|fix| fix.done));
        assert_eq!(restored, 10);
        assert_eq!(world.material(105, 90), Material::Empty);
    }

    #[test]
    fn rebuild_goes_bottom_up() {
        let (plan, mut world) = damaged_world();
        let mut rebuild = Rebuild::new();
        rebuild.refresh(&world, &plan);
        let column = rebuild.damaged_columns()[0] as f32;
        let ys: Vec<i32> = rebuild.fixes().iter().map(|fix| fix.y).collect();
        assert!(ys.windows(2).all(|pair| pair[0] >= pair[1]));
        let mut order = Vec::new();
        for _ in 0..40 {
            let before: Vec<bool> = rebuild.fixes().iter().map(|fix| fix.done).collect();
            if rebuild.restore(&mut world, column, 6) == 0 {
                break;
            }
            for (index, fix) in rebuild.fixes().iter().enumerate() {
                if fix.done && !before[index] {
                    order.push(fix.y);
                }
            }
        }
        assert!(order.len() > 6);
        assert!(order.windows(2).all(|pair| pair[0] >= pair[1]));
    }

    #[test]
    fn workers_spread_over_the_damage() {
        let (plan, world) = damaged_world();
        let mut rebuild = Rebuild::new();
        rebuild.refresh(&world, &plan);
        let targets = rebuild.assign(&[50.0, 52.0, 150.0]);
        let columns: Vec<i32> = targets.into_iter().flatten().collect();
        assert_eq!(columns.len(), 3);
        assert!((columns[0] - columns[1]).abs() > WORKER_SPACING);
        assert!(columns[2] > 100);
    }

    #[test]
    fn undamaged_town_is_rebuilt() {
        let plan = town_plan(2, Theme::Season(Season::Ete));
        let mut world = World::new(TOWN_WIDTH, TOWN_HEIGHT, 5);
        plan.apply(&mut world);
        let mut rebuild = Rebuild::new();
        rebuild.refresh(&world, &plan);
        assert!(!rebuild.is_rebuilt());
        rebuild.refresh(&world, &plan);
        assert!(rebuild.is_rebuilt());
        assert_eq!(rebuild.assign(&[10.0]), vec![None]);
    }
}
