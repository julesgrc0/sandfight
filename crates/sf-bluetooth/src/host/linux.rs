use super::HostSide;
use crate::seats::Seats;
use crate::{
    CARD, DOWN, FORBIDDEN, FrameQueue, NO_SEAT, OFF, SEAT, SERVICE, UNAVAILABLE, UP, frame_queue,
};
use bluer::adv::{Advertisement, AdvertisementHandle};
use bluer::gatt::CharacteristicWriter;
use bluer::gatt::local::{
    Application, ApplicationHandle, Characteristic, CharacteristicControl,
    CharacteristicControlEvent, CharacteristicNotify, CharacteristicNotifyMethod,
    CharacteristicRead, CharacteristicWrite, CharacteristicWriteMethod, ReqError, Service,
    characteristic_control,
};
use bluer::{Adapter, Address, ErrorKind, Session};
use futures_util::StreamExt;
use sf_net::{LinkId, MAX_NEARBY_GUESTS, RadioEvent};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::task::{JoinHandle, spawn_local};
use tokio::time::timeout;

const CANNOT_HOST: &str = "Cet appareil ne peut pas héberger en Bluetooth";
const ROOM_UNKNOWN: usize = 20;
const SEND_PATIENCE: Duration = Duration::from_millis(500);
const FLUSH_PATIENCE: Duration = Duration::from_millis(300);

type Frames = mpsc::Receiver<(LinkId, Vec<u8>)>;

struct State {
    seats: Seats<Address>,
    open: bool,
    card: Vec<u8>,
    events: Sender<RadioEvent>,
}

impl State {
    fn emit(&self, event: RadioEvent) {
        let _ = self.events.send(event);
    }

    fn claim(&mut self, device: Address) -> u8 {
        if !self.open {
            return NO_SEAT;
        }
        let claim = self.seats.claim(device);
        if let Some(link) = claim.replaced {
            self.emit(RadioEvent::Closed { link });
        }
        let Some((seat, link)) = claim.taken else {
            return NO_SEAT;
        };
        self.emit(RadioEvent::Opened {
            link,
            room: ROOM_UNKNOWN,
        });
        u8::try_from(seat).unwrap_or(NO_SEAT)
    }

    fn receive(&self, device: Address, frame: Vec<u8>) {
        if let Some(link) = self.seats.link_of(device) {
            self.emit(RadioEvent::Frame { link, frame });
        }
    }

    fn unsubscribed(&mut self, link: LinkId) {
        if self.seats.release(link) {
            self.emit(RadioEvent::Closed { link });
        }
    }
}

type Shared = Arc<Mutex<State>>;

fn lock(shared: &Shared) -> MutexGuard<'_, State> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Published {
    adapter: Adapter,
    _session: Session,
    _application: ApplicationHandle,
    queues: Vec<FrameQueue<(LinkId, Vec<u8>)>>,
    descents: Vec<JoinHandle<()>>,
}

pub(crate) struct LinuxHost {
    shared: Shared,
    advertisement: Option<AdvertisementHandle>,
    published: Option<Published>,
}

