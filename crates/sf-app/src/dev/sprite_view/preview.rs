use super::SpriteView;
use super::canvas::draw_image;
use super::layout::{PREVIEW_ZOOM, SpriteLayout, bounds, fitted};
use crate::battle_view::PLANE_FRAME_SECONDS;
use crate::dev::sprite_editor::SpriteEditor;
use crate::sprites::{ANIMATION_TICKS, animation_frame};
use crate::ui::UiResources;
use crate::widget_style::Emphasis;
use raylib::prelude::*;
use sf_assets::look::{Look, styled_with};
use sf_assets::{Catalog, Icon, RgbaImage, SpriteFile, SpriteId};

pub(super) const SPEEDS: [(f32, &str); 3] = [(0.5, "x0,5"), (1.0, "x1"), (2.0, "x2")];
pub(super) const DEFAULT_SPEED: usize = 1;
const TICKS_PER_SECOND: f32 = 60.0;
const LOOKS_FILE: &str = "looks.sfs";

pub fn preview_frame(name: &str, clock: f32, frames: usize) -> usize {
    let frames = frames.max(1);
    if name == SpriteId::PlaneCargo.name() || name == SpriteId::PlaneJet.name() {
        return (clock / PLANE_FRAME_SECONDS) as usize % frames;
    }
    animation_frame((clock * TICKS_PER_SECOND) as u64, frames)
}

pub fn animation_seconds_per_frame() -> f32 {
    ANIMATION_TICKS as f32 / TICKS_PER_SECOND
}

fn sprite_id(name: &str) -> Option<SpriteId> {
    SpriteId::ALL.into_iter().find(|id| id.name() == name)
}

fn looks_layers(files: &[SpriteFile]) -> &[sf_assets::SheetSprite] {
    files
        .iter()
        .find(|file| file.path.ends_with(LOOKS_FILE))
        .map_or(&[], |file| &file.sprites[..])
}

impl SpriteView {
    fn preview_image(&mut self, editor: &SpriteEditor, frame: usize) -> RgbaImage {
        let sprite = editor.sprite();
        let team = self.team();
        let look = self.look.map(|index| Look::ALL[index]);
        let (Some(look), Some(id)) = (look, sprite_id(&sprite.name)) else {
            return sprite.render(frame, team);
        };
        let revision = editor.revision();
        let stale = match &self.cache {
            Some((cached, _)) => *cached != revision,
            None => true,
        };
        if stale {
            self.cache = Some((revision, Catalog::from_files(editor.files())));
        }
        match &self.cache {
            Some((_, catalog)) => {
                styled_with(catalog, looks_layers(editor.files()), id, frame, team, look)
            }
            None => sprite.render(frame, team),
        }
    }

    pub(super) fn draw_preview(
        &mut self,
        d: &mut (impl RaylibDraw + RaylibScissorModeExt),
        ui: &UiResources,
        editor: &SpriteEditor,
        layout: &SpriteLayout,
        scale: i32,
        seconds: f32,
    ) {
        if self.playing {
            self.clock += seconds * SPEEDS[self.speed].0;
        }
        let count = editor.frame_count();
        let frame = if self.playing {
            preview_frame(&editor.sprite().name, self.clock, count)
        } else {
            editor.frame()
        };
        ui.draw_card(d, &layout.preview);
        let image = self.preview_image(editor, frame);
        let stage = layout.preview_stage(scale);
        let size = (image.width as i32, image.height as i32);
        let (shown, zoom) = fitted(stage, size, PREVIEW_ZOOM * scale);
        let mut clip = d.begin_scissor_mode(stage.x, stage.y, stage.w, stage.h);
        draw_image(&mut clip, &image, shown, zoom);
    }

    pub(super) fn draw_playback(
        &mut self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        layout: &SpriteLayout,
    ) {
        let icon = if self.playing {
            Icon::Pause
        } else {
            Icon::Play
        };
        if ui.press(
            d,
            bounds(&layout.play),
            ("", Some(icon)),
            Emphasis::Normal,
            true,
        ) {
            self.playing = !self.playing;
        }
        for (index, rect) in layout.speeds.iter().enumerate() {
            let emphasis = if index == self.speed {
                Emphasis::Selected
            } else {
                Emphasis::Normal
            };
            if ui.press(d, bounds(rect), (SPEEDS[index].1, None), emphasis, true) {
                self.speed = index;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_runs_at_the_game_cadence() {
        let step = animation_seconds_per_frame();
        assert_eq!(preview_frame("unit_walk", 0.0, 4), 0);
        assert_eq!(preview_frame("unit_walk", step * 1.01, 4), 1);
        assert_eq!(preview_frame("unit_walk", step * 4.01, 4), 0);
        assert_eq!(preview_frame("plane_jet", PLANE_FRAME_SECONDS * 1.01, 2), 1);
        assert_eq!(
            preview_frame("plane_cargo", PLANE_FRAME_SECONDS * 2.01, 2),
            0
        );
    }
}
