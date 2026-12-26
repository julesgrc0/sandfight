use std::cell::Cell;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{OnceLock, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use sf_net::{
    Backend, BackendCommand, BackendEvent, JoinLink, LinkProfile, MemoryNetwork, NativeBackend,
    PeerId, Relay, Role, RoomCode, RtcCore, RtcTransport, SignalingServer, Transport,
};
use sf_profile::{Config, Name, Track};
use sf_session::stress::{NetScenario, Room, RoomMeasure, SCENARIOS};
use sf_signal::{ServerConfig, serve};
use tokio::net::TcpListener;

const USAGE: &str = "usage : net_stress [--profile <nom>] [--real] [--seconds <n>] [--repeat <n>] [--out <dossier>]";
const CLIENTS: PeerId = 3;
const STEPS_PER_SECOND: u64 = 60;
const SECONDS: u64 = 50;
const MODEL_REPEAT: u64 = 4;
const REAL_REPEAT: u64 = 1;
const SETTLE_STEPS: u64 = 600;
const CONNECT_STEPS: u64 = 3600;
const CAPACITY: usize = 1 << 16;
const POLL_PAUSE: Duration = Duration::from_millis(1);
const REGISTER_GUARD: Duration = Duration::from_secs(20);
const MODEL_STACK: &str = "modèle";
const DEFAULT_OUT: &str = "target/profils";
const NEGLIGIBLE_BLOCKED_PERCENT: f64 = 1.0;
const MAX_ACTIVE_DELAY_MS: u64 = 34;
const MAX_BLOCKED_PERCENT: f64 = 5.0;
const MAX_PACKETS_PER_SECOND: f64 = 150.0;
const MAX_EXTRA_BLOCK_MS: u64 = 1_000;

thread_local! {
    static VIRTUAL_NS: Cell<u64> = const { Cell::new(0) };
}

fn virtual_clock() -> u64 {
    VIRTUAL_NS.get()
}

fn real_clock() -> u64 {
    static STARTED: OnceLock<Instant> = OnceLock::new();
    STARTED.get_or_init(Instant::now).elapsed().as_nanos() as u64
}

#[derive(Clone)]
struct Options {
    profile: Option<String>,
    real: bool,
    seconds: u64,
    repeat: Option<u64>,
    out: PathBuf,
}

fn positive(text: Option<String>) -> Result<u64, String> {
    text.and_then(|text| text.parse().ok())
        .filter(|&number| number > 0)
        .ok_or_else(|| USAGE.to_string())
}

fn options(mut args: impl Iterator<Item = String>) -> Result<Options, String> {
    let mut options = Options {
        profile: None,
        real: false,
        seconds: SECONDS,
        repeat: None,
        out: PathBuf::from(DEFAULT_OUT),
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--profile" => options.profile = Some(args.next().ok_or(USAGE)?),
            "--real" => options.real = true,
            "--seconds" => options.seconds = positive(args.next())?,
            "--repeat" => options.repeat = Some(positive(args.next())?),
            "--out" => options.out = args.next().ok_or(USAGE)?.into(),
            _ => return Err(USAGE.to_string()),
        }
    }
    Ok(options)
}

fn scenarios(options: &Options) -> Result<Vec<NetScenario>, String> {
    let Some(name) = &options.profile else {
        return Ok(SCENARIOS.to_vec());
    };
    SCENARIOS
        .into_iter()
        .find(|scenario| scenario.name == name)
        .map(|scenario| vec![scenario])
        .ok_or_else(|| {
            let names: Vec<&str> = SCENARIOS.iter().map(|scenario| scenario.name).collect();
            format!("profil inconnu : {name} (choix : {})", names.join(", "))
        })
}

trait Wire {
    fn next(&mut self) -> u64;
    fn set_link(&mut self, client: PeerId, profile: LinkProfile);
    fn carried(&self) -> (u64, u64);
}

struct Model {
    network: MemoryNetwork,
    steps: u64,
    now_ms: u64,
}

impl Wire for Model {
    fn next(&mut self) -> u64 {
        self.steps += 1;
        let now_ms = self.steps * 1000 / STEPS_PER_SECOND;
        self.network.advance((now_ms - self.now_ms) as u32);
        self.now_ms = now_ms;
        VIRTUAL_NS.set(now_ms * 1_000_000);
        now_ms
    }

    fn set_link(&mut self, client: PeerId, profile: LinkProfile) {
        self.network.set_link(client, profile);
    }

