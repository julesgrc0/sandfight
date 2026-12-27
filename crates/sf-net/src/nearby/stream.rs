use super::frame::{DATA_HEADER, FAST_HEADER};
use std::collections::VecDeque;

pub(crate) const MAX_STREAM_MESSAGE: usize = 8 * 1024 * 1024;

const WINDOW: usize = 16;
const FIRST_RESEND_MS: u64 = 300;
const LAST_RESEND_MS: u64 = 2_000;
const LATER_ACKS_FOR_A_HOLE: usize = 3;
const LENGTH_PREFIX: usize = 4;
const MAX_FRAGMENTS: usize = u8::MAX as usize;
const HALF_IDS: u16 = 0x8000;

struct Segment {
    bytes: Vec<u8>,
    sent_ms: u64,
    resend_ms: u64,
    acked: bool,
    hurried: bool,
    due: bool,
}

#[derive(Default)]
pub(crate) struct ReliableSender {
    pending: VecDeque<u8>,
    base: u16,
    flight: VecDeque<Segment>,
}

impl ReliableSender {
    pub(crate) fn push(&mut self, message: &[u8]) -> bool {
        if message.len() > MAX_STREAM_MESSAGE {
            return false;
        }
        self.pending.extend((message.len() as u32).to_le_bytes());
        self.pending.extend(message);
        true
    }

    pub(crate) fn acknowledge(&mut self, ack: u16, received: u32) {
        let done = usize::from(ack.wrapping_sub(self.base));
        if done > self.flight.len() {
            return;
        }
        self.flight.drain(..done);
        self.base = ack;
        for (bit, segment) in self.flight.iter_mut().skip(1).take(32).enumerate() {
            segment.acked |= received & (1 << bit) != 0;
        }
        let mut later = 0;
        for segment in self.flight.iter_mut().rev() {
            if segment.acked {
                later += 1;
            } else if later >= LATER_ACKS_FOR_A_HOLE && !segment.hurried {
                segment.hurried = true;
                segment.due = true;
            }
        }
    }

    pub(crate) fn transmit(&mut self, now: u64, room: usize, out: &mut Vec<(u16, Vec<u8>)>) {
        let mut seq = self.base;
        for segment in &mut self.flight {
            let late = now.saturating_sub(segment.sent_ms) >= segment.resend_ms;
            if !segment.acked && (segment.due || late) {
                if !segment.due {
                    segment.resend_ms = (segment.resend_ms * 2).min(LAST_RESEND_MS);
                }
                segment.due = false;
                segment.sent_ms = now;
                out.push((seq, segment.bytes.clone()));
            }
            seq = seq.wrapping_add(1);
        }
        let size = room.saturating_sub(DATA_HEADER).max(1);
        while self.flight.len() < WINDOW && !self.pending.is_empty() {
            let length = size.min(self.pending.len());
            let bytes: Vec<u8> = self.pending.drain(..length).collect();
            out.push((seq, bytes.clone()));
            seq = seq.wrapping_add(1);
            self.flight.push_back(Segment {
                bytes,
                sent_ms: now,
                resend_ms: FIRST_RESEND_MS,
                acked: false,
                hurried: false,
                due: false,
            });
        }
    }
}

#[derive(Debug)]
pub(crate) struct Oversized;

#[derive(Default)]
pub(crate) struct ReliableReceiver {
    expected: u16,
    window: VecDeque<Option<Vec<u8>>>,
    assembly: Vec<u8>,
}

impl ReliableReceiver {
    pub(crate) fn receive(
        &mut self,
        seq: u16,
        bytes: Vec<u8>,
        out: &mut Vec<Vec<u8>>,
    ) -> Result<(), Oversized> {
        let offset = usize::from(seq.wrapping_sub(self.expected));
        if offset >= WINDOW {
            return Ok(());
        }
        if offset >= self.window.len() {
            self.window.resize(offset + 1, None);
        }
        self.window[offset] = Some(bytes);
        while let Some(bytes) = self.window.front_mut().and_then(Option::take) {
            self.window.pop_front();
            self.expected = self.expected.wrapping_add(1);
            self.assembly.extend(bytes);
            self.extract(out)?;
        }
        Ok(())
    }

