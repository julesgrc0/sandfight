use sf_net::{PeerId, Transport, TransportEvent};
use sf_session::{ClientPhase, ClientSession};

struct FailingTransport {
    reason: String,
    sent: bool,
}

impl Transport for FailingTransport {
    fn poll(&mut self, out: &mut Vec<TransportEvent>) {
        if !self.sent {
            self.sent = true;
            out.push(TransportEvent::Failed(self.reason.clone()));
        }
    }

    fn send(&mut self, _to: PeerId, _payload: &[u8]) {}

    fn send_fast(&mut self, _to: PeerId, _payload: &[u8]) {}

    fn disconnect(&mut self, _peer: PeerId) {}

    fn peers(&self) -> Vec<PeerId> {
        Vec::new()
    }
}

#[test]
fn transport_failure_ends_connecting_with_the_reason() {
    let transport = FailingTransport {
        reason: "salon introuvable".to_string(),
        sent: false,
    };
    let mut client = ClientSession::new(transport, "Joueur");
    assert_eq!(client.phase(), &ClientPhase::Connecting);
    client.update(16);
    assert_eq!(
        client.phase(),
        &ClientPhase::Failed("salon introuvable".to_string())
    );
    client.update(32);
    assert_eq!(
        client.phase(),
        &ClientPhase::Failed("salon introuvable".to_string())
    );
}
