pub mod cycle;
pub mod drop;
pub mod ground;
pub mod people;
pub mod raid;
pub mod rebuild;
pub mod scene;

use cycle::{HomeCycle, HomePhase};
use drop::CargoDrop;
use people::{ECONOMY_COUNT, FULL_COUNT, PICKUP_REACH, People, View};
use raid::{Blast, Raid};
use rebuild::{CELLS_PER_TICK, ECONOMY_CELLS_PER_TICK, Rebuild};
use scene::SpriteSizes;
use sf_core::Rng;
use sf_game::{BuildingInterior, GameSettings, MapScene, MapSize, TerrainMode, mapgen};
use sf_sim::{Material, World};

pub const MAP_PLAYERS: usize = 2;
pub const SNOW_ROWS: i32 = 6;
pub const GRASS_ROWS: i32 = 3;
pub const PICKUP_HEIGHT: f32 = 6.0;
pub const WORK_REACH: f32 = 12.0;

pub fn unit(rng: &mut Rng) -> f32 {
    (rng.next_u32() >> 8) as f32 / 16_777_216.0
}

pub fn span(rng: &mut Rng, low: f32, high: f32) -> f32 {
    low + (high - low) * unit(rng)
}

pub fn snow_over(world: &mut World, rows: i32) {
    layer_over(world, rows, Material::Snow);
}

pub fn grass_over(world: &mut World, rows: i32) {
    layer_over(world, rows, Material::Grass);
}

fn layer_over(world: &mut World, rows: i32, layer: Material) {
    for x in 0..world.width() {
        let top = (0..world.height()).find(|&y| ground::cell(world, x, y) != Material::Empty);
        let Some(top) = top else {
            continue;
        };
        if !ground::supports(ground::cell(world, x, top)) {
            continue;
        }
        for y in top..top + rows {
            if !ground::supports(ground::cell(world, x, y)) {
                break;
            }
            world.place(x, y, layer);
        }
    }
}

pub fn scene_settings() -> GameSettings {
    GameSettings {
        map_size: MapSize::Small,
        terrain: TerrainMode::Generated,
        ..GameSettings::default()
    }
}

pub fn map_size() -> (i32, i32) {
    scene_settings().grid_size()
}

pub fn generated_scene(seed: u64) -> (World, Vec<BuildingInterior>) {
    mapgen::generate_scene(&scene_settings(), MAP_PLAYERS, seed)
}

pub fn generated_map(seed: u64) -> World {
    generated_scene(seed).0
}

#[derive(Clone, Debug, Default)]
pub struct Events {
    pub blasts: Vec<Blast>,
    pub pickups: Vec<(i32, i32)>,
    pub puffs: Vec<(i32, i32)>,
}

pub struct Home {
    pub world: World,
    pub plan: World,
    pub scene: MapScene,
    pub cycle: HomeCycle,
    pub raid: Raid,
    pub cargo: CargoDrop,
    pub crowd: People,
    pub clock: f32,
    pub sizes: SpriteSizes,
    rebuild: Rebuild,
    targets: Vec<Option<i32>>,
    economy: bool,
}

impl Home {
    pub fn new(seed: u64, economy: bool) -> Home {
        let (plan, interiors) = generated_scene(seed);
        let world = plan.clone();
        let mut crowd = People::new(seed ^ 0x0511_1A6E, FULL_COUNT, &world);
        crowd.active = if economy { ECONOMY_COUNT } else { FULL_COUNT };
        let mut cargo = CargoDrop::new(seed ^ 0xC4A6_0D20);
        cargo.start(&world);
        Home {
            world,
            plan,
            scene: MapScene::default().with_interiors(interiors),
            cycle: HomeCycle::new(),
            raid: Raid::new(seed ^ 0xB0AB_5EED),
            cargo,
            crowd,
            clock: 0.0,
            sizes: SpriteSizes::load(),
            rebuild: Rebuild::new(),
            targets: Vec::new(),
            economy,
        }
    }

