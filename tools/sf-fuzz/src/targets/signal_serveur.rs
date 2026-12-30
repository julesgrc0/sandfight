use super::label;
use crate::engine::Target;
use futures_util::{SinkExt, StreamExt};
use sf_signal::{ServerConfig, serve};
use std::net::SocketAddr;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::{Builder, Runtime};
use tokio::sync::Mutex;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

const HEALTHY_WAIT: Duration = Duration::from_millis(700);
const PACE: Duration = Duration::from_millis(2);
const IO_WAIT: Duration = Duration::from_millis(200);

pub fn target() -> Target {
    Target {
        name: "signal-serveur",
        corpus,
        run,
    }
}

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

struct Harness {
    runtime: Runtime,
    healthy: Mutex<Option<Socket>>,
    address: SocketAddr,
}

fn harness() -> &'static Harness {
    static HARNESS: OnceLock<Harness> = OnceLock::new();
    HARNESS.get_or_init(|| {
        let runtime = Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("runtime");
        let listener = runtime
            .block_on(TcpListener::bind("127.0.0.1:0"))
            .expect("bind");
        let address = listener.local_addr().expect("address");
        let config = ServerConfig {
            frames_per_second: 10_000,
            ..ServerConfig::default()
        };
        runtime.spawn(serve(listener, config));
        Harness {
            runtime,
            healthy: Mutex::new(None),
            address,
        }
    })
}

fn request(path: &str) -> Vec<u8> {
    format!(
        "GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n"
    )
    .into_bytes()
}

fn with_mode(mode: u8, body: &[u8]) -> Vec<u8> {
    let mut bytes = vec![mode];
    bytes.extend_from_slice(body);
    bytes
}

fn corpus() -> Vec<Vec<u8>> {
    let frames: Vec<Vec<u8>> = [
        r#"{"type":"HEARTBEAT"}"#,
        r#"{"type":"OFFER","dst":"pair","payload":{"type":"data","connectionId":"c1","label":"l","serialization":"binary","reliable":true,"sdp":{"type":"offer","sdp":"v=0\r\no=- 1 1 IN IP4 0.0.0.0\r\ns=-\r\nt=0 0\r\n"}}}"#,
        r#"{"type":"ANSWER","dst":"pair","payload":{"type":"data","connectionId":"c1","sdp":{"type":"answer","sdp":"v=0\r\no=- 1 1 IN IP4 0.0.0.0\r\ns=-\r\nt=0 0\r\n"}}}"#,
        r#"{"type":"CANDIDATE","dst":"pair","payload":{"type":"data","connectionId":"c1","candidate":{"candidate":"x"}}}"#,
        r#"{"type":"LEAVE"}"#,
    ]
    .iter()
    .map(|text| text.as_bytes().to_vec())
    .collect();
    let joined = frames.join(&0);
    vec![
        with_mode(
            0,
            &request("/peerjs?key=peerjs&id=hostile&token=t&version=1.5.4"),
        ),
        with_mode(3, b"/peerjs?key=peerjs&id=hostile&token=t&version=1.5.4"),
        with_mode(1, &joined),
        with_mode(2, &joined),
    ]
}

fn unique_id() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    format!("sain{}", NEXT.fetch_add(1, Ordering::Relaxed))
}

fn url(address: SocketAddr, id: &str) -> String {
    format!("ws://{address}/peerjs?key=peerjs&id={id}&token=t&version=1.5.4")
}

async fn hostile(address: SocketAddr, mode: u8, body: &[u8]) {
    match mode % 4 {
        0 => raw(address, body).await,
        3 => {
            let path: String = String::from_utf8_lossy(body)
                .chars()
                .filter(|letter| letter.is_ascii_graphic())
                .collect();
            raw(address, &request(&path)).await;
        }
        mode => frames(address, mode == 2, body).await,
    }
}

async fn raw(address: SocketAddr, bytes: &[u8]) {
    if let Ok(Ok(mut stream)) = timeout(IO_WAIT, TcpStream::connect(address)).await {
        let _ = timeout(IO_WAIT, stream.write_all(bytes)).await;
        let _ = stream.shutdown().await;
    }
}

async fn frames(address: SocketAddr, binary: bool, body: &[u8]) {
    let id = unique_id();
    let Ok(Ok((mut socket, _))) = timeout(IO_WAIT, connect_async(url(address, &id))).await else {
        return;
    };
    let parts = if body.is_empty() {
        vec![body]
    } else {
        body.split(|byte| *byte == 0).take(32).collect()
    };
    for part in parts {
        let message = if binary {
            Message::binary(part.to_vec())
        } else {
            Message::text(String::from_utf8_lossy(part).into_owned())
        };
        if timeout(IO_WAIT, socket.send(message)).await.is_err() {
            return;
        }
    }
    let _ = timeout(Duration::from_millis(20), socket.next()).await;
}

const PROBE: &str = r#"{"type":"CANDIDATE","dst":"sain","payload":{"type":"data","connectionId":"c1","candidate":{"candidate":"x"}}}"#;

async fn healthy(harness: &Harness) -> Result<(), String> {
    let mut slot = harness.healthy.lock().await;
    let verdict = probe(harness, &mut slot).await;
    if verdict.is_err() {
        *slot = None;
    }
    verdict
}

async fn probe(harness: &Harness, slot: &mut Option<Socket>) -> Result<(), String> {
    if slot.is_none() {
        let (mut socket, _) = timeout(HEALTHY_WAIT, connect_async(url(harness.address, "sain")))
            .await
            .map_err(|_| "connexion trop lente".to_string())?
            .map_err(|error| format!("connexion refusée : {error}"))?;
        let opened = timeout(HEALTHY_WAIT, socket.next()).await;
        if !matches!(opened, Ok(Some(Ok(_)))) {
            return Err(format!("pas de OPEN : {opened:?}"));
        }
        *slot = Some(socket);
    }
    let socket = slot.as_mut().ok_or("aucune connexion")?;
    timeout(HEALTHY_WAIT, socket.send(Message::text(PROBE)))
        .await
        .map_err(|_| "envoi trop lent".to_string())?
        .map_err(|error| format!("envoi refusé : {error}"))?;
    match timeout(HEALTHY_WAIT, socket.next()).await {
        Ok(Some(Ok(Message::Text(text)))) if text.contains("CANDIDATE") => Ok(()),
        other => Err(format!("réponse inattendue : {other:?}")),
    }
}

fn run(input: &[u8]) -> u64 {
    let harness = harness();
    let (mode, body) = input
        .split_first()
        .map_or((0, &[][..]), |(mode, body)| (*mode, body));
    let address = harness.address;
    let served = harness.runtime.block_on(async {
        hostile(address, mode, body).await;
        let served = healthy(harness).await;
        tokio::time::sleep(PACE).await;
        served
    });
    assert!(
        served.is_ok(),
        "le serveur sain ne repond plus : {served:?}"
    );
    label(&format!("mode{}", mode % 4))
}
