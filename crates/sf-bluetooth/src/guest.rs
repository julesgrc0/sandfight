use crate::support::forbidden;
use crate::{
    CARD, DOWN, FORBIDDEN, FrameQueue, NO_SEAT, OFF, SEAT, SERVICE, UNAVAILABLE, UP, frame_queue,
};
use bluest::error::ErrorKind;
use bluest::{Adapter, Characteristic, Device, DeviceId, Uuid};
use futures_util::StreamExt;
use sf_net::{LinkId, RadioEvent};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::pin::{Pin, pin};
use std::rc::Rc;
use std::sync::mpsc::Sender;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};
use tokio::task::{JoinHandle, spawn_local};
use tokio::time::{sleep, timeout};

const ROUND: Duration = Duration::from_secs(5);
const READY_PATIENCE: Duration = Duration::from_secs(5);
const PROBE_PATIENCE: Duration = Duration::from_secs(8);
const CONNECT_PATIENCE: Duration = Duration::from_secs(12);
const WRITE_PATIENCE: Duration = Duration::from_millis(500);
const HANG_UP_PATIENCE: Duration = Duration::from_millis(500);
const LAST_WRITES_PAUSE: Duration = Duration::from_millis(100);
const MIN_ROOM: usize = 20;
const MAX_ROOM: usize = 512;
const NOTIFY_SHORTFALL: usize = 2;

type Places = Rc<RefCell<HashMap<String, DeviceId>>>;
type Probe = Pin<Box<dyn Future<Output = Option<Vec<u8>>>>>;

#[derive(Clone)]
struct Context {
    events: Sender<RadioEvent>,
    adapter: Rc<RefCell<Option<Adapter>>>,
    places: Places,
}

impl Context {
    fn emit(&self, event: RadioEvent) {
        let _ = self.events.send(event);
    }

    async fn ready(&self) -> Result<Adapter, &'static str> {
        if forbidden() {
            return Err(FORBIDDEN);
        }
        let cached = self.adapter.borrow().clone();
        let adapter = match cached {
            Some(adapter) => adapter,
            None => {
                let adapter = timeout(READY_PATIENCE, Adapter::default())
                    .await
                    .map_err(|_| UNAVAILABLE)?
                    .map_err(|error| reason(&error))?;
                *self.adapter.borrow_mut() = Some(adapter.clone());
                adapter
            }
        };
        powered(&adapter).await?;
        Ok(adapter)
    }
}

#[cfg(any(target_os = "macos", target_os = "ios"))]
async fn powered(adapter: &Adapter) -> Result<(), &'static str> {
    match timeout(READY_PATIENCE, adapter.wait_available()).await {
        Ok(Ok(())) => Ok(()),
        _ if forbidden() => Err(FORBIDDEN),
        _ => Err(OFF),
    }
}

#[cfg(not(any(target_os = "macos", target_os = "ios")))]
async fn powered(adapter: &Adapter) -> Result<(), &'static str> {
    match adapter.is_available().await {
        Ok(true) => Ok(()),
        Ok(false) => Err(OFF),
        Err(error) => Err(reason(&error)),
    }
}

fn reason(error: &bluest::Error) -> &'static str {
    log::warn!("Bluetooth : {error}");
    match error.kind() {
        ErrorKind::NotReady => OFF,
        ErrorKind::NotAuthorized => FORBIDDEN,
        _ => UNAVAILABLE,
    }
}

async fn settle(before: Vec<JoinHandle<()>>) {
    for task in before {
        let _ = task.await;
    }
}

async fn unless<T>(stop: &mut oneshot::Receiver<()>, work: impl Future<Output = T>) -> Option<T> {
    tokio::select! {
        biased;
        _ = stop => None,
        value = work => Some(value),
    }
}

async fn characteristics(device: &Device) -> Option<HashMap<Uuid, Characteristic>> {
    for service in device.services().await.ok()? {
        if service.uuid_async().await.ok()? == SERVICE {
            let mut found = HashMap::new();
            for characteristic in service.characteristics().await.ok()? {
                found.insert(characteristic.uuid_async().await.ok()?, characteristic);
            }
            return Some(found);
        }
    }
    None
}

async fn hang_up(adapter: &Adapter, device: &Device) {
    let _ = timeout(HANG_UP_PATIENCE, adapter.disconnect_device(device)).await;
}

async fn read_card(adapter: Adapter, id: DeviceId) -> Option<Vec<u8>> {
    let device = adapter.open_device(&id).await.ok()?;
    let reading = async {
        adapter.connect_device(&device).await.ok()?;
        characteristics(&device)
            .await?
            .get(&CARD)?
            .read()
            .await
            .ok()
    };
    let card = timeout(PROBE_PATIENCE, reading).await.ok().flatten();
    hang_up(&adapter, &device).await;
    card
}

