use crate::support::Rig;
use sf_core::{IVec2, Rng};
use sf_game::{Buttons, Command, Game, GameSettings, MapSize, TerrainMode, TickInput};
use sf_net::LinkProfile;
use sf_session::{ClientPhase, HostPhase};
use std::thread;

const MATCHES: u64 = 24;
const THREADS: u64 = 4;
const PLAYED_STEPS: u32 = 1_875;
const STEP_MS: u64 = 16;
const TROUBLE_ODDS: u32 = 1_500;
const WAIT_LIMIT_MS: u64 = 2_500;
const CALM_LIMIT_MS: u64 = 15_000;
const QUICK_CALM_MS: u64 = 5_000;
const SLOW_MATCHES_ALLOWED: usize = 1;

#[derive(Default)]
struct Seat {
    link: LinkProfile,
    hidden_until: u64,
    cut_until: u64,
    gone: bool,
    held: Buttons,
}

#[derive(Debug, Default)]
struct Outcome {
    takeovers: u32,
    repairs: u32,
    departures: u32,
    longest_wait_ms: u64,
    calm_ms: u64,
}

fn pick(dice: &mut Rng, count: i32) -> i32 {
    dice.range_i32(0, count - 1)
}

fn any_link(dice: &mut Rng) -> LinkProfile {
    LinkProfile {
        burst: if dice.chance(1, 3) { 5.0 } else { 0.0 },
        reorder: if dice.chance(1, 2) { 0.05 } else { 0.0 },
        duplicate: if dice.chance(1, 2) { 0.05 } else { 0.0 },
        ..LinkProfile::new(
            f64::from(pick(dice, 200)),
            f64::from(pick(dice, 40)),
            f64::from(pick(dice, 8)) / 100.0,
        )
    }
}

struct RoughMatch {
    rig: Rig,
    dice: Rng,
    seats: Vec<Seat>,
    outcome: Outcome,
    host_moved: (u64, u64),
}

impl RoughMatch {
    fn start(seed: u64) -> RoughMatch {
        let mut dice = Rng::new(seed);
        let clients = 1 + pick(&mut dice, 3) as usize;
        let settings = GameSettings {
            map_size: MapSize::Small,
            terrain: TerrainMode::Generated,
            max_players: 4,
            units_per_player: 1 + pick(&mut dice, 4) as u8,
            ..GameSettings::default()
        };
        let mut rig = Rig::seeded(settings, seed);
        rig.start_match(clients);
        let seats = (0..=clients)
            .map(|_| Seat {
                link: any_link(&mut dice),
                ..Seat::default()
            })
            .collect();
        let host_moved = (0, rig.now);
        RoughMatch {
            rig,
            dice,
            seats,
            outcome: Outcome::default(),
            host_moved,
        }
    }

    fn any_input(&mut self, peer: usize) -> TickInput {
        let dice = &mut self.dice;
        let held = &mut self.seats[peer].held;
        if dice.chance(1, 12) {
            *held = Buttons::from_bits_truncate(dice.next_u32() as u16);
        }
        let mut commands = Vec::new();
        if dice.chance(1, 20) {
            commands.push(Command::SetTarget(IVec2 {
                x: pick(dice, 300),
                y: pick(dice, 150),
            }));
        }
        if dice.chance(1, 400) {
            commands.push(Command::SkipTurn);
        }
        TickInput {
            buttons: *held,
            commands,
        }
    }

    fn trouble(&mut self, peer: usize) {
        if self.seats[peer].gone || !self.dice.chance(1, TROUBLE_ODDS) {
            return;
        }
        let until = self.rig.now + 200 + pick(&mut self.dice, 6_000) as u64;
        match pick(&mut self.dice, 8) {
            0..=3 => self.seats[peer].hidden_until = until,
            4..=6 if peer > 0 => self.seats[peer].cut_until = until,
            7 if peer > 0 && self.dice.chance(1, 3) => self.depart(peer),
            _ => {}
        }
    }

    fn depart(&mut self, peer: usize) {
        self.seats[peer].gone = true;
        self.outcome.departures += 1;
        if self.dice.chance(1, 2) {
            self.rig.clients[peer - 1].leave();
        } else {
            self.rig.network.sever(peer as u16);
        }
    }

