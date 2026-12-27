#![cfg(any(
    target_os = "linux",
    target_os = "macos",
    target_os = "ios",
    target_os = "windows"
))]

mod guest;
mod host;
#[cfg(any(target_os = "linux", test))]
mod seats;
#[allow(unsafe_code)]
mod support;

use guest::Guest;
use host::{Host, HostSide};
use sf_net::{Radio, RadioCommand, RadioEvent};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self as events, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tokio::task::LocalSet;
use tokio::time::{sleep, timeout};

pub use support::{Support, support};

const QUEUE_FRAMES: usize = 64;
const DROP_PATIENCE: Duration = Duration::from_secs(2);
const SHUT_PATIENCE: Duration = Duration::from_millis(1_500);
const UNREGISTER_PAUSE: Duration = Duration::from_millis(100);
const PREDECESSOR_PATIENCE: Duration = Duration::from_secs(5);
const PREDECESSOR_PAUSE: Duration = Duration::from_millis(20);

const SERVICE: bluest::Uuid = bluest::Uuid::from_u128(0x5af1d000_7c2e_4b6a_9d3e_2f0c8a51b601);
const CARD: bluest::Uuid = bluest::Uuid::from_u128(0x5af1d001_7c2e_4b6a_9d3e_2f0c8a51b601);
const SEAT: bluest::Uuid = bluest::Uuid::from_u128(0x5af1d002_7c2e_4b6a_9d3e_2f0c8a51b601);
const UP: bluest::Uuid = bluest::Uuid::from_u128(0x5af1d003_7c2e_4b6a_9d3e_2f0c8a51b601);
const DOWN: [bluest::Uuid; 3] = [
    bluest::Uuid::from_u128(0x5af1d010_7c2e_4b6a_9d3e_2f0c8a51b601),
    bluest::Uuid::from_u128(0x5af1d011_7c2e_4b6a_9d3e_2f0c8a51b601),
    bluest::Uuid::from_u128(0x5af1d012_7c2e_4b6a_9d3e_2f0c8a51b601),
];
const NO_SEAT: u8 = 255;

const OFF: &str = "Activez le Bluetooth";
const FORBIDDEN: &str = "Autorisez le Bluetooth dans les réglages";
const UNAVAILABLE: &str = "Bluetooth indisponible";

static CLOSING: AtomicUsize = AtomicUsize::new(0);

struct FrameQueue<T>(mpsc::Sender<T>);

fn frame_queue<T>() -> (FrameQueue<T>, mpsc::Receiver<T>) {
    let (sender, receiver) = mpsc::channel(QUEUE_FRAMES);
    (FrameQueue(sender), receiver)
}

impl<T> FrameQueue<T> {
    fn push(&self, frame: T) {
        if self.0.try_send(frame).is_err() {
            log::debug!("trame Bluetooth abandonnée");
        }
    }
}

pub struct BluetoothRadio {
    commands: Option<mpsc::UnboundedSender<RadioCommand>>,
    events: Receiver<RadioEvent>,
    done: Receiver<()>,
    closing: Arc<AtomicBool>,
    running: bool,
    born: Instant,
}

impl BluetoothRadio {
    pub fn new() -> BluetoothRadio {
        let (commands, inbox) = mpsc::unbounded_channel();
        let (outbox, events) = events::channel();
        let (finished, done) = events::channel();
        let closing = Arc::new(AtomicBool::new(false));
        let own = Arc::clone(&closing);
        let failures = outbox.clone();
        let spawned = thread::Builder::new()
            .name("sf-bluetooth".to_string())
            .spawn(move || {
                run(inbox, outbox, &own);
                CLOSING.fetch_sub(1, Ordering::SeqCst);
                let _ = finished.send(());
            });
        if let Err(error) = &spawned {
            log::warn!("fil Bluetooth impossible : {error}");
            let _ = failures.send(RadioEvent::Failed(UNAVAILABLE.to_string()));
        }
        BluetoothRadio {
            commands: Some(commands),
            events,
            done,
            closing,
            running: spawned.is_ok(),
            born: Instant::now(),
        }
    }
}

impl Default for BluetoothRadio {
    fn default() -> BluetoothRadio {
        BluetoothRadio::new()
    }
}

impl Radio for BluetoothRadio {
    fn execute(&mut self, command: RadioCommand) {
        if let Some(commands) = &self.commands {
            let _ = commands.send(command);
        }
    }

    fn poll(&mut self, out: &mut Vec<RadioEvent>) {
        out.extend(self.events.try_iter());
    }

    fn now_ms(&self) -> u64 {
        u64::try_from(self.born.elapsed().as_millis()).unwrap_or(u64::MAX)
    }
}

