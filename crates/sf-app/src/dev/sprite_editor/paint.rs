use super::shapes::{eighth_end, ellipse_pixels, line_pixels, rectangle_pixels, square_end};
use super::{Ink, SpriteEditor, Tool};
use sf_assets::{Pixel, SheetSprite};

impl SpriteEditor {
    fn painting_pixel(&self) -> Option<Pixel> {
        match self.tool {
            Tool::Eraser => Some(Pixel::Clear),
            _ => self.ink.pixel(),
        }
    }

    fn mirrored(&self, (x, y): (i32, i32)) -> [(i32, i32); 4] {
        let sprite = self.sprite();
        let across = sprite.width as i32 - 1 - x;
        let down = sprite.height as i32 - 1 - y;
        let (vertical, horizontal) = self.brush.symmetry.axes();
        let other_x = if vertical { across } else { x };
        let other_y = if horizontal { down } else { y };
        [(x, y), (other_x, y), (x, other_y), (other_x, other_y)]
    }

    pub fn footprint(&self, cells: &[(i32, i32)], sized: bool) -> Vec<(i32, i32)> {
        let size = if sized { i32::from(self.brush.size) } else { 1 };
        let start = -(size - 1) / 2;
        let mut covered = Vec::new();
        for &(x, y) in cells {
            for dy in start..start + size {
                for dx in start..start + size {
                    covered.extend(self.mirrored((x + dx, y + dy)));
                }
            }
        }
        covered.retain(|&(x, y)| self.index_of(x, y).is_some());
        covered.sort_unstable_by_key(|&(x, y)| (y, x));
        covered.dedup();
        covered
    }

    fn set_cells(&mut self, cells: &[(i32, i32)], pixel: Pixel) -> bool {
        let indices: Vec<usize> = cells
            .iter()
            .filter_map(|&(x, y)| self.index_of(x, y))
            .collect();
        let frame = self.frame;
        self.change(|sprite| {
            for index in indices {
                sprite.frames[frame][index] = pixel;
            }
        })
    }

    pub fn stamp(&mut self, cells: &[(i32, i32)]) -> bool {
        let Some(pixel) = self.painting_pixel() else {
            return false;
        };
        let cells = self.footprint(cells, true);
        self.set_cells(&cells, pixel)
    }

    pub fn paint(&mut self, x: i32, y: i32) -> bool {
        if self.painting_pixel().is_none() || self.index_of(x, y).is_none() {
            return false;
        }
        if self.stroke.is_none() {
            self.begin_stroke();
        }
        self.stamp(&[(x, y)])
    }

    fn shape_is_filled(&self) -> bool {
        self.tool != Tool::Line && !self.brush.outline_only
    }

    pub fn shape_cells(
        &self,
        from: (i32, i32),
        to: (i32, i32),
        constrained: bool,
    ) -> Vec<(i32, i32)> {
        let to = match (constrained, self.tool) {
            (false, _) => to,
            (true, Tool::Line) => eighth_end(from, to),
            (true, _) => square_end(from, to),
        };
        let filled = self.shape_is_filled();
        let cells = match self.tool {
            Tool::Line => line_pixels(from, to),
            Tool::Rectangle => rectangle_pixels(from, to, filled),
            Tool::Ellipse => ellipse_pixels(from, to, filled),
            _ => Vec::new(),
        };
        self.footprint(&cells, !filled)
    }

    pub fn draw_shape(&mut self, from: (i32, i32), to: (i32, i32), constrained: bool) -> bool {
        let Some(pixel) = self.painting_pixel() else {
            return false;
        };
        let cells = self.shape_cells(from, to, constrained);
        self.set_cells(&cells, pixel)
    }

    fn region(&self, seed: (i32, i32)) -> Vec<(i32, i32)> {
        let Some(target) = self.pixel_at(seed.0, seed.1) else {
            return Vec::new();
        };
        let width = self.sprite().width as usize;
        let mut seen = vec![false; self.sprite().frames[self.frame].len()];
        let mut open = vec![seed];
        let mut found = Vec::new();
        while let Some((x, y)) = open.pop() {
            if self.pixel_at(x, y) != Some(target) {
                continue;
            }
            let index = y as usize * width + x as usize;
            if std::mem::replace(&mut seen[index], true) {
                continue;
            }
            found.push((x, y));
            open.extend([(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]);
        }
        found
    }

    pub fn fill(&mut self, x: i32, y: i32) -> bool {
        let Some(pixel) = self.painting_pixel() else {
            return false;
        };
        if self.index_of(x, y).is_none() {
            return false;
        }
        let cells: Vec<(i32, i32)> = self
            .mirrored((x, y))
            .into_iter()
            .flat_map(|seed| self.region(seed))
            .collect();
        self.set_cells(&cells, pixel)
    }

    pub(super) fn affected_frames(&self, sprite: &SheetSprite) -> std::ops::Range<usize> {
        if self.all_frames {
            0..sprite.frames.len()
        } else {
            self.frame..self.frame + 1
        }
    }

    pub fn replace_ink(&mut self, from: Ink, to: Ink) -> bool {
        let (Some(from), Some(to)) = (from.pixel(), to.pixel()) else {
            return false;
        };
        let frames = self.affected_frames(self.sprite());
        self.change(|sprite| {
            for frame in &mut sprite.frames[frames] {
                for pixel in frame.iter_mut().filter(|pixel| **pixel == from) {
                    *pixel = to;
                }
            }
        })
    }
}
