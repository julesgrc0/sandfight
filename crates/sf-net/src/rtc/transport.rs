use super::core::{BackendCommand, BackendEvent, RtcCore};
use crate::{PeerId, Transport, TransportEvent};

pub trait Backend {
    fn execute(&mut self, command: BackendCommand);
    fn poll(&mut self, out: &mut Vec<BackendEvent>);
    fn now_ms(&self) -> u64;
}

pub struct RtcTransport<B: Backend> {
    core: RtcCore,
    backend: B,
}

impl<B: Backend> RtcTransport<B> {
    pub fn new(mut core: RtcCore, mut backend: B) -> RtcTransport<B> {
        for command in core.start(backend.now_ms()) {
            backend.execute(command);
        }
        RtcTransport { core, backend }
    }

    pub fn set_accepting(&mut self, accepting: bool) {
        let commands = self.core.set_accepting(accepting);
        self.execute_all(commands);
    }

    fn execute_all(&mut self, commands: Vec<BackendCommand>) {
        for command in commands {
            self.backend.execute(command);
        }
    }
}

impl<B: Backend> Transport for RtcTransport<B> {
    fn poll(&mut self, out: &mut Vec<TransportEvent>) {
        let mut incoming = Vec::new();
        self.backend.poll(&mut incoming);
        let now_ms = self.backend.now_ms();
        for event in incoming {
            let commands = self.core.handle(event, now_ms);
            self.execute_all(commands);
        }
        let commands = self.core.tick(now_ms);
        self.execute_all(commands);
        out.extend(self.core.drain_events());
    }

    fn send(&mut self, to: PeerId, payload: &[u8]) {
        let commands = self.core.send(to, payload);
        self.execute_all(commands);
    }

    fn send_fast(&mut self, to: PeerId, payload: &[u8]) {
        if let Some(command) = self.core.send_fast(to, payload) {
            self.backend.execute(command);
        }
    }

    fn disconnect(&mut self, peer: PeerId) {
        let commands = self.core.disconnect(peer);
        self.execute_all(commands);
    }

    fn peers(&self) -> Vec<PeerId> {
        self.core.peers()
    }
}
