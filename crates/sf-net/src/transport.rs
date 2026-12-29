pub type PeerId = u16;

pub const HOST: PeerId = 0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransportEvent {
    Connected(PeerId),
    Disconnected(PeerId),
    Message(PeerId, Vec<u8>),
    Failed(String),
}

pub trait Transport {
    fn poll(&mut self, out: &mut Vec<TransportEvent>);
    fn send(&mut self, to: PeerId, payload: &[u8]);
    fn send_fast(&mut self, to: PeerId, payload: &[u8]);
    fn disconnect(&mut self, peer: PeerId);
    fn peers(&self) -> Vec<PeerId>;
    fn set_open(&mut self, _open: bool) {}
}
