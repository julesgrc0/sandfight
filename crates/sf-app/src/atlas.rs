use crate::layout::Rect;
use sf_assets::{FONT_CHARS, Font, Rgba, RgbaImage};

pub const ATLAS_KEY: Rgba = Rgba {
    r: 255,
    g: 0,
    b: 255,
    a: 255,
};
pub const FIRST_CHAR: u32 = 32;
pub const LAST_CHAR: u32 = 255;
const ATLAS_WIDTH: i32 = 512;
const BLANK: Rgba = Rgba {
    r: 0,
    g: 0,
    b: 0,
    a: 0,
};
const INK: Rgba = Rgba {
    r: 255,
    g: 255,
    b: 255,
    a: 255,
};

pub struct FontAtlas {
    pub image: RgbaImage,
    pub cells: Vec<Rect>,
}

fn cell_width(font: &Font, ch: char) -> i32 {
    if FONT_CHARS.contains(ch) {
        font.advance(ch).max(font.glyph(ch).width).max(1) as i32
    } else {
        font.advance(' ').max(1) as i32
    }
}

pub fn font_atlas(font: &Font) -> FontAtlas {
    let height = font.height() as i32;
    let chars: Vec<char> = (FIRST_CHAR..=LAST_CHAR)
        .map(|code| char::from_u32(code).unwrap_or(' '))
        .collect();
    let mut cells = Vec::with_capacity(chars.len());
    let (mut x, mut row) = (1, 0);
    for ch in &chars {
        let w = cell_width(font, *ch);
        if x + w + 1 > ATLAS_WIDTH && x > 1 {
            x = 1;
            row += 1;
        }
        cells.push(Rect {
            x,
            y: 1 + row * (height + 1),
            w,
            h: height,
        });
        x += w + 1;
    }
    let rows = row + 1;
    let mut image = RgbaImage::filled(
        ATLAS_WIDTH as u32,
        (rows * (height + 1) + 1) as u32,
        ATLAS_KEY,
    );
    for (ch, cell) in chars.iter().zip(&cells) {
        for dy in 0..cell.h {
            for dx in 0..cell.w {
                image.set((cell.x + dx) as u32, (cell.y + dy) as u32, BLANK);
            }
        }
        if FONT_CHARS.contains(*ch) {
            let mask = font.glyph(*ch);
            for my in 0..mask.height.min(cell.h as u32) {
                for mx in 0..mask.width.min(cell.w as u32) {
                    if mask.get(mx, my) {
                        image.set(cell.x as u32 + mx, cell.y as u32 + my, INK);
                    }
                }
            }
        }
    }
    FontAtlas { image, cells }
}

pub fn to_png(image: &RgbaImage) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, image.width, image.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("png header");
    writer.write_image_data(&image.pixels).expect("png data");
    writer.finish().expect("png end");
    bytes
}

pub fn scan_cells(image: &RgbaImage, key: Rgba) -> Vec<Rect> {
    let (width, height) = (image.width as i32, image.height as i32);
    let is_key = |x: i32, y: i32| image.get(x as u32, y as u32) == key;
    let start = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .find(|&(x, y)| !is_key(x, y));
    let Some((start_x, start_y)) = start else {
        return Vec::new();
    };
    let cell_height = (start_y..height)
        .take_while(|&y| !is_key(start_x, y))
        .count() as i32;
    let mut cells = Vec::new();
    let mut y = start_y;
    while y < height {
        let mut x = start_x;
        while x < width {
            if is_key(x, y) {
                x += 1;
                continue;
            }
            let run = (x..width).take_while(|&cx| !is_key(cx, y)).count() as i32;
            cells.push(Rect {
                x,
                y,
                w: run,
                h: cell_height,
            });
            x += run;
        }
        y += cell_height + 1;
    }
    cells
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index_of(ch: char) -> usize {
        (ch as u32 - FIRST_CHAR) as usize
    }

    #[test]
    fn atlas_has_224_cells_in_order() {
        let atlas = font_atlas(&Font::load());
        assert_eq!(atlas.cells.len(), 224);
        for pair in atlas.cells.windows(2) {
            assert!((pair[0].y, pair[0].x) < (pair[1].y, pair[1].x));
        }
    }

    #[test]
    fn png_round_trips() {
        let atlas = font_atlas(&Font::load());
        let bytes = to_png(&atlas.image);
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .expect("decode header");
        let mut pixels = vec![0; reader.output_buffer_size().expect("buffer size")];
        let info = reader.next_frame(&mut pixels).expect("decode frame");
        assert_eq!(
            (info.width, info.height),
            (atlas.image.width, atlas.image.height)
        );
        assert_eq!(&pixels[..info.buffer_size()], &atlas.image.pixels[..]);
    }

    #[test]
    fn scan_matches_cells() {
        let atlas = font_atlas(&Font::load());
        assert_eq!(scan_cells(&atlas.image, ATLAS_KEY), atlas.cells);
    }

    #[test]
    fn glyph_ink_is_white() {
        let font = Font::load();
        let atlas = font_atlas(&font);
        for ch in ['A', 'é'] {
            let cell = atlas.cells[index_of(ch)];
            let mask = font.glyph(ch);
            for y in 0..mask.height {
                for x in 0..mask.width {
                    let pixel = atlas.image.get(cell.x as u32 + x, cell.y as u32 + y);
                    let expected = if mask.get(x, y) { INK } else { BLANK };
                    assert_eq!(pixel, expected, "{ch} at {x},{y}");
                }
            }
        }
    }

    #[test]
    fn outside_cells_is_key() {
        let atlas = font_atlas(&Font::load());
        for y in 0..atlas.image.height as i32 {
            for x in 0..atlas.image.width as i32 {
                let inside = atlas
                    .cells
                    .iter()
                    .any(|c| x >= c.x && x < c.x + c.w && y >= c.y && y < c.y + c.h);
                let is_key = atlas.image.get(x as u32, y as u32) == ATLAS_KEY;
                assert_eq!(is_key, !inside, "{x},{y}");
            }
        }
    }

    #[test]
    fn unsupported_codepoints_are_blank() {
        let atlas = font_atlas(&Font::load());
        let cell = atlas.cells[(0xA0 - FIRST_CHAR) as usize];
        for y in 0..cell.h {
            for x in 0..cell.w {
                let pixel = atlas.image.get((cell.x + x) as u32, (cell.y + y) as u32);
                assert_eq!(pixel, BLANK);
            }
        }
    }
}
