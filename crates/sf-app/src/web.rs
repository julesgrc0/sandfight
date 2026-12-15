use crate::app::App;
use std::ffi::{CStr, c_char};
use std::os::raw::{c_int, c_void};

unsafe extern "C" {
    fn emscripten_run_script_string(script: *const c_char) -> *const c_char;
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

pub fn start(app: App) {
    let arg = Box::into_raw(Box::new(app)) as *mut c_void;
    unsafe { emscripten_set_main_loop_arg(frame_trampoline, arg, 0, false) };
}
