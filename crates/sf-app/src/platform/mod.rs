#[cfg(target_os = "android")]
#[allow(unsafe_code)]
mod android;
#[cfg(target_os = "android")]
mod android_radio;
#[cfg(any(test, target_os = "android"))]
mod android_rules;
#[cfg(not(any(target_os = "android", target_os = "ios", target_os = "emscripten")))]
#[allow(unsafe_code)]
mod desktop;
#[cfg(target_os = "ios")]
#[allow(unsafe_code)]
mod ios;
#[cfg(any(test, target_os = "ios"))]
mod ios_rules;
#[cfg(any(test, target_os = "android", target_os = "emscripten"))]
pub(crate) mod radio_bytes;
#[cfg(target_os = "emscripten")]
mod web_radio;

#[cfg(target_os = "android")]
use android as system;
#[cfg(not(any(target_os = "android", target_os = "ios", target_os = "emscripten")))]
use desktop as system;
#[cfg(target_os = "ios")]
use ios as system;

#[cfg(target_os = "emscripten")]
use crate::web as system;

pub use crate::hardware::Hardware;
pub use crate::text_bridge::{NativeField, NativeText};
pub use system::{
    copy_text, data_dir, hardware, hide_text_fields, initial_window_size, leave, pointer_coarse,
    read_text_fields, safe_insets, share_base, show_text_fields, system_languages,
    take_launch_link, take_touch_downs, text_fields_available, vibrate, vibration_available,
    wheel_delta,
};

#[cfg(target_os = "emscripten")]
pub use system::{keep_resume, resume_wanted, take_resume};

#[cfg(not(target_os = "emscripten"))]
pub fn resume_wanted() -> bool {
    false
}

#[cfg(not(target_os = "emscripten"))]
pub fn keep_resume(_bytes: &[u8]) -> bool {
    false
}

#[cfg(not(target_os = "emscripten"))]
pub fn take_resume() -> Option<Vec<u8>> {
    None
}

#[cfg(target_os = "android")]
pub use android_radio::AndroidRadio;
#[cfg(target_os = "emscripten")]
pub use web_radio::WebRadio;

#[cfg(target_os = "android")]
pub use android::{gamepad_present, take_back_press, watch_window};

#[cfg(target_os = "android")]
use android::{write_line, write_ready};

#[cfg(target_os = "ios")]
use ios::{write_line, write_ready};

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn write_line(line: &str) {
    eprintln!("{line}");
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn write_ready() {
    write_line(READY_LINE);
}

#[cfg(target_os = "ios")]
pub use ios::{
    begin_frame, launch, paste_text, set_keyboard, take_keyboard_dismissed, typing, watch_window,
};

#[cfg(not(target_os = "ios"))]
pub fn take_keyboard_dismissed() -> bool {
    false
}

#[cfg(not(target_os = "ios"))]
pub fn paste_text() -> Option<String> {
    None
}

#[cfg(not(target_os = "ios"))]
pub fn begin_frame() -> bool {
    true
}

#[cfg(not(target_os = "ios"))]
pub fn launch(run: fn()) {
    run();
}

#[cfg(not(target_os = "ios"))]
pub fn set_keyboard(_field: Option<Rect>) {}

#[cfg(not(target_os = "ios"))]
pub fn typing() -> bool {
    false
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn watch_window() {}

#[cfg(not(target_os = "android"))]
pub fn take_back_press() -> bool {
    false
}

#[cfg(not(target_os = "android"))]
pub fn gamepad_present(detected: bool) -> bool {
    detected
}

use crate::access::Nearby;
#[cfg(not(target_os = "ios"))]
use crate::layout::Rect;
use sf_net::JoinLink;
use std::sync::atomic::{AtomicBool, Ordering};

pub const CAN_QUIT: bool = !cfg!(target_os = "ios");
pub const IS_MOBILE: bool = cfg!(any(target_os = "android", target_os = "ios"));
pub const CAN_HOST_NEARBY: bool = !cfg!(target_os = "emscripten");

pub const PUBLIC_PLAY_URL: &str = match option_env!("SANDFIGHT_PLAY_URL") {
    Some(url) => url,
    None => "https://julesgrc0.github.io/sandfight/play",
};

pub const READY_LINE: &str = "sandfight:ready";
pub const LINK_LINE: &str = "sandfight:link";

#[cfg(any(
    target_os = "linux",
    target_os = "windows",
    target_os = "macos",
    target_os = "ios"
))]
pub fn nearby() -> Nearby {
    match sf_bluetooth::support() {
        sf_bluetooth::Support::Present => Nearby::Present,
        sf_bluetooth::Support::Absent => Nearby::Absent,
    }
}

