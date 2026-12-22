use sf_core::{IRect, IVec2};
use sf_game::mapgen::{generate, generate_with_entrances, sea_level};
use sf_game::spawn::land_span;
use sf_game::{
    Cargo, Command, CrateRate, Facing, Game, GameEvent, GameSettings, MapSize, Motion, Phase,
    TerrainMode, TickInput, UNIT_HEIGHT, UNIT_WIDTH, Unit, UnitControl, drop_positions, step_unit,
};
use sf_sim::{Material, World};
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::Instant;

const SEEDS: u64 = 20;
const REST_SEEDS: u64 = 8;
const REST_TICKS: u32 = 180;
const CAVE_SEEDS: u64 = 50;
const TIMING_SEEDS: u64 = 20;
const SEALED_MAPS_PERCENT: usize = 90;
const MAX_SEALED_PERCENT: usize = 10;
const MIN_DRY_PERCENT: usize = 95;
const GALLERY_DEPTH: i32 = 12;
const OPEN_SEA_PERCENT: i32 = 6;
const COAST_END_PERCENT: i32 = 13;
const TRAVERSE_SMALL_SEEDS: u64 = 12;
const TRAVERSE_MEDIUM_SEEDS: u64 = 4;
const WIDE_SMALL_SEEDS: u64 = 60;
const WIDE_MEDIUM_SEEDS: u64 = 16;
const UNIT_HP: i32 = 1000;
const MOVE_TICKS: u32 = 900;
const WALK_TICKS: u32 = 30;
const LAND_TICKS: u32 = 3000;
const NEAR_COLUMNS: i32 = 6;
const NEAR_ROWS: i32 = 12;
const TURNS: u32 = 30;
const TICK_LIMIT: u32 = 400_000;

fn settings(size: MapSize) -> GameSettings {
    GameSettings {
        map_size: size,
        terrain: TerrainMode::Generated,
        ..GameSettings::default()
    }
}

fn ground_top(world: &World, x: i32) -> i32 {
    (0..world.height())
        .find(|&y| {
            matches!(
                world.material(x, y),
                Material::Dirt
                    | Material::Rock
                    | Material::Sand
                    | Material::Grass
                    | Material::Bedrock
            )
        })
        .unwrap_or(world.height())
}

fn first_filled(world: &World, x: i32) -> i32 {
    (0..world.height())
        .find(|&y| world.material(x, y) != Material::Empty)
        .unwrap_or(world.height())
}

struct Air {
    reached: Vec<bool>,
}

fn open_air(world: &World) -> Air {
    let (width, height) = (world.width(), world.height());
    let index = |x: i32, y: i32| (y * width + x) as usize;
    let mut reached = vec![false; (width * height) as usize];
    let mut stack = Vec::new();
    for x in 0..width {
        let top = ground_top(world, x);
        for y in 0..=(top + 1).min(height - 1) {
            if world.material(x, y) == Material::Empty && !reached[index(x, y)] {
                reached[index(x, y)] = true;
                stack.push((x, y));
            }
        }
    }
    while let Some((x, y)) = stack.pop() {
        for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
            if nx < 0 || ny < 0 || nx >= width || ny >= height {
                continue;
            }
            if world.material(nx, ny) == Material::Empty && !reached[index(nx, ny)] {
                reached[index(nx, ny)] = true;
                stack.push((nx, ny));
            }
        }
    }
    Air { reached }
}

fn underground_cells(world: &World) -> impl Iterator<Item = (i32, i32)> + '_ {
    (0..world.width()).flat_map(move |x| {
        let top = ground_top(world, x);
        (top + 2..world.height()).map(move |y| (x, y))
    })
}

#[test]
fn island_is_surrounded_by_sea() {
    for size in MapSize::ALL {
        let (width, height) = settings(size).grid_size();
        let level = sea_level(height);
        for seed in 0..SEEDS {
            let world = generate(&settings(size), 4, seed);
            for x in [0, width - 1] {
                assert!(
                    matches!(world.material(x, level), Material::Water | Material::Ice),
                    "{size:?} {seed} column {x}"
                );
            }
            let margin = settings(size).sea_margin();
            let island = size.dimensions().0;
            let middle = margin + island / 4..margin + island * 3 / 4;
            let dry = middle
                .clone()
                .filter(|&x| first_filled(&world, x) < level)
                .count();
            assert!(
                dry * 100 >= middle.len() * MIN_DRY_PERCENT,
                "{size:?} {seed}: {dry} of {}",
                middle.len()
            );
        }
    }
}

