use crate::support::turns::{REFERENCE, active_player, ammo_of, reference_brains, subject_first};
use crate::support::{flat_map, to_phase};
use serde_json::{Value, json};
use sf_core::IVec2;
use sf_game::mapgen::generate;
use sf_game::{
    Block, Bot, BotLevel, BotState, Brains, CodeStep, Compare, CrateKind, Dial, Fact, Game,
    GameSettings, Graph, GraphError, MapSize, Node, Personality, Phase, TerrainMode, TickInput,
    TurnPlan, WeaponKind, simulated_ticks_last_plan,
};
use std::cell::RefCell;
use std::sync::Arc;

const SHIPPED: &str = include_str!("../../data/bots.json");
const BLOCK_WIDTH: i32 = 160;
const BLOCK_HEIGHT: i32 = 48;
const BLOCK_GAP: i32 = 40;

const PLANNING_DIALS: [Dial; 4] = [
    Dial::Danger,
    Dial::Engage,
    Dial::Crates,
    Dial::Weapon(WeaponKind::Rocket),
];
const SEED: u64 = 7;
const PLAYERS: u8 = 4;
const TICKS: u32 = 3_000;

const PACKED: &[u8] = include_bytes!("../../data/bots.bin");

#[test]
fn the_packed_brains_match_the_json() {
    let parsed = Brains::parse(SHIPPED).expect("shipped bots.json");
    let stale = "data/bots.bin is stale: run cargo run -p sf-game --example pack_brains";
    assert_eq!(&parsed, Brains::shipped().as_ref(), "{stale}");
    assert_eq!(PACKED, parsed.packed().as_slice(), "{stale}");
}

fn reference() -> Brains {
    Brains::parse(REFERENCE).expect("reference brains")
}

fn checksum_after_match(level: BotLevel, brains: &Arc<Brains>) -> u64 {
    let settings = GameSettings {
        map_size: MapSize::Small,
        terrain: TerrainMode::Generated,
        ..GameSettings::default()
    };
    let map = generate(&settings, usize::from(PLAYERS), SEED);
    let mut game = Game::new(settings, usize::from(PLAYERS), &map, SEED);
    let mut bots: Vec<Bot> = (0..PLAYERS)
        .map(|player| Bot::new(player, level, SEED ^ u64::from(player)).with_brains(brains.clone()))
        .collect();
    for _ in 0..TICKS {
        let input = match game.active_player() {
            Some(player) => bots[usize::from(player)].input(&game),
            None => TickInput::default(),
        };
        game.step(&input);
        let events: Vec<_> = game.drain_events().into_iter().collect();
        for bot in &mut bots {
            bot.observe(&events, &game);
        }
    }
    game.checksum()
}

#[test]
fn bots_play_as_before() {
    assert_eq!(match_checksums(Brains::shipped()), SHIPPED_CHECKSUMS);
}

#[test]
fn the_reference_brains_keep_the_old_behaviour() {
    let brains = reference_brains();
    assert_eq!(match_checksums(&brains), REFERENCE_CHECKSUMS);
}

#[test]
fn the_stronger_levels_stop_hiding_tame_whims_and_favour_lava() {
    let brains = Brains::shipped();
    let unread = |_: Fact| 0;
    for level in [BotLevel::Moyen, BotLevel::Fort] {
        let brain = brains.level(level);
        assert!(!brain.tuning.digs_in_when_spotted, "{level:?}");
        let first = brain.graph.walk(CodeStep::Assess, &unread).policy;
        let taste = Dial::Weapon(WeaponKind::LavaCocktail);
        assert_eq!(first.percent(taste), 150);
        let late = brain.graph.walk(CodeStep::Plan, &unread).policy;
        assert_eq!(late.percent(Dial::Whim), 25, "{level:?}");
    }
    assert!(brains.moyen.tuning.expects_noise);
    let old = reference().faible;
    assert_eq!(brains.faible.tuning, old.tuning);
    let links = |graph: &Graph| -> Vec<_> {
        graph
            .nodes
            .iter()
            .map(|node| (node.id, node.block, node.next.clone()))
            .collect()
    };
    assert_eq!(links(&brains.faible.graph), links(&old.graph));
}

