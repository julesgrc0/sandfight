use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use sf_net::{
    RelayKind, SignalEvent, SignalMetadata, SignalPayload, SignalingClient, SignalingServer,
};
use sf_signal::{ServerConfig, serve};
use tokio::io::AsyncReadExt;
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

async fn open_eventually(port: u16, id: &str) -> Ws {
    timeout(WAIT, async {
        loop {
            if let Ok((mut ws, _)) = connect_async(url(port, id, "t")).await {
                assert_eq!(next_text(&mut ws).await, OPEN);
                break ws;
            }
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap()
}

async fn is_refused_before_handshake(port: u16, id: &str) -> bool {
    !matches!(
        connect_async(url(port, id, "t")).await,
        Ok(_) | Err(WsError::Http(_))
    )
}

fn heavy_offer(dst: &str) -> Value {
    let mut frame = offer_frame(dst);
    frame["payload"]["sdp"]["sdp"] = json!(format!("{SDP}a={}\r\n", "x".repeat(18_000)));
    frame
}

async fn flood_until_expired(sender: &mut Ws, dst: &str) {
    let frame = heavy_offer(dst);
    for _ in 0..4_000 {
        send(sender, &frame).await;
        if let Ok(message) = timeout(Duration::from_millis(1), sender.next()).await {
            let text = message.unwrap().unwrap().into_text().unwrap();
            assert!(text.as_str().contains("EXPIRE"), "{}", text.as_str());
            return;
        }
    }
    panic!("the outbox never filled up");
}

fn flood_config() -> ServerConfig {
    ServerConfig {
        outbox_frames: 4,
        frame_burst: 100_000,
        ..ServerConfig::default()
    }
}

#[tokio::test]
async fn a_burst_closes_the_attacker_and_spares_an_honest_pair() {
    let port = start().await;
    let mut host = open(port, "host", "t1").await;
    let mut joiner = open(port, "joiner", "t2").await;
    let mut attacker = open(port, "attacker", "t3").await;
    for _ in 0..200 {
        let frame = Message::text(json!({"type": "HEARTBEAT"}).to_string());
        if attacker.feed(frame).await.is_err() {
            break;
        }
    }
    let _ = attacker.flush().await;
    expect_close(&mut attacker, CloseCode::Policy).await;
    send(&mut joiner, &offer_frame("host")).await;
    assert_eq!(next_json(&mut host).await["src"], "joiner");
}

#[tokio::test]
async fn an_ordinary_peerjs_client_stays_under_the_limits() {
    let port = start().await;
    let mut host = open(port, "host", "t1").await;
    let mut joiner = open(port, "joiner", "t2").await;
    send(&mut joiner, &json!({"type": "HEARTBEAT"})).await;
    send(&mut joiner, &offer_frame("host")).await;
    for _ in 0..30 {
        send(&mut joiner, &candidate_frame("host")).await;
    }
    for _ in 0..31 {
        next_json(&mut host).await;
    }
    expect_silence(&mut joiner, 100).await;
}

#[tokio::test]
async fn unreadable_and_control_frames_cost_tokens() {
    let port = start_with(ServerConfig {
        frame_burst: 3,
        frames_per_second: 0,
        ..ServerConfig::default()
    })
    .await;
    let mut ws = open(port, "noisy", "t1").await;
    for message in [
        Message::text(""),
        Message::text("junk"),
        Message::Ping(Vec::new().into()),
        Message::binary(Vec::new()),
    ] {
        ws.send(message).await.unwrap();
    }
    let close = loop {
        match next_message(&mut ws).await {
            Message::Pong(_) => {}
            other => break other,
        }
    };
    assert!(matches!(close, Message::Close(Some(frame)) if frame.code == CloseCode::Policy));
}

#[tokio::test]
async fn tokens_come_back_over_time() {
    let port = start_with(ServerConfig {
        frame_burst: 2,
        frames_per_second: 50,
        ..ServerConfig::default()
    })
    .await;
    let mut ws = open(port, "steady", "t1").await;
    for _ in 0..8 {
        send(&mut ws, &json!({"type": "HEARTBEAT"})).await;
        sleep(Duration::from_millis(60)).await;
    }
    expect_silence(&mut ws, 100).await;
}

#[tokio::test]
async fn a_connection_over_the_total_is_refused_until_one_leaves() {
    let port = start_with(ServerConfig {
        max_connections: 2,
        ..ServerConfig::default()
    })
    .await;
    let first = open(port, "a", "t").await;
    let _second = open(port, "b", "t").await;
    assert!(is_refused_before_handshake(port, "c").await);
    drop(first);
    open_eventually(port, "c").await;
}

#[tokio::test]
async fn a_connection_over_the_address_quota_is_refused_until_one_leaves() {
    let port = start_with(ServerConfig {
        max_per_address: 2,
        ..ServerConfig::default()
    })
    .await;
    let mut first = open(port, "a", "t").await;
    let _second = open(port, "b", "t").await;
    assert!(is_refused_before_handshake(port, "c").await);
    first.close(None).await.unwrap();
    open_eventually(port, "c").await;
}

#[tokio::test]
async fn a_zero_address_quota_disables_it() {
    let port = start_with(ServerConfig {
        max_per_address: 0,
        ..ServerConfig::default()
    })
    .await;
    let _first = open(port, "a", "t").await;
    let _second = open(port, "b", "t").await;
}

#[tokio::test]
async fn a_recipient_that_never_reads_does_not_block_the_others() {
    let port = start_with(flood_config()).await;
    let _sleeper = open(port, "sleeper", "t1").await;
    let mut sender = open(port, "sender", "t2").await;
    flood_until_expired(&mut sender, "sleeper").await;
    let mut host = open(port, "host", "t3").await;
    let mut joiner = open(port, "joiner", "t4").await;
    send(&mut joiner, &offer_frame("host")).await;
    assert_eq!(next_json(&mut host).await["src"], "joiner");
}

#[tokio::test]
async fn a_recipient_that_never_reads_gives_its_place_back() {
    let port = start_with(ServerConfig {
        max_connections: 2,
        alive_timeout_ms: 1_500,
        ..flood_config()
    })
    .await;
    let _sleeper = open(port, "sleeper", "t1").await;
    let mut sender = open(port, "sender", "t2").await;
    flood_until_expired(&mut sender, "sleeper").await;
    timeout(WAIT * 3, async {
        while is_refused_before_handshake(port, "late").await {
            let heartbeat = Message::text(json!({"type": "HEARTBEAT"}).to_string());
            sender.send(heartbeat).await.unwrap();
            while timeout(Duration::from_millis(100), sender.next())
                .await
                .is_ok_and(|message| matches!(message, Some(Ok(_))))
            {}
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn an_oversized_id_or_token_is_refused() {
    let port = start().await;
    let long = "a".repeat(1_000);
    let (status, _, body) = refused(port, &format!("key=peerjs&id={long}&token=t")).await;
    assert_eq!(status, 400);
    assert!(body.contains("INVALID-ID"));
    let (status, _, _) = refused(port, &format!("key=peerjs&id=a&token={long}")).await;
    assert_eq!(status, 400);
    open(port, &"a".repeat(128), "t").await;
}

#[tokio::test]
async fn a_connection_that_sends_nothing_is_closed() {
    let port = start_with(ServerConfig {
        handshake_timeout_ms: 300,
        ..ServerConfig::default()
    })
    .await;
    let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let mut buffer = [0; 1];
    let read = timeout(WAIT, stream.read(&mut buffer)).await.unwrap();
    assert!(matches!(read, Ok(0) | Err(_)));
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
