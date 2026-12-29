use super::android::{radio_execute, radio_poll};
use super::radio_bytes::{decode_events, encode_command};
use sf_net::{Radio, RadioCommand, RadioEvent};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

const UNAVAILABLE: &str = "Bluetooth indisponible";

static LATEST: AtomicU64 = AtomicU64::new(0);

pub struct AndroidRadio {
    serial: u64,
    born: Instant,
    failures: Vec<RadioEvent>,
}

impl AndroidRadio {
    pub fn new() -> AndroidRadio {
        let _ = radio_poll();
        AndroidRadio {
            serial: LATEST.fetch_add(1, Ordering::SeqCst) + 1,
            born: Instant::now(),
            failures: Vec::new(),
        }
    }
}

impl Default for AndroidRadio {
    fn default() -> AndroidRadio {
        AndroidRadio::new()
    }
}

impl Radio for AndroidRadio {
    fn execute(&mut self, command: RadioCommand) {
        let starts = matches!(
            command,
            RadioCommand::Host { .. } | RadioCommand::Scan | RadioCommand::Connect { .. }
        );
        if !radio_execute(&encode_command(&command)) && starts {
            self.failures
                .push(RadioEvent::Failed(UNAVAILABLE.to_string()));
        }
    }

    fn poll(&mut self, out: &mut Vec<RadioEvent>) {
        out.append(&mut self.failures);
        if let Some(bytes) = radio_poll() {
            out.append(&mut decode_events(&bytes));
        }
    }

    fn now_ms(&self) -> u64 {
        u64::try_from(self.born.elapsed().as_millis()).unwrap_or(u64::MAX)
    }
}

impl Drop for AndroidRadio {
    fn drop(&mut self) {
        if self.serial == LATEST.load(Ordering::SeqCst) {
            self.execute(RadioCommand::StopScan);
            self.execute(RadioCommand::StopHosting);
        }
    }
}