const REFERENCE_CHECKSUMS: [u64; 3] = [
    5559260385449852545,
    10560053072276363821,
    15494319623972042462,
];

const SHIPPED_CHECKSUMS: [u64; 3] = [
    5559260385449852545,
    4235953914152231232,
    15494319623972042462,
];

fn match_checksums(brains: &Arc<Brains>) -> [u64; 3] {
    [BotLevel::Faible, BotLevel::Moyen, BotLevel::Fort]
        .map(|level| checksum_after_match(level, brains))
}

fn edited(pointer: &str, value: Value) -> String {
    let mut document: Value = serde_json::from_str(SHIPPED).expect("shipped brains");
    let (parent, field) = pointer.rsplit_once('/').expect("a pointer");
    document
        .pointer_mut(parent)
        .and_then(Value::as_object_mut)
        .expect("an object")
        .insert(field.to_owned(), value);
    document.to_string()
}

fn refusal(text: &str) -> String {
    Brains::parse(text)
        .expect_err("a refused brain")
        .to_string()
}

#[test]
fn shipped_brains_round_trip() {
    let brains = Brains::parse(SHIPPED).expect("shipped brains");
    assert_eq!(brains.to_json(), SHIPPED);
    assert_eq!(&brains, Brains::shipped().as_ref());
}

#[test]
fn a_wrong_value_names_its_field() {
    let cases = [
        ("/faible/tuning/top", json!(0)),
        ("/moyen/tuning/sweeps", json!(0)),
        ("/fort/tuning/sweeps", json!(5)),
        ("/moyen/tuning/tick_budget", json!("vite")),
        ("/fort/tuning/destinations", json!(-1)),
        ("/fort/tuning/forbidden", json!(["Laser"])),
        ("/faible/tuning/wind_known", json!([3, 2])),
        ("/faible/tuning/wind_known", json!([0, 0])),
        ("/faible/tuning/aim_noise", json!(400)),
        ("/fort/tuning/kill_bonus", json!(1_000_000)),
        ("/moyen/tuning/courage", json!(3)),
        ("/personalities/farceur/traits/whim_percent", json!(101)),
        ("/personalities/prudent/traits/cover", json!(null)),
        ("/personalities/fonceur/tastes/Rocket", json!(-5)),
        ("/personalities/fonceur/tastes/Laser", json!(5)),
        ("/version", json!(2)),
    ];
    for (pointer, value) in cases {
        let message = refusal(&edited(pointer, value));
        let field = pointer[1..].replace('/', ".");
        assert!(message.contains(&field), "{field}: {message}");
    }
}

#[test]
fn a_missing_field_is_named() {
    let mut document: Value = serde_json::from_str(SHIPPED).expect("shipped brains");
    document["fort"]["tuning"]
        .as_object_mut()
        .expect("a tuning")
        .remove("drives");
    let message = refusal(&document.to_string());
    assert!(message.contains("fort.tuning"), "{message}");
    assert!(message.contains("drives"), "{message}");
}

#[test]
fn a_truncated_file_is_refused() {
    assert!(Brains::parse(&SHIPPED[..SHIPPED.len() / 2]).is_err());
}

fn planned(brains: Arc<Brains>) -> (Option<WeaponKind>, u32) {
    let settings = GameSettings::default();
    let mut game = Game::new(settings, 2, &flat_map(), SEED);
    to_phase(&mut game, Phase::Action);
    let player = game.active_player().expect("a player");
    let mut bot = Bot::new(player, BotLevel::Fort, SEED)
        .with_personality(Personality::Artilleur)
        .with_brains(brains);
    let plan = bot.plan_turn(&game).expect("a plan");
    (
        plan.shot.map(|shot| shot.weapon),
        simulated_ticks_last_plan(&bot),
    )
}

