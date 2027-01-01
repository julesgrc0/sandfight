use crate::app::App;
use crate::deeplink::link_from_hash;
use crate::haptics::Buzz;
use crate::hardware::Hardware;
use crate::layout::Insets;
use crate::resize::{ResizeGate, SizedWindow, apply_size, resize_target};
#[cfg(any(debug_assertions, feature = "profile"))]
use crate::showcase_scene::SceneState;
use crate::text_bridge::{NativeField, NativeText, decode_text, encode_fields};
use crate::touch::{MAX_TOUCH_DOWNS, TouchPoint};
use raylib::RaylibHandle;
use std::ffi::{CStr, CString, c_char};
use std::os::raw::{c_int, c_void};
use std::path::PathBuf;

unsafe extern "C" {
    fn emscripten_run_script_string(script: *const c_char) -> *const c_char;
    fn emscripten_run_script(script: *const c_char);
    fn sf_pads_wanted() -> c_int;
    fn sf_pads_publish(report: *const c_char);
    #[cfg(any(debug_assertions, feature = "profile"))]
    fn sf_scene_publish(frame: c_int, x: c_int, y: c_int, start: c_int, done: c_int);
    fn sf_location_hash(buffer: *mut u8, capacity: c_int) -> c_int;
    fn sf_location_search(buffer: *mut u8, capacity: c_int) -> c_int;
    fn sf_storage_get(buffer: *mut u8, capacity: c_int) -> c_int;
    fn sf_storage_set(text: *const c_char);
    fn sf_resume_wanted() -> c_int;
    fn sf_resume_keep(bytes: *const u8, length: c_int) -> c_int;
    fn sf_resume_take(buffer: *mut u8, capacity: c_int) -> c_int;
    fn sf_profile_save(bytes: *const u8, length: c_int, name: *const c_char);
    fn sf_pointer_coarse() -> c_int;
    fn sf_vibration_available() -> c_int;
    fn sf_vibrate(millis: c_int);
    fn sf_user_gestured() -> c_int;
    fn sf_online() -> c_int;
    fn sf_language_request(choice: *const c_char);
    fn sf_language_take(buffer: *mut u8, capacity: c_int) -> c_int;
    fn sf_radio_available() -> c_int;
    fn sf_radio_pick();
    fn sf_radio_picked() -> c_int;
    fn sf_radio_execute(data: *const u8, length: c_int);
    fn sf_radio_poll(buffer: *mut u8, capacity: c_int) -> c_int;
    fn sf_keyboard_declared() -> c_int;
    fn sf_wheel_delta() -> f32;
    fn sf_touch_downs(ids: *mut i32, positions: *mut f32, capacity: c_int) -> c_int;
    fn sf_safe_insets(sides: *mut f32);
    fn sf_text_available() -> c_int;
    fn sf_text_show(fields: *const c_char);
    fn sf_text_hide();
    fn sf_text_read(buffer: *mut u8, capacity: c_int) -> c_int;
    fn sf_canvas_size(size: *mut f64) -> c_int;
    fn emscripten_set_main_loop_timing(mode: c_int, value: c_int) -> c_int;
    fn emscripten_set_main_loop_arg(
        func: unsafe extern "C" fn(*mut c_void),
        arg: *mut c_void,
        fps: c_int,
        simulate_infinite_loop: bool,
    );
}

#[cfg(any(debug_assertions, feature = "profile"))]
unsafe extern "C" {
    fn sf_input_ages(ages: *mut f64, capacity: c_int) -> c_int;
}

struct WebLoop {
    app: App,
    resize: ResizeGate,
}

unsafe extern "C" fn frame_trampoline(arg: *mut c_void) {
    let web = unsafe { &mut *(arg as *mut WebLoop) };
    follow_canvas_size(web);
    web.app.frame();
}

const INITIAL_PAGE_STRING: usize = 256;
const TEXT_REPLY_CAPACITY: usize = 4096;
const INITIAL_RESUME: usize = 1 << 16;
const INITIAL_RADIO: usize = 1 << 12;

fn script_string(script: &CStr) -> String {
    let pointer = unsafe { emscripten_run_script_string(script.as_ptr()) };
    if pointer.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(pointer) }
        .to_string_lossy()
        .into_owned()
}

pub fn page_base() -> String {
    script_string(c"location.origin + location.pathname")
}

pub fn system_languages() -> Vec<String> {
    script_string(c"(navigator.languages || []).join(' ')")
        .split_whitespace()
        .map(str::to_string)
        .collect()
}

pub fn request_language(choice: &str) {
    let Ok(choice) = CString::new(choice) else {
        return;
    };
    unsafe { sf_language_request(choice.as_ptr()) };
}

