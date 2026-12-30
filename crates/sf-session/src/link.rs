const SEND_EVERY_MS: u64 = 45;
const ANSWER_EVERY_MS: u64 = 150;
const KEEP_ALIVE_MS: u64 = 1_000;
const SILENCE_MS: u64 = 2_000;
const RECENT_MS: u64 = 500;
const QUIET_AFTER_MS: u64 = 900;
const BENCH_MS: u64 = 10_000;
const RETURN_LAG: u64 = 60;
const KEPT_BEATS: u64 = 900;
const KEPT_WHILE_RESTORING: u64 = 3_600;
const RESTORE_EVERY_MS: u64 = 1_000;
const VOTE_REPAIR_EVERY_MS: u64 = 2_000;
const LONGEST_UPDATE_GAP_MS: u64 = 1_000;

pub(crate) fn absence_ms(last_update_ms: u64, now_ms: u64) -> u64 {
    now_ms.saturating_sub(last_update_ms + LONGEST_UPDATE_GAP_MS)
}

pub(crate) struct Link {
    epoch: u32,
    agreed: u64,
    played: u64,
    heard_ms: u64,
    restoring: bool,
    restored_ms: Option<u64>,
    kept_beats: u64,
    benched_until_ms: u64,
    sent_ms: Option<u64>,
    sent_end: u64,
    answer_due: bool,
    urgent: bool,
    claim: Option<(u64, u64)>,
}

impl Link {
    pub(crate) fn new(epoch: u32, agreed: u64, now_ms: u64) -> Link {
        Link {
            epoch,
            agreed,
            played: agreed,
            heard_ms: now_ms,
            restoring: false,
            restored_ms: None,
            kept_beats: KEPT_BEATS,
            benched_until_ms: 0,
            sent_ms: None,
            sent_end: agreed,
            answer_due: false,
            urgent: false,
            claim: None,
        }
    }

    pub(crate) fn restore(&mut self, from: u64, now_ms: u64) {
        *self = Link {
            restoring: true,
            restored_ms: Some(now_ms),
            benched_until_ms: self.benched_until_ms,
            kept_beats: KEPT_WHILE_RESTORING,
            sent_ms: Some(now_ms),
            ..Link::new(self.epoch + 1, from, now_ms)
        };
    }

    pub(crate) fn may_restore(&self, now_ms: u64) -> bool {
        self.restored_ms
            .is_none_or(|at| now_ms.saturating_sub(at) >= RESTORE_EVERY_MS)
    }

    pub(crate) fn may_repair_a_vote(&self, now_ms: u64) -> bool {
        self.restored_ms
            .is_none_or(|at| now_ms.saturating_sub(at) >= VOTE_REPAIR_EVERY_MS)
    }

    pub(crate) fn epoch(&self) -> u32 {
        self.epoch
    }

    pub(crate) fn agreed(&self) -> u64 {
        self.agreed
    }

    pub(crate) fn played(&self) -> u64 {
        self.played
    }

    pub(crate) fn hear(&mut self, now_ms: u64) {
        self.heard_ms = now_ms;
    }

    pub(crate) fn excuse(&mut self, absence_ms: u64) {
        self.heard_ms += absence_ms;
    }

    pub(crate) fn agree(&mut self, upto: u64) {
        self.agreed = self.agreed.max(upto);
    }

    pub(crate) fn follow(&mut self, played: u64, end: u64) {
        self.restoring = false;
        self.played = self.played.max(played.min(end));
        if self.agreed + KEPT_BEATS >= end {
            self.kept_beats = KEPT_BEATS;
        }
    }

    pub(crate) fn needs_from(&self, end: u64) -> u64 {
        self.agreed.max(end.saturating_sub(self.kept_beats))
    }

    pub(crate) fn answer_soon(&mut self) {
        self.answer_due = true;
    }

    pub(crate) fn send_at_once(&mut self) {
        self.urgent = true;
    }

    pub(crate) fn claim(&mut self, at: u64, checksum: u64) {
        self.claim = Some((at, checksum));
    }

    pub(crate) fn due_claim(&mut self, played: u64) -> Option<(u64, u64)> {
        self.claim.take_if(|(claimed, _)| *claimed <= played)
    }

    pub(crate) fn is_reachable(&self, now_ms: u64) -> bool {
        !self.restoring && self.silent_for(now_ms) < SILENCE_MS
    }

    pub(crate) fn is_quiet(&self, now_ms: u64) -> bool {
        self.silent_for(now_ms) >= QUIET_AFTER_MS
    }

    pub(crate) fn can_lead(&self, now_ms: u64, end: u64) -> bool {
        !self.restoring
            && self.silent_for(now_ms) < RECENT_MS
            && self.played + RETURN_LAG >= end
            && now_ms >= self.benched_until_ms
    }

    pub(crate) fn bench(&mut self, now_ms: u64) {
        self.benched_until_ms = now_ms + BENCH_MS;
    }

    pub(crate) fn is_due(&self, now_ms: u64, end: u64) -> bool {
        let Some(sent) = self.sent_ms else {
            return true;
        };
        let since = now_ms.saturating_sub(sent);
        if self.restoring || self.is_quiet(now_ms) {
            return since >= ANSWER_EVERY_MS;
        }
        (self.urgent && end > self.sent_end)
            || (end > self.agreed && since >= SEND_EVERY_MS)
            || (self.answer_due && since >= ANSWER_EVERY_MS)
            || since >= KEEP_ALIVE_MS
    }

    pub(crate) fn mark_sent(&mut self, now_ms: u64, end: u64) {
        self.sent_ms = Some(now_ms);
        self.sent_end = end;
        self.answer_due = false;
        self.urgent = false;
    }

