# WebRTC networking research for Sand Fight

Date: 2026-12-13. Scope: PeerJS signaling, native Rust WebRTC, the emscripten JS library for the web build, and free STUN/TURN servers. Unless stated otherwise, every number was measured on an Apple M4 running macOS. Companion file: `docs/research/sf_net_draft.js`.

## 0. Decisions on one screen

- Signaling uses the PeerJS cloud (`wss://0.peerjs.com:443/peerjs`) as a dumb relay. A self-hosted, PeerJS-compatible `sf-signal` serves dev and CI. The host id is `sandfight-v1-<CODE>` and joiners use random ids. The joiner sends OFFER and the host replies ANSWER. ICE is non-trickle, so no CANDIDATE messages are needed.
- Every relayed frame must be PeerJS-shaped, because the cloud validates its schema strictly (see 1.4). Sand Fight data goes in `payload.metadata`, and the SDP must be a real one.
- Native builds use `webrtc = "=0.21.3"` (webrtc-rs). It runs on a dedicated network thread that owns a tokio runtime. The game loop exchanges commands and events with it through channels, calling `try_recv` once per frame. Section 2 has the verified example.
- The web build uses `wasm32-unknown-emscripten` with `--js-library` pointing at `sf_net_draft.js`. Section 3 has the headless Chromium 156 verification.
- Data channel: one negotiated channel (id 0, ordered, reliable). Keep every message at or below 16 KiB and fragment in `sf-net`. webrtc-rs advertises `a=max-message-size:65536`, and Chrome advertises 262144.
- STUN: `stun:stun.l.google.com:19302` and `stun:stun.cloudflare.com:3478`. No working free TURN server with static credentials was found: the PeerJS TURN and the legacy Open Relay TURN are dead, and the Open Relay static-auth endpoint was not verified. Every working TURN option needs an account: Cloudflare (1000 GB/month free, credentials minted server side), Metered (20 GB/month) or ExpressTURN (1000 GB/month).

## 1. Signaling: PeerJS

### 1.1 Sources

- peerjs-server, master branch at commit cfa79ac (2025-08-25, version 1.0.2).
- peerjs client 1.5.5 (its `lib/version.ts` still says 1.5.4).
- Live tests against `wss://0.peerjs.com` on 2026-12-13, run with Node 26 and ws 8.23.2. Each test client sent the User-Agent `research-script/1.0`.

### 1.2 Connecting

The official client uses this URL:

~~~
wss://0.peerjs.com:443/peerjs?key=peerjs&id=<id>&token=<token>&version=1.5.4
~~~

- `token`: a random string chosen by the client. peerjs uses `Math.random().toString(36).slice(2)`. Reconnecting with the same id and token takes the id over.
- `key`: defaults to `peerjs`. The cloud ignores it: any key gets OPEN, and ids are not namespaced per key. An id opened with key `sandfight` blocks the same id under key `peerjs` with ID-TAKEN.
- `version`: ignored by both the stock server and the cloud.
- The stock server listens on `<path>/peerjs` (default path `/`) and reads only `id`, `token` and `key`.
- HTTP endpoints on the cloud:
  - `GET https://0.peerjs.com/` returns `{"name":"PeerJS Server","description":"...","location":"EU","website":"https://peerjs.com/"}`.
  - `GET /peerjs/id` returns a UUID as text/plain, even for an unknown key.
  - `GET /peerjs/peers` returns 404 "Not found", because discovery is off.

### 1.3 Server to client messages (exact frames from the cloud)

| Situation | What the client receives | Notes |
|---|---|---|
| connected | `{"type":"OPEN"}` | 100 to 200 ms after connecting |
| id held under another token | `{"type":"ID-TAKEN","payload":{"msg":"ID is taken"}}` | then close 1000 |
| same id and same token again | `{"type":"OPEN"}` on the new socket | the old socket is closed with 1000 |
| dst offline | `{"type":"EXPIRE","dst":"<sender id>","src":"<offline id>"}` | arrives at once (28 ms), the message is dropped, keys stay in the order type, dst, src |
| relayed frame | see 1.4 | keys sorted, `src` added |
| empty id | HTTP 400, application/json, `{"type":"INVALID-ID","payload":{"msg":"ID is required and cannot be 'null'"}}` | handshake refused |
| missing id or token | HTTP 403, text/plain, `error code: 1020` | Cloudflare firewall rule |
| rate limited | HTTP 429, text/plain, `error code: 1015`, `retry-after: 3496` | Cloudflare, see 1.6 |

Some messages come only from the stock peerjs-server and never appeared on the cloud. They all have the form `{"type":"ERROR","payload":{"msg":"..."}}`, followed by a close. The three messages are:

- "No id, token, or key supplied to websocket server"
- "Invalid key provided"
- "Server has reached its concurrent user limit" (`concurrent_limit` is 5000)

Neither server sends LEAVE when a peer disconnects, sends WebSocket pings, or answers HEARTBEAT.

### 1.4 Relay rules and schema

The stock server relays OFFER, ANSWER, CANDIDATE, LEAVE and EXPIRE. It forwards only `type`, `src`, `dst` and `payload`, overwrites `src` and never validates `payload`. Unknown types and invalid JSON are ignored.

The cloud is a different implementation behind Cloudflare:

- It re-serializes relayed frames with keys sorted alphabetically at every level, and sets `src` to the sender id.
- It keeps extra fields, both at the top level and inside the payload.
- Relay latency is about 30 ms from the EU.
- Sending a frame to your own id works: it comes back in 28 ms.
- Its schema is strict. A frame that fails validation is not relayed, and the server closes the sender with code 1000.

Accepted:

- OFFER: the payload must contain:
  - `sdp`, an object `{"type":"offer","sdp":<parseable SDP>}`
  - `type`, either "data" or "media"
  - `connectionId`, any string
  - `label`
  - `serialization`, any string

  Optional fields:
  - `reliable`, which must be a boolean
  - `metadata`, any JSON value, including a string

  The sdp object may carry extra fields, and LF-only line endings are accepted. Accepted SDPs include a minimal session SDP (only v=, o=, s= and t=), a real webrtc-rs SDP (re-verified with a host-only webrtc-rs offer), and SDPs with `a=candidate` lines and `a=end-of-candidates`.
