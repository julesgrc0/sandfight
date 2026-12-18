pub mod chat_editor;
pub mod chat_view;
pub mod playground;
pub mod playground_view;
pub mod session;
pub mod shortcuts;
pub mod sound_editor;
pub mod sound_view;
pub mod source;
pub mod sprite_editor;
pub mod sprite_view;

const DEV_FLAG: &str = "--dev";

pub fn dev_enabled(debug_build: bool, arguments: &[String]) -> bool {
    if cfg!(target_os = "emscripten") {
        return false;
    }
    debug_build || arguments.iter().any(|argument| argument == DEV_FLAG)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dev_menu_needs_a_debug_build_or_the_flag() {
        let flag = vec!["--dev".to_string()];
        let other = vec!["--bench-graphics".to_string()];
        assert!(dev_enabled(true, &[]));
        assert!(dev_enabled(false, &flag));
        assert!(dev_enabled(true, &other));
        assert!(!dev_enabled(false, &[]));
        assert!(!dev_enabled(false, &other));
    }
}
