pub(crate) const SPAN: u8 = 0;
pub(crate) const LONG_SPAN: u8 = 1;
pub(crate) const INTERVAL: u8 = 2;
pub(crate) const LONG_INTERVAL: u8 = 3;
pub(crate) const COUNTER: u8 = 4;
pub(crate) const MARK: u8 = 5;
pub(crate) const FRAME_START: u8 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub at_ns: u64,
    pub value: u32,
    pub name: u16,
    pub track: u8,
    pub kind: u8,
}

impl Event {
    pub(crate) fn sort_of(&self) -> u8 {
        self.kind & 0x0f
    }

    pub(crate) fn depth(&self) -> u8 {
        self.kind >> 4
    }

    pub(crate) fn duration_ns(&self) -> u64 {
        match self.sort_of() {
            SPAN | INTERVAL => u64::from(self.value),
            LONG_SPAN | LONG_INTERVAL => u64::from(self.value) * 1_000,
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_take_sixteen_bytes() {
        assert_eq!(std::mem::size_of::<Event>(), 16);
    }
}
