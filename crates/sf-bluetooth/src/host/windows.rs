use super::HostSide;
use super::shared::{CANNOT_HOST, Descents, Frames, Shared, from_offset, lock, shared as state};
use crate::{CARD, DOWN, FORBIDDEN, OFF, SEAT, SERVICE, UNAVAILABLE, UP};
use sf_net::{LinkId, MAX_NEARBY_GUESTS, RadioEvent};
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::task::{JoinHandle, spawn_local};
use tokio::time::{sleep, timeout};
use windows::Devices::Bluetooth::GenericAttributeProfile::{
    GattCharacteristicProperties, GattLocalCharacteristic, GattLocalCharacteristicParameters,
    GattLocalService, GattProtectionLevel, GattReadRequestedEventArgs, GattServiceProvider,
    GattServiceProviderAdvertisementStatus, GattServiceProviderAdvertisingParameters, GattSession,
    GattWriteOption, GattWriteRequestedEventArgs,
};
use windows::Devices::Bluetooth::{BluetoothAdapter, BluetoothError};
use windows::Devices::Radios::RadioState;
use windows::Foundation::{Deferral, TypedEventHandler};
use windows::Storage::Streams::{DataReader, DataWriter, IBuffer};
use windows::core::{GUID, HRESULT, IInspectable};

const ACCESS_DENIED: HRESULT = HRESULT(0x8007_0005_u32 as i32);
const INVALID_OFFSET: u8 = 0x07;
const SEND_PATIENCE: Duration = Duration::from_millis(500);
const REQUEST_PATIENCE: Duration = Duration::from_secs(2);
const STATUS_PAUSE: Duration = Duration::from_millis(50);
const STATUS_CHECKS: usize = 40;

struct Deferred(Deferral);

impl Drop for Deferred {
    fn drop(&mut self) {
        if let Err(error) = self.0.Complete() {
            log::debug!("requête Bluetooth : {error}");
        }
    }
}

#[derive(Clone, Copy)]
enum Readable {
    Card,
    Seat,
}

enum Asked {
    Read(Readable, GattReadRequestedEventArgs),
    Write(GattWriteRequestedEventArgs),
}

struct Request {
    asked: Asked,
    _deferred: Deferred,
}

enum Registration {
    Read(GattLocalCharacteristic, i64),
    Write(GattLocalCharacteristic, i64),
    Subscribers(GattLocalCharacteristic, i64),
}

impl Registration {
    fn remove(&self) -> windows::core::Result<()> {
        match self {
            Registration::Read(characteristic, token) => characteristic.RemoveReadRequested(*token),
            Registration::Write(characteristic, token) => {
                characteristic.RemoveWriteRequested(*token)
            }
            Registration::Subscribers(characteristic, token) => {
                characteristic.RemoveSubscribedClientsChanged(*token)
            }
        }
    }
}

struct Published {
    provider: GattServiceProvider,
    registrations: Vec<Registration>,
    serving: Option<JoinHandle<()>>,
    descents: Descents,
}

impl Published {
    fn stop_advertising(&self) {
        if let Err(error) = self.provider.StopAdvertising() {
            log::debug!("annonce Bluetooth : {error}");
        }
    }
}

impl Drop for Published {
    fn drop(&mut self) {
        self.stop_advertising();
        for registration in &self.registrations {
            if let Err(error) = registration.remove() {
                log::debug!("retrait Bluetooth : {error}");
            }
        }
        if let Some(serving) = &self.serving {
            serving.abort();
        }
    }
}

pub(crate) struct WindowsHost {
    shared: Shared<String>,
    published: Option<Published>,
}

fn reason(error: &windows::core::Error, fallback: &'static str) -> &'static str {
    log::warn!("hôte Bluetooth : {error}");
    if error.code() == ACCESS_DENIED {
        FORBIDDEN
    } else {
        fallback
    }
}

fn unavailable(error: windows::core::Error) -> &'static str {
    reason(&error, UNAVAILABLE)
}

fn cannot_host(error: windows::core::Error) -> &'static str {
    reason(&error, CANNOT_HOST)
}

fn refusal(error: BluetoothError) -> Result<(), &'static str> {
    match error {
        BluetoothError::Success => Ok(()),
        BluetoothError::RadioNotAvailable => Err(OFF),
        BluetoothError::DisabledByUser | BluetoothError::DisabledByPolicy => Err(FORBIDDEN),
        other => {
            log::warn!("hôte Bluetooth : erreur {}", other.0);
            Err(CANNOT_HOST)
        }
    }
}

async fn powered() -> Result<(), &'static str> {
    let adapter = BluetoothAdapter::GetDefaultAsync()
        .map_err(unavailable)?
        .await
        .map_err(unavailable)?;
    if !adapter.IsPeripheralRoleSupported().map_err(unavailable)? {
        return Err(CANNOT_HOST);
    }
    let radio = adapter
        .GetRadioAsync()
        .map_err(unavailable)?
        .await
        .map_err(unavailable)?;
    if radio.State().map_err(unavailable)? != RadioState::On {
        return Err(OFF);
    }
    Ok(())
}

