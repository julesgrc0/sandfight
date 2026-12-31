use crate::graphics::ParticleLevel;
use crate::particles::{GRAVITY, Grain, Particles};
use sf_assets::{Rgba, palette_color};
use sf_core::IRect;
use sf_game::Season;
use sf_sim::{Material, MaterialKind, World};

const STEP_SECONDS: f32 = 1.0 / 30.0;
const MAX_STEP_SECONDS: f32 = 0.1;
const CELLS_PER_PROBE: i64 = 4000;
const MIN_PROBES: i64 = 4;
const MAX_PROBES: i64 = 40;
const CAP_DIVISOR: usize = 4;
const LAVA_DEPTH: i32 = 3;
const POWDER_WIND: f32 = 0.4;
const SPLASH_GRAINS: usize = 2;

const EMBER_CHANCE: f32 = 1.0 / 2.0;
const LAVA_SMOKE_CHANCE: f32 = 1.0 / 8.0;
const WATER_BUBBLE_CHANCE: f32 = 1.0 / 6.0;
const ACID_BUBBLE_CHANCE: f32 = 1.0 / 3.0;
const FIRE_SMOKE_CHANCE: f32 = 1.0 / 2.0;
const DRIP_CHANCE: f32 = 1.0 / 10.0;
const DUST_CHANCE: f32 = 1.0 / 20.0;
const POLLEN_CHANCE: f32 = 1.0 / 12.0;
const POWDER_CHANCE: f32 = 1.0 / 3.0;

const SMOKE_ALPHA: f32 = 0.45;
const DUST_ALPHA: f32 = 0.35;
const EMBER_SWAY: f32 = 8.0;
const EMBER_SWAY_RATE: f32 = 7.0;
const POLLEN_SWAY: f32 = 5.0;
const POLLEN_SWAY_RATE: f32 = 3.0;
const DRIP_WEIGHT: f32 = 0.4;
const SPLASH_WEIGHT: f32 = 0.5;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Mote {
    Ember,
    Smoke,
    Bubble(Material),
    Drip,
    Dust,
    Pollen,
    Powder,
    Splash,
}

#[derive(Copy, Clone)]
pub struct Air<'a> {
    pub world: &'a World,
    pub view: IRect,
    pub wind: f32,
    pub season: Option<Season>,
    pub level: ParticleLevel,
    pub animated: bool,
    pub dt: f32,
}

pub struct Ambience {
    particles: Particles,
    motes: Vec<Mote>,
    clock: f32,
}

pub fn probes(view: IRect) -> usize {
    (view.area() / CELLS_PER_PROBE).clamp(MIN_PROBES, MAX_PROBES) as usize
}

pub fn ambience_cap(level: ParticleLevel) -> usize {
    level.cap() / CAP_DIVISOR
}

fn tint(key: char, alpha: f32) -> Rgba {
    let base = palette_color(key).unwrap_or(crate::particles::FALLBACK_COLOR);
    crate::gfx::faded(base, alpha)
}

fn solid(material: Material) -> bool {
    matches!(material.kind(), MaterialKind::Static | MaterialKind::Powder)
}

fn ceiling(world: &World, x: i32, y: i32) -> Option<(i32, Material)> {
    (0..y)
        .rev()
        .map(|row| (row, world.material(x, row)))
        .find(|&(_, material)| material != Material::Empty)
}

impl Ambience {
    pub fn new(seed: u32) -> Ambience {
        Ambience {
            particles: Particles::new(seed),
            motes: Vec::new(),
            clock: 0.0,
        }
    }

    pub fn grains(&self) -> &[Grain] {
        self.particles.grains()
    }

    pub fn clear(&mut self) {
        self.particles.clear();
        self.motes.clear();
        self.clock = 0.0;
    }

    pub fn advance(&mut self, air: &Air) {
        if !air.animated || air.level == ParticleLevel::None {
            self.clear();
            return;
        }
        let dt = air.dt.clamp(0.0, MAX_STEP_SECONDS);
        self.drift(air, dt);
        let view = IRect::new(
            air.view.min_x.max(0),
            air.view.min_y.max(0),
            air.view.max_x.min(air.world.width() - 1),
            air.view.max_y.min(air.world.height() - 1),
        );
        if view.is_empty() {
            return;
        }
        self.clock += dt;
        while self.clock >= STEP_SECONDS {
            self.clock -= STEP_SECONDS;
            for _ in 0..probes(view) {
                let x = self.pick(view.min_x, view.width());
                let y = self.pick(view.min_y, view.height());
                self.probe(air, (x, y));
            }
        }
    }

