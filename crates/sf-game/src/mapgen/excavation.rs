use super::caves::CAVERN_FLOOR_MARGIN;
use super::{BEDROCK_ROWS, Canvas, Terrain, decor};
use sf_sim::Material;

const SHELL: i32 = 3;
const EDGE_MARGIN: i32 = 8;
const SLOPE_SPAN: i32 = 5;
const MAX_SLOPE: i32 = 4;
const ROOF_ROWS: i32 = 2;

#[derive(Default)]
pub(super) struct Excavation {
    cells: Vec<(i32, i32, Material)>,
}

impl Excavation {
    pub(super) fn set(&mut self, x: i32, y: i32, material: Material) {
        self.cells.push((x, y, material));
    }

    pub(super) fn column(&mut self, x: i32, top: i32, feet: i32) {
        for y in top..=feet {
            self.set(x, y, Material::Empty);
        }
    }

    fn shell(&self) -> Option<(i32, Vec<(i32, i32)>)> {
        let left = self.cells.iter().map(|cell| cell.0).min()? - SHELL;
        let right = self.cells.iter().map(|cell| cell.0).max()? + SHELL;
        let mut spans = vec![(i32::MAX, i32::MIN); (right - left + 1) as usize];
        for &(x, y, _) in &self.cells {
            for offset in -SHELL..=SHELL {
                let span = &mut spans[(x + offset - left) as usize];
                *span = (span.0.min(y - SHELL), span.1.max(y + SHELL));
            }
        }
        Some((left, spans))
    }

    pub(super) fn fits(&self, canvas: &Canvas, terrain: &Terrain, wet: &[bool]) -> bool {
        let Some((left, spans)) = self.shell() else {
            return false;
        };
        let right = left + spans.len() as i32 - 1;
        let deepest = canvas.height() - BEDROCK_ROWS - CAVERN_FLOOR_MARGIN;
        if left < EDGE_MARGIN || right >= canvas.width() - EDGE_MARGIN {
            return false;
        }
        (left..=right).zip(&spans).all(|(x, &(top, bottom))| {
            let surface = terrain.surface_at(x);
            bottom < deepest
                && (top.max(surface)..=bottom).all(|y| {
                    canvas.index(x, y).is_some_and(|index| {
                        matches!(
                            canvas.get(x, y),
                            Material::Dirt
                                | Material::Rock
                                | Material::Empty
                                | Material::Grass
                                | Material::Sand
                                | Material::Ice
                        ) && !wet[index]
                            && !canvas.kept[index]
                            && !canvas.reserved[index]
                            && !canvas.built[index]
                    }) && !terrain
                        .chambers
                        .iter()
                        .any(|chamber| chamber.contains(x, y))
                })
        })
    }

    pub(super) fn open(&self, canvas: &mut Canvas, terrain: &Terrain) {
        let Some((left, spans)) = self.shell() else {
            return;
        };
        for (x, &(top, bottom)) in (left..).zip(&spans) {
            for y in top.max(terrain.surface_at(x))..=bottom {
                let Some(index) = canvas.index(x, y) else {
                    continue;
                };
                canvas.built[index] = true;
                if matches!(canvas.get(x, y), Material::Empty | Material::Sand) {
                    canvas.set(x, y, Material::Rock);
                }
            }
        }
        for &(x, y, material) in &self.cells {
            canvas.set(x, y, material);
        }
    }
}

pub(super) fn roofed(terrain: &Terrain, x: i32, top: i32) -> bool {
    top >= terrain.surface_at(x) + ROOF_ROWS
}

pub(super) fn is_free_mouth(
    canvas: &Canvas,
    terrain: &Terrain,
    x: i32,
    (left, right): (i32, i32),
) -> bool {
    let rise = terrain.surface_at(x + SLOPE_SPAN) - terrain.surface_at(x - SLOPE_SPAN);
    rise.abs() <= MAX_SLOPE
        && left >= EDGE_MARGIN
        && right < canvas.width() - EDGE_MARGIN
        && !terrain.is_occupied(left, right)
        && !(left..=right).any(|column| decor::is_wet_column(canvas, terrain, column))
}