    fn extract(&mut self, out: &mut Vec<Vec<u8>>) -> Result<(), Oversized> {
        while let Some(&prefix) = self.assembly.first_chunk::<LENGTH_PREFIX>() {
            let length = u32::from_le_bytes(prefix) as usize;
            if length > MAX_STREAM_MESSAGE {
                return Err(Oversized);
            }
            let end = LENGTH_PREFIX + length;
            if self.assembly.len() < end {
                break;
            }
            out.push(self.assembly[LENGTH_PREFIX..end].to_vec());
            self.assembly.drain(..end);
        }
        Ok(())
    }

    pub(crate) fn ack(&self) -> u16 {
        self.expected
    }

    pub(crate) fn received(&self) -> u32 {
        self.window
            .iter()
            .skip(1)
            .take(32)
            .enumerate()
            .filter(|(_, segment)| segment.is_some())
            .fold(0, |bits, (bit, _)| bits | 1 << bit)
    }

    pub(crate) fn has_gaps(&self) -> bool {
        !self.window.is_empty()
    }
}

pub(crate) struct Fragment {
    pub(crate) id: u16,
    pub(crate) index: u8,
    pub(crate) count: u8,
    pub(crate) bytes: Vec<u8>,
}

#[derive(Default)]
pub(crate) struct FastSender {
    next_id: u16,
}

impl FastSender {
    pub(crate) fn split(&mut self, message: &[u8], room: usize) -> Vec<Fragment> {
        let size = room.saturating_sub(FAST_HEADER).max(1);
        let count = message.len().div_ceil(size).max(1);
        if count > MAX_FRAGMENTS {
            return Vec::new();
        }
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        (0..count)
            .map(|index| Fragment {
                id,
                index: index as u8,
                count: count as u8,
                bytes: message[index * size..message.len().min((index + 1) * size)].to_vec(),
            })
            .collect()
    }
}

#[derive(Default)]
pub(crate) struct FastReceiver {
    newest: Option<u16>,
    parts: Vec<Option<Vec<u8>>>,
}

