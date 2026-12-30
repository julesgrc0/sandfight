use sf_game::{
    Buttons, Command, Game, GameSettings, MapSize, Phase, TickInput, WeaponKind, assemble_world,
};
use sf_net::compress;
use sf_session::{Beat, Identity, Message, Report, Run, Seal, delta, encode};
use sf_sim::scenes::idle_terrain;
use sf_sim::{Material, World};
use std::hint::black_box;
use std::time::Instant;

const SEED: u64 = 1;
const MAX_TICKS: u32 = 6000;
const TARGET_DYNAMITES: u32 = 4;

fn armed_map(width: i32, height: i32) -> World {
    let mut world = idle_terrain(width, height, SEED);
    let top = height * 3 / 4;
    for y in top..height * 5 / 6 {
        for x in 0..width {
            if (y - top) % 3 != 2 {
                world.place(x, y, Material::Gunpowder);
            }
        }
    }
    world
}

fn median(mut samples: Vec<f64>) -> f64 {
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
    samples[samples.len() / 2]
}

fn time_loop<T>(iterations: u32, mut work: impl FnMut() -> T) -> f64 {
    for _ in 0..3 {
        black_box(work());
    }
    let mut samples = Vec::new();
    for _ in 0..iterations {
        let start = Instant::now();
        black_box(work());
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    median(samples)
}

fn combat(size: MapSize, name: &str) {
    let (width, height) = size.dimensions();
    let settings = GameSettings {
        map_size: size,
        units_per_player: 4,
        wind: false,
        ..GameSettings::default()
    };
    let map = armed_map(width, height);
    let powder_before = map.count(Material::Gunpowder);
    let mut game = Game::new(settings, 4, &map, SEED);
    let mut times = Vec::new();
    let mut worst = (0.0f64, 0u64);
    let mut fired = 0u32;
    let mut last_turn = u32::MAX;
    let mut script = 0u32;
    for _ in 0..MAX_TICKS {
        let mut input = TickInput::default();
        if game.phase() == Phase::Action
            && fired < TARGET_DYNAMITES
            && game.turns_played() != last_turn
        {
            match script {
                0 => {
                    input
                        .commands
                        .push(Command::SelectWeapon(WeaponKind::Dynamite));
                    script = 1;
                }
                _ => {
                    input.buttons = Buttons::FIRE;
                    script = 0;
                    last_turn = game.turns_played();
                    fired += 1;
                }
            }
        }
        let start = Instant::now();
        game.step(&input);
        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        if elapsed > worst.0 {
            worst = (elapsed, game.tick());
        }
        times.push(elapsed);
        if fired >= TARGET_DYNAMITES && game.world().is_settled() && times.len() > 1500 {
            break;
        }
    }
    let ticks = times.len();
    let mean = times.iter().sum::<f64>() / ticks as f64;
    let med = median(times.clone());
    let powder_after = game.world().count(Material::Gunpowder);
    println!(
        "combat|{name}|{ticks}|{med:.3}|{mean:.3}|{:.3}|{}|{fired}|{powder_before}|{powder_after}",
        worst.0, worst.1
    );
    let checksum = time_loop(200, || game.checksum());
    let save = time_loop(100, || game.save());
    let bytes = game.save().len();
    println!("gamestate|{name}|{checksum:.4}|{save:.4}|{bytes}");
}

fn network() {
    let settings = GameSettings {
        map_size: MapSize::Huge,
        ..GameSettings::default()
    };
    let world = assemble_world(&settings, 4, &[], SEED);
    let terrain = idle_terrain(960, 540, SEED);
    for (label, map) in [("carte vide", &world), ("terrain", &terrain)] {
        let materials = map.encode_materials(map.bounds());
        let raw = materials.len();
        for (suffix, carried) in [("", Some(compress(&materials))), (" sans carte", None)] {
            let message = Message::MatchStart {
                index: 1,
                player_count: 4,
                seed: SEED,
                map: carried,
            };
            println!(
                "match_start|{label}{suffix}|{raw}|{}",
                encode(&message).len()
            );
        }
    }
    let report = |input: TickInput| {
        encode(&Message::Report(Report {
            epoch: 0,
            first: 100000,
            played: 100000,
            runs: vec![Run {
                count: 1,
                beat: Beat::Step(input),
            }],
            votes: Vec::new(),
            seals: vec![Seal::sign(
                &Identity::from_seed([1; 32]),
                1,
                100001,
                &[0; 32],
            )],
        }))
    };
    let busy = TickInput {
        buttons: Buttons::LEFT | Buttons::FIRE,
        commands: vec![Command::SelectWeapon(WeaponKind::Dynamite)],
    };
    println!("report|vide|{}", report(TickInput::default()).len());
    println!("report|charge|{}", report(busy).len());
    let game = Game::new(settings, 4, &armed_map(960, 540), SEED);
    resync("resync", &game);
    let mut ticking = Game::new(
        GameSettings {
            map_size: MapSize::Huge,
            ..GameSettings::default()
        },
        4,
        &terrain,
        SEED,
    );
    for _ in 0..600 {
        ticking.step(&TickInput::default());
    }
    resync("resync_600", &ticking);
}

fn resync(label: &str, game: &Game) {
    let state = game.save();
    let seed = game.world().seed();
    let origin = game.map_from(seed);
    for (suffix, origin) in [("", &*origin), ("_complet", &[][..])] {
        let message = Message::Resync {
            epoch: 1,
            seq: game.tick(),
            writer: 0,
            seed,
            state: compress(&delta::describe(&state, origin)),
            digest: [0; 32],
        };
        println!("{label}{suffix}|{}|{}", state.len(), encode(&message).len());
    }
}

fn main() {
    for size in MapSize::ALL {
        combat(size, size.name_fr());
    }
    network();
}
