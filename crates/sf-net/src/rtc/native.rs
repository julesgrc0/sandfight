use std::collections::HashMap;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use bytes::BytesMut;
use crossbeam_channel::{Receiver, Sender, unbounded};
use futures_util::{SinkExt, StreamExt};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;
use webrtc::data_channel::{DataChannel, DataChannelEvent, RTCDataChannelInit};
use webrtc::peer_connection::{
    PeerConnection, PeerConnectionBuilder, PeerConnectionEventHandler, RTCConfigurationBuilder,
    RTCIceGatheringState, RTCIceServer, RTCPeerConnectionState, RTCSessionDescription,
};

use super::core::{BackendCommand, BackendEvent, CHANNEL_ID, ConnId, FAST_CHANNEL_ID};
use super::transport::Backend;
use crate::signaling::{CHANNEL_LABEL, FAST_CHANNEL_LABEL};

const SHUTDOWN_WAIT: Duration = Duration::from_secs(2);
const RUNTIME_GRACE: Duration = Duration::from_millis(500);
const EVERY_INTERFACE: &str = "0.0.0.0:0";
#[cfg(feature = "relay")]
const LOOPBACK: &str = "127.0.0.1:0";

enum NativeCommand {
    Backend(BackendCommand),
    Shutdown,
}

enum SocketCommand {
    Text(String),
    Close,
}

enum PeerCommand {
    Offer { gather_timeout_ms: u32 },
    AcceptOffer { sdp: String, gather_timeout_ms: u32 },
    AcceptAnswer { sdp: String },
    Send(Vec<u8>),
    SendFast(Vec<u8>),
    Close,
}

pub struct NativeBackend {
    commands: UnboundedSender<NativeCommand>,
    events: Receiver<BackendEvent>,
    finished: Receiver<()>,
    thread: Option<JoinHandle<()>>,
    started: Instant,
}

impl NativeBackend {
    pub fn spawn() -> NativeBackend {
        NativeBackend::bound_to(EVERY_INTERFACE)
    }

    #[cfg(feature = "relay")]
    pub fn loopback() -> NativeBackend {
        NativeBackend::bound_to(LOOPBACK)
    }

    fn bound_to(address: &'static str) -> NativeBackend {
        let (commands, command_rx) = unbounded_channel();
        let (event_tx, events) = unbounded();
        let (finished_tx, finished) = unbounded();
        let thread = thread::Builder::new()
            .name("sf-net".to_owned())
            .spawn(move || {
                let Ok(runtime) = tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .enable_all()
                    .build()
                else {
                    let _ =
                        event_tx.send(BackendEvent::SocketClosed("réseau indisponible".to_owned()));
                    let _ = finished_tx.send(());
                    return;
                };
                runtime.block_on(run(address, command_rx, event_tx));
                runtime.shutdown_timeout(RUNTIME_GRACE);
                let _ = finished_tx.send(());
            })
            .ok();
        NativeBackend {
            commands,
            events,
            finished,
            thread,
            started: Instant::now(),
        }
    }
}

impl Backend for NativeBackend {
    fn execute(&mut self, command: BackendCommand) {
        let _ = self.commands.send(NativeCommand::Backend(command));
    }

    fn poll(&mut self, out: &mut Vec<BackendEvent>) {
        out.extend(self.events.try_iter());
    }

    fn now_ms(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }
}

impl Drop for NativeBackend {
    fn drop(&mut self) {
        let _ = self.commands.send(NativeCommand::Shutdown);
        if self.finished.recv_timeout(SHUTDOWN_WAIT).is_ok()
            && let Some(thread) = self.thread.take()
        {
            let _ = thread.join();
        }
    }
}