    fn carried(&self) -> (u64, u64) {
        let traffic = self.network.traffic();
        (traffic.packets, traffic.wire_bytes)
    }
}

struct Real {
    relay: Relay,
    started: Instant,
    steps: u32,
}

impl Wire for Real {
    fn next(&mut self) -> u64 {
        self.steps += 1;
        let due = self.started + Duration::from_secs(1) * self.steps / STEPS_PER_SECOND as u32;
        thread::sleep(due.saturating_duration_since(Instant::now()));
        self.started.elapsed().as_millis() as u64
    }

    fn set_link(&mut self, client: PeerId, profile: LinkProfile) {
        self.relay.set_link(client, profile);
    }

    fn carried(&self) -> (u64, u64) {
        let traffic = self.relay.traffic();
        (traffic.packets, traffic.bytes)
    }
}

struct Played {
    measure: RoomMeasure,
    packets: u64,
    bytes: u64,
}

struct Driver<W: Wire> {
    wire: W,
    links: Option<[LinkProfile; 3]>,
}

impl<W: Wire> Driver<W> {
    fn next<T: Transport>(&mut self, room: &Room<T>) -> u64 {
        let now_ms = self.wire.next();
        let links = room.links(now_ms);
        if links != self.links {
            for (client, profile) in (1..).zip(links.into_iter().flatten()) {
                self.wire.set_link(client, profile);
            }
            self.links = links;
        }
        now_ms
    }
}

fn play<T: Transport, W: Wire>(mut room: Room<T>, wire: W, seconds: u64) -> Result<Played, String> {
    let mut driver = Driver { wire, links: None };
    let mut connecting = 0;
    loop {
        if connecting == CONNECT_STEPS {
            return Err("la partie n'a pas démarré".to_string());
        }
        connecting += 1;
        let now_ms = driver.next(&room);
        if room.connect(now_ms) {
            break;
        }
    }
    let start = driver.wire.carried();
    let mut last = start;
    for step in 1..=seconds * STEPS_PER_SECOND {
        let now_ms = driver.next(&room);
        room.step(now_ms);
        if step.is_multiple_of(STEPS_PER_SECOND) {
            let carried = driver.wire.carried();
            let host = Track::peer(0);
            sf_profile::counter_on(host, Name::Packets, (carried.0 - last.0) as u32);
            sf_profile::counter_on(host, Name::Bytes, (carried.1 - last.1) as u32);
            last = carried;
        }
    }
    let end = driver.wire.carried();
    for _ in 0..SETTLE_STEPS {
        let now_ms = driver.next(&room);
        room.settle(now_ms);
    }
    Ok(Played {
        measure: room.finish(),
        packets: end.0 - start.0,
        bytes: end.1 - start.1,
    })
}

fn record(clock: fn() -> u64) {
    sf_profile::start(Config {
        capacity: CAPACITY,
        clock,
        tracks: Track::PEERS,
    });
}

fn save(path: &Path, scenario: &str) -> Result<(), String> {
    let Some(mut recording) = sf_profile::stop() else {
        return Ok(());
    };
    recording.set("scenario", scenario);
    std::fs::write(path, recording.encode())
        .map_err(|error| format!("écriture de {} : {error}", path.display()))
}

fn model_game(scenario: NetScenario, seed: u64, seconds: u64) -> Result<Played, String> {
    let network = MemoryNetwork::new(seed);
    let host = network.host();
    let clients = (0..CLIENTS).map(|_| network.join()).collect();
    let mut room = Room::new(host, clients, seed);
    room.follow(scenario);
    let wire = Model {
        network,
        steps: 0,
        now_ms: 0,
    };
    play(room, wire, seconds)
}

struct Watched {
    inner: NativeBackend,
    registered: Arc<AtomicBool>,
}

impl Watched {
    fn spawn() -> Watched {
        Watched {
            inner: NativeBackend::loopback(),
            registered: Arc::default(),
        }
    }
}

impl Backend for Watched {
    fn execute(&mut self, command: BackendCommand) {
        self.inner.execute(command);
    }

    fn poll(&mut self, out: &mut Vec<BackendEvent>) {
        let start = out.len();
        self.inner.poll(out);
        let opened = out[start..]
            .iter()
            .any(|event| matches!(event, BackendEvent::SocketText(text) if text.contains("OPEN")));
        if opened {
            self.registered.store(true, Ordering::Relaxed);
        }
    }

    fn now_ms(&self) -> u64 {
        self.inner.now_ms()
    }
}

