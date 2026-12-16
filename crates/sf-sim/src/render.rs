use crate::{Cell, Material, World};
use sf_core::{IRect, hash32};

const FULL_BRIGHTNESS: u32 = 255;
const ACCENT_SALT: u32 = 0xACCE;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Accent {
    pub colors: [[u8; 4]; 2],
    pub chance: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenderPalette {
    colors: [[[u8; 4]; 4]; Material::COUNT],
    accents: [Option<Accent>; Material::COUNT],
}

impl RenderPalette {
    pub fn standard() -> RenderPalette {
        RenderPalette {
            colors: Material::ALL.map(|material| material.props().colors),
            accents: [None; Material::COUNT],
        }
    }

    pub fn set_colors(&mut self, material: Material, colors: [[u8; 4]; 4]) {
        self.colors[material as usize] = colors;
    }

    pub fn set_accent(&mut self, material: Material, accent: Option<Accent>) {
        self.accents[material as usize] = accent;
    }

    pub fn colors(&self, material: Material) -> [[u8; 4]; 4] {
        self.colors[material as usize]
    }

    pub fn accent(&self, material: Material) -> Option<Accent> {
        self.accents[material as usize]
    }

    pub fn rgba(&self, cell: Cell, x: i32, y: i32) -> [u8; 4] {
        let index = cell.mat as usize;
        let accent_color = self.accents[index].and_then(|accent| {
            let hash = hash32(x as u32, y as u32, cell.mat as u32 ^ ACCENT_SALT);
            (hash & 0xff < u32::from(accent.chance))
                .then(|| accent.colors[((hash >> 8) & 1) as usize])
        });
        let [red, green, blue, alpha] =
            accent_color.unwrap_or(self.colors[index][usize::from(cell.shade & 3)]);
        dimmed_by_life(cell, [red, green, blue, alpha])
    }
}

fn dimmed_by_life(cell: Cell, [red, green, blue, alpha]: [u8; 4]) -> [u8; 4] {
    if !matches!(cell.mat, Material::Fire | Material::Smoke | Material::Steam) {
        return [red, green, blue, alpha];
    }
    let base_life = u32::from(cell.mat.props().base_life).max(1);
    let brightness = u32::from(cell.life).min(base_life) * FULL_BRIGHTNESS / base_life;
    let dim = |channel: u8| (u32::from(channel) * brightness / FULL_BRIGHTNESS) as u8;
    [dim(red), dim(green), dim(blue), alpha]
}

pub fn cell_rgba(cell: Cell) -> [u8; 4] {
    dimmed_by_life(cell, cell.mat.props().colors[usize::from(cell.shade & 3)])
}

impl World {
    pub fn take_render_dirty(&mut self) -> Vec<IRect> {
        self.chunks.take_render()
    }

    pub fn write_rgba(&self, rect: IRect, out: &mut Vec<u8>) {
        self.write_rgba_with(rect, out, &RenderPalette::standard());
    }

    pub fn write_rgba_with(&self, rect: IRect, out: &mut Vec<u8>, palette: &RenderPalette) {
        let rect = rect.intersect(&self.bounds());
        out.clear();
        out.reserve(rect.area() as usize * 4);
        for y in rect.min_y..=rect.max_y {
            for x in rect.min_x..=rect.max_x {
                out.extend_from_slice(&palette.rgba(self.get(x, y), x, y));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell_with(material: Material, shade: u8) -> Cell {
        let mut cell = Cell::spawn(material, 3, 4, 1);
        cell.shade = shade;
        cell
    }

    #[test]
    fn standard_palette_matches_the_material_colors() {
        let palette = RenderPalette::standard();
        for material in Material::ALL {
            for shade in 0..4 {
                let cell = cell_with(material, shade);
                assert_eq!(palette.rgba(cell, 5, 6), cell_rgba(cell));
            }
        }
    }

    #[test]
    fn accents_follow_the_position_hash_and_chance() {
        let accent = Accent {
            colors: [[1, 2, 3, 255], [4, 5, 6, 255]],
            chance: 64,
        };
        let mut palette = RenderPalette::standard();
        palette.set_accent(Material::Grass, Some(accent));
        let cell = cell_with(Material::Grass, 0);
        let mut accented = 0;
        for y in 0..40 {
            for x in 0..40 {
                let hash = hash32(x as u32, y as u32, Material::Grass as u32 ^ 0xACCE);
                let expected = if hash & 0xff < 64 {
                    accent.colors[((hash >> 8) & 1) as usize]
                } else {
                    cell_rgba(cell)
                };
                assert_eq!(palette.rgba(cell, x, y), expected);
                accented += usize::from(palette.rgba(cell, x, y) != cell_rgba(cell));
            }
        }
        assert!(accented > 200 && accented < 600);
        assert_eq!(
            palette.rgba(cell_with(Material::Leaves, 0), 7, 7),
            cell_rgba(cell_with(Material::Leaves, 0))
        );
    }

    #[test]
    fn colors_and_accent_read_back_what_was_set() {
        let mut palette = RenderPalette::standard();
        assert_eq!(palette.accent(Material::Grass), None);
        assert_eq!(
            palette.colors(Material::Sand),
            Material::Sand.props().colors
        );
        let accent = Accent {
            colors: [[1, 1, 1, 255], [2, 2, 2, 255]],
            chance: 9,
        };
        palette.set_accent(Material::Grass, Some(accent));
        assert_eq!(palette.accent(Material::Grass), Some(accent));
    }

    #[test]
    fn set_colors_replaces_the_shades() {
        let mut palette = RenderPalette::standard();
        let colors = [[9, 8, 7, 255]; 4];
        palette.set_colors(Material::Sand, colors);
        assert_eq!(palette.rgba(cell_with(Material::Sand, 2), 0, 0), colors[0]);
    }

    #[test]
    fn write_rgba_with_standard_matches_write_rgba() {
        let mut world = World::new(24, 16, 7);
        for x in 0..24 {
            world.set(x, 10, Cell::spawn(Material::Grass, x, 10, 7));
            world.set(x, 12, Cell::spawn(Material::Fire, x, 12, 7));
        }
        let (mut plain, mut styled) = (Vec::new(), Vec::new());
        world.write_rgba(world.bounds(), &mut plain);
        world.write_rgba_with(world.bounds(), &mut styled, &RenderPalette::standard());
        assert_eq!(plain, styled);
        assert_eq!(plain.len(), 24 * 16 * 4);
    }
}