async fn abandon(adapter: &Adapter, id: &DeviceId) {
    if let Ok(device) = adapter.open_device(id).await {
        hang_up(adapter, &device).await;
    }
}

async fn probed(
    probe: &mut Option<(String, DeviceId, Probe)>,
) -> Option<(String, Option<Vec<u8>>)> {
    let (place, _, reading) = probe.as_mut()?;
    let card = reading.as_mut().await;
    let place = place.clone();
    *probe = None;
    Some((place, card))
}

async fn search(context: Context, mut stop: oneshot::Receiver<()>, before: Vec<JoinHandle<()>>) {
    if unless(&mut stop, settle(before)).await.is_none() {
        return;
    }
    let mut read = HashSet::new();
    let mut queued = HashSet::new();
    let mut waiting: VecDeque<(String, DeviceId)> = VecDeque::new();
    let mut probe: Option<(String, DeviceId, Probe)> = None;
    let mut current = None;
    'search: loop {
        let adapter = match unless(&mut stop, context.ready()).await {
            Some(Ok(adapter)) => adapter,
            Some(Err(reason)) => {
                context.emit(RadioEvent::Failed(reason.to_string()));
                break;
            }
            None => break,
        };
        current = Some(adapter.clone());
        let services = [SERVICE];
        let mut found = match unless(&mut stop, adapter.scan(&services)).await {
            Some(Ok(found)) => found,
            Some(Err(error)) => {
                context.emit(RadioEvent::Failed(reason(&error).to_string()));
                break;
            }
            None => break,
        };
        let mut round = pin!(sleep(ROUND));
        let mut listening = true;
        loop {
            if probe.is_none()
                && let Some((place, id)) = waiting.pop_front()
            {
                let reading = Box::pin(read_card(adapter.clone(), id.clone()));
                probe = Some((place, id, reading));
            }
            let probing = probe.is_some();
            tokio::select! {
                _ = &mut stop => break 'search,
                () = &mut round => break,
                advertised = found.next(), if listening => match advertised {
                    Some(advertised) => {
                        let id = advertised.device.id();
                        let place = id.to_string();
                        context.places.borrow_mut().insert(place.clone(), id.clone());
                        context.emit(RadioEvent::Seen { place: place.clone() });
                        if !read.contains(&place) && queued.insert(place.clone()) {
                            waiting.push_back((place, id));
                        }
                    }
                    None => listening = false,
                },
                Some((place, card)) = probed(&mut probe), if probing => {
                    if let Some(card) = card {
                        read.insert(place.clone());
                        context.emit(RadioEvent::Found { place, card });
                    }
                }
            }
        }
        queued.retain(|place| {
            waiting.iter().any(|(other, _)| other == place)
                || probe.as_ref().is_some_and(|(other, ..)| other == place)
        });
    }
    if let (Some(adapter), Some((_, id, reading))) = (current, probe) {
        drop(reading);
        abandon(&adapter, &id).await;
    }
}

enum End {
    Left,
    Lost,
    Full,
    Failed(&'static str),
}

struct Play {
    context: Context,
    link: LinkId,
    frames: mpsc::Receiver<Vec<u8>>,
    cancel: oneshot::Receiver<()>,
    alive: Rc<Cell<bool>>,
}

impl Play {
    async fn exchange(&mut self, adapter: &Adapter, device: &Device) -> Option<End> {
        let cancel = &mut self.cancel;
        let connecting = async {
            adapter.connect_device(device).await.ok()?;
            characteristics(device).await
        };
        let Ok(table) = unless(cancel, timeout(CONNECT_PATIENCE, connecting)).await? else {
            return Some(End::Lost);
        };
        let table = table?;
        let value = unless(cancel, timeout(CONNECT_PATIENCE, table.get(&SEAT)?.read()))
            .await?
            .ok()?
            .ok()?;
        let seat = *value.first()?;
        if seat == NO_SEAT {
            return Some(End::Full);
        }
        let up = table.get(&UP)?;
        let down = table.get(DOWN.get(usize::from(seat))?)?;
        let mut incoming = unless(cancel, timeout(CONNECT_PATIENCE, down.notify()))
            .await?
            .ok()?
            .ok()?;
        let mut connection = unless(cancel, adapter.device_connection_events(device))
            .await?
            .ok()?;
        let longest = up.max_write_len_async().await.unwrap_or(MIN_ROOM);
        if self.alive.get() {
            self.context.emit(RadioEvent::Opened {
                link: self.link,
                room: longest
                    .saturating_sub(NOTIFY_SHORTFALL)
                    .clamp(MIN_ROOM, MAX_ROOM),
            });
        }
        loop {
            tokio::select! {
                outgoing = self.frames.recv() => {
                    let Some(frame) = outgoing else {
                        sleep(LAST_WRITES_PAUSE).await;
                        return Some(End::Left);
                    };
                    let writing = up.write_without_response(&frame);
                    if !matches!(timeout(WRITE_PATIENCE, writing).await, Ok(Ok(()))) {
                        log::debug!("montée Bluetooth : trame abandonnée");
                    }
                }
                received = incoming.next() => match received {
                    Some(Ok(frame)) => {
                        if self.alive.get() {
                            self.context.emit(RadioEvent::Frame { link: self.link, frame });
                        }
                    }
                    _ => return Some(End::Lost),
                },
                event = connection.next() => {
                    if !matches!(event, Some(bluest::ConnectionEvent::Connected)) {
                        return Some(End::Lost);
                    }
                }
            }
        }
    }

