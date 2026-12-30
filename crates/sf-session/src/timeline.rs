use crate::chain::{Digest, Seal, extend};
use crate::council::Vote;
use crate::identity::{Identity, PublicKey};
use crate::journal::{Beat, HOST_INDEX, Journal, Merge, Run, SEAL_BYTES};
use crate::link::Link;
use crate::pace::Pace;
use crate::protocol::{CHECKSUM_INTERVAL, MAX_CATCH_UP_TICKS, Report};
use sf_game::{Game, Phase, TickInput};
use sf_profile::{Name, Track};
use std::collections::VecDeque;

const MAX_PENDING_COMMANDS: usize = 32;
const FIRST_HEAD_START: u64 = 15;
const HEAD_START_MARGIN: u64 = 2;
const MAX_HEAD_START: u64 = 36;
const MAX_OVERTIME: u64 = 60;
const MAX_DELAY: u64 = 900;
const NOTICED_WAIT: u64 = 30;
const STALL_NS: u64 = 50_000_000;
const SEALS_PER_REPORT: usize = 2;
const SEALS_TAKEN: usize = 4;
const PENDING_SEALS: usize = 8;
const KEPT_SEALS: usize = 256;

struct Handover {
    end: u64,
    ticks: u64,
}

pub(crate) struct Timeline {
    game: Game,
    me: u8,
    journal: Journal,
    played: u64,
    conductor: u8,
    overtime: u64,
    delay: u64,
    departed: Vec<u8>,
    pace: Pace,
    input: TickInput,
    checks: Vec<(u64, u64)>,
    advanced: bool,
    idle: u64,
    stalled_since: Option<u64>,
    head_start: u64,
    handover: Option<Handover>,
    keys: Vec<PublicKey>,
    sealed: VecDeque<Seal>,
    pending: Vec<Seal>,
}

impl Timeline {
    pub(crate) fn new(
        game: Game,
        me: u8,
        journal: Journal,
        departed: Vec<u8>,
        keys: Vec<PublicKey>,
    ) -> Timeline {
        Timeline {
            game,
            me,
            played: journal.end(),
            conductor: journal.writer(),
            journal,
            keys,
            sealed: VecDeque::new(),
            pending: Vec::new(),
            overtime: 0,
            delay: 0,
            departed,
            pace: Pace::default(),
            input: TickInput::default(),
            checks: Vec::new(),
            advanced: false,
            idle: 0,
            stalled_since: None,
            head_start: FIRST_HEAD_START,
            handover: None,
        }
    }

    pub(crate) fn game(&self) -> &Game {
        &self.game
    }

    pub(crate) fn game_mut(&mut self) -> &mut Game {
        &mut self.game
    }

    pub(crate) fn base(&self) -> u64 {
        self.journal.base()
    }

    pub(crate) fn end(&self) -> u64 {
        self.journal.end()
    }

    pub(crate) fn writer(&self) -> u8 {
        self.journal.writer()
    }

    pub(crate) fn keys(&self) -> &[PublicKey] {
        &self.keys
    }

    pub(crate) fn digest(&self) -> Option<Digest> {
        self.journal.digest_at(self.played)
    }

    pub(crate) fn proven(&self) -> u64 {
        self.journal.proven()
    }

    pub(crate) fn is_unproven(&self) -> bool {
        self.end() > self.proven()
    }

    pub(crate) fn report(
        &self,
        link: &Link,
        votes: Vec<Vote>,
        seals: usize,
        now_ms: u64,
    ) -> Report {
        let runs = if link.is_quiet(now_ms) {
            self.sign_of_life(link.agreed())
        } else {
            let reserved = SEAL_BYTES * seals + votes.iter().map(Vote::room).sum::<usize>();
            self.journal.since(link.agreed(), reserved)
        };
        Report {
            epoch: link.epoch(),
            first: link.agreed(),
            played: self.played,
            runs,
            votes,
            seals: Vec::new(),
        }
    }

    fn sign_of_life(&self, from: u64) -> Vec<Run> {
        if self.me != HOST_INDEX {
            return Vec::new();
        }
        let mut run = self.journal.first_since(from);
        run.retain(|run| {
            (from..from + u64::from(run.count))
                .all(|at| self.journal.author(at) == Some(HOST_INDEX))
        });
        run
    }

    pub(crate) fn own_seal(&self, identity: &Identity, report: &Report) -> Option<Seal> {
        let count = report.runs.iter().map(|run| u64::from(run.count)).sum();
        let upto = self.journal.last_written_in(report.first, count)? + 1;
        let digest = self.journal.digest_at(upto)?;
        Some(Seal::sign(identity, self.me, upto, &digest))
    }

    pub(crate) fn seals_after(&self, floor: u64) -> Vec<Seal> {
        self.sealed
            .iter()
            .filter(|seal| seal.upto > floor)
            .take(SEALS_PER_REPORT)
            .copied()
            .collect()
    }