    fn step(&mut self, playing: bool) {
        self.rig.now += STEP_MS;
        self.rig.network.advance(STEP_MS as u32);
        let now = self.rig.now;
        for peer in 0..self.seats.len() {
            let Seat {
                link,
                hidden_until,
                cut_until,
                gone,
                ..
            } = self.seats[peer];
            if peer > 0 {
                let link = if now < cut_until { link.cut() } else { link };
                self.rig.network.set_link(peer as u16, link);
            }
            if gone || now < hidden_until {
                continue;
            }
            let input = playing.then(|| self.any_input(peer));
            self.advance(peer, input);
        }
    }

    fn advance(&mut self, peer: usize, input: Option<TickInput>) {
        let now = self.rig.now;
        if peer == 0 {
            let host = &mut self.rig.host;
            host.update(now);
            if input.is_some() || host.frames_behind() > 0 {
                host.set_local_input(input.unwrap_or_default());
                host.tick();
            }
        } else {
            let client = &mut self.rig.clients[peer - 1];
            client.update(now);
            if input.is_some() || client.frames_behind() > 0 {
                client.set_local_input(input.unwrap_or_default());
                client.tick();
            }
        }
    }

    fn time_the_host(&mut self) {
        let now = self.rig.now;
        let tick = self.rig.game_of(0).tick();
        if tick != self.host_moved.0 || now < self.seats[0].hidden_until {
            self.host_moved = (tick, now);
        }
        let waited = now - self.host_moved.1;
        self.outcome.longest_wait_ms = self.outcome.longest_wait_ms.max(waited);
    }

    fn everyone_agrees(&self) -> bool {
        if self.seats[1..].iter().all(|seat| seat.gone) {
            return true;
        }
        let state = |game: &Game| (game.tick(), game.checksum());
        let expected = state(self.rig.game_of(0));
        self.rig.host.frames_behind() == 0
            && (1..self.seats.len())
                .filter(|&peer| !self.seats[peer].gone)
                .all(|peer| state(self.rig.game_of(peer)) == expected)
    }

    fn play(mut self, seed: u64) -> Outcome {
        for _ in 0..PLAYED_STEPS {
            if *self.rig.host.phase() == HostPhase::Over {
                break;
            }
            for peer in 0..self.seats.len() {
                self.trouble(peer);
            }
            self.step(true);
            self.time_the_host();
        }
        for seat in &mut self.seats {
            seat.hidden_until = 0;
            seat.cut_until = 0;
        }
        let calm_from = self.rig.now;
        while self.outcome.calm_ms < 1_000 || !self.everyone_agrees() {
            self.step(false);
            self.outcome.calm_ms = self.rig.now - calm_from;
            assert!(
                self.outcome.calm_ms <= CALM_LIMIT_MS,
                "match {seed}: no agreement"
            );
        }
        for (client, seat) in self.rig.clients.iter().zip(&self.seats[1..]) {
            let playing = matches!(client.phase(), ClientPhase::Playing | ClientPhase::Over);
            assert!(seat.gone || playing, "match {seed}: {:?}", client.phase());
        }
        assert_eq!(self.rig.host.desynced_peers(), 0, "match {seed}");
        assert!(
            self.outcome.longest_wait_ms <= WAIT_LIMIT_MS,
            "match {seed}: the host waited {} ms",
            self.outcome.longest_wait_ms
        );
        Outcome {
            takeovers: self.rig.host.takeovers(),
            repairs: self.rig.host.repairs(),
            ..self.outcome
        }
    }
}

#[test]
fn rough_matches_end_in_agreement() {
    let runs: Vec<_> = (0..THREADS)
        .map(|part| {
            thread::spawn(move || {
                (1..=MATCHES)
                    .filter(|seed| seed % THREADS == part)
                    .map(|seed| RoughMatch::start(seed).play(seed))
                    .collect::<Vec<Outcome>>()
            })
        })
        .collect();
    let outcomes: Vec<Outcome> = runs
        .into_iter()
        .flat_map(|run| run.join().expect("rough matches"))
        .collect();
    let total = |count: fn(&Outcome) -> u32| outcomes.iter().map(count).sum::<u32>();
    assert!(total(|outcome| outcome.takeovers) > 0, "{outcomes:?}");
    assert!(total(|outcome| outcome.repairs) > 0, "{outcomes:?}");
    assert!(total(|outcome| outcome.departures) > 0, "{outcomes:?}");
    let slow = outcomes
        .iter()
        .filter(|outcome| outcome.calm_ms > QUICK_CALM_MS)
        .count();
    assert!(slow <= SLOW_MATCHES_ALLOWED, "{outcomes:?}");
}
