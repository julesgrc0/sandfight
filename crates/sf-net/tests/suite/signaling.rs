use proptest::prelude::*;
use serde_json::{Value, json};
use sf_net::{
    RelayKind, ServerMessage, SignalError, SignalEvent, SignalMetadata, SignalPayload, SignalState,
    SignalingClient, SignalingServer, encode_heartbeat, encode_relay, parse_server_message,
    reconnect_delay_ms,
};

const SDP: &str = "v=0\r\no=- 1 2 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\n";

fn payload(sdp: &str, name: Option<&str>) -> SignalPayload {
    SignalPayload {
        sdp: sdp.to_string(),
        connection_id: "dc_uf0ktdm8".to_string(),
        metadata: SignalMetadata {
            v: 1,
            name: name.map(str::to_string),
        },
    }
}

fn as_json(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn server(host: &str, port: u16, secure: bool) -> SignalingServer {
    SignalingServer {
        host: host.to_string(),
        port,
        secure,
        path: "/".to_string(),
        key: "peerjs".to_string(),
    }
}

#[test]
fn websocket_urls() {
    assert_eq!(
        SignalingServer::public_cloud().websocket_url("sandfight-v1-K7Q2PX", "tok123"),
        "wss://0.peerjs.com/peerjs?key=peerjs&id=sandfight-v1-K7Q2PX&token=tok123&version=1.5.4"
    );
    assert_eq!(
        SignalingServer::local(9000).websocket_url("a", "t"),
        "ws://127.0.0.1:9000/peerjs?key=peerjs&id=a&token=t&version=1.5.4"
    );
    assert_eq!(
        SignalingServer::local(9000).websocket_url("a b&c", "\u{e9}"),
        "ws://127.0.0.1:9000/peerjs?key=peerjs&id=a%20b%26c&token=%C3%A9&version=1.5.4"
    );
}

#[test]
fn server_spec_parse_and_roundtrip() {
    let cases = [
        ("wss://example.com", server("example.com", 443, true)),
        ("wss://example.com:8443", server("example.com", 8443, true)),
        ("ws://example.com", server("example.com", 80, false)),
        ("ws://example.com:9000", server("example.com", 9000, false)),
        ("localhost:9000", server("localhost", 9000, false)),
        ("example.com:443", server("example.com", 443, true)),
        ("example.com", server("example.com", 443, true)),
    ];
    for (spec, expected) in cases {
        let parsed = SignalingServer::parse(spec).unwrap();
        assert_eq!(parsed, expected, "{spec}");
        assert_eq!(SignalingServer::parse(&parsed.spec()).unwrap(), parsed);
    }
    assert_eq!(
        SignalingServer::parse(&SignalingServer::public_cloud().spec()).unwrap(),
        SignalingServer::public_cloud()
    );
    assert_eq!(
        SignalingServer::parse(&SignalingServer::local(9000).spec()).unwrap(),
        SignalingServer::local(9000)
    );
    for bad in [
        "",
        "ws://",
        "host:port",
        "host:99999",
        "a b",
        "wss://host/path",
        ":80",
    ] {
        assert!(
            matches!(SignalingServer::parse(bad), Err(SignalError::BadServer(_))),
            "{bad}"
        );
    }
}

#[test]
fn parse_server_messages() {
    assert_eq!(
        parse_server_message(r#"{"type":"OPEN"}"#),
        Ok(ServerMessage::Open)
    );
    assert_eq!(
        parse_server_message(r#"{"type":"ID-TAKEN","payload":{"msg":"ID is taken"}}"#),
        Ok(ServerMessage::IdTaken)
    );
    assert_eq!(
        parse_server_message(r#"{"type":"ERROR","payload":{"msg":"Invalid key provided"}}"#),
        Ok(ServerMessage::Error("Invalid key provided".to_string()))
    );
    assert_eq!(
        parse_server_message(
            r#"{"type":"INVALID-ID","payload":{"msg":"ID is required and cannot be 'null'"}}"#
        ),
        Ok(ServerMessage::Error(
            "ID is required and cannot be 'null'".to_string()
        ))
    );
    let offer = json!({
        "dst": "host",
        "payload": {
            "connectionId": "dc_uf0ktdm8",
            "label": "dc_uf0ktdm8",
            "metadata": {"game": "sandfight", "list": [1, 2, 3], "nested": {"ok": true}, "v": 1},
            "reliable": true,
            "sdp": {"sdp": SDP, "type": "offer"},
            "serialization": "binary",
            "type": "data"
        },
        "src": "joiner",
        "type": "OFFER"
    });
    assert_eq!(
        parse_server_message(&offer.to_string()),
        Ok(ServerMessage::Relay {
            kind: RelayKind::Offer,
            src: "joiner".to_string(),
            payload: payload(SDP, None),
        })
    );
    let answer = json!({
        "dst": "joiner",
        "payload": {
            "connectionId": "dc_uf0ktdm8",
            "metadata": {"v": 1, "name": "Hote"},
            "sdp": {"sdp": SDP, "type": "answer"},
            "type": "data"
        },
        "src": "host",
        "type": "ANSWER"
    });
    assert_eq!(
        parse_server_message(&answer.to_string()),
        Ok(ServerMessage::Relay {
            kind: RelayKind::Answer,
            src: "host".to_string(),
            payload: payload(SDP, Some("Hote")),
        })
    );
    assert_eq!(
        parse_server_message(r#"{"type":"EXPIRE","dst":"joiner","src":"sandfight-v1-K7Q2PX"}"#),
        Ok(ServerMessage::Expire {
            src: "sandfight-v1-K7Q2PX".to_string()
        })
    );
    let wrong_sdp_type = json!({
        "payload": {"connectionId": "c", "sdp": {"sdp": SDP, "type": "answer"}},
        "src": "joiner",
        "type": "OFFER"
    });
    let no_connection_id = json!({
        "payload": {"sdp": {"sdp": SDP, "type": "offer"}},
        "src": "joiner",
        "type": "OFFER"
    });
    for ignored in [
        r#"{"type":"CANDIDATE","src":"a","payload":{}}"#.to_string(),
        r#"{"type":"LEAVE","src":"a"}"#.to_string(),
        r#"{"type":"HEARTBEAT"}"#.to_string(),
        r#"{"type":"SOMETHING-ELSE"}"#.to_string(),
        wrong_sdp_type.to_string(),
        no_connection_id.to_string(),
    ] {
        assert_eq!(
            parse_server_message(&ignored),
            Ok(ServerMessage::Ignored),
            "{ignored}"
        );
    }
    for malformed in ["{", "", "[1,2]", "\"OPEN\"", "42"] {
        assert_eq!(
            parse_server_message(malformed),
            Err(SignalError::Malformed),
            "{malformed}"
        );
    }
}

#[test]
fn relay_frames_match_peerjs_shape() {
    let offer = encode_relay(RelayKind::Offer, "host", &payload(SDP, Some("Zoe"))).unwrap();
    assert_eq!(
        as_json(&offer),
        json!({
            "type": "OFFER",
            "dst": "host",
            "payload": {
                "sdp": {"type": "offer", "sdp": SDP},
                "type": "data",
                "connectionId": "dc_uf0ktdm8",
                "label": "sandfight",
                "serialization": "binary",
                "reliable": true,
                "metadata": {"v": 1, "name": "Zoe"}
            }
        })
    );
    let answer = encode_relay(RelayKind::Answer, "joiner", &payload(SDP, None)).unwrap();
    assert_eq!(
        as_json(&answer),
        json!({
            "type": "ANSWER",
            "dst": "joiner",
            "payload": {
                "sdp": {"type": "answer", "sdp": SDP},
                "type": "data",
                "connectionId": "dc_uf0ktdm8",
                "metadata": {"v": 1}
            }
        })
    );
    assert_eq!(as_json(&encode_heartbeat()), json!({"type": "HEARTBEAT"}));
}

#[test]
fn relay_roundtrip_with_unicode_name() {
    let sdp = format!("v=0\r\n{}", "a=x\r\n".repeat(800));
    assert!(sdp.chars().count() >= 4000);
    let original = payload(&sdp, Some("Zo\u{e9} l'artilleuse \u{e7}"));
    for (kind, frame_type) in [(RelayKind::Offer, "OFFER"), (RelayKind::Answer, "ANSWER")] {
        let encoded = encode_relay(kind, "host", &original).unwrap();
        let mut frame = as_json(&encoded);
        let object = frame.as_object_mut().unwrap();
        let destination = object.remove("dst").unwrap();
        object.insert("src".to_string(), destination);
        assert_eq!(object["type"], frame_type);
        assert_eq!(
            parse_server_message(&frame.to_string()),
            Ok(ServerMessage::Relay {
                kind,
                src: "host".to_string(),
                payload: original.clone(),
            })
        );
    }
}

#[test]
fn oversize_relay_is_refused() {
    let result = encode_relay(
        RelayKind::Offer,
        "host",
        &payload(&"a".repeat(20_000), None),
    );
    assert!(matches!(result, Err(SignalError::TooLarge(size)) if size > 20_000));
}

#[test]
fn reconnect_backoff() {
    assert_eq!(reconnect_delay_ms(0), 1000);
    assert_eq!(reconnect_delay_ms(1), 2000);
    assert_eq!(reconnect_delay_ms(2), 4000);
    assert_eq!(reconnect_delay_ms(6), 60_000);
    assert_eq!(reconnect_delay_ms(u32::MAX), 60_000);
}

fn client() -> SignalingClient {
    SignalingClient::new(
        SignalingServer::local(9000),
        "sandfight-v1-K7Q2PX".to_string(),
        "tok".to_string(),
    )
}

#[test]
fn client_state_machine() {
    let mut client = client();
    assert_eq!(client.peer_id(), "sandfight-v1-K7Q2PX");
    assert_eq!(
        client.url(),
        "ws://127.0.0.1:9000/peerjs?key=peerjs&id=sandfight-v1-K7Q2PX&token=tok&version=1.5.4"
    );
    assert_eq!(client.state(), &SignalState::Connecting);
    assert_eq!(client.heartbeat_due(10_000), None);
    assert_eq!(
        client.on_text(r#"{"type":"OPEN"}"#),
        vec![SignalEvent::Ready]
    );
    assert_eq!(client.state(), &SignalState::Open);
    assert_eq!(client.heartbeat_due(1000), None);
    assert_eq!(client.heartbeat_due(5999), None);
    assert_eq!(client.heartbeat_due(6000), Some(encode_heartbeat()));
    assert_eq!(client.heartbeat_due(6001), None);
    assert_eq!(client.heartbeat_due(11_001), Some(encode_heartbeat()));

    let offer = json!({
        "payload": {"connectionId": "c", "sdp": {"sdp": SDP, "type": "offer"}},
        "src": "joiner",
        "type": "OFFER"
    });
    let events = client.on_text(&offer.to_string());
    assert_eq!(events.len(), 1);
    assert!(
        matches!(&events[0], SignalEvent::Relay { kind: RelayKind::Offer, src, .. } if src == "joiner")
    );
    assert_eq!(
        client.on_text(r#"{"type":"EXPIRE","dst":"x","src":"gone"}"#),
        vec![SignalEvent::Expired("gone".to_string())]
    );
    assert!(client.on_text("garbage").is_empty());
    assert!(client.on_text(r#"{"type":"LEAVE"}"#).is_empty());
    assert_eq!(
        client.relay(RelayKind::Answer, "joiner", &payload(SDP, None)),
        encode_relay(RelayKind::Answer, "joiner", &payload(SDP, None))
    );
}

#[test]
fn id_taken_and_invalid_id_fail_client() {
    let mut taken = client();
    let events = taken.on_text(r#"{"type":"ID-TAKEN","payload":{"msg":"ID is taken"}}"#);
    assert!(matches!(events.as_slice(), [SignalEvent::Failed(_)]));
    assert!(matches!(taken.state(), SignalState::Failed(_)));
    assert_eq!(taken.heartbeat_due(0), None);
    assert_eq!(taken.heartbeat_due(10_000), None);

    let mut invalid = client();
    let events = invalid.on_text(r#"{"type":"INVALID-ID","payload":{"msg":"ID is required"}}"#);
    assert_eq!(
        events,
        vec![SignalEvent::Failed("ID is required".to_string())]
    );
    assert_eq!(
        invalid.state(),
        &SignalState::Failed("ID is required".to_string())
    );
}

proptest! {
    #[test]
    fn parsers_never_panic(text in ".*") {
        let _ = parse_server_message(&text);
        let _ = SignalingServer::parse(&text);
    }
}
