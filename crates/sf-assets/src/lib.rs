mod audio;
mod catalog;
mod font;
mod icons;
mod image;
pub mod look;
mod palette;
mod sheet;
pub mod skin;

pub use audio::{SAMPLE_RATE, Sfx, SynthParams, Wave, encode_wav, render};
pub use catalog::{Catalog, SpriteFile, SpriteId, sprite_files};
pub use font::{FONT_CHARS, Font, GlyphPlacement};
pub use icons::{Icon, IconSet};
pub use image::{Mask, Rgba, RgbaImage, compose_grid};
pub use palette::{PALETTE, Team, TeamColors, palette_color, palette_key};
pub use sheet::{
    FontSheet, IconSheet, Pixel, SheetError, SheetErrorKind, SheetSprite, SheetWriteError,
    parse_font, parse_icons, parse_sprites, write_sprites,
};

pub const SOURCE_DIR: &str = env!("CARGO_MANIFEST_DIR");
