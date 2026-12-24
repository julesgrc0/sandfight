use crate::{Config, Name, Recent, Recording, Track};

#[must_use]
pub struct Span;

#[must_use]
pub struct Phase;

#[must_use]
pub struct Pause;

impl Phase {
    #[inline(always)]
    pub fn next(&mut self, _name: Name) {}
}

#[inline(always)]
pub fn start(_config: Config) {}

#[inline(always)]
pub fn stop() -> Option<Recording> {
    None
}

#[inline(always)]
pub fn snapshot() -> Option<Recording> {
    None
}

#[inline(always)]
pub fn now() -> Option<u64> {
    None
}

#[inline(always)]
pub fn frame(_number: u32) -> Span {
    Span
}

#[inline(always)]
pub fn span(_name: Name) -> Span {
    Span
}

#[inline(always)]
pub fn span_on(_track: Track, _name: Name) -> Span {
    Span
}

#[inline(always)]
pub fn phase(_name: Name) -> Phase {
    Phase
}

#[inline(always)]
pub fn counter(_name: Name, _value: u32) {}

#[inline(always)]
pub fn counter_on(_track: Track, _name: Name, _value: u32) {}

#[inline(always)]
pub fn mark(_name: Name, _value: u32) {}

#[inline(always)]
pub fn mark_on(_track: Track, _name: Name, _value: u32) {}

#[inline(always)]
pub fn interval(_track: Track, _name: Name, _start_ns: u64, _end_ns: u64) {}

#[inline(always)]
pub fn pause() -> Pause {
    Pause
}

#[inline(always)]
pub fn recent() -> Recent {
    Recent::default()
}

#[cfg(test)]
mod tests {
    use std::mem::{needs_drop, size_of};

    use super::*;

    fn clock() -> u64 {
        1
    }

    #[test]
    fn idle_probes_take_no_room() {
        assert_eq!(size_of::<Span>(), 0);
        assert_eq!(size_of::<Phase>(), 0);
        assert_eq!(size_of::<Pause>(), 0);
        assert!(!needs_drop::<Span>());
        assert!(!needs_drop::<Phase>());
        assert!(!needs_drop::<Pause>());
    }

    #[test]
    fn idle_probes_record_nothing() {
        start(Config {
            capacity: 8,
            clock,
            tracks: Track::ALL,
        });
        let _frame = frame(1);
        let _span = span(Name::Tick);
        let _other = span_on(Track::peer(1), Name::Tick);
        let mut step = phase(Name::Inputs);
        step.next(Name::Ticks);
        let _pause = pause();
        counter(Name::DrawCommands, 1);
        counter_on(Track::RENDER, Name::DrawCommands, 1);
        mark(Name::TickNumber, 1);
        mark_on(Track::SIMULATION, Name::TickNumber, 1);
        interval(Track::NETWORK, Name::Stall, 1, 2);
        assert_eq!(recent(), Recent::default());
        assert_eq!(now(), None);
        assert!(snapshot().is_none());
        assert!(stop().is_none());
    }
}
