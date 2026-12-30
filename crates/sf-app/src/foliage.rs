use crate::gfx::{color, faded};
use crate::graphics::ParticleLevel;
use crate::particles::XorShift;
use crate::weather::{LEAVES, PETALS, SNOW};
use raylib::prelude::*;
use sf_assets::Rgba;
use sf_core::IRect;
use sf_game::Season;
use sf_sim::{Material, MaterialKind, World};

const SWAY_LEAN: f32 = 0.7;
const SWAY_STILL: f32 = 0.55;
const SWAY_GUST: f32 = 0.45;
const SWAY_SPEED: f32 = 1.3;
const SWAY_SPEED_GUST: f32 = 1.2;
const SWAY_PHASE: (f32, f32) = (0.13, 0.31);
const AUTUMN_SECONDS: f32 = 0.5;
const SPRING_SECONDS: f32 = 1.5;
const SUMMER_SECONDS: f32 = 3.0;
const WINTER_SECONDS: f32 = 4.0;
const REDUCED_STRETCH: f32 = 2.0;
const MANY_STRETCH: f32 = 1.0 / 1.5;
const LEAF_SPREAD: (f32, f32) = (0.5, 1.5);
const MAX_LEAVES: usize = 40;
const FALL_SPEED: f32 = 7.0;
const SWING_SPEED: f32 = 5.0;
const SWING_RATE: f32 = 3.0;
const DRIFT_SPEED: f32 = 14.0;
const LEAF_SECONDS: f32 = 7.0;
const FADE_SECONDS: f32 = 1.0;
const MAX_STEP_SECONDS: f32 = 0.25;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct LeafRun {
    pub x: i32,
    pub y: i32,
    pub width: i32,
}

impl LeafRun {
    fn last(&self) -> i32 {
        self.x + self.width - 1
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct FallingLeaf {
    pub x: f32,
    pub y: f32,
    pub tint: Rgba,
    age: f32,
    phase: f32,
}

impl FallingLeaf {
    pub fn alpha(&self) -> f32 {
        ((LEAF_SECONDS - self.age) / FADE_SECONDS).clamp(0.0, 1.0)
    }
}

pub struct Breeze<'a> {
    pub dt: f32,
    pub wind: f32,
    pub view: IRect,
    pub season: Option<Season>,
    pub greens: &'a [Rgba],
    pub level: ParticleLevel,
    pub animated: bool,
}

pub struct Foliage {
    rng: XorShift,
    rows: Vec<Vec<LeafRun>>,
    leaves: Vec<FallingLeaf>,
    due: f32,
    seconds: f32,
    wind: f32,
    stirring: bool,
}

pub fn sway(x: i32, y: i32, seconds: f32, wind: f32) -> i32 {
    let wind = wind.clamp(-1.0, 1.0);
    let phase = seconds * (SWAY_SPEED + SWAY_SPEED_GUST * wind.abs())
        + x as f32 * SWAY_PHASE.0
        + y as f32 * SWAY_PHASE.1;
    let lean = SWAY_LEAN * wind + (SWAY_STILL + SWAY_GUST * wind.abs()) * phase.sin();
    (lean.round() as i32).clamp(-1, 1)
}

fn runs_between(world: &World, y: i32, from: i32, to: i32) -> Vec<LeafRun> {
    let mut runs: Vec<LeafRun> = Vec::new();
    for x in from..=to {
        if world.material(x, y) != Material::Leaves {
            continue;
        }
        match runs.last_mut() {
            Some(run) if run.last() + 1 == x => run.width += 1,
            _ => runs.push(LeafRun { x, y, width: 1 }),
        }
    }
    runs
}

fn shed_seconds(season: Option<Season>) -> f32 {
    match season {
        Some(Season::Automne) => AUTUMN_SECONDS,
        Some(Season::Printemps) => SPRING_SECONDS,
        Some(Season::Hiver) => WINTER_SECONDS,
        Some(Season::Ete) | None => SUMMER_SECONDS,
    }
}

fn catches(world: &World, leaf: &FallingLeaf) -> bool {
    let (x, y) = (leaf.x.floor() as i32, leaf.y.floor() as i32);
    !world.in_bounds(x, y)
        || matches!(
            world.material(x, y).kind(),
            MaterialKind::Static | MaterialKind::Powder | MaterialKind::Liquid
        )
}

impl Foliage {
    pub fn new(seed: u32) -> Foliage {
        let mut rng = XorShift::new(seed);
        let due = rng.between(LEAF_SPREAD.0, LEAF_SPREAD.1);
        Foliage {
            rng,
            rows: Vec::new(),
            leaves: Vec::new(),
            due,
            seconds: 0.0,
            wind: 0.0,
            stirring: false,
        }
    }

