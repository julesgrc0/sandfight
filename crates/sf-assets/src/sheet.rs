use std::collections::HashSet;
use std::ops::RangeInclusive;

use crate::image::{Mask, Rgba, RgbaImage};
use crate::palette::{Team, TeamColors, palette_color, palette_key};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Pixel {
    Clear,
    Color(Rgba),
    TeamLight,
    TeamBase,
    TeamDark,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetSprite {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub frames: Vec<Vec<Pixel>>,
    pub timing: Vec<u8>,
}

impl SheetSprite {
    pub fn render(&self, frame: usize, team: Team) -> RgbaImage {
        self.render_in(frame, team.colors())
    }

    pub fn render_in(&self, frame: usize, colors: TeamColors) -> RgbaImage {
        let pixels = &self.frames[frame % self.frames.len()];
        let mut image = RgbaImage::new(self.width, self.height);
        for (index, pixel) in pixels.iter().enumerate() {
            let color = match pixel {
                Pixel::Clear => Rgba::TRANSPARENT,
                Pixel::Color(color) => *color,
                Pixel::TeamLight => colors.light,
                Pixel::TeamBase => colors.base,
                Pixel::TeamDark => colors.dark,
            };
            image.set(index as u32 % self.width, index as u32 / self.width, color);
        }
        image
    }

    pub fn uses_team(&self) -> bool {
        self.frames
            .iter()
            .flatten()
            .any(|pixel| matches!(pixel, Pixel::TeamLight | Pixel::TeamBase | Pixel::TeamDark))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontSheet {
    pub height: u32,
    pub baseline: u32,
    pub glyphs: Vec<(char, Mask)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconSheet {
    pub size: u32,
    pub icons: Vec<(String, Mask)>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("ligne {line} : {kind}")]
pub struct SheetError {
    pub line: usize,
    pub kind: SheetErrorKind,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SheetErrorKind {
    #[error("en-tête invalide : {0}")]
    BadHeader(String),
    #[error("couleur inconnue : {0}")]
    UnknownKey(char),
    #[error("ligne de {found} pixels au lieu de {expected}")]
    RowWidth { expected: u32, found: u32 },
    #[error("lignes manquantes")]
    MissingRows,
    #[error("nom en double : {0}")]
    Duplicate(String),
    #[error("{found} durées au lieu de {expected}")]
    TimingCount { expected: u32, found: u32 },
    #[error("durée invalide : {0}")]
    TimingValue(String),
}

pub const MAX_FRAME_TICKS: u8 = 120;
const TIMING_PREFIX: &str = "timing ";

#[derive(Copy, Clone)]
struct Line<'a> {
    number: usize,
    text: &'a str,
}

struct Lines<'a> {
    lines: Vec<Line<'a>>,
    next: usize,
}

impl<'a> Lines<'a> {
    fn new(text: &'a str) -> Lines<'a> {
        let lines = text
            .split('\n')
            .enumerate()
            .map(|(index, line)| Line {
                number: index + 1,
                text: line.trim_end_matches([' ', '\r']),
            })
            .collect();
        Lines { lines, next: 0 }
    }

    fn next_header(&mut self) -> Option<Line<'a>> {
        while let Some(line) = self.lines.get(self.next).copied() {
            self.next += 1;
            if !line.text.is_empty() {
                return Some(line);
            }
        }
        None
    }

    fn timing(&mut self, frames: u32) -> Result<Vec<u8>, SheetError> {
        let Some(line) = self
            .lines
            .get(self.next)
            .copied()
            .filter(|line| line.text.starts_with(TIMING_PREFIX))
        else {
            return Ok(Vec::new());
        };
        self.next += 1;
        let fields: Vec<&str> = line.text.split_whitespace().skip(1).collect();
        let found = fields.len() as u32;
        if found != frames {
            let kind = SheetErrorKind::TimingCount {
                expected: frames,
                found,
            };
            return Err(error(line.number, kind));
        }
        fields
            .into_iter()
            .map(|field| {
                field
                    .parse::<u8>()
                    .ok()
                    .filter(|ticks| {
                        field.bytes().all(|byte| byte.is_ascii_digit())
                            && (1..=MAX_FRAME_TICKS).contains(ticks)
                    })
                    .ok_or_else(|| {
                        error(line.number, SheetErrorKind::TimingValue(field.to_string()))
                    })
            })
            .collect()
    }

    fn rows(
        &mut self,
        header: Line<'a>,
        count: u32,
        width: u32,
    ) -> Result<Vec<Line<'a>>, SheetError> {
        let mut rows = Vec::new();
        for _ in 0..count {
            let line = match self.lines.get(self.next).copied() {
                Some(line) if !line.text.is_empty() => line,
                _ => return Err(error(header.number, SheetErrorKind::MissingRows)),
            };
            let found = line.text.chars().count() as u32;
            if found != width {
                let kind = SheetErrorKind::RowWidth {
                    expected: width,
                    found,
                };
                return Err(error(line.number, kind));
            }
            self.next += 1;
            rows.push(line);
        }
        Ok(rows)
    }
}

fn error(line: usize, kind: SheetErrorKind) -> SheetError {
    SheetError { line, kind }
}

fn bad_header(line: Line) -> SheetError {
    error(
        line.number,
        SheetErrorKind::BadHeader(line.text.trim().to_string()),
    )
}

fn header_fields<'a>(
    line: Line<'a>,
    keyword: &str,
    field_count: usize,
) -> Result<Vec<&'a str>, SheetError> {
    let fields: Vec<&str> = line.text.split_whitespace().collect();
    if fields.first() == Some(&keyword) && fields.len() == field_count + 1 {
        Ok(fields[1..].to_vec())
    } else {
        Err(bad_header(line))
    }
}