fn start_signal() -> Result<u16, String> {
    let (port_tx, port_rx) = mpsc::channel();
    thread::spawn(move || {
        let Ok(runtime) = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
        else {
            return;
        };
        runtime.block_on(async move {
            let Ok(listener) = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).await
            else {
                return;
            };
            let Ok(address) = listener.local_addr() else {
                return;
            };
            if port_tx.send(address.port()).is_ok() {
                let _ = serve(listener, ServerConfig::default()).await;
            }
        });
    });
    port_rx
        .recv()
        .map_err(|_| "le serveur de signalisation n'a pas démarré".to_string())
}

fn real_game(
    scenario: NetScenario,
    seed: u64,
    seconds: u64,
    port: u16,
    room_number: u64,
) -> Result<Played, String> {
    let relay = Relay::spawn(CLIENTS, seed).map_err(|error| format!("relais : {error}"))?;
    let code = RoomCode::generate(0x00C0_FFEE + room_number);
    let core = RtcCore::new(
        Role::Host { code: code.clone() },
        SignalingServer::local(port),
        Vec::new(),
        room_number * 16 + 11,
    );
    let backend = Watched::spawn();
    let registered = backend.registered.clone();
    let mut host = RtcTransport::new(core, relay.host(backend));
    let mut events = Vec::new();
    let waiting = Instant::now();
    while !registered.load(Ordering::Relaxed) {
        if waiting.elapsed() > REGISTER_GUARD {
            return Err("l'hôte n'a pas pu s'inscrire à la signalisation".to_string());
        }
        host.poll(&mut events);
        thread::sleep(POLL_PAUSE);
    }
    let clients = (1..=CLIENTS)
        .map(|client| {
            let link = JoinLink {
                code: code.clone(),
                signaling: None,
            };
            let core = RtcCore::new(
                Role::Join {
                    link,
                    name: format!("Joueur{client}"),
                },
                SignalingServer::local(port),
                Vec::new(),
                room_number * 16 + u64::from(client),
            );
            RtcTransport::new(core, relay.client(client, Watched::spawn()))
        })
        .collect();
    let mut room = Room::new(host, clients, seed);
    room.follow(scenario);
    let wire = Real {
        relay,
        started: Instant::now(),
        steps: 0,
    };
    play(room, wire, seconds)
}

#[derive(Clone, Copy)]
struct Row {
    delay_mean: f64,
    delay_p95: u64,
    delay_max: u64,
    unanswered: u32,
    blocked_percent: f64,
    longest_ms: u64,
    worst_lag: u64,
    recovery_ms: Option<u64>,
    unrecovered: bool,
    watch_median_ms: u64,
    watch_p95_ms: u64,
    watch_max_ms: u64,
    host_blocked_percent: f64,
    takeovers: u32,
    jolts_per_minute: f64,
    packets_per_second: f64,
    bytes_per_second: f64,
    desynced: bool,
}

fn percentile(ordered: &[u64], fraction: f64) -> u64 {
    if ordered.is_empty() {
        return 0;
    }
    let rank = (fraction * ordered.len() as f64).ceil() as usize;
    ordered[rank.clamp(1, ordered.len()) - 1]
}

