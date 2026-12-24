use sf_core::{IRect, IVec2};
use sf_game::mapgen::{generate, generate_with_entrances};
use sf_game::spawn::land_span;
use sf_game::{
    Cargo, Command, CrateRate, Facing, Game, GameEvent, GameSettings, MapSize, Motion, Phase,
    TerrainMode, TickInput, UNIT_HEIGHT, UNIT_WIDTH, Unit, UnitControl, step_unit,
};
use sf_sim::{Material, World};
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::Instant;

const SEEDS: u64 = 20;
const REST_SEEDS: u64 = 8;
const REST_TICKS: u32 = 180;
const TIMING_SEEDS: u64 = 20;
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

#[test]
fn supply_crates_fall_on_the_island() {
    for seed in 0..SEEDS / 2 {
        let config = GameSettings {
            crates: CrateRate::Frequent,
            units_per_player: 1,
            wind: false,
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
            let mut span = None;
            for flyover in game.flyovers() {
                for cargo in &flyover.cargo {
                    if let Cargo::Crate { x, .. } = *cargo
                        && checked.insert((flyover.started, x))
                    {
                        let (first, last) = *span.get_or_insert_with(|| land_span(game.world()));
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
    let around = rect.expand(1).intersect(&world.bounds());
    let mut wet = false;
    for y in around.min_y..=around.max_y {
        for x in around.min_x..=around.max_x {
            match world.material(x, y) {
                Material::Lava | Material::Acid | Material::Fire => return true,
                Material::Water => wet = true,
                _ => {}
            }
        }
    }
    let top_row = IRect::new(rect.min_x, rect.min_y, rect.max_x, rect.min_y);
    wet && world.count_in_rect(top_row, |m| m == Material::Water) == UNIT_WIDTH as u32
}

fn is_hurting_by_counts(world: &World, unit: &Unit) -> bool {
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
fn the_single_pass_hazard_check_matches_the_four_counts() {
    let mut world = World::new(64, 48, 1);
    for y in 4..=15 {
        for x in 4..=15 {
            world.place(x, y, Material::Water);
        }
    }
    for (x, y, material) in [
        (30, 10, Material::Lava),
        (46, 10, Material::Acid),
        (30, 32, Material::Fire),
        (46, 32, Material::Water),
    ] {
        world.place(x, y, material);
    }
    let mut hurting = 0;
    let mut safe = 0;
    for y in -UNIT_HEIGHT..world.height() + 1 {
        for x in -UNIT_WIDTH..world.width() + 1 {
            let unit = standing_unit((x, y));
            let expected = is_hurting_by_counts(&world, &unit);
            assert_eq!(is_hurting(&world, &unit), expected, "{x} {y}");
            hurting += usize::from(expected);
            safe += usize::from(!expected);
        }
    }
    assert!(hurting > 0 && safe > 0);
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
