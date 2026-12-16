use crate::town::{span, unit};
use sf_core::Rng;
use sf_sim::{MaterialKind, World};

pub const GRAVITY: f32 = 120.0;
pub const INHERITED_SPEED: f32 = 0.3;
pub const SPAWN_WINDOW_SECONDS: f32 = 8.0;
pub const ENTRY_X: f32 = -20.0;
pub const EXIT_X: f32 = 340.0;
pub const TOWN_LEFT: f32 = 16.0;
pub const TOWN_RIGHT: f32 = 304.0;
pub const LANE_TOP: f32 = 28.0;
pub const LANE_BOTTOM: f32 = 70.0;
const OFFSCREEN_MARGIN: f32 = 25.0;
const BOMB_DROP_OFFSET: f32 = 5.0;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Blast {
    pub x: i32,
    pub y: i32,
    pub radius: i32,
}

#[derive(Clone, Debug)]
pub struct Bomber {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub delay: f32,
    pub launched: bool,
    pub bombs_left: u32,
    interval: f32,
    timer: f32,
}

impl Bomber {
    pub fn facing_right(&self) -> bool {
        self.vx > 0.0
    }
}

#[derive(Copy, Clone, Debug)]
pub struct Bomb {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
}

#[derive(Clone, Debug)]
pub struct Raid {
    rng: Rng,
    elapsed: f32,
    bombers: Vec<Bomber>,
    bombs: Vec<Bomb>,
}

impl Raid {
    pub fn new(seed: u64) -> Raid {
        Raid {
            rng: Rng::new(seed),
            elapsed: 0.0,
            bombers: Vec::new(),
            bombs: Vec::new(),
        }
    }

    pub fn bombers(&self) -> &[Bomber] {
        &self.bombers
    }

    pub fn bombs(&self) -> &[Bomb] {
        &self.bombs
    }

    pub fn clear(&mut self) {
        self.bombers.clear();
        self.bombs.clear();
    }

    pub fn start(&mut self) {
        self.clear();
        self.elapsed = 0.0;
        let count = self.rng.range_i32(3, 4) as u32;
        let slot = SPAWN_WINDOW_SECONDS / count as f32;
        for index in 0..count {
            let speed = span(&mut self.rng, 50.0, 70.0);
            let rightwards = self.rng.chance(1, 2);
            let bombs = self.rng.range_i32(6, 9) as u32;
            let crossing = (TOWN_RIGHT - TOWN_LEFT) / speed;
            self.bombers.push(Bomber {
                x: if rightwards { ENTRY_X } else { EXIT_X },
                y: span(&mut self.rng, LANE_TOP, LANE_BOTTOM),
                vx: if rightwards { speed } else { -speed },
                delay: slot * index as f32 + unit(&mut self.rng) * slot * 0.9,
                launched: false,
                bombs_left: bombs,
                interval: crossing / (bombs as f32 + 1.0),
                timer: 0.0,
            });
        }
    }

    pub fn drop_bomb(&mut self, x: f32, y: f32, vx: f32) {
        self.bombs.push(Bomb {
            x,
            y,
            vx: vx * INHERITED_SPEED,
            vy: 0.0,
        });
    }

    pub fn step(&mut self, world: &mut World, dt: f32, dropping: bool) -> Vec<Blast> {
        self.elapsed += dt;
        let mut drops = Vec::new();
        for bomber in &mut self.bombers {
            if !bomber.launched {
                if self.elapsed < bomber.delay {
                    continue;
                }
                bomber.launched = true;
            }
            bomber.x += bomber.vx * dt;
            let over_town = (TOWN_LEFT..=TOWN_RIGHT).contains(&bomber.x);
            if dropping && over_town && bomber.bombs_left > 0 {
                bomber.timer += dt;
                if bomber.timer >= bomber.interval {
                    bomber.timer -= bomber.interval;
                    bomber.bombs_left -= 1;
                    drops.push((bomber.x, bomber.y + BOMB_DROP_OFFSET, bomber.vx));
                }
            }
        }
        for (x, y, vx) in drops {
            self.drop_bomb(x, y, vx);
        }
        self.bombers.retain(|bomber| {
            !bomber.launched
                || (bomber.x > ENTRY_X - OFFSCREEN_MARGIN && bomber.x < EXIT_X + OFFSCREEN_MARGIN)
        });
        let mut blasts = Vec::new();
        let mut falling = Vec::new();
        for bomb in std::mem::take(&mut self.bombs) {
            match fall(bomb, world, dt) {
                Ok(blast) => {
                    let radius = self.rng.range_i32(4, 6);
                    let blast = Blast { radius, ..blast };
                    world.explode(blast.x, blast.y, blast.radius);
                    blasts.push(blast);
                }
                Err(bomb) => falling.push(bomb),
            }
        }
        self.bombs = falling;
        blasts
    }
}

