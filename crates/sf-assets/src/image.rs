#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const TRANSPARENT: Rgba = Rgba {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };

    pub const fn opaque(r: u8, g: u8, b: u8) -> Rgba {
        Rgba { r, g, b, a: 255 }
    }

    pub const fn hex(rgb: u32) -> Rgba {
        Rgba::opaque((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
    }

    pub fn luma(self) -> u32 {
        (299 * u32::from(self.r) + 587 * u32::from(self.g) + 114 * u32::from(self.b)) / 1000
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl RgbaImage {
    pub fn new(width: u32, height: u32) -> RgbaImage {
        RgbaImage {
            width,
            height,
            pixels: vec![0; width as usize * height as usize * 4],
        }
    }

    pub fn filled(width: u32, height: u32, color: Rgba) -> RgbaImage {
        let pixel_count = width as usize * height as usize;
        RgbaImage {
            width,
            height,
            pixels: [color.r, color.g, color.b, color.a].repeat(pixel_count),
        }
    }

    fn offset(&self, x: u32, y: u32) -> usize {
        (y as usize * self.width as usize + x as usize) * 4
    }

    pub fn get(&self, x: u32, y: u32) -> Rgba {
        let i = self.offset(x, y);
        Rgba {
            r: self.pixels[i],
            g: self.pixels[i + 1],
            b: self.pixels[i + 2],
            a: self.pixels[i + 3],
        }
    }

    pub fn set(&mut self, x: u32, y: u32, color: Rgba) {
        let i = self.offset(x, y);
        self.pixels[i..i + 4].copy_from_slice(&[color.r, color.g, color.b, color.a]);
    }

    pub fn blit(&mut self, src: &RgbaImage, x: i32, y: i32) {
        for sy in 0..src.height {
            for sx in 0..src.width {
                let dx = i64::from(x) + i64::from(sx);
                let dy = i64::from(y) + i64::from(sy);
                let inside = (0..i64::from(self.width)).contains(&dx)
                    && (0..i64::from(self.height)).contains(&dy);
                if !inside {
                    continue;
                }
                let color = src.get(sx, sy);
                if color.a != 0 {
                    self.set(dx as u32, dy as u32, color);
                }
            }
        }
    }

    pub fn scaled(&self, factor: u32) -> RgbaImage {
        let mut out = RgbaImage::new(self.width * factor, self.height * factor);
        for y in 0..out.height {
            for x in 0..out.width {
                out.set(x, y, self.get(x / factor, y / factor));
            }
        }
        out
    }

    pub fn turned(&self) -> RgbaImage {
        let mut out = RgbaImage::new(self.height, self.width);
        for y in 0..self.height {
            for x in 0..self.width {
                out.set(self.height - 1 - y, x, self.get(x, y));
            }
        }
        out
    }

    pub fn mirrored(&self) -> RgbaImage {
        let mut out = RgbaImage::new(self.width, self.height);
        for y in 0..self.height {
            for x in 0..self.width {
                out.set(self.width - 1 - x, y, self.get(x, y));
            }
        }
        out
    }
}

pub fn compose_grid(items: &[RgbaImage], columns: usize, gap: u32, background: Rgba) -> RgbaImage {
    if items.is_empty() {
        return RgbaImage::filled(1, 1, background);
    }
    let columns = columns.max(1);
    let rows = items.len().div_ceil(columns);
    let cell_width = items.iter().map(|item| item.width).max().unwrap_or(0);
    let cell_height = items.iter().map(|item| item.height).max().unwrap_or(0);
    let used_columns = columns.min(items.len()) as u32;
    let width = gap + used_columns * (cell_width + gap);
    let height = gap + rows as u32 * (cell_height + gap);
    let mut grid = RgbaImage::filled(width, height, background);
    for (index, item) in items.iter().enumerate() {
        let column = (index % columns) as u32;
        let row = (index / columns) as u32;
        let x = gap + column * (cell_width + gap);
        let y = gap + row * (cell_height + gap);
        grid.blit(item, x as i32, y as i32);
    }
    grid
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mask {
    pub width: u32,
    pub height: u32,
    pub bits: Vec<bool>,
}

impl Mask {
    pub fn get(&self, x: u32, y: u32) -> bool {
        self.bits[y as usize * self.width as usize + x as usize]
    }

    pub fn ink_count(&self) -> usize {
        self.bits.iter().filter(|&&bit| bit).count()
    }

    pub fn to_image(&self, color: Rgba) -> RgbaImage {
        let mut image = RgbaImage::new(self.width, self.height);
        for y in 0..self.height {
            for x in 0..self.width {
                if self.get(x, y) {
                    image.set(x, y, color);
                }
            }
        }
        image
    }
}