    async fn run(mut self, id: DeviceId, before: Vec<JoinHandle<()>>) {
        if unless(&mut self.cancel, settle(before)).await.is_none() {
            return;
        }
        let ready = unless(&mut self.cancel, self.context.ready()).await;
        let (end, open) = match ready {
            None => return,
            Some(Err(reason)) => (End::Failed(reason), None),
            Some(Ok(adapter)) => match adapter.open_device(&id).await {
                Ok(device) => {
                    let end = self.exchange(&adapter, &device).await;
                    let end = end.unwrap_or(End::Lost);
                    (end, Some((adapter, device)))
                }
                Err(_) => (End::Lost, None),
            },
        };
        if self.alive.get() {
            match end {
                End::Left => {}
                End::Lost => self.context.emit(RadioEvent::Closed { link: self.link }),
                End::Full => self.context.emit(RadioEvent::Full { link: self.link }),
                End::Failed(reason) => self.context.emit(RadioEvent::Failed(reason.to_string())),
            }
        }
        if let Some((adapter, device)) = open {
            hang_up(&adapter, &device).await;
        }
    }
}

struct Search {
    stop: oneshot::Sender<()>,
    task: JoinHandle<()>,
}

struct Joined {
    link: LinkId,
    queue: FrameQueue<Vec<u8>>,
    cancel: oneshot::Sender<()>,
    alive: Rc<Cell<bool>>,
    task: JoinHandle<()>,
}

pub(crate) struct Guest {
    context: Context,
    search: Option<Search>,
    joined: Option<Joined>,
    ending: Vec<JoinHandle<()>>,
}

impl Guest {
    pub fn new(events: Sender<RadioEvent>) -> Guest {
        Guest {
            context: Context {
                events,
                adapter: Rc::new(RefCell::new(None)),
                places: Places::default(),
            },
            search: None,
            joined: None,
            ending: Vec::new(),
        }
    }

    fn predecessors(&mut self) -> Vec<JoinHandle<()>> {
        self.ending.retain(|task| !task.is_finished());
        std::mem::take(&mut self.ending)
    }

    pub fn scan(&mut self) {
        self.stop_scan();
        let (stop, stopped) = oneshot::channel();
        let before = self.predecessors();
        let task = spawn_local(search(self.context.clone(), stopped, before));
        self.search = Some(Search { stop, task });
    }

    pub fn stop_scan(&mut self) {
        if let Some(search) = self.search.take() {
            let _ = search.stop.send(());
            self.ending.push(search.task);
        }
    }

    pub fn connect(&mut self, link: LinkId, place: &str) {
        self.stop_scan();
        self.leave();
        let Some(id) = self.context.places.borrow().get(place).cloned() else {
            return self.context.emit(RadioEvent::Closed { link });
        };
        let (queue, frames) = frame_queue();
        let (cancel, cancelled) = oneshot::channel();
        let alive = Rc::new(Cell::new(true));
        let play = Play {
            context: self.context.clone(),
            link,
            frames,
            cancel: cancelled,
            alive: Rc::clone(&alive),
        };
        let before = self.predecessors();
        let task = spawn_local(play.run(id, before));
        self.joined = Some(Joined {
            link,
            queue,
            cancel,
            alive,
            task,
        });
    }

    pub fn owns(&self, link: LinkId) -> bool {
        self.joined
            .as_ref()
            .is_some_and(|joined| joined.link == link)
    }

    pub fn send(&mut self, frame: Vec<u8>) {
        if let Some(joined) = &self.joined {
            joined.queue.push(frame);
        }
    }

    pub fn leave(&mut self) {
        if let Some(joined) = self.joined.take() {
            joined.alive.set(false);
            drop(joined.queue);
            drop(joined.cancel);
            self.ending.push(joined.task);
        }
    }

    pub async fn shut(&mut self) {
        self.stop_scan();
        self.leave();
        settle(std::mem::take(&mut self.ending)).await;
    }
}
