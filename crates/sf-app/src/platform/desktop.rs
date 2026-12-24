use super::{Hardware, NativeField, NativeText};
use crate::deeplink::launch_link;
use crate::layout::Insets;
use crate::touch::TouchPoint;
use std::ffi::CString;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

static LAUNCH_LINK_TAKEN: AtomicBool = AtomicBool::new(false);

pub fn initial_window_size(fallback: (i32, i32)) -> (i32, i32) {
    fallback
}

pub fn data_dir() -> Option<PathBuf> {
    None
}

pub fn hardware() -> Hardware {
    Hardware::default()
}

pub fn pointer_coarse() -> bool {
    false
}

pub fn copy_text(text: &str) -> bool {
    let Ok(text) = CString::new(text) else {
        return false;
    };
    unsafe { raylib::ffi::SetClipboardText(text.as_ptr()) };
    true
}

pub fn share_base() -> Option<String> {
    None
}

pub fn take_launch_link() -> Option<String> {
    if LAUNCH_LINK_TAKEN.swap(true, Ordering::Relaxed) {
        return None;
    }
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    launch_link(&arguments).map(|link| link.to_sf_url())
}

pub fn text_fields_available() -> bool {
    false
}

pub fn show_text_fields(_fields: &[NativeField]) {}

pub fn hide_text_fields() {}

pub fn read_text_fields() -> Option<NativeText> {
    None
}

pub fn wheel_delta(fallback: f32) -> f32 {
    fallback
}

pub fn leave() {}

pub fn take_touch_downs() -> Vec<TouchPoint> {
    Vec::new()
}

pub fn safe_insets(_screen: (i32, i32)) -> Insets {
    Insets::default()
}
