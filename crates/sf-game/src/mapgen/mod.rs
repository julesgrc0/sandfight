mod caves;
mod decor;
mod island;
pub mod noise;
mod relief;
mod structures;

use crate::scene::BuildingInterior;
use crate::settings::GameSettings;
pub use island::sea_level;
use noise::fold_seed;
pub use relief::smooth_profile;
use sf_core::{Rng, hash32};
use sf_sim::{Material, World};

pub(crate) const BEDROCK_ROWS: i32 = 2;
const SOIL_DIVISOR: i32 = 18;
const SOIL_MIN: i32 = 6;

pub(crate) fn soil_base(height: i32) -> i32 {
    (height / SOIL_DIVISOR).max(SOIL_MIN)
}

const STRUCTURE_CAP: i32 = 3;
const LAVA_NUMERATOR: u32 = 1;
const LAVA_DENOMINATOR: u32 = 2;
const BASIN_MAX: i32 = 3;
const DESERT_ROLL: i32 = 3;
const FROZEN_ROLL: i32 = 4;
const SEED_RELIEF: u32 = 1;
const SEED_SOIL: u32 = 2;
const SEED_SKIN: u32 = 3;
const SEED_CAVES: u32 = 4;
const SEED_DECOR: u32 = 5;
const SEED_SEA: u32 = 6;
const SEED_TUNNELS: u32 = 7;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Biome {
    Temperate,
    Desert,
    Frozen,
}

impl Biome {
    fn pick(rng: &mut Rng) -> Biome {
        match rng.range_i32(0, FROZEN_ROLL) {
            DESERT_ROLL => Biome::Desert,
            FROZEN_ROLL => Biome::Frozen,
            _ => Biome::Temperate,
        }
    }
}

pub(crate) struct Canvas {
    width: i32,
    height: i32,
    cells: Vec<Material>,
    reserved: Vec<bool>,
    kept: Vec<bool>,
}

impl Canvas {
    fn new(width: i32, height: i32) -> Canvas {
        Canvas {
            width,
            height,
            cells: vec![Material::Empty; width as usize * height as usize],
            reserved: vec![false; width as usize * height as usize],
            kept: vec![false; width as usize * height as usize],
        }
    }

    pub(crate) fn width(&self) -> i32 {
        self.width
    }

    pub(crate) fn height(&self) -> i32 {
        self.height
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        (x >= 0 && y >= 0 && x < self.width && y < self.height)
            .then(|| y as usize * self.width as usize + x as usize)
    }

    pub(crate) fn get(&self, x: i32, y: i32) -> Material {
        self.index(x, y)
            .map_or(Material::Bedrock, |index| self.cells[index])
    }

    pub(crate) fn set(&mut self, x: i32, y: i32, material: Material) {
        if let Some(index) = self.index(x, y) {
            self.cells[index] = material;
        }
    }

    pub(crate) fn set_if_empty(&mut self, x: i32, y: i32, material: Material) {
        if self.get(x, y) == Material::Empty {
            self.set(x, y, material);
        }
    }
}

pub struct Layout {
    pub entrances: Vec<Entrance>,
    pub filled_caves: usize,
    pub caves: Vec<(i32, i32)>,
    pub tunnels: Vec<Vec<(i32, i32)>>,
    pub interiors: Vec<BuildingInterior>,
}

pub struct Entrance {
    pub bottom: (i32, i32),
    pub galleries: Vec<(i32, i32)>,
}

pub(crate) struct Lake {
    pub left: i32,
    pub right: i32,
    pub level: i32,
}

pub(crate) struct Terrain {
    pub biome: Biome,
    pub surface: Vec<i32>,
    pub lakes: Vec<Lake>,
    pub occupied: Vec<(i32, i32)>,
    pub inland: (i32, i32),
    pub entrances: Vec<Entrance>,
    pub filled_caves: usize,
    pub anchors: Vec<(i32, i32)>,
    pub routes: Vec<Vec<(i32, i32)>>,
    pub interiors: Vec<BuildingInterior>,
}

impl Terrain {
    pub(crate) fn surface_at(&self, x: i32) -> i32 {
        let last = self.surface.len() as i32 - 1;
        self.surface[x.clamp(0, last) as usize]
    }

    pub(crate) fn is_occupied(&self, left: i32, right: i32) -> bool {
        self.occupied
            .iter()
            .any(|&(other_left, other_right)| left <= other_right && right >= other_left)
    }

