use std::path::{Path, PathBuf};

mod audio;
mod catalog;
mod chat;
mod font;
mod icons;
mod image;
pub mod look;
mod palette;
mod sheet;
pub mod skin;

pub use audio::{
    PARAM_FIELDS, ParamField, SAMPLE_RATE, Sfx, SoundFileError, SynthParams, Wave, duration_s,
    encode_wav, envelope_track, frequency_track, parse_sounds, render, write_sounds,
};
pub use catalog::{Catalog, SpriteFile, SpriteId, sprite_files};
pub use chat::{
    CHAT_FILE, ChatData, ChatError, ChatErrorKind, ChatLine, EMOTE_NAMES, MAX_COOLDOWN,
    MAX_ID_CHARS, MAX_LINES_PER_POOL, MAX_QUICK_MESSAGES, MAX_TEXT_CHARS, MAX_WEIGHT, POOL_NAMES,
    Pool, QuickEntry, chat_data, parse_chat, valid_id, valid_text, write_chat,
};
pub use font::{FONT_CHARS, Font, GlyphPlacement};
pub use icons::{Icon, IconSet};
pub use image::{Mask, Rgba, RgbaImage, compose_grid};
pub use palette::{NEUTRAL_TEAM, PALETTE, Team, TeamColors, palette_color, palette_key};
pub use sheet::{
    FontSheet, IconSheet, Pixel, SheetError, SheetErrorKind, SheetSprite, SheetWriteError,
    parse_font, parse_icons, parse_sprites, write_sprites,
};

pub const SOUNDS_FILE: &str = "data/sounds.sfx";
pub const TIME_SHADER: &str = include_str!("../data/shaders/time.fs");

pub fn source_dir() -> PathBuf {
    let start = std::env::var_os("CARGO_MANIFEST_DIR")
        .map(PathBuf::from)
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_default();
    let inside = |folder: &Path| folder.join("crates").join("sf-assets");
    start
        .ancestors()
        .map(inside)
        .find(|folder| folder.join("Cargo.toml").is_file())
        .unwrap_or_else(|| inside(&start))
}
