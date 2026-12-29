use super::HostSide;
use super::shared::{CANNOT_HOST, Descents, Frames, Shared, from_offset, lock, shared as state};
use crate::{CARD, DOWN, FORBIDDEN, OFF, SEAT, SERVICE, UNAVAILABLE, UP};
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
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::Duration;
use tokio::time::timeout;

const SEND_PATIENCE: Duration = Duration::from_millis(500);

struct Published {
    adapter: Adapter,
    _session: Session,
    _application: ApplicationHandle,
    descents: Descents,
}

pub(crate) struct LinuxHost {
    shared: Shared<Address>,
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

fn answer(value: &[u8], offset: u16) -> Result<Vec<u8>, ReqError> {
    from_offset(value, usize::from(offset)).ok_or(ReqError::InvalidOffset)
}

fn card_characteristic(shared: &Shared<Address>) -> Characteristic {
    let shared = Arc::clone(shared);
    Characteristic {
        uuid: CARD,
        read: Some(CharacteristicRead {
            read: true,
            fun: Box::new(move |request| {
                let value = answer(&lock(&shared).card, request.offset);
                Box::pin(async move { value })
            }),
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn seat_characteristic(shared: &Shared<Address>) -> Characteristic {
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

fn up_characteristic(shared: &Shared<Address>) -> Characteristic {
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

async fn closed(writer: &Option<CharacteristicWriter>) {
    let Some(writer) = writer else {
        return std::future::pending().await;
    };
    while writer.closed().await.is_ok() && matches!(writer.is_closed(), Ok(false)) {}
}

async fn descend(
    seat: usize,
    mut control: CharacteristicControl,
    mut frames: Frames,
    shared: Shared<Address>,
) {
    let mut writer: Option<CharacteristicWriter> = None;
    let mut controlled = true;
    loop {
        tokio::select! {
            event = control.next(), if controlled => match event {
                Some(CharacteristicControlEvent::Notify(subscriber)) => {
                    lock(&shared).subscribed(seat, subscriber.device_address());
                    writer = Some(subscriber);
                }
                Some(CharacteristicControlEvent::Write(_)) => {}
                None => controlled = false,
            },
            () = closed(&writer) => {
                if let Some(subscriber) = writer.take() {
                    lock(&shared).departed(seat, subscriber.device_address());
                }
            }
            next = frames.recv() => {
                let Some((link, frame)) = next else {
                    break;
                };
                if lock(&shared).reassigned(seat, link) {
                    continue;
                }
                if let Some(subscriber) = &writer {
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
            shared: state(events),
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
        let mut descents = Descents::default();
        for (seat, control) in controls.into_iter().enumerate() {
            let shared = Arc::clone(&self.shared);
            descents.add(|frames| descend(seat, control, frames, shared));
        }
        Ok(Published {
            adapter,
            _session: session,
            _application: application,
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
        if let Some((published, seat)) = self.published.as_ref().zip(seat) {
            published.descents.push(seat, link, frame);
        }
    }

    fn close(&mut self, link: LinkId) {
        lock(&self.shared).seats.release(link);
    }

    async fn stop(&mut self) {
        self.close_doors();
        if let Some(published) = self.published.take() {
            published.descents.finish().await;
        }
        lock(&self.shared).clear();
    }
}