#[test]
fn a_bot_thinks_with_the_brains_it_is_given() {
    let (usual, spent) = planned(Brains::shipped().clone());
    let usual = usual.expect("a shot");
    let mut brains = Brains::shipped().as_ref().clone();
    brains.fort.tuning.forbidden = vec![usual];
    brains.fort.tuning.tick_budget = 2_000;
    let (changed, spent_less) = planned(Arc::new(brains));
    assert_ne!(changed, Some(usual));
    assert!(spent_less < spent, "{spent_less} {spent}");
}

fn neutral_graph() -> Graph {
    reference().fort.graph
}

fn code_index(graph: &Graph, step: CodeStep) -> usize {
    graph
        .nodes
        .iter()
        .position(|node| node.block == Block::Code(step))
        .expect("a code block")
}

fn inserted(graph: &mut Graph, after: CodeStep, block: Block) -> u16 {
    let index = code_index(graph, after);
    let id = 1 + graph
        .nodes
        .iter()
        .map(|node| node.id)
        .max()
        .expect("a block");
    let target = graph.nodes[index].next[0];
    let next = match block {
        Block::Test { .. } => vec![target, target],
        _ => vec![target],
    };
    graph.nodes[index].next[0] = id;
    graph.nodes.push(Node {
        id,
        at: (0, 0),
        block,
        next,
    });
    id
}

fn adjust(dial: Dial, percent: i32) -> Block {
    Block::Adjust { dial, percent }
}

fn test_of(fact: Fact) -> Block {
    Block::Test {
        fact,
        compare: Compare::Below,
        value: 30,
    }
}

fn thinking_with(graph: &Graph) -> Arc<Brains> {
    let mut brains = reference();
    for level in [&mut brains.faible, &mut brains.moyen, &mut brains.fort] {
        level.graph = graph.clone();
    }
    Arc::new(Brains::parse(&brains.to_json()).expect("an edited brain"))
}

#[test]
fn a_test_block_picks_its_branch() {
    let mut graph = neutral_graph();
    let calm = inserted(&mut graph, CodeStep::Assess, adjust(Dial::Danger, 50));
    let test = inserted(
        &mut graph,
        CodeStep::Assess,
        test_of(Fact::OwnHealthPercent),
    );
    let vehicles = graph.nodes[code_index(&graph, CodeStep::Vehicles)].id;
    let bold = test + 1;
    graph.nodes.push(Node {
        id: bold,
        at: (0, 0),
        block: adjust(Dial::Danger, 200),
        next: vec![vehicles],
    });
    graph
        .nodes
        .iter_mut()
        .find(|node| node.id == test)
        .expect("the test block")
        .next = vec![bold, calm];
    assert_eq!(graph.validate(), Ok(()));
    let assess = graph.nodes[code_index(&graph, CodeStep::Assess)].id;
    for (health, branch, percent) in [(10, bold, 200), (29, bold, 200), (30, calm, 50)] {
        let walked = graph.walk(CodeStep::Assess, &|_| health);
        assert_eq!(walked.path, [assess, test, branch, vehicles], "{health}");
        assert_eq!(walked.policy.percent(Dial::Danger), percent, "{health}");
        assert_eq!(walked.reached, CodeStep::Vehicles);
    }
}

#[test]
fn dials_multiply_along_the_path() {
    let mut graph = neutral_graph();
    inserted(&mut graph, CodeStep::Plan, adjust(Dial::Attack, 200));
    inserted(&mut graph, CodeStep::Plan, adjust(Dial::Attack, 150));
    inserted(&mut graph, CodeStep::Plan, adjust(Dial::Collect, 300));
    inserted(&mut graph, CodeStep::Plan, adjust(Dial::Collect, 300));
    inserted(&mut graph, CodeStep::Plan, adjust(Dial::Whim, 0));
    let walked = graph.walk(CodeStep::Plan, &|_| 0);
    assert_eq!(walked.policy.percent(Dial::Attack), 300);
    assert_eq!(walked.policy.percent(Dial::Collect), 400);
    assert_eq!(walked.policy.percent(Dial::Whim), 0);
    assert_eq!(walked.policy.percent(Dial::Cover), 100);
    assert_eq!(walked.reached, CodeStep::Choose);
}

