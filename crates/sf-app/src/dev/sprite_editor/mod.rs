mod aids;
mod history;
mod paint;
mod selection;
mod shapes;
mod timing;

pub use aids::{Aids, Backdrop, Onion, OnionLayer, Reference, Side, next_opacity, next_reach};
use history::{History, Stroke};
use selection::Clipboard;
use sf_core::IRect;
pub use shapes::line_pixels;

use sf_assets::{
    Pixel, SheetSprite, SheetWriteError, SpriteFile, palette_color, palette_key, write_sprites,
};

pub const MAX_HISTORY: usize = 64;
pub const MIN_FRAMES: usize = 1;
pub const MAX_FRAMES: usize = 16;
pub const MAX_BRUSH: u8 = 4;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Tool {
    Brush,
    Eraser,
    Fill,
    Line,
    Rectangle,
    Ellipse,
    Select,
    Picker,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Symmetry {
    #[default]
    None,
    Vertical,
    Horizontal,
    Both,
}

impl Symmetry {
    pub fn axes(self) -> (bool, bool) {
        match self {
            Symmetry::None => (false, false),
            Symmetry::Vertical => (true, false),
            Symmetry::Horizontal => (false, true),
            Symmetry::Both => (true, true),
        }
    }

    pub fn next(self) -> Symmetry {
        match self {
            Symmetry::None => Symmetry::Vertical,
            Symmetry::Vertical => Symmetry::Horizontal,
            Symmetry::Horizontal => Symmetry::Both,
            Symmetry::Both => Symmetry::None,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Brush {
    pub size: u8,
    pub symmetry: Symmetry,
    pub outline_only: bool,
}

impl Default for Brush {
    fn default() -> Brush {
        Brush {
            size: 1,
            symmetry: Symmetry::None,
            outline_only: true,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Ink {
    Clear,
    TeamLight,
    TeamBase,
    TeamDark,
    Key(char),
}

impl Ink {
    pub fn pixel(self) -> Option<Pixel> {
        match self {
            Ink::Clear => Some(Pixel::Clear),
            Ink::TeamLight => Some(Pixel::TeamLight),
            Ink::TeamBase => Some(Pixel::TeamBase),
            Ink::TeamDark => Some(Pixel::TeamDark),
            Ink::Key(key) => palette_color(key).map(Pixel::Color),
        }
    }

    pub fn of_pixel(pixel: Pixel) -> Option<Ink> {
        match pixel {
            Pixel::Clear => Some(Ink::Clear),
            Pixel::TeamLight => Some(Ink::TeamLight),
            Pixel::TeamBase => Some(Ink::TeamBase),
            Pixel::TeamDark => Some(Ink::TeamDark),
            Pixel::Color(color) => palette_key(color).map(Ink::Key),
        }
    }
}

pub struct SpriteEditor {
    files: Vec<SpriteFile>,
    baseline: Vec<Vec<SheetSprite>>,
    file: usize,
    sprite: usize,
    frame: usize,
    tool: Tool,
    ink: Ink,
    brush: Brush,
    all_frames: bool,
    selection: Option<IRect>,
    clipboard: Option<Clipboard>,
    history: History,
    stroke: Option<Stroke>,
    revision: u64,
    aids: Aids,
}

impl SpriteEditor {
    pub fn new(files: Vec<SpriteFile>) -> SpriteEditor {
        let baseline = files.iter().map(|file| file.sprites.clone()).collect();
        let file = files
            .iter()
            .position(|file| !file.sprites.is_empty())
            .unwrap_or(0);
        SpriteEditor {
            files,
            baseline,
            file,
            sprite: 0,
            frame: 0,
            tool: Tool::Brush,
            ink: Ink::Key('k'),
            brush: Brush::default(),
            all_frames: false,
            selection: None,
            clipboard: None,
            history: History::default(),
            stroke: None,
            revision: 0,
            aids: Aids::default(),
        }
    }

    pub fn files(&self) -> &[SpriteFile] {
        &self.files
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn selected(&self) -> (usize, usize) {
        (self.file, self.sprite)
    }

    pub fn sprite(&self) -> &SheetSprite {
        &self.files[self.file].sprites[self.sprite]
    }

    pub fn file_path(&self) -> &'static str {
        self.files[self.file].path
    }

    pub fn frame(&self) -> usize {
        self.frame
    }

    pub fn frame_count(&self) -> usize {
        self.sprite().frames.len()
    }

    pub fn tool(&self) -> Tool {
        self.tool
    }

    pub fn set_tool(&mut self, tool: Tool) {
        self.tool = tool;
    }

    pub fn ink(&self) -> Ink {
        self.ink
    }

    pub fn set_ink(&mut self, ink: Ink) {
        self.ink = ink;
    }

    pub fn brush(&self) -> Brush {
        self.brush
    }

    pub fn set_brush(&mut self, brush: Brush) {
        self.brush = Brush {
            size: brush.size.clamp(1, MAX_BRUSH),
            ..brush
        };
    }

    pub fn all_frames(&self) -> bool {
        self.all_frames
    }

    pub fn set_all_frames(&mut self, all_frames: bool) {
        self.all_frames = all_frames;
    }

    pub fn open(&mut self, file: usize, sprite: usize) {
        self.end_stroke();
        if self
            .files
            .get(file)
            .is_some_and(|candidate| sprite < candidate.sprites.len())
        {
            if (file, sprite) != (self.file, self.sprite) {
                self.selection = None;
            }
            self.file = file;
            self.sprite = sprite;
            self.frame = 0;
        }
    }

    pub fn set_frame(&mut self, frame: usize) {
        self.end_stroke();
        self.frame = frame.min(self.frame_count() - 1);
    }

    pub fn pixel_at(&self, x: i32, y: i32) -> Option<Pixel> {
        let index = self.index_of(x, y)?;
        Some(self.sprite().frames[self.frame][index])
    }

    fn index_of(&self, x: i32, y: i32) -> Option<usize> {
        let sprite = self.sprite();
        let inside = x >= 0 && y >= 0 && (x as u32) < sprite.width && (y as u32) < sprite.height;
        inside.then(|| y as usize * sprite.width as usize + x as usize)
    }

    pub fn pick(&mut self, x: i32, y: i32) -> bool {
        let Some(ink) = self.pixel_at(x, y).and_then(Ink::of_pixel) else {
            return false;
        };
        self.ink = ink;
        true
    }

    fn edit_frames(
        &mut self,
        edit: impl FnOnce(&mut Vec<Vec<Pixel>>, &mut Vec<u8>, usize) -> usize,
    ) {
        self.end_stroke();
        let before = self.sprite().clone();
        let current = self.frame;
        let mut durations = self.durations();
        let sprite = &mut self.files[self.file].sprites[self.sprite];
        let next = edit(&mut sprite.frames, &mut durations, current);
        timing::store_durations(sprite, durations);
        self.frame = next;
        self.push_step(before, self.selection);
        self.revision += 1;
    }

    pub fn can_add_frame(&self) -> bool {
        self.frame_count() < MAX_FRAMES
    }

    pub fn can_delete_frame(&self) -> bool {
        self.frame_count() > MIN_FRAMES
    }

    pub fn add_frame(&mut self) -> bool {
        if !self.can_add_frame() {
            return false;
        }
        let size = self.sprite().frames[0].len();
        self.edit_frames(|frames, durations, current| {
            frames.insert(current + 1, vec![Pixel::Clear; size]);
            durations.insert(current + 1, durations[current]);
            current + 1
        });
        true
    }

    pub fn duplicate_frame(&mut self) -> bool {
        if !self.can_add_frame() {
            return false;
        }
        self.edit_frames(|frames, durations, current| {
            let copy = frames[current].clone();
            frames.insert(current + 1, copy);
            durations.insert(current + 1, durations[current]);
            current + 1
        });
        true
    }

    pub fn delete_frame(&mut self) -> bool {
        if !self.can_delete_frame() {
            return false;
        }
        self.edit_frames(|frames, durations, current| {
            frames.remove(current);
            durations.remove(current);
            current.min(frames.len() - 1)
        });
        true
    }

    pub fn move_frame(&mut self, step: i32) -> bool {
        let target = self.frame as i32 + step;
        if step == 0 || target < 0 || target as usize >= self.frame_count() {
            return false;
        }
        self.edit_frames(|frames, durations, current| {
            frames.swap(current, target as usize);
            durations.swap(current, target as usize);
            target as usize
        });
        true
    }

    pub fn move_frame_to(&mut self, from: usize, to: usize) -> bool {
        if from == to || from >= self.frame_count() || to >= self.frame_count() {
            return false;
        }
        self.edit_frames(|frames, durations, _| {
            let frame = frames.remove(from);
            frames.insert(to, frame);
            let ticks = durations.remove(from);
            durations.insert(to, ticks);
            to
        });
        true
    }

    pub fn is_dirty(&self) -> bool {
        !self.dirty_files().is_empty()
    }

    pub fn dirty_files(&self) -> Vec<usize> {
        (0..self.files.len())
            .filter(|&file| self.files[file].sprites != self.baseline[file])
            .collect()
    }

    pub fn is_sprite_dirty(&self, file: usize, sprite: usize) -> bool {
        self.files[file].sprites.get(sprite) != self.baseline[file].get(sprite)
    }

    pub fn file_text(&self, file: usize) -> Result<String, SheetWriteError> {
        write_sprites(&self.files[file].sprites)
    }

    pub fn mark_saved(&mut self, file: usize) {
        self.baseline[file] = self.files[file].sprites.clone();
    }

    pub fn saved_files(&self) -> Vec<SpriteFile> {
        self.files
            .iter()
            .zip(&self.baseline)
            .map(|(file, sprites)| SpriteFile {
                path: file.path,
                sprites: sprites.clone(),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod basic_tests {
    use super::*;
    use sf_assets::{parse_sprites, sprite_files};

    fn editor() -> SpriteEditor {
        let sprites = parse_sprites("sprite dot 3 2 2\n...\n.1.\n...\n...\n").unwrap();
        SpriteEditor::new(vec![SpriteFile {
            path: "data/sprites/test.sfs",
            sprites,
        }])
    }

    fn key(letter: char) -> Pixel {
        Pixel::Color(palette_color(letter).unwrap())
    }

    #[test]
    fn painting_sets_the_pixel() {
        let mut editor = editor();
        editor.set_ink(Ink::Key('w'));
        editor.begin_stroke();
        assert!(editor.paint(2, 1));
        editor.end_stroke();
        assert_eq!(editor.pixel_at(2, 1), Some(key('w')));
        assert!(!editor.paint(9, 9));
    }

    #[test]
    fn eraser_clears_the_pixel() {
        let mut editor = editor();
        editor.set_tool(Tool::Eraser);
        editor.begin_stroke();
        assert!(editor.paint(1, 1));
        editor.end_stroke();
        assert_eq!(editor.pixel_at(1, 1), Some(Pixel::Clear));
    }

    #[test]
    fn pick_takes_the_ink_under_the_cursor() {
        let mut editor = editor();
        assert!(editor.pick(1, 1));
        assert_eq!(editor.ink(), Ink::TeamLight);
        editor.set_ink(Ink::Key('w'));
        editor.begin_stroke();
        editor.paint(0, 0);
        editor.end_stroke();
        assert!(editor.pick(0, 0));
        assert_eq!(editor.ink(), Ink::Key('w'));
        assert!(editor.pick(2, 0));
        assert_eq!(editor.ink(), Ink::Clear);
        assert!(!editor.pick(5, 5));
    }

    #[test]
    fn a_stroke_is_one_undo_step() {
        let mut editor = editor();
        editor.set_ink(Ink::TeamDark);
        editor.begin_stroke();
        editor.paint(0, 0);
        editor.paint(1, 0);
        editor.paint(2, 0);
        editor.end_stroke();
        assert_eq!(editor.history_len(), 1);
        assert!(editor.undo());
        assert_eq!(editor.pixel_at(0, 0), Some(Pixel::Clear));
        assert_eq!(editor.pixel_at(2, 0), Some(Pixel::Clear));
        assert!(!editor.can_undo());
    }

    #[test]
    fn a_stroke_that_changes_nothing_is_not_recorded() {
        let mut editor = editor();
        editor.set_ink(Ink::Clear);
        editor.begin_stroke();
        editor.paint(0, 0);
        editor.end_stroke();
        assert_eq!(editor.history_len(), 0);
        assert!(!editor.is_dirty());
    }

    #[test]
    fn undo_restores_frame_operations() {
        let mut editor = editor();
        let original = editor.sprite().clone();
        editor.add_frame();
        editor.duplicate_frame();
        editor.move_frame(-1);
        editor.delete_frame();
        assert_eq!(editor.history_len(), 4);
        while editor.undo() {}
        assert_eq!(*editor.sprite(), original);
        assert!(!editor.is_dirty());
    }

    #[test]
    fn undo_history_is_capped() {
        let mut editor = editor();
        for index in 0..MAX_HISTORY + 20 {
            editor.set_ink(Ink::TeamBase);
            editor.begin_stroke();
            editor.paint((index % 3) as i32, 0);
            editor.end_stroke();
            editor.set_ink(Ink::Clear);
            editor.begin_stroke();
            editor.paint((index % 3) as i32, 0);
            editor.end_stroke();
        }
        assert_eq!(editor.history_len(), MAX_HISTORY);
    }

    #[test]
    fn undo_follows_the_sprite_across_selections() {
        let mut files = sprite_files();
        files.truncate(2);
        let mut editor = SpriteEditor::new(files);
        editor.open(0, 0);
        editor.set_ink(Ink::Key('w'));
        editor.begin_stroke();
        editor.paint(0, 0);
        editor.end_stroke();
        let changed = editor.sprite().clone();
        editor.open(1, 0);
        assert!(editor.undo());
        assert_eq!(editor.selected(), (0, 0));
        assert_ne!(*editor.sprite(), changed);
    }

    #[test]
    fn new_frames_are_inserted_after_the_current_one() {
        let mut editor = editor();
        editor.set_ink(Ink::Key('w'));
        editor.begin_stroke();
        editor.paint(0, 0);
        editor.end_stroke();
        assert!(editor.add_frame());
        assert_eq!((editor.frame(), editor.frame_count()), (1, 3));
        assert_eq!(editor.pixel_at(0, 0), Some(Pixel::Clear));
        editor.set_frame(0);
        assert!(editor.duplicate_frame());
        assert_eq!((editor.frame(), editor.frame_count()), (1, 4));
        assert_eq!(editor.pixel_at(0, 0), Some(key('w')));
    }

    #[test]
    fn frames_stay_between_one_and_sixteen() {
        let mut editor = editor();
        while editor.add_frame() {}
        assert_eq!(editor.frame_count(), MAX_FRAMES);
        assert!(!editor.duplicate_frame());
        assert!(!editor.can_add_frame());
        while editor.delete_frame() {}
        assert_eq!(editor.frame_count(), MIN_FRAMES);
        assert!(!editor.can_delete_frame());
    }

    #[test]
    fn move_frame_swaps_with_its_neighbour() {
        let mut editor = editor();
        editor.set_ink(Ink::Key('w'));
        editor.begin_stroke();
        editor.paint(0, 0);
        editor.end_stroke();
        assert!(!editor.move_frame(-1));
        assert!(editor.move_frame(1));
        assert_eq!(editor.frame(), 1);
        assert_eq!(editor.pixel_at(0, 0), Some(key('w')));
        editor.set_frame(0);
        assert_eq!(editor.pixel_at(0, 0), Some(Pixel::Clear));
        assert!(!editor.move_frame(-1));
    }

    #[test]
    fn saving_clears_the_dirty_flag() {
        let mut editor = editor();
        assert!(!editor.is_dirty());
        editor.set_ink(Ink::Key('w'));
        editor.begin_stroke();
        editor.paint(0, 0);
        editor.end_stroke();
        assert!(editor.is_dirty());
        assert_eq!(editor.dirty_files(), vec![0]);
        assert!(editor.is_sprite_dirty(0, 0));
        editor.mark_saved(0);
        assert!(!editor.is_dirty());
        assert!(!editor.is_sprite_dirty(0, 0));
        assert_eq!(editor.saved_files()[0].sprites, editor.files()[0].sprites);
    }

    #[test]
    fn file_text_round_trips_through_parse_sprites() {
        let mut editor = editor();
        editor.set_ink(Ink::Key('w'));
        editor.begin_stroke();
        editor.paint(2, 1);
        editor.end_stroke();
        editor.add_frame();
        let text = editor.file_text(0).unwrap();
        assert_eq!(parse_sprites(&text).unwrap(), editor.files()[0].sprites);
    }
}
