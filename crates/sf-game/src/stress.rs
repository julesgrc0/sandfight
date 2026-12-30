use crate::building::BuildingKind;
use crate::mapgen::generate;
use crate::{
    Bot, BotLevel, Cargo, CrateKind, Facing, FlyoverKind, Game, GameSettings, MapSize, Phase,
    TerrainMode, TickInput, WeaponKind,
};
use serde::Serialize;
use sf_core::{IRect, IVec2, Rng};
use sf_sim::{Material, World};

pub const PLAYERS: usize = 4;
const UNITS_PER_PLAYER: u8 = 4;
const EXPLOSION_PERIOD: u32 = 10;
const EXPLOSION_RADIUS: (i32, i32) = (12, 32);
const DAM_COLLAPSE_TICK: u32 = 120;
const DAM_THICKNESS: i32 = 3;
const FLOOD_TOP_DIVISOR: i32 = 6;
const FLOOD_DEPTH_NUMERATOR: i32 = 4;
const FLOOD_DEPTH_DENOMINATOR: i32 = 9;
const REACTION_PERIOD: u32 = 90;
const REACTION_RADIUS: (i32, i32) = (5, 14);
const FOREST_FIRES: usize = 12;
const FOREST_FIRE_RADIUS: i32 = 3;
const FOREST_SCAN_STEP: usize = 7;
const FLYOVER_PERIOD: u32 = 300;
const BUILDING_ROW_DIVISOR: i32 = 8;
const STRIKE_MISSILES: i32 = 3;
const STRESS_BUILDINGS: [BuildingKind; 4] = [
    BuildingKind::Turret,
    BuildingKind::Interceptor,
    BuildingKind::Tesla,
    BuildingKind::Fan,
];
const SUPPLY_CRATES: i32 = 2;
const MATCH_TICK_LIMIT: u32 = 20_000;
const EVERYTHING_TICKS: u32 = 1200;
const SCRIPT_SALT: u64 = 0x0571_2e55;
const REACTION_MATERIALS: [Material; 8] = [
    Material::Water,
    Material::Lava,
    Material::Ice,
    Material::Oil,
    Material::Fire,
    Material::Acid,
    Material::Steam,
    Material::Gunpowder,
];

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize)]
pub enum Scenario {
    Explosions,
    Flood,
    Reactions,
    Flyovers,
    FullMatch,
    Everything,
}

impl Scenario {
    pub const ALL: [Scenario; 6] = [
        Scenario::Explosions,
        Scenario::Flood,
        Scenario::Reactions,
        Scenario::Flyovers,
        Scenario::FullMatch,
        Scenario::Everything,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Scenario::Explosions => "explosions",
            Scenario::Flood => "deluge",
            Scenario::Reactions => "reactions",
            Scenario::Flyovers => "avions",
            Scenario::FullMatch => "partie",
            Scenario::Everything => "tout",
        }
    }

    pub fn default_ticks(self) -> u32 {
        match self {
            Scenario::FullMatch => MATCH_TICK_LIMIT,
            Scenario::Flyovers => 1800,
            _ => EVERYTHING_TICKS,
        }
    }

    fn explodes(self) -> bool {
        matches!(self, Scenario::Explosions | Scenario::Everything)
    }

    fn floods(self) -> bool {
        matches!(self, Scenario::Flood | Scenario::Everything)
    }

    fn reacts(self) -> bool {
        matches!(self, Scenario::Reactions | Scenario::Everything)
    }

    fn builds(self) -> bool {
        self == Scenario::Everything
    }

    fn flies(self) -> bool {
        matches!(self, Scenario::Flyovers | Scenario::Everything)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct StressConfig {
    pub size: MapSize,
    pub seed: u64,
    pub ticks: u32,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Serialize)]
pub struct TickSample {
    pub millis: f64,
    pub active_chunks: u32,
    pub visited_cells: u32,
    pub moved_cells: u32,
    pub dirty_rects: u32,
    pub dirty_cells: u64,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Serialize)]
pub struct Summary {
    pub mean: f64,
    pub p95: f64,
    pub p99: f64,
    pub max: f64,
}

