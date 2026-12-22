use crate::brush::Stroke;
use sf_game::mapgen::generate;
use sf_game::{GameSettings, MapSize, TerrainMode};
use sf_sim::World;
use sf_sim::scenes::{busy_scene, calm_scene};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SandboxSize {
    Petite,
    Moyenne,
    Grande,
    Immense,
}

impl SandboxSize {
    pub const ALL: [SandboxSize; 4] = [
        SandboxSize::Petite,
        SandboxSize::Moyenne,
        SandboxSize::Grande,
        SandboxSize::Immense,
    ];

    pub fn dims(self) -> (i32, i32) {
        match self {
            SandboxSize::Petite => (320, 180),
            SandboxSize::Moyenne => (480, 270),
            SandboxSize::Grande => (640, 360),
            SandboxSize::Immense => (960, 540),
        }
    }

    pub fn map_size(self) -> MapSize {
        match self {
            SandboxSize::Petite => MapSize::Small,
            SandboxSize::Moyenne => MapSize::Medium,
            SandboxSize::Grande => MapSize::Large,
            SandboxSize::Immense => MapSize::Huge,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SandboxSize::Petite => "Petite",
            SandboxSize::Moyenne => "Moyenne",
            SandboxSize::Grande => "Grande",
            SandboxSize::Immense => "Immense",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Vide,
    Animee,
    Calme,
    Generee,
}

impl Scene {
    pub const ALL: [Scene; 4] = [Scene::Vide, Scene::Animee, Scene::Calme, Scene::Generee];

    pub fn label(self) -> &'static str {
        match self {
            Scene::Vide => "Vide",
            Scene::Animee => "Animée",
            Scene::Calme => "Calme",
            Scene::Generee => "Générée",
        }
    }
}

const GENERATED_PLAYERS: usize = 4;

pub struct Sandbox {
    world: World,
    seed: u64,
    pub paused: bool,
    pending_steps: u32,
}

impl Sandbox {
    pub fn new(size: SandboxSize, seed: u64) -> Self {
        let (width, height) = size.dims();
        Self {
            world: World::new(width, height, seed),
            seed,
            paused: false,
            pending_steps: 0,
        }
    }

    pub fn load(&mut self, scene: Scene, size: SandboxSize) {
        self.world = match scene {
            Scene::Vide => {
                let (width, height) = size.dims();
                World::new(width, height, self.seed)
            }
            Scene::Animee => busy_scene(self.seed),
            Scene::Calme => calm_scene(self.seed),
            Scene::Generee => {
                let settings = GameSettings {
                    map_size: size.map_size(),
                    terrain: TerrainMode::Generated,
                    ..GameSettings::default()
                };
                generate(&settings, GENERATED_PLAYERS, self.seed)
            }
        };
        self.pending_steps = 0;
    }

    pub fn reseed(&mut self, seed: u64) {
        self.seed = seed;
    }

    pub fn world(&self) -> &World {
        &self.world
    }

    pub fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }

    pub fn apply(&mut self, stroke: Stroke) -> u32 {
        match stroke {
            Stroke::Line {
                from,
                to,
                radius,
                mat,
            } => {
                let clip = self.world.bounds();
                self.world
                    .paint_line(from.0, from.1, to.0, to.1, radius, mat, clip)
            }
            Stroke::Explode { at, radius } => {
                if self.world.in_bounds(at.0, at.1) {
                    self.world.explode(at.0, at.1, radius).removed
                } else {
                    0
                }
            }
        }
    }

    pub fn clear(&mut self) {
        self.world = World::new(self.world.width(), self.world.height(), self.seed);
    }

    pub fn toggle_pause(&mut self) {
        self.paused = !self.paused;
        self.pending_steps = 0;
    }

    pub fn request_step(&mut self) {
        if self.paused {
            self.pending_steps += 1;
        }
    }