fn number_in(line: Line, field: &str, range: RangeInclusive<u32>) -> Result<u32, SheetError> {
    let all_digits = field.bytes().all(|byte| byte.is_ascii_digit());
    field
        .parse()
        .ok()
        .filter(|value| all_digits && range.contains(value))
        .ok_or_else(|| bad_header(line))
}

fn name_matching(line: Line, field: &str, extra: char) -> Result<String, SheetError> {
    let valid = !field.is_empty()
        && field
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == extra);
    if valid {
        Ok(field.to_string())
    } else {
        Err(bad_header(line))
    }
}

fn claim(seen: &mut HashSet<String>, line: Line, name: &str) -> Result<(), SheetError> {
    if seen.insert(name.to_string()) {
        Ok(())
    } else {
        Err(error(
            line.number,
            SheetErrorKind::Duplicate(name.to_string()),
        ))
    }
}

fn sprite_pixel(line: Line, key: char) -> Result<Pixel, SheetError> {
    match key {
        '.' => Ok(Pixel::Clear),
        '1' => Ok(Pixel::TeamLight),
        '2' => Ok(Pixel::TeamBase),
        '3' => Ok(Pixel::TeamDark),
        _ => palette_color(key)
            .map(Pixel::Color)
            .ok_or_else(|| error(line.number, SheetErrorKind::UnknownKey(key))),
    }
}

fn mask_from_rows(rows: &[Line], width: u32, height: u32) -> Result<Mask, SheetError> {
    let mut bits = Vec::with_capacity(width as usize * height as usize);
    for row in rows {
        for cell in row.text.chars() {
            match cell {
                '#' => bits.push(true),
                '.' => bits.push(false),
                other => return Err(error(row.number, SheetErrorKind::UnknownKey(other))),
            }
        }
    }
    Ok(Mask {
        width,
        height,
        bits,
    })
}

