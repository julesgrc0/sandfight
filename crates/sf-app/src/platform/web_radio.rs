use super::radio_bytes::{decode_events, encode_command};
use crate::web::{radio_execute, radio_poll};
use sf_net::{Radio, RadioCommand, RadioEvent};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

static LATEST: AtomicU64 = AtomicU64::new(0);

pub struct WebRadio {
    serial: u64,
    born: Instant,
}

impl WebRadio {
    pub fn new() -> WebRadio {
        let _ = radio_poll();
        WebRadio {
            serial: LATEST.fetch_add(1, Ordering::SeqCst) + 1,
            born: Instant::now(),
        }
    }
}

impl Default for WebRadio {
    fn default() -> WebRadio {
        WebRadio::new()
    }
}

impl Radio for WebRadio {
    fn execute(&mut self, command: RadioCommand) {
        radio_execute(&encode_command(&command));
    }

    fn poll(&mut self, out: &mut Vec<RadioEvent>) {
        if let Some(bytes) = radio_poll() {
            out.append(&mut decode_events(&bytes));
        }
    }

    fn now_ms(&self) -> u64 {
        u64::try_from(self.born.elapsed().as_millis()).unwrap_or(u64::MAX)
    }
}

impl Drop for WebRadio {
    fn drop(&mut self) {
        if self.serial == LATEST.load(Ordering::SeqCst) {
            self.execute(RadioCommand::StopScan);
            self.execute(RadioCommand::StopHosting);
        }
    }
}