    pub fn new_for(seed: u64, theme: crate::calendar::Theme) -> Home {
        let mut home = Home::new(seed, false);
        let look = crate::look::Look::resolve(None, theme).sprites();
        if matches!(
            look,
            sf_assets::look::Look::Hiver
                | sf_assets::look::Look::Noel
                | sf_assets::look::Look::NouvelAn
        ) {
            home.cover_in_snow(SNOW_ROWS);
        }
        if matches!(
            look,
            sf_assets::look::Look::Printemps
                | sf_assets::look::Look::Ete
                | sf_assets::look::Look::Paques
                | sf_assets::look::Look::FeteNationale
                | sf_assets::look::Look::SaintValentin
        ) {
            home.cover_in_grass(GRASS_ROWS);
        }
        home
    }

    pub fn cover_in_grass(&mut self, rows: i32) {
        grass_over(&mut self.world, rows);
        grass_over(&mut self.plan, rows);
    }

    pub fn cover_in_snow(&mut self, rows: i32) {
        snow_over(&mut self.world, rows);
        snow_over(&mut self.plan, rows);
    }

    pub fn phase(&self) -> HomePhase {
        self.cycle.phase()
    }

    pub fn set_economy(&mut self, economy: bool) {
        self.economy = economy;
        self.crowd.active = if economy { ECONOMY_COUNT } else { FULL_COUNT };
    }

    pub fn is_rebuilt(&self) -> bool {
        self.rebuild.is_rebuilt()
    }

    pub fn tick(&mut self, dt: f32) -> Events {
        self.clock += dt;
        let phase = self.cycle.phase();
        let blasts = self
            .raid
            .step(&mut self.world, dt, phase == HomePhase::Raid);
        if matches!(phase, HomePhase::Lull | HomePhase::Rebuild) && self.rebuild.refresh_due(dt) {
            self.survey();
        }
        if phase == HomePhase::Rebuild {
            self.work();
        }
        self.cargo.step(&self.world, dt);
        let view = View {
            targets: &self.targets,
            crate_x: self.cargo.landed().map(|supply| supply.center_x()),
            missiles: self.raid.missiles(),
            blasts: &blasts,
        };
        self.crowd.update(&self.world, phase, dt, &view);
        let pickups = self.collect();
        self.world.step();
        if let Some(started) = self.cycle.advance(dt, self.rebuild.is_rebuilt()) {
            self.begin(started);
        }
        let puffs = std::mem::take(&mut self.crowd.puffs);
        Events {
            blasts,
            pickups,
            puffs,
        }
    }

    fn collect(&mut self) -> Vec<(i32, i32)> {
        let Some(supply) = self.cargo.landed() else {
            return Vec::new();
        };
        let (center, bottom) = (supply.center_x(), supply.bottom_y());
        let reached = self.crowd.visible().any(|person| {
            person.mode == people::Mode::Ground
                && (person.x - center).abs() <= PICKUP_REACH
                && (person.y + 1.0 - bottom).abs() <= PICKUP_HEIGHT
        });
        if reached && self.cargo.take().is_some() {
            return vec![(center as i32, bottom as i32 - 2)];
        }
        Vec::new()
    }

    fn survey(&mut self) {
        self.rebuild.refresh(&self.world, &self.plan);
        self.targets = self
            .rebuild
            .assign(&self.crowd.positions())
            .into_iter()
            .map(|target| target.map(|column| self.crowd.bound(column as f32) as i32))
            .collect();
    }

    fn work(&mut self) {
        let budget = if self.economy {
            ECONOMY_CELLS_PER_TICK
        } else {
            CELLS_PER_TICK
        };
        for (index, target) in self.targets.iter().enumerate() {
            let Some(column) = target else {
                continue;
            };
            let Some(worker) = self.crowd.people.get(index) else {
                continue;
            };
            if (worker.x - *column as f32).abs() <= WORK_REACH {
                self.rebuild.restore(&mut self.world, worker.x, budget);
            }
        }
    }

