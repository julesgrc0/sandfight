use crate::lockstep::Watch;
use crate::support::{RawPeer, Rig, test_identity, test_key};
use sf_game::TimeStage;
use sf_game::mapgen::generate_scene;
use sf_game::{Buttons, Game, GameSettings, MapSize, TerrainMode, TickInput};
use sf_net::{HOST, MemoryNetwork, MemoryTransport, Transport, TransportEvent, compress};
use sf_session::{
    Beat, CHECKSUM_INTERVAL, ClientPhase, ClientSession, Digest, Distrust, LobbyPlayer, Message,
    PROTOCOL_VERSION, PublicKey, RejectReason, Report, Run, Seal, Vote, decode, delta, encode,
    extend, table_digest,
};
use std::collections::BTreeSet;

const SEED: u64 = 9;
const STEP_MS: u64 = 16;
const PLAYERS: u8 = 3;
const HOST_KEY: u8 = 100;
const DOUBT_MS: u64 = 6_000;

fn settings() -> GameSettings {
    GameSettings {
        map_size: MapSize::Small,
        terrain: TerrainMode::Generated,
        max_players: 4,
        units_per_player: 1,
        ..GameSettings::default()
    }
    .sanitized()
}

fn step(buttons: Buttons) -> Beat {
    Beat::Step(TickInput {
        buttons,
        commands: Vec::new(),
    })
}

fn idle() -> Beat {
    step(Buttons::empty())
}

fn fire() -> Beat {
    step(Buttons::FIRE)
}

fn honest_keys() -> Vec<PublicKey> {
    (0..PLAYERS)
        .map(|seat| match seat {
            0 => test_key(HOST_KEY),
            _ => test_key(seat),
        })
        .collect()
}

fn runs_of(beats: &[Beat]) -> Vec<Run> {
    beats
        .iter()
        .map(|beat| Run {
            count: 1,
            beat: beat.clone(),
        })
        .collect()
}

struct Seat {
    index: u8,
    peer: u16,
    client: ClientSession<MemoryTransport>,
    base: Digest,
    journal: Vec<Beat>,
    seals: Vec<Seal>,
    votes: Vec<Vote>,
    table: Digest,
    epoch: u32,
}

impl Seat {
    fn digest(&self, upto: usize) -> Digest {
        self.journal[..upto]
            .iter()
            .fold(self.base, |digest, beat| extend(&digest, beat))
    }

    fn seal(&self, author: u8, upto: usize) -> Seal {
        Seal::sign(
            &test_identity(author),
            author,
            upto as u64,
            &self.digest(upto),
        )
    }

    fn last_seal(&self) -> Seal {
        *self.seals.last().expect("seal")
    }

    fn steps(&self, upto: usize) -> u64 {
        self.journal[..upto]
            .iter()
            .filter(|beat| matches!(beat, Beat::Step(_)))
            .count() as u64
    }

    fn played(&self) -> u64 {
        self.client.game().expect("game").tick()
    }

    fn distrust(&self) -> Option<Distrust> {
        match self.client.phase() {
            ClientPhase::Distrusted(why) => Some(*why),
            _ => None,
        }
    }
}

struct Liar {
    network: MemoryNetwork,
    host: MemoryTransport,
    seats: Vec<Seat>,
    dropped: BTreeSet<u16>,
    now: u64,
}

impl Liar {
    fn welcoming(indices: &[u8]) -> Liar {
        let network = MemoryNetwork::new(7);
        let host = network.host();
        let seats = indices
            .iter()
            .zip(1..)
            .map(|(&index, peer)| Seat {
                index,
                peer,
                client: ClientSession::new(network.join(), "Zoé")
                    .with_identity(test_identity(index)),
                base: [0; 32],
                journal: Vec::new(),
                seals: Vec::new(),
                votes: Vec::new(),
                table: [0; 32],
                epoch: 0,
            })
            .collect();
        let mut liar = Liar {
            network,
            host,
            seats,
            dropped: BTreeSet::new(),
            now: 0,
        };
        liar.pump(200);
        for seat in 0..liar.seats.len() {
            let index = liar.seats[seat].index;
            liar.send(seat, &Message::Welcome { index });
        }
        liar.pump(200);
        liar
    }