    fn silent_for(&self, now_ms: u64) -> u64 {
        now_ms.saturating_sub(self.heard_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new_link() -> Link {
        Link::new(0, 0, 0)
    }

    #[test]
    fn a_new_link_is_due_at_once() {
        assert!(new_link().is_due(0, 0));
    }

    #[test]
    fn new_beats_wait_for_the_sending_interval() {
        let mut link = new_link();
        link.hear(1_000);
        link.mark_sent(1_000, 5);
        assert!(!link.is_due(1_044, 6));
        assert!(link.is_due(1_045, 6));
        link.agree(6);
        link.hear(1_500);
        assert!(!link.is_due(1_999, 6));
        assert!(link.is_due(2_000, 6));
    }

    #[test]
    fn an_answer_waits_a_little_longer() {
        let mut link = new_link();
        link.agree(5);
        link.hear(1_000);
        link.mark_sent(1_000, 5);
        link.answer_soon();
        assert!(!link.is_due(1_149, 5));
        assert!(link.is_due(1_150, 5));
        link.mark_sent(1_150, 5);
        assert!(!link.is_due(1_300, 5));
    }

    #[test]
    fn a_handover_leaves_at_once() {
        let mut link = new_link();
        link.hear(1_000);
        link.mark_sent(1_000, 5);
        link.send_at_once();
        assert!(!link.is_due(1_001, 5));
        assert!(link.is_due(1_001, 6));
        link.mark_sent(1_001, 6);
        assert!(!link.is_due(1_002, 7));
    }

    #[test]
    fn a_restoring_link_repeats_slowly_until_it_hears_back() {
        let mut link = new_link();
        link.restore(50, 1_000);
        assert_eq!(link.epoch(), 1);
        assert_eq!(link.agreed(), 50);
        assert!(!link.is_reachable(1_000));
        assert!(!link.can_lead(1_000, 60));
        assert!(!link.is_due(1_149, 60));
        assert!(link.is_due(1_150, 60));
        link.hear(1_200);
        link.follow(50, 60);
        assert!(link.is_reachable(1_200));
        assert!(link.can_lead(1_200, 60));
    }

    #[test]
    fn an_absence_is_what_exceeds_a_second_between_two_updates() {
        assert_eq!(absence_ms(5_000, 5_016), 0);
        assert_eq!(absence_ms(5_000, 6_000), 0);
        assert_eq!(absence_ms(5_000, 26_000), 20_000);
        assert_eq!(absence_ms(5_000, 4_000), 0);
    }

    #[test]
    fn repairs_wait_a_second() {
        let mut link = new_link();
        assert!(link.may_restore(0));
        link.restore(10, 5_000);
        assert!(!link.may_restore(5_999));
        assert!(link.may_restore(6_000));
    }

    #[test]
    fn a_repair_keeps_the_player_on_the_bench() {
        let mut link = new_link();
        link.bench(1_000);
        link.restore(0, 2_000);
        link.hear(10_999);
        link.follow(0, 0);
        assert!(!link.can_lead(10_999, 0));
        assert!(link.can_lead(11_000, 0));
    }

    #[test]
    fn a_silent_peer_gets_a_sign_of_life_at_the_answering_pace() {
        let mut link = new_link();
        link.hear(1_000);
        link.mark_sent(1_900, 5);
        assert!(!link.is_quiet(1_899));
        assert!(link.is_quiet(1_900));
        assert!(!link.is_due(2_049, 500));
        assert!(link.is_due(2_050, 500));
        link.hear(2_060);
        assert!(link.is_due(2_060, 500));
        assert!(!link.is_quiet(2_060));
    }

    #[test]
    fn a_player_leads_only_when_present_and_close() {
        let mut link = new_link();
        link.hear(1_000);
        link.follow(40, 100);
        assert!(link.can_lead(1_499, 100));
        assert!(!link.can_lead(1_500, 100));
        assert!(!link.can_lead(1_499, 101));
        link.bench(1_000);
        link.hear(10_999);
        assert!(!link.can_lead(10_999, 100));
        assert!(link.can_lead(11_000, 100));
    }

    #[test]
    fn two_seconds_of_silence_make_a_peer_unreachable() {
        let mut link = new_link();
        link.hear(1_000);
        assert!(link.is_reachable(2_999));
        assert!(!link.is_reachable(3_000));
    }

    #[test]
    fn a_lagging_link_keeps_a_bounded_past() {
        let mut link = Link::new(0, 100, 0);
        assert_eq!(link.needs_from(5_000), 4_100);
        link.restore(100, 0);
        assert_eq!(link.needs_from(5_000), 1_400);
        link.agree(4_500);
        link.follow(0, 5_000);
        assert_eq!(link.agreed(), 4_500);
        assert_eq!(link.needs_from(5_000), 4_500);
        assert_eq!(link.needs_from(6_000), 5_100);
    }

    #[test]
    fn a_claim_waits_until_its_position_is_played() {
        let mut link = new_link();
        link.claim(60, 9);
        assert_eq!(link.due_claim(59), None);
        assert_eq!(link.due_claim(60), Some((60, 9)));
        assert_eq!(link.due_claim(60), None);
    }

    #[test]
    fn repairs_asked_by_a_vote_wait_two_seconds() {
        let mut link = new_link();
        assert!(link.may_repair_a_vote(0));
        link.restore(10, 5_000);
        assert!(!link.may_repair_a_vote(6_999));
        assert!(link.may_repair_a_vote(7_000));
    }

    #[test]
    fn an_absurd_position_is_clamped() {
        let mut link = new_link();
        link.follow(u64::MAX, 40);
        assert!(link.can_lead(0, 100));
        assert!(!link.can_lead(0, 101));
    }
}
