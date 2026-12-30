use super::SpriteEditor;
use crate::sprites::usual_ticks;
use sf_assets::{MAX_FRAME_TICKS, SheetSprite};

fn usual(sprite: &SheetSprite) -> u8 {
    u8::try_from(usual_ticks(&sprite.name)).unwrap_or(MAX_FRAME_TICKS)
}

pub(super) fn durations_of(sprite: &SheetSprite) -> Vec<u8> {
    if sprite.timing.len() == sprite.frames.len() {
        sprite.timing.clone()
    } else {
        vec![usual(sprite); sprite.frames.len()]
    }
}

pub(super) fn store_durations(sprite: &mut SheetSprite, durations: Vec<u8>) {
    let usual = usual(sprite);
    sprite.timing = if durations.iter().all(|&ticks| ticks == usual) {
        Vec::new()
    } else {
        durations
    };
}

impl SpriteEditor {
    pub fn usual_ticks(&self) -> u8 {
        usual(self.sprite())
    }

    pub fn durations(&self) -> Vec<u8> {
        durations_of(self.sprite())
    }

    pub fn duration(&self, frame: usize) -> u8 {
        self.durations()
            .get(frame)
            .copied()
            .unwrap_or_else(|| self.usual_ticks())
    }

    pub fn set_duration(&mut self, frame: usize, ticks: u8) -> bool {
        let mut durations = self.durations();
        let Some(slot) = durations.get_mut(frame) else {
            return false;
        };
        *slot = ticks.clamp(1, MAX_FRAME_TICKS);
        self.change(|sprite| store_durations(sprite, durations))
    }

    pub fn set_all_durations(&mut self, ticks: u8) -> bool {
        let durations = vec![ticks.clamp(1, MAX_FRAME_TICKS); self.frame_count()];
        self.change(|sprite| store_durations(sprite, durations))
    }
}