    fn start(indices: &[u8]) -> Liar {
        let mut liar = Liar::welcoming(indices);
        for seat in 0..indices.len() {
            liar.open(seat, honest_keys());
        }
        liar.pump(200);
        for seat in &liar.seats {
            assert_eq!(*seat.client.phase(), ClientPhase::Playing);
        }
        liar
    }

    fn open(&mut self, seat: usize, keys: Vec<PublicKey>) {
        let players = keys
            .iter()
            .zip(0u8..)
            .map(|(&key, index)| LobbyPlayer {
                peer: u16::from(index),
                index,
                name: format!("Joueur {index}"),
                skin: [0; 5],
                key,
            })
            .collect();
        self.send(
            seat,
            &Message::LobbyState {
                settings: settings(),
                players,
            },
        );
        self.send(
            seat,
            &Message::MatchStart {
                index: self.seats[seat].index,
                player_count: PLAYERS,
                seed: SEED,
                map: None,
            },
        );
        let table = table_digest(&settings(), SEED, None, &keys);
        self.seats[seat].base = table;
        self.seats[seat].table = table;
    }

    fn send(&mut self, seat: usize, message: &Message) {
        let peer = self.seats[seat].peer;
        self.host.send(peer, &encode(message));
    }

    fn report(&mut self, seat: usize, first: usize, beats: &[Beat], seals: Vec<Seal>) {
        self.send(
            seat,
            &Message::Report(Report {
                epoch: self.seats[seat].epoch,
                first: first as u64,
                played: 0,
                runs: runs_of(beats),
                votes: Vec::new(),
                seals,
            }),
        );
    }

    fn cast(&mut self, seat: usize, votes: Vec<Vote>) {
        self.send(
            seat,
            &Message::Report(Report {
                epoch: self.seats[seat].epoch,
                first: self.seats[seat].journal.len() as u64,
                played: 0,
                runs: Vec::new(),
                votes,
                seals: Vec::new(),
            }),
        );
    }

    fn host_vote(&self, at: u64, checksum: u64) -> Vote {
        let table = &self.seats[0].table;
        Vote::sign(&test_identity(HOST_KEY), table, 0, at, checksum, None)
    }

    fn tell(&mut self, seat: usize, beats: &[Beat], seals: Vec<Seal>) {
        let first = self.seats[seat].journal.len();
        self.seats[seat].journal.extend_from_slice(beats);
        self.report(seat, first, beats, seals);
    }

    fn pump(&mut self, ms: u64) {
        for _ in 0..ms / STEP_MS {
            self.now += STEP_MS;
            self.network.advance(STEP_MS as u32);
            for seat in &mut self.seats {
                seat.client.update(self.now);
                seat.client.tick();
            }
            self.listen();
        }
    }

    fn listen(&mut self) {
        let mut events = Vec::new();
        self.host.poll(&mut events);
        for event in events {
            match event {
                TransportEvent::Disconnected(peer) => {
                    self.dropped.insert(peer);
                }
                TransportEvent::Message(peer, bytes) => {
                    if let Ok(Message::Report(report)) = decode(&bytes) {
                        self.follow(peer, report);
                    }
                }
                _ => {}
            }
        }
    }

    fn follow(&mut self, peer: u16, report: Report) {
        let Some(seat) = self.seats.iter_mut().find(|seat| seat.peer == peer) else {
            return;
        };
        let beats = report
            .runs
            .iter()
            .flat_map(|run| std::iter::repeat_n(&run.beat, usize::from(run.count)));
        for (at, beat) in (report.first as usize..).zip(beats) {
            if at == seat.journal.len() {
                seat.journal.push(beat.clone());
            }
        }
        seat.seals.extend(report.seals);
        seat.votes.extend(report.votes);
    }

    fn keep_talking(&mut self, seat: usize, ms: u64) {
        for _ in 0..ms / 200 {
            let last = self.seats[seat].journal.len() - 1;
            let beat = self.seats[seat].journal[last].clone();
            self.report(seat, last, &[beat], Vec::new());
            self.pump(200);
        }
    }

    fn assert_dropped(&self, seat: usize, why: Distrust) {
        let seat = &self.seats[seat];
        assert_eq!(seat.distrust(), Some(why), "{:?}", seat.client.phase());
        assert!(self.dropped.contains(&seat.peer));
    }
}

const ONE: u8 = 1;
const TWO: u8 = 2;

fn opening(author: u8) -> [Beat; 2] {
    [idle(), Beat::Lead(author)]
}