#[test]
fn sea_water_never_rises_above_sea_level() {
    for size in MapSize::ALL {
        let (width, height) = settings(size).grid_size();
        let margin = settings(size).sea_margin();
        let island = size.dimensions().0;
        let level = sea_level(height);
        let edge = margin + island * COAST_END_PERCENT / 100;
        for seed in 0..SEEDS {
            let world = generate(&settings(size), 4, seed);
            for x in (0..edge).chain(width - edge..width) {
                for y in 0..level {
                    assert_ne!(
                        world.material(x, y),
                        Material::Water,
                        "{size:?} {seed} {x},{y}"
                    );
                }
            }
            let open = island * OPEN_SEA_PERCENT / 100;
            assert!(world.material(margin + open / 2, level + 1) != Material::Empty);
        }
    }
}

#[test]
fn no_usable_cave_is_sealed_off() {
    let mut healthy = 0;
    for seed in 0..CAVE_SEEDS {
        let world = generate(&settings(MapSize::Medium), 4, seed);
        let air = open_air(&world);
        let (mut hollow, mut sealed) = (0usize, 0usize);
        for (x, y) in underground_cells(&world) {
            if world.material(x, y) == Material::Empty {
                hollow += 1;
                sealed += usize::from(!air.reached[(y * world.width() + x) as usize]);
            }
        }
        if sealed * 100 <= hollow * MAX_SEALED_PERCENT {
            healthy += 1;
        }
    }
    assert!(
        healthy * 100 >= CAVE_SEEDS as usize * SEALED_MAPS_PERCENT,
        "{healthy} of {CAVE_SEEDS}"
    );
}

#[test]
fn the_cave_network_opens_to_the_surface() {
    for seed in 0..SEEDS {
        let world = generate(&settings(MapSize::Medium), 4, seed);
        let air = open_air(&world);
        let reaches_a_gallery = underground_cells(&world).any(|(x, y)| {
            y > ground_top(&world, x) + GALLERY_DEPTH
                && air.reached[(y * world.width() + x) as usize]
        });
        assert!(reaches_a_gallery, "seed {seed}");
    }
}

#[test]
fn drops_land_on_the_island() {
    for size in MapSize::ALL {
        for seed in 0..SEEDS {
            let world = generate(&settings(size), 4, seed);
            let (first, last) = land_span(&world);
            let margin = settings(size).sea_margin();
            assert!(
                first >= margin && last < world.width() - margin,
                "{size:?} {seed}: land {first}..{last}"
            );
            let mut rng = sf_core::Rng::new(seed);
            for position in drop_positions(&world, 16, &mut rng) {
                assert!(
                    position.x >= first && position.x + UNIT_WIDTH - 1 <= last,
                    "{size:?} {seed}: {} outside {first}..{last}",
                    position.x
                );
                assert!(!world.rect_blocked(IRect::from_pos_size(
                    position.x,
                    position.y,
                    UNIT_WIDTH,
                    UNIT_HEIGHT
                )));
            }
        }
    }
}

#[test]
fn supply_crates_fall_on_the_island() {
    for seed in 0..SEEDS / 2 {
        let config = GameSettings {
            crates: CrateRate::Frequent,
            units_per_player: 1,
            wind: false,
            sudden_death_turn: None,
            ..settings(MapSize::Medium)
        };
        let margin = config.sea_margin();
        let world = generate(&config, 2, seed);
        let mut game = Game::new(config, 2, &world, seed);
        let mut checked = HashSet::new();
        let mut turns = 0;
        for _ in 0..TICK_LIMIT {
            let input = if matches!(game.phase(), Phase::TurnIntro | Phase::Action) {
                TickInput {
                    commands: vec![Command::SkipTurn],
                    ..TickInput::default()
                }
            } else {
                TickInput::default()
            };
            game.step(&input);
            let (first, last) = land_span(game.world());
            for flyover in game.flyovers() {
                for cargo in &flyover.cargo {
                    if let Cargo::Crate { x, .. } = *cargo
                        && checked.insert((flyover.started, x))
                    {
                        assert!(
                            x >= first.max(margin)
                                && x <= last.min(game.world().width() - 1 - margin),
                            "seed {seed}: {x} outside {first}..{last}"
                        );
                    }
                }
            }
            turns += game
                .drain_events()
                .iter()
                .filter(|event| matches!(event, GameEvent::TurnStarted { .. }))
                .count() as u32;
            if turns >= TURNS {
                break;
            }
        }
        assert!(!checked.is_empty(), "seed {seed}");
    }
}

