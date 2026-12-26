use crate::fast_lane::{FastFlight, FastPacket};
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;

const MTU: usize = 1191;
pub(crate) const PACKET_HEADER: usize = 12;
pub(crate) const CHUNK_HEADER: usize = 16;
pub(crate) const MAX_CHUNK: usize = MTU - PACKET_HEADER - CHUNK_HEADER;
const GAP_SIZE: usize = 4;
const MAX_GAPS: usize = (MTU - PACKET_HEADER - CHUNK_HEADER) / GAP_SIZE;
const MIN_RTO_US: u64 = 1_000_000;
const MAX_RTO_US: u64 = 60_000_000;
pub(crate) const DELAYED_ACK_US: u64 = 200_000;
const FAST_RETRANSMIT_MISSES: u8 = 3;
const INITIAL_WINDOW: usize = 4380;
const INITIAL_SSTHRESH: usize = 1_048_576;
const MIN_SSTHRESH: usize = 4 * MTU;

#[derive(Clone)]
struct Fragment {
    data: Rc<[u8]>,
    ends_message: bool,
}

#[derive(Clone)]
pub(crate) struct DataPacket {
    chunks: Vec<(u64, Fragment)>,
}

impl DataPacket {
    pub(crate) fn size(&self) -> usize {
        self.chunks.iter().fold(PACKET_HEADER, |size, (_, chunk)| {
            size + CHUNK_HEADER + chunk.data.len()
        })
    }
}

#[derive(Clone)]
pub(crate) struct Sack {
    next: u64,
    gaps: Vec<(u64, u64)>,
}

impl Sack {
    pub(crate) fn size(&self) -> usize {
        PACKET_HEADER + CHUNK_HEADER + GAP_SIZE * self.gaps.len()
    }
}

struct Chunk {
    fragment: Fragment,
    sent_at: u64,
    transmissions: u32,
    misses: u8,
    acked: bool,
    marked: bool,
}

struct Bundle {
    chunks: Vec<(u64, Fragment)>,
    size: usize,
}

impl Bundle {
    fn new() -> Bundle {
        Bundle {
            chunks: Vec::new(),
            size: PACKET_HEADER,
        }
    }

    fn fits(&self, fragment: &Fragment) -> bool {
        self.size + CHUNK_HEADER + fragment.data.len() <= MTU
    }

    fn push(&mut self, tsn: u64, fragment: Fragment) {
        self.size += CHUNK_HEADER + fragment.data.len();
        self.chunks.push((tsn, fragment));
    }

    fn flush(&mut self, out: &mut Vec<DataPacket>) {
        let full = std::mem::replace(self, Bundle::new());
        if !full.chunks.is_empty() {
            out.push(DataPacket {
                chunks: full.chunks,
            });
        }
    }
}

#[derive(Default)]
pub(crate) struct Outgoing {
    pub(crate) data: Vec<DataPacket>,
    pub(crate) fast: Vec<FastPacket>,
}

pub(crate) struct Sender {
    fast: FastFlight,
    pending: VecDeque<Fragment>,
    flight: VecDeque<Chunk>,
    acked_next: u64,
    flight_bytes: usize,
    unacked: usize,
    marked: usize,
    window: usize,
    slow_start_threshold: usize,
    partial_acked: usize,
    round_trip: Option<(f64, f64)>,
    timeout_us: u64,
    measure_from: u64,
    recovery_exit: Option<u64>,
    generation: u64,
    running: Option<u64>,
    armed: Option<(u64, u64)>,
}

impl Sender {
    pub(crate) fn new() -> Sender {
        Sender {
            fast: FastFlight::default(),
            pending: VecDeque::new(),
            flight: VecDeque::new(),
            acked_next: 0,
            flight_bytes: 0,
            unacked: 0,
            marked: 0,
            window: INITIAL_WINDOW,
            slow_start_threshold: INITIAL_SSTHRESH,
            partial_acked: 0,
            round_trip: None,
            timeout_us: MIN_RTO_US,
            measure_from: 0,
            recovery_exit: None,
            generation: 0,
            running: None,
            armed: None,
        }
    }

    pub(crate) fn take_timer(&mut self) -> Option<(u64, u64)> {
        self.armed.take()
    }