fn row(scenario: &NetScenario, games: &[Played], seconds: u64) -> Row {
    let clients = || games.iter().flat_map(|game| &game.measure.clients);
    let mut delays: Vec<u64> = clients()
        .flat_map(|client| client.delays_ms.iter().copied())
        .collect();
    delays.sort_unstable();
    let samples: u64 = games
        .iter()
        .map(|game| game.measure.samples * game.measure.clients.len() as u64)
        .sum();
    let cut_recoveries: Vec<Option<u64>> = games
        .iter()
        .flat_map(|game| (1..).zip(&game.measure.clients))
        .filter(|(number, _)| {
            scenario
                .cuts
                .iter()
                .any(|cut| cut.client == *number && cut.seconds_needed() <= seconds as f64)
        })
        .map(|(_, client)| client.recovery_ms)
        .collect();
    let played = (seconds * games.len() as u64) as f64;
    let mut watched: Vec<u64> = games
        .iter()
        .flat_map(|game| game.measure.watch_ms.iter().copied())
        .collect();
    watched.sort_unstable();
    let host_samples: u64 = games.iter().map(|game| game.measure.samples).sum();
    let host_blocked: u64 = games.iter().map(|game| game.measure.host_blocked).sum();
    let client_seconds: u64 = games
        .iter()
        .map(|game| seconds * game.measure.clients.len() as u64)
        .sum();
    let jolts: u64 = games.iter().map(|game| game.measure.jolts).sum();
    Row {
        watch_median_ms: percentile(&watched, 0.5),
        watch_p95_ms: percentile(&watched, 0.95),
        watch_max_ms: percentile(&watched, 1.0),
        host_blocked_percent: host_blocked as f64 * 100.0 / host_samples.max(1) as f64,
        takeovers: games.iter().map(|game| game.measure.takeovers).sum(),
        jolts_per_minute: jolts as f64 * 60.0 / client_seconds.max(1) as f64,
        delay_mean: delays.iter().sum::<u64>() as f64 / delays.len().max(1) as f64,
        delay_p95: percentile(&delays, 0.95),
        delay_max: percentile(&delays, 1.0),
        unanswered: clients().map(|client| client.unanswered).sum(),
        blocked_percent: clients().map(|client| client.blocked).sum::<u64>() as f64 * 100.0
            / samples.max(1) as f64,
        longest_ms: clients()
            .map(|client| client.longest_block_ms)
            .max()
            .unwrap_or(0),
        worst_lag: clients().map(|client| client.worst_lag).max().unwrap_or(0),
        recovery_ms: cut_recoveries.iter().copied().flatten().max(),
        unrecovered: cut_recoveries.iter().any(Option::is_none),
        packets_per_second: games.iter().map(|game| game.packets).sum::<u64>() as f64 / played,
        bytes_per_second: games.iter().map(|game| game.bytes).sum::<u64>() as f64 / played,
        desynced: games
            .iter()
            .any(|game| game.measure.desynced > 0 || !game.measure.same_state),
    }
}

fn print_row(name: &str, stack: &str, row: &Row) {
    let recovery = match (row.unrecovered, row.recovery_ms) {
        (true, _) => "jamais".to_string(),
        (false, Some(recovery)) => format!("{recovery} ms"),
        (false, None) => "-".to_string(),
    };
    println!(
        "| {name} | {stack} | {:.0} / {} / {} ms | {} | {:.1} % | {} ms | {} | {recovery} | {} / {} / {} ms | {:.1} % | {} | {:.0} | {:.0} | {:.0} | {} |",
        row.delay_mean,
        row.delay_p95,
        row.delay_max,
        row.unanswered,
        row.blocked_percent,
        row.longest_ms,
        row.worst_lag,
        row.watch_median_ms,
        row.watch_p95_ms,
        row.watch_max_ms,
        row.host_blocked_percent,
        row.takeovers,
        row.jolts_per_minute,
        row.packets_per_second,
        row.bytes_per_second,
        if row.desynced { "DESYNC" } else { "ok" },
    );
}

fn gap(model: f64, real: f64) -> String {
    if real == 0.0 {
        return if model == 0.0 {
            "0 %".to_string()
        } else {
            "-".to_string()
        };
    }
    format!("{:+.0} %", (model - real) * 100.0 / real)
}

fn blocked_gap(model: f64, real: f64) -> String {
    if model < NEGLIGIBLE_BLOCKED_PERCENT && real < NEGLIGIBLE_BLOCKED_PERCENT {
        "-".to_string()
    } else {
        gap(model, real)
    }
}

fn failures(scenario: &NetScenario, stack: &str, row: &Row) -> Vec<String> {
    let name = scenario.name;
    let mut failures = Vec::new();
    if row.desynced {
        failures.push(format!("{name} ({stack}) : désynchronisation"));
    }
    if row.unanswered > 0 {
        failures.push(format!(
            "{name} ({stack}) : {} commande(s) sans réponse en 6 s",
            row.unanswered
        ));
    }
    if row.unrecovered {
        failures.push(format!(
            "{name} ({stack}) : pas de reprise après la coupure"
        ));
    }
    if row.delay_max > MAX_ACTIVE_DELAY_MS {
        failures.push(format!(
            "{name} ({stack}) : {} ms de délai pour le joueur actif, {MAX_ACTIVE_DELAY_MS} ms au plus",
            row.delay_max
        ));
    }
    for cut in scenario.cuts.iter().filter(|cut| cut.from_s > 0.0) {
        let cut_ms = ((cut.to_s - cut.from_s) * 1000.0) as u64;
        if row.longest_ms > cut_ms + MAX_EXTRA_BLOCK_MS {
            failures.push(format!(
                "{name} ({stack}) : {} ms de blocage pour une coupure de {} ms",
                row.longest_ms, cut_ms
            ));
        }
    }
    if stack == MODEL_STACK && scenario.cuts.is_empty() {
        if row.blocked_percent > MAX_BLOCKED_PERCENT {
            failures.push(format!(
                "{name} ({stack}) : {:.1} % de temps bloqué, {MAX_BLOCKED_PERCENT} % au plus",
                row.blocked_percent
            ));
        }
        if row.packets_per_second > MAX_PACKETS_PER_SECOND {
            failures.push(format!(
                "{name} ({stack}) : {:.0} paquets par seconde, {MAX_PACKETS_PER_SECOND} au plus",
                row.packets_per_second
            ));
        }
    }
    failures
}

