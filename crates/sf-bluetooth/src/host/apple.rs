use super::HostSide;
use super::shared::{CANNOT_HOST, Descents, Frames, Shared, from_offset, lock, shared as state};
use crate::support::forbidden;
use crate::{CARD, DOWN, FORBIDDEN, OFF, SEAT, SERVICE, UNAVAILABLE, UP};
use dispatch2::{DispatchQueue, DispatchQueueAttr, DispatchRetained};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{AnyThread, DefinedClass, define_class, msg_send};
use objc2_core_bluetooth::{
    CBATTError, CBATTRequest, CBAdvertisementDataServiceUUIDsKey, CBAttributePermissions,
    CBCentral, CBCharacteristic, CBCharacteristicProperties, CBManagerState,
    CBMutableCharacteristic, CBMutableService, CBPeripheralManager, CBPeripheralManagerDelegate,
    CBService, CBUUID,
};
use objc2_foundation::{
    NSArray, NSData, NSDictionary, NSError, NSObject, NSObjectProtocol, NSString,
};
use sf_net::{LinkId, MAX_NEARBY_GUESTS, RadioEvent};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::time::Duration;
use tokio::sync::{mpsc, watch};
use tokio::time::timeout;

const SEND_PATIENCE: Duration = Duration::from_millis(500);
const ANSWER_PATIENCE: Duration = Duration::from_secs(5);

enum Notice {
    State,
    Added(bool),
    Advertising(bool),
}

struct Ivars {
    shared: Shared<String>,
    notices: mpsc::UnboundedSender<Notice>,
    ready: watch::Sender<()>,
    lost: Arc<AtomicBool>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[ivars = Ivars]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl CBPeripheralManagerDelegate for Delegate {
        #[unsafe(method(peripheralManagerDidUpdateState:))]
        fn did_update_state(&self, peripheral: &CBPeripheralManager) {
            let state = unsafe { peripheral.state() };
            if state == CBManagerState::PoweredOff || state == CBManagerState::Resetting {
                self.ivars().lost.store(true, Ordering::SeqCst);
            }
            self.notify(Notice::State);
        }

        #[unsafe(method(peripheralManager:didAddService:error:))]
        fn did_add_service(
            &self,
            _peripheral: &CBPeripheralManager,
            _service: &CBService,
            error: Option<&NSError>,
        ) {
            self.report(error);
            self.notify(Notice::Added(error.is_none()));
        }

        #[unsafe(method(peripheralManagerDidStartAdvertising:error:))]
        fn did_start_advertising(
            &self,
            _peripheral: &CBPeripheralManager,
            error: Option<&NSError>,
        ) {
            self.report(error);
            self.notify(Notice::Advertising(error.is_none()));
        }

        #[unsafe(method(peripheralManager:central:didSubscribeToCharacteristic:))]
        fn did_subscribe(
            &self,
            _peripheral: &CBPeripheralManager,
            central: &CBCentral,
            characteristic: &CBCharacteristic,
        ) {
            if let Some(seat) = seat_of(characteristic) {
                lock(&self.ivars().shared).subscribed(seat, device_of(central));
            }
        }

        #[unsafe(method(peripheralManager:central:didUnsubscribeFromCharacteristic:))]
        fn did_unsubscribe(
            &self,
            _peripheral: &CBPeripheralManager,
            central: &CBCentral,
            characteristic: &CBCharacteristic,
        ) {
            if let Some(seat) = seat_of(characteristic) {
                lock(&self.ivars().shared).departed(seat, device_of(central));
            }
        }

        #[unsafe(method(peripheralManager:didReceiveReadRequest:))]
        fn did_receive_read(&self, peripheral: &CBPeripheralManager, request: &CBATTRequest) {
            let result = self.read(request);
            unsafe { peripheral.respondToRequest_withResult(request, result) };
        }

        #[unsafe(method(peripheralManager:didReceiveWriteRequests:))]
        fn did_receive_writes(
            &self,
            peripheral: &CBPeripheralManager,
            requests: &NSArray<CBATTRequest>,
        ) {
            for request in requests {
                self.write(&request);
            }
            if let Some(first) = requests.firstObject() {
                unsafe { peripheral.respondToRequest_withResult(&first, CBATTError::Success) };
            }
        }

        #[unsafe(method(peripheralManagerIsReadyToUpdateSubscribers:))]
        fn is_ready(&self, _peripheral: &CBPeripheralManager) {
            self.ivars().ready.send_replace(());
        }
    }
);

