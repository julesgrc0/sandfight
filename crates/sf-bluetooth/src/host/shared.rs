use crate::seats::Seats;
use crate::{FrameQueue, NO_SEAT, frame_queue};
use sf_net::{LinkId, MAX_NEARBY_GUESTS, RadioEvent};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::task::{JoinHandle, spawn_local};
use tokio::time::timeout;

pub(super) const CANNOT_HOST: &str = "Cet appareil ne peut pas héberger en Bluetooth";
const ROOM_UNKNOWN: usize = 20;
const FLUSH_PATIENCE: Duration = Duration::from_millis(300);

pub(super) type Frames = mpsc::Receiver<(LinkId, Vec<u8>)>;

pub(super) struct State<D> {
    pub seats: Seats<D>,
    pub open: bool,
    pub card: Vec<u8>,
    subscribers: [Option<(D, LinkId)>; MAX_NEARBY_GUESTS],
    events: Sender<RadioEvent>,
}

impl<D: Clone + PartialEq> State<D> {
    fn emit(&self, event: RadioEvent) {
        let _ = self.events.send(event);
    }

    pub fn claim(&mut self, device: D) -> u8 {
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

    pub fn receive(&self, device: D, frame: Vec<u8>) {
        if let Some(link) = self.seats.link_of(device) {
            self.emit(RadioEvent::Frame { link, frame });
        }
    }

    pub fn subscribed(&mut self, seat: usize, device: D) {
        let held = self.seats.link_of(device.clone());
        let link = held.filter(|&link| self.seats.seat_of(link) == Some(seat));
        if let (Some(link), Some(subscriber)) = (link, self.subscribers.get_mut(seat)) {
            *subscriber = Some((device, link));
        }
    }

    pub fn departed(&mut self, seat: usize, device: D) {
        let Some(subscriber) = self.subscribers.get_mut(seat) else {
            return;
        };
        let Some((_, link)) = subscriber.take_if(|(owner, _)| *owner == device) else {
            return;
        };
        if self.seats.release(link) {
            self.emit(RadioEvent::Closed { link });
        }
    }

    #[cfg(any(target_os = "windows", test))]
    pub fn present(&mut self, seat: usize, devices: &[D]) {
        let gone = self
            .subscribers
            .get(seat)
            .and_then(Option::as_ref)
            .filter(|(owner, _)| !devices.contains(owner))
            .map(|(owner, _)| owner.clone());
        if let Some(device) = gone {
            self.departed(seat, device);
        }
        for device in devices {
            self.subscribed(seat, device.clone());
        }
    }

    pub fn reassigned(&self, seat: usize, link: LinkId) -> bool {
        self.seats
            .link_at(seat)
            .is_some_and(|holder| holder != link)
    }

    pub fn clear(&mut self) {
        self.seats.clear();
        self.subscribers = [const { None }; MAX_NEARBY_GUESTS];
    }
}

pub(super) type Shared<D> = Arc<Mutex<State<D>>>;

pub(super) fn shared<D: Clone + PartialEq>(events: Sender<RadioEvent>) -> Shared<D> {
    Arc::new(Mutex::new(State {
        seats: Seats::new(),
        open: false,
        card: Vec::new(),
        subscribers: [const { None }; MAX_NEARBY_GUESTS],
        events,
    }))
}

pub(super) fn lock<D>(shared: &Shared<D>) -> MutexGuard<'_, State<D>> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn from_offset(value: &[u8], offset: usize) -> Option<Vec<u8>> {
    value.get(offset..).map(<[u8]>::to_vec)
}

#[derive(Default)]
pub(super) struct Descents {
    queues: Vec<FrameQueue<(LinkId, Vec<u8>)>>,
    tasks: Vec<JoinHandle<()>>,
}