pub fn summarize(values: &[f64]) -> Summary {
    if values.is_empty() {
        return Summary::default();
    }
    let mut ordered = values.to_vec();
    ordered.sort_by(f64::total_cmp);
    let rank = |fraction: f64| {
        let index = (fraction * ordered.len() as f64).ceil() as usize;
        ordered[index.clamp(1, ordered.len()) - 1]
    };
    Summary {
        mean: ordered.iter().sum::<f64>() / ordered.len() as f64,
        p95: rank(0.95),
        p99: rank(0.99),
        max: ordered[ordered.len() - 1],
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct StressReport {
    pub scenario: Scenario,
    pub size: &'static str,
    pub ticks_run: u32,
    pub match_over: bool,
    pub tick_millis: Summary,
    pub worst_tick: u32,
    pub active_chunks: Summary,
    pub visited_cells: Summary,
    pub moved_cells: Summary,
    pub dirty_rects: Summary,
    pub dirty_cells: Summary,
    pub snapshot_bytes: usize,
    pub snapshot_millis: f64,
    pub checksum_millis: f64,
    pub checksum: u64,
}

pub fn settings(size: MapSize) -> GameSettings {
    GameSettings {
        map_size: size,
        terrain: TerrainMode::Generated,
        units_per_player: UNITS_PER_PLAYER,
        crates: crate::CrateRate::Frequent,
        ..GameSettings::default()
    }
}

fn flood_rows(height: i32) -> (i32, i32) {
    let top = height / FLOOD_TOP_DIVISOR;
    (
        top,
        top + height * FLOOD_DEPTH_NUMERATOR / FLOOD_DEPTH_DENOMINATOR,
    )
}

fn flood_columns((first, last): (i32, i32)) -> (i32, i32) {
    let width = last - first + 1;
    (first + width / 8, first + width - width / 8)
}

fn fill_pool(world: &mut World, bounds: (i32, i32)) {
    let (top, bottom) = flood_rows(world.height());
    let (left, right) = flood_columns(bounds);
    for y in top..bottom {
        for x in left..right {
            if world.material(x, y) == Material::Empty {
                world.place(x, y, Material::Water);
            }
        }
    }
    for x in left - DAM_THICKNESS..right + DAM_THICKNESS {
        for y in bottom..bottom + DAM_THICKNESS {
            world.place(x, y, Material::Rock);
        }
    }
    for y in top..bottom {
        for offset in 0..DAM_THICKNESS {
            world.place(left - 1 - offset, y, Material::Rock);
            world.place(right + offset, y, Material::Rock);
        }
    }
}

fn break_dam(world: &mut World, bounds: (i32, i32)) {
    let (top, bottom) = flood_rows(world.height());
    let (left, right) = flood_columns(bounds);
    for y in top..bottom + DAM_THICKNESS {
        for offset in 0..DAM_THICKNESS {
            world.place(left - 1 - offset, y, Material::Empty);
            world.place(right + offset, y, Material::Empty);
        }
    }
    world.wake_all();
}

fn ignite_forests(world: &mut World) {
    let mut lit = 0;
    let cells = world.width() as usize * world.height() as usize;
    for index in (0..cells).step_by(FOREST_SCAN_STEP) {
        let x = (index % world.width() as usize) as i32;
        let y = (index / world.width() as usize) as i32;
        if matches!(world.material(x, y), Material::Wood | Material::Leaves) {
            world.spawn_blob(x, y - 1, FOREST_FIRE_RADIUS, Material::Fire);
            lit += 1;
            if lit == FOREST_FIRES {
                break;
            }
        }
    }
}

fn place_buildings(game: &mut Game, (first, last): (i32, i32)) {
    let gap = (last - first) / (STRESS_BUILDINGS.len() as i32 + 1);
    let y = game.world().height() / BUILDING_ROW_DIVISOR;
    for (owner, kind) in STRESS_BUILDINGS.into_iter().enumerate() {
        let top_left = IVec2 {
            x: first + gap * (owner as i32 + 1),
            y,
        };
        game.add_building(kind, owner as u8, top_left, Facing::Right);
    }
}

pub struct Script {
    scenario: Scenario,
    rng: Rng,
}

impl Script {
    pub fn new(scenario: Scenario, seed: u64) -> Script {
        Script {
            scenario,
            rng: Rng::new(seed ^ SCRIPT_SALT),
        }
    }

    pub fn apply(&mut self, game: &mut Game, tick: u32) {
        let width = game.world().width();
        let height = game.world().height();
        let bounds = game.play_bounds();
        let (first, last) = bounds;
        if self.scenario.builds() && tick == 0 {
            place_buildings(game, bounds);
        }
        if self.scenario.floods() {
            if tick == 0 {
                fill_pool(game.world_mut(), bounds);
            }
            if tick == DAM_COLLAPSE_TICK {
                break_dam(game.world_mut(), bounds);
            }
        }
        if self.scenario.reacts() {
            if tick == 0 {
                ignite_forests(game.world_mut());
            }
            if tick.is_multiple_of(REACTION_PERIOD) {
                let material = REACTION_MATERIALS
                    [(tick / REACTION_PERIOD) as usize % REACTION_MATERIALS.len()];
                let x = self.rng.range_i32(first, last);
                let y = self.rng.range_i32(height / 6, height * 2 / 3);
                let radius = self.rng.range_i32(REACTION_RADIUS.0, REACTION_RADIUS.1);
                game.world_mut().spawn_blob(x, y, radius, material);
            }
        }
        if self.scenario.explodes() && tick.is_multiple_of(EXPLOSION_PERIOD) {
            let x = self.rng.range_i32(first, last);
            let y = self.rng.range_i32(height / 4, height - 1);
            let radius = self.rng.range_i32(EXPLOSION_RADIUS.0, EXPLOSION_RADIUS.1);
            game.world_mut().explode(x, y, radius);
        }
        if self.scenario.flies() && tick.is_multiple_of(FLYOVER_PERIOD) {
            self.launch_flyovers(game, width, tick);
        }
    }

    fn launch_flyovers(&mut self, game: &mut Game, width: i32, tick: u32) {
        let from_left = (tick / FLYOVER_PERIOD).is_multiple_of(2);
        let missiles = (0..STRIKE_MISSILES)
            .map(|_| Cargo::Missile {
                x: self.rng.range_i32(0, width - 1),
            })
            .collect();
        game.launch_flyover(FlyoverKind::Strike { owner: 0 }, from_left, missiles);
        let crates = (0..SUPPLY_CRATES)
            .map(|index| Cargo::Crate {
                kind: if index == 0 {
                    CrateKind::Health
                } else {
                    CrateKind::Ammo(WeaponKind::Rocket)
                },
                x: self.rng.range_i32(0, width - 1),
            })
            .collect();
        game.launch_flyover(FlyoverKind::Supply, !from_left, crates);
    }
}

fn worst_tick(samples: &[TickSample]) -> u32 {
    samples
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.millis.total_cmp(&b.1.millis))
        .map_or(0, |(index, _)| index as u32)
}

fn controlled(phase: Phase) -> bool {
    matches!(
        phase,
        Phase::TurnIntro | Phase::Action | Phase::Retreat | Phase::TimeChoice
    )
}

struct Outcome {
    samples: Vec<TickSample>,
    match_over: bool,
    snapshot_bytes: usize,
    snapshot_millis: f64,
    checksum_millis: f64,
    checksum: u64,
}

struct StressMatch {
    game: Game,
    bots: Vec<Bot>,
    script: Script,
}

impl StressMatch {
    fn new(scenario: Scenario, config: StressConfig) -> StressMatch {
        let settings = settings(config.size);
        let world = generate(&settings, PLAYERS, config.seed);
        let game = Game::new(settings, PLAYERS, &world, config.seed);
        let bots = (0..PLAYERS)
            .map(|player| Bot::new(player as u8, BotLevel::Moyen, config.seed ^ player as u64))
            .collect();
        let script = Script::new(scenario, config.seed);
        StressMatch { game, bots, script }
    }

    fn next_input(&mut self, tick: u32) -> Option<TickInput> {
        if self.game.phase() == Phase::MatchOver {
            return None;
        }
        self.script.apply(&mut self.game, tick);
        Some(match self.game.active_player() {
            Some(player) if controlled(self.game.phase()) => {
                self.bots[usize::from(player)].input(&self.game)
            }
            _ => TickInput::default(),
        })
    }
}

pub fn observe(scenario: Scenario, config: StressConfig, seen: &mut dyn FnMut(&Game, Vec<IRect>)) {
    let mut stress = StressMatch::new(scenario, config);
    for tick in 0..config.ticks {
        let Some(input) = stress.next_input(tick) else {
            break;
        };
        stress.game.step(&input);
        let dirty = stress.game.take_render_dirty();
        stress.game.drain_events();
        seen(&stress.game, dirty);
    }
}

fn simulate(scenario: Scenario, config: StressConfig, clock: &mut dyn FnMut() -> f64) -> Outcome {
    let mut stress = StressMatch::new(scenario, config);
    let mut samples = Vec::new();
    for tick in 0..config.ticks {
        let Some(input) = stress.next_input(tick) else {
            break;
        };
        let game = &mut stress.game;
        let started = clock();
        game.step(&input);
        let millis = (clock() - started) * 1000.0;
        let stats = game.world().last_stats();
        let dirty = game.take_render_dirty();
        game.drain_events();
        samples.push(TickSample {
            millis,
            active_chunks: stats.active_chunks,
            visited_cells: stats.visited_cells,
            moved_cells: stats.moved_cells,
            dirty_rects: dirty.len() as u32,
            dirty_cells: dirty.iter().map(|rect| rect.area() as u64).sum(),
        });
    }
    let game = stress.game;
    let started = clock();
    let snapshot_bytes = game.save().len();
    let snapshot_millis = (clock() - started) * 1000.0;
    let started = clock();
    let checksum = game.checksum();
    let checksum_millis = (clock() - started) * 1000.0;
    Outcome {
        samples,
        match_over: game.phase() == Phase::MatchOver,
        snapshot_bytes,
        snapshot_millis,
        checksum_millis,
        checksum,
    }
}

pub fn run(
    scenario: Scenario,
    config: StressConfig,
    repeats: u32,
    clock: &mut dyn FnMut() -> f64,
) -> StressReport {
    let mut best = simulate(scenario, config, clock);
    for _ in 1..repeats.max(1) {
        let again = simulate(scenario, config, clock);
        for (kept, sample) in best.samples.iter_mut().zip(&again.samples) {
            kept.millis = kept.millis.min(sample.millis);
        }
        best.snapshot_millis = best.snapshot_millis.min(again.snapshot_millis);
        best.checksum_millis = best.checksum_millis.min(again.checksum_millis);
    }
    let samples = best.samples;
    let column = |read: fn(&TickSample) -> f64| -> Summary {
        summarize(&samples.iter().map(read).collect::<Vec<f64>>())
    };
    StressReport {
        scenario,
        size: config.size.name_fr(),
        ticks_run: samples.len() as u32,
        match_over: best.match_over,
        tick_millis: column(|sample| sample.millis),
        worst_tick: worst_tick(&samples),
        active_chunks: column(|sample| f64::from(sample.active_chunks)),
        visited_cells: column(|sample| f64::from(sample.visited_cells)),
        moved_cells: column(|sample| f64::from(sample.moved_cells)),
        dirty_rects: column(|sample| f64::from(sample.dirty_rects)),
        dirty_cells: column(|sample| sample.dirty_cells as f64),
        snapshot_bytes: best.snapshot_bytes,
        snapshot_millis: best.snapshot_millis,
        checksum_millis: best.checksum_millis,
        checksum: best.checksum,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_TICKS: u32 = 240;

    fn small(ticks: u32) -> StressConfig {
        StressConfig {
            size: MapSize::Small,
            seed: 11,
            ticks,
        }
    }

    fn silent_clock() -> impl FnMut() -> f64 {
        let mut now = 0.0;
        move || {
            now += 0.001;
            now
        }
    }

    #[test]
    fn the_flood_stays_within_the_play_bounds() {
        assert_eq!(flood_columns((0, 1279)), (160, 1120));
        assert_eq!(flood_columns((160, 1439)), (320, 1280));
    }

    #[test]
    fn stress_scenarios_are_deterministic() {
        for scenario in Scenario::ALL {
            let first = run(scenario, small(TEST_TICKS), 1, &mut silent_clock());
            let second = run(scenario, small(TEST_TICKS), 1, &mut silent_clock());
            assert_eq!(first.checksum, second.checksum, "{}", scenario.name());
            assert_eq!(first.ticks_run, second.ticks_run);
            assert_eq!(first.snapshot_bytes, second.snapshot_bytes);
        }
    }

    #[test]
    fn stress_scenarios_diverge_from_a_quiet_match() {
        let quiet = run(
            Scenario::FullMatch,
            small(TEST_TICKS),
            1,
            &mut silent_clock(),
        );
        let stormy = run(
            Scenario::Explosions,
            small(TEST_TICKS),
            1,
            &mut silent_clock(),
        );
        assert_ne!(quiet.checksum, stormy.checksum);
        assert!(stormy.moved_cells.max > quiet.moved_cells.max);
    }

    #[test]
    fn the_everything_scenario_runs_with_buildings() {
        let mut kinds = Vec::new();
        observe(Scenario::Everything, small(2), &mut |game, _| {
            kinds = game
                .buildings()
                .iter()
                .map(|building| building.kind)
                .collect();
        });
        assert_eq!(kinds, STRESS_BUILDINGS);
    }

    #[test]
    fn summary_uses_nearest_rank() {
        let values: Vec<f64> = (1..=100).map(f64::from).collect();
        let summary = summarize(&values);
        assert_eq!(summary.p95, 95.0);
        assert_eq!(summary.p99, 99.0);
        assert_eq!(summary.max, 100.0);
        assert_eq!(summary.mean, 50.5);
        assert_eq!(summarize(&[]), Summary::default());
    }
}
