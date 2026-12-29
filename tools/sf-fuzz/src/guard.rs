#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::time::Duration;

pub const MEMORY_LIMIT: usize = 256 * 1024 * 1024;

static LIVE: AtomicIsize = AtomicIsize::new(0);
static BASE: AtomicIsize = AtomicIsize::new(0);
static ARMED: AtomicBool = AtomicBool::new(false);
static TRIPPED: AtomicBool = AtomicBool::new(false);

pub struct Counting;

fn admit(growth: usize) {
    let live = LIVE.fetch_add(growth as isize, Ordering::Relaxed) + growth as isize;
    let exceeded = ARMED.load(Ordering::Relaxed)
        && live - BASE.load(Ordering::Relaxed) > MEMORY_LIMIT as isize;
    if exceeded && !TRIPPED.swap(true, Ordering::Relaxed) {
        loop {
            std::thread::sleep(Duration::from_secs(3600));
        }
    }
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        admit(layout.size());
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        admit(layout.size());
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size() as isize, Ordering::Relaxed);
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if new_size > layout.size() {
            admit(new_size - layout.size());
        } else {
            LIVE.fetch_sub((layout.size() - new_size) as isize, Ordering::Relaxed);
        }
        unsafe { System.realloc(pointer, layout, new_size) }
    }
}

pub fn arm() {
    BASE.store(LIVE.load(Ordering::Relaxed), Ordering::Relaxed);
    TRIPPED.store(false, Ordering::Relaxed);
    ARMED.store(true, Ordering::Relaxed);
}

pub fn disarm() {
    ARMED.store(false, Ordering::Relaxed);
}

pub fn tripped() -> bool {
    TRIPPED.load(Ordering::Relaxed)
}
