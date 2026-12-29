use crate::layout::Rect;
use sf_assets::{FONT_CHARS, Font, Rgba, RgbaImage};

pub const ATLAS_KEY: Rgba = Rgba {
    r: 255,
    g: 0,
    b: 255,
    a: 255,
};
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
    pub chars: Vec<char>,
}

fn cell_width(font: &Font, ch: char) -> i32 {
    font.advance(ch).max(font.glyph(ch).width).max(1) as i32
}

pub fn font_atlas(font: &Font, width: i32) -> FontAtlas {
    let height = font.height() as i32;
    let mut chars: Vec<char> = FONT_CHARS.chars().collect();
    chars.sort_unstable();
    let mut cells = Vec::with_capacity(chars.len());
    let (mut x, mut row) = (1, 0);
    for ch in &chars {
        let w = cell_width(font, *ch);
        if x + w + 1 > width && x > 1 {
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
    let mut image = RgbaImage::filled(width as u32, (rows * (height + 1) + 1) as u32, ATLAS_KEY);
    for (ch, cell) in chars.iter().zip(&cells) {
        for dy in 0..cell.h {
            for dx in 0..cell.w {
                image.set((cell.x + dx) as u32, (cell.y + dy) as u32, BLANK);
            }
        }
        let mask = font.glyph(*ch);
        for my in 0..mask.height.min(cell.h as u32) {
            for mx in 0..mask.width.min(cell.w as u32) {
                if mask.get(mx, my) {
                    image.set(cell.x as u32 + mx, cell.y as u32 + my, INK);
                }
            }
        }
    }
    FontAtlas {
        image,
        cells,
        chars,
    }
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
    use crate::sprite_atlas::PAGE_SIZE;

    const SCAN_LIMIT: usize = 256;

    fn index_of(atlas: &FontAtlas, ch: char) -> usize {
        atlas.chars.binary_search(&ch).expect("letter in the atlas")
    }

    #[test]
    fn atlas_has_one_cell_per_font_char_in_order() {
        let atlas = font_atlas(&Font::load(), PAGE_SIZE.0);
        assert_eq!(atlas.cells.len(), FONT_CHARS.chars().count());
        assert_eq!(atlas.chars.len(), atlas.cells.len());
        assert!(atlas.cells.len() <= SCAN_LIMIT);
        assert_eq!(atlas.chars.first(), Some(&' '));
        assert!(atlas.chars.is_sorted());
        for pair in atlas.cells.windows(2) {
            assert!((pair[0].y, pair[0].x) < (pair[1].y, pair[1].x));
        }
    }

    #[test]
    fn scan_matches_cells() {
        let atlas = font_atlas(&Font::load(), PAGE_SIZE.0);
        assert_eq!(scan_cells(&atlas.image, ATLAS_KEY), atlas.cells);
    }

    #[test]
    fn glyph_ink_is_white() {
        let font = Font::load();
        let atlas = font_atlas(&font, PAGE_SIZE.0);
        for ch in ['A', 'é'] {
            let cell = atlas.cells[index_of(&atlas, ch)];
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
        let atlas = font_atlas(&Font::load(), PAGE_SIZE.0);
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
    fn cyrillic_letters_reach_the_atlas() {
        let font = Font::load();
        let atlas = font_atlas(&font, PAGE_SIZE.0);
        for ch in ('\u{410}'..='\u{44f}').chain(['\u{401}', '\u{451}']) {
            let cell = atlas.cells[index_of(&atlas, ch)];
            let inked = (0..cell.h)
                .flat_map(|y| (0..cell.w).map(move |x| (x, y)))
                .filter(|&(x, y)| atlas.image.get((cell.x + x) as u32, (cell.y + y) as u32) == INK)
                .count();
            assert_eq!(inked, font.glyph(ch).ink_count(), "{ch}");
            assert!(inked > 0, "{ch}");
        }
    }
}