#[test]
fn the_neutral_graph_reads_no_fact() {
    let graph = neutral_graph();
    let read = RefCell::new(Vec::new());
    for step in [CodeStep::Assess, CodeStep::Vehicles, CodeStep::Plan] {
        let walked = graph.walk(step, &|fact| {
            read.borrow_mut().push(fact);
            0
        });
        assert_eq!(walked.reached, step.outlets()[0]);
    }
    assert!(read.borrow().is_empty());
}

#[test]
fn a_loop_is_refused() {
    let mut graph = neutral_graph();
    let first = inserted(&mut graph, CodeStep::Assess, adjust(Dial::Danger, 100));
    let second = inserted(&mut graph, CodeStep::Assess, test_of(Fact::Flood));
    graph
        .nodes
        .iter_mut()
        .find(|node| node.id == first)
        .expect("the first block")
        .next = vec![second];
    let error = graph.validate().expect_err("a loop");
    assert!(matches!(error, GraphError::Loop(_)), "{error}");
}

#[test]
fn an_unlinked_outlet_is_refused() {
    let mut missing = neutral_graph();
    let fire = code_index(&missing, CodeStep::Fire);
    missing.nodes[fire].next.pop();
    let mut dangling = neutral_graph();
    inserted(&mut dangling, CodeStep::Assess, test_of(Fact::Flood));
    dangling.nodes.last_mut().expect("a test").next[1] = 999;
    let mut crossed = neutral_graph();
    let index = code_index(&crossed, CodeStep::Assess);
    let plan = crossed.nodes[code_index(&crossed, CodeStep::Plan)].id;
    crossed.nodes[index].next = vec![plan];
    for graph in [missing, dangling, crossed] {
        let error = graph.validate().expect_err("a broken link");
        assert!(error.to_string().contains("sortie"), "{error}");
    }
}

#[test]
fn a_broken_set_of_blocks_is_refused() {
    let mut orphan = neutral_graph();
    inserted(&mut orphan, CodeStep::Assess, adjust(Dial::Danger, 100));
    let index = code_index(&orphan, CodeStep::Assess);
    let vehicles = orphan.nodes[code_index(&orphan, CodeStep::Vehicles)].id;
    orphan.nodes[index].next = vec![vehicles];
    let mut misplaced = neutral_graph();
    inserted(&mut misplaced, CodeStep::Retreat, adjust(Dial::Danger, 100));
    let mut doubled = neutral_graph();
    inserted(&mut doubled, CodeStep::Assess, Block::Code(CodeStep::Fire));
    let mut wild = neutral_graph();
    inserted(&mut wild, CodeStep::Assess, adjust(Dial::Danger, 401));
    let mut crowded = neutral_graph();
    for _ in 0..54 {
        inserted(&mut crowded, CodeStep::Assess, adjust(Dial::Danger, 100));
    }
    assert!(matches!(orphan.validate(), Err(GraphError::Orphan(_))));
    assert!(matches!(
        misplaced.validate(),
        Err(GraphError::Misplaced(_))
    ));
    assert!(matches!(
        doubled.validate(),
        Err(GraphError::CodeCount { .. })
    ));
    assert!(matches!(wild.validate(), Err(GraphError::Percent { .. })));
    assert_eq!(crowded.validate(), Err(GraphError::TooManyBlocks(65)));
}