    fn begin(&mut self, phase: HomePhase) {
        match phase {
            HomePhase::Calm => self.cargo.start(&self.world),
            HomePhase::Raid => {
                self.raid.start(self.world.width());
                self.crowd.forget_blasts();
            }
            HomePhase::Lull => self.survey(),
            HomePhase::Rebuild => {
                self.raid.clear();
                self.survey();
            }
            HomePhase::Party => {
                if !self.rebuild.is_rebuilt() {
                    self.rebuild.refresh(&self.world, &self.plan);
                    self.rebuild.restore_all(&mut self.world);
                }
                rebuild::top_up_liquids(&mut self.world, &self.plan);
                self.targets.clear();
            }
            HomePhase::Alert => {}
        }
    }
}

#[cfg(test)]
mod tests {
    fn island_width() -> usize {
        scene_settings().map_size.dimensions().0 as usize
    }

    #[test]
    fn winter_homes_are_blanketed_in_snow() {
        use crate::calendar::{Holiday, Theme};
        use sf_game::Season;
        for theme in [Theme::Season(Season::Hiver), Theme::Holiday(Holiday::Noel)] {
            let home = Home::new_for(5, theme);
            let snowy = (0..home.world.width())
                .filter(|&x| {
                    let top = (0..home.world.height())
                        .find(|&y| ground::cell(&home.world, x, y) != Material::Empty);
                    top.is_some_and(|y| ground::cell(&home.world, x, y) == Material::Snow)
                })
                .count();
            assert!(snowy > island_width() / 2, "{theme:?}");
            assert_eq!(home.plan.checksum(), {
                let mut again = Home::new_for(5, theme);
                again.world.step();
                again.plan.checksum()
            });
        }
        let autumn = Home::new_for(5, Theme::Season(Season::Automne));
        assert_eq!(
            autumn.world.checksum(),
            Home::new(5, false).world.checksum()
        );
    }

    #[test]
    fn green_homes_get_three_rows_of_grass_on_the_exposed_ground() {
        use crate::calendar::{Holiday, Theme};
        use sf_game::Season;
        let themes = [
            Theme::Season(Season::Printemps),
            Theme::Season(Season::Ete),
            Theme::Holiday(Holiday::Paques),
            Theme::Holiday(Holiday::FeteNationale),
            Theme::Holiday(Holiday::SaintValentin),
        ];
        for theme in themes {
            let home = Home::new_for(5, theme);
            let mut grassy = 0;
            for x in 0..home.world.width() {
                let top = (0..home.world.height())
                    .find(|&y| ground::cell(&home.world, x, y) != Material::Empty);
                let Some(top) = top else {
                    continue;
                };
                if ground::cell(&home.world, x, top) == Material::Grass {
                    grassy += 1;
                    for row in 0..GRASS_ROWS {
                        let material = ground::cell(&home.world, x, top + row);
                        assert!(
                            material == Material::Grass || !ground::supports(material),
                            "{theme:?} {x} {row} {material:?}"
                        );
                    }
                }
            }
            assert!(grassy > island_width() / 2, "{theme:?}");
        }
        for theme in [
            Theme::Season(Season::Automne),
            Theme::Holiday(Holiday::Halloween),
        ] {
            let home = Home::new_for(5, theme);
            assert_eq!(
                home.world.checksum(),
                Home::new(5, false).world.checksum(),
                "{theme:?}"
            );
        }
    }

    use super::*;
    use sf_game::tuning::SEA_MARGIN;
    use sf_sim::MaterialKind;

    const STEP: f32 = 1.0 / 60.0;

    fn run(home: &mut Home, seconds: f32) -> Vec<HomePhase> {
        let mut seen = vec![home.phase()];
        for _ in 0..(seconds * 60.0) as usize {
            home.tick(STEP);
            if seen.last() != Some(&home.phase()) {
                seen.push(home.phase());
            }
        }
        seen
    }

