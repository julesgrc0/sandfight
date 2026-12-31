pub(crate) mod arena;
mod basins;
mod breakthrough;
mod cavern;
mod caves;
mod chambers;
mod crates;
mod decor;
mod depths;
mod dwelling;
mod excavation;
mod island;
mod landings;
mod mines;
pub mod noise;
mod relief;
mod strait;
mod structures;
#[cfg(test)]
mod survey;
mod walk;

use crate::map_options::{Climate, Landform, LavaPools, MapOptions, Structures, Vegetation};
use crate::scene::BridgePart;
use crate::settings::GameSettings;
use crate::skyline::Skyline;
pub(crate) use cavern::WALL_REACH;
use island::Shore;
pub use island::sea_level;
use noise::fold_seed;
pub use relief::smooth_profile;
use sf_core::{Rng, hash32};
use sf_profile::Name;
use sf_sim::{Material, World};
use walk::Sweep;

pub(crate) const BEDROCK_ROWS: i32 = 2;
const SOIL_DIVISOR: i32 = 18;
const SOIL_MIN: i32 = 6;

pub(crate) fn soil_base(height: i32) -> i32 {
    (height / SOIL_DIVISOR).max(SOIL_MIN)
}

const STRUCTURE_CAP: i32 = 3;
const MANY_STRUCTURES: i32 = 5;
const MANY_STRUCTURE_ROUNDS: i32 = 2;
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
const SEED_SPELEOTHEMS: u32 = 8;
const SEED_CRATES: u32 = 9;
const SEED_LAVA: u32 = 10;
const PLANS: u32 = 4;
const MAX_SEALED_PERCENT: usize = 12;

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

    fn wanted(self, climate: Climate) -> Biome {
        match climate {
            Climate::Any => self,
            Climate::Temperate => Biome::Temperate,
            Climate::Desert => Biome::Desert,
            Climate::Frozen => Biome::Frozen,
        }
    }
}

#[derive(Clone)]
pub(crate) struct Canvas {
    width: i32,
    height: i32,
    cells: Vec<Material>,
    reserved: Vec<bool>,
    passage: Vec<Sweep>,
    kept: Vec<bool>,
    built: Vec<bool>,
}

impl Canvas {
    fn new(width: i32, height: i32) -> Canvas {
        Canvas {
            width,
            height,
            cells: vec![Material::Empty; width as usize * height as usize],
            reserved: vec![false; width as usize * height as usize],
            passage: vec![Sweep::Clear; width as usize * height as usize],
            kept: vec![false; width as usize * height as usize],
            built: vec![false; width as usize * height as usize],
        }
    }

    pub(crate) fn width(&self) -> i32 {
        self.width
    }

    pub(crate) fn height(&self) -> i32 {
        self.height
    }

    #[inline(always)]
    fn index(&self, x: i32, y: i32) -> Option<usize> {
        (x >= 0 && y >= 0 && x < self.width && y < self.height)
            .then(|| y as usize * self.width as usize + x as usize)
    }

    #[inline(always)]
    pub(crate) fn get(&self, x: i32, y: i32) -> Material {
        self.index(x, y)
            .map_or(Material::Bedrock, |index| self.cells[index])
    }

    pub(crate) fn set(&mut self, x: i32, y: i32, material: Material) {
        if let Some(index) = self.index(x, y) {
            self.cells[index] = material;
        }
    }