#[test]
fn a_late_fact_is_refused_before_planning() {
    for fact in [Fact::BestScore, Fact::KillAvailable] {
        for step in [CodeStep::Assess, CodeStep::Vehicles] {
            let mut graph = neutral_graph();
            inserted(&mut graph, step, test_of(fact));
            let error = graph.validate().expect_err("a late fact");
            assert!(matches!(error, GraphError::LateFact(_)), "{error}");
            let mut brains = reference();
            brains.moyen.graph = graph;
            let message = refusal(&brains.to_json());
            assert!(message.contains("moyen.graph"), "{message}");
        }
        let mut graph = neutral_graph();
        inserted(&mut graph, CodeStep::Plan, test_of(fact));
        assert_eq!(graph.validate(), Ok(()));
    }
}

#[test]
fn a_late_dial_is_refused_after_planning() {
    for dial in PLANNING_DIALS {
        for step in [CodeStep::Assess, CodeStep::Vehicles] {
            let mut graph = neutral_graph();
            inserted(&mut graph, step, adjust(dial, 50));
            assert_eq!(graph.validate(), Ok(()), "{dial:?}");
        }
        let mut graph = neutral_graph();
        let id = inserted(&mut graph, CodeStep::Plan, adjust(dial, 50));
        assert_eq!(graph.validate(), Err(GraphError::LateDial(id)), "{dial:?}");
        let mut brains = reference();
        brains.moyen.graph = graph;
        let message = refusal(&brains.to_json());
        assert!(message.contains("moyen.graph"), "{message}");
    }
    for dial in [
        Dial::Cover,
        Dial::Whim,
        Dial::Attack,
        Dial::Collect,
        Dial::Reposition,
        Dial::Retreat,
    ] {
        let mut graph = neutral_graph();
        inserted(&mut graph, CodeStep::Plan, adjust(dial, 50));
        assert_eq!(graph.validate(), Ok(()), "{dial:?}");
    }
}

#[test]
fn raising_a_state_dial_never_lowers_a_plan() {
    let dials = [Dial::Attack, Dial::Collect, Dial::Reposition, Dial::Retreat];
    for dial in dials {
        for score in [-300, -1, 0, 1, 300] {
            let weighed: Vec<i32> = [0, 50, 100, 150, 200, 400]
                .into_iter()
                .map(|percent| {
                    let mut graph = neutral_graph();
                    inserted(&mut graph, CodeStep::Plan, adjust(dial, percent));
                    let policy = graph.walk(CodeStep::Plan, &|_| 0).policy;
                    policy.weigh_plan(dial, score)
                })
                .collect();
            assert!(weighed.is_sorted(), "{dial:?} {score}: {weighed:?}");
            assert_eq!(weighed[2], score, "{dial:?} {score}");
        }
    }
}

#[test]
fn every_shipped_diagram_reads_left_to_right() {
    let brains = Brains::shipped();
    for level in [BotLevel::Faible, BotLevel::Moyen, BotLevel::Fort] {
        assert_reads_left_to_right(&brains.level(level).graph);
    }
}

fn assert_reads_left_to_right(graph: &Graph) {
    assert_eq!(graph.validate(), Ok(()));
    let columns: Vec<i32> = CodeStep::ALL
        .iter()
        .map(|&step| graph.nodes[code_index(graph, step)].at.0)
        .collect();
    assert!(columns.is_sorted(), "{columns:?}");
    for (index, node) in graph.nodes.iter().enumerate() {
        for other in &graph.nodes[index + 1..] {
            let apart_x = (node.at.0 - other.at.0).abs() >= BLOCK_WIDTH + BLOCK_GAP;
            let apart_y = (node.at.1 - other.at.1).abs() >= BLOCK_HEIGHT + BLOCK_GAP;
            assert!(apart_x || apart_y, "{} {}", node.id, other.id);
        }
    }
}

