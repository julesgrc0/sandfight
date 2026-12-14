use crate::app::App;
use std::os::raw::{c_int, c_void};

unsafe extern "C" {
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

pub fn start(app: App) {
    let arg = Box::into_raw(Box::new(app)) as *mut c_void;
    unsafe { emscripten_set_main_loop_arg(frame_trampoline, arg, 0, false) };
}
