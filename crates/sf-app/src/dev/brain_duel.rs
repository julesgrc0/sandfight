use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{self, JoinHandle};

use sf_game::duel::{DuelConfig, MatchResult, Tally, duel_unless};
use sf_game::{BotLevel, Brains, GameSettings};

pub const DUEL_MATCHES: u32 = 100;
const EVEN_PERCENT: f64 = 50.0;
pub const IDENTICAL: &str = "Cerveaux identiques : aucune partie lancée";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DuelState {
    Identical,
    Running,
    Stopped,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Better,
    Worse,
    Unclear,
}

impl Verdict {
    pub fn label(self) -> &'static str {
        match self {
            Verdict::Better => "Mieux",
            Verdict::Worse => "Moins bien",
            Verdict::Unclear => "Pas de différence nette",
        }
    }
}

pub fn verdict(tally: &Tally) -> Verdict {
    let (won, margin) = (tally.win_percent(), tally.margin_percent());
    if won - margin > EVEN_PERCENT {
        Verdict::Better
    } else if won + margin < EVEN_PERCENT {
        Verdict::Worse
    } else {
        Verdict::Unclear
    }
}

fn plays_alike(a: &Brains, b: &Brains) -> bool {
    let unplaced = |brains: &Brains| {
        let mut brains = brains.clone();
        for level in [&mut brains.faible, &mut brains.moyen, &mut brains.fort] {
            for node in &mut level.graph.nodes {
                node.at = (0, 0);
            }
        }
        brains
    };
    unplaced(a) == unplaced(b)
}

pub fn worker_count(cores: usize) -> usize {
    cores.saturating_sub(1).max(1)
}

pub fn duel_text(
    level: BotLevel,
    state: DuelState,
    played: u32,
    total: u32,
    tally: &Tally,
) -> String {
    if state == DuelState::Identical {
        return IDENTICAL.to_string();
    }
    let counted = format!(
        "Duel {level:?} {played}/{total} : {} victoires, {} nuls, {:.0} % +/- {:.0}",
        tally.wins,
        tally.draws,
        tally.win_percent(),
        tally.margin_percent()
    );
    match state {
        DuelState::Done => format!("{counted} : {}", verdict(tally).label()),
        DuelState::Stopped => format!("{counted} : arrêté"),
        _ => counted,
    }
}

pub fn seeded_text(text: &str, seed: u64) -> String {
    format!("{text} (graine {seed})")
}

pub struct DuelRun {
    level: BotLevel,
    seed: u64,
    total: u32,
    played: u32,
    tally: Tally,
    state: DuelState,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    results: Receiver<MatchResult>,
}

fn play_all(
    config: DuelConfig,
    brains: &Arc<Brains>,
    rivals: &Arc<Brains>,
    stop: &AtomicBool,
    sender: &Sender<MatchResult>,
) {
    let next = AtomicU32::new(0);
    let cores = thread::available_parallelism().map_or(1, usize::from);
    let cancelled = || stop.load(Ordering::Relaxed);
    thread::scope(|scope| {
        for _ in 0..worker_count(cores) {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    if index >= config.matches || cancelled() {
                        break;
                    }
                    let Some(result) = duel_unless(config, brains, rivals, index, &cancelled)
                    else {
                        break;
                    };
                    if sender.send(result).is_err() {
                        break;
                    }
                }
            });
        }
    });
}

impl DuelRun {
    pub fn start(
        level: BotLevel,
        brains: Arc<Brains>,
        rivals: Arc<Brains>,
        total: u32,
        seed: u64,
    ) -> DuelRun {
        let stop = Arc::new(AtomicBool::new(false));
        let (sender, results) = channel();
        let mut run = DuelRun {
            level,
            seed,
            total,
            played: 0,
            tally: Tally::default(),
            state: DuelState::Identical,
            stop: stop.clone(),
            worker: None,
            results,
        };
        if plays_alike(&brains, &rivals) {
            return run;
        }
        let config = DuelConfig {
            level,
            rival: level,
            matches: total,
            seed,
            size: GameSettings::default().map_size,
        };
        run.worker = thread::Builder::new()
            .name("duel".to_string())
            .spawn(move || play_all(config, &brains, &rivals, &stop, &sender))
            .ok();
        run.state = if run.worker.is_some() {
            DuelState::Running
        } else {
            DuelState::Stopped
        };
        run
    }

