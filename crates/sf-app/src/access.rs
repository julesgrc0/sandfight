#[cfg(target_os = "emscripten")]
use crate::platform;
#[cfg(not(target_os = "emscripten"))]
use crate::{net_backend, platform};

const ANSWER_PATIENCE_MS: u64 = 5_000;
const RETRY_MS: u64 = 1_000;
const DOWN_INTERVAL_MS: u64 = 10_000;
const UP_INTERVAL_MS: u64 = 60_000;
const STALE_MS: u64 = 5_000;
const FAILURES_FOR_DOWN: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Unknown,
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nearby {
    Unknown,
    Present,
    Absent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Internet,
    Bluetooth,
    Nothing,
}

pub fn access(reach: Reach, nearby: Nearby) -> Access {
    match (reach, nearby) {
        (Reach::Down, Nearby::Present) => Access::Bluetooth,
        (Reach::Down, _) => Access::Nothing,
        _ => Access::Internet,
    }
}

#[cfg(any(test, target_os = "emscripten"))]
fn settled(pending: &mut bool, answer: Nearby) -> Option<Nearby> {
    if !*pending || answer == Nearby::Unknown {
        return None;
    }
    *pending = false;
    Some(answer)
}

pub trait Probe {
    fn ask_reach(&mut self);
    fn reach_answer(&mut self) -> Option<bool>;
    fn ask_nearby(&mut self);
    fn nearby_answer(&mut self) -> Option<Nearby>;
}

pub struct AccessWatch<P: Probe = SystemProbe> {
    probe: P,
    reach: Reach,
    nearby: Nearby,
    failures: u8,
    waiting_since: Option<u64>,
    asked_at: Option<u64>,
    next_at: u64,
}

impl AccessWatch {
    pub fn new() -> AccessWatch {
        AccessWatch::with_probe(SystemProbe::default())
    }
}

impl Default for AccessWatch {
    fn default() -> AccessWatch {
        AccessWatch::new()
    }
}

impl<P: Probe> AccessWatch<P> {
    pub fn with_probe(probe: P) -> AccessWatch<P> {
        AccessWatch {
            probe,
            reach: Reach::Unknown,
            nearby: Nearby::Unknown,
            failures: 0,
            waiting_since: None,
            asked_at: None,
            next_at: 0,
        }
    }

    pub fn access(&self) -> Access {
        access(self.reach, self.nearby)
    }

    pub fn refresh(&mut self, now_ms: u64) {
        let stale = self
            .asked_at
            .is_some_and(|asked| now_ms.saturating_sub(asked) > STALE_MS);
        if stale && self.waiting_since.is_none() {
            self.next_at = now_ms;
        }
    }

    pub fn update(&mut self, now_ms: u64, watching: bool) {
        if !watching {
            return;
        }
        if let Some(nearby) = self.probe.nearby_answer() {
            self.nearby = nearby;
        }
        let overdue = self
            .waiting_since
            .is_some_and(|since| now_ms.saturating_sub(since) >= ANSWER_PATIENCE_MS);
        match self.probe.reach_answer() {
            Some(true) => self.succeed(now_ms),
            Some(false) if self.waiting_since.is_some() => self.fail(now_ms),
            None if overdue => self.fail(now_ms),
            _ => {}
        }
        if self.waiting_since.is_none() && now_ms >= self.next_at {
            self.ask(now_ms);
        }
    }

    fn ask(&mut self, now_ms: u64) {
        let first = self.asked_at.is_none();
        self.waiting_since = Some(now_ms);
        self.asked_at = Some(now_ms);
        self.probe.ask_reach();
        if first || self.reach == Reach::Down {
            self.probe.ask_nearby();
        }
    }

    fn succeed(&mut self, now_ms: u64) {
        let since = self.waiting_since.take().unwrap_or(now_ms);
        self.reach = Reach::Up;
        self.failures = 0;
        self.next_at = since.saturating_add(UP_INTERVAL_MS);
    }

    fn fail(&mut self, now_ms: u64) {
        let since = self.waiting_since.take().unwrap_or(now_ms);
        self.failures = self.failures.saturating_add(1);
        if self.failures >= FAILURES_FOR_DOWN {
            self.reach = Reach::Down;
            self.next_at = since.saturating_add(DOWN_INTERVAL_MS);
        } else {
            self.next_at = now_ms.saturating_add(RETRY_MS);
        }
    }
}