fn device_of(session: &GattSession) -> windows::core::Result<String> {
    Ok(session.DeviceId()?.Id()?.to_string())
}

fn subscribers(characteristic: &GattLocalCharacteristic) -> windows::core::Result<Vec<String>> {
    let mut devices = Vec::new();
    for client in characteristic.SubscribedClients()? {
        devices.push(device_of(&client.Session()?)?);
    }
    Ok(devices)
}

fn buffer(value: &[u8]) -> windows::core::Result<IBuffer> {
    let writer = DataWriter::new()?;
    writer.WriteBytes(value)?;
    writer.DetachBuffer()
}

fn bytes(buffer: &IBuffer) -> windows::core::Result<Vec<u8>> {
    let mut value = vec![0; buffer.Length()? as usize];
    DataReader::FromBuffer(buffer)?.ReadBytes(&mut value)?;
    Ok(value)
}

async fn answer_read(
    shared: &Shared<String>,
    readable: Readable,
    args: &GattReadRequestedEventArgs,
) -> windows::core::Result<()> {
    let request = args.GetRequestAsync()?.await?;
    let device = device_of(&args.Session()?)?;
    let offset = request.Offset()? as usize;
    let value = match readable {
        Readable::Card => from_offset(&lock(shared).card, offset),
        Readable::Seat => (offset == 0).then(|| vec![lock(shared).claim(device)]),
    };
    match value {
        Some(value) => request.RespondWithValue(&buffer(&value)?),
        None => request.RespondWithProtocolError(INVALID_OFFSET),
    }
}

async fn answer_write(
    shared: &Shared<String>,
    args: &GattWriteRequestedEventArgs,
) -> windows::core::Result<()> {
    let request = args.GetRequestAsync()?.await?;
    let device = device_of(&args.Session()?)?;
    let frame = bytes(&request.Value()?)?;
    lock(shared).receive(device, frame);
    if request.Option()? == GattWriteOption::WriteWithResponse {
        request.Respond()?;
    }
    Ok(())
}

async fn serve(shared: Shared<String>, mut requests: mpsc::UnboundedReceiver<Request>) {
    while let Some(request) = requests.recv().await {
        let answering = async {
            match &request.asked {
                Asked::Read(readable, args) => answer_read(&shared, *readable, args).await,
                Asked::Write(args) => answer_write(&shared, args).await,
            }
        };
        match timeout(REQUEST_PATIENCE, answering).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => log::debug!("requête Bluetooth : {error}"),
            Err(_) => log::debug!("requête Bluetooth sans réponse"),
        }
    }
}

async fn notify(
    characteristic: &GattLocalCharacteristic,
    frame: &[u8],
) -> windows::core::Result<()> {
    characteristic.NotifyValueAsync(&buffer(frame)?)?.await?;
    Ok(())
}

async fn descend(
    seat: usize,
    characteristic: GattLocalCharacteristic,
    mut frames: Frames,
    shared: Shared<String>,
) {
    while let Some((link, frame)) = frames.recv().await {
        if lock(&shared).reassigned(seat, link) {
            continue;
        }
        match timeout(SEND_PATIENCE, notify(&characteristic, &frame)).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => log::debug!("descente Bluetooth : {error}"),
            Err(_) => log::debug!("descente Bluetooth saturée"),
        }
    }
}

async fn create(
    service: &GattLocalService,
    uuid: bluest::Uuid,
    properties: GattCharacteristicProperties,
) -> Result<GattLocalCharacteristic, &'static str> {
    let parameters = GattLocalCharacteristicParameters::new().map_err(cannot_host)?;
    parameters
        .SetCharacteristicProperties(properties)
        .map_err(cannot_host)?;
    parameters
        .SetReadProtectionLevel(GattProtectionLevel::Plain)
        .map_err(cannot_host)?;
    parameters
        .SetWriteProtectionLevel(GattProtectionLevel::Plain)
        .map_err(cannot_host)?;
    let created = service
        .CreateCharacteristicAsync(GUID::from_u128(uuid.as_u128()), &parameters)
        .map_err(cannot_host)?
        .await
        .map_err(cannot_host)?;
    refusal(created.Error().map_err(cannot_host)?)?;
    created.Characteristic().map_err(cannot_host)
}

fn on_read(
    characteristic: GattLocalCharacteristic,
    readable: Readable,
    requests: mpsc::UnboundedSender<Request>,
) -> Result<Registration, &'static str> {
    let handler = TypedEventHandler::<GattLocalCharacteristic, GattReadRequestedEventArgs>::new(
        move |_, args| {
            let args = args.ok()?;
            let _deferred = Deferred(args.GetDeferral()?);
            let asked = Asked::Read(readable, args.clone());
            let _ = requests.send(Request { asked, _deferred });
            Ok(())
        },
    );
    let token = characteristic
        .ReadRequested(&handler)
        .map_err(cannot_host)?;
    Ok(Registration::Read(characteristic, token))
}