impl Delegate {
    fn new(ivars: Ivars) -> Retained<Delegate> {
        let this = Delegate::alloc().set_ivars(ivars);
        unsafe { msg_send![super(this), init] }
    }

    fn notify(&self, notice: Notice) {
        let _ = self.ivars().notices.send(notice);
    }

    fn report(&self, error: Option<&NSError>) {
        if let Some(error) = error {
            log::warn!("hôte Bluetooth : {}", error.localizedDescription());
        }
    }

    fn read(&self, request: &CBATTRequest) -> CBATTError {
        let characteristic = unsafe { request.characteristic() };
        let offset = unsafe { request.offset() };
        let shared = &self.ivars().shared;
        let value = if is(&characteristic, CARD) {
            from_offset(&lock(shared).card, offset)
        } else if is(&characteristic, SEAT) {
            let central = unsafe { request.central() };
            let device = device_of(&central);
            (offset == 0).then(|| vec![lock(shared).claim(device)])
        } else {
            return CBATTError::ReadNotPermitted;
        };
        match value {
            Some(value) => {
                unsafe { request.setValue(Some(&NSData::with_bytes(&value))) };
                CBATTError::Success
            }
            None => CBATTError::InvalidOffset,
        }
    }

    fn write(&self, request: &CBATTRequest) {
        let characteristic = unsafe { request.characteristic() };
        if !is(&characteristic, UP) {
            return;
        }
        if let Some(value) = unsafe { request.value() } {
            let central = unsafe { request.central() };
            let device = device_of(&central);
            lock(&self.ivars().shared).receive(device, value.to_vec());
        }
    }
}

fn is(characteristic: &CBCharacteristic, uuid: bluest::Uuid) -> bool {
    unsafe { characteristic.UUID().data() }.to_vec() == uuid.as_bytes()
}

fn seat_of(characteristic: &CBCharacteristic) -> Option<usize> {
    DOWN.into_iter().position(|uuid| is(characteristic, uuid))
}

fn device_of(central: &CBCentral) -> String {
    unsafe { central.identifier() }.UUIDString().to_string()
}

fn cb_uuid(uuid: bluest::Uuid) -> Retained<CBUUID> {
    unsafe { CBUUID::UUIDWithString(&NSString::from_str(&uuid.to_string())) }
}

fn characteristic(
    uuid: bluest::Uuid,
    properties: CBCharacteristicProperties,
    permissions: CBAttributePermissions,
) -> Retained<CBMutableCharacteristic> {
    unsafe {
        CBMutableCharacteristic::initWithType_properties_value_permissions(
            CBMutableCharacteristic::alloc(),
            &cb_uuid(uuid),
            properties,
            None,
            permissions,
        )
    }
}

struct Peripheral {
    queue: DispatchRetained<DispatchQueue>,
    manager: Retained<CBPeripheralManager>,
    _delegate: Retained<Delegate>,
    downs: Vec<Retained<CBMutableCharacteristic>>,
}

unsafe impl Send for Peripheral {}
unsafe impl Sync for Peripheral {}

impl Peripheral {
    fn new(delegate: Retained<Delegate>) -> Peripheral {
        let queue = DispatchQueue::new("sf-bluetooth-host", DispatchQueueAttr::SERIAL);
        let manager = unsafe {
            CBPeripheralManager::initWithDelegate_queue(
                CBPeripheralManager::alloc(),
                Some(ProtocolObject::from_ref(&*delegate)),
                Some(&queue),
            )
        };
        let downs = DOWN
            .into_iter()
            .take(MAX_NEARBY_GUESTS)
            .map(|uuid| {
                characteristic(
                    uuid,
                    CBCharacteristicProperties::Notify,
                    CBAttributePermissions::Readable,
                )
            })
            .collect();
        Peripheral {
            queue,
            manager,
            _delegate: delegate,
            downs,
        }
    }