async fn run(
    address: &'static str,
    mut commands: UnboundedReceiver<NativeCommand>,
    events: Sender<BackendEvent>,
) {
    let mut socket: Option<UnboundedSender<SocketCommand>> = None;
    let mut peers: HashMap<ConnId, UnboundedSender<PeerCommand>> = HashMap::new();
    while let Some(command) = commands.recv().await {
        let command = match command {
            NativeCommand::Backend(command) => command,
            NativeCommand::Shutdown => break,
        };
        match command {
            BackendCommand::OpenSocket { url } => {
                let (tx, rx) = unbounded_channel();
                socket = Some(tx);
                tokio::spawn(run_socket(url, rx, events.clone()));
            }
            BackendCommand::SendText { text } => {
                if let Some(socket) = &socket {
                    let _ = socket.send(SocketCommand::Text(text));
                }
            }
            BackendCommand::CloseSocket => {
                if let Some(socket) = socket.take() {
                    let _ = socket.send(SocketCommand::Close);
                }
            }
            BackendCommand::CreatePeer { conn, ice } => {
                let (tx, rx) = unbounded_channel();
                peers.insert(conn, tx);
                tokio::spawn(run_peer(address, conn, ice, rx, events.clone()));
            }
            BackendCommand::CreateOffer {
                conn,
                gather_timeout_ms,
            } => forward(&peers, conn, PeerCommand::Offer { gather_timeout_ms }),
            BackendCommand::AcceptOffer {
                conn,
                offer_sdp,
                gather_timeout_ms,
            } => forward(
                &peers,
                conn,
                PeerCommand::AcceptOffer {
                    sdp: offer_sdp,
                    gather_timeout_ms,
                },
            ),
            BackendCommand::AcceptAnswer { conn, answer_sdp } => {
                forward(&peers, conn, PeerCommand::AcceptAnswer { sdp: answer_sdp })
            }
            BackendCommand::SendBytes { conn, bytes } => {
                forward(&peers, conn, PeerCommand::Send(bytes))
            }
            BackendCommand::SendFast { conn, bytes } => {
                forward(&peers, conn, PeerCommand::SendFast(bytes))
            }
            BackendCommand::ClosePeer { conn } => {
                if let Some(peer) = peers.remove(&conn) {
                    let _ = peer.send(PeerCommand::Close);
                }
            }
        }
    }
}

fn forward(
    peers: &HashMap<ConnId, UnboundedSender<PeerCommand>>,
    conn: ConnId,
    command: PeerCommand,
) {
    if let Some(peer) = peers.get(&conn) {
        let _ = peer.send(command);
    }
}

async fn run_socket(
    url: String,
    mut commands: UnboundedReceiver<SocketCommand>,
    events: Sender<BackendEvent>,
) {
    let stream = match connect_async(url.as_str()).await {
        Ok((stream, _)) => stream,
        Err(error) => {
            let _ = events.send(BackendEvent::SocketClosed(error.to_string()));
            return;
        }
    };
    let _ = events.send(BackendEvent::SocketOpen);
    let (mut sink, mut source) = stream.split();
    loop {
        tokio::select! {
            incoming = source.next() => match incoming {
                Some(Ok(Message::Text(text))) => {
                    let _ = events.send(BackendEvent::SocketText(text.to_string()));
                }
                Some(Ok(Message::Close(_))) | None => {
                    let _ = events.send(BackendEvent::SocketClosed("connexion fermée".to_owned()));
                    break;
                }
                Some(Err(error)) => {
                    let _ = events.send(BackendEvent::SocketClosed(error.to_string()));
                    break;
                }
                Some(Ok(_)) => {}
            },
            command = commands.recv() => match command {
                Some(SocketCommand::Text(text)) => {
                    if let Err(error) = sink.send(Message::Text(text.into())).await {
                        let _ = events.send(BackendEvent::SocketClosed(error.to_string()));
                        break;
                    }
                }
                Some(SocketCommand::Close) | None => {
                    let _ = sink.close().await;
                    break;
                }
            },
        }
    }
}

struct Handler {
    conn: ConnId,
    gathered: UnboundedSender<()>,
    events: Sender<BackendEvent>,
}

#[async_trait::async_trait]
impl PeerConnectionEventHandler for Handler {
    async fn on_ice_gathering_state_change(&self, state: RTCIceGatheringState) {
        if state == RTCIceGatheringState::Complete {
            let _ = self.gathered.send(());
        }
    }

    async fn on_connection_state_change(&self, state: RTCPeerConnectionState) {
        if state == RTCPeerConnectionState::Failed {
            let _ = self.events.send(BackendEvent::PeerFailed {
                conn: self.conn,
                reason: "connexion perdue".to_owned(),
            });
        }
    }
}

async fn run_peer(
    address: &'static str,
    conn: ConnId,
    ice: Vec<String>,
    mut commands: UnboundedReceiver<PeerCommand>,
    events: Sender<BackendEvent>,
) {
    if let Err(reason) = drive_peer(address, conn, ice, &mut commands, &events).await {
        let _ = events.send(BackendEvent::PeerFailed { conn, reason });
    }
}