- ANSWER: the payload needs `sdp` as `{"type":"answer","sdp":...}`, plus `type` and `connectionId`. `metadata` is accepted.
- CANDIDATE: the payload needs a `candidate` object `{candidate, sdpMid, sdpMLineIndex}` (`usernameFragment` is optional), plus `type` and `connectionId`. An empty candidate string is accepted.
- HEARTBEAT: `{"type":"HEARTBEAT"}`. There is no reply.
- Unknown types, such as `SANDFIGHT-NOOP`, are dropped silently. They are not relayed and do not close the socket, but they do reset the idle timer.

Each of these makes the cloud close the sender with 1000:

- an SDP that is only "v=0", "v=0" followed by junk, or base64
- `sdp.type` "answer" inside an OFFER, or "pranswer"
- a missing `connectionId`, `type`, `label` or `serialization`
- a payload that holds only `sdp`
- `sdp` given as a plain string
- payload type "sandfight"
- `reliable` given as a string
- an ANSWER that holds only `connectionId`
- a null candidate
- LEAVE (with or without a payload) or EXPIRE sent by a client

Here is a relayed OFFER as the receiver got it. The SDP is elided and the ids are replaced:

~~~json
{"dst":"<host id>","payload":{"connectionId":"dc_uf0ktdm8","label":"dc_uf0ktdm8","metadata":{"game":"sandfight","list":[1,2,3],"nested":{"ok":true},"v":1},"reliable":true,"sdp":{"sdp":"<SDP>","type":"offer"},"serialization":"binary","type":"data"},"src":"<joiner id>","type":"OFFER"}
~~~

A relayed ANSWER has this shape: `{"dst":...,"payload":{"connectionId":...,"sdp":{"sdp":...,"type":"answer"},"type":"data"},"src":...,"type":"ANSWER"}`. The SDP string arrives byte-identical.

### 1.5 Liveness

- On the cloud, a client must send a frame at least every 99 s. About 99.0 s after the last client-to-server frame, the cloud closes the socket with code 1000 (measured 98.95 to 99.01 s). Receiving relayed traffic does not prevent this. Any client frame resets the timer, HEARTBEAT or an unknown type. Clients that sent HEARTBEAT every 5 s stayed connected for the whole 147 to 161 s of the test. The official client sends HEARTBEAT every 5000 ms.
- The stock server checks broken connections every 300 ms. `alive_timeout` is 90000 ms in its config and 60000 ms by default on its CLI, and only HEARTBEAT updates the last-ping time. When a socket closes, the client is removed without a LEAVE.

### 1.6 Limits

- **Frame size on the cloud:** a 20000-byte frame was relayed (the receiver got 20047 bytes). A 20062-byte frame closed the sender with 1009 (message too big). Treat 20000 bytes as the hard limit for a whole JSON frame. The stock server uses the ws default `maxPayload` of 100 MiB.
- **Ids:** the cloud accepts anything, including punctuation, spaces, accents and lengths up to at least 4096 characters. Tokens of at least 2048 characters work. The peerjs client validates ids with `^[A-Za-z0-9]+(?:[ _-][A-Za-z0-9]+)*$`, so stay inside that pattern.
- **Concurrency:** 30 parallel sockets from one IP all opened.
- **Burst:** 50 CANDIDATE frames sent back to back were all relayed within 47 ms.
- **Rate limiting (Cloudflare):** about 180 WebSocket connections from one IP in about 10 minutes triggered HTTP 429 "error code: 1015" with `retry-after: 3496`. Every handshake was then refused for about an hour. After the ban ended, 12 connections in 36 s were fine.
- **Id namespace:** a single global namespace, since the key is ignored. A collision on a host code gives ID-TAKEN.

### 1.7 Stock server versus cloud

| Behaviour | peerjs-server 1.0.2 (stock) | 0.peerjs.com (cloud, 2026-12-13) |
|---|---|---|
| wrong key | ERROR "Invalid key provided", then close | OPEN, key ignored |
| missing id or token | ERROR frame, then close | HTTP 403 "error code: 1020" |
| empty id | ERROR frame, then close | HTTP 400 INVALID-ID JSON |
| payload validation | none | strict schema, an invalid frame closes the sender with 1000 |
| offline dst | queued; the sender gets EXPIRE after 5 s (checked every 1 s); the queue is delivered when the dst connects | EXPIRE at once, message dropped |
| idle timeout | 60 s (CLI) or 90 s (config); only HEARTBEAT counts | about 99 s; any client frame counts |
| maximum frame | 100 MiB (ws default) | between 20000 and 20062 bytes |
| output JSON | as sent (type, src, dst, payload) | keys sorted, extra fields kept |
| rate limit | none | Cloudflare 429 / 1015 |
| LEAVE on disconnect | no | no |

### 1.8 Sand Fight envelope (recommended)

Joiner to host:

~~~json
{"type":"OFFER","dst":"sandfight-v1-K7Q2M","payload":{"sdp":{"type":"offer","sdp":"v=0\r\n..."},"type":"data","connectionId":"sf-8f3k2q","label":"sandfight","serialization":"binary","reliable":true,"metadata":{"v":1,"name":"Player"}}}
~~~

Host to joiner:

~~~json
{"type":"ANSWER","dst":"<joiner id>","payload":{"sdp":{"type":"answer","sdp":"v=0\r\n..."},"type":"data","connectionId":"sf-8f3k2q","metadata":{"v":1}}}
~~~

Rules:

