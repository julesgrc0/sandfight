use std::collections::HashMap;

use crate::sprite_atlas::{Sprite, SpriteAtlas};
use sf_assets::look::Look;
use sf_assets::skin::{Skin, SkinCode, compose, compose_falling};
use sf_assets::{Catalog, SpriteId};

const MAX_CACHED: usize = 32;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Pose {
    Standing,
    Falling,
}

pub struct SkinPreviews {
    catalog: Catalog,
    look: Option<Look>,
    cache: HashMap<(SkinCode, Pose), Vec<Sprite>>,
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
        self.prepare_pose(atlas, look, skins, Pose::Standing);
    }

    pub fn prepare_pose(
        &mut self,
        atlas: &mut SpriteAtlas,
        look: Option<Look>,
        skins: &[Skin],
        pose: Pose,
    ) {
        if self.look != look || self.cache.len() + skins.len() > MAX_CACHED {
            self.look = look;
            self.spare
                .extend(self.cache.drain().map(|(_, frames)| frames));
        }
        let id = match pose {
            Pose::Standing => SpriteId::UnitIdle,
            Pose::Falling => SpriteId::UnitFall,
        };
        for skin in skins {
            let key = (skin.to_code(), pose);
            if self.cache.contains_key(&key) {
                continue;
            }
            let old = self.spare.pop().unwrap_or_default();
            let frames = (0..self.catalog.sprite(id).frames.len())
                .map(|frame| {
                    let image = match pose {
                        Pose::Standing => compose(&self.catalog, id, frame, skin, look),
                        Pose::Falling => compose_falling(&self.catalog, frame, skin, look),
                    };
                    atlas.store(old.get(frame), &image)
                })
                .collect();
            self.cache.insert(key, frames);
        }
    }

    pub fn frames(&self, skin: &Skin) -> Option<&[Sprite]> {
        self.pose_frames(skin, Pose::Standing)
    }

    pub fn pose_frames(&self, skin: &Skin, pose: Pose) -> Option<&[Sprite]> {
        self.cache.get(&(skin.to_code(), pose)).map(Vec::as_slice)
    }
}

impl Default for SkinPreviews {
    fn default() -> Self {
        Self::new()
    }
}
