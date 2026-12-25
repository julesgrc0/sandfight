#[cfg(any(debug_assertions, feature = "profile"))]
mod active;
mod catalogue;
mod event;
#[cfg(any(test, not(any(debug_assertions, feature = "profile"))))]
mod idle;
mod recording;
mod timeline;

#[cfg(any(debug_assertions, feature = "profile"))]
pub use active::{
    Pause, Phase, Span, counter, counter_on, frame, interval, mark, mark_on, now, pause, phase,
    recent, snapshot, span, span_on, start, stop,
};
pub use catalogue::{CATALOGUE, Entry, Name, Shape, Track};
pub use event::Event;
#[cfg(not(any(debug_assertions, feature = "profile")))]
pub use idle::{
    Pause, Phase, Span, counter, counter_on, frame, interval, mark, mark_on, now, pause, phase,
    recent, snapshot, span, span_on, start, stop,
};
pub use recording::{NameInfo, ParseError, Recording};
pub use timeline::{Frame, Interval, Sample, Slice, Timeline};

pub const ENABLED: bool = cfg!(any(debug_assertions, feature = "profile"));
pub const FRAME_BUDGET_NS: u64 = 16_666_667;
pub const RECENT_FRAMES: usize = 120;

pub struct Config {
    pub capacity: usize,
    pub clock: fn() -> u64,
    pub tracks: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Recent {
    pub work_ns: Vec<u64>,
    pub late: Option<LateFrame>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LateFrame {
    pub number: u32,
    pub work_ns: u64,
    pub name: Name,
    pub own_ns: u64,
}