#[test]
fn an_honest_relay_of_sealed_beats_is_played() {
    let mut liar = Liar::start(&[ONE, TWO]);
    liar.tell(0, &opening(ONE), Vec::new());
    liar.pump(500);
    let theirs = liar.seats[0].journal[2..].to_vec();
    assert!(!theirs.is_empty());
    let seal = liar.seats[0].last_seal();
    assert_eq!(seal.upto as usize, liar.seats[0].journal.len());
    liar.tell(1, &opening(ONE), Vec::new());
    liar.tell(1, &theirs, vec![seal]);
    liar.pump(2_000);
    let [one, two] = [&liar.seats[0], &liar.seats[1]];
    assert_eq!(*two.client.phase(), ClientPhase::Playing);
    assert_eq!(two.played(), two.steps(two.journal.len()));
    assert_eq!(two.played(), one.played());
    assert_eq!(
        two.client.game().unwrap().checksum(),
        one.client.game().unwrap().checksum()
    );
    assert_eq!(one.client.table_code(), two.client.table_code());
}

#[test]
fn a_move_invented_in_a_players_name_is_never_played() {
    let mut liar = Liar::start(&[TWO]);
    liar.tell(0, &opening(ONE), Vec::new());
    liar.tell(0, &[fire()], Vec::new());
    liar.keep_talking(0, DOUBT_MS);
    liar.assert_dropped(0, Distrust::Unproven);
    assert_eq!(liar.seats[0].played(), 1);
}

#[test]
fn a_move_signed_with_another_key_is_never_played() {
    let mut liar = Liar::start(&[TWO]);
    liar.tell(0, &opening(ONE), Vec::new());
    let digest = extend(&liar.seats[0].digest(2), &fire());
    let forged = Seal::sign(&test_identity(HOST_KEY), ONE, 3, &digest);
    liar.tell(0, &[fire()], vec![forged]);
    liar.pump(500);
    liar.assert_dropped(0, Distrust::Forged);
    assert!(liar.seats[0].played() <= 1);
}

#[test]
fn a_relayed_beat_that_was_changed_breaks_the_seal() {
    let mut liar = Liar::start(&[ONE, TWO]);
    liar.tell(0, &opening(ONE), Vec::new());
    liar.pump(500);
    let mut theirs = liar.seats[0].journal[2..].to_vec();
    theirs[0] = fire();
    let seal = liar.seats[0].last_seal();
    liar.tell(1, &opening(ONE), Vec::new());
    liar.tell(1, &theirs, vec![seal]);
    liar.pump(500);
    liar.assert_dropped(1, Distrust::Forged);
    assert!(liar.seats[1].played() <= 1);
}

#[test]
fn two_histories_are_refused_by_both_sides() {
    let mut liar = Liar::start(&[ONE, TWO]);
    liar.tell(0, &opening(ONE), Vec::new());
    liar.tell(1, &[step(Buttons::LEFT), Beat::Lead(TWO)], Vec::new());
    liar.pump(500);
    let [one, two] = [0, 1].map(|seat: usize| {
        let beats = liar.seats[seat].journal[2..].to_vec();
        (beats, liar.seats[seat].last_seal())
    });
    let honest = [one.0.len(), two.0.len()].map(|count| 1 + count as u64);
    let played = [liar.seats[0].played(), liar.seats[1].played()];
    assert!(played[0] <= honest[0] && played[1] <= honest[1]);
    for (seat, other, theirs) in [(0, TWO, two), (1, ONE, one)] {
        liar.tell(
            seat,
            &[Beat::Lead(HOST as u8), Beat::Lead(other)],
            Vec::new(),
        );
        liar.tell(seat, &theirs.0, vec![theirs.1]);
    }
    for seat in 0..2 {
        liar.keep_talking(seat, DOUBT_MS);
        assert!(liar.seats[seat].distrust().is_some(), "seat {seat}");
        assert_eq!(liar.seats[seat].played(), played[seat], "seat {seat}");
    }
}

#[test]
fn a_withheld_seal_ends_in_distrust() {
    let mut liar = Liar::start(&[ONE, TWO]);
    liar.tell(0, &opening(ONE), Vec::new());
    liar.pump(500);
    let theirs = liar.seats[0].journal[2..].to_vec();
    liar.tell(1, &opening(ONE), Vec::new());
    liar.tell(1, &theirs, Vec::new());
    liar.keep_talking(1, DOUBT_MS);
    liar.assert_dropped(1, Distrust::Unproven);
    assert_eq!(liar.seats[1].played(), 1);
}

