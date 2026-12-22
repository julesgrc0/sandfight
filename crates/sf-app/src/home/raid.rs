use crate::home::{span, unit};
use sf_core::Rng;
use sf_game::tuning::SEA_MARGIN;
use sf_game::{AIRSTRIKE_START_Y, JET_TOP};
use sf_sim::{MaterialKind, World};

pub const GRAVITY: f32 = 120.0;
pub const INHERITED_SPEED: f32 = 0.3;
pub const SPAWN_WINDOW_SECONDS: f32 = 5.0;
pub const JET_LEAD: f32 = 20.0;
pub const DROP_LEFT: f32 = SEA_MARGIN as f32 + 16.0;
pub const DROP_RIGHT: f32 = SEA_MARGIN as f32 + 400.0;
pub const BLAST_RADIUS: i32 = 5;
pub const TEAM_COUNT: i32 = 8;
const OFFSCREEN_MARGIN: f32 = 25.0;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Blast {
    pub x: i32,
    pub y: i32,
    pub radius: i32,
}

#[derive(Clone, Debug)]
pub struct Jet {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub team: usize,
    pub delay: f32,
    pub launched: bool,
    pub missiles_left: u32,
    interval: f32,
    timer: f32,
}

impl Jet {
    pub fn facing_right(&self) -> bool {
        self.vx > 0.0
    }
}

#[derive(Copy, Clone, Debug)]
pub struct Missile {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
}

#[derive(Clone, Debug)]
pub struct Raid {
    rng: Rng,
    elapsed: f32,
    jets: Vec<Jet>,
    missiles: Vec<Missile>,
}

impl Raid {
    pub fn new(seed: u64) -> Raid {
        Raid {
            rng: Rng::new(seed),
            elapsed: 0.0,
            jets: Vec::new(),
            missiles: Vec::new(),
        }
    }

    pub fn jets(&self) -> &[Jet] {
        &self.jets
    }

    pub fn missiles(&self) -> &[Missile] {
        &self.missiles
    }

    pub fn clear(&mut self) {
        self.jets.clear();
        self.missiles.clear();
    }

    pub fn start(&mut self, width: i32) {
        self.clear();
        self.elapsed = 0.0;
        let (entry, exit) = flight_ends(width);
        let count = self.rng.range_i32(2, 3) as u32;
        let slot = SPAWN_WINDOW_SECONDS / count as f32;
        for index in 0..count {
            let speed = span(&mut self.rng, 55.0, 75.0);
            let rightwards = self.rng.chance(1, 2);
            let missiles = self.rng.range_i32(5, 7) as u32;
            let crossing = (DROP_RIGHT - DROP_LEFT) / speed;
            self.jets.push(Jet {
                x: if rightwards { entry } else { exit },
                y: JET_TOP as f32,
                vx: if rightwards { speed } else { -speed },
                team: self.rng.range_i32(0, TEAM_COUNT - 1) as usize,
                delay: slot * index as f32 + unit(&mut self.rng) * slot * 0.9,
                launched: false,
                missiles_left: missiles,
                interval: crossing / (missiles as f32 + 1.0),
                timer: 0.0,
            });
        }
    }

    pub fn drop_missile(&mut self, x: f32, y: f32, vx: f32) {
        self.missiles.push(Missile {
            x,
            y,
            vx: vx * INHERITED_SPEED,
            vy: 0.0,
        });
    }

    pub fn step(&mut self, world: &mut World, dt: f32, dropping: bool) -> Vec<Blast> {
        self.elapsed += dt;
        let mut drops = Vec::new();
        for jet in &mut self.jets {
            if !jet.launched {
                if self.elapsed < jet.delay {
                    continue;
                }
                jet.launched = true;
            }
            jet.x += jet.vx * dt;
            let over_map = (DROP_LEFT..=DROP_RIGHT).contains(&jet.x);
            if dropping && over_map && jet.missiles_left > 0 {
                jet.timer += dt;
                if jet.timer >= jet.interval {
                    jet.timer -= jet.interval;
                    jet.missiles_left -= 1;
                    drops.push((jet.x, AIRSTRIKE_START_Y as f32, jet.vx));
                }
            }
        }
        for (x, y, vx) in drops {
            self.drop_missile(x, y, vx);
        }
        let (entry, exit) = flight_ends(world.width());
        self.jets.retain(|jet| {
            !jet.launched || (jet.x > entry - OFFSCREEN_MARGIN && jet.x < exit + OFFSCREEN_MARGIN)
        });
        let mut blasts = Vec::new();
        let mut falling = Vec::new();
        for missile in std::mem::take(&mut self.missiles) {
            match fall(missile, world, dt) {
                Ok(blast) => {
                    world.explode(blast.x, blast.y, blast.radius);
                    blasts.push(blast);
                }
                Err(missile) => falling.push(missile),
            }
        }
        self.missiles = falling;
        blasts
    }
}