    pub(crate) fn send(&mut self, now: u64, message: &[u8]) -> Outgoing {
        let mut pieces = message.chunks(MAX_CHUNK).peekable();
        while let Some(piece) = pieces.next() {
            self.pending.push_back(Fragment {
                data: Rc::from(piece),
                ends_message: pieces.peek().is_none(),
            });
        }
        let mut out = Outgoing::default();
        self.send_pending(now, &mut out.data);
        out
    }

    pub(crate) fn send_once(&mut self, now: u64, payload: &[u8]) -> Outgoing {
        self.fast.queue(payload);
        let mut out = Outgoing::default();
        self.release_fast(now, &mut out.fast);
        out
    }

    pub(crate) fn on_fast_ack(&mut self, now: u64, sent_at: u64, upto: u64) -> Outgoing {
        let mut out = Outgoing::default();
        self.observe_round_trip(now - sent_at);
        let acked = self.fast.acknowledge(upto);
        if acked == 0 {
            return out;
        }
        if self.unacked == 0 {
            self.restart_timer(now);
        }
        self.grow_window(acked);
        self.release_fast(now, &mut out.fast);
        self.send_pending(now, &mut out.data);
        out
    }

    fn release_fast(&mut self, now: u64, out: &mut Vec<FastPacket>) {
        while let Some(bytes) = self.fast.next_size()
            && self.has_room(bytes)
        {
            out.extend(self.fast.launch(now));
        }
        if !self.fast.is_empty() && self.running.is_none() {
            self.start_timer(now);
        }
    }

    fn has_room(&self, bytes: usize) -> bool {
        let in_flight = self.flight_bytes + self.fast.bytes();
        in_flight == 0 || in_flight + bytes <= self.window
    }

    fn awaits_acks(&self) -> bool {
        self.unacked > 0 || !self.fast.is_empty()
    }

    pub(crate) fn on_timeout(&mut self, now: u64, generation: u64) -> Outgoing {
        let mut out = Outgoing::default();
        if self.running != Some(generation) {
            return out;
        }
        self.running = None;
        if !self.awaits_acks() {
            return out;
        }
        self.fast.abandon();
        self.timeout_us = (self.timeout_us * 2).min(MAX_RTO_US);
        self.slow_start_threshold = (self.window / 2).max(MIN_SSTHRESH);
        self.window = MTU;
        for chunk in self.flight.iter_mut().filter(|chunk| !chunk.acked) {
            chunk.marked = true;
        }
        self.marked = self.unacked;
        let mut bundle = Bundle::new();
        for (tsn, chunk) in (self.acked_next..).zip(self.flight.iter_mut()) {
            if !chunk.marked {
                continue;
            }
            if !bundle.fits(&chunk.fragment) {
                break;
            }
            chunk.marked = false;
            chunk.transmissions += 1;
            self.marked -= 1;
            bundle.push(tsn, chunk.fragment.clone());
        }
        bundle.flush(&mut out.data);
        self.release_fast(now, &mut out.fast);
        self.send_pending(now, &mut out.data);
        if self.awaits_acks() && self.running.is_none() {
            self.start_timer(now);
        }
        out
    }

    pub(crate) fn on_sack(&mut self, now: u64, sack: &Sack) -> Outgoing {
        let mut out = Outgoing::default();
        if sack.next < self.acked_next {
            return out;
        }
        let advanced = sack.next > self.acked_next;
        let next_tsn = self.acked_next + self.flight.len() as u64;
        let mut acked_bytes = 0;
        let mut highest = sack.next.saturating_sub(1);
        while self.acked_next < sack.next {
            let Some(chunk) = self.flight.pop_front() else {
                break;
            };
            let tsn = self.acked_next;
            self.acked_next += 1;
            if !chunk.acked {
                acked_bytes += self.release(&chunk);
                self.sample(now, tsn, next_tsn, chunk.sent_at, chunk.transmissions);
            }
            if self.recovery_exit == Some(tsn) {
                self.recovery_exit = None;
            }
        }
        for &(first, last) in &sack.gaps {
            for tsn in first.max(self.acked_next)..=last {
                let index = (tsn - self.acked_next) as usize;
                let Some(chunk) = self.flight.get_mut(index).filter(|chunk| !chunk.acked) else {
                    continue;
                };
                chunk.acked = true;
                let marked = std::mem::take(&mut chunk.marked);
                let bytes = chunk.fragment.data.len();
                let (sent_at, transmissions) = (chunk.sent_at, chunk.transmissions);
                acked_bytes += bytes;
                self.flight_bytes -= bytes;
                self.unacked -= 1;
                self.marked -= usize::from(marked);
                self.sample(now, tsn, next_tsn, sent_at, transmissions);
                highest = highest.max(tsn);
            }
        }
        if advanced {
            self.restart_timer(now);
            self.grow_window(acked_bytes);
        }
        let retransmit_fast = self.count_misses(advanced, highest, next_tsn);
        self.send_marked(&mut out.data);
        self.release_fast(now, &mut out.fast);
        self.send_pending(now, &mut out.data);
        if retransmit_fast {
            self.send_fast(&mut out.data);
        }
        if self.awaits_acks() && self.running.is_none() {
            self.start_timer(now);
        }
        out
    }