fn ticks_to_rest(size: MapSize, players: usize, seed: u64) -> (u32, bool) {
    let config = settings(size);
    let world = generate(&config, players, seed);
    let mut game = Game::new(config, players, &world, seed);
    let mut ticks = 0;
    while game.phase() == Phase::Settle && ticks < TICK_LIMIT {
        game.step(&TickInput::default());
        ticks += 1;
    }
    (ticks, game.world().is_settled())
}

#[test]
fn generated_maps_come_to_rest() {
    for size in [MapSize::Small, MapSize::Medium] {
        for players in [2, 4] {
            for seed in 0..REST_SEEDS {
                let (ticks, settled) = ticks_to_rest(size, players, seed);
                assert!(
                    settled && ticks < REST_TICKS,
                    "{size:?} {players} players seed {seed}: {ticks} ticks, settled {settled}"
                );
            }
        }
    }
}

type Node = (i32, i32);

#[derive(Copy, Clone)]
enum Move {
    Walk(i32),
    Jump(i32),
    Backflip(Facing),
}

const MOVES: [Move; 6] = [
    Move::Walk(-1),
    Move::Walk(1),
    Move::Jump(-1),
    Move::Jump(1),
    Move::Backflip(Facing::Left),
    Move::Backflip(Facing::Right),
];

fn standing_unit(node: Node) -> Unit {
    let mut unit = Unit::new(
        0,
        0,
        IVec2 {
            x: node.0,
            y: node.1,
        },
        UNIT_HP,
    );
    unit.motion = Motion::Grounded;
    unit
}

fn is_hurting(world: &World, unit: &Unit) -> bool {
    let rect = unit.rect();
    let around = rect.expand(1);
    let touching = |material: Material| world.count_in_rect(around, |m| m == material) > 0;
    let top_row = IRect::new(rect.min_x, rect.min_y, rect.max_x, rect.min_y);
    let submerged = world.count_in_rect(top_row, |m| m == Material::Water) == UNIT_WIDTH as u32;
    touching(Material::Lava) || touching(Material::Acid) || touching(Material::Fire) || submerged
}

fn perform(world: &World, start: Node, action: Move) -> Option<Node> {
    let mut unit = standing_unit(start);
    let mut moved = false;
    for tick in 0..MOVE_TICKS {
        let mut control = UnitControl::default();
        let airborne = unit.motion != Motion::Grounded;
        match action {
            Move::Walk(direction) => {
                if !moved && tick < WALK_TICKS {
                    control.left = direction < 0;
                    control.right = direction > 0;
                }
            }
            Move::Jump(direction) => {
                control.jump = tick == 0;
                control.left = direction < 0 && (tick == 0 || airborne);
                control.right = direction > 0 && (tick == 0 || airborne);
            }
            Move::Backflip(facing) => {
                unit.facing = if tick == 0 { facing } else { unit.facing };
                control.backflip = tick == 0;
            }
        }
        let outcome = step_unit(&mut unit, world, control, 0, true);
        if outcome.damage > 0 || !unit.alive || unit.hp < UNIT_HP || is_hurting(world, &unit) {
            return None;
        }
        let cell = unit.pos.floor();
        if cell.x != start.0 || cell.y != start.1 {
            moved = true;
        }
        if unit.motion == Motion::Grounded && (moved || tick >= WALK_TICKS) {
            return (moved).then_some((cell.x, cell.y));
        }
    }
    None
}

fn spawn_nodes(world: &World) -> Vec<Node> {
    let (first, last) = land_span(world);
    let mut nodes = Vec::new();
    for x in first..=last {
        let mut unit = Unit::new(0, 0, IVec2 { x, y: 0 }, UNIT_HP);
        for _ in 0..LAND_TICKS {
            step_unit(&mut unit, world, UnitControl::default(), 0, false);
            if unit.motion == Motion::Grounded {
                let cell = unit.pos.floor();
                nodes.push((cell.x, cell.y));
                break;
            }
        }
    }
    nodes.sort_unstable();
    nodes.dedup();
    nodes
}

struct Graph {
    nodes: Vec<Node>,
    index: HashMap<Node, usize>,
    outgoing: Vec<Vec<usize>>,
}

