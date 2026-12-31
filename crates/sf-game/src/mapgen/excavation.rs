use super::caves::CAVERN_FLOOR_MARGIN;
use super::{BEDROCK_ROWS, Canvas, Terrain, decor};
use sf_sim::Material;
use std::cell::OnceCell;

const SHELL: i32 = 3;
const EDGE_MARGIN: i32 = 8;
const SLOPE_SPAN: i32 = 5;
const MAX_SLOPE: i32 = 4;
const ROOF_ROWS: i32 = 2;

pub(super) struct Ground<'a> {
    canvas: &'a Canvas,
    terrain: &'a Terrain,
    wet: &'a [bool],
    columns: Vec<OnceCell<Vec<u16>>>,
}

impl<'a> Ground<'a> {
    pub(super) fn new(canvas: &'a Canvas, terrain: &'a Terrain, wet: &'a [bool]) -> Ground<'a> {
        Ground {
            canvas,
            terrain,
            wet,
            columns: (0..canvas.width()).map(|_| OnceCell::new()).collect(),
        }
    }

    fn diggable(&self, x: i32, y: i32) -> bool {
        self.canvas.index(x, y).is_some_and(|index| {
            matches!(
                self.canvas.get(x, y),
                Material::Dirt
                    | Material::Rock
                    | Material::Empty
                    | Material::Grass
                    | Material::Sand
                    | Material::Ice
            ) && !self.wet[index]
                && !self.canvas.kept[index]
                && !self.canvas.reserved[index]
                && !self.canvas.built[index]
        }) && !self
            .terrain
            .chambers
            .iter()
            .any(|chamber| chamber.contains(x, y))
    }

    pub(super) fn is_clear(&self, x: i32, top: i32, bottom: i32) -> bool {
        if top > bottom {
            return true;
        }
        if x < 0 || x >= self.canvas.width() || bottom >= self.canvas.height() {
            return false;
        }
        let blocked = self.columns[x as usize].get_or_init(|| {
            let mut count = 0;
            let mut counts = vec![0];
            for y in 0..self.canvas.height() {
                count += u16::from(!self.diggable(x, y));
                counts.push(count);
            }
            counts
        });
        blocked[bottom as usize + 1] == blocked[top as usize]
    }
}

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
        let first = self.cells.iter().map(|cell| cell.0).min()?;
        let last = self.cells.iter().map(|cell| cell.0).max()?;
        let mut columns = vec![(i32::MAX, i32::MIN); (last - first + 1) as usize];
        for &(x, y, _) in &self.cells {
            let column = &mut columns[(x - first) as usize];
            *column = (column.0.min(y), column.1.max(y));
        }
        let spans = (-SHELL..columns.len() as i32 + SHELL)
            .map(|offset| {
                let from = (offset - SHELL).max(0) as usize;
                let to = (offset + SHELL + 1).min(columns.len() as i32) as usize;
                let (top, bottom) = columns[from..to]
                    .iter()
                    .fold((i32::MAX, i32::MIN), |span, column| {
                        (span.0.min(column.0), span.1.max(column.1))
                    });
                (top - SHELL, bottom + SHELL)
            })
            .collect();
        Some((first - SHELL, spans))
    }

    pub(super) fn fits(&self, ground: &Ground) -> bool {
        let Some((left, spans)) = self.shell() else {
            return false;
        };
        let right = left + spans.len() as i32 - 1;
        let deepest = ground.canvas.height() - BEDROCK_ROWS - CAVERN_FLOOR_MARGIN;
        if left < EDGE_MARGIN
            || right >= ground.canvas.width() - EDGE_MARGIN
            || ground.terrain.crosses_strait(left, right)
        {
            return false;
        }
        (left..=right).zip(&spans).all(|(x, &(top, bottom))| {
            bottom < deepest && ground.is_clear(x, top.max(ground.terrain.surface_at(x)), bottom)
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
        && terrain.span_surface(left, right).0 >= terrain.ceiling
        && left >= EDGE_MARGIN
        && right < canvas.width() - EDGE_MARGIN
        && !terrain.is_occupied(left, right)
        && !(left..=right).any(|column| decor::is_wet_column(canvas, terrain, column))
}