#[test]
fn doubt_only_grows_while_the_host_keeps_talking() {
    let mut liar = Liar::start(&[TWO]);
    liar.tell(0, &opening(ONE), Vec::new());
    liar.tell(0, &[fire()], Vec::new());
    liar.pump(9_000);
    assert_eq!(*liar.seats[0].client.phase(), ClientPhase::Playing);
    for _ in 0..30 {
        liar.report(0, 3, &[], Vec::new());
        liar.pump(200);
    }
    assert_eq!(*liar.seats[0].client.phase(), ClientPhase::Playing);
    assert_eq!(liar.seats[0].played(), 1);
}

#[test]
fn doubt_waits_until_everything_proven_has_been_played() {
    let mut liar = Liar::start(&[TWO]);
    let mut beats = vec![idle(); 4_000];
    beats.extend([Beat::Lead(ONE), fire()]);
    liar.tell(0, &beats, Vec::new());
    liar.keep_talking(0, DOUBT_MS);
    assert!(liar.seats[0].client.frames_behind() > 0);
    assert_eq!(*liar.seats[0].client.phase(), ClientPhase::Playing);
    liar.keep_talking(0, 2 * DOUBT_MS);
    liar.assert_dropped(0, Distrust::Unproven);
    assert_eq!(liar.seats[0].played(), 4_000);
}

#[test]
fn a_seal_that_comes_late_or_early_is_still_accepted() {
    let mut liar = Liar::start(&[TWO]);
    liar.tell(0, &opening(ONE), Vec::new());
    liar.tell(0, &[idle(), idle()], Vec::new());
    liar.keep_talking(0, 3_000);
    let late = liar.seats[0].seal(ONE, 4);
    let mut ahead = liar.seats[0].journal.clone();
    ahead.extend([idle(), idle()]);
    let early = ahead
        .iter()
        .fold(liar.seats[0].base, |digest, beat| extend(&digest, beat));
    let early = Seal::sign(&test_identity(ONE), ONE, 6, &early);
    liar.report(0, 4, &[], vec![late, early]);
    liar.pump(500);
    assert_eq!(liar.seats[0].played(), 3);
    liar.tell(0, &[idle(), idle()], Vec::new());
    liar.pump(8_000);
    assert_eq!(*liar.seats[0].client.phase(), ClientPhase::Playing);
    assert_eq!(liar.seats[0].played(), 5);
}

#[test]
fn the_host_takes_the_pen_back_without_a_seal_of_its_own() {
    let mut liar = Liar::start(&[TWO]);
    liar.tell(0, &opening(ONE), Vec::new());
    liar.tell(0, &[idle(), idle(), idle()], Vec::new());
    let seal = liar.seats[0].seal(ONE, 5);
    liar.report(0, 5, &[], vec![seal]);
    liar.tell(0, &[Beat::Lead(0), idle()], Vec::new());
    liar.tell(0, &[Beat::Lead(ONE), idle()], Vec::new());
    let again = liar.seats[0].seal(ONE, 9);
    liar.report(0, 9, &[], vec![again]);
    liar.pump(8_000);
    assert_eq!(*liar.seats[0].client.phase(), ClientPhase::Playing);
    assert_eq!(liar.seats[0].played(), 6);
}

#[test]
fn taking_the_pen_back_does_not_seal_what_came_before() {
    let mut liar = Liar::start(&[TWO]);
    liar.tell(0, &opening(ONE), Vec::new());
    liar.tell(0, &[fire(), Beat::Lead(0), idle()], Vec::new());
    liar.keep_talking(0, DOUBT_MS);
    liar.assert_dropped(0, Distrust::Unproven);
    assert_eq!(liar.seats[0].played(), 1);
}

#[test]
fn a_beat_in_my_name_that_i_never_wrote_is_never_played() {
    let mut liar = Liar::start(&[TWO]);
    liar.tell(0, &[idle(), Beat::Lead(TWO), fire()], Vec::new());
    liar.keep_talking(0, DOUBT_MS);
    liar.assert_dropped(0, Distrust::Unproven);
    assert_eq!(liar.seats[0].played(), 1);
}

