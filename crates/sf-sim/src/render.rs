use crate::{Cell, Material, World};
use sf_core::IRect;

const FULL_BRIGHTNESS: u32 = 255;

pub fn cell_rgba(cell: Cell) -> [u8; 4] {
    let props = cell.mat.props();
    let [red, green, blue, alpha] = props.colors[usize::from(cell.shade & 3)];
    if !matches!(cell.mat, Material::Fire | Material::Smoke | Material::Steam) {
        return [red, green, blue, alpha];
    }
    let base_life = u32::from(props.base_life).max(1);
    let brightness = u32::from(cell.life).min(base_life) * FULL_BRIGHTNESS / base_life;
    let dim = |channel: u8| (u32::from(channel) * brightness / FULL_BRIGHTNESS) as u8;
    [dim(red), dim(green), dim(blue), alpha]
}

impl World {
    pub fn take_render_dirty(&mut self) -> Vec<IRect> {
        self.chunks.take_render()
    }

    pub fn write_rgba(&self, rect: IRect, out: &mut Vec<u8>) {
        let rect = rect.intersect(&self.bounds());
        out.clear();
        out.reserve(rect.area() as usize * 4);
        for y in rect.min_y..=rect.max_y {
            for x in rect.min_x..=rect.max_x {
                out.extend_from_slice(&cell_rgba(self.get(x, y)));
            }
        }
    }
}