    fn release(&mut self, chunk: &Chunk) -> usize {
        let bytes = chunk.fragment.data.len();
        self.flight_bytes -= bytes;
        self.unacked -= 1;
        self.marked -= usize::from(chunk.marked);
        bytes
    }

    fn sample(&mut self, now: u64, tsn: u64, next_tsn: u64, sent_at: u64, transmissions: u32) {
        if transmissions != 1 || tsn < self.measure_from {
            return;
        }
        self.measure_from = next_tsn;
        self.observe_round_trip(now - sent_at);
    }

    pub(crate) fn observe_round_trip(&mut self, elapsed: u64) {
        let sample = elapsed as f64;
        let (smoothed, variation) = match self.round_trip {
            None => (sample, sample / 2.0),
            Some((smoothed, variation)) => (
                (7.0 * smoothed + sample) / 8.0,
                (3.0 * variation + (smoothed - sample).abs()) / 4.0,
            ),
        };
        self.round_trip = Some((smoothed, variation));
        self.timeout_us = ((smoothed + 4.0 * variation) as u64).clamp(MIN_RTO_US, MAX_RTO_US);
    }

    fn start_timer(&mut self, now: u64) {
        self.generation += 1;
        self.running = Some(self.generation);
        self.armed = Some((now + self.timeout_us, self.generation));
    }

    fn restart_timer(&mut self, now: u64) {
        if self.awaits_acks() {
            self.start_timer(now);
        } else {
            self.running = None;
            self.armed = None;
        }
    }

    fn grow_window(&mut self, acked_bytes: usize) {
        let waiting = !self.pending.is_empty() || self.fast.is_waiting();
        if self.window <= self.slow_start_threshold {
            if waiting && self.recovery_exit.is_none() {
                self.window += acked_bytes.min(self.window);
            }
        } else {
            self.partial_acked += acked_bytes;
            if waiting && self.partial_acked >= self.window {
                self.partial_acked -= self.window;
                self.window += MTU;
            }
        }
    }

    fn count_misses(&mut self, advanced: bool, highest: u64, next_tsn: u64) -> bool {
        let mut retransmit = false;
        if self.recovery_exit.is_none() || advanced {
            let bound = if self.recovery_exit.is_none() {
                highest
            } else {
                next_tsn
            };
            let below = bound.saturating_sub(self.acked_next) as usize;
            for chunk in self.flight.iter_mut().take(below) {
                if chunk.acked || chunk.misses >= FAST_RETRANSMIT_MISSES {
                    continue;
                }
                chunk.misses += 1;
                if chunk.misses == FAST_RETRANSMIT_MISSES && self.recovery_exit.is_none() {
                    self.recovery_exit = Some(highest);
                    self.slow_start_threshold = (self.window / 2).max(MIN_SSTHRESH);
                    self.window = self.slow_start_threshold;
                    self.partial_acked = 0;
                    retransmit = true;
                }
            }
        }
        retransmit || (self.recovery_exit.is_some() && advanced)
    }

    fn send_marked(&mut self, out: &mut Vec<DataPacket>) {
        if self.marked == 0 {
            return;
        }
        let mut budget_used = 0;
        let mut bundle = Bundle::new();
        for (tsn, chunk) in (self.acked_next..).zip(self.flight.iter_mut()) {
            if !chunk.marked {
                continue;
            }
            let bytes = chunk.fragment.data.len();
            if budget_used > 0 && budget_used + bytes > self.window {
                break;
            }
            budget_used += bytes;
            chunk.marked = false;
            chunk.transmissions += 1;
            self.marked -= 1;
            if !bundle.fits(&chunk.fragment) {
                bundle.flush(out);
            }
            bundle.push(tsn, chunk.fragment.clone());
        }
        bundle.flush(out);
    }