async fn drive_peer(
    address: &'static str,
    conn: ConnId,
    ice: Vec<String>,
    commands: &mut UnboundedReceiver<PeerCommand>,
    events: &Sender<BackendEvent>,
) -> Result<(), String> {
    let (gathered_tx, mut gathered) = unbounded_channel();
    let servers = ice
        .into_iter()
        .map(|url| RTCIceServer {
            urls: vec![url],
            ..Default::default()
        })
        .collect::<Vec<_>>();
    let configuration = RTCConfigurationBuilder::new()
        .with_ice_servers(servers)
        .build();
    let connection = PeerConnectionBuilder::new()
        .with_configuration(configuration)
        .with_handler(Arc::new(Handler {
            conn,
            gathered: gathered_tx,
            events: events.clone(),
        }))
        .with_udp_addrs(vec![address])
        .build()
        .await
        .map_err(|error| error.to_string())?;
    let channel = connection
        .create_data_channel(
            CHANNEL_LABEL,
            Some(RTCDataChannelInit {
                ordered: true,
                negotiated: Some(CHANNEL_ID),
                ..Default::default()
            }),
        )
        .await
        .map_err(|error| error.to_string())?;
    let fast = connection
        .create_data_channel(
            FAST_CHANNEL_LABEL,
            Some(RTCDataChannelInit {
                ordered: false,
                max_retransmits: Some(0),
                negotiated: Some(FAST_CHANNEL_ID),
                ..Default::default()
            }),
        )
        .await
        .map_err(|error| error.to_string())?;
    let result = pump_peer(
        conn,
        &connection,
        (&channel, &fast),
        &mut gathered,
        commands,
        events,
    )
    .await;
    let _ = fast.close().await;
    let _ = channel.close().await;
    let _ = connection.close().await;
    result
}

async fn pump_peer(
    conn: ConnId,
    connection: &impl PeerConnection,
    (channel, fast): (&Arc<dyn DataChannel>, &Arc<dyn DataChannel>),
    gathered: &mut UnboundedReceiver<()>,
    commands: &mut UnboundedReceiver<PeerCommand>,
    events: &Sender<BackendEvent>,
) -> Result<(), String> {
    let mut fast_open = false;
    loop {
        tokio::select! {
            event = fast.poll() => match event {
                Some(DataChannelEvent::OnOpen) => fast_open = true,
                Some(DataChannelEvent::OnMessage(message)) => {
                    let _ = events.send(BackendEvent::FastBytes {
                        conn,
                        bytes: message.data.to_vec(),
                    });
                }
                Some(DataChannelEvent::OnClose) | None => {
                    let _ = events.send(BackendEvent::ChannelClosed { conn });
                    return Ok(());
                }
                Some(_) => {}
            },
            event = channel.poll() => match event {
                Some(DataChannelEvent::OnOpen) => {
                    let _ = events.send(BackendEvent::ChannelOpen { conn });
                }
                Some(DataChannelEvent::OnMessage(message)) => {
                    let _ = events.send(BackendEvent::ChannelBytes {
                        conn,
                        bytes: message.data.to_vec(),
                    });
                }
                Some(DataChannelEvent::OnClose) | None => {
                    let _ = events.send(BackendEvent::ChannelClosed { conn });
                    return Ok(());
                }
                Some(_) => {}
            },
            command = commands.recv() => match command {
                None | Some(PeerCommand::Close) => return Ok(()),
                Some(PeerCommand::Offer { gather_timeout_ms }) => {
                    let offer = connection.create_offer(None).await.map_err(|e| e.to_string())?;
                    connection.set_local_description(offer).await.map_err(|e| e.to_string())?;
                    let sdp = gathered_description(connection, gathered, gather_timeout_ms).await?;
                    let _ = events.send(BackendEvent::Description { conn, sdp });
                }
                Some(PeerCommand::AcceptOffer { sdp, gather_timeout_ms }) => {
                    let offer = RTCSessionDescription::offer(sdp).map_err(|e| e.to_string())?;
                    connection.set_remote_description(offer).await.map_err(|e| e.to_string())?;
                    let answer = connection.create_answer(None).await.map_err(|e| e.to_string())?;
                    connection.set_local_description(answer).await.map_err(|e| e.to_string())?;
                    let sdp = gathered_description(connection, gathered, gather_timeout_ms).await?;
                    let _ = events.send(BackendEvent::Description { conn, sdp });
                }
                Some(PeerCommand::AcceptAnswer { sdp }) => {
                    let answer = RTCSessionDescription::answer(sdp).map_err(|e| e.to_string())?;
                    connection.set_remote_description(answer).await.map_err(|e| e.to_string())?;
                }
                Some(PeerCommand::SendFast(bytes)) => {
                    if fast_open {
                        let _ = fast.send(BytesMut::from(&bytes[..])).await;
                    }
                }
                Some(PeerCommand::Send(bytes)) => {
                    channel
                        .send(BytesMut::from(&bytes[..]))
                        .await
                        .map_err(|e| e.to_string())?;
                }
            },
        }
    }
}

async fn gathered_description(
    connection: &impl PeerConnection,
    gathered: &mut UnboundedReceiver<()>,
    gather_timeout_ms: u32,
) -> Result<String, String> {
    let limit = Duration::from_millis(u64::from(gather_timeout_ms));
    let _ = tokio::time::timeout(limit, gathered.recv()).await;
    connection
        .local_description()
        .await
        .map(|description| description.sdp)
        .ok_or_else(|| "description locale absente".to_owned())
}
