use crate::sctp::{CHUNK_HEADER, MAX_CHUNK, PACKET_HEADER};
use std::collections::VecDeque;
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
pub(crate) struct FastFlight {
    sent: u64,
    waiting: VecDeque<Rc<[u8]>>,
    unacked: VecDeque<(u64, usize)>,
    bytes: usize,
}

impl FastFlight {
    pub(crate) fn queue(&mut self, payload: &[u8]) {
        debug_assert!(payload.len() <= MAX_CHUNK, "{} bytes", payload.len());
        self.waiting.push_back(Rc::from(payload));
    }

    pub(crate) fn next_size(&self) -> Option<usize> {
        self.waiting.front().map(|data| data.len())
    }

    pub(crate) fn launch(&mut self, now: u64) -> Option<FastPacket> {
        let data = self.waiting.pop_front()?;
        let number = self.sent;
        self.sent += 1;
        self.unacked.push_back((number, data.len()));
        self.bytes += data.len();
        Some(FastPacket {
            number,
            sent_at: now,
            data,
        })
    }

    pub(crate) fn acknowledge(&mut self, upto: u64) -> usize {
        let before = self.bytes;
        while let Some(&(number, bytes)) = self.unacked.front()
            && number < upto
        {
            self.unacked.pop_front();
            self.bytes -= bytes;
        }
        before - self.bytes
    }

    pub(crate) fn abandon(&mut self) {
        self.unacked.clear();
        self.bytes = 0;
    }

    pub(crate) fn bytes(&self) -> usize {
        self.bytes
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.unacked.is_empty()
    }

    pub(crate) fn is_waiting(&self) -> bool {
        !self.waiting.is_empty()
    }
}

#[derive(Default)]
pub(crate) struct FastLane {
    expected: u64,
    unacked: u32,
    hurried: u32,
    generation: u64,
    newest: u64,
}

impl FastLane {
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

    pub(crate) fn expected(&self) -> u64 {
        self.expected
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
        let mut flight = FastFlight::default();
        flight.queue(b"seul");
        let packet = flight.launch(5).unwrap();
        assert_eq!(packet.size(), 32);
        let FastAcks::Later(generation) = lane.on_packet(&packet) else {
            panic!("acknowledged at once");
        };
        assert!(lane.on_ack_timeout(generation));
        assert!(!lane.on_ack_timeout(generation));
    }
}
