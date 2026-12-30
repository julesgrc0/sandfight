use super::aids::draw_backdrop;
use super::assembly::assembled;
use super::canvas::draw_image;
use super::layout::{PREVIEW_ZOOM, SpriteLayout, fitted, preview_split};
use super::playback::{SPEEDS, finished, locate, span, start_of};
use super::{FrameContext, SpriteView};
use crate::camera::{self, Camera};
use crate::dev::sprite_editor::SpriteEditor;
use crate::ui::UiResources;
use raylib::prelude::*;
use sf_assets::look::{Look, styled_with};
use sf_assets::{Catalog, RgbaImage, SpriteFile, SpriteId};
use sf_game::GameSettings;
use sf_game::tuning::TICKS_PER_SECOND;

const LOOKS_FILE: &str = "looks.sfs";

fn sprite_id(name: &str) -> Option<SpriteId> {
    SpriteId::ALL.into_iter().find(|id| id.name() == name)
}

fn looks_layers(files: &[SpriteFile]) -> &[sf_assets::SheetSprite] {
    files
        .iter()
        .find(|file| file.path.ends_with(LOOKS_FILE))
        .map_or(&[], |file| &file.sprites[..])
}

fn game_zoom(screen: (i32, i32)) -> i32 {
    let grid = GameSettings::default().grid_size();
    let lowest = Camera::lowest_level(grid, screen, true);
    (Camera::fit_level(grid, screen).max(lowest) + 2).min(camera::MAX_ZOOM)
}

fn game_pixels(size: (i32, i32), density: i32, zoom: i32) -> (i32, i32) {
    let scaled = |length: i32| (length * zoom / density).max(1);
    (scaled(size.0), scaled(size.1))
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
        context: &FrameContext,
    ) {
        let scale = context.scale;
        if self.playing {
            self.clock += context.seconds * SPEEDS[self.speed].0;
        }
        let (frame, _) = self.playhead(editor);
        ui.draw_card(d, &layout.preview);
        let ticks = self.clock_ticks();
        let (image, density) = match assembled(editor, frame, ticks, self.team()) {
            Some(vehicle) => (vehicle, 1),
            None => {
                let density = sprite_id(&editor.sprite().name).map_or(1, SpriteId::density);
                (self.preview_image(editor, frame), density)
            }
        };
        let stage = layout.preview_stage(scale);
        let size = (image.width as i32, image.height as i32);
        let game = game_pixels(size, density, game_zoom(context.screen));
        let (large, small) = preview_split(stage, game, 2 * scale);
        let mut clip = d.begin_scissor_mode(stage.x, stage.y, stage.w, stage.h);
        draw_backdrop(&mut clip, &stage, 4 * scale, editor.aids().backdrop);
        let (shown, zoom) = fitted(large, size, PREVIEW_ZOOM * scale);
        draw_image(&mut clip, &image, shown, zoom);
        let exact = game.0 <= small.w && game.1 <= small.h;
        let (width, height) = if exact {
            game
        } else {
            let (fit, _) = fitted(small, game, 1);
            (fit.width as i32, fit.height as i32)
        };
        let shown = Rectangle::new(
            (small.x + (small.w - width) / 2) as f32,
            (small.y + (small.h - height) / 2) as f32,
            width as f32,
            height as f32,
        );
        draw_image(
            &mut clip,
            &image,
            shown,
            width as f32 / size.0.max(1) as f32,
        );
    }
}

impl SpriteView {
    fn clock_ticks(&self) -> u64 {
        (self.clock * TICKS_PER_SECOND as f32) as u64
    }

    pub(super) fn playhead(&self, editor: &SpriteEditor) -> (usize, u32) {
        if !self.playing {
            return (editor.frame(), 0);
        }
        let range = span(self.range, editor.frame_count());
        locate(&editor.durations(), range, self.mode, self.clock_ticks())
    }

    pub(super) fn playback_finished(&self, editor: &SpriteEditor) -> bool {
        let range = span(self.range, editor.frame_count());
        finished(&editor.durations(), range, self.mode, self.clock_ticks())
    }

    pub(super) fn toggle_playback(&mut self, editor: &SpriteEditor) {
        if self.playing && self.playback_finished(editor) {
            self.clock = 0.0;
        } else if self.playing {
            self.playing = false;
        } else {
            let range = span(self.range, editor.frame_count());
            let start = start_of(&editor.durations(), range, self.mode, editor.frame());
            self.clock = (start as f32 + 0.5) / TICKS_PER_SECOND as f32;
            self.playing = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_assets::parse_sprites;

    fn editor(text: &str) -> SpriteEditor {
        SpriteEditor::new(vec![SpriteFile {
            path: "data/sprites/test.sfs",
            sprites: parse_sprites(text).unwrap(),
        }])
    }

    fn shown_at(editor: &SpriteEditor, tick: u64) -> usize {
        let view = SpriteView {
            clock: (tick as f32 + 0.5) / TICKS_PER_SECOND as f32,
            ..SpriteView::default()
        };
        view.playhead(editor).0
    }

    #[test]
    fn the_game_size_follows_the_camera_and_the_density() {
        assert!((3..=camera::MAX_ZOOM).contains(&game_zoom((800, 600))));
        assert!(game_zoom((1920, 1080)) >= game_zoom((800, 600)));
        assert_eq!(game_pixels((32, 12), 1, 4), (128, 48));
        assert_eq!(game_pixels((16, 10), 2, 3), (24, 15));
    }

    #[test]
    fn preview_runs_at_the_game_cadence() {
        let walk = editor("sprite unit_walk 1 1 2\nk\nk\n");
        assert_eq!([7, 8, 16].map(|tick| shown_at(&walk, tick)), [0, 1, 0]);
        let jet = editor("sprite plane_jet 1 1 2\nk\nk\n");
        assert_eq!([5, 6, 12].map(|tick| shown_at(&jet, tick)), [0, 1, 0]);
        let timed = editor("sprite unit_walk 1 1 2\ntiming 20 4\nk\nk\n");
        assert_eq!([19, 20, 24].map(|tick| shown_at(&timed, tick)), [0, 1, 0]);
    }
}
