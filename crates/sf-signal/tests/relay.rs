use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use sf_net::{
    RelayKind, SignalEvent, SignalMetadata, SignalPayload, SignalingClient, SignalingServer,
};
use sf_signal::{ServerConfig, serve};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::{sleep, timeout};
use tokio_tungstenite::tungstenite::Error as WsError;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, client_async, connect_async};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

const SDP: &str = "v=0\r\no=- 1 2 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\n";
const OPEN: &str = r#"{"type":"OPEN"}"#;
const WAIT: Duration = Duration::from_secs(2);

async fn start_with(config: ServerConfig) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(serve(listener, config));
    port
}

async fn start() -> u16 {
    start_with(ServerConfig::default()).await
}

fn url(port: u16, id: &str, token: &str) -> String {
    format!("ws://127.0.0.1:{port}/peerjs?key=peerjs&id={id}&token={token}&version=1.5.4")
}

async fn connect(port: u16, id: &str, token: &str) -> Ws {
    connect_async(url(port, id, token)).await.unwrap().0
}

async fn next_message(ws: &mut Ws) -> Message {
    timeout(WAIT, ws.next()).await.unwrap().unwrap().unwrap()
}

async fn next_text(ws: &mut Ws) -> String {
    match next_message(ws).await {
        Message::Text(text) => text.as_str().to_string(),
        other => panic!("expected text, got {other:?}"),
    }
}

async fn next_json(ws: &mut Ws) -> Value {
    serde_json::from_str(&next_text(ws).await).unwrap()
}

async fn open(port: u16, id: &str, token: &str) -> Ws {
    let mut ws = connect(port, id, token).await;
    assert_eq!(next_text(&mut ws).await, OPEN);
    ws
}

async fn expect_close(ws: &mut Ws, code: CloseCode) {
    match next_message(ws).await {
        Message::Close(Some(frame)) => assert_eq!(frame.code, code),
        other => panic!("expected close, got {other:?}"),
    }
}

async fn expect_silence(ws: &mut Ws, millis: u64) {
    assert!(
        timeout(Duration::from_millis(millis), ws.next())
            .await
            .is_err()
    );
}

async fn send(ws: &mut Ws, frame: &Value) {
    ws.send(Message::text(frame.to_string())).await.unwrap();
}

fn offer_frame(dst: &str) -> Value {
    json!({
        "type": "OFFER",
        "dst": dst,
        "payload": {
            "sdp": {"type": "offer", "sdp": SDP},
            "type": "data",
            "connectionId": "dc_1",
            "label": "sandfight",
            "serialization": "binary",
            "reliable": true,
            "metadata": {"v": 1, "name": "Player", "game": "sandfight"}
        }
    })
}

fn answer_frame(dst: &str) -> Value {
    json!({
        "type": "ANSWER",
        "dst": dst,
        "payload": {
            "sdp": {"type": "answer", "sdp": SDP},
            "type": "data",
            "connectionId": "dc_1"
        }
    })
}

fn candidate_frame(dst: &str) -> Value {
    json!({
        "type": "CANDIDATE",
        "dst": dst,
        "payload": {
            "candidate": {"candidate": "candidate:1 1 UDP 1 127.0.0.1 9 typ host", "sdpMid": "0", "sdpMLineIndex": 0},
            "type": "data",
            "connectionId": "dc_1"
        }
    })
}

async fn refused(port: u16, query: &str) -> (u16, String, String) {
    let error = connect_async(format!("ws://127.0.0.1:{port}/peerjs?{query}"))
        .await
        .unwrap_err();
    let WsError::Http(response) = error else {
        panic!("expected an http refusal, got {error:?}");
    };
    let content_type = response
        .headers()
        .get("content-type")
        .map(|value| value.to_str().unwrap().to_string())
        .unwrap_or_default();
    let body = String::from_utf8(response.body().clone().unwrap_or_default()).unwrap();
    (response.status().as_u16(), content_type, body)
}

