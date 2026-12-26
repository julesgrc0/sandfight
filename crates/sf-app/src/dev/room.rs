use crate::dev::room_view::RoomPanel;
use crate::net_backend::AppTransport;
use crate::online::{OnlineMatch, OnlinePhase};
use sf_game::stress::{PLAYERS, settings};
use sf_game::{Bot, BotLevel, Game, GameEvent, MapSize, Phase, TickInput};
use sf_net::{LinkProfile, MemoryNetwork, MemoryTransport, PeerId, RoomCode, Traffic, Transport};
use sf_profile::Name;

const MIN_PLAYERS: usize = 2;
const STEPS_PER_SECOND: u64 = 60;
const MILLIS_PER_SECOND: u64 = 1000;
const MAX_FRAME_MS: u64 = 100;
const MAX_OPENING_STEPS: u64 = 60 * STEPS_PER_SECOND;
const HOST_NAME: &str = "Hôte";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalRole {
    Host,
    Guest,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomPlan {
    pub role: LocalRole,
    pub players: usize,
    pub size: MapSize,
    pub seed: u64,
    pub link: LinkProfile,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LinkMeasures {
    pub round_trip_ms: Option<u32>,
    pub behind: u64,
    pub buffered: u32,
    pub packets_per_second: u32,
    pub bytes_per_second: u32,
}

struct Pilot {
    player: u8,
    bot: Bot,
}

impl Pilot {
    fn new(online: &OnlineMatch<impl Transport>, seed: u64) -> Pilot {
        let player = online.local_index().unwrap_or_default();
        Pilot {
            player,
            bot: Bot::new(player, BotLevel::Moyen, seed ^ u64::from(player)),
        }
    }

    fn input(&mut self, game: &Game) -> TickInput {
        let controlled = matches!(
            game.phase(),
            Phase::TurnIntro | Phase::Action | Phase::Retreat | Phase::TimeChoice
        );
        if controlled && game.active_player() == Some(self.player) {
            self.bot.input(game)
        } else {
            TickInput::default()
        }
    }
}

struct Peer {
    online: OnlineMatch<MemoryTransport>,
    pilot: Pilot,
}

impl Peer {
    fn step(&mut self, now_ms: u64) {
        self.online.update(now_ms);
        let events = self.online.drain_game_events();
        self.online.take_game_render_dirty();
        self.online.drain_chat();
        if let Some(game) = self.online.game() {
            self.pilot.bot.observe(&events, game);
            if game.active_player() == Some(self.pilot.player) {
                let input = self.pilot.input(game);
                self.online.set_local_input(input);
            }
        }
        self.online.tick();
    }
}

#[derive(Clone, Copy, Default)]
struct Rate {
    seen: Traffic,
    packets: u32,
    bytes: u32,
}

pub struct SimulatedRoom {
    network: MemoryNetwork,
    host: Option<Peer>,
    guests: Vec<Peer>,
    pilot: Pilot,
    profiles: Vec<LinkProfile>,
    rates: Vec<Rate>,
    window_start_ms: u64,
    steps: u64,
    last_ms: u64,
    reserve: u64,
    pub(crate) panel: RoomPanel,
}

struct Opening {
    network: MemoryNetwork,
    local: OnlineMatch<AppTransport>,
    host: Option<OnlineMatch<MemoryTransport>>,
    guests: Vec<OnlineMatch<MemoryTransport>>,
    players: usize,
    steps: u64,
    started: bool,
}

impl Opening {
    fn new(plan: &RoomPlan) -> Opening {
        let players = plan.players.clamp(MIN_PLAYERS, PLAYERS);
        let network = MemoryNetwork::new(plan.seed);
        let code = RoomCode::generate(plan.seed);
        let (local, host) = match plan.role {
            LocalRole::Host => {
                let transport = AppTransport::Simulated(network.host());
                let local = OnlineMatch::host(
                    transport,
                    settings(plan.size),
                    HOST_NAME,
                    plan.seed,
                    code,
                    [0; 4],
                );
                (local, None)
            }
            LocalRole::Guest => {
                let host = OnlineMatch::host(
                    network.host(),
                    settings(plan.size),
                    HOST_NAME,
                    plan.seed,
                    code,
                    [0; 4],
                );
                let transport = AppTransport::Simulated(network.join());
                (
                    OnlineMatch::join(transport, &guest_name(1), [0; 4]),
                    Some(host),
                )
            }
        };
        let first = if host.is_some() { 2 } else { 1 };
        let guests = (first..players)
            .map(|number| OnlineMatch::join(network.join(), &guest_name(number), [0; 4]))
            .collect();
        Opening {
            network,
            local,
            host,
            guests,
            players,
            steps: 0,
            started: false,
        }
    }

    fn step(&mut self, origin_ms: u64) {
        self.steps += 1;
        advance(&self.network, self.steps);
        let now_ms = self.network.now_ms();
        self.local.update(origin_ms + now_ms);
        {
            let _peers = sf_profile::span(Name::SimulatedPeers);
            let _pause = sf_profile::pause();
            if let Some(host) = &mut self.host {
                host.update(now_ms);
            }
            for guest in &mut self.guests {
                guest.update(now_ms);
            }
        }
        self.start_when_everyone_is_in(origin_ms + now_ms, now_ms);
    }

    fn start_when_everyone_is_in(&mut self, local_ms: u64, network_ms: u64) {
        if self.started {
            return;
        }
        let everyone_is_in = joined(&self.local, self.players)
            && self
                .host
                .iter()
                .chain(&self.guests)
                .all(|peer| joined(peer, self.players));
        if !everyone_is_in {
            return;
        }
        self.started = true;
        match &mut self.host {
            Some(host) => host.start_build(network_ms),
            None => self.local.start_build(local_ms),
        }
    }

    fn playing(&self) -> bool {
        in_play(&self.local) && self.host.iter().chain(&self.guests).all(in_play)
    }
}

fn joined(online: &OnlineMatch<impl Transport>, players: usize) -> bool {
    online.players().len() == players && online.settings().is_some()
}

fn in_play(online: &OnlineMatch<impl Transport>) -> bool {
    online.phase() == OnlinePhase::Playing && online.game().is_some()
}

fn guest_name(number: usize) -> String {
    format!("Joueur{number}")
}

fn advance(network: &MemoryNetwork, steps: u64) {
    let due_ms = steps * MILLIS_PER_SECOND / STEPS_PER_SECOND;
    network.advance(due_ms.saturating_sub(network.now_ms()) as u32);
}

impl SimulatedRoom {
    pub fn open(
        plan: &RoomPlan,
        now_ms: u64,
    ) -> Result<(SimulatedRoom, OnlineMatch<AppTransport>), String> {
        let mut opening = Opening::new(plan);
        while !opening.playing() {
            if opening.steps == MAX_OPENING_STEPS {
                return Err("le salon simulé ne démarre pas".to_string());
            }
            opening.step(now_ms);
        }
        let Opening {
            network,
            local,
            host,
            guests,
            players,
            steps,
            ..
        } = opening;
        let peer = |online: OnlineMatch<MemoryTransport>| Peer {
            pilot: Pilot::new(&online, plan.seed),
            online,
        };
        let links = players - 1;
        let mut room = SimulatedRoom {
            pilot: Pilot::new(&local, plan.seed),
            host: host.map(peer),
            guests: guests.into_iter().map(peer).collect(),
            profiles: vec![LinkProfile::default(); links],
            rates: vec![Rate::default(); links],
            window_start_ms: network.now_ms(),
            steps,
            last_ms: now_ms,
            reserve: 0,
            panel: RoomPanel::new(links),
            network,
        };
        for index in 0..links {
            room.set_link(index, plan.link);
            room.rates[index].seen = room.network.link_traffic(peer_id(index));
        }
        Ok((room, local))
    }

    pub fn update(&mut self, now_ms: u64) {
        let elapsed_ms = now_ms.saturating_sub(self.last_ms).min(MAX_FRAME_MS);
        self.last_ms = now_ms;
        self.reserve += elapsed_ms * STEPS_PER_SECOND;
        let _peers = sf_profile::span(Name::SimulatedPeers);
        let _pause = sf_profile::pause();
        while self.reserve >= MILLIS_PER_SECOND {
            self.reserve -= MILLIS_PER_SECOND;
            self.step();
        }
    }

    pub fn links(&self) -> usize {
        self.profiles.len()
    }

    pub fn local_link(&self) -> Option<usize> {
        self.host.is_some().then_some(0)
    }

    pub fn link(&self, index: usize) -> LinkProfile {
        self.profiles.get(index).copied().unwrap_or_default()
    }

    pub fn set_link(&mut self, index: usize, profile: LinkProfile) {
        let Some(kept) = self.profiles.get_mut(index) else {
            return;
        };
        *kept = profile;
        self.network.set_link(peer_id(index), profile);
    }

    pub fn measures(&self, index: usize, local: &OnlineMatch<AppTransport>) -> LinkMeasures {
        let Some(rate) = self.rates.get(index) else {
            return LinkMeasures::default();
        };
        let round_trip_ms = match &self.host {
            Some(host) => host.online.round_trip_ms(peer_id(index)),
            None => local.round_trip_ms(peer_id(index)),
        };
        let front_tick = self
            .host
            .iter()
            .chain(&self.guests)
            .map(|peer| tick_of(&peer.online))
            .fold(tick_of(local), u64::max);
        let (tick, buffered) = if self.local_link() == Some(index) {
            (tick_of(local), local.frames_behind())
        } else {
            let first = usize::from(self.local_link().is_some());
            self.guests.get(index - first).map_or((0, 0), |guest| {
                (tick_of(&guest.online), guest.online.frames_behind())
            })
        };
        LinkMeasures {
            round_trip_ms,
            behind: front_tick.saturating_sub(tick),
            buffered,
            packets_per_second: rate.packets,
            bytes_per_second: rate.bytes,
        }
    }

    pub fn local_input(&mut self, game: &Game) -> TickInput {
        self.pilot.input(game)
    }

    pub fn local_events(&mut self, events: &[GameEvent], game: &Game) {
        self.pilot.bot.observe(events, game);
    }

    fn step(&mut self) {
        self.steps += 1;
        advance(&self.network, self.steps);
        let now_ms = self.network.now_ms();
        if let Some(host) = &mut self.host {
            host.step(now_ms);
        }
        for guest in &mut self.guests {
            guest.step(now_ms);
        }
        self.measure_rates(now_ms);
    }

    fn measure_rates(&mut self, now_ms: u64) {
        if now_ms - self.window_start_ms < MILLIS_PER_SECOND {
            return;
        }
        self.window_start_ms = now_ms;
        for (index, rate) in self.rates.iter_mut().enumerate() {
            let traffic = self.network.link_traffic(peer_id(index));
            rate.packets = (traffic.packets - rate.seen.packets) as u32;
            rate.bytes = (traffic.wire_bytes - rate.seen.wire_bytes) as u32;
            rate.seen = traffic;
        }
    }
}

fn peer_id(index: usize) -> PeerId {
    PeerId::try_from(index + 1).unwrap_or(PeerId::MAX)
}

fn tick_of(online: &OnlineMatch<impl Transport>) -> u64 {
    online.game().map_or(0, Game::tick)
}

#[cfg(test)]
mod tests {
    use super::*;

    const START_MS: u64 = 5_000;

    struct Rig {
        room: SimulatedRoom,
        local: OnlineMatch<AppTransport>,
        frames: u64,
    }

    impl Rig {
        fn open(role: LocalRole) -> Rig {
            let plan = RoomPlan {
                role,
                players: PLAYERS,
                size: MapSize::Small,
                seed: 7,
                link: LinkProfile::default(),
            };
            let (room, local) = SimulatedRoom::open(&plan, START_MS).unwrap();
            Rig {
                room,
                local,
                frames: 0,
            }
        }

        fn now_ms(&self) -> u64 {
            START_MS + self.frames * MILLIS_PER_SECOND / STEPS_PER_SECOND
        }

        fn frame(&mut self) {
            self.frames += 1;
            let now_ms = self.now_ms();
            self.room.update(now_ms);
            self.local.update(now_ms);
            if let Some(game) = self.local.game() {
                let input = self.room.local_input(game);
                self.local.set_local_input(input);
            }
            self.local.tick();
        }

        fn play(&mut self, frames: u64) {
            for _ in 0..frames {
                self.frame();
            }
        }

        fn peers(&self) -> impl Iterator<Item = &Peer> {
            self.room.host.iter().chain(&self.room.guests)
        }

        fn drain_network(&mut self) {
            for _ in 0..120 {
                self.room.network.advance(16);
                let network_ms = self.room.network.now_ms();
                for peer in self.room.host.iter_mut().chain(&mut self.room.guests) {
                    peer.online.update(network_ms);
                    if peer.online.frames_behind() > 0 {
                        peer.online.tick();
                    }
                }
                self.frames += 1;
                let now_ms = self.now_ms();
                self.local.update(now_ms);
                if self.local.frames_behind() > 0 {
                    self.local.tick();
                }
            }
        }

        fn assert_everyone_agrees(&mut self) {
            self.drain_network();
            let local = self.local.game().unwrap();
            let expected = (local.tick(), local.checksum());
            for peer in self.peers() {
                let game = peer.online.game().unwrap();
                assert_eq!((game.tick(), game.checksum()), expected);
            }
            assert!(!self.local.take_resynced());
            for peer in self.room.host.iter_mut().chain(&mut self.room.guests) {
                assert!(!peer.online.take_resynced());
            }
        }

        fn measures(&self) -> Vec<LinkMeasures> {
            (0..self.room.links())
                .map(|index| self.room.measures(index, &self.local))
                .collect()
        }
    }

    #[test]
    fn a_guest_plays_against_simulated_peers() {
        let mut rig = Rig::open(LocalRole::Guest);
        assert!(!rig.local.is_host());
        assert_eq!(rig.local.local_index(), Some(1));
        assert_eq!(rig.room.links(), 3);
        assert_eq!(rig.room.local_link(), Some(0));
        rig.play(600);
        assert!(rig.local.game().unwrap().tick() > 500);
        for measures in rig.measures() {
            assert!(measures.behind <= 6, "{measures:?}");
            assert!(measures.packets_per_second > 0, "{measures:?}");
            assert!(measures.bytes_per_second > 0, "{measures:?}");
        }
        rig.assert_everyone_agrees();
    }

    #[test]
    fn a_host_drives_simulated_guests() {
        let mut rig = Rig::open(LocalRole::Host);
        assert!(rig.local.is_host());
        assert_eq!(rig.room.links(), 3);
        assert_eq!(rig.room.local_link(), None);
        rig.play(600);
        assert!(rig.local.game().unwrap().tick() > 500);
        for measures in rig.measures() {
            assert!(measures.behind <= 6, "{measures:?}");
            assert!(measures.round_trip_ms.is_some(), "{measures:?}");
        }
        rig.assert_everyone_agrees();
    }

    #[test]
    fn a_worse_link_shows_in_the_measures() {
        let mut rig = Rig::open(LocalRole::Guest);
        let bad = LinkProfile::named("mauvais").unwrap();
        rig.room.set_link(1, bad);
        assert_eq!(rig.room.link(1), bad);
        assert_eq!(rig.room.link(0), LinkProfile::default());
        rig.play(300);
        let watched = rig.room.guests[0].online.local_index();
        for _ in 0..6000 {
            if rig.local.game().unwrap().active_player() != watched {
                break;
            }
            rig.frame();
        }
        assert_ne!(rig.local.game().unwrap().active_player(), watched);
        let measures = rig.measures();
        assert!(measures[1].round_trip_ms.unwrap() > 250, "{measures:?}");
        for other in [measures[0], measures[2]] {
            assert!(other.round_trip_ms.unwrap() < 100, "{measures:?}");
            assert!(other.behind <= 6, "{measures:?}");
            assert!(measures[1].behind > other.behind, "{measures:?}");
        }
    }

    #[test]
    fn a_cut_link_recovers() {
        let mut rig = Rig::open(LocalRole::Guest);
        rig.play(60);
        let link = rig.room.link(0);
        rig.room.set_link(0, link.cut());
        rig.play(120);
        let behind = rig.room.measures(0, &rig.local).behind;
        assert!(behind > 100, "{behind}");
        rig.room.set_link(0, link);
        let recovered = (0..600).find(|_| {
            rig.frame();
            rig.room.measures(0, &rig.local).behind < 10
        });
        assert!(recovered.is_some());
    }

    thread_local! {
        static CLOCK: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    }

    fn ticking_clock() -> u64 {
        CLOCK.set(CLOCK.get() + 1_000);
        CLOCK.get()
    }

    #[test]
    fn the_other_peers_stay_out_of_the_recording() {
        const FRAMES: u64 = 60;
        let mut rig = Rig::open(LocalRole::Guest);
        rig.play(30);
        let first_tick = rig.local.game().unwrap().tick();
        sf_profile::start(sf_profile::Config {
            capacity: 1 << 16,
            clock: ticking_clock,
            tracks: u32::MAX,
        });
        for number in 0..FRAMES {
            let _image = sf_profile::frame(number as u32);
            rig.frame();
        }
        let recording = sf_profile::stop().unwrap();
        let ticks = rig.local.game().unwrap().tick() - first_tick;
        let timeline = sf_profile::Timeline::of(&recording);
        assert_eq!(timeline.frames.len() as u64, FRAMES);
        let count = |frame: usize, name: Name| {
            timeline
                .slices
                .iter()
                .filter(|slice| slice.frame == Some(frame) && slice.name == name.index())
                .count()
        };
        let mut simulated_ticks = 0;
        for frame in 0..timeline.frames.len() {
            assert_eq!(count(frame, Name::SimulatedPeers), 1);
            assert_eq!(count(frame, Name::NetTurn), 1);
            assert_eq!(count(frame, Name::Receive), 1);
            simulated_ticks += count(frame, Name::Tick) as u64;
        }
        assert!(ticks > 0);
        assert_eq!(simulated_ticks, ticks);
        let nested = timeline
            .slices
            .iter()
            .filter_map(|slice| slice.parent)
            .filter(|&parent| timeline.slices[parent].name == Name::SimulatedPeers.index())
            .count();
        assert_eq!(nested, 0);
    }
}
