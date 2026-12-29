use std::collections::HashMap;

use crate::image::{Mask, Rgba, RgbaImage};
use crate::sheet::parse_font;

pub const FONT_CHARS: &str = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~éèêëàâäùûüîïôöçÉÈÊËÀÂÄÙÛÜÎÏÔÖÇñÑ¿¡ãÃõÕáÁíÍóÓúÚабвгдежзийклмнопрстуфхцчшщъыьэюяёАБВГДЕЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯЁ";

const FONT_FILE: &str = include_str!("../data/font.sfs");
const FALLBACK: char = '?';
const GLYPH_SPACING: u32 = 1;
const LINE_SPACING: u32 = 1;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct GlyphPlacement {
    pub ch: char,
    pub x: i32,
    pub y: i32,
}

pub struct Font {
    height: u32,
    baseline: u32,
    glyphs: HashMap<char, Mask>,
    fallback: Mask,
}

impl Font {
    pub fn load() -> Font {
        let sheet = parse_font(FONT_FILE)
            .unwrap_or_else(|error| panic!("police invalide dans data/font.sfs : {error}"));
        let glyphs: HashMap<char, Mask> = sheet.glyphs.into_iter().collect();
        let fallback = glyphs
            .get(&FALLBACK)
            .cloned()
            .unwrap_or_else(|| panic!("glyphe {FALLBACK} absent de data/font.sfs"));
        Font {
            height: sheet.height,
            baseline: sheet.baseline,
            glyphs,
            fallback,
        }
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn baseline(&self) -> u32 {
        self.baseline
    }

    pub fn line_height(&self) -> u32 {
        self.height + LINE_SPACING
    }

    pub fn glyph(&self, ch: char) -> &Mask {
        self.glyphs.get(&ch).unwrap_or(&self.fallback)
    }

    pub fn advance(&self, ch: char) -> u32 {
        self.glyph(ch).width + GLYPH_SPACING
    }

    pub fn measure(&self, text: &str) -> (u32, u32) {
        let lines: Vec<&str> = text.split('\n').collect();
        let width = lines
            .iter()
            .map(|line| self.line_width(line))
            .max()
            .unwrap_or(0);
        let height = lines.len() as u32 * self.line_height() - LINE_SPACING;
        (width, height)
    }

    pub fn layout(&self, text: &str) -> Vec<GlyphPlacement> {
        let mut placements = Vec::new();
        for (line_index, line) in text.split('\n').enumerate() {
            let y = (line_index as u32 * self.line_height()) as i32;
            let mut x = 0;
            for ch in drawn_chars(line) {
                placements.push(GlyphPlacement { ch, x, y });
                x += self.advance(ch) as i32;
            }
        }
        placements
    }

    pub fn render(&self, text: &str, color: Rgba) -> RgbaImage {
        let (width, height) = self.measure(text);
        let mut image = RgbaImage::new(width, height);
        for placement in self.layout(text) {
            let glyph = self.glyph(placement.ch).to_image(color);
            image.blit(&glyph, placement.x, placement.y);
        }
        image
    }

    fn line_width(&self, line: &str) -> u32 {
        drawn_chars(line)
            .map(|ch| self.advance(ch))
            .sum::<u32>()
            .saturating_sub(GLYPH_SPACING)
    }
}

fn drawn_chars(line: &str) -> impl Iterator<Item = char> {
    line.chars().filter(|&ch| ch != '\r')
}
