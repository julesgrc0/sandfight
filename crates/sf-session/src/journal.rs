use serde::{Deserialize, Serialize};
use sf_game::TickInput;
use std::collections::VecDeque;

pub(crate) const HOST_INDEX: u8 = 0;
const PACKET_ROOM: usize = 1_000;
const RUN_BYTES: usize = 8;
const COMMAND_BYTES: usize = 11;
const MAX_HELD_BEATS: usize = 4_096;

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

pub(crate) struct Journal {
    base: u64,
    beats: VecDeque<Beat>,
    writer: u8,
}

impl Journal {
    pub(crate) fn new(start: u64, writer: u8) -> Journal {
        Journal {
            base: start,
            beats: VecDeque::new(),
            writer,
        }
    }

    pub(crate) fn base(&self) -> u64 {
        self.base
    }

    pub(crate) fn end(&self) -> u64 {
        self.base + self.beats.len() as u64
    }

    pub(crate) fn writer(&self) -> u8 {
        self.writer
    }

    pub(crate) fn beat(&self, at: u64) -> Option<&Beat> {
        self.beats
            .get(usize::try_from(at.checked_sub(self.base)?).ok()?)
    }

    pub(crate) fn write(&mut self, beat: Beat) {
        if let Beat::Lead(player) = beat {
            self.writer = player;
        }
        self.beats.push_back(beat);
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
                    if self.beats.len() >= MAX_HELD_BEATS {
                        return Merge::Agreed(at);
                    }
                    if !allowed(self.writer, &run.beat) {
                        return Merge::Conflict(at);
                    }
                    self.write(run.beat.clone());
                } else if self.beat(at).is_some_and(|known| *known != run.beat) {
                    return Merge::Conflict(at);
                }
                at += 1;
            }
        }
        Merge::Agreed(at)
    }

    pub(crate) fn since(&self, from: u64) -> Vec<Run> {
        self.runs(from, PACKET_ROOM)
    }

    pub(crate) fn first_since(&self, from: u64) -> Vec<Run> {
        self.runs(from, 0)
    }

    fn runs(&self, from: u64, mut room: usize) -> Vec<Run> {
        let mut runs: Vec<Run> = Vec::new();
        for beat in self
            .beats
            .iter()
            .skip(from.saturating_sub(self.base) as usize)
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
        self.beats.drain(..forgotten as usize);
        self.base += forgotten;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        let mut journal = Journal::new(0, HOST_INDEX);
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
        let counts: Vec<u8> = journal.since(0).iter().map(|run| run.count).collect();
        assert_eq!(counts, [255, 45, 1]);
        assert_eq!(
            journal.since(290),
            [run(10, idle()), run(1, held(Buttons::LEFT))]
        );
        assert!(journal.since(301).is_empty());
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
            let runs = journal.since(0);
            assert!(!runs.is_empty());
            let bytes = postcard::to_allocvec(&runs).unwrap();
            assert!(bytes.len() <= PACKET_ROOM + 2, "{} bytes", bytes.len());
        }
    }

    #[test]
    fn a_full_report_fits_in_one_datagram() {
        let runs = heaviest_journals()
            .iter()
            .map(|journal| journal.since(0))
            .max_by_key(|runs| postcard::to_allocvec(runs).unwrap().len())
            .unwrap();
        let bytes = encode(&Message::Report(Report {
            epoch: u32::MAX,
            first: u64::MAX - 1,
            played: u64::MAX - 1,
            runs,
            check: Some((u64::MAX, u64::MAX)),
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
        let runs = journal.since(0);
        assert!(runs.len() > 1);
        let bytes = postcard::to_allocvec(&runs).unwrap();
        assert!(bytes.len() <= PACKET_ROOM, "{} bytes", bytes.len());
        let oversized = written([crowded(100)].into_iter().chain(restless()));
        assert_eq!(oversized.since(0), [run(1, crowded(100))]);
        assert_eq!(oversized.first_since(0), [run(1, crowded(100))]);
    }

    #[test]
    fn merging_skips_the_known_part_and_adds_the_rest() {
        let mut source = written((0..10).map(|at| held(alternating(at))));
        let mut copy = Journal::new(0, HOST_INDEX);
        for _ in 0..2 {
            assert_eq!(copy.merge(0, &source.since(0), anyone), Merge::Agreed(10));
            assert_eq!(copy.end(), 10);
        }
        for at in 10..15 {
            source.write(held(alternating(at)));
        }
        assert_eq!(copy.merge(5, &source.since(5), anyone), Merge::Agreed(15));
        assert_eq!(copy.end(), 15);
        for at in 0..15 {
            assert_eq!(copy.beat(at), source.beat(at), "beat {at}");
        }
    }

    #[test]
    fn a_missing_part_is_a_gap() {
        let mut journal = Journal::new(0, HOST_INDEX);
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
        let mut journal = Journal::new(0, HOST_INDEX);
        let merged = journal.merge(0, &[run(1, idle())], |writer, _| writer == 2);
        assert_eq!(merged, Merge::Conflict(0));
        assert_eq!(journal.end(), 0);
    }

    #[test]
    fn the_pen_changes_hands_inside_a_packet() {
        let mut journal = Journal::new(0, 1);
        let runs = [run(3, idle()), run(1, Beat::Lead(2)), run(2, idle())];
        let merged = journal.merge(0, &runs, |writer, _| writer == 1);
        assert_eq!(merged, Merge::Conflict(4));
        assert_eq!(journal.end(), 4);
        assert_eq!(journal.writer(), 2);
    }

    #[test]
    fn a_full_journal_accepts_nothing_more() {
        let mut journal = Journal::new(0, HOST_INDEX);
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
        let runs = journal.since(0);
        journal.forget_before(6);
        assert_eq!(journal.base(), 6);
        assert_eq!(journal.end(), 10);
        assert_eq!(journal.merge(0, &runs, anyone), Merge::Agreed(10));
        journal.forget_before(99);
        assert_eq!(journal.base(), 10);
        assert_eq!(journal.end(), 10);
    }
}
