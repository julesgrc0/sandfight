pub type LinkId = u32;

pub const MAX_NEARBY_GUESTS: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RadioCommand {
    Host { card: Vec<u8> },
    StopHosting,
    Scan,
    StopScan,
    Connect { link: LinkId, place: String },
    Send { link: LinkId, frame: Vec<u8> },
    Close { link: LinkId },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RadioEvent {
    Seen { place: String },
    Found { place: String, card: Vec<u8> },
    Opened { link: LinkId, room: usize },
    Frame { link: LinkId, frame: Vec<u8> },
    Full { link: LinkId },
    Closed { link: LinkId },
    Failed(String),
}

pub trait Radio {
    fn execute(&mut self, command: RadioCommand);
    fn poll(&mut self, out: &mut Vec<RadioEvent>);
    fn now_ms(&self) -> u64;
}