#[cfg(not(target_os = "emscripten"))]
mod system {
    use super::{Nearby, Probe, net_backend, platform};
    use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
    use std::sync::mpsc::{self, Receiver, TryRecvError};
    use std::thread;
    use std::time::{Duration, Instant};

    const CONNECT_PATIENCE: Duration = Duration::from_secs(3);
    const SHORTEST_ATTEMPT: Duration = Duration::from_secs(1);

    #[derive(Default)]
    pub struct SystemProbe {
        reach: Option<Receiver<bool>>,
        nearby: Option<Receiver<Nearby>>,
    }

    impl Probe for SystemProbe {
        fn ask_reach(&mut self) {
            if self.reach.is_none() {
                let server = net_backend::default_server();
                self.reach = Some(in_background(move || reachable(&server.host, server.port)));
            }
        }

        fn reach_answer(&mut self) -> Option<bool> {
            take_answer(&mut self.reach, Some(false))
        }

        fn ask_nearby(&mut self) {
            if self.nearby.is_none() {
                self.nearby = Some(in_background(platform::nearby));
            }
        }

        fn nearby_answer(&mut self) -> Option<Nearby> {
            take_answer(&mut self.nearby, None)
        }
    }

    fn in_background<T: Send + 'static>(
        question: impl FnOnce() -> T + Send + 'static,
    ) -> Receiver<T> {
        let (sender, receiver) = mpsc::channel();
        let spawned = thread::Builder::new()
            .name("sf-access".to_string())
            .spawn(move || {
                let _ = sender.send(question());
            });
        if let Err(error) = spawned {
            log::warn!("fil de sonde impossible : {error}");
        }
        receiver
    }

    fn take_answer<T>(pending: &mut Option<Receiver<T>>, lost: Option<T>) -> Option<T> {
        let answer = match pending.as_ref()?.try_recv() {
            Ok(answer) => Some(answer),
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => lost,
        };
        *pending = None;
        answer
    }

    pub(super) fn reachable(host: &str, port: u16) -> bool {
        let host = host.trim_start_matches('[').trim_end_matches(']');
        let Ok(resolved) = (host, port).to_socket_addrs() else {
            return false;
        };
        let addresses = alternate_families(resolved.collect());
        let deadline = Instant::now() + CONNECT_PATIENCE;
        addresses.iter().enumerate().any(|(index, address)| {
            let remaining = deadline.saturating_duration_since(Instant::now());
            let patience = attempt_patience(remaining, addresses.len() - index);
            !patience.is_zero() && TcpStream::connect_timeout(address, patience).is_ok()
        })
    }

    pub(super) fn alternate_families(addresses: Vec<SocketAddr>) -> Vec<SocketAddr> {
        let first_is_six = addresses.first().is_some_and(SocketAddr::is_ipv6);
        let (first, second): (Vec<_>, Vec<_>) = addresses
            .into_iter()
            .partition(|address| address.is_ipv6() == first_is_six);
        let longest = first.len().max(second.len());
        (0..longest)
            .flat_map(|index| [first.get(index), second.get(index)])
            .flatten()
            .copied()
            .collect()
    }

    pub(super) fn attempt_patience(remaining: Duration, left: usize) -> Duration {
        let share = remaining / u32::try_from(left.max(1)).unwrap_or(u32::MAX);
        share.max(SHORTEST_ATTEMPT).min(remaining)
    }
}

#[cfg(target_os = "emscripten")]
mod system {
    use super::{Nearby, Probe, platform, settled};

    #[derive(Default)]
    pub struct SystemProbe {
        reach: Option<bool>,
        nearby_pending: bool,
    }

    impl Probe for SystemProbe {
        fn ask_reach(&mut self) {
            self.reach = Some(crate::web::online());
        }

        fn reach_answer(&mut self) -> Option<bool> {
            self.reach.take()
        }

        fn ask_nearby(&mut self) {
            self.nearby_pending = true;
        }

        fn nearby_answer(&mut self) -> Option<Nearby> {
            settled(&mut self.nearby_pending, platform::nearby())
        }
    }
}