    fn send_pending(&mut self, now: u64, out: &mut Vec<DataPacket>) {
        if self.marked > 0 {
            return;
        }
        while let Some(fragment) = self.pending.front() {
            let bytes = fragment.data.len();
            if !self.has_room(bytes) {
                break;
            }
            let Some(fragment) = self.pending.pop_front() else {
                break;
            };
            let tsn = self.acked_next + self.flight.len() as u64;
            out.push(DataPacket {
                chunks: vec![(tsn, fragment.clone())],
            });
            self.flight.push_back(Chunk {
                fragment,
                sent_at: now,
                transmissions: 1,
                misses: 0,
                acked: false,
                marked: false,
            });
            self.flight_bytes += bytes;
            self.unacked += 1;
            if self.running.is_none() {
                self.start_timer(now);
            }
        }
    }

    fn send_fast(&mut self, out: &mut Vec<DataPacket>) {
        let mut bundle = Bundle::new();
        for (tsn, chunk) in (self.acked_next..).zip(self.flight.iter_mut()) {
            if chunk.acked || chunk.transmissions != 1 || chunk.misses < FAST_RETRANSMIT_MISSES {
                continue;
            }
            if !bundle.fits(&chunk.fragment) {
                break;
            }
            chunk.transmissions += 1;
            self.marked -= usize::from(chunk.marked);
            chunk.marked = false;
            bundle.push(tsn, chunk.fragment.clone());
        }
        bundle.flush(out);
    }
}

pub(crate) enum Acknowledgment {
    Now(Sack),
    Later(u64),
}

pub(crate) struct Receiver {
    next: u64,
    held: BTreeMap<u64, Fragment>,
    message: Vec<u8>,
    generation: u64,
    waiting: Option<u64>,
}

impl Receiver {
    pub(crate) fn new() -> Receiver {
        Receiver {
            next: 0,
            held: BTreeMap::new(),
            message: Vec::new(),
            generation: 0,
            waiting: None,
        }
    }

    pub(crate) fn on_data(
        &mut self,
        packet: DataPacket,
        delivered: &mut Vec<Vec<u8>>,
    ) -> Acknowledgment {
        let mut duplicate = false;
        for (tsn, fragment) in packet.chunks {
            if tsn < self.next || self.held.insert(tsn, fragment).is_some() {
                duplicate = true;
            }
        }
        while let Some(fragment) = self.held.remove(&self.next) {
            self.next += 1;
            self.message.extend_from_slice(&fragment.data);
            if fragment.ends_message {
                delivered.push(std::mem::take(&mut self.message));
            }
        }
        if duplicate || !self.held.is_empty() || self.waiting.is_some() {
            self.waiting = None;
            Acknowledgment::Now(self.sack())
        } else {
            self.generation += 1;
            self.waiting = Some(self.generation);
            Acknowledgment::Later(self.generation)
        }
    }

    pub(crate) fn on_ack_timeout(&mut self, generation: u64) -> Option<Sack> {
        if self.waiting != Some(generation) {
            return None;
        }
        self.waiting = None;
        Some(self.sack())
    }

    fn sack(&self) -> Sack {
        let mut gaps: Vec<(u64, u64)> = Vec::new();
        for &tsn in self.held.keys() {
            let full = gaps.len() == MAX_GAPS;
            match gaps.last_mut() {
                Some((_, last)) if *last + 1 == tsn => *last = tsn,
                _ if full => break,
                _ => gaps.push((tsn, tsn)),
            }
        }
        Sack {
            next: self.next,
            gaps,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chunk_acknowledged_by_a_gap_is_never_sent_again() {
        let mut sender = Sender::new();
        sender.send(0, &vec![7; 3 * MAX_CHUNK]);
        let (at, generation) = sender.take_timer().expect("timer");
        sender.on_timeout(at, generation);
        let sent = sender.on_sack(
            at + 1,
            &Sack {
                next: 0,
                gaps: vec![(1, 1)],
            },
        );
        let numbers: Vec<u64> = sent
            .data
            .iter()
            .flat_map(|packet| packet.chunks.iter().map(|(tsn, _)| *tsn))
            .collect();
        assert_eq!(numbers, [2]);
    }
}