#[test]
fn swapped_keys_show_two_codes_and_break_the_seals() {
    let mut liar = Liar::welcoming(&[ONE, TWO]);
    for (seat, other) in [(0, TWO), (1, ONE)] {
        let mut keys = honest_keys();
        keys[usize::from(other)] = test_key(50 + other);
        liar.open(seat, keys);
    }
    liar.pump(200);
    let [one, two] = [0, 1].map(|seat: usize| liar.seats[seat].client.table_code());
    assert_eq!(one.as_ref().map(String::len), Some(6));
    assert_ne!(one, two);
    liar.tell(0, &opening(ONE), Vec::new());
    liar.tell(1, &opening(TWO), Vec::new());
    liar.pump(500);
    let written: Vec<(Vec<Beat>, Seal)> = liar
        .seats
        .iter()
        .map(|seat| (seat.journal[2..].to_vec(), seat.last_seal()))
        .collect();
    for (seat, other, author) in [(0, 1, TWO), (1, 0, ONE)] {
        liar.tell(seat, &[Beat::Lead(0), Beat::Lead(author)], Vec::new());
        let start = liar.seats[seat].journal.len();
        liar.tell(seat, &written[other].0, Vec::new());
        let upto = liar.seats[seat].journal.len();
        assert!(upto > start);
        let seal = liar.seats[seat].seal(author, upto);
        liar.report(seat, upto, &[], vec![seal]);
    }
    liar.pump(500);
    liar.assert_dropped(0, Distrust::Forged);
    liar.assert_dropped(1, Distrust::Forged);
}

#[test]
fn a_table_whose_keys_make_no_sense_is_not_played() {
    let mut mine_replaced = honest_keys();
    mine_replaced[2] = test_key(50);
    let mut twice = honest_keys();
    twice[1] = twice[0];
    let missing = honest_keys()[..2].to_vec();
    for keys in [mine_replaced, twice, missing] {
        let mut liar = Liar::welcoming(&[TWO]);
        liar.open(0, keys.clone());
        liar.pump(200);
        assert_eq!(*liar.seats[0].client.phase(), ClientPhase::Over, "{keys:?}");
    }
}

fn resynced(digest: Digest) -> Liar {
    let mut liar = Liar::start(&[TWO]);
    let settings = settings();
    let (world, buried) = generate_scene(&settings, usize::from(PLAYERS), SEED);
    let game = Game::new(settings, usize::from(PLAYERS), &world, SEED).with_buried_crates(buried);
    liar.send(
        0,
        &Message::Resync {
            epoch: 1,
            seq: 100,
            writer: ONE,
            seed: SEED,
            state: compress(&delta::describe(&game.save(), &[])),
            digest,
        },
    );
    liar.pump(200);
    assert!(liar.seats[0].client.take_resynced());
    liar
}

#[test]
fn after_a_repair_the_seals_follow_the_digest_that_came_with_it() {
    for (claimed, expected) in [([7; 32], None), ([8; 32], Some(Distrust::Forged))] {
        let mut liar = resynced(claimed);
        let beats = [idle(), Beat::Lead(TWO), idle(), Beat::Lead(0)];
        let mut digest = [7; 32];
        let mut digests = Vec::new();
        for beat in &beats {
            digest = extend(&digest, beat);
            digests.push(digest);
        }
        let seals = vec![
            Seal::sign(&test_identity(ONE), ONE, 102, &digests[1]),
            Seal::sign(&test_identity(TWO), TWO, 104, &digests[3]),
        ];
        liar.send(
            0,
            &Message::Report(Report {
                epoch: 1,
                first: 100,
                played: 100,
                runs: runs_of(&beats),
                votes: Vec::new(),
                seals,
            }),
        );
        liar.pump(1_000);
        assert_eq!(liar.seats[0].distrust(), expected);
        let played = if expected.is_none() { 2 } else { 0 };
        assert_eq!(liar.seats[0].played(), played);
    }
}

fn table_with_raw() -> (Rig, RawPeer) {
    let settings = GameSettings {
        turn_seconds: 5,
        ..settings()
    };
    let mut rig = Rig::new(settings.clone());
    let raw = rig.start_match_with_raw(1, &settings);
    (rig, raw)
}

fn until_raw_writes(rig: &mut Rig, raw: &mut RawPeer) {
    for _ in 0..3_000 {
        raw.collect();
        if raw.leads(2) {
            return;
        }
        raw.follow();
        rig.tick();
    }
    panic!("the raw player never led");
}