    fn pick(&mut self, from: i32, span: i32) -> i32 {
        from + (self.particles.roll(0.0, span as f32) as i32).min(span - 1)
    }

    fn chance(&mut self, odds: f32) -> bool {
        self.particles.roll(0.0, 1.0) < odds
    }

    fn probe(&mut self, air: &Air, (x, y): (i32, i32)) {
        let world = air.world;
        let open_above = world.material(x, y - 1) == Material::Empty;
        match world.material(x, y) {
            Material::Lava => self.probe_lava(air, (x, y)),
            Material::Water if self.chance(WATER_BUBBLE_CHANCE) => {
                self.bubble(air, (x, y), Material::Water);
            }
            Material::Acid if self.chance(ACID_BUBBLE_CHANCE) => {
                self.bubble(air, (x, y), Material::Acid);
            }
            Material::Fire if self.chance(FIRE_SMOKE_CHANCE) => self.smoke(air, (x, y - 1)),
            Material::Empty => self.probe_cave(air, (x, y)),
            Material::Grass
                if open_above
                    && matches!(air.season, Some(Season::Printemps | Season::Ete))
                    && self.chance(POLLEN_CHANCE) =>
            {
                self.pollen(air, (x, y - 2));
            }
            Material::Snow
                if open_above && air.wind.abs() >= POWDER_WIND && self.chance(POWDER_CHANCE) =>
            {
                self.powder(air, (x, y - 1));
            }
            _ => {}
        }
    }

    fn probe_lava(&mut self, air: &Air, (x, y): (i32, i32)) {
        let Some(row) = (1..=LAVA_DEPTH)
            .map(|rise| y - rise)
            .find(|&row| air.world.material(x, row) == Material::Empty)
        else {
            return;
        };
        if self.chance(EMBER_CHANCE) {
            self.ember(air, (x, row));
        }
        if self.chance(LAVA_SMOKE_CHANCE) {
            self.smoke(air, (x, row));
        }
    }

    fn probe_cave(&mut self, air: &Air, (x, y): (i32, i32)) {
        let Some((row, material)) = ceiling(air.world, x, y) else {
            return;
        };
        let drips = matches!(material, Material::Rock | Material::Dirt | Material::Ice);
        if drips && self.chance(DRIP_CHANCE) {
            self.drip(air, (x, row + 1), material);
        }
        if (drips || material == Material::Bedrock) && self.chance(DUST_CHANCE) {
            self.dust(air, (x, y));
        }
    }

    fn ember(&mut self, air: &Air, at: (i32, i32)) {
        let velocity = (
            self.particles.roll(-3.0, 3.0),
            self.particles.roll(-26.0, -14.0),
        );
        let life = self.particles.roll(0.8, 1.6);
        let color = if self.chance(0.3) { 'y' } else { 'z' };
        self.spawn(
            air.level,
            Mote::Ember,
            grain(at, velocity, life, tint(color, 1.0)),
        );
    }

    fn smoke(&mut self, air: &Air, at: (i32, i32)) {
        let velocity = (
            air.wind * 16.0 + self.particles.roll(-2.0, 2.0),
            self.particles.roll(-14.0, -9.0),
        );
        let smoke = Grain {
            size: 2,
            ..grain(at, velocity, 1.5, tint('h', SMOKE_ALPHA))
        };
        self.spawn(air.level, Mote::Smoke, smoke);
    }

    fn bubble(&mut self, air: &Air, at: (i32, i32), liquid: Material) {
        let rise = self.particles.roll(-12.0, -7.0);
        let life = self.particles.roll(1.2, 2.4);
        let color = if liquid == Material::Acid { 'b' } else { 'u' };
        let bubble = grain(at, (0.0, rise), life, tint(color, 1.0));
        self.spawn(air.level, Mote::Bubble(liquid), bubble);
    }

    fn drip(&mut self, air: &Air, at: (i32, i32), ceiling: Material) {
        let color = if ceiling == Material::Dirt { 'e' } else { 'v' };
        let drop = Grain {
            weight: DRIP_WEIGHT,
            ..grain(at, (0.0, 0.0), 2.5, tint(color, 1.0))
        };
        if air.world.material(at.0, at.1) == Material::Empty {
            self.spawn(air.level, Mote::Drip, drop);
        }
    }

    fn dust(&mut self, air: &Air, at: (i32, i32)) {
        let velocity = (
            self.particles.roll(-2.0, 2.0),
            self.particles.roll(-1.0, 1.5),
        );
        let life = self.particles.roll(3.0, 5.0);
        let dust = grain(at, velocity, life, tint('B', DUST_ALPHA));
        self.spawn(air.level, Mote::Dust, dust);
    }