fn reason(error: &bluer::Error, fallback: &'static str) -> &'static str {
    log::warn!("hôte Bluetooth : {error}");
    match error.kind {
        ErrorKind::NotReady => OFF,
        ErrorKind::NotAuthorized | ErrorKind::NotPermitted => FORBIDDEN,
        _ => fallback,
    }
}

fn from_offset(value: &[u8], offset: u16) -> Result<Vec<u8>, ReqError> {
    value
        .get(usize::from(offset)..)
        .map(<[u8]>::to_vec)
        .ok_or(ReqError::InvalidOffset)
}

fn card_characteristic(shared: &Shared) -> Characteristic {
    let shared = Arc::clone(shared);
    Characteristic {
        uuid: CARD,
        read: Some(CharacteristicRead {
            read: true,
            fun: Box::new(move |request| {
                let value = from_offset(&lock(&shared).card, request.offset);
                Box::pin(async move { value })
            }),
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn seat_characteristic(shared: &Shared) -> Characteristic {
    let shared = Arc::clone(shared);
    Characteristic {
        uuid: SEAT,
        read: Some(CharacteristicRead {
            read: true,
            fun: Box::new(move |request| {
                let value = if request.offset == 0 {
                    Ok(vec![lock(&shared).claim(request.device_address)])
                } else {
                    Err(ReqError::InvalidOffset)
                };
                Box::pin(async move { value })
            }),
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn up_characteristic(shared: &Shared) -> Characteristic {
    let shared = Arc::clone(shared);
    Characteristic {
        uuid: UP,
        write: Some(CharacteristicWrite {
            write_without_response: true,
            method: CharacteristicWriteMethod::Fun(Box::new(move |frame, request| {
                lock(&shared).receive(request.device_address, frame);
                Box::pin(async { Ok(()) })
            })),
            ..Default::default()
        }),
        ..Default::default()
    }
}

async fn closed(writer: &Option<(CharacteristicWriter, Option<LinkId>)>) {
    let Some((writer, _)) = writer else {
        return std::future::pending().await;
    };
    while writer.closed().await.is_ok() && matches!(writer.is_closed(), Ok(false)) {}
}

async fn descend(
    seat: usize,
    mut control: CharacteristicControl,
    mut frames: Frames,
    shared: Shared,
) {
    let mut writer: Option<(CharacteristicWriter, Option<LinkId>)> = None;
    let mut controlled = true;
    loop {
        tokio::select! {
            event = control.next(), if controlled => match event {
                Some(CharacteristicControlEvent::Notify(subscriber)) => {
                    let link = lock(&shared).seats.link_at(seat);
                    writer = Some((subscriber, link));
                }
                Some(CharacteristicControlEvent::Write(_)) => {}
                None => controlled = false,
            },
            () = closed(&writer) => {
                if let Some((_, Some(link))) = writer.take() {
                    lock(&shared).unsubscribed(link);
                }
            }
            next = frames.recv() => {
                let Some((link, frame)) = next else {
                    break;
                };
                let holder = lock(&shared).seats.link_at(seat);
                if holder.is_some_and(|holder| holder != link) {
                    continue;
                }
                if let Some((subscriber, _)) = &writer {
                    match timeout(SEND_PATIENCE, subscriber.send(&frame)).await {
                        Ok(Ok(())) => {}
                        Ok(Err(error)) => log::debug!("descente Bluetooth : {error}"),
                        Err(_) => log::debug!("descente Bluetooth saturée"),
                    }
                }
            }
        }
    }
}

impl LinuxHost {
    pub fn new(events: Sender<RadioEvent>) -> LinuxHost {
        LinuxHost {
            shared: Arc::new(Mutex::new(State {
                seats: Seats::new(),
                open: false,
                card: Vec::new(),
                events,
            })),
            advertisement: None,
            published: None,
        }
    }

    async fn publish(&self) -> Result<Published, &'static str> {
        let failed = |error| reason(&error, UNAVAILABLE);
        let session = Session::new().await.map_err(failed)?;
        let adapter = session.default_adapter().await.map_err(failed)?;
        if !adapter.is_powered().await.map_err(failed)? {
            return Err(OFF);
        }
        let mut characteristics = vec![
            card_characteristic(&self.shared),
            seat_characteristic(&self.shared),
            up_characteristic(&self.shared),
        ];
        let mut controls = Vec::new();
        for uuid in DOWN.into_iter().take(MAX_NEARBY_GUESTS) {
            let (control, control_handle) = characteristic_control();
            controls.push(control);
            characteristics.push(Characteristic {
                uuid,
                notify: Some(CharacteristicNotify {
                    notify: true,
                    method: CharacteristicNotifyMethod::Io,
                    ..Default::default()
                }),
                control_handle,
                ..Default::default()
            });
        }
        let application = adapter
            .serve_gatt_application(Application {
                services: vec![Service {
                    uuid: SERVICE,
                    primary: true,
                    characteristics,
                    ..Default::default()
                }],
                ..Default::default()
            })
            .await
            .map_err(|error| reason(&error, CANNOT_HOST))?;
        let mut queues = Vec::new();
        let mut descents = Vec::new();
        for (seat, control) in controls.into_iter().enumerate() {
            let (queue, frames) = frame_queue();
            queues.push(queue);
            descents.push(spawn_local(descend(
                seat,
                control,
                frames,
                Arc::clone(&self.shared),
            )));
        }
        Ok(Published {
            adapter,
            _session: session,
            _application: application,
            queues,
            descents,
        })
    }

    async fn advertise(adapter: &Adapter) -> Result<AdvertisementHandle, &'static str> {
        if !adapter
            .is_powered()
            .await
            .map_err(|error| reason(&error, UNAVAILABLE))?
        {
            return Err(OFF);
        }
        adapter
            .advertise(Advertisement {
                service_uuids: [SERVICE].into_iter().collect(),
                discoverable: Some(true),
                ..Default::default()
            })
            .await
            .map_err(|error| reason(&error, CANNOT_HOST))
    }
}

impl HostSide for LinuxHost {
    async fn start(&mut self, card: Vec<u8>) -> Result<(), &'static str> {
        lock(&self.shared).card = card;
        self.advertisement = None;
        let published = match self.published.take() {
            Some(published) => published,
            None => self.publish().await?,
        };
        lock(&self.shared).open = true;
        let advertisement = Self::advertise(&published.adapter).await;
        self.published = Some(published);
        match advertisement {
            Ok(advertisement) => {
                self.advertisement = Some(advertisement);
                Ok(())
            }
            Err(reason) => {
                self.close_doors();
                Err(reason)
            }
        }
    }

    fn close_doors(&mut self) {
        lock(&self.shared).open = false;
        self.advertisement = None;
    }

    fn send(&mut self, link: LinkId, frame: Vec<u8>) {
        let seat = lock(&self.shared).seats.seat_of(link);
        let queue = self
            .published
            .as_ref()
            .zip(seat)
            .and_then(|(published, seat)| published.queues.get(seat));
        if let Some(queue) = queue {
            queue.push((link, frame));
        }
    }

    fn close(&mut self, link: LinkId) {
        lock(&self.shared).seats.release(link);
    }

    async fn stop(&mut self) {
        self.close_doors();
        if let Some(mut published) = self.published.take() {
            published.queues.clear();
            let flushed = async {
                for descent in &mut published.descents {
                    let _ = descent.await;
                }
            };
            let _ = timeout(FLUSH_PATIENCE, flushed).await;
            for descent in &published.descents {
                descent.abort();
            }
        }
        lock(&self.shared).seats.clear();
    }
}
