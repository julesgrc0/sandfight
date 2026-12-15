use crate::app::App;
use crate::deeplink::link_from_hash;
use sf_net::JoinLink;
use std::ffi::{CStr, c_char};
use std::os::raw::{c_int, c_void};

unsafe extern "C" {
    fn emscripten_run_script_string(script: *const c_char) -> *const c_char;
    fn sf_location_hash(buffer: *mut u8, capacity: c_int) -> c_int;
    fn sf_location_search(buffer: *mut u8, capacity: c_int) -> c_int;
    fn emscripten_set_main_loop_arg(
        func: unsafe extern "C" fn(*mut c_void),
        arg: *mut c_void,
        fps: c_int,
        simulate_infinite_loop: bool,
    );
}

unsafe extern "C" fn frame_trampoline(arg: *mut c_void) {
    let app = unsafe { &mut *(arg as *mut App) };
    app.frame();
}

const INITIAL_PAGE_STRING: usize = 256;

pub fn page_base() -> String {
    let pointer =
        unsafe { emscripten_run_script_string(c"location.origin + location.pathname".as_ptr()) };
    if pointer.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(pointer) }
        .to_string_lossy()
        .into_owned()
}

fn page_string(read: unsafe extern "C" fn(*mut u8, c_int) -> c_int) -> String {
    let mut buffer = vec![0u8; INITIAL_PAGE_STRING];
    let mut written = unsafe { read(buffer.as_mut_ptr(), buffer.len() as c_int) };
    if written as usize > buffer.len() {
        buffer.resize(written as usize, 0);
        written = unsafe { read(buffer.as_mut_ptr(), buffer.len() as c_int) };
    }
    let length = (written.max(0) as usize).min(buffer.len());
    String::from_utf8_lossy(&buffer[..length]).into_owned()
}

pub fn page_hash() -> String {
    page_string(sf_location_hash)
}

pub fn page_search() -> String {
    page_string(sf_location_search)
}

pub fn web_launch_link() -> Option<JoinLink> {
    link_from_hash(&page_hash())
}

pub fn start(app: App) {
    let arg = Box::into_raw(Box::new(app)) as *mut c_void;
    unsafe { emscripten_set_main_loop_arg(frame_trampoline, arg, 0, false) };
}