impl FastReceiver {
    pub(crate) fn receive(
        &mut self,
        id: u16,
        index: u8,
        count: u8,
        bytes: Vec<u8>,
    ) -> Option<Vec<u8>> {
        let newer = self.newest.is_none_or(|newest| {
            let ahead = id.wrapping_sub(newest);
            ahead != 0 && ahead < HALF_IDS
        });
        if newer {
            self.newest = Some(id);
            self.parts = vec![None; usize::from(count)];
        } else if self.newest != Some(id) {
            return None;
        }
        if self.parts.len() != usize::from(count) {
            return None;
        }
        *self.parts.get_mut(usize::from(index))? = Some(bytes);
        if self.parts.iter().any(Option::is_none) {
            return None;
        }
        Some(
            std::mem::take(&mut self.parts)
                .into_iter()
                .flatten()
                .flatten()
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nearby::frame::DATA_HEADER;
    use crate::splitmix::SplitMix64;

    fn exchange(
        sender: &mut ReliableSender,
        receiver: &mut ReliableReceiver,
        room: usize,
        loss: u64,
        expected: usize,
    ) -> Vec<Vec<u8>> {
        let mut random = SplitMix64::new(5);
        let mut delivered = Vec::new();
        let mut now = 0;
        while delivered.len() < expected {
            now += 50;
            assert!(now < 10_000_000, "stalled");
            let mut segments = Vec::new();
            sender.transmit(now, room, &mut segments);
            for (seq, bytes) in segments {
                assert!(bytes.len() + DATA_HEADER <= room);
                if random.next_u64() % 100 >= loss {
                    receiver.receive(seq, bytes, &mut delivered).unwrap();
                }
            }
            sender.acknowledge(receiver.ack(), receiver.received());
        }
        delivered
    }

    #[test]
    fn the_sequence_number_wraps_past_65535() {
        let mut sender = ReliableSender::default();
        let mut receiver = ReliableReceiver::default();
        let messages: Vec<Vec<u8>> = (0..300u32).map(|number| vec![number as u8; 4000]).collect();
        for message in &messages {
            assert!(sender.push(message));
        }
        let delivered = exchange(&mut sender, &mut receiver, 20, 10, messages.len());
        assert_eq!(delivered, messages);
        let bytes: usize = messages
            .iter()
            .map(|message| message.len() + LENGTH_PREFIX)
            .sum();
        assert!(bytes / (20 - DATA_HEADER) > usize::from(u16::MAX));
    }

    fn sent(sender: &mut ReliableSender, now: u64) -> Vec<u16> {
        let mut segments = Vec::new();
        sender.transmit(now, 20, &mut segments);
        segments.into_iter().map(|(seq, _)| seq).collect()
    }

    #[test]
    fn the_window_holds_sixteen_segments() {
        let mut sender = ReliableSender::default();
        assert!(sender.push(&[0; 1000]));
        assert_eq!(sent(&mut sender, 0), (0..16).collect::<Vec<_>>());
        assert!(sent(&mut sender, 1).is_empty());
        sender.acknowledge(2, 0);
        assert_eq!(sent(&mut sender, 2), [16, 17]);
    }

    #[test]
    fn a_lost_segment_is_resent_after_a_delay_that_doubles_up_to_two_seconds() {
        let mut sender = ReliableSender::default();
        assert!(sender.push(b"seul"));
        let times: Vec<u64> = (0..=9000)
            .filter(|&now| !sent(&mut sender, now).is_empty())
            .collect();
        assert_eq!(times, [0, 300, 900, 2100, 4100, 6100, 8100]);
    }

    #[test]
    fn a_hole_is_resent_at_once_when_three_later_segments_are_acknowledged() {
        let mut sender = ReliableSender::default();
        assert!(sender.push(&[0; 100]));
        assert_eq!(sent(&mut sender, 0).len(), 7);
        sender.acknowledge(0, 0b11);
        assert!(sent(&mut sender, 1).is_empty());
        sender.acknowledge(0, 0b111);
        assert_eq!(sent(&mut sender, 2), [0]);
        sender.acknowledge(0, 0b1111);
        assert!(sent(&mut sender, 3).is_empty());
    }

    #[test]
    fn forged_acknowledgments_are_harmless() {
        let mut sender = ReliableSender::default();
        assert!(sender.push(&[0; 30]));
        assert_eq!(sent(&mut sender, 0).len(), 3);
        sender.acknowledge(4000, u32::MAX);
        sender.acknowledge(65535, u32::MAX);
        assert_eq!(sent(&mut sender, 300), [0, 1, 2]);
    }

    #[test]
    fn a_message_over_the_limit_is_refused_on_both_sides() {
        let mut sender = ReliableSender::default();
        assert!(!sender.push(&vec![0; MAX_STREAM_MESSAGE + 1]));
        let mut receiver = ReliableReceiver::default();
        let header = (MAX_STREAM_MESSAGE as u32 + 1).to_le_bytes().to_vec();
        assert!(receiver.receive(0, header, &mut Vec::new()).is_err());
        let mut receiver = ReliableReceiver::default();
        let header = u32::MAX.to_le_bytes().to_vec();
        assert!(receiver.receive(0, header, &mut Vec::new()).is_err());
    }

    fn rebuild(receiver: &mut FastReceiver, pieces: &[Fragment]) -> Vec<Vec<u8>> {
        pieces
            .iter()
            .filter_map(|piece| {
                receiver.receive(piece.id, piece.index, piece.count, piece.bytes.clone())
            })
            .collect()
    }

    #[test]
    fn a_fast_message_is_rebuilt_from_fragments_in_any_order() {
        let message: Vec<u8> = (0..1000u32).map(|at| at as u8).collect();
        let mut sender = FastSender::default();
        let mut pieces = sender.split(&message, 20);
        assert_eq!(pieces.len(), 67);
        pieces.reverse();
        assert_eq!(rebuild(&mut FastReceiver::default(), &pieces), [message]);
    }

    #[test]
    fn a_newer_fast_message_drops_the_incomplete_older_one() {
        let mut sender = FastSender::default();
        let first = sender.split(&[1; 40], 20);
        let second = sender.split(&[2; 10], 20);
        let mut receiver = FastReceiver::default();
        assert!(rebuild(&mut receiver, &first[..2]).is_empty());
        assert_eq!(rebuild(&mut receiver, &second), [vec![2; 10]]);
        assert!(rebuild(&mut receiver, &first[2..]).is_empty());
        assert!(rebuild(&mut receiver, &second).is_empty());
    }

    #[test]
    fn fast_ids_wrap_and_oversized_messages_are_not_sent() {
        let mut sender = FastSender::default();
        let mut receiver = FastReceiver::default();
        for number in 0..70_000u32 {
            let pieces = sender.split(&number.to_le_bytes(), 20);
            assert_eq!(rebuild(&mut receiver, &pieces).len(), 1, "{number}");
        }
        assert!(sender.split(&[0; 255 * 15 + 1], 20).is_empty());
        assert_eq!(sender.split(&[0; 255 * 15], 20).len(), 255);
        assert_eq!(sender.split(&[], 20).len(), 1);
    }
}