    pub fn run(&mut self, ticks: u32) -> u32 {
        let count = if self.paused {
            std::mem::take(&mut self.pending_steps)
        } else {
            ticks
        };
        for _ in 0..count {
            self.world.step();
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brush::MAX_RADIUS;
    use sf_sim::Material;

    fn line(from: (i32, i32), to: (i32, i32), radius: i32) -> Stroke {
        Stroke::Line {
            from,
            to,
            radius,
            mat: Material::Sand,
        }
    }

    #[test]
    fn stroke_outside_map_is_clipped() {
        let mut sandbox = Sandbox::new(SandboxSize::Petite, 1);
        assert_eq!(sandbox.apply(line((-50, -50), (-10, -10), 5)), 0);
        assert_eq!(sandbox.world().count(Material::Sand), 0);
        let painted = sandbox.apply(line((-10, 10), (10, 10), 2));
        assert!(painted > 0 && painted <= 13 * 5);
    }

    #[test]
    fn huge_fast_stroke_is_bounded() {
        let mut sandbox = Sandbox::new(SandboxSize::Immense, 1);
        let painted = sandbox.apply(line((0, 0), (959, 539), MAX_RADIUS));
        assert!(painted <= 960 * 540);
    }

    #[test]
    fn explosion_fires_on_press_inside_the_map_only() {
        let mut sandbox = Sandbox::new(SandboxSize::Petite, 1);
        let clip = sandbox.world().bounds();
        sandbox
            .world_mut()
            .paint_circle(100, 100, 10, Material::Sand, clip);
        sandbox.world_mut().drain_events();
        assert_eq!(
            sandbox.apply(Stroke::Explode {
                at: (-20, 50),
                radius: 12
            }),
            0
        );
        assert!(sandbox.world_mut().drain_events().is_empty());
        let removed = sandbox.apply(Stroke::Explode {
            at: (100, 100),
            radius: 12,
        });
        assert!(removed > 0);
        assert_eq!(sandbox.world_mut().drain_events().len(), 1);
    }

    #[test]
    fn pause_and_single_step() {
        let mut sandbox = Sandbox::new(SandboxSize::Petite, 1);
        sandbox.toggle_pause();
        assert_eq!(sandbox.run(4), 0);
        sandbox.request_step();
        sandbox.request_step();
        assert_eq!(sandbox.run(4), 2);
        assert_eq!(sandbox.run(4), 0);
        sandbox.toggle_pause();
        assert_eq!(sandbox.run(3), 3);
        sandbox.request_step();
        sandbox.toggle_pause();
        assert_eq!(sandbox.run(4), 0);
        sandbox.toggle_pause();
        assert_eq!(sandbox.run(2), 2);
    }

    #[test]
    fn scenes_load() {
        let mut sandbox = Sandbox::new(SandboxSize::Petite, 1);
        sandbox.load(Scene::Animee, SandboxSize::Petite);
        assert_eq!(
            (sandbox.world().width(), sandbox.world().height()),
            (480, 270)
        );
        sandbox.load(Scene::Calme, SandboxSize::Petite);
        let calm = calm_scene(1);
        assert_eq!(
            (sandbox.world().width(), sandbox.world().height()),
            (calm.width(), calm.height())
        );
        sandbox.load(Scene::Vide, SandboxSize::Grande);
        assert_eq!(
            (sandbox.world().width(), sandbox.world().height()),
            (640, 360)
        );
    }

    #[test]
    fn generated_scene_follows_the_size_and_the_seed() {
        let mut sandbox = Sandbox::new(SandboxSize::Petite, 1);
        sandbox.load(Scene::Generee, SandboxSize::Grande);
        assert_eq!(
            (sandbox.world().width(), sandbox.world().height()),
            GameSettings {
                map_size: sf_game::MapSize::Large,
                terrain: TerrainMode::Generated,
                ..GameSettings::default()
            }
            .grid_size()
        );
        assert!(sandbox.world().count(Material::Dirt) > 0);
        let first = sandbox.world().checksum();
        sandbox.reseed(2);
        sandbox.load(Scene::Generee, SandboxSize::Grande);
        assert_ne!(sandbox.world().checksum(), first);
        sandbox.reseed(1);
        sandbox.load(Scene::Generee, SandboxSize::Grande);
        assert_eq!(sandbox.world().checksum(), first);
    }

    #[test]
    fn clear_keeps_size() {
        let mut sandbox = Sandbox::new(SandboxSize::Moyenne, 1);
        sandbox.apply(line((10, 10), (20, 10), 3));
        sandbox.clear();
        assert_eq!(
            (sandbox.world().width(), sandbox.world().height()),
            (480, 270)
        );
        assert_eq!(sandbox.world().count(Material::Sand), 0);
    }
}