pub fn take_language() -> Option<String> {
    let needed = unsafe { sf_language_take(std::ptr::null_mut(), 0) };
    let capacity = usize::try_from(needed).ok().filter(|&needed| needed > 0)?;
    let mut buffer = vec![0u8; capacity];
    let written = unsafe { sf_language_take(buffer.as_mut_ptr(), needed) };
    buffer.truncate(usize::try_from(written).unwrap_or(0).min(capacity));
    String::from_utf8(buffer).ok()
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

#[cfg(any(debug_assertions, feature = "profile"))]
pub fn input_ages() -> Vec<f64> {
    let mut ages = [0.0_f64; 8];
    let written = unsafe { sf_input_ages(ages.as_mut_ptr(), ages.len() as c_int) };
    ages[..(written.max(0) as usize).min(ages.len())].to_vec()
}

pub fn publish_pads(report: impl FnOnce() -> String) {
    if unsafe { sf_pads_wanted() } == 0 {
        return;
    }
    if let Ok(report) = CString::new(report()) {
        unsafe { sf_pads_publish(report.as_ptr()) };
    }
}

pub fn wheel_delta(_fallback: f32) -> f32 {
    unsafe { sf_wheel_delta() }
}

pub fn take_touch_downs() -> Vec<TouchPoint> {
    let mut ids = [0_i32; MAX_TOUCH_DOWNS];
    let mut positions = [0.0_f32; MAX_TOUCH_DOWNS * 2];
    let written = unsafe {
        sf_touch_downs(
            ids.as_mut_ptr(),
            positions.as_mut_ptr(),
            MAX_TOUCH_DOWNS as c_int,
        )
    };
    let (width, height) = unsafe {
        (
            raylib::ffi::GetScreenWidth() as f32,
            raylib::ffi::GetScreenHeight() as f32,
        )
    };
    ids.iter()
        .zip(positions.chunks_exact(2))
        .take(written.max(0) as usize)
        .map(|(id, share)| TouchPoint {
            id: *id,
            position: (share[0] * width, share[1] * height),
        })
        .collect()
}

pub fn safe_insets(_screen: (i32, i32)) -> Insets {
    let mut sides = [0.0_f32; 4];
    unsafe { sf_safe_insets(sides.as_mut_ptr()) };
    Insets::from_logical(sides)
}

pub fn leave() {
    unsafe {
        emscripten_run_script(
            c"(window.sandfightQuit || function () { history.back(); })()".as_ptr(),
        )
    };
}

pub fn page_hash() -> String {
    page_string(sf_location_hash)
}

#[cfg(any(debug_assertions, feature = "profile"))]
pub fn publish_scene(state: &SceneState, at: (i32, i32)) {
    let start = state.start.map_or(-1, |frame| frame as c_int);
    unsafe {
        sf_scene_publish(
            state.frame as c_int,
            at.0,
            at.1,
            start,
            c_int::from(state.done),
        )
    };
}

pub fn page_search() -> String {
    page_string(sf_location_search)
}

pub fn storage_read() -> Option<String> {
    let text = page_string(sf_storage_get);
    (!text.is_empty()).then_some(text)
}

pub fn storage_write(text: &str) -> bool {
    let Ok(text) = std::ffi::CString::new(text) else {
        return false;
    };
    unsafe { sf_storage_set(text.as_ptr()) };
    true
}

pub fn resume_wanted() -> bool {
    unsafe { sf_resume_wanted() != 0 }
}

pub fn keep_resume(bytes: &[u8]) -> bool {
    let Ok(length) = c_int::try_from(bytes.len()) else {
        return false;
    };
    unsafe { sf_resume_keep(bytes.as_ptr(), length) != 0 }
}

pub fn take_resume() -> Option<Vec<u8>> {
    let mut buffer = vec![0u8; INITIAL_RESUME];
    let mut written = unsafe { sf_resume_take(buffer.as_mut_ptr(), buffer.len() as c_int) };
    if written as usize > buffer.len() {
        buffer.resize(written as usize, 0);
        written = unsafe { sf_resume_take(buffer.as_mut_ptr(), buffer.len() as c_int) };
    }
    let length = (written.max(0) as usize).min(buffer.len());
    buffer.truncate(length);
    (!buffer.is_empty()).then_some(buffer)
}

pub fn download_profile(name: &str, bytes: &[u8]) -> bool {
    let (Ok(name), Ok(length)) = (CString::new(name), c_int::try_from(bytes.len())) else {
        return false;
    };
    unsafe { sf_profile_save(bytes.as_ptr(), length, name.as_ptr()) };
    true
}

pub fn text_fields_available() -> bool {
    unsafe { sf_text_available() != 0 }
}

pub fn show_text_fields(fields: &[NativeField]) {
    let Ok(fields) = CString::new(encode_fields(fields)) else {
        return;
    };
    unsafe { sf_text_show(fields.as_ptr()) };
}

pub fn hide_text_fields() {
    unsafe { sf_text_hide() };
}

pub fn read_text_fields() -> Option<NativeText> {
    let mut buffer = [0u8; TEXT_REPLY_CAPACITY];
    let written = unsafe { sf_text_read(buffer.as_mut_ptr(), buffer.len() as c_int) };
    let length = (written.max(0) as usize).min(buffer.len());
    decode_text(std::str::from_utf8(&buffer[..length]).ok()?)
}

pub fn take_launch_link() -> Option<String> {
    link_from_hash(&page_hash()).map(|link| link.to_sf_url())
}

pub fn initial_window_size(fallback: (i32, i32)) -> (i32, i32) {
    fallback
}

pub fn data_dir() -> Option<PathBuf> {
    None
}

pub fn hardware() -> Hardware {
    Hardware {
        gamepad: false,
        keyboard: keyboard_declared(),
    }
}

pub fn copy_text(text: &str) -> bool {
    let Ok(text) = CString::new(text) else {
        return false;
    };
    unsafe { raylib::ffi::SetClipboardText(text.as_ptr()) };
    true
}

pub fn share_base() -> Option<String> {
    Some(page_base())
}

pub fn vibration_available() -> bool {
    unsafe { sf_vibration_available() != 0 }
}

pub fn vibrate(buzz: Buzz) {
    unsafe { sf_vibrate(c_int::from(buzz.millis())) };
}

pub fn pointer_coarse() -> bool {
    unsafe { sf_pointer_coarse() != 0 }
}

pub fn online() -> bool {
    unsafe { sf_online() != 0 }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picked {
    Nothing,
    Waiting,
    Chosen,
    Abandoned,
    Refused,
}

pub fn radio_available() -> Option<bool> {
    let answer = unsafe { sf_radio_available() };
    (answer >= 0).then_some(answer > 0)
}

pub fn radio_pick() {
    unsafe { sf_radio_pick() };
}

pub fn radio_picked() -> Picked {
    match unsafe { sf_radio_picked() } {
        1 => Picked::Waiting,
        2 => Picked::Chosen,
        3 => Picked::Abandoned,
        4 => Picked::Refused,
        _ => Picked::Nothing,
    }
}

pub fn radio_execute(record: &[u8]) {
    let Ok(length) = c_int::try_from(record.len()) else {
        return;
    };
    unsafe { sf_radio_execute(record.as_ptr(), length) };
}

pub fn radio_poll() -> Option<Vec<u8>> {
    let mut buffer = vec![0u8; INITIAL_RADIO];
    let mut written = unsafe { sf_radio_poll(buffer.as_mut_ptr(), buffer.len() as c_int) };
    if written as usize > buffer.len() {
        buffer.resize(written as usize, 0);
        written = unsafe { sf_radio_poll(buffer.as_mut_ptr(), buffer.len() as c_int) };
    }
    let length = (written.max(0) as usize).min(buffer.len());
    buffer.truncate(length);
    (!buffer.is_empty()).then_some(buffer)
}

pub fn user_has_gestured() -> bool {
    unsafe { sf_user_gestured() != 0 }
}

pub fn keyboard_declared() -> bool {
    unsafe { sf_keyboard_declared() != 0 }
}

pub fn canvas_css_size() -> Option<(f64, f64)> {
    let mut size = [0.0_f64; 2];
    let known = unsafe { sf_canvas_size(size.as_mut_ptr()) };
    (known != 0).then_some((size[0], size[1]))
}

impl SizedWindow for RaylibHandle {
    fn size(&self) -> (i32, i32) {
        (self.get_screen_width(), self.get_screen_height())
    }

    fn request(&mut self, (width, height): (i32, i32)) {
        self.set_window_size(width, height);
    }
}

pub fn take_canvas_size(rl: &mut RaylibHandle) {
    if let Some(target) = canvas_css_size().and_then(|css| resize_target(css, rl.size())) {
        apply_size(rl, target);
    }
}

fn follow_canvas_size(web: &mut WebLoop) {
    let rl = &mut web.app.rl;
    if let Some(target) = web.resize.update(canvas_css_size(), rl.size()) {
        apply_size(rl, target);
    }
}

const TIMING_RAF: c_int = 1;

pub fn set_frame_divisor(divisor: i32) {
    unsafe { emscripten_set_main_loop_timing(TIMING_RAF, divisor.max(1)) };
}

pub fn start(mut app: App) {
    take_canvas_size(&mut app.rl);
    let web = Box::into_raw(Box::new(WebLoop {
        app,
        resize: ResizeGate::default(),
    }));
    unsafe { emscripten_set_main_loop_arg(frame_trampoline, web as *mut c_void, 0, false) };
    unsafe { &mut *web }.app.apply_graphics();
}

#[unsafe(no_mangle)]
extern "C" fn glfwGetProcAddress(_name: *const c_char) -> *const c_void {
    std::ptr::null()
}
