use sf_assets::{Catalog, SpriteFile, sprite_files};

#[derive(Default)]
pub struct SpriteSource {
    saved: Option<Vec<SpriteFile>>,
}

impl SpriteSource {
    pub fn new() -> SpriteSource {
        SpriteSource::default()
    }

    pub fn files(&self) -> Vec<SpriteFile> {
        self.saved.clone().unwrap_or_else(sprite_files)
    }

    pub fn catalog(&self) -> Catalog {
        match &self.saved {
            Some(files) => Catalog::from_files(files),
            None => Catalog::load(),
        }
    }

    pub fn record(&mut self, files: Vec<SpriteFile>) {
        self.saved = Some(files);
    }

    pub fn has_saved(&self) -> bool {
        self.saved.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_assets::{Pixel, SpriteId};

    #[test]
    fn the_catalog_follows_saved_sprite_files() {
        let mut source = SpriteSource::new();
        let loaded = Catalog::load();
        let before = source.catalog();
        assert!(!source.has_saved());
        for id in SpriteId::ALL {
            assert_eq!(before.sprite(id), loaded.sprite(id));
        }
        let mut files = source.files();
        let sprite = files
            .iter_mut()
            .flat_map(|file| file.sprites.iter_mut())
            .find(|sprite| sprite.name == SpriteId::Spark.name())
            .unwrap();
        let original = sprite.frames[0][0];
        let changed = if original == Pixel::TeamBase {
            Pixel::TeamDark
        } else {
            Pixel::TeamBase
        };
        sprite.frames[0][0] = changed;
        source.record(files);
        assert!(source.has_saved());
        assert_eq!(
            source.catalog().sprite(SpriteId::Spark).frames[0][0],
            changed
        );
        assert_eq!(source.files().len(), loaded_file_count());
    }

    fn loaded_file_count() -> usize {
        sprite_files().len()
    }
}