    pub(crate) fn span_surface(&self, left: i32, right: i32) -> (i32, i32) {
        (left..=right).fold((i32::MAX, i32::MIN), |(highest, lowest), x| {
            let y = self.surface_at(x);
            (highest.min(y), lowest.max(y))
        })
    }
}

fn stage_seed(seed: u32, stage: u32) -> u32 {
    hash32(seed, stage, 0)
}

pub fn generate(settings: &GameSettings, player_count: usize, seed: u64) -> World {
    generate_with_entrances(settings, player_count, seed).0
}

pub fn generate_scene(
    settings: &GameSettings,
    player_count: usize,
    seed: u64,
) -> (World, Vec<BuildingInterior>) {
    let (world, layout) = generate_with_entrances(settings, player_count, seed);
    (world, layout.interiors)
}

pub fn generate_with_entrances(
    settings: &GameSettings,
    player_count: usize,
    seed: u64,
) -> (World, Layout) {
    let settings = settings.sanitized();
    let (width, height) = settings.map_size.dimensions();
    let folded = fold_seed(seed);
    let mut rng = Rng::new(seed);
    let biome = Biome::pick(&mut rng);
    let lava = rng.chance(LAVA_NUMERATOR, LAVA_DENOMINATOR);
    let mut canvas = Canvas::new(width, height);
    let sea_seed = stage_seed(folded, SEED_SEA);
    let mut terrain = relief::shape(
        &mut rng,
        biome,
        stage_seed(folded, SEED_RELIEF),
        (width, height),
        island::inland_span(width, sea_seed),
    );
    island::shape(&mut terrain, sea_seed, height);
    relief::lay_layers(
        &mut canvas,
        &terrain,
        stage_seed(folded, SEED_SOIL),
        stage_seed(folded, SEED_SKIN),
    );
    island::lay_beach(&mut canvas, &terrain);
    relief::fill_lakes(&mut canvas, &terrain);
    island::fill_sea(&mut canvas, &terrain);
    let original = canvas.cells.clone();
    caves::carve(&mut canvas, &terrain, stage_seed(folded, SEED_CAVES));
    caves::seal_unusable(&mut canvas, &original);
    if lava {
        let basins = rng.range_i32(1, BASIN_MAX);
        caves::lava_basins(&mut canvas, &mut rng, basins);
    }
    caves::connect(&mut canvas, &mut terrain, stage_seed(folded, SEED_TUNNELS));
    caves::seal_unusable(&mut canvas, &original);
    caves::settle(&mut canvas, &mut terrain);
    caves::pockets(&mut canvas, &terrain, &mut rng);
    let structures = (player_count as i32 / 2 + 1).clamp(1, STRUCTURE_CAP);
    structures::build(&mut canvas, &mut terrain, &mut rng, structures);
    let decor_seed = stage_seed(folded, SEED_DECOR);
    decor::tall_grass(&mut canvas, &terrain, decor_seed);
    decor::trees(&mut canvas, &mut terrain, &mut rng);
    let margin = settings.sea_margin();
    let canvas = canvas.with_sea(margin, &terrain, sea_seed);
    let shift = |(x, y): (i32, i32)| (x + margin, y);
    let is_hollow = |&(x, y): &(i32, i32)| canvas.get(x, y) == Material::Empty;
    let layout = Layout {
        interiors: terrain
            .interiors
            .into_iter()
            .map(|interior| interior.shifted(margin))
            .collect(),
        entrances: terrain
            .entrances
            .into_iter()
            .map(|entrance| Entrance {
                bottom: shift(entrance.bottom),
                galleries: entrance.galleries.into_iter().map(shift).collect(),
            })
            .collect(),
        filled_caves: terrain.filled_caves,
        caves: terrain
            .anchors
            .into_iter()
            .map(shift)
            .filter(is_hollow)
            .collect(),
        tunnels: terrain
            .routes
            .into_iter()
            .map(|route| route.into_iter().map(shift).collect::<Vec<_>>())
            .filter(|route| route.iter().any(is_hollow))
            .collect(),
    };
    (into_world(&canvas, seed), layout)
}

fn into_world(canvas: &Canvas, seed: u64) -> World {
    let mut world = World::new(canvas.width, canvas.height, seed);
    for y in 0..canvas.height {
        for x in 0..canvas.width {
            let material = canvas.get(x, y);
            if material != Material::Empty {
                world.place(x, y, material);
            }
        }
    }
    world.prune_floating_clusters();
    world.wake_all();
    world
}