    fn solid(material: sf_sim::Material) -> bool {
        matches!(material.kind(), MaterialKind::Static | MaterialKind::Powder)
    }

    #[test]
    fn the_backdrop_map_is_a_generated_map() {
        let home = Home::new(21, false);
        let expected = generated_map(21);
        assert_eq!(
            (home.world.width(), home.world.height()),
            scene_settings().grid_size()
        );
        assert_eq!(home.world.checksum(), expected.checksum());
        for y in 0..home.world.height() {
            for x in 0..home.world.width() {
                assert_eq!(home.world.material(x, y), expected.material(x, y));
                assert_eq!(home.plan.material(x, y), expected.material(x, y));
            }
        }
        assert_ne!(Home::new(22, false).world.checksum(), home.world.checksum());
    }

    #[test]
    fn home_planes_target_the_island() {
        let (width, _) = map_size();
        let island = SEA_MARGIN as f32..=(width - SEA_MARGIN) as f32;
        let outside = |x: f32| x < 0.0 || x > width as f32;
        let mut home = Home::new(34, false);
        let (mut missiles, mut crates, mut entries, mut exits) = (0, 0, 0, 0);
        let mut jets: Vec<(u32, f32)> = Vec::new();
        let mut plane: Option<f32> = None;
        let (mut leftmost, mut rightmost) = (f32::MAX, f32::MIN);
        for _ in 0..(130 * 60) {
            home.tick(STEP);
            for missile in home.raid.missiles() {
                assert!(island.contains(&missile.x), "missile {}", missile.x);
                leftmost = leftmost.min(missile.x);
                rightmost = rightmost.max(missile.x);
                missiles += 1;
            }
            if let Some(supply) = home.cargo.supply() {
                assert!(island.contains(&supply.center_x()), "{}", supply.x);
                crates += 1;
            }
            let now: Vec<(u32, f32)> = home
                .raid
                .jets()
                .iter()
                .filter(|jet| jet.launched)
                .map(|jet| (jet.delay.to_bits(), jet.x))
                .collect();
            for (id, x) in &now {
                if !jets.iter().any(|(known, _)| known == id) {
                    assert!(outside(*x), "jet entry {x}");
                    entries += 1;
                }
            }
            if home.phase() == HomePhase::Raid || home.phase() == HomePhase::Lull {
                for (id, x) in &jets {
                    if !now.iter().any(|(known, _)| known == id) {
                        assert!(outside(*x), "jet exit {x}");
                        exits += 1;
                    }
                }
            }
            jets = now;
            let flying = home.cargo.plane().map(|cargo| cargo.x);
            match (plane, flying) {
                (None, Some(x)) => assert!(outside(x), "cargo entry {x}"),
                (Some(x), None) => assert!(outside(x), "cargo exit {x}"),
                _ => {}
            }
            plane = flying;
        }
        assert!(missiles > 0 && crates > 0 && entries > 0 && exits > 0);
        let covered = (rightmost - leftmost) / (island.end() - island.start());
        assert!(covered >= 0.85, "{leftmost} {rightmost}");
    }

    #[test]
    fn the_cycle_loops_in_order() {
        let mut home = Home::new(31, false);
        let seen = run(&mut home, 75.0);
        assert!(seen.starts_with(&[
            HomePhase::Calm,
            HomePhase::Alert,
            HomePhase::Raid,
            HomePhase::Lull,
            HomePhase::Rebuild,
            HomePhase::Party,
            HomePhase::Calm,
            HomePhase::Alert,
        ]));
    }

    #[test]
    fn raid_carves_craters_in_the_map() {
        let mut home = Home::new(32, false);
        let mut explosions = 0;
        let mut worst = 0;
        for _ in 0..(40 * 60) {
            explosions += home.tick(STEP).blasts.len();
            if home.phase() == HomePhase::Lull {
                worst = worst.max(rebuild::differences(&home.world, &home.plan).len());
            }
        }
        assert!(explosions >= 8, "{explosions}");
        assert!(worst > 150, "{worst}");
    }

