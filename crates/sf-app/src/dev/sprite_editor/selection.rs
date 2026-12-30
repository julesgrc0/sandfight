use super::{Axis, SpriteEditor};
use sf_assets::Pixel;
use sf_core::IRect;

pub(super) struct Clipboard {
    origin: (i32, i32),
    width: i32,
    pixels: Vec<Pixel>,
}

fn cells(area: IRect) -> impl Iterator<Item = (i32, i32)> {
    (area.min_y..=area.max_y).flat_map(move |y| (area.min_x..=area.max_x).map(move |x| (x, y)))
}

fn shifted(frame: &[Pixel], width: i32, area: IRect, delta: (i32, i32)) -> Vec<Pixel> {
    let height = frame.len() as i32 / width;
    let mut moved = frame.to_vec();
    for (x, y) in cells(area) {
        moved[(y * width + x) as usize] = Pixel::Clear;
    }
    for (x, y) in cells(area) {
        let pixel = frame[(y * width + x) as usize];
        let (x, y) = (x + delta.0, y + delta.1);
        if pixel != Pixel::Clear && x >= 0 && y >= 0 && x < width && y < height {
            moved[(y * width + x) as usize] = pixel;
        }
    }
    moved
}

fn mirrored(frame: &[Pixel], width: i32, area: IRect, axis: Axis) -> Vec<Pixel> {
    let mut flipped = frame.to_vec();
    for (x, y) in cells(area) {
        let (from_x, from_y) = match axis {
            Axis::Horizontal => (area.min_x + area.max_x - x, y),
            Axis::Vertical => (x, area.min_y + area.max_y - y),
        };
        flipped[(y * width + x) as usize] = frame[(from_y * width + from_x) as usize];
    }
    flipped
}

impl SpriteEditor {
    fn whole(&self) -> IRect {
        let sprite = self.sprite();
        IRect::from_pos_size(0, 0, sprite.width as i32, sprite.height as i32)
    }

    fn clipped(&self, area: IRect) -> Option<IRect> {
        let whole = self.whole();
        let clipped = IRect::new(
            area.min_x.max(whole.min_x),
            area.min_y.max(whole.min_y),
            area.max_x.min(whole.max_x),
            area.max_y.min(whole.max_y),
        );
        (!clipped.is_empty()).then_some(clipped)
    }

    pub fn selection(&self) -> Option<IRect> {
        self.selection
    }

    pub fn select(&mut self, area: IRect) {
        self.selection = self.clipped(area);
    }

    pub fn deselect(&mut self) {
        self.selection = None;
    }

    pub fn clipboard_origin(&self) -> Option<(i32, i32)> {
        self.clipboard.as_ref().map(|clipboard| clipboard.origin)
    }

    pub fn copy(&mut self) -> bool {
        let Some(area) = self.selection else {
            return false;
        };
        let width = self.sprite().width as i32;
        let frame = &self.sprite().frames[self.frame];
        self.clipboard = Some(Clipboard {
            origin: (area.min_x, area.min_y),
            width: area.width(),
            pixels: cells(area)
                .map(|(x, y)| frame[(y * width + x) as usize])
                .collect(),
        });
        true
    }

    pub fn cut(&mut self) -> bool {
        if !self.copy() {
            return false;
        }
        self.erase();
        true
    }

    pub fn erase(&mut self) -> bool {
        let Some(area) = self.selection else {
            return false;
        };
        let width = self.sprite().width as i32;
        let frame = self.frame;
        self.change(|sprite| {
            for (x, y) in cells(area) {
                sprite.frames[frame][(y * width + x) as usize] = Pixel::Clear;
            }
        })
    }

    pub fn paste(&mut self, at: (i32, i32)) -> bool {
        let Some(clipboard) = &self.clipboard else {
            return false;
        };
        let height = clipboard.pixels.len() as i32 / clipboard.width;
        let target = IRect::from_pos_size(at.0, at.1, clipboard.width, height);
        let Some(shown) = self.clipped(target) else {
            return false;
        };
        let placed: Vec<(usize, Pixel)> = cells(shown)
            .filter_map(|(x, y)| {
                let source = (y - at.1) * clipboard.width + (x - at.0);
                let pixel = clipboard.pixels[source as usize];
                let index = y * self.sprite().width as i32 + x;
                (pixel != Pixel::Clear).then_some((index as usize, pixel))
            })
            .collect();
        let frame = self.frame;
        self.change(|sprite| {
            for (index, pixel) in placed {
                sprite.frames[frame][index] = pixel;
            }
        });
        self.selection = Some(shown);
        true
    }

    pub fn nudge(&mut self, dx: i32, dy: i32) -> bool {
        let whole = self.whole();
        let area = self.selection.unwrap_or(whole);
        let delta = match self.selection {
            Some(area) => (
                dx.clamp(-area.min_x, whole.max_x - area.max_x),
                dy.clamp(-area.min_y, whole.max_y - area.max_y),
            ),
            None => (dx, dy),
        };
        if delta == (0, 0) {
            return false;
        }
        let frames = self.affected_frames(self.sprite());
        let width = self.sprite().width as i32;
        let changed = self.change(|sprite| {
            for frame in &mut sprite.frames[frames] {
                *frame = shifted(frame, width, area, delta);
            }
        });
        if self.selection.is_some() {
            self.selection = Some(IRect::new(
                area.min_x + delta.0,
                area.min_y + delta.1,
                area.max_x + delta.0,
                area.max_y + delta.1,
            ));
        }
        changed || self.selection.is_some()
    }

    pub fn drag_selection(&mut self, dx: i32, dy: i32) {
        let Some(stroke) = &self.stroke else {
            return;
        };
        let (before, selection) = (stroke.before.clone(), stroke.selection);
        self.files[self.file].sprites[self.sprite] = before;
        self.selection = selection;
        self.revision += 1;
        if selection.is_some() {
            self.nudge(dx, dy);
        }
    }

    pub fn flip(&mut self, axis: Axis) -> bool {
        let area = self.selection.unwrap_or_else(|| self.whole());
        let frames = self.affected_frames(self.sprite());
        let width = self.sprite().width as i32;
        self.change(|sprite| {
            for frame in &mut sprite.frames[frames] {
                *frame = mirrored(frame, width, area, axis);
            }
        })
    }
}