    pub fn rebuild(&mut self, world: &World) {
        self.rows = (0..world.height())
            .map(|y| runs_between(world, y, 0, world.width() - 1))
            .collect();
        self.leaves.clear();
    }

    pub fn refresh(&mut self, world: &World, dirty: &[IRect]) {
        if self.rows.len() != world.height() as usize {
            self.rebuild(world);
            return;
        }
        for rect in dirty {
            let rect = rect.intersect(&world.bounds());
            if rect.is_empty() {
                continue;
            }
            for y in rect.min_y..=rect.max_y {
                let row = &mut self.rows[y as usize];
                let first = row.partition_point(|run| run.last() < rect.min_x - 1);
                let end = row.partition_point(|run| run.x <= rect.max_x + 1);
                let (mut from, mut to) = (rect.min_x, rect.max_x);
                if first < end {
                    from = from.min(row[first].x);
                    to = to.max(row[end - 1].last());
                }
                row.splice(first..end, runs_between(world, y, from, to));
            }
        }
    }

    pub fn advance(&mut self, world: &World, breeze: &Breeze) {
        self.stirring = breeze.animated && breeze.level != ParticleLevel::None;
        if !self.stirring {
            self.leaves.clear();
            return;
        }
        let dt = breeze.dt.clamp(0.0, MAX_STEP_SECONDS);
        self.seconds += dt;
        self.wind = breeze.wind.clamp(-1.0, 1.0);
        let drift = self.wind * DRIFT_SPEED;
        for leaf in &mut self.leaves {
            leaf.age += dt;
            let swing = (leaf.phase + leaf.age * SWING_RATE).sin() * SWING_SPEED;
            leaf.x += (swing + drift) * dt;
            leaf.y += FALL_SPEED * dt;
        }
        self.leaves
            .retain(|leaf| leaf.age < LEAF_SECONDS && !catches(world, leaf));
        let stretch = match breeze.level {
            ParticleLevel::Reduced => REDUCED_STRETCH,
            ParticleLevel::Many => MANY_STRETCH,
            ParticleLevel::None | ParticleLevel::Normal => 1.0,
        };
        let interval = shed_seconds(breeze.season) * stretch / (1.0 + self.wind.abs());
        self.due -= dt / interval;
        if self.due <= 0.0 {
            self.due += self.rng.between(LEAF_SPREAD.0, LEAF_SPREAD.1);
            self.shed(world, breeze);
        }
    }

    fn visible(&self, view: IRect) -> impl Iterator<Item = LeafRun> + '_ {
        let top = view.min_y.max(0) as usize;
        let count = (view.max_y + 1).max(0) as usize;
        self.rows
            .iter()
            .take(count)
            .skip(top)
            .flatten()
            .filter(move |run| run.x <= view.max_x && run.last() >= view.min_x)
            .copied()
    }

    fn shed(&mut self, world: &World, breeze: &Breeze) {
        if self.leaves.len() >= MAX_LEAVES {
            return;
        }
        let open = |x: i32, y: i32| {
            world.in_bounds(x, y + 1) && world.material(x, y + 1) == Material::Empty
        };
        let cells: Vec<(i32, i32)> = self
            .visible(breeze.view)
            .flat_map(|run| (run.x..=run.last()).map(move |x| (x, run.y)))
            .filter(|&(x, y)| open(x, y))
            .collect();
        if cells.is_empty() {
            return;
        }
        let (x, y) = cells[self.rng.next_u32() as usize % cells.len()];
        let tints: &[u32] = match breeze.season {
            Some(Season::Automne) => &LEAVES,
            Some(Season::Printemps) => &PETALS,
            Some(Season::Hiver) => &SNOW,
            Some(Season::Ete) | None => &[],
        };
        let pick = self.rng.next_u32() as usize;
        let tint = if tints.is_empty() {
            let Some(&green) = breeze.greens.get(pick % breeze.greens.len().max(1)) else {
                return;
            };
            green
        } else {
            Rgba::hex(tints[pick % tints.len()])
        };
        let phase = self.rng.between(0.0, std::f32::consts::TAU);
        self.leaves.push(FallingLeaf {
            x: x as f32 + 0.5,
            y: (y + 1) as f32,
            tint,
            age: 0.0,
            phase,
        });
    }

