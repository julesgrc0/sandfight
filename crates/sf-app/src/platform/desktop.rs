use super::{Hardware, NativeField, NativeText};
use crate::deeplink::launch_link;
use crate::haptics::Buzz;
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

#[cfg(target_os = "macos")]
pub fn system_languages() -> Vec<String> {
    objc2_foundation::NSLocale::preferredLanguages()
        .iter()
        .map(|language| language.to_string())
        .collect()
}

#[cfg(windows)]
pub fn system_languages() -> Vec<String> {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Control Panel\International")
        .and_then(|key| key.get_value::<String, _>("LocaleName"))
        .into_iter()
        .collect()
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn system_languages() -> Vec<String> {
    environment_languages(|name| std::env::var(name).ok())
}

#[cfg(any(test, not(any(target_os = "macos", windows))))]
fn environment_languages(read: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let mut tags = Vec::new();
    for value in ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(read)
    {
        tags.extend(
            value
                .split(':')
                .filter(|tag| !tag.is_empty())
                .map(str::to_string),
        );
    }
    tags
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

pub fn vibration_available() -> bool {
    false
}

pub fn vibrate(_buzz: Buzz) {}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_reads_the_locale_variables_in_order() {
        let tags = environment_languages(|name| match name {
            "LANGUAGE" => Some("pt_BR:es".to_string()),
            "LC_ALL" => Some(String::new()),
            "LANG" => Some("fr_FR.UTF-8".to_string()),
            _ => None,
        });
        assert_eq!(tags, ["pt_BR", "es", "fr_FR.UTF-8"]);
        assert!(environment_languages(|_| None).is_empty());
    }
}