impl Drop for BluetoothRadio {
    fn drop(&mut self) {
        if !self.running {
            return;
        }
        CLOSING.fetch_add(1, Ordering::SeqCst);
        self.closing.store(true, Ordering::SeqCst);
        self.commands = None;
        let _ = self.done.recv_timeout(DROP_PATIENCE);
    }
}

fn run(
    mut commands: mpsc::UnboundedReceiver<RadioCommand>,
    events: Sender<RadioEvent>,
    closing: &AtomicBool,
) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build();
    match runtime {
        Ok(runtime) => {
            LocalSet::new().block_on(&runtime, serve(commands, events, closing));
            runtime.shutdown_timeout(UNREGISTER_PAUSE);
        }
        Err(error) => {
            log::warn!("moteur Bluetooth impossible : {error}");
            let _ = events.send(RadioEvent::Failed(UNAVAILABLE.to_string()));
            while commands.blocking_recv().is_some() {}
        }
    }
}

async fn predecessors_gone(closing: &AtomicBool) {
    let waited = async {
        while CLOSING.load(Ordering::SeqCst) > usize::from(closing.load(Ordering::SeqCst)) {
            sleep(PREDECESSOR_PAUSE).await;
        }
    };
    let _ = timeout(PREDECESSOR_PATIENCE, waited).await;
}

async fn serve(
    mut commands: mpsc::UnboundedReceiver<RadioCommand>,
    events: Sender<RadioEvent>,
    closing: &AtomicBool,
) {
    let mut guest = Guest::new(events.clone());
    let mut host = Host::new(events.clone());
    while let Some(command) = commands.recv().await {
        let starts = matches!(
            command,
            RadioCommand::Host { .. } | RadioCommand::Scan | RadioCommand::Connect { .. }
        );
        if starts {
            if closing.load(Ordering::SeqCst) {
                continue;
            }
            predecessors_gone(closing).await;
        }
        match command {
            RadioCommand::Host { card } => {
                if let Err(reason) = host.start(card).await {
                    let _ = events.send(RadioEvent::Failed(reason.to_string()));
                }
            }
            RadioCommand::StopHosting => host.close_doors(),
            RadioCommand::Scan => guest.scan(),
            RadioCommand::StopScan => guest.stop_scan(),
            RadioCommand::Connect { link, place } => guest.connect(link, &place),
            RadioCommand::Send { link, frame } => {
                if guest.owns(link) {
                    guest.send(frame);
                } else {
                    host.send(link, frame);
                }
            }
            RadioCommand::Close { link } => {
                if guest.owns(link) {
                    guest.leave();
                } else {
                    host.close(link);
                }
            }
        }
    }
    let shut = async { tokio::join!(guest.shut(), host.stop()) };
    let _ = timeout(SHUT_PATIENCE, shut).await;
    sleep(UNREGISTER_PAUSE).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_queue_drops_the_frame_without_waiting() {
        let (queue, mut frames) = frame_queue();
        for number in 0..QUEUE_FRAMES + 3 {
            queue.push(number);
        }
        drop(queue);
        let mut received = Vec::new();
        while let Ok(number) = frames.try_recv() {
            received.push(number);
        }
        assert_eq!(received, (0..QUEUE_FRAMES).collect::<Vec<_>>());
    }

    #[cfg(target_os = "linux")]
    fn without_bluetooth() -> bool {
        support() == Support::Absent
            && !std::path::Path::new("/run/dbus/system_bus_socket").exists()
    }

    #[cfg(target_os = "linux")]
    fn first_failure(radio: &mut BluetoothRadio) -> Option<String> {
        let started = Instant::now();
        let mut events = Vec::new();
        while events.is_empty() && started.elapsed() < Duration::from_secs(5) {
            thread::sleep(PREDECESSOR_PAUSE);
            radio.poll(&mut events);
        }
        match events.into_iter().next() {
            Some(RadioEvent::Failed(reason)) => Some(reason),
            _ => None,
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_machine_without_bluetooth_fails_each_attempt_and_lets_go_quickly() {
        if !without_bluetooth() {
            return;
        }
        for command in [
            RadioCommand::Host { card: vec![1] },
            RadioCommand::Scan,
            RadioCommand::Host { card: vec![1] },
        ] {
            let mut radio = BluetoothRadio::new();
            radio.execute(command);
            assert_eq!(first_failure(&mut radio).as_deref(), Some(UNAVAILABLE));
            let dropped = Instant::now();
            drop(radio);
            assert!(dropped.elapsed() < DROP_PATIENCE);
        }
    }
}
