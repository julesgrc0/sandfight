const THOUSAND: u64 = 1_000;
const MESSAGE_BURST: u32 = 600;
const MESSAGES_PER_SECOND: u32 = 150;
const BYTE_BURST: u32 = 4 * 1024 * 1024;
const BYTES_PER_SECOND: u32 = 512 * 1024;
const CHAT_BURST: u32 = 5;
const CHATS_PER_SECOND: u32 = 1;
const RELAYED_TALKERS: u32 = 7;
const HOST_ALLOWANCE: u32 = 4;
const FORGIVEN_PER_SECOND: u64 = 2;
const EXPELLED_AT: u32 = 100;
const MAX_UNREAD_CHAT: usize = 64;

pub(crate) struct Bucket {
    capacity: u64,
    per_second: u64,
    tokens: u64,
    filled_ms: u64,
}

impl Bucket {
    pub fn new(burst: u32, per_second: u32) -> Bucket {
        let capacity = u64::from(burst) * THOUSAND;
        Bucket {
            capacity,
            per_second: u64::from(per_second),
            tokens: capacity,
            filled_ms: 0,
        }
    }

    pub fn take(&mut self, amount: u32, now_ms: u64) -> bool {
        let elapsed = now_ms.saturating_sub(self.filled_ms);
        self.filled_ms = self.filled_ms.max(now_ms);
        if self.tokens < self.capacity {
            let refill = elapsed.saturating_mul(self.per_second);
            self.tokens = self.capacity.min(self.tokens.saturating_add(refill));
        }
        let cost = u64::from(amount) * THOUSAND;
        let affordable = cost <= self.tokens;
        if affordable {
            self.tokens -= cost;
        }
        affordable
    }

    fn credit(&mut self, absence_ms: u64) {
        let owed = absence_ms.saturating_mul(self.per_second);
        self.tokens = self.tokens.saturating_add(owed);
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Offence {
    Malformed,
    Unexpected,
    Flood,
    Forged,
}

impl Offence {
    fn points(self) -> u32 {
        match self {
            Offence::Malformed => 10,
            Offence::Unexpected => 5,
            Offence::Flood => 1,
            Offence::Forged => 50,
        }
    }
}

pub(crate) struct Guard {
    messages: Bucket,
    bytes: Bucket,
    chat: Bucket,
    warnings: Bucket,
    points: u32,
    forgiven_ms: u64,
}

impl Guard {
    pub fn new(now_ms: u64) -> Guard {
        Guard::scaled(now_ms, 1)
    }

    pub fn over_the_host(now_ms: u64) -> Guard {
        let mut guard = Guard::scaled(now_ms, HOST_ALLOWANCE);
        guard.chat = Bucket::new(
            CHAT_BURST * RELAYED_TALKERS,
            CHATS_PER_SECOND * RELAYED_TALKERS,
        );
        guard
    }

    fn scaled(now_ms: u64, factor: u32) -> Guard {
        Guard {
            messages: Bucket::new(MESSAGE_BURST * factor, MESSAGES_PER_SECOND * factor),
            bytes: Bucket::new(BYTE_BURST * factor, BYTES_PER_SECOND * factor),
            chat: Bucket::new(CHAT_BURST * factor, CHATS_PER_SECOND * factor),
            warnings: Bucket::new(1, 1),
            points: 0,
            forgiven_ms: now_ms,
        }
    }

    pub fn admits(&mut self, bytes: usize, now_ms: u64) -> bool {
        let bytes = u32::try_from(bytes).unwrap_or(u32::MAX);
        self.messages.take(1, now_ms) && self.bytes.take(bytes, now_ms)
    }

    pub fn may_chat(&mut self, now_ms: u64) -> bool {
        self.chat.take(1, now_ms)
    }

    pub fn may_warn(&mut self, now_ms: u64) -> bool {
        self.warnings.take(1, now_ms)
    }

    pub fn blame(&mut self, offence: Offence, now_ms: u64) -> bool {
        let point_ms = THOUSAND / FORGIVEN_PER_SECOND;
        let forgiven = now_ms.saturating_sub(self.forgiven_ms) / point_ms;
        self.forgiven_ms += forgiven * point_ms;
        self.points = self
            .points
            .saturating_sub(u32::try_from(forgiven).unwrap_or(u32::MAX))
            .saturating_add(offence.points());
        self.points >= EXPELLED_AT
    }

    pub fn excuse(&mut self, absence_ms: u64) {
        self.messages.credit(absence_ms);
        self.bytes.credit(absence_ms);
        self.chat.credit(absence_ms);
    }
}

pub(crate) fn keep_unread(chat: &mut Vec<(u8, String)>, from: u8, text: String) {
    if chat.len() >= MAX_UNREAD_CHAT {
        chat.remove(0);
    }
    chat.push((from, text));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bucket_bursts_then_refills_at_its_rate() {
        let mut bucket = Bucket::new(5, 2);
        assert!(bucket.take(5, 1_000));
        assert!(!bucket.take(1, 1_499));
        assert!(bucket.take(1, 1_500));
        assert!(!bucket.take(1, 1_500));
        assert!(bucket.take(5, 60_000));
        assert!(!bucket.take(1, 60_000));
    }

    #[test]
    fn an_absence_is_credited_beyond_the_burst() {
        let mut guard = Guard::new(0);
        guard.excuse(10_000);
        for _ in 0..2_100 {
            assert!(guard.admits(1, 5_000));
        }
        assert!(!guard.admits(1, 5_000));
    }

    #[test]
    fn a_hundred_points_expel_and_time_forgives_them() {
        let mut guard = Guard::new(0);
        assert!(!guard.blame(Offence::Forged, 0));
        assert!(!guard.blame(Offence::Malformed, 0));
        assert!(!guard.blame(Offence::Unexpected, 0));
        assert!(guard.blame(Offence::Forged, 0));
        let mut patient = Guard::new(0);
        assert!(!patient.blame(Offence::Forged, 0));
        assert!(!patient.blame(Offence::Forged, 500));
        assert!(patient.blame(Offence::Flood, 500));
        let mut forgiven = Guard::new(0);
        assert!(!forgiven.blame(Offence::Forged, 0));
        assert!(!forgiven.blame(Offence::Forged, 25_000));
    }

    #[test]
    fn warnings_come_once_a_second() {
        let mut guard = Guard::new(0);
        assert!(guard.may_warn(0));
        assert!(!guard.may_warn(999));
        assert!(guard.may_warn(1_000));
    }

    #[test]
    fn unread_chat_keeps_the_latest_lines() {
        let mut chat = Vec::new();
        for line in 0..70 {
            keep_unread(&mut chat, 1, line.to_string());
        }
        assert_eq!(chat.len(), MAX_UNREAD_CHAT);
        assert_eq!(chat[0].1, "6");
    }
}