fn games(
    repeat: u64,
    out: &Path,
    file: &str,
    scenario: NetScenario,
    clock: fn() -> u64,
    game: impl Fn(u64) -> Result<Played, String>,
) -> Result<Vec<Played>, String> {
    (1..=repeat)
        .map(|seed| {
            if seed == 1 {
                record(clock);
            }
            let played = game(seed).map_err(|error| format!("{} : {error}", scenario.name))?;
            if seed == 1 {
                let path = out.join(format!("{file}-{}.sfprof", scenario.name));
                save(&path, scenario.name)?;
            }
            Ok(played)
        })
        .collect()
}

fn joined(
    runs: Vec<thread::JoinHandle<Result<Vec<Played>, String>>>,
) -> Result<Vec<Vec<Played>>, String> {
    runs.into_iter()
        .map(|run| run.join().map_err(|_| "un scénario a planté".to_string())?)
        .collect()
}

fn run() -> Result<(), String> {
    let options = options(std::env::args().skip(1))?;
    let scenarios = scenarios(&options)?;
    std::fs::create_dir_all(&options.out)
        .map_err(|error| format!("création de {} : {error}", options.out.display()))?;
    let seconds = options.seconds;
    let model = joined(
        scenarios
            .iter()
            .map(|&scenario| {
                let out = options.out.clone();
                let repeat = options.repeat.unwrap_or(MODEL_REPEAT);
                thread::spawn(move || {
                    games(repeat, &out, "reseau", scenario, virtual_clock, |seed| {
                        model_game(scenario, seed, seconds)
                    })
                })
            })
            .collect(),
    )?;
    let real = if options.real {
        let port = start_signal()?;
        let repeat = options.repeat.unwrap_or(REAL_REPEAT);
        Some(joined(
            (0..)
                .zip(&scenarios)
                .map(|(index, &scenario)| {
                    let out = options.out.clone();
                    thread::spawn(move || {
                        games(repeat, &out, "reseau-reel", scenario, real_clock, |seed| {
                            let room = index * repeat + seed;
                            real_game(scenario, seed, seconds, port, room)
                        })
                    })
                })
                .collect(),
        )?)
    } else {
        None
    };
    println!(
        "| Profil | Pile | Délai moy / p95 / max | > 6 s | Bloqué | Plus long | Retard max | Reprise | Vu par les autres | Hôte bloqué | Reprises en main | À-coups/min | Paquets/s | Octets/s | État |"
    );
    println!(
        "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"
    );
    let mut errors = Vec::new();
    let mut gaps = Vec::new();
    for (index, scenario) in scenarios.iter().enumerate() {
        let modelled = row(scenario, &model[index], seconds);
        print_row(scenario.name, MODEL_STACK, &modelled);
        errors.extend(failures(scenario, MODEL_STACK, &modelled));
        if let Some(real) = &real {
            let measured = row(scenario, &real[index], seconds);
            print_row(scenario.name, "réelle", &measured);
            errors.extend(failures(scenario, "réelle", &measured));
            gaps.push(format!(
                "| {} | {} | {} | {} |",
                scenario.name,
                blocked_gap(modelled.blocked_percent, measured.blocked_percent),
                gap(modelled.delay_mean, measured.delay_mean),
                gap(modelled.packets_per_second, measured.packets_per_second),
            ));
        }
    }
    for scenario in &scenarios {
        for cut in scenario.cuts {
            if cut.seconds_needed() > seconds as f64 {
                println!(
                    "{} : reprise non mesurée, il faut au moins {:.0} s de partie",
                    scenario.name,
                    cut.seconds_needed()
                );
            }
        }
    }
    if !gaps.is_empty() {
        println!("\nÉcart du modèle à la pile réelle\n");
        println!("| Profil | Bloqué | Délai moyen | Paquets/s |");
        println!("| --- | --- | --- | --- |");
        for gap in gaps {
            println!("{gap}");
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