    pub(crate) fn forget_seals(&mut self, floor: u64) {
        let floor = floor.min(self.played);
        while self.sealed.front().is_some_and(|seal| seal.upto <= floor) {
            self.sealed.pop_front();
        }
    }

    pub(crate) fn admit(&mut self, seals: &[Seal], confirmed: u64) -> bool {
        let proven = self.proven();
        for seal in seals.iter().take(SEALS_TAKEN) {
            if seal.upto > proven && self.pending.iter().all(|held| held.upto != seal.upto) {
                self.pending.push(*seal);
            }
        }
        self.pending.sort_by_key(|seal| seal.upto);
        self.pending.truncate(PENDING_SEALS);
        while self
            .pending
            .first()
            .is_some_and(|seal| seal.upto <= confirmed)
        {
            let seal = self.pending.remove(0);
            if !self.journal.awaits(seal.author, seal.upto) {
                continue;
            }
            let digest = self.journal.digest_at(seal.upto);
            if !digest.is_some_and(|digest| self.is_sealed_by(&seal, &digest)) {
                return false;
            }
            self.journal.vouch(seal.author, seal.upto);
        }
        true
    }

    fn is_sealed_by(&self, seal: &Seal, digest: &Digest) -> bool {
        self.keys
            .get(usize::from(seal.author))
            .is_some_and(|key| seal.holds(key, digest))
    }

    pub(crate) fn played(&self) -> u64 {
        self.played
    }

    pub(crate) fn conductor(&self) -> u8 {
        self.conductor
    }

    pub(crate) fn ready(&self) -> u64 {
        self.proven() - self.played
    }

    pub(crate) fn idle(&self) -> u64 {
        self.idle
    }

    pub(crate) fn is_over(&self) -> bool {
        self.game.phase() == Phase::MatchOver
    }

    pub(crate) fn leads(&self) -> bool {
        self.writer() == self.me && self.played == self.end() && !self.is_over()
    }

    pub(crate) fn controls(&self) -> bool {
        self.game.active_player() == Some(self.me)
            && self.writer() == self.me
            && self.conductor == self.me
    }

    pub(crate) fn is_worn_out(&self) -> bool {
        self.delay > MAX_DELAY
    }

    pub(crate) fn overstays(&self) -> bool {
        let dawdles = self.conductor != HOST_INDEX && self.is_worn_out();
        (dawdles || self.overtime > MAX_OVERTIME) && self.writer() == self.conductor
    }

    pub(crate) fn waiting_for(&self) -> Option<u8> {
        let awaited = if self.writer() == self.me {
            HOST_INDEX
        } else {
            self.writer()
        };
        (self.idle >= NOTICED_WAIT && !self.is_over()).then_some(awaited)
    }

    pub(crate) fn wanted_writer(&self) -> u8 {
        self.game.active_player().unwrap_or(HOST_INDEX)
    }

    pub(crate) fn set_input(&mut self, input: TickInput) {
        self.input.buttons = input.buttons;
        self.input.commands.extend(input.commands);
        self.input.commands.truncate(MAX_PENDING_COMMANDS);
    }

    pub(crate) fn mark_departed(&mut self, player: u8) {
        if !self.departed.contains(&player) {
            self.departed.push(player);
        }
    }

    pub(crate) fn take_checks(&mut self) -> Vec<(u64, u64)> {
        std::mem::take(&mut self.checks)
    }

    pub(crate) fn merge(&mut self, first: u64, runs: &[Run]) -> Merge {
        self.journal.merge(first, runs, |_, _| true)
    }

    pub(crate) fn merge_from(
        &mut self,
        author: u8,
        first: u64,
        runs: &[Run],
        seal: Option<&Seal>,
    ) -> Option<Merge> {
        let departed = &self.departed;
        let vetted = self.journal.fresh(first, runs, |writer, beat| {
            writer == author
                && match beat {
                    Beat::Step(input) => input.commands.len() <= MAX_PENDING_COMMANDS,
                    Beat::Forfeit(player) => departed.contains(player),
                    Beat::Lead(_) => true,
                }
        });
        let fresh = match vetted {
            Ok(fresh) => fresh,
            Err(refusal) => return Some(refusal),
        };
        if !fresh.is_empty() {
            let upto = self.end() + fresh.len() as u64;
            let digest = fresh
                .iter()
                .fold(self.journal.head(), |digest, beat| extend(&digest, beat));
            let seal = *seal.filter(|seal| {
                seal.author == author && seal.upto == upto && self.is_sealed_by(seal, &digest)
            })?;
            for beat in fresh {
                self.journal.accept(beat);
            }
            self.keep_seal(seal);
        }
        let carried: u64 = runs.iter().map(|run| u64::from(run.count)).sum();
        Some(Merge::Agreed((first + carried).min(self.end())))
    }