    #[inline(always)]
    pub(crate) fn is_built(&self, x: i32, y: i32) -> bool {
        self.index(x, y).is_some_and(|index| self.built[index])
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
    pub sites: Vec<Site>,
    pub buried_crates: Vec<(i32, i32)>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SiteKind {
    Stairs,
    Chamber,
    Mine,
    Dwelling,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Site {
    pub kind: SiteKind,
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Site {
    fn around(kind: SiteKind, profile: &[mines::Column], mouth: (i32, i32), top: i32) -> Site {
        let (left, right, bottom) = profile.iter().fold(
            (mouth.0, mouth.0, mouth.1),
            |(left, right, bottom), column| {
                (
                    left.min(column.x),
                    right.max(column.x),
                    bottom.max(column.feet + 1),
                )
            },
        );
        Site {
            kind,
            left,
            top,
            right,
            bottom,
        }
    }
}

#[derive(Clone)]
pub(crate) struct Work {
    pub site: Site,
    pub galleries: Vec<Vec<(i32, i32)>>,
}

#[derive(Copy, Clone)]
pub struct Entrance {
    pub mouth: (i32, i32),
    pub bottom: (i32, i32),
}

#[derive(Clone)]
pub(crate) struct Lake {
    pub left: i32,
    pub right: i32,
    pub level: i32,
}

#[derive(Clone)]
pub(crate) struct Chamber {
    pub left: i32,
    pub right: i32,
    pub top: i32,
    pub bottom: i32,
}

impl Chamber {
    pub(crate) fn contains(&self, x: i32, y: i32) -> bool {
        (self.left..=self.right).contains(&x) && (self.top..=self.bottom).contains(&y)
    }
}

#[derive(Clone)]
pub(crate) struct Terrain {
    pub biome: Biome,
    pub surface: Vec<i32>,
    pub lakes: Vec<Lake>,
    pub occupied: Vec<(i32, i32)>,
    pub inland: (i32, i32),
    pub strait: Option<(i32, i32)>,
    pub entrances: Vec<Entrance>,
    pub filled_caves: usize,
    pub stalactites: Vec<(i32, i32)>,
    pub stalagmites: Vec<(i32, i32)>,
    pub anchors: Vec<(i32, i32)>,
    pub routes: Vec<Vec<(i32, i32)>>,
    pub chambers: Vec<Chamber>,
    pub stairways: Vec<Site>,
    pub works: Vec<Work>,
    pub ceiling: i32,
}

impl Terrain {
    pub(crate) fn bare(biome: Biome, surface: Vec<i32>, inland: (i32, i32)) -> Terrain {
        Terrain {
            biome,
            surface,
            lakes: Vec::new(),
            occupied: Vec::new(),
            inland,
            strait: None,
            entrances: Vec::new(),
            filled_caves: 0,
            stalactites: Vec::new(),
            stalagmites: Vec::new(),
            anchors: Vec::new(),
            routes: Vec::new(),
            chambers: Vec::new(),
            stairways: Vec::new(),
            works: Vec::new(),
            ceiling: 0,
        }
    }

    pub(crate) fn surface_at(&self, x: i32) -> i32 {
        let last = self.surface.len() as i32 - 1;
        self.surface[x.clamp(0, last) as usize]
    }

    pub(crate) fn is_occupied(&self, left: i32, right: i32) -> bool {
        self.occupied
            .iter()
            .any(|&(other_left, other_right)| left <= other_right && right >= other_left)
    }

    pub(crate) fn crosses_strait(&self, left: i32, right: i32) -> bool {
        self.strait
            .is_some_and(|(first, last)| left <= last && right >= first)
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

struct Widened {
    world: World,
    canvas: Canvas,
    margin: i32,
    buried_crates: Vec<(i32, i32)>,
}

fn widen(settings: &GameSettings, island: &Canvas, terrain: &Terrain, seed: u64) -> Widened {
    let folded = fold_seed(seed);
    let settings = settings.sanitized();
    let margin = settings.sea_margin();
    let edge_seed = stage_seed(folded, SEED_SEA);
    let canvas = if settings.is_underground() {
        cavern::wall_in(island, margin, edge_seed)
    } else {
        island.with_sea(margin, terrain, edge_seed)
    };
    let world = into_world(&canvas, seed);
    let buried_crates = crates::bury(&world, terrain, margin, stage_seed(folded, SEED_CRATES));
    Widened {
        world,
        canvas,
        margin,
        buried_crates,
    }
}

fn widened(settings: &GameSettings, player_count: usize, seed: u64) -> (Widened, Terrain) {
    let (island, terrain) = draft(settings, player_count, seed);
    (widen(settings, &island, &terrain, seed), terrain)
}

pub fn generate_scene(
    settings: &GameSettings,
    player_count: usize,
    seed: u64,
) -> (World, Vec<(i32, i32)>) {
    let _map = sf_profile::span(Name::Map);
    let (map, _) = widened(settings, player_count, seed);
    (map.world, map.buried_crates)
}

pub fn generate_shaped(
    settings: &GameSettings,
    player_count: usize,
    skyline: &Skyline,
    seed: u64,
) -> (World, Vec<(i32, i32)>) {
    let _map = sf_profile::span(Name::Map);
    let (island, terrain) = shaped_draft(settings, player_count, skyline, seed);
    let map = widen(settings, &island, &terrain, seed);
    (map.world, map.buried_crates)
}

pub fn generate_with_entrances(
    settings: &GameSettings,
    player_count: usize,
    seed: u64,
) -> (World, Layout) {
    let (
        Widened {
            world,
            canvas,
            margin,
            buried_crates,
        },
        terrain,
    ) = widened(settings, player_count, seed);
    let shift = |(x, y): (i32, i32)| (x + margin, y);
    let is_hollow = |&(x, y): &(i32, i32)| canvas.get(x, y) == Material::Empty;
    let rooms = terrain.chambers.iter().map(|chamber| Site {
        kind: SiteKind::Chamber,
        left: chamber.left,
        top: chamber.top,
        right: chamber.right,
        bottom: chamber.bottom,
    });
    let sites = terrain
        .stairways
        .iter()
        .copied()
        .chain(terrain.works.iter().map(|work| work.site))
        .chain(rooms)
        .map(|site| Site {
            left: site.left + margin,
            right: site.right + margin,
            ..site
        })
        .collect();
    let layout = Layout {
        sites,
        buried_crates,
        entrances: terrain
            .entrances
            .into_iter()
            .map(|entrance| Entrance {
                mouth: shift(entrance.mouth),
                bottom: shift(entrance.bottom),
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
            .chain(terrain.works.into_iter().flat_map(|work| work.galleries))
            .map(|route| route.into_iter().map(shift).collect::<Vec<_>>())
            .filter(|route| route.iter().any(is_hollow))
            .collect(),
    };
    (world, layout)
}

struct Underground {
    canvas: Canvas,
    terrain: Terrain,
    rng: Rng,
    folded: u32,
    options: MapOptions,
}

struct Plan {
    canvas: Canvas,
    terrain: Terrain,
    sealed: usize,
}

fn plan_caves(
    canvas: &Canvas,
    terrain: &Terrain,
    original: &[Material],
    options: &MapOptions,
    (folded, turn): (u32, u32),
) -> Plan {
    let (mut canvas, mut terrain) = (canvas.clone(), terrain.clone());
    let tunnels = hash32(folded, SEED_TUNNELS, turn);
    caves::connect(&mut canvas, &mut terrain, options, tunnels);
    caves::seal_unusable(&mut canvas, original);
    let speleothems = stage_seed(folded, SEED_SPELEOTHEMS);
    let sealed = caves::settle(&mut canvas, &mut terrain, speleothems);
    Plan {
        canvas,
        terrain,
        sealed,
    }
}

fn open_caves(
    canvas: &Canvas,
    terrain: &Terrain,
    original: &[Material],
    options: &MapOptions,
    folded: u32,
) -> Plan {
    let mut best = plan_caves(canvas, terrain, original, options, (folded, 0));
    for turn in 1..PLANS {
        if best.sealed <= MAX_SEALED_PERCENT {
            break;
        }
        let plan = plan_caves(canvas, terrain, original, options, (folded, turn));
        if plan.sealed < best.sealed {
            best = plan;
        }
    }
    best
}

fn dig_underground(
    settings: &GameSettings,
    skyline: Option<(&Skyline, usize)>,
    seed: u64,
) -> Underground {
    let settings = settings.sanitized();
    let options = settings.map;
    let (width, height) = settings.map_size.dimensions();
    let folded = fold_seed(seed);
    let mut rng = Rng::new(seed);
    let biome = Biome::pick(&mut rng).wanted(options.climate);
    let lava = rng.chance(LAVA_NUMERATOR, LAVA_DENOMINATOR);
    let mut canvas = Canvas::new(width, height);
    let sea_seed = stage_seed(folded, SEED_SEA);
    let strait = (options.landform == Landform::Twins).then(|| strait::span(width, sea_seed));
    let shore = skyline.map_or(Shore::Wide, |_| Shore::Narrow);
    let inland = island::inland_span(width, sea_seed, shore);
    let relief_seed = stage_seed(folded, SEED_RELIEF);
    let mut terrain = match skyline {
        Some((line, zones)) => {
            relief::follow(biome, line.rows(), relief_seed, (height, zones), inland)
        }
        None => relief::shape(
            &mut rng,
            biome,
            &options,
            relief_seed,
            (width, height),
            (inland, strait),
        ),
    };
    island::shape(&mut terrain, sea_seed, height, shore);
    if skyline.is_some() {
        basins::flood(&mut terrain, options.lakes, height);
    }
    if options.great_bridge {
        strait::grade(&mut terrain, height);
    }
    relief::lay_layers(
        &mut canvas,
        &terrain,
        stage_seed(folded, SEED_SOIL),
        stage_seed(folded, SEED_SKIN),
    );
    island::lay_beach(&mut canvas, &terrain);
    if skyline.is_some() {
        island::drown_grass(&mut canvas, &terrain);
    }
    relief::fill_lakes(&mut canvas, &terrain);
    island::fill_sea(&mut canvas, &terrain);
    let original = canvas.cells.clone();
    if let Some(density) = caves::Density::of(options.caves) {
        caves::carve(
            &mut canvas,
            &terrain,
            density,
            stage_seed(folded, SEED_CAVES),
        );
        caves::seal_unusable(&mut canvas, &original);
    }
    match options.lava {
        LavaPools::Any if lava => {
            let basins = rng.range_i32(1, BASIN_MAX);
            caves::lava_basins(&mut canvas, &mut rng, basins);
        }
        LavaPools::Always => caves::spread_basins(&mut canvas, stage_seed(folded, SEED_LAVA)),
        LavaPools::Any | LavaPools::None => {}
    }
    let Plan {
        mut canvas,
        terrain,
        ..
    } = open_caves(&canvas, &terrain, &original, &options, folded);
    caves::drain_leaks(&mut canvas);
    Underground {
        canvas,
        terrain,
        rng,
        folded,
        options,
    }
}

pub fn bridge_parts(settings: &GameSettings, world: &World, seed: u64) -> Vec<BridgePart> {
    let settings = settings.sanitized();
    let bridged = settings.terrain.is_natural()
        && settings.map.landform == Landform::Twins
        && settings.map.great_bridge;
    if !bridged {
        return Vec::new();
    }
    let (width, _) = settings.map_size.dimensions();
    let span = strait::span(width, stage_seed(fold_seed(seed), SEED_SEA));
    strait::structure(span, world, settings.sea_margin())
}

fn structure_plan(structures: Structures, player_count: usize) -> (i32, i32) {
    match structures {
        Structures::None => (0, 0),
        Structures::Normal => (1, (player_count as i32 / 2 + 1).clamp(1, STRUCTURE_CAP)),
        Structures::Many => (MANY_STRUCTURE_ROUNDS, MANY_STRUCTURES),
    }
}

fn draft(settings: &GameSettings, player_count: usize, seed: u64) -> (Canvas, Terrain) {
    if settings.is_underground() {
        return cavern::draft(settings, player_count, seed);
    }
    let (mut canvas, terrain) = drafted(settings, player_count, seed);
    if terrain.strait.is_some() {
        breakthrough::fill_unreachable(&mut canvas, &terrain);
    }
    (canvas, terrain)
}

fn shaped_draft(
    settings: &GameSettings,
    player_count: usize,
    skyline: &Skyline,
    seed: u64,
) -> (Canvas, Terrain) {
    let drawn = Some((skyline, player_count));
    furnish(player_count, dig_underground(settings, drawn, seed))
}

fn drafted(settings: &GameSettings, player_count: usize, seed: u64) -> (Canvas, Terrain) {
    furnish(player_count, dig_underground(settings, None, seed))
}

fn furnish(player_count: usize, dug: Underground) -> (Canvas, Terrain) {
    let Underground {
        mut canvas,
        mut terrain,
        mut rng,
        folded,
        options,
    } = dug;
    if terrain.strait.is_some() {
        breakthrough::open_sealed(&mut canvas, &mut terrain);
    }
    caves::pockets(&mut canvas, &terrain, &mut rng);
    let (rounds, count) = structure_plan(options.structures, player_count);
    for _ in 0..rounds {
        structures::build(&mut canvas, &mut terrain, &mut rng, count);
    }
    if options.vegetation != Vegetation::None {
        let dense = options.vegetation == Vegetation::Dense;
        let decor_seed = stage_seed(folded, SEED_DECOR);
        decor::tall_grass(&mut canvas, &terrain, decor_seed, dense);
        decor::trees(&mut canvas, &mut terrain, &mut rng, dense);
    }
    if options.great_bridge {
        strait::build_bridge(&mut canvas, &terrain);
    }
    (canvas, terrain)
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