fn connected(raw: &RawPeer) -> bool {
    !raw.transport.peers().is_empty()
}

fn unsigned(raw: &RawPeer, first: u64, beats: &[Beat], seals: Vec<Seal>) -> Message {
    Message::Report(Report {
        epoch: raw.epoch,
        first,
        played: 0,
        runs: runs_of(beats),
        votes: Vec::new(),
        seals,
    })
}

#[test]
fn a_client_that_does_not_sign_writes_nothing_and_is_expelled() {
    let forger = |raw: &RawPeer| vec![Seal::sign(&test_identity(9), 2, raw.end() + 1, &[0; 32])];
    let silent = |_: &RawPeer| Vec::new();
    for seals in [&forger as &dyn Fn(&RawPeer) -> Vec<Seal>, &silent] {
        let (mut rig, mut raw) = table_with_raw();
        until_raw_writes(&mut rig, &mut raw);
        rig.tick_n(10);
        let end = rig.host.journal_end();
        for _ in 0..2 {
            raw.collect();
            let message = unsigned(&raw, raw.end(), &[idle()], seals(&raw));
            raw.send_fast(&message);
            rig.tick_n(3);
            assert_eq!(rig.host.journal_end(), end);
        }
        rig.tick_n(10);
        raw.collect();
        assert!(!connected(&raw));
        rig.tick_n(120);
        assert!(rig.host.journal_end() > end);
        assert_eq!(*rig.clients[0].phase(), ClientPhase::Playing);
    }
}

#[test]
fn late_doubled_and_missing_reports_are_not_forgeries() {
    let (mut rig, mut raw) = table_with_raw();
    until_raw_writes(&mut rig, &mut raw);
    let written = raw.end();
    raw.write(idle());
    for _ in 0..30 {
        rig.tick();
        raw.collect();
    }
    let known = raw.journal[&written].clone();
    for _ in 0..20 {
        let doubled = unsigned(&raw, written, std::slice::from_ref(&known), Vec::new());
        let gap = unsigned(&raw, raw.end() + 500, &[idle()], Vec::new());
        let conflict = unsigned(&raw, written, &[fire()], Vec::new());
        for message in [doubled, gap, conflict] {
            raw.send_fast(&message);
        }
        rig.tick_n(2);
    }
    assert!(connected(&raw));
}

fn answer(raw: &mut RawPeer, rig: &mut Rig) -> Vec<Message> {
    rig.pump(300);
    raw.collect();
    std::mem::take(&mut raw.inbox)
}

#[test]
fn a_key_already_seated_or_broken_is_refused() {
    let mut rig = Rig::new(settings());
    let mut first = rig.join_raw();
    assert_eq!(rig.host.players().len(), 2);
    let taken = rig.host.players()[1].key;
    let host_key = rig.host.players()[0].key;
    let mut neutral = [0; 32];
    neutral[0] = 1;
    for key in [taken, host_key, neutral] {
        let mut other = rig.join_raw();
        other.inbox.clear();
        other.collect();
        other.inbox.clear();
        other.send(&Message::Hello {
            version: PROTOCOL_VERSION,
            name: "Double".to_string(),
            skin: [0; 5],
            key,
        });
        let players = rig.host.players().len();
        answer(&mut other, &mut rig);
        assert_eq!(rig.host.players().len(), players);
    }
    assert!(
        answer(&mut first, &mut rig)
            .iter()
            .all(|message| !matches!(message, Message::Reject(_)))
    );
    let mut stranger = rig.network.join();
    rig.pump(200);
    let hello = Message::Hello {
        version: PROTOCOL_VERSION,
        name: "Double".to_string(),
        skin: [0; 5],
        key: taken,
    };
    stranger.send(HOST, &encode(&hello));
    rig.pump(300);
    let mut events = Vec::new();
    stranger.poll(&mut events);
    assert!(events.iter().any(|event| matches!(
        event,
        TransportEvent::Message(_, bytes)
            if decode(bytes) == Ok(Message::Reject(RejectReason::BadVersion))
    )));
}

#[test]
fn everyone_reads_the_same_table_code() {
    let mut rig = Rig::new(settings());
    assert_eq!(rig.host.table_code(), None);
    rig.start_match(2);
    let code = rig.host.table_code().expect("code");
    assert_eq!(code.len(), 6);
    for client in &rig.clients {
        assert_eq!(client.table_code().as_ref(), Some(&code));
    }
}