    fn keep_seal(&mut self, seal: Seal) {
        let extends = self.sealed.back().is_some_and(|last| {
            last.author == seal.author
                && self
                    .journal
                    .extends_section(seal.author, last.upto, seal.upto)
        });
        if extends {
            self.sealed.pop_back();
        }
        self.sealed.push_back(seal);
        if self.sealed.len() > KEPT_SEALS {
            self.sealed.pop_front();
        }
    }

    pub(crate) fn forget_before(&mut self, to: u64) {
        self.journal.forget_before(to.min(self.played));
    }

    pub(crate) fn count_tick(&mut self) {
        self.delay += 1;
        if std::mem::take(&mut self.advanced) {
            self.idle = 0;
            self.close_stall();
        } else {
            self.idle += 1;
            self.stalled_since = self.stalled_since.or_else(sf_profile::now);
        }
        if let Some(handover) = &mut self.handover {
            handover.ticks += 1;
            if self.journal.end() > handover.end {
                self.head_start = (handover.ticks + HEAD_START_MARGIN).min(MAX_HEAD_START);
                self.handover = None;
            }
        }
    }

    fn close_stall(&mut self) {
        if let Some(since) = self.stalled_since.take()
            && let Some(now) = sf_profile::now()
            && now.saturating_sub(since) > STALL_NS
        {
            sf_profile::interval(Track::NETWORK, Name::Stall, since, now);
        }
    }

    pub(crate) fn play(&mut self) {
        let ready = self.ready();
        let _catching_up = (ready > 0).then(|| {
            let span = sf_profile::span(Name::CatchUp);
            sf_profile::counter(Name::Buffered, u32::try_from(ready).unwrap_or(u32::MAX));
            span
        });
        let steps = if self.writer() == self.me {
            ready.min(u64::from(MAX_CATCH_UP_TICKS))
        } else {
            self.pace.steps(ready)
        };
        for _ in 0..steps {
            self.play_step();
        }
    }

    pub(crate) fn seize(&mut self) {
        self.handover = None;
        self.journal.write(Beat::Lead(self.me));
    }

    pub(crate) fn hand_over(&mut self, to: u8) {
        for _ in 0..self.head_start {
            self.journal.write(Beat::Step(TickInput::default()));
        }
        self.journal.write(Beat::Lead(to));
        self.handover = Some(Handover {
            end: self.journal.end(),
            ticks: 0,
        });
        self.play_step();
    }

    pub(crate) fn write_step(&mut self) {
        for player in self.departed.clone() {
            if self.has_standing_units(player) {
                self.journal.write(Beat::Forfeit(player));
            }
        }
        let commands = std::mem::take(&mut self.input.commands);
        let input = if self.is_my_turn() {
            TickInput {
                buttons: self.input.buttons,
                commands,
            }
        } else {
            TickInput::default()
        };
        self.journal.write(Beat::Step(input));
        self.play_step();
    }

    fn is_my_turn(&self) -> bool {
        self.game.active_player() == Some(self.me)
    }

    fn has_standing_units(&self, player: u8) -> bool {
        self.game
            .units()
            .iter()
            .any(|unit| unit.alive && unit.player == player)
    }

    fn play_step(&mut self) {
        while self.played < self.journal.proven()
            && let Some(beat) = self.journal.beat(self.played).cloned()
        {
            self.played += 1;
            match beat {
                Beat::Forfeit(player) => self.game.forfeit(player),
                Beat::Lead(player) => {
                    if player != self.conductor {
                        self.overtime = 0;
                    }
                    self.conductor = player;
                    self.pace = Pace::default();
                }
                Beat::Step(input) => return self.step(&input),
            }
        }
    }

