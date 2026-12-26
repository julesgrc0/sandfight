use crate::{ClientPhase, ClientSession, HostPhase, HostSession};
use sf_core::IVec2;
use sf_game::{Buttons, Command, Game, GameSettings, MapSize, Phase, TerrainMode, TickInput};
use sf_net::{LinkProfile, Transport};
use sf_profile::{Name, Track};
use std::cmp::Ordering;

const CLIENTS: usize = 3;
const STEPS_PER_SECOND: u64 = 60;
const MARKER_EVERY_STEPS: u64 = 10;
const MARKER_TIMEOUT_MS: u64 = 6_000;
const STALL_MS: u64 = 50;
const VISIBLE_STALL_FRAMES: u64 = STALL_MS * STEPS_PER_SECOND / 1_000;
const RECOVERED_LAG: u64 = 10;
const RECOVERY_SECONDS: f64 = 10.0;

const LOCAL: LinkProfile = named(0);
const GOOD: LinkProfile = named(1);
const AVERAGE: LinkProfile = named(2);
const BAD: LinkProfile = named(3);
const BURSTS: LinkProfile = LinkProfile {
    burst: 5.0,
    ..AVERAGE
};

const fn named(index: usize) -> LinkProfile {
    sf_net::NAMED_PROFILES[index].1
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NetScenario {
    pub name: &'static str,
    pub links: [LinkProfile; 3],
    pub cuts: &'static [Cut],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    pub client: u16,
    pub from_s: f64,
    pub to_s: f64,
}

impl Cut {
    pub fn seconds_needed(&self) -> f64 {
        self.to_s + RECOVERY_SECONDS
    }
}

const fn steady(name: &'static str, link: LinkProfile) -> NetScenario {
    NetScenario {
        name,
        links: [link; 3],
        cuts: &[],
    }
}

pub const SCENARIOS: [NetScenario; 8] = [
    steady("local", LOCAL),
    steady("bon", GOOD),
    steady("moyen", AVERAGE),
    steady("mauvais", BAD),
    NetScenario {
        name: "un-lent",
        links: [GOOD, GOOD, BAD],
        cuts: &[],
    },
    steady("rafales", BURSTS),
    NetScenario {
        cuts: &[Cut {
            client: 1,
            from_s: 20.0,
            to_s: 23.0,
        }],
        ..steady("coupure", GOOD)
    },
    NetScenario {
        cuts: &[Cut {
            client: 3,
            from_s: 0.0,
            to_s: 5.0,
        }],
        ..steady("arrivee", GOOD)
    },
];

impl NetScenario {
    fn links_at(&self, seconds: f64) -> [LinkProfile; 3] {
        let mut links = self.links;
        for cut in self.cuts {
            if (cut.from_s..cut.to_s).contains(&seconds)
                && let Some(link) = usize::from(cut.client)
                    .checked_sub(1)
                    .and_then(|index| links.get_mut(index))
            {
                *link = link.cut();
            }
        }
        links
    }

    fn cut_at_launch(&self, client: usize) -> bool {
        self.cuts
            .iter()
            .any(|cut| usize::from(cut.client) == client && cut.from_s <= 0.0)
    }

    fn cut_end_ms(&self, client: usize) -> Option<u64> {
        self.cuts
            .iter()
            .filter(|cut| usize::from(cut.client) == client)
            .map(|cut| (cut.to_s * 1000.0) as u64)
            .max()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoomMeasure {
    pub samples: u64,
    pub clients: Vec<ClientMeasure>,
    pub desynced: u32,
    pub same_state: bool,
    pub watch_ms: Vec<u64>,
    pub takeovers: u32,
    pub host_blocked: u64,
    pub jolts: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClientMeasure {
    pub delays_ms: Vec<u64>,
    pub unanswered: u32,
    pub blocked: u64,
    pub longest_block_ms: u64,
    pub worst_lag: u64,
    pub recovery_ms: Option<u64>,
}

struct Marker {
    number: u64,
    sender: usize,
    sent_ms: u64,
    sent_ns: Option<u64>,
    position: u64,
    received: [bool; CLIENTS + 1],
    applied: [bool; CLIENTS + 1],
}

#[derive(Clone, Copy)]
struct Moment {
    ms: u64,
    ns: Option<u64>,
}

#[derive(Clone, Copy, Default)]
struct Wait {
    frames: u64,
}

impl Wait {
    fn blocked_frames(&mut self, waiting: bool) -> u64 {
        self.frames = if waiting { self.frames + 1 } else { 0 };
        match self.frames.cmp(&VISIBLE_STALL_FRAMES) {
            Ordering::Less => 0,
            Ordering::Equal => VISIBLE_STALL_FRAMES,
            Ordering::Greater => 1,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Progress {
    tick: u64,
    wait: Wait,
    moved: Option<Moment>,
    blocked_since: Option<Moment>,
}

pub struct Room<T: Transport> {
    host: HostSession<T>,
    clients: Vec<ClientSession<T>>,
    scenario: Option<NetScenario>,
    launched_ms: Option<u64>,
    settling: bool,
    steps: u64,
    markers_made: u64,
    pending: Vec<Marker>,
    progress: Vec<Progress>,
    host_progress: Progress,
    measure: RoomMeasure,
}

fn settings() -> GameSettings {
    GameSettings {
        terrain: TerrainMode::Generated,
        map_size: MapSize::Small,
        max_players: 4,
        units_per_player: 4,
        ..GameSettings::default()
    }
}

fn scripted(step: u64) -> TickInput {
    let buttons = match (step / 20) % 5 {
        0 => Buttons::RIGHT,
        1 => Buttons::LEFT | Buttons::JUMP,
        2 => Buttons::UP,
        3 => Buttons::FIRE,
        _ => Buttons::empty(),
    };
    TickInput {
        buttons,
        commands: Vec::new(),
    }
}

fn marker_target(game: &Game, number: u64) -> IVec2 {
    let width = game.world().width();
    IVec2 {
        x: (number % width as u64) as i32,
        y: (number / width as u64) as i32,
    }
}

fn marker_reached(game: &Game, number: u64) -> bool {
    game.target().is_some_and(|target| {
        let width = game.world().width() as u64;
        target.y as u64 * width + target.x as u64 >= number
    })
}

impl<T: Transport> Room<T> {
    pub fn new(host: T, clients: Vec<T>, seed: u64) -> Room<T> {
        let clients: Vec<ClientSession<T>> = (1..)
            .zip(clients)
            .map(|(number, transport)| ClientSession::new(transport, &format!("Joueur{number}")))
            .collect();
        let measure = RoomMeasure {
            clients: vec![ClientMeasure::default(); clients.len()],
            ..RoomMeasure::default()
        };
        Room {
            host: HostSession::new(host, settings(), "Hôte", seed),
            progress: vec![Progress::default(); clients.len()],
            host_progress: Progress::default(),
            clients,
            scenario: None,
            launched_ms: None,
            settling: false,
            steps: 0,
            markers_made: 0,
            pending: Vec::new(),
            measure,
        }
    }

    pub fn follow(&mut self, scenario: NetScenario) {
        self.scenario = Some(scenario);
    }

    pub fn links(&self, now_ms: u64) -> Option<[LinkProfile; 3]> {
        let scenario = self.scenario?;
        if self.settling {
            return Some([LinkProfile::default(); 3]);
        }
        let elapsed_ms = match self.launched_ms {
            Some(launched) => now_ms.saturating_sub(launched),
            None if self.ready() => 0,
            None => return None,
        };
        Some(scenario.links_at(elapsed_ms as f64 / 1000.0))
    }

    pub fn connect(&mut self, now_ms: u64) -> bool {
        if self.launched_ms.is_none() && self.ready() {
            self.launched_ms = Some(now_ms);
            self.host.start_build(now_ms);
        }
        self.update(now_ms);
        let scenario = self.scenario;
        self.launched_ms.is_some()
            && *self.host.phase() == HostPhase::Playing
            && (1..).zip(&self.clients).all(|(number, client)| {
                client.game().is_some()
                    || scenario.is_some_and(|scenario| scenario.cut_at_launch(number))
            })
    }

    pub fn step(&mut self, now_ms: u64) {
        self.give_input(now_ms);
        self.host.update(now_ms);
        self.host.tick();
        for client in &mut self.clients {
            client.update(now_ms);
            client.tick();
        }
        self.measure_markers(now_ms);
        self.measure_progress(now_ms);
        self.steps += 1;
        self.measure.samples = self.steps;
    }

    pub fn settle(&mut self, now_ms: u64) {
        if !self.settling {
            self.settling = true;
            self.close_stalls(now_ms);
        }
        self.update(now_ms);
        if self.host.frames_behind() > 0 {
            self.host.tick();
        }
        for client in &mut self.clients {
            if client.frames_behind() > 0 {
                client.tick();
            }
        }
    }

    pub fn finish(self) -> RoomMeasure {
        let mut measure = self.measure;
        measure.desynced = self.host.desynced_peers();
        measure.takeovers = self.host.takeovers();
        measure.same_state = self.host.game().is_some_and(|host| {
            let checksum = host.checksum();
            self.clients.iter().all(|client| {
                client
                    .game()
                    .is_some_and(|game| game.tick() == host.tick() && game.checksum() == checksum)
            })
        });
        measure
    }

    fn update(&mut self, now_ms: u64) {
        self.host.update(now_ms);
        for client in &mut self.clients {
            client.update(now_ms);
        }
    }

    fn ready(&self) -> bool {
        let players = self.clients.len() + 1;
        *self.host.phase() == HostPhase::Lobby
            && self.host.players().len() == players
            && self.clients.iter().all(|client| {
                *client.phase() == ClientPhase::Lobby
                    && client.settings().is_some()
                    && client.players().len() == players
            })
    }

    fn give_input(&mut self, now_ms: u64) {
        let sender = if self.host.controls() {
            Some(0)
        } else {
            (1..)
                .zip(&self.clients)
                .find(|(_, client)| client.controls())
                .map(|(number, _)| number)
        };
        let Some(sender) = sender else {
            return;
        };
        let game = if sender == 0 {
            self.host.game()
        } else {
            self.clients[sender - 1].game()
        };
        let Some(game) = game else {
            return;
        };
        let mut input = scripted(self.steps);
        if game.phase() == Phase::Action && self.steps.is_multiple_of(MARKER_EVERY_STEPS) {
            self.markers_made += 1;
            let target = marker_target(game, self.markers_made);
            input.commands.push(Command::SetTarget(target));
            let position = if sender == 0 {
                self.host.journal_end()
            } else {
                self.clients[sender - 1].journal_end()
            };
            self.pending.push(Marker {
                number: self.markers_made,
                sender,
                sent_ms: now_ms,
                sent_ns: sf_profile::now(),
                position,
                received: [false; CLIENTS + 1],
                applied: [false; CLIENTS + 1],
            });
        }
        if sender == 0 {
            self.host.set_local_input(input);
        } else {
            self.clients[sender - 1].set_local_input(input);
        }
    }

    fn measure_markers(&mut self, now_ms: u64) {
        let now_ns = sf_profile::now();
        let games: Vec<Option<&Game>> = std::iter::once(self.host.game())
            .chain(self.clients.iter().map(ClientSession::game))
            .collect();
        let ends: Vec<u64> = std::iter::once(self.host.journal_end())
            .chain(self.clients.iter().map(ClientSession::journal_end))
            .collect();
        for marker in &mut self.pending {
            for (peer, game) in games.iter().enumerate() {
                if sf_profile::ENABLED && !marker.received[peer] && ends[peer] > marker.position {
                    marker.received[peer] = true;
                    if let (Some(sent), Some(now)) = (marker.sent_ns, now_ns) {
                        sf_profile::interval(Track::peer(peer as u8), Name::Trip, sent, now);
                    }
                }
                if marker.applied[peer]
                    || !game.is_some_and(|game| marker_reached(game, marker.number))
                {
                    continue;
                }
                marker.applied[peer] = true;
                if let (Some(sent), Some(now)) = (marker.sent_ns, now_ns) {
                    sf_profile::interval(Track::peer(peer as u8), Name::Order, sent, now);
                }
                if peer == marker.sender && peer > 0 {
                    self.measure.clients[peer - 1]
                        .delays_ms
                        .push(now_ms - marker.sent_ms);
                } else if peer != marker.sender {
                    self.measure.watch_ms.push(now_ms - marker.sent_ms);
                }
            }
        }
        let peers = games.len();
        let measure = &mut self.measure;
        self.pending.retain(|marker| {
            if now_ms - marker.sent_ms > MARKER_TIMEOUT_MS {
                if marker.sender > 0 && !marker.applied[marker.sender] {
                    measure.clients[marker.sender - 1].unanswered += 1;
                }
                return false;
            }
            !marker.applied[..peers].iter().all(|&applied| applied)
        });
    }

    fn measure_progress(&mut self, now_ms: u64) {
        let Some(host_tick) = self.host.game().map(Game::tick) else {
            return;
        };
        let now = Moment {
            ms: now_ms,
            ns: sf_profile::now(),
        };
        let elapsed_ms = now_ms.saturating_sub(self.launched_ms.unwrap_or(now_ms));
        let each_second = (self.steps + 1).is_multiple_of(STEPS_PER_SECOND);
        let host_waiting =
            host_tick == self.host_progress.tick && *self.host.phase() == HostPhase::Playing;
        self.measure.host_blocked += self.host_progress.wait.blocked_frames(host_waiting);
        self.host_progress.tick = host_tick;
        for (index, client) in self.clients.iter().enumerate() {
            let number = index + 1;
            let track = Track::peer(number as u8);
            let tick = client.game().map_or(0, Game::tick);
            let lag = host_tick.saturating_sub(tick);
            let progress = &mut self.progress[index];
            let measure = &mut self.measure.clients[index];
            measure.worst_lag = measure.worst_lag.max(lag);
            let waiting = tick == progress.tick
                && (*client.phase() == ClientPhase::Playing || client.game().is_none());
            self.measure.jolts += u64::from(waiting);
            measure.blocked += progress.wait.blocked_frames(waiting);
            if waiting {
                let since = *progress
                    .blocked_since
                    .get_or_insert(progress.moved.unwrap_or(now));
                measure.longest_block_ms = measure.longest_block_ms.max(now_ms - since.ms);
            } else {
                close_stall(track, progress.blocked_since.take(), now);
                progress.moved = Some(now);
            }
            progress.tick = tick;
            if measure.recovery_ms.is_none()
                && lag <= RECOVERED_LAG
                && let Some(end_ms) = self
                    .scenario
                    .and_then(|scenario| scenario.cut_end_ms(number))
                && elapsed_ms >= end_ms
            {
                measure.recovery_ms = Some(elapsed_ms - end_ms);
            }
            if each_second {
                sf_profile::counter_on(track, Name::Buffered, client.frames_behind());
            }
        }
    }

    fn close_stalls(&mut self, now_ms: u64) {
        let now = Moment {
            ms: now_ms,
            ns: sf_profile::now(),
        };
        for (number, progress) in (1..).zip(&mut self.progress) {
            close_stall(Track::peer(number), progress.blocked_since.take(), now);
        }
    }
}

fn close_stall(track: Track, since: Option<Moment>, now: Moment) {
    if let Some(since) = since
        && now.ms - since.ms > STALL_MS
        && let (Some(start), Some(end)) = (since.ns, now.ns)
    {
        sf_profile::interval(track, Name::Stall, start, end);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counted(waiting: &[bool]) -> Vec<u64> {
        let mut wait = Wait::default();
        waiting
            .iter()
            .map(|&waiting| wait.blocked_frames(waiting))
            .collect()
    }

    #[test]
    fn a_single_late_frame_is_not_a_stall() {
        assert_eq!(counted(&[false, true, false, true, true, false]), [0; 6]);
    }

    #[test]
    fn a_visible_stall_counts_from_its_first_frame() {
        assert_eq!(
            counted(&[true, true, true, true, true, false, true]),
            [0, 0, 3, 1, 1, 0, 0]
        );
    }
}