#[tokio::test]
async fn open_then_relay_offer() {
    let port = start().await;
    let mut host = open(port, "host", "t1").await;
    let mut joiner = open(port, "joiner", "t2").await;
    send(&mut joiner, &offer_frame("host")).await;
    let expected = r#"{"dst":"host","payload":{"connectionId":"dc_1","label":"sandfight","metadata":{"game":"sandfight","name":"Player","v":1},"reliable":true,"sdp":{"sdp":"v=0\r\no=- 1 2 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\n","type":"offer"},"serialization":"binary","type":"data"},"src":"joiner","type":"OFFER"}"#;
    assert_eq!(next_text(&mut host).await, expected);
}

#[tokio::test]
async fn answer_and_candidate_are_relayed() {
    let port = start().await;
    let mut host = open(port, "host", "t1").await;
    let mut joiner = open(port, "joiner", "t2").await;
    send(&mut host, &answer_frame("joiner")).await;
    send(&mut host, &candidate_frame("joiner")).await;
    let answer = next_json(&mut joiner).await;
    assert_eq!(answer["type"], "ANSWER");
    assert_eq!(answer["src"], "host");
    assert_eq!(answer["payload"]["sdp"]["sdp"], SDP);
    let candidate = next_json(&mut joiner).await;
    assert_eq!(candidate["type"], "CANDIDATE");
    assert_eq!(candidate["src"], "host");
}

#[tokio::test]
async fn id_taken_for_duplicate_id() {
    let port = start().await;
    let mut first = open(port, "host", "t1").await;
    let mut second = connect(port, "host", "other").await;
    assert_eq!(
        next_text(&mut second).await,
        r#"{"type":"ID-TAKEN","payload":{"msg":"ID is taken"}}"#
    );
    expect_close(&mut second, CloseCode::Normal).await;
    let mut joiner = open(port, "joiner", "t2").await;
    send(&mut joiner, &offer_frame("host")).await;
    assert_eq!(next_json(&mut first).await["type"], "OFFER");
}

#[tokio::test]
async fn same_token_takes_over() {
    let port = start().await;
    let mut old = open(port, "host", "t1").await;
    let mut new = open(port, "host", "t1").await;
    expect_close(&mut old, CloseCode::Normal).await;
    let mut joiner = open(port, "joiner", "t2").await;
    send(&mut joiner, &offer_frame("host")).await;
    assert_eq!(next_json(&mut new).await["src"], "joiner");
    let mut late = open(port, "other", "t3").await;
    send(&mut late, &offer_frame("host")).await;
    assert_eq!(next_json(&mut new).await["src"], "other");
}

#[tokio::test]
async fn missing_or_empty_id_is_refused() {
    let port = start().await;
    let (status, content_type, body) = refused(port, "key=peerjs&token=t").await;
    assert_eq!((status, body.as_str()), (403, "error code: 1020"));
    assert!(content_type.starts_with("text/plain"));
    let (status, _, body) = refused(port, "key=peerjs&id=abc").await;
    assert_eq!((status, body.as_str()), (403, "error code: 1020"));
    let (status, content_type, body) = refused(port, "key=peerjs&id=&token=t").await;
    assert_eq!(status, 400);
    assert!(content_type.starts_with("application/json"));
    assert_eq!(
        body,
        r#"{"type":"INVALID-ID","payload":{"msg":"ID is required and cannot be 'null'"}}"#
    );
}

#[tokio::test]
async fn any_key_is_accepted() {
    let port = start().await;
    for (index, key) in ["peerjs", "sandfight", "whatever"].into_iter().enumerate() {
        let url =
            format!("ws://127.0.0.1:{port}/peerjs?key={key}&id=id{index}&token=t&version=9.9");
        let mut ws = connect_async(url).await.unwrap().0;
        assert_eq!(next_text(&mut ws).await, OPEN);
    }
}