    fn step(&mut self, input: &TickInput) {
        let active = self.game.active_player();
        if active == Some(self.conductor) {
            self.game.step(input);
        } else {
            self.game.step(&TickInput::default());
        }
        self.advanced = true;
        self.delay = if self.game.active_player() == active {
            self.delay.saturating_sub(1)
        } else {
            0
        };
        let relieved = self.conductor == HOST_INDEX || self.conductor == self.wanted_writer();
        self.overtime = if relieved { 0 } else { self.overtime + 1 };
        if !self.is_my_turn() {
            self.input.commands.clear();
        }
        let tick = self.game.tick() - 1;
        if tick.is_multiple_of(CHECKSUM_INTERVAL) {
            self.checks.push((self.played, self.game.checksum()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_game::mapgen::generate_scene;
    use sf_game::{Buttons, Command, GameSettings, MapSize, TerrainMode};

    fn new_game() -> Game {
        let settings = GameSettings {
            map_size: MapSize::Small,
            terrain: TerrainMode::Generated,
            ..GameSettings::default()
        };
        let (world, buried) = generate_scene(&settings, 2, 7);
        Game::new(settings, 2, &world, 7).with_buried_crates(buried)
    }

    fn player_one() -> Identity {
        Identity::from_seed([1; 32])
    }

    fn host_timeline(writer: u8) -> Timeline {
        let keys = vec![Identity::from_seed([0; 32]).public(), player_one().public()];
        let journal = Journal::new(0, writer, [0; 32]);
        Timeline::new(new_game(), HOST_INDEX, journal, Vec::new(), keys)
    }

    fn sealed(timeline: &mut Timeline, first: u64, runs: &[Run]) -> Option<Merge> {
        let beats: Vec<Beat> = runs
            .iter()
            .flat_map(|run| std::iter::repeat_n(run.beat.clone(), usize::from(run.count)))
            .collect();
        let upto = first + beats.len() as u64;
        let digest = beats.iter().fold(timeline.journal.head(), |digest, beat| {
            extend(&digest, beat)
        });
        let seal = Seal::sign(&player_one(), 1, upto, &digest);
        timeline.merge_from(1, first, runs, Some(&seal))
    }

    fn run(count: u8, beat: Beat) -> Run {
        Run { count, beat }
    }

    #[test]
    fn steps_written_out_of_turn_carry_no_input() {
        let mut timeline = host_timeline(1);
        let hostile = Beat::Step(TickInput {
            buttons: Buttons::all(),
            commands: vec![Command::SkipTurn, Command::SetFuse(5)],
        });
        assert_eq!(
            sealed(&mut timeline, 0, &[run(30, hostile)]),
            Some(Merge::Agreed(30))
        );
        let mut quiet = new_game();
        for _ in 0..30 {
            assert_eq!(quiet.active_player(), None);
            quiet.step(&TickInput::default());
        }
        while timeline.ready() > 0 {
            timeline.play();
        }
        assert_eq!(timeline.game().tick(), quiet.tick());
        assert_eq!(timeline.game().checksum(), quiet.checksum());
    }

    #[test]
    fn the_head_start_follows_the_last_handover() {
        let mut timeline = host_timeline(HOST_INDEX);
        timeline.hand_over(1);
        assert_handed_over(&timeline, 0, 15);
        for _ in 0..9 {
            timeline.count_tick();
        }
        let step = run(1, Beat::Step(TickInput::default()));
        assert_eq!(sealed(&mut timeline, 16, &[step]), Some(Merge::Agreed(17)));
        timeline.count_tick();
        timeline.seize();
        let before = timeline.end();
        timeline.hand_over(1);
        assert_handed_over(&timeline, before, 12);
    }

    fn assert_handed_over(timeline: &Timeline, from: u64, steps: u64) {
        assert_eq!(timeline.end(), from + steps + 1);
        for at in from..from + steps {
            assert_eq!(
                timeline.journal.beat(at),
                Some(&Beat::Step(TickInput::default())),
                "beat {at}"
            );
        }
        assert_eq!(timeline.journal.beat(from + steps), Some(&Beat::Lead(1)));
    }

    #[test]
    fn an_author_may_not_forfeit_a_present_player() {
        let mut timeline = host_timeline(1);
        let forfeit = [run(1, Beat::Forfeit(HOST_INDEX))];
        assert_eq!(sealed(&mut timeline, 0, &forfeit), Some(Merge::Conflict(0)));
        timeline.mark_departed(HOST_INDEX);
        assert_eq!(sealed(&mut timeline, 0, &forfeit), Some(Merge::Agreed(1)));
    }

    #[test]
    fn new_beats_need_the_seal_of_their_author_at_their_end() {
        let mut timeline = host_timeline(1);
        let runs = [run(3, Beat::Step(TickInput::default()))];
        assert_eq!(timeline.merge_from(1, 0, &runs, None), None);
        let digest = (0..3).fold([0; 32], |digest, _| extend(&digest, &runs[0].beat));
        let forged = Seal::sign(&Identity::from_seed([2; 32]), 1, 3, &digest);
        let short = Seal::sign(&player_one(), 1, 2, &digest);
        let another = Seal::sign(&player_one(), 0, 3, &digest);
        for seal in [forged, short, another] {
            assert_eq!(timeline.merge_from(1, 0, &runs, Some(&seal)), None);
        }
        assert_eq!(timeline.end(), 0);
        assert_eq!(sealed(&mut timeline, 0, &runs), Some(Merge::Agreed(3)));
        assert_eq!(
            timeline.merge_from(1, 0, &runs, None),
            Some(Merge::Agreed(3))
        );
        assert_eq!(timeline.merge_from(1, 4, &runs, None), Some(Merge::Gap));
        assert_eq!(timeline.seals_after(0).len(), 1);
        assert!(timeline.seals_after(3).is_empty());
    }
}