    fn pollen(&mut self, air: &Air, at: (i32, i32)) {
        let velocity = (
            air.wind * 6.0 + self.particles.roll(-3.0, 3.0),
            self.particles.roll(-4.0, 0.0),
        );
        let life = self.particles.roll(1.5, 3.0);
        let pollen = grain(at, velocity, life, tint('s', 0.9));
        self.spawn(air.level, Mote::Pollen, pollen);
    }

    fn powder(&mut self, air: &Air, at: (i32, i32)) {
        let velocity = (air.wind * self.particles.roll(30.0, 50.0), 0.0);
        let life = self.particles.roll(0.4, 0.9);
        let powder = grain(at, velocity, life, tint('w', 0.8));
        self.spawn(air.level, Mote::Powder, powder);
    }

    fn spawn(&mut self, level: ParticleLevel, mote: Mote, grain: Grain) {
        if self.particles.len() < ambience_cap(level) {
            self.particles.emit(grain, level);
            self.motes.push(mote);
        }
    }

    fn drift(&mut self, air: &Air, dt: f32) {
        let world = air.world;
        let motes = std::mem::take(&mut self.motes);
        let mut kinds = motes.into_iter();
        let mut kept = Vec::new();
        let mut burst = Vec::new();
        self.particles.retain_mut(|grain| {
            let Some(mote) = kinds.next() else {
                return false;
            };
            let from_row = grain.y.floor() as i32;
            travel(grain, mote, dt);
            let (x, y) = (grain.x.floor() as i32, grain.y.floor() as i32);
            let material = world.material(x, y);
            let alive = grain.age < grain.life
                && world.in_bounds(x, y)
                && match mote {
                    Mote::Bubble(liquid) => material == liquid,
                    Mote::Drip => {
                        (from_row..=y).all(|row| world.material(x, row) == Material::Empty)
                    }
                    _ => !solid(material),
                };
            if alive {
                kept.push(mote);
            } else if mote == Mote::Bubble(Material::Acid) && material == Material::Empty {
                burst.push((grain.x, grain.y, grain.tint));
            }
            alive
        });
        self.motes = kept;
        for (x, y, color) in burst {
            self.splash(air.level, (x, y), color);
        }
    }

    fn splash(&mut self, level: ParticleLevel, at: (f32, f32), color: Rgba) {
        for index in 0..SPLASH_GRAINS {
            let side = if index == 0 { -1.0 } else { 1.0 };
            let drop = Grain {
                x: at.0,
                y: at.1,
                vx: side * self.particles.roll(6.0, 14.0),
                vy: self.particles.roll(-26.0, -16.0),
                age: 0.0,
                life: 0.3,
                tint: color,
                weight: SPLASH_WEIGHT,
                drag: 0.0,
                size: 1,
            };
            self.spawn(level, Mote::Splash, drop);
        }
    }
}

fn grain(at: (i32, i32), velocity: (f32, f32), life: f32, tint: Rgba) -> Grain {
    Grain {
        x: at.0 as f32 + 0.5,
        y: at.1 as f32 + 0.5,
        vx: velocity.0,
        vy: velocity.1,
        age: 0.0,
        life,
        tint,
        weight: 0.0,
        drag: 0.0,
        size: 1,
    }
}

