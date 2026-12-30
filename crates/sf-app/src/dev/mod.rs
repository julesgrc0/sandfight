pub mod brain_duel;
pub mod brain_editor;
pub mod brain_input;
pub mod brain_layout;
pub mod brain_panel;
pub mod brain_text;
pub mod brain_trial;
pub mod brain_view;
pub mod chat_editor;
pub mod chat_view;
pub mod playground;
pub mod playground_view;
#[cfg(any(debug_assertions, feature = "profile"))]
pub mod room;
#[cfg(any(debug_assertions, feature = "profile"))]
pub mod room_view;
pub mod session;
pub mod shortcuts;
pub mod sound_editor;
pub mod sound_view;
pub mod source;
pub mod source_link;
pub mod sprite_editor;
pub mod sprite_view;

pub const DEV_TOOLS: bool =
    cfg!(debug_assertions) && !cfg!(target_os = "emscripten") && !crate::platform::IS_MOBILE;