#[cfg(target_os = "android")]
pub fn nearby() -> Nearby {
    if android::radio_supported() {
        Nearby::Present
    } else {
        Nearby::Absent
    }
}

#[cfg(not(any(
    target_os = "linux",
    target_os = "windows",
    target_os = "macos",
    target_os = "ios",
    target_os = "android",
    target_os = "emscripten"
)))]
pub fn nearby() -> Nearby {
    Nearby::Absent
}

#[cfg(target_os = "emscripten")]
pub fn nearby() -> Nearby {
    match crate::web::radio_available() {
        Some(true) => Nearby::Present,
        Some(false) => Nearby::Absent,
        None => Nearby::Unknown,
    }
}

pub fn report_link() {
    if IS_MOBILE {
        write_line(LINK_LINE);
    }
}

pub fn report_ready() {
    static ANNOUNCED: AtomicBool = AtomicBool::new(false);
    if first_mobile_frame(IS_MOBILE, &ANNOUNCED) {
        write_ready();
    }
}

fn first_mobile_frame(mobile: bool, announced: &AtomicBool) -> bool {
    mobile && !announced.swap(true, Ordering::Relaxed)
}

pub fn window_size(display: (i32, i32), density: f32) -> (i32, i32) {
    let density = if density.is_finite() && density > 0.0 {
        density
    } else {
        1.0
    };
    let logical = |pixels: i32| (pixels as f32 / density).round() as i32;
    let (first, second) = (logical(display.0), logical(display.1));
    (first.max(second), first.min(second))
}

pub fn invite_url(link: &JoinLink, base: Option<&str>) -> String {
    match base {
        Some(base) => link.to_web_url(base),
        None => link.to_sf_url(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_net::{JoinLink, RoomCode};

    #[test]
    fn the_logical_size_matches_the_web() {
        assert_eq!(window_size((2532, 1170), 3.0), (844, 390));
        assert_eq!(window_size((1170, 2532), 3.0), (844, 390));
        assert_eq!(window_size((2400, 1080), 2.625), (914, 411));
        assert_eq!(window_size((1280, 720), 0.0), (1280, 720));
    }

    #[test]
    fn only_the_first_frame_of_a_mobile_app_is_announced() {
        let announced = AtomicBool::new(false);
        assert!(first_mobile_frame(true, &announced));
        assert!(!first_mobile_frame(true, &announced));
        let desktop = AtomicBool::new(false);
        assert!(!first_mobile_frame(false, &desktop));
        assert!(!first_mobile_frame(false, &desktop));
        assert_eq!(READY_LINE, "sandfight:ready");
    }

    #[test]
    fn an_invitation_uses_the_public_address_when_there_is_one() {
        let link = JoinLink {
            code: RoomCode::parse("K7Q2PX").unwrap(),
            signaling: None,
        };
        assert_eq!(invite_url(&link, None), "sf://join/K7Q2PX");
        let public = invite_url(&link, Some(PUBLIC_PLAY_URL));
        assert!(public.starts_with("https://"));
        assert!(public.ends_with("/play#join=K7Q2PX"));
        assert_eq!(JoinLink::parse(&public).unwrap(), link);
    }
}
