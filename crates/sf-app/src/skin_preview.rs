use std::collections::HashMap;

use crate::ui::rgba_texture;
use raylib::prelude::*;
use sf_assets::look::Look;
use sf_assets::skin::{Skin, compose};
use sf_assets::{Catalog, SpriteId};

const MAX_CACHED: usize = 128;

pub struct SkinPreviews {
    catalog: Catalog,
    look: Option<Look>,
    cache: HashMap<[u8; 4], Vec<Texture2D>>,
}

impl SkinPreviews {
    pub fn new() -> Self {
        Self {
            catalog: Catalog::load(),
            look: None,
            cache: HashMap::new(),
        }
    }

    pub fn prepare(
        &mut self,
        rl: &mut RaylibHandle,
        thread: &RaylibThread,
        look: Option<Look>,
        skins: &[Skin],
    ) {
        if self.look != look || self.cache.len() + skins.len() > MAX_CACHED {
            self.look = look;
            self.cache.clear();
        }
        for skin in skins {
            let code = skin.to_code();
            if self.cache.contains_key(&code) {
                continue;
            }
            let frames = (0..self.catalog.sprite(SpriteId::UnitIdle).frames.len())
                .map(|frame| {
                    let image = compose(&self.catalog, SpriteId::UnitIdle, frame, skin, look);
                    rgba_texture(rl, thread, &image)
                })
                .collect();
            self.cache.insert(code, frames);
        }
    }

    pub fn frames(&self, skin: &Skin) -> Option<&[Texture2D]> {
        self.cache.get(&skin.to_code()).map(Vec::as_slice)
    }
}

impl Default for SkinPreviews {
    fn default() -> Self {
        Self::new()
    }
}
