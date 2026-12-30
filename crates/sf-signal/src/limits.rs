use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};

use tokio::time::Instant;

#[derive(Default)]
struct Seats {
    total: usize,
    by_address: HashMap<IpAddr, usize>,
}

#[derive(Default)]
pub struct Gate {
    seats: Mutex<Seats>,
}

impl Gate {
    pub fn admit(
        self: &Arc<Self>,
        address: IpAddr,
        max_connections: usize,
        max_per_address: usize,
    ) -> Option<Place> {
        let mut seats = self.seats.lock().unwrap();
        let held = seats.by_address.get(&address).copied().unwrap_or(0);
        let address_full = max_per_address != 0 && held >= max_per_address;
        if seats.total >= max_connections || address_full {
            return None;
        }
        seats.total += 1;
        seats.by_address.insert(address, held + 1);
        Some(Place {
            gate: Arc::clone(self),
            address,
        })
    }
}

pub struct Place {
    gate: Arc<Gate>,
    address: IpAddr,
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut seats = self.gate.seats.lock().unwrap();
        seats.total -= 1;
        if let Some(held) = seats.by_address.get_mut(&self.address) {
            *held -= 1;
            if *held == 0 {
                seats.by_address.remove(&self.address);
            }
        }
    }
}

pub struct Bucket {
    tokens: f64,
    burst: f64,
    per_second: f64,
    refilled: Instant,
}

impl Bucket {
    pub fn new(burst: u32, per_second: u32, now: Instant) -> Bucket {
        Bucket {
            tokens: f64::from(burst),
            burst: f64::from(burst),
            per_second: f64::from(per_second),
            refilled: now,
        }
    }

    pub fn take(&mut self, now: Instant) -> bool {
        let gained = now.duration_since(self.refilled).as_secs_f64() * self.per_second;
        self.tokens = (self.tokens + gained).min(self.burst);
        self.refilled = now;
        if self.tokens < 1.0 {
            return false;
        }
        self.tokens -= 1.0;
        true
    }
}
