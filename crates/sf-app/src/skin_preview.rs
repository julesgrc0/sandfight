use std::collections::HashMap;

use crate::sprite_atlas::{Sprite, SpriteAtlas};
use sf_assets::look::Look;
use sf_assets::skin::{Skin, compose};
use sf_assets::{Catalog, SpriteId};

const MAX_CACHED: usize = 32;

pub struct SkinPreviews {
    catalog: Catalog,
    look: Option<Look>,
    cache: HashMap<[u8; 4], Vec<Sprite>>,
    spare: Vec<Vec<Sprite>>,
}

impl SkinPreviews {
    pub fn new() -> Self {
        Self {
            catalog: Catalog::load(),
            look: None,
            cache: HashMap::new(),
            spare: Vec::new(),
        }
    }

    pub fn prepare(&mut self, atlas: &mut SpriteAtlas, look: Option<Look>, skins: &[Skin]) {
        if self.look != look || self.cache.len() + skins.len() > MAX_CACHED {
            self.look = look;
            self.spare
                .extend(self.cache.drain().map(|(_, frames)| frames));
        }
        for skin in skins {
            let code = skin.to_code();
            if self.cache.contains_key(&code) {
                continue;
            }
            let old = self.spare.pop().unwrap_or_default();
            let frames = (0..self.catalog.sprite(SpriteId::UnitIdle).frames.len())
                .map(|frame| {
                    let image = compose(&self.catalog, SpriteId::UnitIdle, frame, skin, look);
                    atlas.store(old.get(frame), &image)
                })
                .collect();
            self.cache.insert(code, frames);
        }
    }

    pub fn frames(&self, skin: &Skin) -> Option<&[Sprite]> {
        self.cache.get(&skin.to_code()).map(Vec::as_slice)
    }
}

impl Default for SkinPreviews {
    fn default() -> Self {
        Self::new()
    }
}