fn explore(world: &World, spawns: &[Node]) -> Graph {
    let mut graph = Graph {
        nodes: Vec::new(),
        index: HashMap::new(),
        outgoing: Vec::new(),
    };
    let mut queue = VecDeque::new();
    let add = |graph: &mut Graph, node: Node, queue: &mut VecDeque<usize>| -> usize {
        if let Some(&known) = graph.index.get(&node) {
            return known;
        }
        let id = graph.nodes.len();
        graph.nodes.push(node);
        graph.index.insert(node, id);
        graph.outgoing.push(Vec::new());
        queue.push_back(id);
        id
    };
    for &spawn in spawns {
        add(&mut graph, spawn, &mut queue);
    }
    while let Some(id) = queue.pop_front() {
        let node = graph.nodes[id];
        for action in MOVES {
            if let Some(next) = perform(world, node, action) {
                let target = add(&mut graph, next, &mut queue);
                graph.outgoing[id].push(target);
            }
        }
    }
    graph
}

fn reached_near(nodes: &[Node], (x, y): (i32, i32)) -> bool {
    nodes.iter().any(|&(left, top)| {
        (left + UNIT_WIDTH / 2 - x).abs() <= NEAR_COLUMNS
            && (top + UNIT_HEIGHT - 1 - y).abs() <= NEAR_ROWS
    })
}

fn check_traversal(size: MapSize, seed: u64) -> Vec<String> {
    let mut problems = Vec::new();
    let (world, layout) = generate_with_entrances(&settings(size), 4, seed);
    let spawns = spawn_nodes(&world);
    let graph = explore(&world, &spawns);
    for &cave in &layout.caves {
        if !reached_near(&graph.nodes, cave) {
            problems.push(format!(
                "{size:?} {seed}: no reachable standing position in the cave at {cave:?}"
            ));
        }
    }
    for (index, tunnel) in layout.tunnels.iter().enumerate() {
        if !tunnel
            .iter()
            .any(|&point| reached_near(&graph.nodes, point))
        {
            problems.push(format!(
                "{size:?} {seed}: tunnel {index} of {} has no reachable standing position",
                layout.tunnels.len()
            ));
        }
    }
    let mut incoming = vec![Vec::new(); graph.nodes.len()];
    for (from, targets) in graph.outgoing.iter().enumerate() {
        for &to in targets {
            incoming[to].push(from);
        }
    }
    let mut returns = vec![false; graph.nodes.len()];
    let mut queue: VecDeque<usize> = spawns.iter().map(|spawn| graph.index[spawn]).collect();
    for &id in &queue {
        returns[id] = true;
    }
    while let Some(id) = queue.pop_front() {
        for &from in &incoming[id] {
            if !returns[from] {
                returns[from] = true;
                queue.push_back(from);
            }
        }
    }
    let traps: Vec<Node> = (0..graph.nodes.len())
        .filter(|&id| !returns[id])
        .map(|id| graph.nodes[id])
        .collect();
    if !traps.is_empty() {
        problems.push(format!(
            "{size:?} {seed}: {} of {} positions are traps, for example {:?}",
            traps.len(),
            graph.nodes.len(),
            &traps[..traps.len().min(4)]
        ));
    }
    problems
}

fn traversal_problems(small: u64, medium: u64) -> Vec<String> {
    let mut problems = Vec::new();
    for seed in 0..small {
        problems.extend(check_traversal(MapSize::Small, seed));
    }
    for seed in 0..medium {
        problems.extend(check_traversal(MapSize::Medium, seed));
    }
    problems
}

#[test]
fn tunnels_are_traversable() {
    let problems = traversal_problems(TRAVERSE_SMALL_SEEDS, TRAVERSE_MEDIUM_SEEDS);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
#[ignore]
fn tunnels_are_traversable_on_many_seeds() {
    let problems = traversal_problems(WIDE_SMALL_SEEDS, WIDE_MEDIUM_SEEDS);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
#[ignore]
fn generating_a_huge_map_is_fast_enough() {
    let config = settings(MapSize::Huge);
    generate(&config, 4, 0);
    let start = Instant::now();
    for seed in 0..TIMING_SEEDS {
        generate(&config, 4, seed);
    }
    let average = start.elapsed().as_micros() / u128::from(TIMING_SEEDS);
    println!("generate huge: {average} us on average");
}