#[test]
fn every_code_step_points_at_its_source() {
    let sources = [
        ("bot.rs", include_str!("../../src/bot.rs")),
        ("bot_planner.rs", include_str!("../../src/bot_planner.rs")),
    ];
    for step in CodeStep::ALL {
        let source = step.source();
        let (_, text) = sources
            .iter()
            .find(|(file, _)| *file == source.file)
            .expect("a known file");
        let item = format!("{}(", source.item);
        assert!(text.contains(&item), "{step:?}: {item}");
    }
}

#[test]
fn a_neutral_policy_changes_no_score() {
    let dials = [
        Dial::Danger,
        Dial::Engage,
        Dial::Crates,
        Dial::Cover,
        Dial::Whim,
        Dial::Attack,
        Dial::Collect,
        Dial::Reposition,
        Dial::Retreat,
    ];
    let mut graph = neutral_graph();
    for dial in dials.into_iter().chain(WeaponKind::ALL.map(Dial::Weapon)) {
        inserted(&mut graph, CodeStep::Assess, adjust(dial, 100));
        if graph.nodes.len() == 40 {
            break;
        }
    }
    for dial in dials
        .into_iter()
        .filter(|dial| !PLANNING_DIALS.contains(dial))
    {
        inserted(&mut graph, CodeStep::Plan, adjust(dial, 100));
    }
    assert_eq!(match_checksums(&thinking_with(&graph)), REFERENCE_CHECKSUMS);
}

fn crate_plan(brains: Arc<Brains>) -> TurnPlan {
    let ammo = ammo_of(&[(WeaponKind::Grenade, -1)]);
    let first = IVec2 { x: 80, y: 180 };
    let second = IVec2 { x: 400, y: 180 };
    let mut game = subject_first(&flat_map(), first, second, ammo, SEED);
    game.spawn_crate(IVec2 { x: 61, y: 180 }, CrateKind::Health);
    for _ in 0..30 {
        game.step(&TickInput::default());
    }
    let mut bot = Bot::new(active_player(&game), BotLevel::Fort, SEED)
        .with_personality(Personality::Artilleur)
        .with_brains(brains);
    bot.plan_turn(&game).expect("a plan")
}

#[test]
fn raising_the_crate_dial_sends_the_bot_to_the_crate() {
    let mut graph = neutral_graph();
    inserted(&mut graph, CodeStep::Assess, adjust(Dial::Crates, 400));
    let usual = crate_plan(Arc::new(reference()));
    let eager = crate_plan(thinking_with(&graph));
    assert_ne!(usual.state, BotState::Collect, "{usual:?}");
    assert_eq!(eager.state, BotState::Collect, "{eager:?}");
}

#[test]
fn every_fact_is_read_from_the_game() {
    let mut graph = neutral_graph();
    let early = [
        (Fact::OwnHealthPercent, 100),
        (Fact::UnitsLeft, 1),
        (Fact::EnemyCount, 1),
        (Fact::NearestEnemy, 320),
        (Fact::NearestCrate, 330),
        (Fact::Danger, 0),
        (Fact::Flood, 0),
        (Fact::FruitlessTurns, 0),
        (Fact::HealthLead, 0),
        (Fact::Ammo(WeaponKind::Grenade), i32::MAX),
        (Fact::Ammo(WeaponKind::Rocket), 0),
    ]
    .map(|(fact, expected)| {
        let id = inserted(&mut graph, CodeStep::Assess, test_of(fact));
        (id, expected)
    });
    let best = inserted(&mut graph, CodeStep::Plan, test_of(Fact::BestScore));
    let kill = inserted(&mut graph, CodeStep::Plan, test_of(Fact::KillAvailable));
    let ammo = ammo_of(&[(WeaponKind::Grenade, -1)]);
    let first = IVec2 { x: 80, y: 180 };
    let second = IVec2 { x: 400, y: 180 };
    let game = subject_first(&flat_map(), first, second, ammo, SEED);
    let mut bot = Bot::new(active_player(&game), BotLevel::Fort, SEED)
        .with_personality(Personality::Artilleur)
        .with_brains(thinking_with(&graph));
    let plan = bot.plan_turn(&game).expect("a plan");
    let read = |id| {
        bot.readings()
            .iter()
            .find(|(node, _)| *node == id)
            .map(|&(_, value)| value)
    };
    for (id, expected) in early {
        assert_eq!(read(id), Some(expected), "block {id}");
    }
    assert_eq!(read(best), Some(plan.score));
    assert_eq!(read(kill), Some(0));
}

