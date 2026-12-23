use super::{Hardware, NativeField, NativeText, PUBLIC_PLAY_URL, window_size};
use std::ffi::{CStr, OsStr, c_char, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;

const BASE_DENSITY: f32 = 160.0;
const UNSET_DENSITY: i32 = 0xfffe;

#[repr(C)]
struct AndroidApp {
    user_data: *mut c_void,
    on_app_cmd: *mut c_void,
    on_input_event: *mut c_void,
    activity: *mut NativeActivity,
    config: *mut c_void,
}

#[repr(C)]
struct NativeActivity {
    callbacks: *mut c_void,
    vm: *mut c_void,
    env: *mut c_void,
    clazz: *mut c_void,
    internal_data_path: *const c_char,
}

unsafe extern "C" {
    fn GetAndroidApp() -> *mut AndroidApp;
    fn AConfiguration_getDensity(config: *mut c_void) -> i32;
    fn AConfiguration_getScreenWidthDp(config: *mut c_void) -> i32;
    fn AConfiguration_getScreenHeightDp(config: *mut c_void) -> i32;
    fn ANativeActivity_finish(activity: *mut NativeActivity);
}

fn app() -> Option<&'static AndroidApp> {
    unsafe { GetAndroidApp().as_ref() }
}

fn activity() -> Option<&'static NativeActivity> {
    unsafe { app()?.activity.as_ref() }
}

fn display() -> Option<((i32, i32), f32)> {
    let config = app()?.config;
    if config.is_null() {
        return None;
    }
    let (dots, width, height) = unsafe {
        (
            AConfiguration_getDensity(config),
            AConfiguration_getScreenWidthDp(config),
            AConfiguration_getScreenHeightDp(config),
        )
    };
    if dots <= 0 || dots >= UNSET_DENSITY || width <= 0 || height <= 0 {
        return None;
    }
    let density = dots as f32 / BASE_DENSITY;
    let pixels = |points: i32| (points as f32 * density).round() as i32;
    Some(((pixels(width), pixels(height)), density))
}

pub fn initial_window_size(_fallback: (i32, i32)) -> (i32, i32) {
    display().map_or((0, 0), |(pixels, density)| window_size(pixels, density))
}

pub fn data_dir() -> Option<PathBuf> {
    let path = activity()?.internal_data_path;
    if path.is_null() {
        return None;
    }
    let bytes = unsafe { CStr::from_ptr(path) }.to_bytes();
    Some(PathBuf::from(OsStr::from_bytes(bytes)))
}

pub fn hardware() -> Hardware {
    Hardware::default()
}

pub fn pointer_coarse() -> bool {
    true
}

pub fn copy_text(_text: &str) -> bool {
    false
}

pub fn share_base() -> Option<String> {
    Some(PUBLIC_PLAY_URL.to_string())
}

pub fn take_launch_link() -> Option<String> {
    None
}

pub fn text_fields_available() -> bool {
    false
}

pub fn show_text_fields(_fields: &[NativeField]) {}

pub fn hide_text_fields() {}

pub fn read_text_fields() -> Option<NativeText> {
    None
}

pub fn leave() {
    let Some(app) = app() else {
        return;
    };
    if !app.activity.is_null() {
        unsafe { ANativeActivity_finish(app.activity) };
    }
}