1. Send only OFFER and ANSWER. Add CANDIDATE only if trickle ICE is ever introduced. The SDP always comes from the local stack.
2. Keep metadata small, so that the whole frame stays under 20000 bytes. An SDP with 2 to 8 candidates is about 0.7 to 1.5 KB.
3. Send `{"type":"HEARTBEAT"}` every 5 s on every open signaling socket.
4. Use one signaling socket per client. A joiner closes it once the data channel is open. The host keeps its socket while the lobby is open.
5. When EXPIRE comes back for the host id, the code is wrong or the host has left. Tell the player instead of retrying in a loop. Joiners must connect only after the host got OPEN, because the cloud has no queue.
6. Reconnect with exponential backoff (1 s, 2 s, 4 s, up to 60 s), and stop entirely on HTTP 429.
7. Never use the cloud in CI or automated tests. Use `sf-signal`.
8. Handle admission (lobby full, version mismatch) over the data channel once it is open. Unknown signaling types are not relayed, so they cannot carry a refusal.

### 1.9 Requirements for sf-signal

To run the same client code against both servers, `sf-signal` should copy the cloud wherever the two differ:

- Serve the WebSocket on `/peerjs` with the `key`, `id` and `token` query parameters, and ignore `version`.
- Answer an empty id with HTTP 400 and the INVALID-ID JSON.
- On success, send OPEN.
- For an id held under a different token, send ID-TAKEN and close with 1000. For the same token, replace the old socket and close it with 1000.
- Relay OFFER, ANSWER and CANDIDATE with `src` rewritten, and drop unknown types.
- For an offline dst, reply at once with `{"type":"EXPIRE","dst":<sender>,"src":<dst>}` and queue nothing.
- Close sockets that send no frame for 60 to 99 s. HEARTBEAT resets the timer.
- Close frames above 20000 bytes with 1009, so that oversize bugs show up in dev instead of production.
- In tests at least, optionally validate the schema from 1.4 and close offenders with 1000.

## 2. Native Rust WebRTC

### 2.1 webrtc 0.21.3 (webrtc-rs)

- **Releases:** 0.21.3 came out on 2026-12-07, after 0.21.0 on 2026-09-19 and a 0.17.3 maintenance release on 2026-11-07. Edition 2024, MIT/Apache-2.0. The README says new projects should start on 0.21.x.
- **Architecture:** 0.21 is a rewrite on top of the Sans-I/O `rtc` crate 0.21.3. The API is async, with an `async_trait` event handler, and runtime-agnostic (tokio by default, smol, or a mock). Crypto goes through a provider: `ring` by default, `aws-lc-rs` as an option.
- **Native dependencies:** the default build needs only `ring`, built through `cc`. No cmake, no OpenSSL (checked with `cargo tree`).
- **Stability:** pre-1.0. Enums are `#[non_exhaustive]` and traits are sealed, so expect breaking changes between minor versions. Pin `=0.21.3`.
- **API used:**
  - `PeerConnectionBuilder::new().with_configuration(RTCConfigurationBuilder::new().with_ice_servers(..).build()).with_handler(Arc::new(handler)).with_udp_addrs(vec![addr]).build().await`
  - `create_offer(None)`, `set_local_description(..)`, `local_description()`
  - `set_remote_description(RTCSessionDescription::offer(sdp)?)`, `create_answer(None)`
  - `create_data_channel(label, Some(RTCDataChannelInit { ordered: true, negotiated: Some(0), .. }))`
  - `channel.poll().await`, which yields `DataChannelEvent::OnOpen`, `OnMessage` and `OnClose`
  - `channel.send(BytesMut)`

  Data channels need no MediaEngine and no runtime setup: the tokio runtime is detected.
- **Non-trickle:** wait in `on_ice_gathering_state_change` for `RTCIceGatheringState::Complete`, with a timeout, then read `local_description()`. It serializes with serde to the browser JSON `{"type":"offer","sdp":"..."}`.

### 2.2 Verified loopback example

Two peer connections run in one process. A network thread with a tokio runtime runs the offerer and the answerer. The main thread is a synchronous "game loop": each frame it drains events with `try_recv`, and it sends 1000 messages of 1 KiB plus one 16 KiB and one 64 KiB message. When the echoes are back, it checks their order and content.

Environment variables:

- `SF_STUN`: STUN URL.
- `SF_BIND`: address to bind, `127.0.0.1:0` by default.
- `SF_NEGOTIATED`: stream id of a negotiated channel.
- `SF_PRINT_SDP`: print the JSON descriptions.

Run it with `cargo run --release`, or for example `SF_NEGOTIATED=0 SF_STUN=stun:stun.l.google.com:19302 cargo run --release`.

Cargo.toml:

~~~toml
[package]
name = "webrtc-loopback"
version = "0.1.0"
edition = "2024"
publish = false

[dependencies]
webrtc = "=0.21.3"
tokio = { version = "1", features = ["rt-multi-thread", "macros", "sync", "time"] }
bytes = "1"
async-trait = "0.1"
serde_json = "1"
~~~

src/main.rs:

~~~rust
use std::sync::Arc;
use std::sync::mpsc as std_mpsc;
use std::thread;
use std::time::{Duration, Instant};

use bytes::BytesMut;
use tokio::sync::mpsc;
use webrtc::data_channel::{DataChannel, DataChannelEvent, RTCDataChannelInit};
use webrtc::peer_connection::{
    PeerConnection, PeerConnectionBuilder, PeerConnectionEventHandler, RTCConfigurationBuilder,
    RTCIceGatheringState, RTCIceServer, RTCPeerConnectionState, RTCSessionDescription,
};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

enum NetCommand {
    Send(Vec<u8>),
    Close,
}

