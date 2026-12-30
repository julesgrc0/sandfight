use crate::chain::Digest;
use crate::client::Distrust;
use crate::identity::{Identity, PublicKey, Signature, verifies};
use crate::journal::HOST_INDEX;
use serde::{Deserialize, Serialize};
use sf_net::PeerId;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ops::Bound::{Excluded, Included};

const VOTE_DOMAIN: &[u8] = b"sandfight vote 1";
const BARE_VOTE_BYTES: usize = 86;
const ECHOING_VOTE_BYTES: usize = 170;
const WINDOW: usize = 8;
const KEPT_VOTES: usize = 16;
const STUCK_POSITIONS: u32 = 3;
const STRIKES: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Echo {
    pub at: u64,
    pub checksum: u64,
    pub signature: Signature,
}

impl Echo {
    pub fn holds(&self, host: &PublicKey, table: &Digest) -> bool {
        let body = signed_body(table, HOST_INDEX, self.at, self.checksum, None);
        verifies(host, VOTE_DOMAIN, &body, &self.signature)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vote {
    pub player: u8,
    pub at: u64,
    pub checksum: u64,
    pub echo: Option<Echo>,
    pub signature: Signature,
}

fn signed_body(table: &Digest, player: u8, at: u64, checksum: u64, echo: Option<Echo>) -> Vec<u8> {
    postcard::to_allocvec(&(table, player, at, checksum, echo)).unwrap_or_default()
}

impl Vote {
    pub fn sign(
        identity: &Identity,
        table: &Digest,
        player: u8,
        at: u64,
        checksum: u64,
        echo: Option<Echo>,
    ) -> Vote {
        let body = signed_body(table, player, at, checksum, echo);
        Vote {
            player,
            at,
            checksum,
            echo,
            signature: identity.sign(VOTE_DOMAIN, &body),
        }
    }

    pub fn holds(&self, key: &PublicKey, table: &Digest) -> bool {
        let body = signed_body(table, self.player, self.at, self.checksum, self.echo);
        verifies(key, VOTE_DOMAIN, &body, &self.signature)
    }

    pub fn as_echo(&self) -> Echo {
        Echo {
            at: self.at,
            checksum: self.checksum,
            signature: self.signature,
        }
    }

    pub(crate) fn room(&self) -> usize {
        match self.echo {
            Some(_) => ECHOING_VOTE_BYTES,
            None => BARE_VOTE_BYTES,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    Pending,
    United,
    Astray,
    Condemned(Distrust),
}

fn keep_latest(sums: &mut BTreeMap<u64, u64>, at: u64, checksum: u64) {
    sums.insert(at, checksum);
    if sums.len() > KEPT_VOTES {
        sums.pop_first();
    }
}

pub(crate) struct Council {
    me: u8,
    present: BTreeSet<u8>,
    own: BTreeMap<u64, u64>,
    ballots: BTreeMap<u8, BTreeMap<u64, u64>>,
    claims: BTreeMap<u64, u64>,
    floor: u64,
    judged: u64,
    unrepaired: Option<u32>,
    strikes: u32,
    sentence: Option<Distrust>,
}

impl Council {
    pub(crate) fn new(me: u8, players: u8) -> Council {
        Council {
            me,
            present: (0..players).collect(),
            own: BTreeMap::new(),
            ballots: BTreeMap::new(),
            claims: BTreeMap::new(),
            floor: 0,
            judged: 0,
            unrepaired: None,
            strikes: 0,
            sentence: None,
        }
    }

    pub(crate) fn record(&mut self, vote: &Vote) {
        if let Some(echo) = vote.echo {
            self.claim(echo.at, echo.checksum);
        }
        if vote.player == HOST_INDEX {
            self.claim(vote.at, vote.checksum);
        } else if vote.player != self.me
            && self.present.contains(&vote.player)
            && vote.at > self.floor
        {
            let ballots = self.ballots.entry(vote.player).or_default();
            keep_latest(ballots, vote.at, vote.checksum);
        }
    }

    fn claim(&mut self, at: u64, checksum: u64) {
        match self.claims.get(&at) {
            Some(&known) if known != checksum => {
                self.sentence.get_or_insert(Distrust::TwoFaced);
            }
            Some(_) => {}
            None => keep_latest(&mut self.claims, at, checksum),
        }
    }

    pub(crate) fn own(&mut self, at: u64, checksum: u64) {
        self.own.insert(at, checksum);
        while self.own.len() > WINDOW {
            if let Some((dropped, _)) = self.own.pop_first() {
                self.floor = dropped;
            }
        }
        let floor = self.floor;
        for ballots in self.ballots.values_mut() {
            ballots.retain(|&at, _| at > floor);
        }
    }

    pub(crate) fn forget_own(&mut self, from: u64) {
        self.own.clear();
        self.floor = from;
        self.judged = from;
        self.unrepaired = None;
    }

    pub(crate) fn leave(&mut self, player: u8) {
        self.present.remove(&player);
        self.ballots.remove(&player);
    }

    pub(crate) fn verdict(&mut self) -> Verdict {
        if self.sentence.is_none() && self.is_outvoted() {
            self.sentence = Some(Distrust::Outvoted);
        }
        self.judge_disputes();
        if self.strikes >= STRIKES {
            self.sentence.get_or_insert(Distrust::Disputed);
        }
        match self.sentence {
            Some(why) => Verdict::Condemned(why),
            None if self.unrepaired.is_some() => Verdict::Astray,
            None if self.is_complete() => Verdict::United,
            None => Verdict::Pending,
        }
    }

    fn is_outvoted(&self) -> bool {
        self.own.iter().any(|(at, &mine)| {
            let Some(&claimed) = self.claims.get(at) else {
                return false;
            };
            let sums: Vec<u64> = self
                .ballots
                .values()
                .filter_map(|ballots| ballots.get(at).copied())
                .chain([mine])
                .filter(|&sum| sum != claimed)
                .collect();
            sums.iter().any(|sum| {
                let agreeing = sums.iter().filter(|other| *other == sum).count();
                2 * agreeing > self.present.len()
            })
        })
    }

    fn judge_disputes(&mut self) {
        let Some((&newest, _)) = self.own.last_key_value() else {
            return;
        };
        let from = self.judged.max(self.floor);
        if newest <= from {
            return;
        }
        for (&at, claimed) in self.claims.range((Excluded(from), Included(newest))) {
            self.judged = at;
            if self.own.get(&at) == Some(claimed) {
                self.unrepaired = None;
                continue;
            }
            self.unrepaired = match self.unrepaired {
                Some(since) if since + 1 < STUCK_POSITIONS => Some(since + 1),
                _ => {
                    self.strikes += 1;
                    Some(0)
                }
            };
        }
    }

    fn is_complete(&self) -> bool {
        self.own.last_key_value().is_some_and(|(at, mine)| {
            self.claims.get(at) == Some(mine)
                && self
                    .present
                    .iter()
                    .filter(|&&player| player != HOST_INDEX && player != self.me)
                    .all(|player| {
                        self.ballots
                            .get(player)
                            .is_some_and(|ballots| ballots.contains_key(at))
                    })
        })
    }

    #[cfg(test)]
    fn held(&self) -> usize {
        self.claims.len() + self.ballots.values().map(BTreeMap::len).sum::<usize>()
    }
}

#[derive(Default)]
pub(crate) struct Ledger {
    votes: BTreeMap<u8, VecDeque<Vote>>,
    shown: BTreeMap<(PeerId, u8), u64>,
}

impl Ledger {
    pub(crate) fn keep(&mut self, vote: Vote) {
        let votes = self.votes.entry(vote.player).or_default();
        votes.retain(|held| held.at < vote.at);
        votes.push_back(vote);
        if votes.len() > KEPT_VOTES {
            votes.pop_front();
        }
    }

    pub(crate) fn holds(&self, vote: &Vote) -> bool {
        self.votes
            .get(&vote.player)
            .is_some_and(|votes| votes.contains(vote))
    }

    pub(crate) fn forget(&mut self, player: u8) {
        self.votes.remove(&player);
    }

    fn unshown(&self, peer: PeerId, player: u8) -> Option<Vote> {
        let shown = self.shown.get(&(peer, player));
        self.votes
            .get(&player)?
            .iter()
            .find(|vote| shown.is_none_or(|&shown| vote.at > shown))
            .copied()
    }

    pub(crate) fn due(&mut self, peer: PeerId, reader: u8) -> Vec<Vote> {
        let other = self
            .votes
            .keys()
            .filter(|&&player| player != HOST_INDEX && player != reader)
            .filter_map(|&player| self.unshown(peer, player))
            .min_by_key(|vote| vote.at);
        let due: Vec<Vote> = self
            .unshown(peer, HOST_INDEX)
            .into_iter()
            .chain(other)
            .collect();
        for vote in &due {
            self.shown.insert((peer, vote.player), vote.at);
        }
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::Identity;

    const TABLE: Digest = [6; 32];

    fn identity(player: u8) -> Identity {
        Identity::from_seed([player; 32])
    }

    fn host_vote(at: u64, checksum: u64) -> Vote {
        Vote::sign(&identity(0), &TABLE, 0, at, checksum, None)
    }

    fn vote(player: u8, at: u64, checksum: u64) -> Vote {
        Vote::sign(&identity(player), &TABLE, player, at, checksum, None)
    }

    fn echoing(player: u8, at: u64, checksum: u64, echo: Vote) -> Vote {
        let echo = Some(echo.as_echo());
        Vote::sign(&identity(player), &TABLE, player, at, checksum, echo)
    }

    fn council(players: u8, at: u64, mine: u64, host: u64, others: &[u64]) -> Council {
        let mut council = Council::new(1, players);
        council.own(at, mine);
        council.record(&host_vote(at, host));
        for (player, &checksum) in (2..).zip(others) {
            council.record(&vote(player, at, checksum));
        }
        council
    }

    #[test]
    fn a_vote_holds_only_for_what_was_signed() {
        let signed = echoing(2, 60, 7, host_vote(1, 9));
        let key = identity(2).public();
        assert!(signed.holds(&key, &TABLE));
        assert!(!signed.holds(&key, &[5; 32]));
        assert!(!signed.holds(&identity(3).public(), &TABLE));
        assert!(
            !Vote {
                player: 3,
                ..signed
            }
            .holds(&key, &TABLE)
        );
        assert!(!Vote { at: 61, ..signed }.holds(&key, &TABLE));
        assert!(
            !Vote {
                checksum: 8,
                ..signed
            }
            .holds(&key, &TABLE)
        );
        assert!(
            !Vote {
                echo: None,
                ..signed
            }
            .holds(&key, &TABLE)
        );
        let echo = signed.echo.unwrap();
        let host = identity(0).public();
        assert!(echo.holds(&host, &TABLE));
        assert!(
            !Echo {
                checksum: 8,
                ..echo
            }
            .holds(&host, &TABLE)
        );
        assert!(!echo.holds(&key, &TABLE));
    }

    #[test]
    fn two_players_can_only_disagree() {
        assert_eq!(council(2, 1, 7, 7, &[]).verdict(), Verdict::United);
        assert_eq!(council(2, 1, 7, 8, &[]).verdict(), Verdict::Astray);
    }

    #[test]
    fn one_false_vote_at_three_players_condemns_nobody() {
        assert_eq!(council(3, 1, 7, 7, &[8]).verdict(), Verdict::United);
        assert_eq!(council(3, 1, 7, 8, &[8]).verdict(), Verdict::Astray);
    }

    #[test]
    fn more_than_half_of_the_table_overrules_the_host() {
        let outvoted = Verdict::Condemned(Distrust::Outvoted);
        assert_eq!(council(3, 1, 7, 8, &[7]).verdict(), outvoted);
        assert_eq!(council(4, 1, 7, 8, &[7, 8]).verdict(), Verdict::Astray);
        assert_eq!(council(4, 1, 7, 8, &[7, 7]).verdict(), outvoted);
        assert_eq!(council(4, 1, 8, 8, &[7, 7]).verdict(), Verdict::United);
        assert_eq!(
            council(8, 1, 7, 8, &[7, 7, 7, 8, 8, 8]).verdict(),
            Verdict::Astray
        );
        assert_eq!(council(8, 1, 7, 8, &[7, 7, 7, 7, 8, 8]).verdict(), outvoted);
        assert_eq!(
            council(8, 1, 7, 8, &[1, 2, 3, 4, 5, 6]).verdict(),
            Verdict::Astray
        );
    }

    #[test]
    fn a_silent_player_keeps_the_verdict_pending() {
        assert_eq!(council(3, 1, 7, 7, &[]).verdict(), Verdict::Pending);
        let mut unheard = Council::new(1, 3);
        unheard.own(1, 7);
        unheard.record(&vote(2, 1, 7));
        assert_eq!(unheard.verdict(), Verdict::Pending);
    }

    #[test]
    fn a_player_who_left_no_longer_counts() {
        let mut silent = council(3, 1, 7, 7, &[]);
        silent.leave(2);
        assert_eq!(silent.verdict(), Verdict::United);
        let mut split = council(4, 1, 7, 8, &[7]);
        assert_eq!(split.verdict(), Verdict::Astray);
        split.leave(3);
        assert_eq!(split.verdict(), Verdict::Condemned(Distrust::Outvoted));
    }

    #[test]
    fn two_sums_of_the_host_for_one_position_are_proof() {
        let two_faced = Verdict::Condemned(Distrust::TwoFaced);
        let mut direct = council(3, 1, 7, 7, &[]);
        direct.record(&host_vote(1, 8));
        assert_eq!(direct.verdict(), two_faced);
        let mut echoed = council(3, 1, 7, 7, &[]);
        echoed.record(&echoing(2, 1, 8, host_vote(1, 8)));
        assert_eq!(echoed.verdict(), two_faced);
        assert_eq!(echoed.verdict(), two_faced);
        let mut early = Council::new(1, 3);
        early.record(&host_vote(61, 7));
        early.record(&echoing(2, 61, 7, host_vote(61, 8)));
        assert_eq!(early.verdict(), two_faced);
    }

    #[test]
    fn votes_wait_for_my_sum_and_late_ones_are_forgotten() {
        let mut council = Council::new(1, 3);
        council.record(&host_vote(61, 8));
        council.record(&vote(2, 61, 7));
        assert_eq!(council.verdict(), Verdict::Pending);
        council.own(61, 7);
        assert_eq!(council.verdict(), Verdict::Condemned(Distrust::Outvoted));
        let mut late = Council::new(1, 3);
        for step in 0..9 {
            late.own(1 + 60 * step, step);
        }
        late.record(&host_vote(1, 8));
        late.record(&vote(2, 1, 8));
        assert_eq!(late.verdict(), Verdict::Pending);
    }

    #[test]
    fn a_player_cannot_pile_up_votes() {
        let mut council = Council::new(1, 3);
        for at in 0..100 {
            council.record(&vote(2, at, at));
            council.record(&host_vote(at, at));
        }
        assert_eq!(council.held(), 32);
        council.record(&vote(9, 1, 1));
        assert_eq!(council.held(), 32);
    }

    fn disagree(council: &mut Council, at: u64) -> Verdict {
        council.own(at, 7);
        council.record(&host_vote(at, 8));
        council.verdict()
    }

    #[test]
    fn the_third_dispute_of_a_match_ends_it() {
        let mut council = Council::new(1, 2);
        for round in 0..2 {
            let at = 1 + 120 * round;
            assert_eq!(disagree(&mut council, at), Verdict::Astray);
            assert_eq!(council.verdict(), Verdict::Astray);
            council.forget_own(at + 60);
        }
        assert_eq!(
            disagree(&mut council, 241),
            Verdict::Condemned(Distrust::Disputed)
        );
    }

    #[test]
    fn a_dispute_nobody_repairs_counts_again_every_third_position() {
        let mut council = Council::new(1, 2);
        let verdicts: Vec<Verdict> = (0..7)
            .map(|step| disagree(&mut council, 1 + 60 * step))
            .collect();
        assert_eq!(verdicts[..6], [Verdict::Astray; 6]);
        assert_eq!(verdicts[6], Verdict::Condemned(Distrust::Disputed));
    }

    #[test]
    fn a_position_of_the_host_that_i_never_reached_is_a_dispute() {
        let mut council = Council::new(1, 2);
        council.own(60, 7);
        council.record(&host_vote(61, 7));
        assert_eq!(council.verdict(), Verdict::Pending);
        council.own(120, 7);
        assert_eq!(council.verdict(), Verdict::Astray);
        let mut repaired = Council::new(1, 2);
        repaired.forget_own(100);
        repaired.record(&host_vote(61, 7));
        repaired.own(120, 7);
        repaired.record(&host_vote(120, 7));
        assert_eq!(repaired.verdict(), Verdict::United);
    }

    #[test]
    fn the_ledger_relays_each_vote_once_the_host_first() {
        let mut ledger = Ledger::default();
        for at in [1, 61] {
            ledger.keep(host_vote(at, 7));
            ledger.keep(vote(1, at, 7));
            ledger.keep(vote(2, at, 7));
        }
        let shown = |votes: Vec<Vote>| -> Vec<(u8, u64)> {
            votes.iter().map(|vote| (vote.player, vote.at)).collect()
        };
        assert_eq!(shown(ledger.due(4, 1)), [(0, 1), (2, 1)]);
        assert_eq!(shown(ledger.due(4, 1)), [(0, 61), (2, 61)]);
        assert!(ledger.due(4, 1).is_empty());
        assert_eq!(shown(ledger.due(5, 2)), [(0, 1), (1, 1)]);
        ledger.forget(1);
        assert_eq!(shown(ledger.due(5, 2)), [(0, 61)]);
        assert!(ledger.holds(&vote(2, 61, 7)));
        assert!(!ledger.holds(&vote(2, 61, 8)));
        for at in 0..40 {
            ledger.keep(vote(3, 100 + at, 7));
        }
        assert_eq!(shown(ledger.due(6, 1)), [(0, 1), (2, 1)]);
        ledger.forget(2);
        assert_eq!(shown(ledger.due(6, 1)), [(0, 61), (3, 124)]);
    }

    #[test]
    fn a_vote_fits_in_the_room_it_reserves() {
        let echo = Echo {
            at: u64::MAX,
            checksum: u64::MAX,
            signature: identity(0).sign(b"", b""),
        };
        for (echo, reserved) in [(None, 86), (Some(echo), 170)] {
            let heaviest = Vote::sign(&identity(1), &TABLE, 7, u64::MAX, u64::MAX, echo);
            assert_eq!(postcard::to_allocvec(&heaviest).unwrap().len(), reserved);
            assert_eq!(heaviest.room(), reserved);
        }
    }
}