    pub fn swayed(&self, view: IRect) -> impl Iterator<Item = (LeafRun, i32)> + '_ {
        self.visible(view)
            .filter(|_| self.stirring)
            .map(|run| {
                let offset = sway(run.x + run.width / 2, run.y, self.seconds, self.wind);
                (run, offset)
            })
            .filter(|&(_, offset)| offset != 0)
    }

    pub fn leaves(&self) -> &[FallingLeaf] {
        &self.leaves
    }

    pub fn draw(
        &self,
        d: &mut impl RaylibDraw,
        texture: &Texture2D,
        origin: (i32, i32),
        size: (i32, i32),
    ) {
        let view = IRect::from_pos_size(origin.0, origin.1, size.0, size.1);
        for (run, offset) in self.swayed(view) {
            d.draw_texture_pro(
                texture,
                Rectangle::new(run.x as f32, run.y as f32, run.width as f32, 1.0),
                Rectangle::new(
                    (run.x + offset - origin.0) as f32,
                    (run.y - origin.1) as f32,
                    run.width as f32,
                    1.0,
                ),
                Vector2::zero(),
                0.0,
                Color::WHITE,
            );
        }
        for leaf in &self.leaves {
            d.draw_rectangle(
                leaf.x.floor() as i32 - origin.0,
                leaf.y.floor() as i32 - origin.1,
                1,
                1,
                color(faded(leaf.tint, leaf.alpha())),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_game::MapSize;
    use sf_game::stress::{Scenario, StressConfig, observe};
    use sf_sim::Cell;

    const GREENS: [Rgba; 2] = [Rgba::hex(0x2f8f3a), Rgba::hex(0x3fa04a)];
    const SIZE: (i32, i32) = (80, 60);

    fn put(world: &mut World, x: i32, y: i32, material: Material) {
        world.set(x, y, Cell::spawn(material, x, y, 1));
    }

    fn tree() -> World {
        let mut world = World::new(SIZE.0, SIZE.1, 1);
        for x in 0..SIZE.0 {
            put(&mut world, x, SIZE.1 - 1, Material::Rock);
        }
        for y in 20..30 {
            for x in 30..50 {
                put(&mut world, x, y, Material::Leaves);
            }
        }
        world
    }

    fn breeze(wind: f32, season: Option<Season>) -> Breeze<'static> {
        Breeze {
            dt: 0.1,
            wind,
            view: IRect::from_pos_size(0, 0, SIZE.0, SIZE.1),
            season,
            greens: &GREENS,
            level: ParticleLevel::Normal,
            animated: true,
        }
    }

    fn grown(world: &World) -> Foliage {
        let mut foliage = Foliage::new(3);
        foliage.rebuild(world);
        foliage
    }

    fn moving(foliage: &Foliage) -> usize {
        foliage.swayed(breeze(0.0, None).view).count()
    }

    #[test]
    fn a_run_is_a_row_of_leaves() {
        let foliage = grown(&tree());
        let runs: Vec<LeafRun> = foliage.rows.iter().flatten().copied().collect();
        assert_eq!(runs.len(), 10);
        assert_eq!(
            runs[0],
            LeafRun {
                x: 30,
                y: 20,
                width: 20
            }
        );
    }

    #[test]
    fn a_refresh_equals_a_rebuild() {
        let config = StressConfig {
            size: MapSize::Small,
            seed: 5,
            ticks: 1,
        };
        let mut world = World::new(1, 1, 1);
        observe(Scenario::Everything, config, &mut |game, _| {
            world = game.world().clone();
        });
        assert!(world.width() > 100);
        let mut foliage = grown(&world);
        let mut rng = XorShift::new(91);
        let (width, height) = (world.width(), world.height());
        for _ in 0..50 {
            let x = (rng.next_u32() % width as u32) as i32;
            let y = (rng.next_u32() % height as u32) as i32;
            let size = (
                1 + (rng.next_u32() % 40) as i32,
                1 + (rng.next_u32() % 20) as i32,
            );
            let rect = IRect::from_pos_size(x, y, size.0, size.1);
            for cy in rect.min_y..=rect.max_y {
                for cx in rect.min_x..=rect.max_x {
                    let material = if rng.next_u32().is_multiple_of(3) {
                        Material::Empty
                    } else {
                        Material::Leaves
                    };
                    put(&mut world, cx, cy, material);
                }
            }
            foliage.refresh(&world, &[rect]);
            assert_eq!(foliage.rows, grown(&world).rows);
        }
    }

    #[test]
    fn a_felled_tree_stops_moving() {
        let mut world = tree();
        let mut foliage = grown(&world);
        foliage.advance(&world, &breeze(1.0, Some(Season::Automne)));
        assert!(moving(&foliage) > 0);
        for y in 20..30 {
            for x in 30..50 {
                put(&mut world, x, y, Material::Empty);
            }
        }
        foliage.refresh(&world, &[IRect::from_pos_size(30, 20, 20, 10)]);
        assert_eq!(moving(&foliage), 0);
        let shed = foliage.leaves().len();
        for _ in 0..100 {
            foliage.advance(&world, &breeze(1.0, Some(Season::Automne)));
            assert!(foliage.leaves().len() <= shed);
        }
    }

    #[test]
    fn strong_wind_leans_leaves_its_way() {
        let mean = |wind: f32| {
            (0..600)
                .map(|step| sway(40, 20, step as f32 / 60.0, wind) as f32)
                .sum::<f32>()
                / 600.0
        };
        assert!(mean(1.0) > 0.0);
        assert!(mean(-1.0) < 0.0);
        for step in 0..600 {
            assert!((-1..=1).contains(&sway(40, 20, step as f32 / 60.0, 1.0)));
        }
    }

    #[test]
    fn still_air_barely_moves() {
        let samples: Vec<i32> = (0..600)
            .flat_map(|step| (0..20).map(move |x| sway(x, 20, step as f32 / 60.0, 0.0)))
            .collect();
        let shifted = samples.iter().filter(|&&offset| offset != 0).count();
        assert!(shifted * 100 < samples.len() * 45);
    }

    fn born(season: Option<Season>, level: ParticleLevel) -> usize {
        let world = tree();
        let mut foliage = grown(&world);
        let mut born = 0;
        for _ in 0..600 {
            foliage.advance(
                &world,
                &Breeze {
                    level,
                    ..breeze(0.0, season)
                },
            );
            born += foliage
                .leaves()
                .iter()
                .filter(|leaf| leaf.age == 0.0)
                .count();
            assert!(foliage.leaves().len() <= MAX_LEAVES);
        }
        born
    }

    #[test]
    fn autumn_sheds_more_than_summer() {
        let autumn = born(Some(Season::Automne), ParticleLevel::Normal);
        let summer = born(Some(Season::Ete), ParticleLevel::Normal);
        assert!(autumn > summer * 3, "{autumn} {summer}");
        assert!(born(Some(Season::Hiver), ParticleLevel::Normal) < summer);
        assert!(born(Some(Season::Automne), ParticleLevel::Reduced) < autumn);
        assert!(born(Some(Season::Automne), ParticleLevel::Many) > autumn);
    }

    #[test]
    fn leaves_take_the_colors_of_the_season() {
        let world = tree();
        for (season, tints) in [
            (Some(Season::Automne), LEAVES.map(Rgba::hex).to_vec()),
            (Some(Season::Printemps), PETALS.map(Rgba::hex).to_vec()),
            (Some(Season::Hiver), SNOW.map(Rgba::hex).to_vec()),
            (Some(Season::Ete), GREENS.to_vec()),
            (None, GREENS.to_vec()),
        ] {
            let mut foliage = grown(&world);
            for _ in 0..80 {
                foliage.advance(&world, &breeze(0.0, season));
            }
            assert!(!foliage.leaves().is_empty(), "{season:?}");
            assert!(
                foliage
                    .leaves()
                    .iter()
                    .all(|leaf| tints.contains(&leaf.tint))
            );
        }
    }

    #[test]
    fn leaves_land_and_vanish() {
        let mut world = tree();
        for x in 0..SIZE.0 {
            put(&mut world, x, 45, Material::Water);
        }
        let mut foliage = grown(&world);
        let mut lowest: f32 = 0.0;
        for _ in 0..400 {
            foliage.advance(&world, &breeze(0.0, Some(Season::Automne)));
            for leaf in foliage.leaves() {
                lowest = lowest.max(leaf.y);
                assert!(leaf.y < 45.0 && leaf.age < LEAF_SECONDS);
            }
        }
        assert!(lowest > 40.0, "{lowest}");
    }

    #[test]
    fn no_animation_no_leaf() {
        let world = tree();
        for (level, animated) in [(ParticleLevel::None, true), (ParticleLevel::Normal, false)] {
            let mut foliage = grown(&world);
            for _ in 0..80 {
                foliage.advance(&world, &breeze(1.0, Some(Season::Automne)));
            }
            assert!(!foliage.leaves().is_empty());
            for _ in 0..80 {
                foliage.advance(
                    &world,
                    &Breeze {
                        level,
                        animated,
                        ..breeze(1.0, Some(Season::Automne))
                    },
                );
                assert!(foliage.leaves().is_empty());
                assert_eq!(moving(&foliage), 0);
            }
        }
    }

    #[test]
    fn the_world_is_left_untouched() {
        let world = tree();
        let before = world.checksum();
        let mut foliage = grown(&world);
        for _ in 0..200 {
            foliage.advance(&world, &breeze(1.0, Some(Season::Automne)));
            let _ = foliage.swayed(breeze(1.0, None).view).count();
        }
        assert_eq!(world.checksum(), before);
    }
}