#[test]
fn a_player_far_behind_catches_up_without_doubting_the_host() {
    let mut rig = Rig::new(GameSettings {
        turn_seconds: 3,
        ..settings()
    });
    rig.start_match(2);
    rig.muted.push(0);
    rig.tick_n(800);
    rig.muted.clear();
    rig.tick_n(900);
    rig.pump(1_000);
    for client in &rig.clients {
        assert_eq!(*client.phase(), ClientPhase::Playing);
        let game = client.game().unwrap();
        assert_eq!(game.tick(), rig.host.game().unwrap().tick());
        assert_eq!(game.checksum(), rig.host.game().unwrap().checksum());
    }
}

struct Shadow {
    game: Game,
    position: u64,
}

impl Shadow {
    fn new() -> Shadow {
        let settings = settings();
        let (world, buried) = generate_scene(&settings, usize::from(PLAYERS), SEED);
        let game =
            Game::new(settings, usize::from(PLAYERS), &world, SEED).with_buried_crates(buried);
        Shadow { game, position: 0 }
    }

    fn step(&mut self) -> Option<(u64, u64)> {
        self.game.step(&TickInput::default());
        self.position += 1;
        (self.game.tick() - 1)
            .is_multiple_of(CHECKSUM_INTERVAL)
            .then(|| (self.position, self.game.checksum()))
    }
}

const CHUNK: usize = 12;
const BOTH: [usize; 2] = [0, 1];

struct Game3 {
    liar: Liar,
    shadow: Shadow,
    relayed: [usize; 2],
    condemned_after: Option<u64>,
}

impl Game3 {
    fn new() -> Game3 {
        Game3 {
            liar: Liar::start(&[ONE, TWO]),
            shadow: Shadow::new(),
            relayed: [0; 2],
            condemned_after: None,
        }
    }

    fn run(&mut self, beats: u64, sum_for: impl Fn(usize, u64) -> u64) {
        for chunk in 0..beats / CHUNK as u64 {
            let checks: Vec<(u64, u64)> = (0..CHUNK).filter_map(|_| self.shadow.step()).collect();
            for seat in BOTH {
                self.liar.tell(seat, &vec![idle(); CHUNK], Vec::new());
                for &(at, sum) in &checks {
                    let vote = self.liar.host_vote(at, sum_for(seat, sum));
                    self.liar.cast(seat, vec![vote]);
                }
            }
            self.liar.pump(200);
            for seat in BOTH {
                let other = 1 - seat;
                let votes = self.liar.seats[seat].votes[self.relayed[seat]..].to_vec();
                self.relayed[seat] += votes.len();
                for vote in votes {
                    self.liar.cast(other, vec![vote]);
                }
            }
            if self.liar.seats[0].distrust().is_some() {
                self.condemned_after
                    .get_or_insert((chunk + 1) * CHUNK as u64);
            }
        }
    }

    fn playing(&self, seat: usize) -> bool {
        *self.liar.seats[seat].client.phase() == ClientPhase::Playing
    }

    fn rig_the_repair_of_the_first_seat(&mut self) {
        let mut rigged = Game::load(&self.shadow.game.save()).expect("state");
        rigged.forfeit(TWO);
        let seat = &self.liar.seats[0];
        let message = Message::Resync {
            epoch: 1,
            seq: self.shadow.position,
            writer: 0,
            seed: SEED,
            state: compress(&delta::describe(&rigged.save(), &[])),
            digest: seat.digest(seat.journal.len()),
        };
        self.liar.send(0, &message);
        self.liar.seats[0].epoch = 1;
        self.liar.pump(200);
        assert!(self.liar.seats[0].client.take_resynced());
    }
}

#[test]
fn an_honest_star_of_votes_condemns_nobody() {
    let mut table = Game3::new();
    table.run(600, |_, sum| sum);
    assert!(table.playing(0) && table.playing(1));
    for seat in BOTH {
        let votes = &table.liar.seats[seat].votes;
        assert!(votes.len() >= 8, "{}", votes.len());
        let host = test_key(HOST_KEY);
        assert!(votes.iter().any(|vote| {
            vote.echo
                .is_some_and(|echo| echo.holds(&host, &table.liar.seats[seat].table))
        }));
    }
}