    pub fn poll(&mut self) {
        let finished = self.worker.as_ref().is_some_and(JoinHandle::is_finished);
        for result in self.results.try_iter() {
            self.tally.add(&result);
            self.played += 1;
        }
        if finished && self.state == DuelState::Running {
            self.state = if self.played == self.total {
                DuelState::Done
            } else {
                DuelState::Stopped
            };
        }
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    pub fn state(&self) -> DuelState {
        self.state
    }

    pub fn played(&self) -> u32 {
        self.played
    }

    pub fn tally(&self) -> &Tally {
        &self.tally
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn text(&self) -> String {
        duel_text(self.level, self.state, self.played, self.total, &self.tally)
    }
}

impl Drop for DuelRun {
    fn drop(&mut self) {
        self.stop();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn shipped() -> Arc<Brains> {
        Brains::shipped().clone()
    }

    fn weakened() -> Arc<Brains> {
        let mut brains = shipped().as_ref().clone();
        brains.faible.tuning.aim_noise += 1;
        Arc::new(brains)
    }

    fn wait_for(run: &mut DuelRun, done: impl Fn(&DuelRun) -> bool) {
        let started = Instant::now();
        while !done(run) {
            assert!(started.elapsed() < Duration::from_secs(120));
            thread::sleep(Duration::from_millis(5));
            run.poll();
        }
    }

    #[test]
    fn brains_that_only_moved_their_blocks_start_no_match() {
        let mut moved = shipped().as_ref().clone();
        moved.fort.graph.nodes[0].at.0 += 10;
        let run = DuelRun::start(BotLevel::Fort, Arc::new(moved), shipped(), DUEL_MATCHES, 1);
        assert_eq!(run.state(), DuelState::Identical);
        assert_eq!(run.text(), IDENTICAL);
        assert!(run.worker.is_none());
    }

    #[test]
    fn every_match_is_counted() {
        let mut run = DuelRun::start(BotLevel::Faible, weakened(), shipped(), 2, 1);
        assert_eq!(run.state(), DuelState::Running);
        wait_for(&mut run, |run| run.state() != DuelState::Running);
        assert_eq!(run.state(), DuelState::Done);
        let tally = run.tally();
        assert_eq!(tally.wins + tally.losses + tally.draws, 2);
    }

    #[test]
    fn stopping_answers_within_a_second() {
        let mut run = DuelRun::start(BotLevel::Faible, weakened(), shipped(), DUEL_MATCHES, 1);
        thread::sleep(Duration::from_millis(100));
        let asked = Instant::now();
        run.stop();
        wait_for(&mut run, |run| run.state() != DuelState::Running);
        assert!(
            asked.elapsed() < Duration::from_secs(1),
            "{:?}",
            asked.elapsed()
        );
        assert_eq!(run.state(), DuelState::Stopped);
        assert!(run.played() < DUEL_MATCHES);
    }

    #[test]
    fn a_core_is_left_free() {
        assert_eq!(worker_count(1), 1);
        assert_eq!(worker_count(2), 1);
        assert_eq!(worker_count(10), 9);
    }

    #[test]
    fn the_verdict_needs_a_gap_wider_than_the_margin() {
        let tally = |wins, losses| Tally {
            wins,
            losses,
            ..Tally::default()
        };
        assert_eq!(verdict(&tally(70, 30)), Verdict::Better);
        assert_eq!(verdict(&tally(30, 70)), Verdict::Worse);
        assert_eq!(verdict(&tally(55, 45)), Verdict::Unclear);
        assert_eq!(verdict(&tally(0, 0)), Verdict::Unclear);
        assert!(
            duel_text(BotLevel::Fort, DuelState::Done, 100, 100, &tally(70, 30)).ends_with("Mieux")
        );
    }
}