    #[test]
    fn rebuild_restores_the_original_map() {
        let mut home = Home::new(33, false);
        let mut seen_party = false;
        for _ in 0..(60 * 60) {
            home.tick(STEP);
            if home.phase() == HomePhase::Party {
                seen_party = true;
                break;
            }
        }
        assert!(seen_party);
        let mut original = 0;
        let mut back = 0;
        for y in 0..home.plan.height() {
            for x in 0..home.plan.width() {
                let planned = home.plan.material(x, y);
                if solid(planned) {
                    original += 1;
                    back += usize::from(home.world.material(x, y) == planned);
                }
            }
        }
        assert!(back * 100 >= original * 98, "{back} of {original}");
        assert!(home.raid.missiles().is_empty());
    }

    #[test]
    fn the_cargo_drop_lands_and_is_collected() {
        let mut home = Home::new(34, false);
        let mut released = false;
        let mut pickups = 0;
        for _ in 0..(70 * 60) {
            let events = home.tick(STEP);
            released |= home.cargo.supply().is_some();
            pickups += events.pickups.len();
            if pickups > 0 {
                break;
            }
        }
        assert!(released);
        assert_eq!(pickups, 1);
        assert!(home.cargo.supply().is_none());
    }

    #[test]
    #[ignore]
    fn update_cost_stays_within_budget() {
        let mut home = Home::new(40, false);
        let ticks = 90 * 60;
        let mut worst = 0.0f32;
        let started = std::time::Instant::now();
        for _ in 0..ticks {
            let tick_started = std::time::Instant::now();
            home.tick(STEP);
            worst = worst.max(tick_started.elapsed().as_secs_f32() * 1000.0);
        }
        let average = started.elapsed().as_secs_f32() * 1000.0 / ticks as f32;
        println!("update average {average:.4} ms worst {worst:.4} ms");
        assert!(average < 0.5, "{average}");
    }

    #[test]
    fn fleeing_people_spread_out() {
        let mut home = Home::new(41, false);
        let (first, last) = sf_game::spawn::land_span(&home.world);
        while home.phase() != HomePhase::Raid {
            home.tick(STEP);
        }
        while home.phase() == HomePhase::Raid {
            home.tick(STEP);
        }
        let columns: Vec<f32> = home.crowd.visible().map(|person| person.x).collect();
        for x in &columns {
            assert!(*x >= (first + 8) as f32 && *x <= (last - 8) as f32, "{x}");
        }
        let left = columns.iter().cloned().fold(f32::MAX, f32::min);
        let right = columns.iter().cloned().fold(f32::MIN, f32::max);
        assert!(right - left > (last - first) as f32 / 3.0, "{left} {right}");
    }

    #[test]
    fn home_is_deterministic_per_seed() {
        let checksum = |seed| {
            let mut home = Home::new(seed, false);
            run(&mut home, 25.0);
            home.world.checksum()
        };
        assert_eq!(checksum(5), checksum(5));
        assert_ne!(checksum(5), checksum(6));
    }

    #[test]
    fn economy_keeps_fewer_people() {
        let mut home = Home::new(1, true);
        assert_eq!(home.crowd.visible().count(), ECONOMY_COUNT);
        home.set_economy(false);
        assert_eq!(home.crowd.visible().count(), FULL_COUNT);
    }

    #[test]
    fn a_whole_cycle_keeps_people_on_the_map() {
        let mut home = Home::new(35, false);
        let width = home.world.width() as f32;
        let height = home.world.height() as f32;
        for _ in 0..(80 * 60) {
            home.tick(STEP);
            for person in home.crowd.visible() {
                assert!((0.0..width).contains(&person.x));
                assert!((0.0..height).contains(&person.y));
            }
        }
    }
}