#[test]
fn a_host_voting_another_sum_to_everyone_is_outvoted() {
    let mut table = Game3::new();
    table.run(300, |_, sum| sum ^ 1);
    for seat in BOTH {
        table.liar.assert_dropped(seat, Distrust::Outvoted);
    }
}

#[test]
fn a_host_voting_two_sums_is_caught_by_the_echo() {
    let mut table = Game3::new();
    table.run(300, |seat, sum| sum ^ seat as u64);
    table.liar.assert_dropped(0, Distrust::TwoFaced);
    table.liar.assert_dropped(1, Distrust::TwoFaced);
}

#[test]
fn a_rigged_repair_is_condemned_within_ten_seconds_of_play() {
    let mut table = Game3::new();
    table.run(132, |_, sum| sum);
    table.rig_the_repair_of_the_first_seat();
    table.run(720, |_, sum| sum);
    table.liar.assert_dropped(0, Distrust::Disputed);
    assert!(table.condemned_after.is_some_and(|beats| beats <= 600));
    assert!(table.playing(1));
}

#[test]
fn a_vote_with_a_false_signature_condemns_the_relay() {
    let mut table = Game3::new();
    let seat = &table.liar.seats[0];
    let forged = Vote::sign(&test_identity(HOST_KEY), &seat.table, TWO, 1, 7, None);
    table.liar.cast(0, vec![forged]);
    table.liar.pump(200);
    table.liar.assert_dropped(0, Distrust::Forged);
}

#[test]
fn a_false_echo_voids_the_vote_and_accuses_nobody() {
    let mut table = Game3::new();
    let digest = table.liar.seats[0].table;
    let lie = Vote::sign(&test_identity(TWO), &digest, 0, 1, 12345, None).as_echo();
    let framed = Vote::sign(&test_identity(TWO), &digest, TWO, 1, 12345, Some(lie));
    table.liar.cast(0, vec![framed]);
    table.run(300, |_, sum| sum);
    assert!(table.playing(0) && table.playing(1));
}

#[test]
fn one_lying_player_neither_condemns_the_host_nor_floods_it_with_repairs() {
    let (mut rig, mut raw) = table_with_raw();
    let mut ballots = 0;
    for tick in 0..1_200u64 {
        raw.collect();
        let at = raw.end();
        if tick % 8 == 0 && at > 0 {
            let lie = raw.vote(at, tick);
            raw.cast(vec![lie]);
            ballots += 1;
        } else {
            raw.follow();
        }
        rig.tick();
    }
    assert!(ballots > 100);
    let repairs = rig.host.repairs();
    assert!((1..=11).contains(&repairs), "{repairs}");
    assert!(connected(&raw));
    assert_eq!(*rig.clients[0].phase(), ClientPhase::Playing);
}

#[test]
fn a_client_whose_votes_are_forged_is_expelled() {
    let (mut rig, mut raw) = table_with_raw();
    rig.tick_n(5);
    for _ in 0..2 {
        raw.collect();
        let forged = Vote::sign(&test_identity(9), &raw.table, 2, raw.end(), 1, None);
        raw.cast(vec![forged]);
        rig.tick_n(10);
    }
    raw.collect();
    assert!(!connected(&raw));
}

#[test]
fn a_client_gone_astray_is_repaired_and_accuses_nobody() {
    let mut rig = Rig::new(settings());
    rig.start_match(2);
    rig.tick_n(200);
    rig.clients[0].corrupt_for_test();
    rig.tick_n(600);
    rig.pump(500);
    assert_eq!(rig.host.desynced_peers(), 1);
    for client in &rig.clients {
        assert_eq!(*client.phase(), ClientPhase::Playing);
        let game = client.game().unwrap();
        assert_eq!(game.checksum(), rig.host.game().unwrap().checksum());
    }
}

#[test]
fn a_match_with_a_time_pill_condemns_nobody() {
    let mut watch = Watch::start();
    watch.open_split();
    watch.end_action(TimeStage::Second);
    watch.end_action(TimeStage::Choice);
    watch.run(70);
    watch.press(Buttons::FIRE);
    watch.run(600);
    watch.assert_identical();
    assert_eq!(watch.rig.host.repairs(), 0);
    for client in &watch.rig.clients {
        assert_eq!(*client.phase(), ClientPhase::Playing);
    }
}
