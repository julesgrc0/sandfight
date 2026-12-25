use crate::sctp::{CHUNK_HEADER, MAX_CHUNK, PACKET_HEADER};
use std::rc::Rc;

pub(crate) const ACK_SIZE: usize = PACKET_HEADER + CHUNK_HEADER;
const PACKETS_PER_ACK: u32 = 2;
const ACKS_ON_A_GAP: u32 = 3;
const HURRIED_AFTER_A_GAP: u32 = 2;

#[derive(Clone)]
pub(crate) struct FastPacket {
    number: u64,
    sent_at: u64,
    data: Rc<[u8]>,
}

impl FastPacket {
    pub(crate) fn size(&self) -> usize {
        PACKET_HEADER + CHUNK_HEADER + self.data.len()
    }

    pub(crate) fn data(&self) -> &[u8] {
        &self.data
    }
}

pub(crate) enum FastAcks {
    Now(u32),
    Later(u64),
}

#[derive(Default)]
pub(crate) struct FastLane {
    sent: u64,
    expected: u64,
    unacked: u32,
    hurried: u32,
    generation: u64,
    newest: u64,
}

impl FastLane {
    pub(crate) fn packet(&mut self, now: u64, payload: &[u8]) -> FastPacket {
        debug_assert!(payload.len() <= MAX_CHUNK, "{} bytes", payload.len());
        let number = self.sent;
        self.sent += 1;
        FastPacket {
            number,
            sent_at: now,
            data: Rc::from(payload),
        }
    }

    pub(crate) fn on_packet(&mut self, packet: &FastPacket) -> FastAcks {
        let gap = packet.number > self.expected;
        self.expected = self.expected.max(packet.number + 1);
        self.newest = self.newest.max(packet.sent_at);
        self.unacked += 1;
        self.generation += 1;
        let hurried = self.hurried > 0;
        self.hurried = if gap {
            HURRIED_AFTER_A_GAP
        } else {
            self.hurried.saturating_sub(1)
        };
        if !gap && !hurried && self.unacked < PACKETS_PER_ACK {
            return FastAcks::Later(self.generation);
        }
        self.unacked = 0;
        FastAcks::Now(if gap { ACKS_ON_A_GAP } else { 1 })
    }

    pub(crate) fn on_ack_timeout(&mut self, generation: u64) -> bool {
        self.generation == generation && std::mem::take(&mut self.unacked) > 0
    }

    pub(crate) fn newest(&self) -> u64 {
        self.newest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acks(lane: &mut FastLane, number: u64) -> u32 {
        let packet = FastPacket {
            number,
            sent_at: number,
            data: Rc::from([0u8; 10]),
        };
        match lane.on_packet(&packet) {
            FastAcks::Now(count) => count,
            FastAcks::Later(_) => 0,
        }
    }

    #[test]
    fn every_second_packet_is_acknowledged_and_a_gap_hurries_the_next_two() {
        let mut lane = FastLane::default();
        let counts: Vec<u32> = [0, 1, 2, 3, 6, 7, 8, 9, 10]
            .into_iter()
            .map(|number| acks(&mut lane, number))
            .collect();
        assert_eq!(counts, [0, 1, 0, 1, 3, 1, 1, 0, 1]);
        assert_eq!(lane.newest(), 10);
    }

    #[test]
    fn a_lone_packet_is_acknowledged_after_the_delay_only() {
        let mut lane = FastLane::default();
        let packet = lane.packet(5, b"seul");
        assert_eq!(packet.size(), 32);
        let FastAcks::Later(generation) = lane.on_packet(&packet) else {
            panic!("acknowledged at once");
        };
        assert!(lane.on_ack_timeout(generation));
        assert!(!lane.on_ack_timeout(generation));
    }
}
