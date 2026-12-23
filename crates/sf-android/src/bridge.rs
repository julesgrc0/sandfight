use std::ffi::{CString, c_char, c_int, c_void};

const LOG_ERROR: c_int = 6;
const EGL_CONTEXT_CLIENT_VERSION: i32 = 0x3098;
const EGL_NONE: i32 = 0x3038;
const GLES3_CONTEXT: [i32; 3] = [EGL_CONTEXT_CLIENT_VERSION, 3, EGL_NONE];

unsafe extern "C" {
    fn __android_log_write(priority: c_int, tag: *const c_char, text: *const c_char) -> c_int;
    fn __real_eglCreateContext(
        display: *mut c_void,
        config: *mut c_void,
        shared: *mut c_void,
        attributes: *const i32,
    ) -> *mut c_void;
}

fn log_error(message: &str) {
    if let Ok(message) = CString::new(message) {
        unsafe { __android_log_write(LOG_ERROR, c"sandfight".as_ptr(), message.as_ptr()) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __wrap_eglCreateContext(
    display: *mut c_void,
    config: *mut c_void,
    shared: *mut c_void,
    _attributes: *const i32,
) -> *mut c_void {
    unsafe { __real_eglCreateContext(display, config, shared, GLES3_CONTEXT.as_ptr()) }
}

#[unsafe(no_mangle)]
pub extern "C" fn main(_count: c_int, _arguments: *const *const c_char) -> c_int {
    std::panic::set_hook(Box::new(|info| log_error(&info.to_string())));
    sf_app::run();
    0
}