#[tokio::test]
async fn offline_destination_expires_immediately() {
    let port = start().await;
    let mut joiner = open(port, "joiner", "t2").await;
    send(&mut joiner, &offer_frame("ghost")).await;
    let expire = timeout(Duration::from_millis(200), next_text(&mut joiner))
        .await
        .unwrap();
    assert_eq!(expire, r#"{"type":"EXPIRE","dst":"joiner","src":"ghost"}"#);
    let mut ghost = open(port, "ghost", "t3").await;
    expect_silence(&mut ghost, 300).await;
}

#[tokio::test]
async fn client_leave_or_expire_closes_sender() {
    let port = start().await;
    let mut host = open(port, "host", "t1").await;
    for frame in [
        json!({"type": "LEAVE", "dst": "host"}),
        json!({"type": "EXPIRE", "dst": "host", "src": "x"}),
    ] {
        let mut joiner = open(port, "joiner", "t2").await;
        send(&mut joiner, &frame).await;
        expect_close(&mut joiner, CloseCode::Normal).await;
    }
    expect_silence(&mut host, 200).await;
}

#[tokio::test]
async fn invalid_schema_closes_sender() {
    let port = start().await;
    let mut host = open(port, "host", "t1").await;
    let mut only_sdp = offer_frame("host");
    only_sdp["payload"] = json!({"sdp": {"type": "offer", "sdp": SDP}});
    let mut string_sdp = offer_frame("host");
    string_sdp["payload"]["sdp"] = json!(SDP);
    let mut string_reliable = offer_frame("host");
    string_reliable["payload"]["reliable"] = json!("true");
    let mut tiny_sdp = offer_frame("host");
    tiny_sdp["payload"]["sdp"]["sdp"] = json!("v=0");
    let mut wrong_sdp_type = offer_frame("host");
    wrong_sdp_type["payload"]["sdp"]["type"] = json!("answer");
    for frame in [
        only_sdp,
        string_sdp,
        string_reliable,
        tiny_sdp,
        wrong_sdp_type,
    ] {
        let mut joiner = open(port, "joiner", "t2").await;
        send(&mut joiner, &frame).await;
        expect_close(&mut joiner, CloseCode::Normal).await;
    }
    expect_silence(&mut host, 200).await;
}

#[tokio::test]
async fn relaxed_schema_relays_as_is() {
    let port = start_with(ServerConfig {
        strict_schema: false,
        ..ServerConfig::default()
    })
    .await;
    let mut host = open(port, "host", "t1").await;
    let mut joiner = open(port, "joiner", "t2").await;
    send(
        &mut joiner,
        &json!({"type": "OFFER", "dst": "host", "payload": {"sdp": "junk"}}),
    )
    .await;
    assert_eq!(
        next_text(&mut host).await,
        r#"{"dst":"host","payload":{"sdp":"junk"},"src":"joiner","type":"OFFER"}"#
    );
    send(&mut joiner, &json!({"type": "LEAVE", "dst": "host"})).await;
    send(
        &mut joiner,
        &json!({"type": "EXPIRE", "dst": "host", "src": "x"}),
    )
    .await;
    expect_silence(&mut host, 200).await;
    send(&mut joiner, &offer_frame("host")).await;
    assert_eq!(next_json(&mut host).await["type"], "OFFER");
}

#[tokio::test]
async fn unknown_types_are_dropped_but_keep_alive() {
    let port = start_with(ServerConfig {
        alive_timeout_ms: 300,
        ..ServerConfig::default()
    })
    .await;
    let mut host = open(port, "host", "t1").await;
    let mut noisy = open(port, "noisy", "t2").await;
    for _ in 0..10 {
        send(
            &mut noisy,
            &json!({"type": "SANDFIGHT-NOOP", "dst": "host"}),
        )
        .await;
        send(&mut host, &json!({"type": "HEARTBEAT"})).await;
        sleep(Duration::from_millis(100)).await;
    }
    send(&mut noisy, &offer_frame("host")).await;
    let first_host_message = next_json(&mut host).await;
    assert_eq!(first_host_message["type"], "OFFER");
}

#[tokio::test]
async fn heartbeat_keeps_alive() {
    let port = start_with(ServerConfig {
        alive_timeout_ms: 300,
        ..ServerConfig::default()
    })
    .await;
    let mut beating = open(port, "beating", "t1").await;
    let mut silent = open(port, "silent", "t2").await;
    for _ in 0..10 {
        send(&mut beating, &json!({"type": "HEARTBEAT"})).await;
        sleep(Duration::from_millis(100)).await;
    }
    expect_close(&mut silent, CloseCode::Normal).await;
    send(&mut beating, &offer_frame("silent")).await;
    assert_eq!(
        next_json(&mut beating).await,
        json!({"type": "EXPIRE", "dst": "beating", "src": "silent"})
    );
    let mut reused = open(port, "silent", "t9").await;
    expect_silence(&mut reused, 100).await;
}

#[tokio::test]
async fn oversize_frame_closes_with_1009() {
    let port = start_with(ServerConfig {
        max_frame_bytes: 1000,
        ..ServerConfig::default()
    })
    .await;
    let mut ws = open(port, "big", "t1").await;
    ws.send(Message::text("x".repeat(1001))).await.unwrap();
    expect_close(&mut ws, CloseCode::Size).await;
}

#[tokio::test]
async fn abrupt_disconnect_frees_id() {
    let port = start().await;
    let stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let (mut ws, _) = client_async(url(port, "host", "t1"), stream).await.unwrap();
    assert_eq!(
        timeout(WAIT, ws.next()).await.unwrap().unwrap().unwrap(),
        Message::text(OPEN)
    );
    drop(ws);
    let mut reconnected = timeout(WAIT, async {
        loop {
            let mut ws = connect(port, "host", "t2").await;
            match next_text(&mut ws).await.as_str() {
                OPEN => break ws,
                _ => sleep(Duration::from_millis(20)).await,
            }
        }
    })
    .await
    .unwrap();
    expect_silence(&mut reconnected, 100).await;
}

fn payload() -> SignalPayload {
    SignalPayload {
        sdp: SDP.to_string(),
        connection_id: "dc_1".to_string(),
        metadata: SignalMetadata { v: 1, name: None },
    }
}

#[tokio::test]
async fn sf_net_clients_handshake() {
    let port = start().await;
    let mut host_client = SignalingClient::new(
        SignalingServer::local(port),
        "sandfight-v1-K7Q2PX".to_string(),
        "host-token".to_string(),
    );
    let joiner_id = "sandfight-v1-K7Q2PX-0a1b2c3d".to_string();
    let mut joiner_client = SignalingClient::new(
        SignalingServer::local(port),
        joiner_id.clone(),
        "joiner-token".to_string(),
    );
    let mut host = connect_async(host_client.url()).await.unwrap().0;
    assert_eq!(
        host_client.on_text(&next_text(&mut host).await),
        vec![SignalEvent::Ready]
    );
    let mut joiner = connect_async(joiner_client.url()).await.unwrap().0;
    assert_eq!(
        joiner_client.on_text(&next_text(&mut joiner).await),
        vec![SignalEvent::Ready]
    );

    let offer = joiner_client
        .relay(RelayKind::Offer, host_client.peer_id(), &payload())
        .unwrap();
    joiner.send(Message::text(offer)).await.unwrap();
    let events = host_client.on_text(&next_text(&mut host).await);
    assert_eq!(
        events,
        vec![SignalEvent::Relay {
            kind: RelayKind::Offer,
            src: joiner_id.clone(),
            payload: payload(),
        }]
    );

    let answer = host_client
        .relay(RelayKind::Answer, &joiner_id, &payload())
        .unwrap();
    host.send(Message::text(answer)).await.unwrap();
    let events = joiner_client.on_text(&next_text(&mut joiner).await);
    assert_eq!(
        events,
        vec![SignalEvent::Relay {
            kind: RelayKind::Answer,
            src: "sandfight-v1-K7Q2PX".to_string(),
            payload: payload(),
        }]
    );
}
