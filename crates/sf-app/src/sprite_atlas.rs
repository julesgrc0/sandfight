use crate::atlas::{ATLAS_KEY, FontAtlas, font_atlas};
use crate::draw_stats;
use crate::gfx::{SharedState, color};
use raylib::ffi;
use raylib::prelude::*;
use sf_assets::{Font as PixelFont, Rgba, RgbaImage};

pub const PAGE_SIZE: (i32, i32) = (2048, 512);
const MARGIN: i32 = 1;
const SHELF_STEP: i32 = 4;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct AtlasRegion {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Shelf {
    top: i32,
    height: i32,
    used: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shelves {
    size: (i32, i32),
    shelves: Vec<Shelf>,
    free_top: i32,
}

impl Shelves {
    pub fn new(size: (i32, i32), first_row: i32) -> Shelves {
        Shelves {
            size,
            shelves: Vec::new(),
            free_top: first_row,
        }
    }

    pub fn free_rows(&self) -> i32 {
        self.size.1 - self.free_top
    }

    pub fn place(&mut self, w: i32, h: i32) -> Option<AtlasRegion> {
        let (full_w, full_h) = (w + 2 * MARGIN, h + 2 * MARGIN);
        let height = (full_h + SHELF_STEP - 1) / SHELF_STEP * SHELF_STEP;
        let width = self.size.0;
        let roomy = |shelf: &Shelf| shelf.used + full_w <= width;
        let same = self
            .shelves
            .iter()
            .position(|shelf| shelf.height == height && roomy(shelf));
        let index = match same {
            Some(index) => index,
            None if full_w <= width && self.free_top + height <= self.size.1 => {
                self.shelves.push(Shelf {
                    top: self.free_top,
                    height,
                    used: 0,
                });
                self.free_top += height;
                self.shelves.len() - 1
            }
            None => self
                .shelves
                .iter()
                .position(|shelf| shelf.height > height && roomy(shelf))?,
        };
        let shelf = &mut self.shelves[index];
        let region = AtlasRegion {
            x: shelf.used + MARGIN,
            y: shelf.top + MARGIN,
            w,
            h,
        };
        shelf.used += full_w;
        Some(region)
    }
}

fn with_margin(image: &RgbaImage, pixels: &mut Vec<u8>) {
    let (w, h) = (image.width as i32, image.height as i32);
    pixels.clear();
    for y in -MARGIN..h + MARGIN {
        for x in -MARGIN..w + MARGIN {
            let shade = image.get(x.clamp(0, w - 1) as u32, y.clamp(0, h - 1) as u32);
            pixels.extend([shade.r, shade.g, shade.b, shade.a]);
        }
    }
}

#[derive(Copy, Clone, Debug)]
struct Page(ffi::Texture2D);

#[derive(Copy, Clone, Debug)]
pub struct Sprite {
    page: Page,
    area: AtlasRegion,
}

impl Sprite {
    pub fn width(&self) -> i32 {
        self.area.w
    }

    pub fn height(&self) -> i32 {
        self.area.h
    }

    pub fn draw(&self, d: &mut impl RaylibDraw, dest: Rectangle, mirrored: bool, tint: Color) {
        let whole = Rectangle::new(0.0, 0.0, self.area.w as f32, self.area.h as f32);
        self.draw_part(d, whole, dest, mirrored, tint);
    }

    pub fn draw_about(
        &self,
        d: &mut impl RaylibDraw,
        rows: i32,
        dest: Rectangle,
        (pivot, degrees): (Vector2, f32),
        mirrored: bool,
        tint: Color,
    ) {
        let width = self.area.w as f32;
        let source = Rectangle::new(
            self.area.x as f32,
            self.area.y as f32,
            if mirrored { -width } else { width },
            rows as f32,
        );
        d.draw_texture_pro(self.page, source, dest, pivot, degrees, tint);
    }

    pub fn draw_scaled(&self, d: &mut impl RaylibDraw, at: Vector2, scale: f32, tint: Color) {
        let size = (self.area.w as f32 * scale, self.area.h as f32 * scale);
        self.draw(d, Rectangle::new(at.x, at.y, size.0, size.1), false, tint);
    }

    pub fn draw_part(
        &self,
        d: &mut impl RaylibDraw,
        part: Rectangle,
        dest: Rectangle,
        mirrored: bool,
        tint: Color,
    ) {
        let source = Rectangle::new(
            self.area.x as f32 + part.x,
            self.area.y as f32 + part.y,
            if mirrored { -part.width } else { part.width },
            part.height,
        );
        d.draw_texture_pro(self.page, source, dest, Vector2::zero(), 0.0, tint);
    }
}

impl AsRef<ffi::Texture2D> for Page {
    fn as_ref(&self) -> &ffi::Texture2D {
        &self.0
    }
}

impl AsMut<ffi::Texture2D> for Page {
    fn as_mut(&mut self) -> &mut ffi::Texture2D {
        &mut self.0
    }
}

impl RaylibTexture2D for Page {}

pub struct SpriteAtlas {
    page: Page,
    shelves: Shelves,
    white: Sprite,
    pixels: Vec<u8>,
}

fn page_image(font: &FontAtlas) -> Image {
    let mut page = Image::gen_image_color(PAGE_SIZE.0, PAGE_SIZE.1, color(ATLAS_KEY));
    for y in 0..font.image.height {
        for x in 0..font.image.width {
            let shade = font.image.get(x, y);
            if shade != ATLAS_KEY {
                page.draw_pixel(x as i32, y as i32, color(shade));
            }
        }
    }
    page
}

#[allow(unsafe_code)]
fn assign_codes(font: &mut Font, chars: &[char]) {
    let raw: &ffi::Font = font.as_ref();
    assert_eq!(raw.glyphCount as usize, chars.len(), "pixel font");
    let glyphs = unsafe { std::slice::from_raw_parts_mut(raw.glyphs, chars.len()) };
    for (glyph, &ch) in glyphs.iter_mut().zip(chars) {
        glyph.value = ch as i32;
    }
}

impl SpriteAtlas {
    pub fn load(rl: &mut RaylibHandle, thread: &RaylibThread) -> (SpriteAtlas, Font) {
        let letters = font_atlas(&PixelFont::load(), PAGE_SIZE.0);
        let mut font = rl
            .load_font_from_image(thread, &page_image(&letters), color(ATLAS_KEY), 0)
            .expect("pixel font");
        assign_codes(&mut font, &letters.chars);
        font.texture()
            .set_texture_filter(thread, TextureFilter::TEXTURE_FILTER_POINT);
        let atlas = SpriteAtlas::on(Page(*font.as_ref()), letters.image.height as i32);
        (atlas, font)
    }

    fn on(page: Page, first_row: i32) -> SpriteAtlas {
        let mut shelves = Shelves::new(PAGE_SIZE, first_row);
        let area = shelves.place(1, 1).expect("room for the white pixel");
        let white = Sprite { page, area };
        let mut atlas = SpriteAtlas {
            page,
            shelves,
            white,
            pixels: Vec::new(),
        };
        atlas.upload(&white, &RgbaImage::filled(1, 1, Rgba::hex(0xffffff)));
        atlas
    }

    pub fn share_with_shapes(&self) {
        let AtlasRegion { x, y, w, h } = self.white.area;
        SharedState.set_shapes_texture(
            self.page,
            Rectangle::new(x as f32, y as f32, w as f32, h as f32),
        );
        draw_stats::set_shapes_texture(self.page.0.id);
    }

    pub fn insert(&mut self, image: &RgbaImage) -> Sprite {
        let (w, h) = (image.width as i32, image.height as i32);
        let area = self.shelves.place(w, h).expect("room in the sprite page");
        let sprite = Sprite {
            page: self.page,
            area,
        };
        self.upload(&sprite, image);
        sprite
    }

    pub fn store(&mut self, old: Option<&Sprite>, image: &RgbaImage) -> Sprite {
        let same = old.filter(|sprite| {
            (sprite.area.w, sprite.area.h) == (image.width as i32, image.height as i32)
        });
        match same {
            Some(sprite) => {
                self.upload(sprite, image);
                *sprite
            }
            None => self.insert(image),
        }
    }

    #[cfg(test)]
    pub fn without_window() -> SpriteAtlas {
        let letters = font_atlas(&PixelFont::load(), PAGE_SIZE.0);
        let page = Page(ffi::Texture2D {
            id: 0,
            width: PAGE_SIZE.0,
            height: PAGE_SIZE.1,
            mipmaps: 1,
            format: 7,
        });
        SpriteAtlas::on(page, letters.image.height as i32)
    }

    #[cfg(test)]
    pub fn shelves(&self) -> &Shelves {
        &self.shelves
    }

    fn upload(&mut self, sprite: &Sprite, image: &RgbaImage) {
        if self.page.0.id == 0 {
            return;
        }
        with_margin(image, &mut self.pixels);
        let AtlasRegion { x, y, w, h } = sprite.area;
        let area = Rectangle::new(
            (x - MARGIN) as f32,
            (y - MARGIN) as f32,
            (w + 2 * MARGIN) as f32,
            (h + 2 * MARGIN) as f32,
        );
        self.page
            .update_texture_rec(area, &self.pixels)
            .expect("sprite upload");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overlaps(a: &AtlasRegion, b: &AtlasRegion) -> bool {
        let apart = |from: i32, length: i32, other: i32, other_length: i32| {
            from + length + 2 * MARGIN <= other || other + other_length + 2 * MARGIN <= from
        };
        !apart(a.x, a.w, b.x, b.w) && !apart(a.y, a.h, b.y, b.h)
    }

    #[test]
    fn regions_stay_inside_and_never_touch() {
        let mut shelves = Shelves::new((256, 128), 9);
        let mut placed = Vec::new();
        for turn in 0..400 {
            let (w, h) = (1 + turn * 7 % 23, 1 + turn * 5 % 17);
            if let Some(region) = shelves.place(w, h) {
                assert_eq!((region.w, region.h), (w, h));
                placed.push(region);
            }
        }
        assert!(placed.len() > 80);
        for (index, region) in placed.iter().enumerate() {
            assert!(region.x >= MARGIN && region.x + region.w + MARGIN <= 256);
            assert!(region.y >= 9 + MARGIN && region.y + region.h + MARGIN <= 128);
            for other in &placed[..index] {
                assert!(!overlaps(region, other), "{region:?} {other:?}");
            }
        }
    }

    #[test]
    fn a_full_page_refuses_what_does_not_fit() {
        let mut shelves = Shelves::new((32, 32), 0);
        assert_eq!(shelves.place(31, 1), None);
        assert_eq!(shelves.place(1, 31), None);
        assert!(shelves.place(30, 30).is_some());
        assert_eq!(shelves.place(1, 1), None);
    }

    #[test]
    fn the_margin_repeats_the_edges() {
        let mut image = RgbaImage::new(2, 1);
        let (left, right) = (Rgba::hex(0x112233), Rgba::hex(0x445566));
        image.set(0, 0, left);
        image.set(1, 0, right);
        let mut pixels = Vec::new();
        with_margin(&image, &mut pixels);
        let row: Vec<u8> = [left, left, right, right]
            .iter()
            .flat_map(|shade| [shade.r, shade.g, shade.b, shade.a])
            .collect();
        assert_eq!(pixels, row.repeat(3));
    }
}