pub fn parse_sprites(text: &str) -> Result<Vec<SheetSprite>, SheetError> {
    let mut lines = Lines::new(text);
    let mut seen = HashSet::new();
    let mut sprites = Vec::new();
    while let Some(header) = lines.next_header() {
        let fields = header_fields(header, "sprite", 4)?;
        let name = name_matching(header, fields[0], '_')?;
        let width = number_in(header, fields[1], 1..=64)?;
        let height = number_in(header, fields[2], 1..=64)?;
        let frame_count = number_in(header, fields[3], 1..=16)?;
        claim(&mut seen, header, &name)?;
        let timing = lines.timing(frame_count)?;
        let rows = lines.rows(header, height * frame_count, width)?;
        let mut frames = Vec::new();
        for frame_rows in rows.chunks(height as usize) {
            let mut pixels = Vec::new();
            for row in frame_rows {
                for key in row.text.chars() {
                    pixels.push(sprite_pixel(*row, key)?);
                }
            }
            frames.push(pixels);
        }
        sprites.push(SheetSprite {
            name,
            width,
            height,
            frames,
            timing,
        });
    }
    Ok(sprites)
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SheetWriteError {
    #[error("couleur hors palette dans {sprite} (image {frame}, pixel {x},{y})")]
    UnknownColor {
        sprite: String,
        frame: usize,
        x: u32,
        y: u32,
    },
}

fn pixel_key(pixel: Pixel) -> Option<char> {
    match pixel {
        Pixel::Clear => Some('.'),
        Pixel::TeamLight => Some('1'),
        Pixel::TeamBase => Some('2'),
        Pixel::TeamDark => Some('3'),
        Pixel::Color(color) => palette_key(color),
    }
}

pub fn write_sprites(sprites: &[SheetSprite]) -> Result<String, SheetWriteError> {
    let mut text = String::new();
    for (index, sprite) in sprites.iter().enumerate() {
        if index > 0 {
            text.push('\n');
        }
        text.push_str(&format!(
            "sprite {} {} {} {}\n",
            sprite.name,
            sprite.width,
            sprite.height,
            sprite.frames.len()
        ));
        if !sprite.timing.is_empty() {
            text.push_str("timing");
            for ticks in &sprite.timing {
                text.push_str(&format!(" {ticks}"));
            }
            text.push('\n');
        }
        for (frame, pixels) in sprite.frames.iter().enumerate() {
            for (row, line) in pixels.chunks(sprite.width as usize).enumerate() {
                for (column, pixel) in line.iter().enumerate() {
                    let key = pixel_key(*pixel).ok_or_else(|| SheetWriteError::UnknownColor {
                        sprite: sprite.name.clone(),
                        frame,
                        x: column as u32,
                        y: row as u32,
                    })?;
                    text.push(key);
                }
                text.push('\n');
            }
        }
    }
    Ok(text)
}

pub fn parse_font(text: &str) -> Result<FontSheet, SheetError> {
    let mut lines = Lines::new(text);
    let first = lines.next_header().unwrap_or(Line {
        number: 1,
        text: "",
    });
    let fields = header_fields(first, "font", 2)?;
    let height = number_in(first, fields[0], 1..=32)?;
    let baseline = number_in(first, fields[1], 1..=height)?;
    let mut seen = HashSet::new();
    let mut glyphs = Vec::new();
    while let Some(header) = lines.next_header() {
        let fields = header_fields(header, "glyph", 2)?;
        let glyph = glyph_char(header, fields[0])?;
        let width = number_in(header, fields[1], 1..=16)?;
        claim(&mut seen, header, fields[0])?;
        let rows = lines.rows(header, height, width)?;
        glyphs.push((glyph, mask_from_rows(&rows, width, height)?));
    }
    Ok(FontSheet {
        height,
        baseline,
        glyphs,
    })
}

fn glyph_char(line: Line, name: &str) -> Result<char, SheetError> {
    let mut chars = name.chars();
    match (name, chars.next(), chars.next()) {
        ("space", _, _) => Ok(' '),
        (_, Some(single), None) => Ok(single),
        _ => Err(bad_header(line)),
    }
}

pub fn parse_icons(text: &str) -> Result<IconSheet, SheetError> {
    let mut lines = Lines::new(text);
    let first = lines.next_header().unwrap_or(Line {
        number: 1,
        text: "",
    });
    let fields = header_fields(first, "icons", 1)?;
    let size = number_in(first, fields[0], 1..=64)?;
    let mut seen = HashSet::new();
    let mut icons = Vec::new();
    while let Some(header) = lines.next_header() {
        let fields = header_fields(header, "icon", 1)?;
        let name = name_matching(header, fields[0], '-')?;
        claim(&mut seen, header, &name)?;
        let rows = lines.rows(header, size, size)?;
        icons.push((name, mask_from_rows(&rows, size, size)?));
    }
    Ok(IconSheet { size, icons })
}