impl Descents {
    pub fn add<F: Future<Output = ()> + 'static>(&mut self, descent: impl FnOnce(Frames) -> F) {
        let (queue, frames) = frame_queue();
        self.queues.push(queue);
        self.tasks.push(spawn_local(descent(frames)));
    }

    pub fn push(&self, seat: usize, link: LinkId, frame: Vec<u8>) {
        if let Some(queue) = self.queues.get(seat) {
            queue.push((link, frame));
        }
    }

    pub async fn finish(mut self) {
        self.queues.clear();
        let flushed = async {
            for task in &mut self.tasks {
                let _ = task.await;
            }
        };
        let _ = timeout(FLUSH_PATIENCE, flushed).await;
        for task in &self.tasks {
            task.abort();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{self as events, Receiver};

    fn open() -> (Shared<u8>, Receiver<RadioEvent>) {
        let (events, inbox) = events::channel();
        let shared = shared(events);
        lock(&shared).open = true;
        (shared, inbox)
    }

    fn opened(link: LinkId) -> RadioEvent {
        RadioEvent::Opened {
            link,
            room: ROOM_UNKNOWN,
        }
    }

    fn drained(inbox: &Receiver<RadioEvent>) -> Vec<RadioEvent> {
        inbox.try_iter().collect()
    }

    #[test]
    fn closed_doors_give_no_seat_and_stay_silent() {
        let (shared, inbox) = open();
        lock(&shared).open = false;
        assert_eq!(lock(&shared).claim(10), NO_SEAT);
        lock(&shared).receive(10, vec![1]);
        assert!(drained(&inbox).is_empty());
    }

    #[test]
    fn a_device_reading_its_seat_again_closes_the_old_link_first() {
        let (shared, inbox) = open();
        assert_eq!(lock(&shared).claim(10), 0);
        assert_eq!(lock(&shared).claim(10), 0);
        assert_eq!(
            drained(&inbox),
            [opened(1), RadioEvent::Closed { link: 1 }, opened(2)]
        );
        assert!(lock(&shared).reassigned(0, 1));
        assert!(!lock(&shared).reassigned(0, 2));
    }

    #[test]
    fn frames_queued_for_a_closed_link_still_leave_until_the_seat_is_taken() {
        let (shared, _inbox) = open();
        lock(&shared).claim(10);
        lock(&shared).seats.release(1);
        assert!(!lock(&shared).reassigned(0, 1));
        lock(&shared).claim(11);
        assert!(lock(&shared).reassigned(0, 1));
    }

    #[test]
    fn leaving_a_descent_closes_the_link_and_frees_the_seat() {
        let (shared, inbox) = open();
        lock(&shared).claim(10);
        lock(&shared).subscribed(0, 10);
        lock(&shared).departed(0, 10);
        lock(&shared).departed(0, 10);
        assert_eq!(drained(&inbox), [opened(1), RadioEvent::Closed { link: 1 }]);
        assert_eq!(lock(&shared).claim(11), 0);
    }

    #[test]
    fn a_late_departure_spares_the_reassigned_seat() {
        let (shared, inbox) = open();
        lock(&shared).claim(10);
        lock(&shared).subscribed(0, 10);
        lock(&shared).seats.release(1);
        lock(&shared).claim(11);
        lock(&shared).departed(0, 10);
        assert_eq!(drained(&inbox), [opened(1), opened(2)]);
        assert_eq!(lock(&shared).seats.link_at(0), Some(2));
    }

    #[test]
    fn a_device_missing_from_the_subscribers_has_left() {
        let (shared, inbox) = open();
        lock(&shared).claim(10);
        lock(&shared).claim(11);
        lock(&shared).present(0, &[10]);
        lock(&shared).present(1, &[11, 10]);
        lock(&shared).present(1, &[11]);
        lock(&shared).present(0, &[]);
        assert_eq!(
            drained(&inbox),
            [opened(1), opened(2), RadioEvent::Closed { link: 1 }]
        );
        assert_eq!(lock(&shared).seats.link_at(1), Some(2));
    }

    #[test]
    fn a_read_past_the_end_is_refused() {
        assert_eq!(from_offset(&[1, 2, 3], 1), Some(vec![2, 3]));
        assert_eq!(from_offset(&[1, 2, 3], 3), Some(Vec::new()));
        assert_eq!(from_offset(&[1, 2, 3], 4), None);
    }
}