#[test]
fn a_bot_keeps_the_path_and_the_facts_of_its_turn() {
    let mut graph = neutral_graph();
    let health = inserted(
        &mut graph,
        CodeStep::Assess,
        test_of(Fact::OwnHealthPercent),
    );
    let kill = inserted(&mut graph, CodeStep::Plan, test_of(Fact::KillAvailable));
    let settings = GameSettings::default();
    let mut game = Game::new(settings, 2, &flat_map(), SEED);
    to_phase(&mut game, Phase::Action);
    let player = game.active_player().expect("a player");
    let mut bot = Bot::new(player, BotLevel::Fort, SEED).with_brains(thinking_with(&graph));
    assert_eq!(bot.step(), CodeStep::Assess);
    let mut seen = vec![bot.step()];
    for _ in 0..3_000 {
        if game.active_player() != Some(player) {
            break;
        }
        let input = bot.input(&game);
        if seen.last() != Some(&bot.step()) {
            seen.push(bot.step());
        }
        if bot.step() == CodeStep::Aim {
            let id = |step| graph.nodes[code_index(&graph, step)].id;
            assert_eq!(
                bot.path(),
                [
                    id(CodeStep::Assess),
                    health,
                    id(CodeStep::Vehicles),
                    id(CodeStep::Plan),
                    kill,
                    id(CodeStep::Choose),
                ]
            );
            assert_eq!(bot.readings()[0], (health, 100));
            assert_eq!(bot.readings()[1].0, kill);
        }
        game.step(&input);
    }
    for step in [
        CodeStep::Plan,
        CodeStep::Aim,
        CodeStep::Fire,
        CodeStep::Retreat,
    ] {
        assert!(seen.contains(&step), "{step:?}: {seen:?}");
    }
}

#[test]
fn a_new_brain_waits_for_the_next_turn_of_the_bot() {
    let mut graph = neutral_graph();
    let health = inserted(
        &mut graph,
        CodeStep::Assess,
        test_of(Fact::OwnHealthPercent),
    );
    let edited = thinking_with(&graph);
    let neutral = thinking_with(&neutral_graph());
    let settings = GameSettings::default();
    let mut game = Game::new(settings, 2, &flat_map(), SEED);
    to_phase(&mut game, Phase::Action);
    let player = game.active_player().expect("a player");
    let mut bot = Bot::new(player, BotLevel::Fort, SEED).with_brains(neutral.clone());
    assert!(!bot.follows_turn(&game));
    for _ in 0..3_000 {
        if !bot.path().is_empty() {
            break;
        }
        let input = bot.input(&game);
        game.step(&input);
    }
    assert!(bot.follows_turn(&game));
    bot.set_brains(edited.clone());
    let turn = game.turns_played();
    for _ in 0..20_000 {
        if game.active_player() == Some(player) && game.turns_played() != turn {
            break;
        }
        if game.active_player() == Some(player) {
            assert!(Arc::ptr_eq(bot.brains(), &neutral));
            assert!(!bot.path().contains(&health));
            let input = bot.input(&game);
            game.step(&input);
        } else {
            game.step(&TickInput::default());
        }
    }
    assert!(!bot.follows_turn(&game));
    for _ in 0..3_000 {
        if !bot.path().is_empty() && bot.follows_turn(&game) {
            break;
        }
        let input = bot.input(&game);
        game.step(&input);
    }
    assert!(Arc::ptr_eq(bot.brains(), &edited));
    assert!(bot.path().contains(&health));
}