fn fall(mut bomb: Bomb, world: &World, dt: f32) -> Result<Blast, Bomb> {
    bomb.vy += GRAVITY * dt;
    let (dx, dy) = (bomb.vx * dt, bomb.vy * dt);
    let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as i32;
    for step in 1..=steps {
        let fraction = step as f32 / steps as f32;
        let x = (bomb.x + dx * fraction).floor() as i32;
        let y = (bomb.y + dy * fraction).floor() as i32;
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
                radius: 4,
            });
        }
    }
    bomb.x += dx;
    bomb.y += dy;
    Err(bomb)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_sim::Material;

    fn world_with_ground() -> World {
        let mut world = World::new(320, 180, 3);
        for y in 120..180 {
            for x in 0..320 {
                world.place(x, y, Material::Dirt);
            }
        }
        world
    }

    #[test]
    fn bombs_only_fall_during_raid() {
        let mut world = world_with_ground();
        let mut raid = Raid::new(9);
        raid.start();
        for _ in 0..(20 * 60) {
            raid.step(&mut world, 1.0 / 60.0, false);
            assert!(raid.bombs().is_empty());
        }
        let mut raid = Raid::new(9);
        raid.start();
        let mut dropped = false;
        for _ in 0..(12 * 60) {
            raid.step(&mut world, 1.0 / 60.0, true);
            dropped |= !raid.bombs().is_empty();
        }
        assert!(dropped);
    }

    #[test]
    fn bombers_cross_the_whole_town() {
        let mut world = world_with_ground();
        let mut raid = Raid::new(4);
        raid.start();
        let count = raid.bombers().len();
        assert!((3..=4).contains(&count));
        let mut extents = std::collections::HashMap::new();
        for _ in 0..(25 * 60) {
            raid.step(&mut world, 1.0 / 60.0, true);
            for bomber in raid.bombers() {
                if bomber.launched {
                    assert!((LANE_TOP..=LANE_BOTTOM).contains(&bomber.y));
                    let extent = extents
                        .entry(bomber.delay.to_bits())
                        .or_insert((f32::MAX, f32::MIN));
                    *extent = (extent.0.min(bomber.x), extent.1.max(bomber.x));
                }
            }
        }
        assert_eq!(extents.len(), count);
        assert!(raid.bombers().is_empty());
        for (low, high) in extents.into_values() {
            assert!(low <= TOWN_LEFT && high >= TOWN_RIGHT, "{low} {high}");
        }
    }

    #[test]
    fn bombs_explode_on_contact() {
        let mut world = world_with_ground();
        let mut raid = Raid::new(1);
        raid.drop_bomb(100.0, 40.0, 0.0);
        let before = world.count(Material::Dirt);
        let mut blasts = Vec::new();
        for _ in 0..180 {
            blasts.extend(raid.step(&mut world, 1.0 / 60.0, false));
        }
        assert_eq!(blasts.len(), 1);
        assert!((4..=6).contains(&blasts[0].radius));
        assert!((blasts[0].y - 120).abs() <= 1, "{:?}", blasts[0]);
        assert!(raid.bombs().is_empty());
        assert!(world.count(Material::Dirt) < before);
    }

    #[test]
    fn no_bomb_survives_the_lull() {
        let mut world = world_with_ground();
        let mut raid = Raid::new(12);
        raid.start();
        for _ in 0..(12 * 60) {
            raid.step(&mut world, 1.0 / 60.0, true);
        }
        for _ in 0..(3 * 60) {
            raid.step(&mut world, 1.0 / 60.0, false);
        }
        assert!(raid.bombs().is_empty());
    }
}