    fn on_queue<R: Send>(&self, work: impl FnOnce(&Peripheral) -> R + Send) -> Option<R> {
        let mut done = None;
        self.queue.exec_sync(|| done = Some(work(self)));
        done
    }

    fn state(&self) -> Option<CBManagerState> {
        self.on_queue(|peripheral| unsafe { peripheral.manager.state() })
    }

    fn add_service(&self) {
        self.on_queue(|peripheral| {
            let mut characteristics = vec![
                characteristic(
                    CARD,
                    CBCharacteristicProperties::Read,
                    CBAttributePermissions::Readable,
                ),
                characteristic(
                    SEAT,
                    CBCharacteristicProperties::Read,
                    CBAttributePermissions::Readable,
                ),
                characteristic(
                    UP,
                    CBCharacteristicProperties::WriteWithoutResponse,
                    CBAttributePermissions::Writeable,
                ),
            ];
            characteristics.extend(peripheral.downs.iter().cloned());
            let characteristics: Vec<Retained<CBCharacteristic>> = characteristics
                .into_iter()
                .map(Retained::into_super)
                .collect();
            unsafe {
                let service = CBMutableService::initWithType_primary(
                    CBMutableService::alloc(),
                    &cb_uuid(SERVICE),
                    true,
                );
                service.setCharacteristics(Some(&NSArray::from_retained_slice(&characteristics)));
                peripheral.manager.addService(&service);
            }
        });
    }

    fn start_advertising(&self) {
        self.on_queue(|peripheral| {
            let services = NSArray::from_retained_slice(&[cb_uuid(SERVICE)]);
            unsafe {
                let services = Retained::cast_unchecked::<AnyObject>(services);
                let advertisement = NSDictionary::from_retained_objects(
                    &[CBAdvertisementDataServiceUUIDsKey],
                    &[services],
                );
                peripheral.manager.stopAdvertising();
                peripheral.manager.startAdvertising(Some(&advertisement));
            }
        });
    }

    fn stop_advertising(&self) {
        self.on_queue(|peripheral| unsafe { peripheral.manager.stopAdvertising() });
    }

    fn update(&self, seat: usize, frame: &[u8]) -> bool {
        self.on_queue(|peripheral| {
            peripheral.downs.get(seat).is_none_or(|down| unsafe {
                peripheral
                    .manager
                    .updateValue_forCharacteristic_onSubscribedCentrals(
                        &NSData::with_bytes(frame),
                        down,
                        None,
                    )
            })
        })
        .unwrap_or(true)
    }

    fn shut(&self) {
        self.on_queue(|peripheral| unsafe {
            peripheral.manager.stopAdvertising();
            peripheral.manager.removeAllServices();
            peripheral.manager.setDelegate(None);
        });
    }
}

struct Published {
    peripheral: Rc<Peripheral>,
    notices: mpsc::UnboundedReceiver<Notice>,
    lost: Arc<AtomicBool>,
    descents: Descents,
}