fn on_write(
    characteristic: GattLocalCharacteristic,
    requests: mpsc::UnboundedSender<Request>,
) -> Result<Registration, &'static str> {
    let handler = TypedEventHandler::<GattLocalCharacteristic, GattWriteRequestedEventArgs>::new(
        move |_, args| {
            let args = args.ok()?;
            let _deferred = Deferred(args.GetDeferral()?);
            let asked = Asked::Write(args.clone());
            let _ = requests.send(Request { asked, _deferred });
            Ok(())
        },
    );
    let token = characteristic
        .WriteRequested(&handler)
        .map_err(cannot_host)?;
    Ok(Registration::Write(characteristic, token))
}

fn on_subscribers(
    characteristic: GattLocalCharacteristic,
    seat: usize,
    shared: Shared<String>,
) -> Result<Registration, &'static str> {
    let handler = TypedEventHandler::<GattLocalCharacteristic, IInspectable>::new(
        move |characteristic, _| {
            let devices = subscribers(characteristic.ok()?)?;
            lock(&shared).present(seat, &devices);
            Ok(())
        },
    );
    let token = characteristic
        .SubscribedClientsChanged(&handler)
        .map_err(cannot_host)?;
    Ok(Registration::Subscribers(characteristic, token))
}

async fn advertise(provider: &GattServiceProvider) -> Result<(), &'static str> {
    let parameters = GattServiceProviderAdvertisingParameters::new().map_err(cannot_host)?;
    parameters.SetIsConnectable(true).map_err(cannot_host)?;
    parameters.SetIsDiscoverable(true).map_err(cannot_host)?;
    provider
        .StartAdvertisingWithParameters(&parameters)
        .map_err(cannot_host)?;
    for _ in 0..STATUS_CHECKS {
        match provider.AdvertisementStatus().map_err(cannot_host)? {
            GattServiceProviderAdvertisementStatus::Started
            | GattServiceProviderAdvertisementStatus::StartedWithoutAllAdvertisementData => {
                return Ok(());
            }
            GattServiceProviderAdvertisementStatus::Aborted => break,
            _ => sleep(STATUS_PAUSE).await,
        }
    }
    Err(CANNOT_HOST)
}

impl WindowsHost {
    pub fn new(events: Sender<RadioEvent>) -> WindowsHost {
        WindowsHost {
            shared: state(events),
            published: None,
        }
    }

    async fn publish(&self) -> Result<Published, &'static str> {
        let created = GattServiceProvider::CreateAsync(GUID::from_u128(SERVICE.as_u128()))
            .map_err(cannot_host)?
            .await
            .map_err(cannot_host)?;
        refusal(created.Error().map_err(cannot_host)?)?;
        let provider = created.ServiceProvider().map_err(cannot_host)?;
        let service = provider.Service().map_err(cannot_host)?;
        let (requests, inbox) = mpsc::unbounded_channel();
        let mut published = Published {
            provider,
            registrations: Vec::new(),
            serving: Some(spawn_local(serve(Arc::clone(&self.shared), inbox))),
            descents: Descents::default(),
        };
        for (uuid, readable) in [(CARD, Readable::Card), (SEAT, Readable::Seat)] {
            let characteristic = create(&service, uuid, GattCharacteristicProperties::Read).await?;
            let registration = on_read(characteristic, readable, requests.clone())?;
            published.registrations.push(registration);
        }
        let up = create(
            &service,
            UP,
            GattCharacteristicProperties::WriteWithoutResponse,
        )
        .await?;
        published.registrations.push(on_write(up, requests)?);
        for (seat, uuid) in DOWN.into_iter().take(MAX_NEARBY_GUESTS).enumerate() {
            let down = create(&service, uuid, GattCharacteristicProperties::Notify).await?;
            let registration = on_subscribers(down.clone(), seat, Arc::clone(&self.shared))?;
            published.registrations.push(registration);
            let shared = Arc::clone(&self.shared);
            published
                .descents
                .add(|frames| descend(seat, down, frames, shared));
        }
        Ok(published)
    }
}

impl HostSide for WindowsHost {
    async fn start(&mut self, card: Vec<u8>) -> Result<(), &'static str> {
        lock(&self.shared).card = card;
        self.close_doors();
        powered().await?;
        let published = match self.published.take() {
            Some(published) => published,
            None => self.publish().await?,
        };
        lock(&self.shared).open = true;
        let advertised = advertise(&published.provider).await;
        self.published = Some(published);
        if advertised.is_err() {
            self.close_doors();
        }
        advertised
    }

    fn close_doors(&mut self) {
        lock(&self.shared).open = false;
        if let Some(published) = &self.published {
            published.stop_advertising();
        }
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
        if let Some(mut published) = self.published.take() {
            std::mem::take(&mut published.descents).finish().await;
        }
        lock(&self.shared).clear();
    }
}