pub use system::SystemProbe;
#[cfg(all(test, not(target_os = "emscripten")))]
use system::{alternate_families, attempt_patience, reachable};

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Script {
        reach_asked: u32,
        nearby_asked: u32,
        reach: Option<bool>,
        nearby: Option<Nearby>,
    }

    #[derive(Clone, Default)]
    struct Fake(Rc<RefCell<Script>>);

    impl Probe for Fake {
        fn ask_reach(&mut self) {
            self.0.borrow_mut().reach_asked += 1;
        }

        fn reach_answer(&mut self) -> Option<bool> {
            self.0.borrow_mut().reach.take()
        }

        fn ask_nearby(&mut self) {
            self.0.borrow_mut().nearby_asked += 1;
        }

        fn nearby_answer(&mut self) -> Option<Nearby> {
            self.0.borrow_mut().nearby.take()
        }
    }

    struct Rig {
        watch: AccessWatch<Fake>,
        fake: Fake,
    }

    impl Rig {
        fn new() -> Rig {
            let fake = Fake::default();
            Rig {
                watch: AccessWatch::with_probe(fake.clone()),
                fake,
            }
        }

        fn answer(&mut self, now: u64, up: bool) {
            self.fake.0.borrow_mut().reach = Some(up);
            self.watch.update(now, true);
        }

        fn asked(&self) -> u32 {
            self.fake.0.borrow().reach_asked
        }

        fn nearby_asked(&self) -> u32 {
            self.fake.0.borrow().nearby_asked
        }

        fn down(&mut self) {
            self.watch.update(0, true);
            self.answer(100, false);
            self.watch.update(1_100, true);
            self.answer(1_200, false);
        }
    }

    #[test]
    fn the_access_follows_the_whole_table() {
        for (reach, nearby, expected) in [
            (Reach::Unknown, Nearby::Unknown, Access::Internet),
            (Reach::Unknown, Nearby::Present, Access::Internet),
            (Reach::Unknown, Nearby::Absent, Access::Internet),
            (Reach::Up, Nearby::Unknown, Access::Internet),
            (Reach::Up, Nearby::Present, Access::Internet),
            (Reach::Up, Nearby::Absent, Access::Internet),
            (Reach::Down, Nearby::Unknown, Access::Nothing),
            (Reach::Down, Nearby::Present, Access::Bluetooth),
            (Reach::Down, Nearby::Absent, Access::Nothing),
        ] {
            assert_eq!(access(reach, nearby), expected, "{reach:?} {nearby:?}");
        }
    }

    #[test]
    fn a_pending_question_is_answered_as_soon_as_the_answer_is_known() {
        let mut pending = false;
        assert_eq!(settled(&mut pending, Nearby::Present), None);
        pending = true;
        assert_eq!(settled(&mut pending, Nearby::Unknown), None);
        assert!(pending);
        assert_eq!(settled(&mut pending, Nearby::Absent), Some(Nearby::Absent));
        assert!(!pending);
    }

    #[test]
    fn nothing_is_asked_outside_the_menus() {
        let mut rig = Rig::new();
        rig.watch.update(0, false);
        rig.watch.update(100_000, false);
        assert_eq!((rig.asked(), rig.nearby_asked()), (0, 0));
        rig.watch.update(100_001, true);
        assert_eq!((rig.asked(), rig.nearby_asked()), (1, 1));
    }

    #[test]
    fn a_reachable_server_is_asked_again_after_a_minute() {
        let mut rig = Rig::new();
        rig.watch.update(0, true);
        rig.answer(200, true);
        rig.watch.update(59_999, true);
        assert_eq!(rig.asked(), 1);
        rig.watch.update(60_000, true);
        assert_eq!(rig.asked(), 2);
        assert_eq!(rig.nearby_asked(), 1);
    }

    #[test]
    fn down_needs_two_failures_in_a_row_one_second_apart() {
        let mut rig = Rig::new();
        rig.fake.0.borrow_mut().nearby = Some(Nearby::Absent);
        rig.watch.update(0, true);
        rig.answer(100, false);
        assert_eq!(rig.watch.access(), Access::Internet);
        rig.watch.update(1_099, true);
        assert_eq!(rig.asked(), 1);
        rig.watch.update(1_100, true);
        assert_eq!(rig.asked(), 2);
        rig.answer(1_200, false);
        assert_eq!(rig.watch.access(), Access::Nothing);
    }

    #[test]
    fn a_success_between_two_failures_starts_the_count_again() {
        let mut rig = Rig::new();
        rig.fake.0.borrow_mut().nearby = Some(Nearby::Absent);
        rig.watch.update(0, true);
        rig.answer(100, false);
        rig.watch.update(1_100, true);
        rig.answer(1_200, true);
        rig.watch.update(61_100, true);
        rig.answer(61_200, false);
        assert_eq!(rig.watch.access(), Access::Internet);
    }

    #[test]
    fn an_unreachable_server_is_asked_every_ten_seconds_with_the_adapter() {
        let mut rig = Rig::new();
        rig.down();
        assert_eq!((rig.asked(), rig.nearby_asked()), (2, 1));
        rig.watch.update(11_099, true);
        assert_eq!(rig.asked(), 2);
        rig.watch.update(11_100, true);
        assert_eq!((rig.asked(), rig.nearby_asked()), (3, 2));
        rig.fake.0.borrow_mut().nearby = Some(Nearby::Present);
        rig.watch.update(11_200, true);
        assert_eq!(rig.watch.access(), Access::Bluetooth);
        rig.answer(11_300, true);
        assert_eq!(rig.watch.access(), Access::Internet);
    }

    #[test]
    fn a_silent_probe_counts_as_failed_after_five_seconds() {
        let mut rig = Rig::new();
        rig.fake.0.borrow_mut().nearby = Some(Nearby::Absent);
        rig.watch.update(0, true);
        rig.watch.update(4_999, true);
        rig.watch.update(5_000, true);
        rig.watch.update(5_999, true);
        assert_eq!(rig.asked(), 1);
        rig.watch.update(6_000, true);
        assert_eq!(rig.asked(), 2);
        rig.watch.update(10_999, true);
        assert_eq!(rig.watch.access(), Access::Internet);
        rig.watch.update(11_000, true);
        assert_eq!(rig.watch.access(), Access::Nothing);
    }

    #[test]
    fn a_late_failure_is_not_counted_twice_and_a_late_success_counts() {
        let mut rig = Rig::new();
        rig.fake.0.borrow_mut().nearby = Some(Nearby::Absent);
        rig.watch.update(0, true);
        rig.watch.update(5_000, true);
        rig.answer(5_100, false);
        assert_eq!(rig.watch.access(), Access::Internet);
        rig.watch.update(6_000, true);
        rig.watch.update(11_000, true);
        assert_eq!(rig.watch.access(), Access::Nothing);
        rig.answer(11_100, true);
        assert_eq!(rig.watch.access(), Access::Internet);
    }

    #[test]
    fn entering_the_play_menu_asks_again_when_the_answer_is_old() {
        let mut rig = Rig::new();
        rig.watch.update(0, true);
        rig.answer(100, true);
        rig.watch.refresh(5_000);
        rig.watch.update(5_001, true);
        assert_eq!(rig.asked(), 1);
        rig.watch.refresh(5_001);
        rig.watch.update(5_002, true);
        assert_eq!(rig.asked(), 2);
        rig.watch.refresh(20_000);
        rig.watch.update(5_003, true);
        assert_eq!(rig.asked(), 2);
    }

    #[cfg(not(target_os = "emscripten"))]
    #[test]
    fn the_address_families_take_turns() {
        let parse = |text: &str| text.parse::<std::net::SocketAddr>().unwrap();
        let six_a = parse("[::1]:1");
        let six_b = parse("[::2]:1");
        let six_c = parse("[::3]:1");
        let four = parse("127.0.0.1:1");
        assert_eq!(
            alternate_families(vec![six_a, six_b, six_c, four]),
            vec![six_a, four, six_b, six_c]
        );
    }

    #[cfg(not(target_os = "emscripten"))]
    #[test]
    fn every_address_gets_a_share_of_the_patience() {
        let seconds = std::time::Duration::from_secs;
        assert_eq!(attempt_patience(seconds(3), 1), seconds(3));
        assert_eq!(
            attempt_patience(seconds(3), 2),
            std::time::Duration::from_millis(1_500)
        );
        assert_eq!(attempt_patience(seconds(3), 6), seconds(1));
        let short = std::time::Duration::from_millis(400);
        assert_eq!(attempt_patience(short, 4), short);
    }

    #[cfg(not(target_os = "emscripten"))]
    #[test]
    fn a_listening_server_is_reachable_and_a_closed_port_is_not() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(reachable("127.0.0.1", port));
        drop(listener);
        assert!(!reachable("127.0.0.1", port));
    }
}