fn travel(grain: &mut Grain, mote: Mote, dt: f32) {
    grain.age += dt;
    grain.vy += GRAVITY * grain.weight * dt;
    let sway = match mote {
        Mote::Ember => (grain.age * EMBER_SWAY_RATE).sin() * EMBER_SWAY,
        Mote::Pollen => (grain.age * POLLEN_SWAY_RATE).sin() * POLLEN_SWAY,
        _ => 0.0,
    };
    grain.x += (grain.vx + sway) * dt;
    grain.y += grain.vy * dt;
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    fn world(width: i32, height: i32) -> World {
        World::new(width, height, 1)
    }

    fn fill(world: &mut World, rows: std::ops::Range<i32>, material: Material) {
        for y in rows {
            for x in 0..world.width() {
                world.place(x, y, material);
            }
        }
    }

    fn air(world: &World) -> Air<'_> {
        Air {
            world,
            view: world.bounds(),
            wind: 0.0,
            season: Some(Season::Ete),
            level: ParticleLevel::Normal,
            animated: true,
            dt: FRAME,
        }
    }

    fn run(world: &World, frames: u32) -> Ambience {
        let mut ambience = Ambience::new(5);
        for _ in 0..frames {
            ambience.advance(&air(world));
        }
        ambience
    }

    fn lava() -> World {
        let mut lava = world(200, 120);
        fill(&mut lava, 100..120, Material::Lava);
        lava
    }

    #[test]
    fn lava_throws_rising_embers_and_an_empty_map_stays_still() {
        let lava = lava();
        let ambience = run(&lava, 240);
        let embers = ambience
            .grains()
            .iter()
            .filter(|grain| grain.tint.r == 255 && grain.vy < 0.0 && grain.y < 100.0);
        assert!(embers.count() > 0);
        assert!(run(&world(200, 120), 240).grains().is_empty());
    }

    #[test]
    fn bubbles_never_pass_the_surface() {
        for liquid in [Material::Water, Material::Acid] {
            let mut pool = world(200, 120);
            fill(&mut pool, 60..120, liquid);
            let mut ambience = Ambience::new(9);
            let mut bubbles = 0;
            for _ in 0..600 {
                ambience.advance(&air(&pool));
                for (grain, mote) in ambience.grains().iter().zip(&ambience.motes) {
                    if *mote == Mote::Bubble(liquid) {
                        bubbles += 1;
                        assert!(grain.y.floor() >= 60.0, "{liquid:?} {}", grain.y);
                    }
                }
            }
            assert!(bubbles > 0);
            assert_eq!(ambience.motes.len(), ambience.grains().len());
        }
    }

    #[test]
    fn acid_bubbles_burst_at_the_surface() {
        let mut pool = world(200, 120);
        fill(&mut pool, 60..120, Material::Acid);
        let mut ambience = Ambience::new(9);
        let burst = (0..600).any(|_| {
            ambience.advance(&air(&pool));
            ambience.motes.contains(&Mote::Splash)
        });
        assert!(burst);
    }

    #[test]
    fn drips_stop_on_the_ground() {
        let mut cave = world(200, 120);
        fill(&mut cave, 0..20, Material::Rock);
        fill(&mut cave, 80..82, Material::Rock);
        let mut ambience = Ambience::new(3);
        let mut lowest = 0.0_f32;
        for _ in 0..900 {
            ambience.advance(&air(&cave));
            for (grain, mote) in ambience.grains().iter().zip(&ambience.motes) {
                if *mote == Mote::Drip && grain.x < 200.0 && grain.y < 82.0 {
                    lowest = lowest.max(grain.y);
                }
                assert!(*mote != Mote::Drip || !(80.0..82.0).contains(&grain.y));
            }
        }
        assert!((70.0..80.0).contains(&lowest), "{lowest}");
    }

    #[test]
    fn caps_and_probes_stay_bounded_on_the_largest_view() {
        let largest = IRect::from_pos_size(0, 0, 4000, 2000);
        assert_eq!(probes(largest), 40);
        assert_eq!(probes(IRect::from_pos_size(0, 0, 10, 10)), 4);
        assert_eq!(ambience_cap(ParticleLevel::Normal), 150);
        let mut sea = world(1200, 600);
        fill(&mut sea, 100..600, Material::Acid);
        for level in [ParticleLevel::Reduced, ParticleLevel::Many] {
            let mut ambience = Ambience::new(2);
            for _ in 0..600 {
                ambience.advance(&Air { level, ..air(&sea) });
                assert!(ambience.grains().len() <= ambience_cap(level));
            }
        }
    }

    #[test]
    fn nothing_moves_without_animations_or_particles() {
        let lava = lava();
        for (animated, level) in [(false, ParticleLevel::Normal), (true, ParticleLevel::None)] {
            let mut ambience = run(&lava, 120);
            ambience.advance(&Air {
                animated,
                level,
                ..air(&lava)
            });
            assert!(ambience.grains().is_empty());
        }
    }

    #[test]
    fn grass_and_snow_follow_season_and_wind() {
        let mut meadow = world(400, 60);
        fill(&mut meadow, 40..60, Material::Grass);
        let count = |world: &World, season, wind| {
            let mut ambience = Ambience::new(4);
            for _ in 0..600 {
                ambience.advance(&Air {
                    season,
                    wind,
                    ..air(world)
                });
            }
            ambience.grains().len()
        };
        assert!(count(&meadow, Some(Season::Printemps), 0.0) > 0);
        assert_eq!(count(&meadow, Some(Season::Automne), 0.0), 0);
        let mut field = world(400, 60);
        fill(&mut field, 40..60, Material::Snow);
        assert!(count(&field, Some(Season::Hiver), 0.8) > 0);
        assert_eq!(count(&field, Some(Season::Hiver), 0.2), 0);
    }

    #[test]
    fn same_seed_gives_the_same_grains() {
        let lava = lava();
        assert_eq!(run(&lava, 180).grains(), run(&lava, 180).grains());
    }
}
