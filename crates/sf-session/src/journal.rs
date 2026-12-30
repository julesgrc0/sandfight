use crate::chain::{Digest, extend};
use serde::{Deserialize, Serialize};
use sf_game::TickInput;
use std::collections::VecDeque;

pub(crate) const HOST_INDEX: u8 = 0;
const PACKET_ROOM: usize = 1_000;
const RUN_BYTES: usize = 8;
const COMMAND_BYTES: usize = 11;
const MAX_HELD_BEATS: usize = 4_096;
pub(crate) const SEAL_BYTES: usize = 80;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Beat {
    Step(TickInput),
    Forfeit(u8),
    Lead(u8),
}

impl Beat {
    fn wire_size(&self) -> usize {
        match self {
            Beat::Step(input) => RUN_BYTES + COMMAND_BYTES * input.commands.len(),
            Beat::Forfeit(_) | Beat::Lead(_) => RUN_BYTES,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    pub count: u8,
    pub beat: Beat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Merge {
    Agreed(u64),
    Conflict(u64),
    Gap,
}

struct Entry {
    beat: Beat,
    digest: Digest,
    author: u8,
    local: bool,
    proven: bool,
}

pub(crate) struct Journal {
    base: u64,
    base_digest: Digest,
    entries: VecDeque<Entry>,
    writer: u8,
    proven: u64,
}

impl Journal {
    pub(crate) fn new(start: u64, writer: u8, digest: Digest) -> Journal {
        Journal {
            base: start,
            base_digest: digest,
            entries: VecDeque::new(),
            writer,
            proven: start,
        }
    }

    pub(crate) fn base(&self) -> u64 {
        self.base
    }

    pub(crate) fn end(&self) -> u64 {
        self.base + self.entries.len() as u64
    }

    pub(crate) fn proven(&self) -> u64 {
        self.proven
    }

    pub(crate) fn writer(&self) -> u8 {
        self.writer
    }

    fn entry(&self, at: u64) -> Option<&Entry> {
        self.entries
            .get(usize::try_from(at.checked_sub(self.base)?).ok()?)
    }

    pub(crate) fn beat(&self, at: u64) -> Option<&Beat> {
        self.entry(at).map(|entry| &entry.beat)
    }

    pub(crate) fn author(&self, at: u64) -> Option<u8> {
        self.entry(at).map(|entry| entry.author)
    }

    pub(crate) fn head(&self) -> Digest {
        self.entries
            .back()
            .map_or(self.base_digest, |entry| entry.digest)
    }

    pub(crate) fn digest_at(&self, at: u64) -> Option<Digest> {
        if at == self.base {
            return Some(self.base_digest);
        }
        self.entry(at.checked_sub(1)?).map(|entry| entry.digest)
    }

    pub(crate) fn write(&mut self, beat: Beat) {
        self.push(beat, true, true);
    }

    pub(crate) fn accept(&mut self, beat: Beat) {
        self.push(beat, false, true);
    }

    fn relay(&mut self, beat: Beat) {
        let of_the_host = self.writer == HOST_INDEX || beat == Beat::Lead(HOST_INDEX);
        self.push(beat, false, of_the_host);
    }

    fn push(&mut self, beat: Beat, local: bool, proven: bool) {
        let entry = Entry {
            digest: extend(&self.head(), &beat),
            author: self.writer,
            local,
            proven,
            beat,
        };
        if let Beat::Lead(player) = entry.beat {
            self.writer = player;
        }
        self.entries.push_back(entry);
        self.advance_proof();
    }

    fn advance_proof(&mut self) {
        while self.entry(self.proven).is_some_and(|entry| entry.proven) {
            self.proven += 1;
        }
    }

    fn unproven_run_of(&self, author: u8, upto: u64) -> u64 {
        let mut start = upto;
        while start > self.proven && self.author(start - 1) == Some(author) {
            start -= 1;
        }
        start
    }

    pub(crate) fn awaits(&self, author: u8, upto: u64) -> bool {
        upto <= self.end()
            && (self.unproven_run_of(author, upto)..upto)
                .any(|at| self.entry(at).is_some_and(|entry| !entry.proven))
    }

    pub(crate) fn vouch(&mut self, author: u8, upto: u64) {
        for at in self.unproven_run_of(author, upto)..upto.min(self.end()) {
            self.entries[(at - self.base) as usize].proven = true;
        }
        self.advance_proof();
    }

    pub(crate) fn extends_section(&self, author: u8, from: u64, upto: u64) -> bool {
        from >= self.base
            && (from..upto).all(|at| {
                self.entry(at).is_some_and(|entry| {
                    entry.author == author && entry.beat != Beat::Lead(HOST_INDEX)
                })
            })
    }

    pub(crate) fn last_written_in(&self, from: u64, count: u64) -> Option<u64> {
        (from..from.saturating_add(count).min(self.end()))
            .rev()
            .find(|&at| self.entry(at).is_some_and(|entry| entry.local))
    }

    pub(crate) fn merge(
        &mut self,
        first: u64,
        runs: &[Run],
        allowed: impl Fn(u8, &Beat) -> bool,
    ) -> Merge {
        if first > self.end() {
            return Merge::Gap;
        }
        let mut at = first;
        for run in runs {
            for _ in 0..run.count {
                if at == self.end() {
                    if self.entries.len() >= MAX_HELD_BEATS {
                        return Merge::Agreed(at);
                    }
                    if !allowed(self.writer, &run.beat) {
                        return Merge::Conflict(at);
                    }
                    self.relay(run.beat.clone());
                } else if self.beat(at).is_some_and(|known| *known != run.beat) {
                    return Merge::Conflict(at);
                }
                at += 1;
            }
        }
        Merge::Agreed(at)
    }

    pub(crate) fn fresh(
        &self,
        first: u64,
        runs: &[Run],
        allowed: impl Fn(u8, &Beat) -> bool,
    ) -> Result<Vec<Beat>, Merge> {
        if first > self.end() {
            return Err(Merge::Gap);
        }
        let mut at = first;
        let mut writer = self.writer;
        let mut fresh = Vec::new();
        for run in runs {
            for _ in 0..run.count {
                if at >= self.end() {
                    if self.entries.len() + fresh.len() >= MAX_HELD_BEATS {
                        return Ok(Vec::new());
                    }
                    if !allowed(writer, &run.beat) {
                        return Err(Merge::Conflict(at));
                    }
                    if let Beat::Lead(player) = run.beat {
                        writer = player;
                    }
                    fresh.push(run.beat.clone());
                } else if self.beat(at).is_some_and(|known| *known != run.beat) {
                    return Err(Merge::Conflict(at));
                }
                at += 1;
            }
        }
        Ok(fresh)
    }

    pub(crate) fn since(&self, from: u64, reserved: usize) -> Vec<Run> {
        self.runs(from, PACKET_ROOM.saturating_sub(reserved))
    }

    pub(crate) fn first_since(&self, from: u64) -> Vec<Run> {
        self.runs(from, 0)
    }

    fn runs(&self, from: u64, mut room: usize) -> Vec<Run> {
        let mut runs: Vec<Run> = Vec::new();
        for beat in self
            .entries
            .iter()
            .skip(from.saturating_sub(self.base) as usize)
            .map(|entry| &entry.beat)
        {
            if let Some(last) = runs.last_mut()
                && last.beat == *beat
                && last.count < u8::MAX
            {
                last.count += 1;
                continue;
            }
            let size = beat.wire_size();
            if size > room && !runs.is_empty() {
                break;
            }
            room = room.saturating_sub(size);
            runs.push(Run {
                count: 1,
                beat: beat.clone(),
            });
        }
        runs
    }

    pub(crate) fn forget_before(&mut self, to: u64) {
        let forgotten = to.min(self.end()).saturating_sub(self.base);
        if let Some(entry) = self.entries.drain(..forgotten as usize).next_back() {
            self.base_digest = entry.digest;
        }
        self.base += forgotten;
        self.proven = self.proven.max(self.base);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chain::Seal;
    use crate::council::Vote;
    use crate::identity::Identity;
    use crate::protocol::{Message, Report, encode};
    use sf_core::IVec2;
    use sf_game::{Buttons, Command, WeaponKind};

    fn idle() -> Beat {
        Beat::Step(TickInput::default())
    }

    fn held(buttons: Buttons) -> Beat {
        Beat::Step(TickInput {
            buttons,
            commands: Vec::new(),
        })
    }

    fn anyone(_: u8, _: &Beat) -> bool {
        true
    }

    fn written(beats: impl IntoIterator<Item = Beat>) -> Journal {
        let mut journal = Journal::new(0, HOST_INDEX, [0; 32]);
        for beat in beats {
            journal.write(beat);
        }
        journal
    }

    fn run(count: u8, beat: Beat) -> Run {
        Run { count, beat }
    }

    fn alternating(at: u64) -> Buttons {
        if at.is_multiple_of(2) {
            Buttons::empty()
        } else {
            Buttons::LEFT
        }
    }

    #[test]
    fn equal_beats_are_sent_as_runs() {
        let mut journal = written((0..300).map(|_| idle()));
        journal.write(held(Buttons::LEFT));
        let counts: Vec<u8> = journal.since(0, 0).iter().map(|run| run.count).collect();
        assert_eq!(counts, [255, 45, 1]);
        assert_eq!(
            journal.since(290, 0),
            [run(10, idle()), run(1, held(Buttons::LEFT))]
        );
        assert!(journal.since(301, 0).is_empty());
    }

    #[test]
    fn every_beat_fits_its_announced_size() {
        let commands = [
            Command::SelectWeapon(WeaponKind::FragGrenade),
            Command::SetFuse(255),
            Command::SetTarget(IVec2 {
                x: i32::MIN,
                y: i32::MIN,
            }),
            Command::SkipTurn,
        ];
        let mut beats = vec![Beat::Forfeit(255), Beat::Lead(255), held(Buttons::all())];
        beats.extend(commands.map(|command| {
            Beat::Step(TickInput {
                buttons: Buttons::all(),
                commands: vec![command],
            })
        }));
        for beat in beats {
            let announced = beat.wire_size();
            let bytes = postcard::to_allocvec(&run(255, beat.clone())).unwrap();
            assert!(bytes.len() <= announced, "{beat:?} takes {}", bytes.len());
        }
    }

    fn heaviest_journals() -> [Journal; 2] {
        let target = Command::SetTarget(IVec2 {
            x: i32::MIN,
            y: i32::MIN,
        });
        let crowded = written((0..200).map(|at| {
            Beat::Step(TickInput {
                buttons: alternating(at),
                commands: vec![target.clone(); 32],
            })
        }));
        let restless = written((0..1_000).map(|at| held(alternating(at))));
        [crowded, restless]
    }

    #[test]
    fn a_packet_stays_within_its_room() {
        for journal in heaviest_journals() {
            let runs = journal.since(0, 0);
            assert!(!runs.is_empty());
            let bytes = postcard::to_allocvec(&runs).unwrap();
            assert!(bytes.len() <= PACKET_ROOM + 2, "{} bytes", bytes.len());
        }
    }

    #[test]
    fn a_full_report_fits_in_one_datagram() {
        let runs = heaviest_journals()
            .iter()
            .map(|journal| journal.since(0, 2 * SEAL_BYTES + 86 + 170))
            .max_by_key(|runs| postcard::to_allocvec(runs).unwrap().len())
            .unwrap();
        let identity = Identity::from_seed([1; 32]);
        let seal = Seal::sign(&identity, 7, u64::MAX, &[0; 32]);
        assert!(postcard::to_allocvec(&seal).unwrap().len() <= SEAL_BYTES);
        let echo = Vote::sign(&identity, &[0; 32], 0, u64::MAX, u64::MAX, None).as_echo();
        let bytes = encode(&Message::Report(Report {
            epoch: u32::MAX,
            first: u64::MAX - 1,
            played: u64::MAX - 1,
            runs,
            votes: vec![
                Vote::sign(&identity, &[0; 32], 0, u64::MAX, u64::MAX, None),
                Vote::sign(&identity, &[0; 32], 7, u64::MAX, u64::MAX, Some(echo)),
            ],
            seals: vec![seal; 2],
        }));
        assert!(bytes.len() <= 1_163, "{} bytes", bytes.len());
    }

    #[test]
    fn a_sign_of_life_carries_a_single_run() {
        let crowded = |commands: usize| {
            Beat::Step(TickInput {
                buttons: Buttons::all(),
                commands: vec![Command::SkipTurn; commands],
            })
        };
        let restless = || (0..100).map(|at| held(alternating(at)));
        let journal = written([crowded(32)].into_iter().chain(restless()));
        assert_eq!(journal.first_since(0), [run(1, crowded(32))]);
        let runs = journal.since(0, 0);
        assert!(runs.len() > 1);
        let bytes = postcard::to_allocvec(&runs).unwrap();
        assert!(bytes.len() <= PACKET_ROOM, "{} bytes", bytes.len());
        let oversized = written([crowded(100)].into_iter().chain(restless()));
        assert_eq!(oversized.since(0, 0), [run(1, crowded(100))]);
        assert_eq!(oversized.first_since(0), [run(1, crowded(100))]);
    }

    #[test]
    fn merging_skips_the_known_part_and_adds_the_rest() {
        let mut source = written((0..10).map(|at| held(alternating(at))));
        let mut copy = Journal::new(0, HOST_INDEX, [0; 32]);
        for _ in 0..2 {
            assert_eq!(
                copy.merge(0, &source.since(0, 0), anyone),
                Merge::Agreed(10)
            );
            assert_eq!(copy.end(), 10);
        }
        for at in 10..15 {
            source.write(held(alternating(at)));
        }
        assert_eq!(
            copy.merge(5, &source.since(5, 0), anyone),
            Merge::Agreed(15)
        );
        assert_eq!(copy.end(), 15);
        for at in 0..15 {
            assert_eq!(copy.beat(at), source.beat(at), "beat {at}");
        }
    }

    #[test]
    fn a_missing_part_is_a_gap() {
        let mut journal = Journal::new(0, HOST_INDEX, [0; 32]);
        assert_eq!(journal.merge(3, &[run(2, idle())], anyone), Merge::Gap);
        assert_eq!(journal.end(), 0);
    }

    #[test]
    fn a_conflict_names_the_first_different_beat() {
        let mut journal = written((0..5).map(|_| idle()));
        journal.write(held(Buttons::LEFT));
        let runs = [run(5, idle()), run(1, held(Buttons::RIGHT))];
        assert_eq!(journal.merge(0, &runs, anyone), Merge::Conflict(5));
        assert_eq!(journal.end(), 6);
        assert_eq!(journal.beat(5), Some(&held(Buttons::LEFT)));
    }

    #[test]
    fn only_the_writer_may_add() {
        let mut journal = Journal::new(0, HOST_INDEX, [0; 32]);
        let merged = journal.merge(0, &[run(1, idle())], |writer, _| writer == 2);
        assert_eq!(merged, Merge::Conflict(0));
        assert_eq!(journal.end(), 0);
    }

    #[test]
    fn the_pen_changes_hands_inside_a_packet() {
        let mut journal = Journal::new(0, 1, [0; 32]);
        let runs = [run(3, idle()), run(1, Beat::Lead(2)), run(2, idle())];
        let merged = journal.merge(0, &runs, |writer, _| writer == 1);
        assert_eq!(merged, Merge::Conflict(4));
        assert_eq!(journal.end(), 4);
        assert_eq!(journal.writer(), 2);
    }

    #[test]
    fn a_full_journal_accepts_nothing_more() {
        let mut journal = Journal::new(0, HOST_INDEX, [0; 32]);
        let runs = vec![run(255, idle()); 17];
        assert_eq!(journal.merge(0, &runs, anyone), Merge::Agreed(4_096));
        assert_eq!(journal.end(), 4_096);
        journal.forget_before(100);
        let merged = journal.merge(4_096, &[run(255, idle())], anyone);
        assert_eq!(merged, Merge::Agreed(4_196));
    }

    #[test]
    fn forgotten_beats_stay_agreed() {
        let mut journal = written((0..10).map(|at| held(alternating(at))));
        let runs = journal.since(0, 0);
        journal.forget_before(6);
        assert_eq!(journal.base(), 6);
        assert_eq!(journal.end(), 10);
        assert_eq!(journal.merge(0, &runs, anyone), Merge::Agreed(10));
        journal.forget_before(99);
        assert_eq!(journal.base(), 10);
        assert_eq!(journal.end(), 10);
    }

    #[test]
    fn relayed_beats_wait_for_a_seal_unless_the_host_wrote_them() {
        let mut journal = Journal::new(0, HOST_INDEX, [0; 32]);
        let runs = [
            run(1, idle()),
            run(1, Beat::Lead(1)),
            run(3, idle()),
            run(1, Beat::Lead(HOST_INDEX)),
            run(2, idle()),
        ];
        assert_eq!(journal.merge(0, &runs, anyone), Merge::Agreed(8));
        assert_eq!(journal.proven(), 2);
        assert!(!journal.awaits(2, 5));
        assert!(!journal.awaits(1, 9));
        assert!(journal.awaits(1, 4));
        journal.vouch(1, 4);
        assert_eq!(journal.proven(), 4);
        assert!(!journal.awaits(1, 4));
        journal.vouch(1, 5);
        assert_eq!(journal.proven(), 8);
    }

    #[test]
    fn the_digest_survives_forgetting() {
        let mut journal = written((0..10).map(|at| held(alternating(at))));
        let [middle, head] = [journal.digest_at(6).unwrap(), journal.head()];
        journal.forget_before(6);
        assert_eq!(journal.digest_at(6), Some(middle));
        assert_eq!(journal.digest_at(5), None);
        journal.forget_before(10);
        assert_eq!(journal.head(), head);
        assert_eq!(journal.proven(), 10);
    }

    #[test]
    fn a_report_too_long_for_the_journal_brings_nothing() {
        let journal = written((0..4_000).map(|_| idle()));
        let runs = [run(255, idle())];
        assert_eq!(journal.fresh(4_000, &runs, anyone), Ok(Vec::new()));
        assert_eq!(journal.fresh(4_001, &runs, anyone), Err(Merge::Gap));
    }
}