impl Published {
    async fn powered(&mut self) -> Result<(), &'static str> {
        let waiting = async {
            loop {
                match self.peripheral.state() {
                    Some(CBManagerState::PoweredOn) => return Ok(()),
                    Some(CBManagerState::PoweredOff) => return Err(OFF),
                    Some(CBManagerState::Unauthorized) => return Err(FORBIDDEN),
                    Some(CBManagerState::Unsupported) => return Err(CANNOT_HOST),
                    _ => {}
                }
                if self.notices.recv().await.is_none() {
                    return Err(UNAVAILABLE);
                }
            }
        };
        match timeout(ANSWER_PATIENCE, waiting).await {
            Ok(answer) => answer,
            Err(_) if forbidden() => Err(FORBIDDEN),
            Err(_) => Err(OFF),
        }
    }

    async fn confirmed(
        &mut self,
        wanted: impl Fn(&Notice) -> Option<bool>,
    ) -> Result<(), &'static str> {
        let waiting = async {
            while let Some(notice) = self.notices.recv().await {
                if let Some(accepted) = wanted(&notice) {
                    return accepted;
                }
            }
            false
        };
        match timeout(ANSWER_PATIENCE, waiting).await {
            Ok(true) => Ok(()),
            _ => Err(CANNOT_HOST),
        }
    }

    async fn advertise(&mut self) -> Result<(), &'static str> {
        self.powered().await?;
        while self.notices.try_recv().is_ok() {}
        self.peripheral.start_advertising();
        self.confirmed(|notice| match notice {
            Notice::Advertising(accepted) => Some(*accepted),
            _ => None,
        })
        .await
    }
}

impl Drop for Published {
    fn drop(&mut self) {
        self.peripheral.shut();
    }
}

async fn descend(
    seat: usize,
    peripheral: Rc<Peripheral>,
    mut ready: watch::Receiver<()>,
    mut frames: Frames,
    shared: Shared<String>,
) {
    while let Some((link, frame)) = frames.recv().await {
        while !lock(&shared).reassigned(seat, link) {
            ready.borrow_and_update();
            if peripheral.update(seat, &frame) {
                break;
            }
            if !matches!(timeout(SEND_PATIENCE, ready.changed()).await, Ok(Ok(()))) {
                log::debug!("descente Bluetooth saturée");
                break;
            }
        }
    }
}

pub(crate) struct AppleHost {
    shared: Shared<String>,
    published: Option<Published>,
}

impl AppleHost {
    pub fn new(events: Sender<RadioEvent>) -> AppleHost {
        AppleHost {
            shared: state(events),
            published: None,
        }
    }

    async fn publish(&self) -> Result<Published, &'static str> {
        let (notices, inbox) = mpsc::unbounded_channel();
        let (ready, readiness) = watch::channel(());
        let lost = Arc::new(AtomicBool::new(false));
        let delegate = Delegate::new(Ivars {
            shared: Arc::clone(&self.shared),
            notices,
            ready,
            lost: Arc::clone(&lost),
        });
        let mut published = Published {
            peripheral: Rc::new(Peripheral::new(delegate)),
            notices: inbox,
            lost,
            descents: Descents::default(),
        };
        published.powered().await?;
        published.peripheral.add_service();
        published
            .confirmed(|notice| match notice {
                Notice::Added(accepted) => Some(*accepted),
                _ => None,
            })
            .await?;
        for seat in 0..MAX_NEARBY_GUESTS {
            let peripheral = Rc::clone(&published.peripheral);
            let ready = readiness.clone();
            let shared = Arc::clone(&self.shared);
            published
                .descents
                .add(|frames| descend(seat, peripheral, ready, frames, shared));
        }
        Ok(published)
    }
}

impl HostSide for AppleHost {
    async fn start(&mut self, card: Vec<u8>) -> Result<(), &'static str> {
        lock(&self.shared).card = card;
        self.close_doors();
        if forbidden() {
            return Err(FORBIDDEN);
        }
        if self
            .published
            .as_ref()
            .is_some_and(|published| published.lost.load(Ordering::SeqCst))
        {
            self.published = None;
            lock(&self.shared).clear();
        }
        let mut published = match self.published.take() {
            Some(published) => published,
            None => self.publish().await?,
        };
        lock(&self.shared).open = true;
        let advertised = published.advertise().await;
        self.published = Some(published);
        if advertised.is_err() {
            self.close_doors();
        }
        advertised
    }

    fn close_doors(&mut self) {
        lock(&self.shared).open = false;
        if let Some(published) = &self.published {
            published.peripheral.stop_advertising();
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