fn flight_ends(width: i32) -> (f32, f32) {
    (-JET_LEAD, width as f32 + JET_LEAD)
}

fn fall(mut missile: Missile, world: &World, dt: f32) -> Result<Blast, Missile> {
    missile.vy += GRAVITY * dt;
    let (dx, dy) = (missile.vx * dt, missile.vy * dt);
    let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as i32;
    for step in 1..=steps {
        let fraction = step as f32 / steps as f32;
        let x = (missile.x + dx * fraction).floor() as i32;
        let y = (missile.y + dy * fraction).floor() as i32;
        let below_world = y >= world.height();
        let hit = world.in_bounds(x, y)
            && !matches!(
                world.material(x, y).kind(),
                MaterialKind::Empty | MaterialKind::Gas
            );
        if below_world || hit {
            return Ok(Blast {
                x: x.clamp(0, world.width() - 1),
                y: y.min(world.height() - 1),
                radius: BLAST_RADIUS,
            });
        }
    }
    missile.x += dx;
    missile.y += dy;
    Err(missile)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::map_size;
    use sf_sim::Material;

    fn world_with_ground() -> World {
        let width = map_size().0;
        let mut world = World::new(width, 180, 3);
        for y in 120..180 {
            for x in 0..width {
                world.place(x, y, Material::Dirt);
            }
        }
        world
    }

    #[test]
    fn missiles_only_fall_during_the_raid() {
        let mut world = world_with_ground();
        let mut raid = Raid::new(9);
        raid.start(world.width());
        for _ in 0..(20 * 60) {
            raid.step(&mut world, 1.0 / 60.0, false);
            assert!(raid.missiles().is_empty());
        }
        let mut raid = Raid::new(9);
        raid.start(world.width());
        let mut dropped = false;
        for _ in 0..(12 * 60) {
            raid.step(&mut world, 1.0 / 60.0, true);
            dropped |= !raid.missiles().is_empty();
        }
        assert!(dropped);
    }

    #[test]
    fn jets_cross_the_whole_map_at_airstrike_height() {
        let mut world = world_with_ground();
        let mut raid = Raid::new(4);
        raid.start(world.width());
        let count = raid.jets().len();
        assert!((2..=3).contains(&count));
        let mut extents = std::collections::BTreeMap::new();
        for _ in 0..(25 * 60) {
            raid.step(&mut world, 1.0 / 60.0, true);
            for jet in raid.jets() {
                if jet.launched {
                    assert_eq!(jet.y, JET_TOP as f32);
                    let extent = extents
                        .entry(jet.delay.to_bits())
                        .or_insert((f32::MAX, f32::MIN));
                    *extent = (extent.0.min(jet.x), extent.1.max(jet.x));
                }
            }
        }
        assert_eq!(extents.len(), count);
        assert!(raid.jets().is_empty());
        for (low, high) in extents.into_values() {
            assert!(low <= DROP_LEFT && high >= DROP_RIGHT, "{low} {high}");
        }
    }

    #[test]
    fn each_jet_drops_five_to_seven_missiles() {
        let mut world = world_with_ground();
        let mut raid = Raid::new(21);
        raid.start(world.width());
        let planned: Vec<u32> = raid.jets().iter().map(|jet| jet.missiles_left).collect();
        assert!(planned.iter().all(|count| (5..=7).contains(count)));
        let mut dropped = 0;
        let mut seen = 0;
        for _ in 0..(25 * 60) {
            let before = raid.missiles().len();
            let blasts = raid.step(&mut world, 1.0 / 60.0, true);
            dropped += (raid.missiles().len() + blasts.len()).saturating_sub(before);
            seen += blasts.len();
        }
        assert_eq!(dropped as u32, planned.iter().sum::<u32>());
        assert_eq!(seen as u32, planned.iter().sum::<u32>());
    }

    #[test]
    fn missiles_explode_on_contact() {
        let mut world = world_with_ground();
        let mut raid = Raid::new(1);
        raid.drop_missile(100.0, 40.0, 0.0);
        let before = world.count(Material::Dirt);
        let mut blasts = Vec::new();
        for _ in 0..180 {
            blasts.extend(raid.step(&mut world, 1.0 / 60.0, false));
        }
        assert_eq!(blasts.len(), 1);
        assert_eq!(blasts[0].radius, BLAST_RADIUS);
        assert!((blasts[0].y - 120).abs() <= 1, "{:?}", blasts[0]);
        assert!(raid.missiles().is_empty());
        assert!(world.count(Material::Dirt) < before);
    }

    #[test]
    fn no_missile_survives_the_lull() {
        let mut world = world_with_ground();
        let mut raid = Raid::new(12);
        raid.start(world.width());
        for _ in 0..(16 * 60) {
            raid.step(&mut world, 1.0 / 60.0, true);
        }
        for _ in 0..(3 * 60) {
            raid.step(&mut world, 1.0 / 60.0, false);
        }
        assert!(raid.missiles().is_empty());
    }
}
