use crate::support::{flat_map, to_phase};
use serde_json::{Value, json};
use sf_game::mapgen::generate;
use sf_game::{
    Bot, BotLevel, Brains, Game, GameSettings, MapSize, Personality, Phase, TerrainMode, TickInput,
    WeaponKind, simulated_ticks_last_plan,
};
use std::sync::Arc;

const SHIPPED: &str = include_str!("../../data/bots.json");

const SEED: u64 = 7;
const PLAYERS: u8 = 4;
const TICKS: u32 = 3_000;

fn checksum_after_match(level: BotLevel) -> u64 {
    let settings = GameSettings {
        map_size: MapSize::Small,
        terrain: TerrainMode::Generated,
        ..GameSettings::default()
    };
    let map = generate(&settings, usize::from(PLAYERS), SEED);
    let mut game = Game::new(settings, usize::from(PLAYERS), &map, SEED);
    let mut bots: Vec<Bot> = (0..PLAYERS)
        .map(|player| Bot::new(player, level, SEED ^ u64::from(player)))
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
    let sums = [BotLevel::Faible, BotLevel::Moyen, BotLevel::Fort].map(checksum_after_match);
    assert_eq!(
        sums,
        [
            17_443_949_819_413_238_242,
            8_104_928_888_381_370_428,
            10_018_550_690_754_125_185
        ]
    );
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
