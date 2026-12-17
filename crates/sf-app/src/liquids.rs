use crate::fringe::inside_grid;
use crate::look::Look;
use sf_assets::Rgba;
use sf_core::IRect;
use sf_game::{Motion, Unit};
use sf_sim::{Material, World};

const WATER_VEIL_ALPHA: u8 = 140;
const LAVA_VEIL_ALPHA: u8 = 120;
const BUOY_SWAY_SECONDS: f32 = 0.5;
const BUOY_PIXEL_COUNT: usize = 12;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Liquid {
    Water,
    Lava,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct LiquidTints {
    pub surface: Rgba,
    pub water_veil: Rgba,
    pub lava_veil: Rgba,
}

impl LiquidTints {
    pub fn of(look: Look) -> LiquidTints {
        let water = look.water();
        let [red, green, blue, _] = look.palette().colors(Material::Lava)[0];
        LiquidTints {
            surface: Rgba {
                a: 255,
                ..water.surface
            },
            water_veil: Rgba {
                a: WATER_VEIL_ALPHA,
                ..water.body
            },
            lava_veil: Rgba {
                r: red,
                g: green,
                b: blue,
                a: LAVA_VEIL_ALPHA,
            },
        }
    }

    pub fn veil(&self, liquid: Liquid) -> Rgba {
        match liquid {
            Liquid::Water => self.water_veil,
            Liquid::Lava => self.lava_veil,
        }
    }
}

pub fn liquid_rows_into(world: &World, rect: IRect, out: &mut Vec<(i32, Liquid)>) {
    out.clear();
    let rect = inside_grid(rect, world.width());
    let width = rect.width();
    for y in rect.min_y..=rect.max_y {
        let (mut water, mut lava) = (0, 0);
        for x in rect.min_x..=rect.max_x {
            match world.material(x, y) {
                Material::Water => water += 1,
                Material::Lava => lava += 1,
                _ => {}
            }
        }
        if water * 2 > width {
            out.push((y, Liquid::Water));
        } else if lava * 2 > width {
            out.push((y, Liquid::Lava));
        }
    }
}

pub fn liquid_rows(world: &World, rect: IRect) -> Vec<(i32, Liquid)> {
    let mut rows = Vec::new();
    liquid_rows_into(world, rect, &mut rows);
    rows
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct BuoyPixel {
    pub dx: i32,
    pub dy: i32,
    pub red: bool,
}

const BUOY_RING: [(i32, i32); BUOY_PIXEL_COUNT] = [
    (1, 0),
    (2, 0),
    (3, 0),
    (4, 0),
    (5, 0),
    (6, 1),
    (5, 2),
    (4, 2),
    (3, 2),
    (2, 2),
    (1, 2),
    (0, 1),
];

pub fn buoy_pixels(sway: i32) -> [BuoyPixel; BUOY_PIXEL_COUNT] {
    let mut index = 0;
    BUOY_RING.map(|(dx, dy)| {
        index += 1;
        BuoyPixel {
            dx,
            dy: dy + sway,
            red: (index - 1) / 2 % 2 == 0,
        }
    })
}

pub fn buoy_sway(seconds: f32, animated: bool) -> i32 {
    if animated {
        (seconds / BUOY_SWAY_SECONDS).max(0.0) as i32 % 2
    } else {
        0
    }
}

pub fn buoy_row(unit: &Unit, rows: &[(i32, Liquid)]) -> Option<i32> {
    if !unit.alive {
        return None;
    }
    let rect = unit.rect();
    let surface = rows
        .iter()
        .find(|(_, liquid)| *liquid == Liquid::Water)
        .map(|&(row, _)| row);
    match surface {
        Some(row) if unit.floating() || (unit.motion == Motion::Grounded && row > rect.min_y) => {
            Some(row)
        }
        None if unit.floating() => Some(waist_row(rect)),
        _ => None,
    }
}

pub fn waist_row(rect: IRect) -> i32 {
    rect.min_y + rect.height() * 2 / 3
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_core::IVec2;
    use sf_sim::Cell;

    fn wet_world() -> World {
        let mut world = World::new(30, 30, 1);
        for y in 10..30 {
            for x in 0..30 {
                world.set(x, y, Cell::spawn(Material::Water, x, y, 1));
            }
        }
        for x in 20..30 {
            world.set(x, 12, Cell::spawn(Material::Lava, x, 12, 1));
        }
        world
    }

    #[test]
    fn liquid_rows_cover_only_the_submerged_part() {
        let world = wet_world();
        let rows = liquid_rows(&world, IRect::from_pos_size(2, 4, 6, 9));
        let expected: Vec<(i32, Liquid)> = (10..=12).map(|y| (y, Liquid::Water)).collect();
        assert_eq!(rows, expected);
        assert!(liquid_rows(&world, IRect::from_pos_size(2, 0, 6, 9)).is_empty());
        let in_lava = liquid_rows(&world, IRect::from_pos_size(21, 8, 6, 5));
        assert_eq!(
            in_lava,
            vec![(10, Liquid::Water), (11, Liquid::Water), (12, Liquid::Lava)]
        );
    }

    #[test]
    fn floating_units_wear_a_buoy() {
        let mut unit = Unit::new(0, 0, IVec2 { x: 10, y: 10 }, 100);
        assert_eq!(buoy_row(&unit, &[]), None);
        unit.at_surface = true;
        assert_eq!(buoy_row(&unit, &[]), Some(waist_row(unit.rect())));
        unit.alive = false;
        assert_eq!(buoy_row(&unit, &[]), None);
        let pixels = buoy_pixels(0);
        let width = pixels.iter().map(|pixel| pixel.dx).max().unwrap() + 1;
        let height = pixels.iter().map(|pixel| pixel.dy).max().unwrap() + 1;
        assert_eq!((width, height), (7, 3));
        let pattern: Vec<bool> = pixels.iter().map(|pixel| pixel.red).collect();
        assert_eq!(pattern.iter().filter(|&&red| red).count(), 6);
        for pair in pattern.chunks(2) {
            assert_eq!(pair[0], pair[1]);
        }
        assert_ne!(pattern[0], pattern[2]);
    }

    #[test]
    fn buoy_sits_on_the_surface_line_of_a_unit_resting_in_water() {
        let mut unit = Unit::new(0, 0, IVec2 { x: 10, y: 10 }, 100);
        unit.motion = Motion::Grounded;
        unit.at_surface = false;
        let rect = unit.rect();
        let rows: Vec<(i32, Liquid)> = (rect.min_y + 3..=rect.max_y)
            .map(|row| (row, Liquid::Water))
            .collect();
        assert_eq!(buoy_row(&unit, &rows), Some(rect.min_y + 3));
        unit.at_surface = true;
        assert_eq!(buoy_row(&unit, &rows), Some(rect.min_y + 3));
        unit.at_surface = false;
        unit.motion = Motion::Airborne;
        assert_eq!(buoy_row(&unit, &rows), None);
        let lava = [(rect.max_y, Liquid::Lava)];
        unit.motion = Motion::Grounded;
        assert_eq!(buoy_row(&unit, &lava), None);
    }

    #[test]
    fn the_buoy_sways_one_pixel_every_half_second() {
        assert_eq!(buoy_sway(0.2, true), 0);
        assert_eq!(buoy_sway(0.6, true), 1);
        assert_eq!(buoy_sway(1.1, true), 0);
        assert_eq!(buoy_sway(0.6, false), 0);
        assert_eq!(buoy_pixels(1)[0].dy, buoy_pixels(0)[0].dy + 1);
    }
}