enum NetEvent {
    Signaling(&'static str, String, Duration),
    State(&'static str, RTCPeerConnectionState),
    Open,
    Message(Vec<u8>),
    Closed,
    SendFailed(usize, String),
    Failed(String),
}

struct Handler {
    name: &'static str,
    gathered: mpsc::UnboundedSender<()>,
    remote_channels: mpsc::UnboundedSender<Arc<dyn DataChannel>>,
    events: std_mpsc::Sender<NetEvent>,
}

#[async_trait::async_trait]
impl PeerConnectionEventHandler for Handler {
    async fn on_ice_gathering_state_change(&self, state: RTCIceGatheringState) {
        if state == RTCIceGatheringState::Complete {
            let _ = self.gathered.send(());
        }
    }

    async fn on_connection_state_change(&self, state: RTCPeerConnectionState) {
        let _ = self.events.send(NetEvent::State(self.name, state));
    }

    async fn on_data_channel(&self, data_channel: Arc<dyn DataChannel>) {
        let _ = self.remote_channels.send(data_channel);
    }
}

struct Peer {
    connection: Arc<dyn PeerConnection>,
    gathered: mpsc::UnboundedReceiver<()>,
    remote_channels: mpsc::UnboundedReceiver<Arc<dyn DataChannel>>,
}

fn ice_servers() -> Vec<RTCIceServer> {
    match std::env::var("SF_STUN") {
        Ok(url) if !url.is_empty() => vec![RTCIceServer {
            urls: vec![url],
            ..Default::default()
        }],
        _ => Vec::new(),
    }
}

fn negotiated_id() -> Option<u16> {
    std::env::var("SF_NEGOTIATED").ok().and_then(|value| value.parse().ok())
}

fn channel_init() -> RTCDataChannelInit {
    RTCDataChannelInit {
        ordered: true,
        negotiated: negotiated_id(),
        ..Default::default()
    }
}

fn bind_address() -> String {
    std::env::var("SF_BIND").unwrap_or_else(|_| "127.0.0.1:0".to_owned())
}

async fn build_peer(name: &'static str, events: std_mpsc::Sender<NetEvent>) -> Result<Peer, BoxError> {
    let (gathered_tx, gathered) = mpsc::unbounded_channel();
    let (channels_tx, remote_channels) = mpsc::unbounded_channel();
    let configuration = RTCConfigurationBuilder::new()
        .with_ice_servers(ice_servers())
        .build();
    let connection = PeerConnectionBuilder::new()
        .with_configuration(configuration)
        .with_handler(Arc::new(Handler {
            name,
            gathered: gathered_tx,
            remote_channels: channels_tx,
            events,
        }))
        .with_udp_addrs(vec![bind_address()])
        .build()
        .await?;
    Ok(Peer {
        connection: Arc::new(connection),
        gathered,
        remote_channels,
    })
}

async fn wait_for_gathering(peer: &mut Peer, limit: Duration) -> Result<RTCSessionDescription, BoxError> {
    let _ = tokio::time::timeout(limit, peer.gathered.recv()).await;
    peer.connection
        .local_description()
        .await
        .ok_or_else(|| "no local description".into())
}

async fn create_offer_sdp(peer: &mut Peer) -> Result<String, BoxError> {
    let offer = peer.connection.create_offer(None).await?;
    peer.connection.set_local_description(offer).await?;
    let complete = wait_for_gathering(peer, Duration::from_secs(5)).await?;
    Ok(serde_json::to_string(&complete)?)
}

async fn accept_offer_sdp(peer: &mut Peer, offer_json: &str) -> Result<String, BoxError> {
    let offer: RTCSessionDescription = serde_json::from_str(offer_json)?;
    peer.connection
        .set_remote_description(RTCSessionDescription::offer(offer.sdp)?)
        .await?;
    let answer = peer.connection.create_answer(None).await?;
    peer.connection.set_local_description(answer).await?;
    let complete = wait_for_gathering(peer, Duration::from_secs(5)).await?;
    Ok(serde_json::to_string(&complete)?)
}

async fn accept_answer_sdp(peer: &Peer, answer_json: &str) -> Result<(), BoxError> {
    let answer: RTCSessionDescription = serde_json::from_str(answer_json)?;
    peer.connection
        .set_remote_description(RTCSessionDescription::answer(answer.sdp)?)
        .await?;
    Ok(())
}

async fn echo(channel: Arc<dyn DataChannel>) {
    while let Some(event) = channel.poll().await {
        match event {
            DataChannelEvent::OnMessage(message) => {
                if channel.send(message.data).await.is_err() {
                    break;
                }
            }
            DataChannelEvent::OnClose => break,
            _ => {}
        }
    }
}

async fn run_network(
    mut commands: mpsc::UnboundedReceiver<NetCommand>,
    events: std_mpsc::Sender<NetEvent>,
) -> Result<(), BoxError> {
    let mut host = build_peer("host", events.clone()).await?;
    let mut joiner = build_peer("joiner", events.clone()).await?;
    let channel = host
        .connection
        .create_data_channel("sandfight", Some(channel_init()))
        .await?;

    let started = Instant::now();
    let offer_json = create_offer_sdp(&mut host).await?;
    let _ = events.send(NetEvent::Signaling("offer", offer_json.clone(), started.elapsed()));
    let joiner_channel = match negotiated_id() {
        Some(_) => Some(
            joiner
                .connection
                .create_data_channel("sandfight", Some(channel_init()))
                .await?,
        ),
        None => None,
    };
    let answer_json = accept_offer_sdp(&mut joiner, &offer_json).await?;
    let _ = events.send(NetEvent::Signaling("answer", answer_json.clone(), started.elapsed()));
    accept_answer_sdp(&host, &answer_json).await?;

    let remote = match joiner_channel {
        Some(channel) => channel,
        None => joiner
            .remote_channels
            .recv()
            .await
            .ok_or("joiner never received the data channel")?,
    };
    tokio::spawn(echo(remote));

    loop {
        tokio::select! {
            event = channel.poll() => match event {
                Some(DataChannelEvent::OnOpen) => {
                    let _ = events.send(NetEvent::Open);
                }
                Some(DataChannelEvent::OnMessage(message)) => {
                    let _ = events.send(NetEvent::Message(message.data.to_vec()));
                }
                Some(DataChannelEvent::OnClose) | None => break,
                Some(_) => {}
            },
            command = commands.recv() => match command {
                Some(NetCommand::Send(bytes)) => {
                    if let Err(error) = channel.send(BytesMut::from(&bytes[..])).await {
                        let _ = events.send(NetEvent::SendFailed(bytes.len(), error.to_string()));
                    }
                }
                Some(NetCommand::Close) | None => break,
            },
        }
    }
    channel.close().await?;
    host.connection.close().await?;
    joiner.connection.close().await?;
    let _ = events.send(NetEvent::Closed);
    Ok(())
}

fn spawn_network() -> (mpsc::UnboundedSender<NetCommand>, std_mpsc::Receiver<NetEvent>, thread::JoinHandle<()>) {
    let (command_tx, command_rx) = mpsc::unbounded_channel();
    let (event_tx, event_rx) = std_mpsc::channel();
    let handle = thread::Builder::new()
        .name("net".to_owned())
        .spawn(move || {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .expect("tokio runtime");
            runtime.block_on(async move {
                if let Err(error) = run_network(command_rx, event_tx.clone()).await {
                    let _ = event_tx.send(NetEvent::Failed(error.to_string()));
                }
            });
        })
        .expect("network thread");
    (command_tx, event_rx, handle)
}

fn message(sequence: u32, size: usize) -> Vec<u8> {
    let mut bytes = vec![(sequence % 251) as u8; size.max(4)];
    bytes[..4].copy_from_slice(&sequence.to_le_bytes());
    bytes
}

fn main() {
    let (commands, events, network) = spawn_network();
    let started = Instant::now();
    let small_count: u32 = 1000;
    let large_sizes = [16 * 1024, 64 * 1024, 256 * 1024];
    let mut plan: Vec<(u32, usize)> = (0..small_count).map(|sequence| (sequence, 1024)).collect();
    for (index, size) in large_sizes.iter().enumerate() {
        plan.push((small_count + index as u32, *size));
    }
    let mut next = 0usize;
    let mut open_at = None;
    let mut received: Vec<(u32, usize, Duration)> = Vec::new();
    let mut corrupt = 0usize;
    let mut frames = 0u64;
    loop {
        frames += 1;
        while let Ok(event) = events.try_recv() {
            match event {
                NetEvent::Signaling(kind, json, at) => {
                    let candidates = json.matches("a=candidate").count();
                    println!("{kind}: {} bytes json, {candidates} candidates, ready after {:?}", json.len(), at);
                    if std::env::var("SF_PRINT_SDP").is_ok() {
                        println!("{json}");
                    }
                }
                NetEvent::State(name, state) => println!("{name} state {state} at {:?}", started.elapsed()),
                NetEvent::Open => {
                    open_at = Some(started.elapsed());
                    println!("data channel open at {:?}", started.elapsed());
                }
                NetEvent::Message(bytes) => {
                    let sequence = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
                    if bytes[4..].iter().any(|byte| *byte != (sequence % 251) as u8) {
                        corrupt += 1;
                    }
                    received.push((sequence, bytes.len(), started.elapsed()));
                }
                NetEvent::Closed => println!("network closed at {:?}", started.elapsed()),
                NetEvent::SendFailed(size, error) => {
                    println!("send of {size} bytes failed: {error}");
                    plan.retain(|entry| entry.1 != size);
                    next = next.min(plan.len());
                }
                NetEvent::Failed(error) => panic!("network failed: {error}"),
            }
        }
        if open_at.is_some() {
            let burst_end = (next + 100).min(plan.len());
            while next < burst_end {
                let (sequence, size) = plan[next];
                commands.send(NetCommand::Send(message(sequence, size))).expect("send command");
                next += 1;
            }
        }
        let done = received.len() == plan.len();
        let timed_out = started.elapsed() > Duration::from_secs(20);
        if done || timed_out {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    let in_order = received.windows(2).all(|pair| pair[0].0 < pair[1].0);
    let small_done = received.iter().filter(|entry| entry.1 == 1024).map(|entry| entry.2).max();
    println!(
        "received {}/{} messages, in order: {in_order}, corrupt: {corrupt}, frames: {frames}",
        received.len(),
        plan.len()
    );
    if let (Some(open), Some(last_small)) = (open_at, small_done) {
        println!("1000 x 1 KiB echoed in {:?}", last_small - open);
    }
    for size in large_sizes {
        let got = received.iter().find(|entry| entry.1 == size);
        println!("large message {size} bytes echoed: {}", got.is_some());
    }
    commands.send(NetCommand::Close).expect("close command");
    network.join().expect("network thread join");
    println!("total {:?}", started.elapsed());
}
~~~

### 2.3 Measurements (M4, macOS)

| Metric | Value |
|---|---|
| clean release build, dependencies included | 25.1 s |
| clean debug build | 15.5 s |
| crates in the normal dependency tree | 172 unique (215 packages in Cargo.lock) |
| release binary | 7.4 MB |
| ICE gathering complete, host candidates only | 0.24 to 0.6 ms |
| ICE gathering complete, with STUN (Google, Cloudflare) | 30 to 45 ms |
| offer JSON | 666 bytes (host only) to 880 bytes (with srflx) |
| ICE + DTLS connected | 205 to 247 ms |
| channel open, in-band DCEP, loopback | about 2.21 s |
| channel open, negotiated id 0, loopback | about 1.21 s |
| channel open, negotiated, with STUN | 0.92 to 1.25 s |
| channel open, negotiated, LAN address, no STUN | 0.26 s |
| 1000 x 1 KiB echoed | 15 ms release, 44 ms debug, in order, 0 corrupt |
| 16 KiB and 64 KiB messages | delivered |
| 256 KiB message | send fails: "outbound packet larger than maximum message size" |

The debug log explains the open delay on loopback: the first SCTP INIT is lost and only retransmitted after the 1 s RTO. With in-band DCEP, about 1 s more passes before the DCEP OPEN is sent. Negotiated channels avoid that second delay.

### 2.4 Candidates compared

| | webrtc 0.21.3 | rtc 0.21.3 | str0m 0.26.0 | datachannel 0.16.1 |
|---|---|---|---|---|
| model | async, does its own I/O and gathering | Sans-I/O core of webrtc-rs | Sans-I/O, synchronous | bindings to C++ libdatachannel 0.23.2; callbacks on its own threads |
| ICE gathering | host, srflx (STUN), relay (TURN), mDNS | you bind the sockets and call `add_local_candidate`; `rtc-stun` and `rtc-turn` help | you bind the sockets and add candidates; no TURN, no NIC enumeration | complete (libjuice), with TURN |
| native dependencies | ring (cc) | ring (cc) | aws-lc-sys (cmake and cc) in every configuration: the `rust-crypto` feature still pulls aws-lc-rs, because str0m-rust-crypto enables the `rcgen` feature of dimpl, which enables `aws-lc-rs` | CMake, a C++ toolchain, clang (bindgen), OpenSSL (the `vendored` feature builds openssl-src and needs Perl) |
| clean release build | 25.1 s (full loopback) | not built | 43.2 s with aws-lc-rs, 45.9 s with rust-crypto (offer-only probe) | 42.7 s with vendored (create-only probe) |
| crates (normal tree / Cargo.lock) | 172 / 215 | not measured | 83 / 115 with aws-lc-rs, 108 / 144 with rust-crypto | 51 / 81 |
| probe binary | 7.4 MB | | 3.9 MB | 7.2 MB |
| data-channel-only offer | yes | yes | yes: `sdp_api().add_channel(..)`, then `apply()`, gives a 481-byte SDP | yes |
| license | MIT/Apache-2.0 | MIT/Apache-2.0 | MIT OR Apache-2.0 | MPL-2.0 |
| iOS and Android | pure Rust plus ring, should cross-compile (not verified) | same | its README lists both as compiled but not tested | needs CMake and OpenSSL cross builds |
| maturity | the 0.21 rewrite is three months old | same code base | mature, used in production SFUs | mature C++ library |

### 2.5 Recommendation

Use webrtc 0.21.3. The workspace already declares `webrtc = "0.21"`; pin it to `=0.21.3`. The reasons:

- It is the only Rust stack that performs the whole of ICE itself (STUN, TURN, mDNS) with no C toolchain beyond `cc`. That matters with five targets.
- It was verified end to end here, and its descriptions use the browser JSON format.
- If tokio ever becomes a problem, the Sans-I/O `rtc` crate is the escape hatch: same protocol code, but you bring the sockets.

str0m is the better-engineered Sans-I/O library, but it has no TURN and always needs aws-lc-sys. datachannel breaks the Rust-only rule and complicates mobile builds.

### 2.6 Driving it from the non-async game loop

This is the pattern the example uses, and the one recommended for `sf-net`:

1. `spawn_network()` starts one OS thread. That thread builds a tokio runtime (`Builder::new_multi_thread().worker_threads(2)` or `new_current_thread()`) and calls `block_on` on the network task.
2. Game to network: `tokio::sync::mpsc::UnboundedSender<NetCommand>`. Its `send` is synchronous and never blocks.
3. Network to game: `std::sync::mpsc::Sender<NetEvent>` (or crossbeam-channel). Once per frame, the game loop calls `try_recv()` until the queue is empty.
4. Inside the network task, `tokio::select!` waits on both `channel.poll()` and `commands.recv()`.
5. Shutdown: send `NetCommand::Close`, then join the thread.

The web backend gives the same shape through `sf_net_poll` (section 3), so `sf-net` can expose a single `poll_events()` API for both.

## 3. Web build: emscripten JS library

The library is `docs/research/sf_net_draft.js`, planned to move to `web/sf_net.js` (see PLAN.md). It is comment-free and ASCII only, and passes `node --check`. It uses `addToLibrary` (available since emscripten 3.1.45; tested with 7.0.5) and one `$SFNET` state object. Every exported function declares `__deps` and `__sig`.

### 3.1 Functions

~~~rust
use std::ffi::{c_char, c_int};

unsafe extern "C" {
    fn sf_ws_open(url: *const c_char) -> c_int;
    fn sf_ws_send_text(ws: c_int, text: *const c_char) -> c_int;
    fn sf_ws_close(ws: c_int) -> c_int;
    fn sf_pc_create(config_json: *const c_char) -> c_int;
    fn sf_pc_create_channel(pc: c_int, label: *const c_char, ordered: c_int, max_retransmits: c_int, negotiated_id: c_int) -> c_int;
    fn sf_pc_create_offer(pc: c_int, gather_timeout_ms: c_int) -> c_int;
    fn sf_pc_accept_offer(pc: c_int, offer_json: *const c_char, gather_timeout_ms: c_int) -> c_int;
    fn sf_pc_accept_answer(pc: c_int, answer_json: *const c_char) -> c_int;
    fn sf_dc_send(dc: c_int, data: *const u8, length: c_int) -> c_int;
    fn sf_dc_buffered_amount(dc: c_int) -> c_int;
    fn sf_dc_close(dc: c_int) -> c_int;
    fn sf_pc_close(pc: c_int) -> c_int;
    fn sf_net_poll(buffer: *mut u8, capacity: c_int) -> c_int;
}
~~~

| Function | Returns | Asynchronous result |
|---|---|---|
| `sf_ws_open(url)` | handle > 0; -1 if the URL is invalid | WS_OPEN, WS_MESSAGE, WS_CLOSE, WS_ERROR |
| `sf_ws_send_text(ws, text)` | 0; -1 if not open; -2 if the browser throws | |
| `sf_ws_close(ws)` | 0; -1 for an unknown handle | WS_CLOSE |
| `sf_pc_create(config_json)` | handle > 0; -1 for bad JSON or a bad config | PC_STATE, DC_INCOMING |
| `sf_pc_create_channel(pc, label, ordered, max_retransmits, negotiated_id)` | handle > 0; -1 for an unknown pc; -2 if the browser throws | DC_OPEN, DC_MESSAGE, DC_CLOSE, DC_ERROR |
| `sf_pc_create_offer(pc, gather_timeout_ms)` | 0; -1 | PC_DESCRIPTION (offer) or PC_ERROR |
| `sf_pc_accept_offer(pc, offer_json, gather_timeout_ms)` | 0; -1; -2 for bad JSON | PC_DESCRIPTION (answer) or PC_ERROR |
| `sf_pc_accept_answer(pc, answer_json)` | 0; -1; -2 for bad JSON | PC_ERROR on failure |
| `sf_dc_send(dc, data, length)` | 0; -1 if not open; -2 if the browser throws (for example above max-message-size) | |
| `sf_dc_buffered_amount(dc)` | bytes; -1 | |
| `sf_dc_close(dc)` | 0; -1 | DC_CLOSE |
| `sf_pc_close(pc)` | 0; -1 | none: the pc and its channel handles are released at once |
| `sf_net_poll(buffer, capacity)` | 0 when the queue is empty; n <= capacity: one record written and removed from the queue; n > capacity: the required size, nothing removed | |

Parameters:

- `config_json`: either a JSON array of ICE servers, such as `[{"urls":"stun:stun.l.google.com:19302"}]`, or a full RTCConfiguration object, such as `{"iceServers":[...],"iceTransportPolicy":"relay"}`.
- `max_retransmits < 0` means reliable.
- `negotiated_id < 0` means an in-band (DCEP) channel.

### 3.2 Event records

Each call to `sf_net_poll` writes one record: `u32 kind | u32 handle | i32 value | u32 length | payload[length] | 0`, all little endian, so n = 17 + length. The trailing 0 lets C read text payloads as strings in place. Handles share one counter for all object kinds, start at 1 and are never reused.

| Kind | Name | handle | value | payload |
|---|---|---|---|---|
| 1 | WS_OPEN | ws | 0 | empty |
| 2 | WS_MESSAGE | ws | 0 text, 1 binary | bytes |
| 3 | WS_CLOSE | ws (released) | close code | reason |
| 4 | WS_ERROR | ws | 0 | empty |
| 5 | PC_DESCRIPTION | pc | 1 offer or 2 answer, plus 4 if gathering timed out | `{"type":...,"sdp":...}` |
| 6 | PC_STATE | pc | index in new, connecting, connected, disconnected, failed, closed | state name |
| 7 | PC_ERROR | pc | 0 | message |
| 8 | DC_INCOMING | new dc | owning pc | label (in-band channels opened by the remote side only) |
| 9 | DC_OPEN | dc | owning pc | empty (sent once per channel) |
| 10 | DC_MESSAGE | dc | 0 text, 1 binary | bytes |
| 11 | DC_CLOSE | dc (released) | owning pc | empty |
| 12 | DC_ERROR | dc | owning pc | message |

### 3.3 Behaviour

- **Non-trickle:** an offer or answer is published at whichever comes first: `iceGatheringState == "complete"`, a null `icecandidate`, or `gather_timeout_ms`. On timeout, the current `localDescription` is published with the candidates gathered so far, and bit 4 of the value is set.
- **Binary data:** `binaryType` is "arraybuffer" on sockets and channels. Text frames are delivered as UTF-8, with value 0.
- **Sending:** `sf_dc_send` copies the bytes out of `HEAPU8` with `slice`, which stays safe with memory growth and SharedArrayBuffer.
- **Closing a pc:** `sf_pc_close` emits no events, because browsers do not fire channel close events on `pc.close()`. Events already queued for the released handles still come out of `sf_net_poll`, so the Rust side must ignore unknown handles.
- **Duplicate opens:** DC_OPEN is guarded to fire once per channel. Without the guard, Chromium 156 fired `open` twice on an incoming in-band channel in 2 of 4 runs.

### 3.4 Link flags

- Pass `-C link-arg=--js-library=<absolute path>/web/sf_net.js`. The simplest way is a build.rs in the binary crate: when `CARGO_CFG_TARGET_OS` is `emscripten`, print `cargo:rustc-link-arg-bins=--js-library=<path>` (built from `CARGO_MANIFEST_DIR`) and `cargo:rerun-if-changed=<path>`.
- `EXPORTED_RUNTIME_METHODS` is not needed. Library code always sees `HEAPU8`, and `UTF8ToString`, `stringToUTF8` and `lengthBytesUTF8` are pulled in by `__deps`. Since emscripten 4.0.7 the heap views are no longer exported by default, so add `-sEXPORTED_RUNTIME_METHODS=HEAPU8,UTF8ToString` only if hand-written JS outside the module needs them.
- `_malloc` and `_free` are not needed either, because the caller owns the poll buffer. If a function ever has to return a heap string, add `'malloc'` to its `__deps` (as emscripten's own libwebsocket.js does) and free the string from Rust.
- The harness linked with `--js-library`, `-sSINGLE_FILE=1` (test only), `-sALLOW_MEMORY_GROWTH=1` and `-sENVIRONMENT=web`. emcc 7.0.5 warns "WASM_BIGINT is deprecated" because rustc passes `-sWASM_BIGINT`; the warning is harmless.
- The workspace sets `unsafe_code = "deny"`, so the FFI module needs `#[allow(unsafe_code)]`. That is a tool directive, and CLAUDE.md allows it because FFI cannot work without it. Edition 2024 also requires `unsafe extern "C"`.
- Drive the frame with `emscripten_set_main_loop(frame, 0, 0)` and never block.

### 3.5 Verified in headless Chromium 156.0.8078.4

A Rust harness (wasm32-unknown-emscripten, emscripten 7.0.5) ran against a local ws echo server. It passed all 6 runs:

- **Guards:** `sf_ws_send_text` before open returned -1, `sf_dc_send` on an unknown handle -1, invalid JSON config -1, and `sf_dc_send` after `sf_pc_close` -1.
- **WebSocket:** open in 12 to 32 ms, text echo correct, close 1000. The query string reached the server intact.
- **Offer with Google STUN:** 1058 bytes and 4 candidates, ready at 164 ms.
- **Answer with no ICE servers:** 779 bytes and 2 candidates, at 231 ms.
- **Connection:** connected at 248 ms. The negotiated channel (id 0) and an in-band unordered channel with `maxRetransmits: 0` opened at 248 to 251 ms. DC_INCOMING carried the label "events".
- **Echo:** 500 x 1 KiB plus 16 KiB, 64 KiB and 256 KiB came back in 50 to 67 ms, in order, with 0 corrupt. Sending 300000 bytes returned -2, because Chrome's max-message-size is 262144.
- **Gathering timeout:** with an unreachable STUN server (10.255.255.1) and a 500 ms timeout, PC_DESCRIPTION arrived with value 5 at 547 ms, carrying the host candidates.
- **Poll buffer:** starting at 32 bytes, it grew 4 times to 262161 through the required-size return value.

## 4. STUN and TURN

### 4.1 STUN (tested from headless Chromium 156 on 2026-12-13)

| URL | Result |
|---|---|
| `stun:stun.l.google.com:19302` | srflx in 31 ms |
| `stun:stun1.l.google.com:19302` to `stun:stun4.l.google.com:19302` | srflx in 37 to 43 ms |
| `stun:stun.cloudflare.com:3478` | srflx in 40 ms (webrtc-rs native also verified) |
| `stun:global.stun.twilio.com:3478` | srflx in 42 ms |
| `stun:stun.nextcloud.com:443` | srflx in 64 ms |
| `stun:stun.relay.metered.ca:80` | srflx in 61 ms |
| `stun:stun.cloudflare.com:53` | no response (12 s timeout) |
| `stun:stun.services.mozilla.com:3478` | dead: no DNS record |
| `stun:openrelay.metered.ca:80` | dead: resolves to 192.0.2.1 (a documentation address) |

Cloudflare also documents `stun:stun.cloudflare.com:443`, which was not tested. Recommended set: `[{"urls":["stun:stun.l.google.com:19302","stun:stun.cloudflare.com:3478"]}]`. Keep the list short, because every URL adds gathering work.

### 4.2 TURN

| Option | Status | Limits and access |
|---|---|---|
| PeerJS default TURN (`turn:eu-0.turn.peerjs.com:3478`, `turn:us-0.turn.peerjs.com:3478`, user `peerjs`, credential `peerjsp`, hard-coded in peerjs 1.5.x) | dead: no DNS A record; Chromium reports error 701; a relay-only loopback never connects | |
| Open Relay legacy (`openrelay.metered.ca`, ports 80 and 443, `openrelayproject` / `openrelayproject`) | dead: resolves to 192.0.2.1; gathering times out | |
| Open Relay static auth (`staticauth.openrelay.metered.ca`, ports 80 and 443, coturn shared-secret scheme with the published secret) | not verified | listed by Metered for Nextcloud Talk and Matrix |
| Metered free plan | sign-up, API key | 20 GB per month; `https://<app>.metered.live/api/v1/turn/credentials?apiKey=<key>` returns `iceServers`; ports 80 and 443; UDP, TCP and TLS |
| Cloudflare Realtime TURN | account plus a TURN key; credentials minted server side | first 1000 GB of egress per month free (shared with the SFU), then $0.05/GB; see below |
| ExpressTURN free plan | sign-up (email, password, website); static username and password from the dashboard | 1000 GB per month; TCP and UDP on 3478 (ports 80 and 443 and TURNS are premium) |

Cloudflare details:

- Credentials: `POST https://rtc.live.cloudflare.com/v1/turn/keys/<TURN_KEY_ID>/credentials/generate-ice-servers` with `Authorization: Bearer <TURN key API token>` and body `{"ttl":86400}`. It answers 201 with `iceServers`.
- URLs:
  - `turn:turn.cloudflare.com:3478?transport=udp`
  - `turn:turn.cloudflare.com:443?transport=udp`
  - `turn:turn.cloudflare.com:3478?transport=tcp`
  - `turn:turn.cloudflare.com:80?transport=tcp`
  - `turn:turn.cloudflare.com:443?transport=tcp`
  - `turns:turn.cloudflare.com:5349?transport=tcp`
  - `turns:turn.cloudflare.com:443?transport=tcp`
- Per-allocation limits: above 5 new IPs per second, 5 to 10 kpps or 50 to 100 Mbps, packets are dropped.

Twilio and Xirsys were not evaluated (paid plans or trial credit).

### 4.3 Recommendation

- Ship with STUN only, and accept that some NAT pairs (symmetric NAT, CGNAT, strict firewalls) will fail. Show a clear "connection failed" message that mentions TURN.
- Let the host configure optional TURN servers in the settings, and pass them as the `config_json` or `RTCIceServer` list.
- If a hosted TURN is ever offered, use Cloudflare. `sf-signal` would keep the TURN key and expose a small endpoint that returns short-lived `iceServers`. Never ship a TURN key in the client.

## 5. Risks and open points

1. The PeerJS cloud is a free third-party service with no SLA, and it sits behind a Cloudflare rate limit: about 180 connections in 10 minutes earned a one-hour ban. Mitigations: one socket per client, backoff, no CI usage, and `sf-signal` as a configurable fallback URL.
2. The cloud keeps no queue and sends no LEAVE. Offers to an offline id are dropped with an immediate EXPIRE. A host that leaves is detected through EXPIRE replies or through the data channel state.
3. Native-to-browser interop (webrtc-rs 0.21.3 against Chrome, Firefox and Safari) was not tested here. Only native-native and browser-browser were. This must be the first integration test (see the PLAN.md criterion).
4. The webrtc-rs 0.21 rewrite is young. The 1.2 to 2.2 s channel open on loopback (SCTP INIT retransmission) needs checking on real networks. Negotiated channels help.
5. Browsers obfuscate host candidates as mDNS `.local` names. LAN play between a native peer and a browser depends on webrtc-rs mDNS resolution, or falls back to srflx. Not tested.
6. max-message-size differs per stack (webrtc-rs 65536, Chrome 262144). Fragment at 16 KiB or less.
7. No free TURN works without an account. Cloudflare TURN needs server-side credential minting.
8. The 20000-byte frame limit on the cloud: a non-trickle SDP with many interfaces, IPv6 and TURN candidates can reach several KB, so keep metadata small.
9. The workspace sets `unsafe_code = "deny"`, so the FFI module needs a local allow.
10. Safari and Firefox were not tested with the JS library, and iOS and Android builds of webrtc-rs were not attempted.

## 6. Reproduction

Experiments live in the session scratch directory, which may be cleaned: `/private/tmp/claude-501/s/856437357518/scratchpad/webrtc-research`. Its subdirectories:

- `node-tests`, `recheck`: PeerJS live tests (Node, ws). Results are in `results_*.json`.
- `native-webrtc`: the example from 2.2.
- `compare`: the str0m and datachannel build probes.
- `jslib-test`: the Rust emscripten harness, plus Playwright-driven runners for the harness and the ICE probes.
