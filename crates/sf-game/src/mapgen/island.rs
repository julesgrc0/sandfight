use super::noise::{self, ONE};
use super::{BEDROCK_ROWS, Biome, Canvas, Terrain, strait};
use sf_core::hash32;
use sf_sim::{Material, MaterialKind};

const SEA_PERCENT: i32 = 80;
const SEABED_PERCENT: i32 = 92;
const SEABED_WAVE: i32 = 2;
const SEABED_PERIOD: i64 = 40;
const OPEN_SEA_BASE: i32 = 6;
const OPEN_SEA_SPREAD: u32 = 4;
const COAST_PERCENT: i32 = 12;
const NARROW_COAST_PERCENT: i32 = 5;
pub(crate) const COAST_MAX_STEP: i32 = 3;
const SHORE_SALT: u32 = 0x5E;
const SHORE_BAND: i32 = 3;
const BEACH_ROWS: i32 = 3;
const REPOSE_SLOPE: i32 = 1;
const LOOSE_SKIN_ROWS: i32 = 6;
const SEA_ICE_ROWS: i32 = 2;
const SEA_BED_STEP: i32 = 1;

pub fn sea_level(height: i32) -> i32 {
    height * SEA_PERCENT / 100
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Shore {
    Wide,
    Narrow,
}

fn open_sea_columns(width: i32, seed: u32, side: u32, shore: Shore) -> i32 {
    match shore {
        Shore::Wide => {
            let spread = (hash32(seed, side, SHORE_SALT) % OPEN_SEA_SPREAD) as i32;
            width * (OPEN_SEA_BASE + spread) / 100
        }
        Shore::Narrow => 0,
    }
}

fn coast_columns(width: i32, shore: Shore) -> i32 {
    let percent = match shore {
        Shore::Wide => COAST_PERCENT,
        Shore::Narrow => NARROW_COAST_PERCENT,
    };
    width * percent / 100
}

pub(crate) fn inland_span(width: i32, seed: u32, shore: Shore) -> (i32, i32) {
    let coast = coast_columns(width, shore);
    (
        open_sea_columns(width, seed, 0, shore) + coast,
        width - 1 - open_sea_columns(width, seed, 1, shore) - coast,
    )
}

fn inland_weight(x: i32, width: i32, seed: u32, shore: Shore) -> i32 {
    let from_left = x - open_sea_columns(width, seed, 0, shore);
    let from_right = width - 1 - x - open_sea_columns(width, seed, 1, shore);
    let nearest = from_left.min(from_right);
    let coast = coast_columns(width, shore);
    if nearest <= 0 {
        0
    } else if nearest >= coast {
        ONE
    } else {
        (i64::from(nearest) * i64::from(ONE) / i64::from(coast)) as i32
    }
}

fn seabed(x: i32, height: i32, seed: u32) -> i32 {
    let position = (i64::from(x) * i64::from(ONE) / SEABED_PERIOD) as i32;
    height * SEABED_PERCENT / 100 + noise::noise1(seed, position) * SEABED_WAVE / ONE
}

fn blend(from: i32, to: i32, weight: i32) -> i32 {
    from + ((i64::from(to - from) * i64::from(weight)) >> 16) as i32
}

pub(crate) fn is_inland(terrain: &Terrain, x: i32) -> bool {
    x >= terrain.inland.0 && x <= terrain.inland.1 && !terrain.crosses_strait(x, x)
}

pub(crate) fn shape(terrain: &mut Terrain, seed: u32, height: i32, shore: Shore) {
    let width = terrain.surface.len() as i32;
    for x in 0..width {
        let weight = terrain
            .strait
            .map_or(ONE, |channel| strait::weight(x, width, channel))
            .min(inland_weight(x, width, seed, shore));
        if weight < ONE {
            let relief = terrain.surface[x as usize];
            terrain.surface[x as usize] = blend(seabed(x, height, seed), relief, weight);
        }
    }
    if shore == Shore::Wide {
        walkable_coast(terrain);
    }
    mark_shore(terrain, height);
}

fn walkable_coast(terrain: &mut Terrain) {
    let width = terrain.surface.len() as i32;
    let (left, right) = terrain.inland;
    let limit = |surface: &mut Vec<i32>, from: i32, to: i32| {
        let direction = if to >= from { 1 } else { -1 };
        let mut x = from + direction;
        while x != to + direction {
            let anchor = surface[(x - direction) as usize];
            let cell = &mut surface[x as usize];
            *cell = (*cell).clamp(anchor - COAST_MAX_STEP, anchor + COAST_MAX_STEP);
            x += direction;
        }
    };
    limit(&mut terrain.surface, left, 0);
    limit(&mut terrain.surface, 0, left - 1);
    limit(&mut terrain.surface, right, width - 1);
    limit(&mut terrain.surface, width - 1, right + 1);
    if let Some((first, last)) = terrain.strait {
        let middle = (first + last) / 2;
        limit(&mut terrain.surface, first - 1, middle);
        limit(&mut terrain.surface, last + 1, middle + 1);
    }
}

fn mark_shore(terrain: &mut Terrain, height: i32) {
    let width = terrain.surface.len() as i32;
    let level = sea_level(height);
    terrain.occupied.push((0, terrain.inland.0 - 1));
    terrain.occupied.push((terrain.inland.1 + 1, width - 1));
    let mut run: Option<(i32, i32)> = None;
    for x in 0..width {
        if (terrain.surface[x as usize] - level).abs() <= SHORE_BAND {
            run = Some(run.map_or((x, x), |(left, _)| (left, x)));
        } else if let Some(span) = run.take() {
            terrain.occupied.push(span);
        }
    }
    if let Some(span) = run {
        terrain.occupied.push(span);
    }
}

fn steepness(terrain: &Terrain, x: i32) -> i32 {
    let here = terrain.surface_at(x);
    (here - terrain.surface_at(x - 1))
        .abs()
        .max((terrain.surface_at(x + 1) - here).abs())
}

pub(crate) fn lay_beach(canvas: &mut Canvas, terrain: &Terrain) {
    for x in 0..canvas.width() {
        if is_inland(terrain, x) {
            continue;
        }
        let surface = terrain.surface_at(x);
        let stable = steepness(terrain, x) <= REPOSE_SLOPE;
        for y in surface..surface + BEACH_ROWS.max(LOOSE_SKIN_ROWS) {
            if stable && y < surface + BEACH_ROWS {
                canvas.set(x, y, Material::Sand);
            } else if !stable && canvas.get(x, y) == Material::Sand {
                canvas.set(x, y, Material::Dirt);
            }
        }
    }
}

pub(crate) fn drown_grass(canvas: &mut Canvas, terrain: &Terrain) {
    let level = sea_level(canvas.height());
    for x in 0..canvas.width() {
        let surface = terrain.surface_at(x);
        if surface <= level {
            continue;
        }
        for y in surface..surface + LOOSE_SKIN_ROWS {
            if canvas.get(x, y) == Material::Grass {
                canvas.set(x, y, Material::Dirt);
            }
        }
    }
}

pub(crate) fn fill_sea(canvas: &mut Canvas, terrain: &Terrain) {
    let level = sea_level(canvas.height());
    for x in 0..canvas.width() {
        if is_inland(terrain, x) {
            continue;
        }
        for y in level..terrain.surface_at(x) {
            canvas.set_if_empty(x, y, Material::Water);
        }
        if terrain.biome == Biome::Frozen {
            for y in level..level + SEA_ICE_ROWS {
                if canvas.get(x, y) == Material::Water {
                    canvas.set(x, y, Material::Ice);
                }
            }
        }
    }
}

impl Canvas {
    pub(crate) fn with_sea(&self, margin: i32, terrain: &Terrain, seed: u32) -> Canvas {
        let (width, height) = (self.width, self.height);
        let mut sea = Canvas::new(width + 2 * margin, height);
        for y in 0..height {
            for x in 0..width {
                sea.set(x + margin, y, self.get(x, y));
            }
        }
        for (edge, outward) in [(0, -1), (width - 1, 1)] {
            let mut floor = terrain.surface_at(edge);
            for distance in 1..=margin {
                let x = edge + outward * distance;
                floor = seabed(x, height, seed).clamp(floor - SEA_BED_STEP, floor + SEA_BED_STEP);
                sea.fill_offshore(x + margin, floor, self, edge, terrain);
            }
        }
        sea
    }

    fn fill_offshore(&mut self, x: i32, floor: i32, island: &Canvas, edge: i32, terrain: &Terrain) {
        let height = self.height;
        let level = sea_level(height);
        for y in level..floor {
            let iced = terrain.biome == Biome::Frozen && y < level + SEA_ICE_ROWS;
            self.set(x, y, if iced { Material::Ice } else { Material::Water });
        }
        let surface = terrain.surface_at(edge);
        for y in floor..height {
            let row = surface + y - floor;
            let material = if y >= height - BEDROCK_ROWS {
                Material::Bedrock
            } else {
                island.ground_at(edge, row)
            };
            self.set(x, y, material);
        }
    }

    fn ground_at(&self, x: i32, y: i32) -> Material {
        let found = self.index(x, y).map(|index| self.cells[index]);
        found
            .filter(|&material| {
                material != Material::Bedrock
                    && !matches!(material.kind(), MaterialKind::Empty | MaterialKind::Liquid)
            })
            .unwrap_or(Material::Rock)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: i32 = 480;
    const HEIGHT: i32 = 270;

    fn flat_terrain(biome: Biome, row: i32) -> Terrain {
        Terrain::bare(
            biome,
            vec![row; WIDTH as usize],
            inland_span(WIDTH, 3, Shore::Wide),
        )
    }

    #[test]
    fn sea_level_sits_at_four_fifths_of_the_height() {
        assert_eq!(sea_level(270), 216);
        assert_eq!(sea_level(540), 432);
    }

    #[test]
    fn seabed_stays_smooth_left_of_the_map() {
        let base = HEIGHT * SEABED_PERCENT / 100;
        for seed in 0..20 {
            for x in -800..40 {
                let here = seabed(x, HEIGHT, seed);
                assert!((here - base).abs() <= SEABED_WAVE, "{seed} {x}");
                assert!(
                    (seabed(x + 1, HEIGHT, seed) - here).abs() <= 1,
                    "{seed} {x}"
                );
            }
        }
    }

    #[test]
    fn inland_span_leaves_open_sea_and_a_coast_on_each_side() {
        for seed in 0..20 {
            let (left, right) = inland_span(WIDTH, seed, Shore::Wide);
            assert!((WIDTH * 17 / 100..=WIDTH * 21 / 100).contains(&left));
            assert!(WIDTH - 1 - right >= WIDTH * 17 / 100);
            assert!(WIDTH - 1 - right <= WIDTH * 21 / 100);
        }
    }

    #[test]
    fn shape_slopes_from_the_seabed_up_to_the_relief() {
        let relief = HEIGHT * 50 / 100;
        let mut terrain = flat_terrain(Biome::Temperate, relief);
        shape(&mut terrain, 3, HEIGHT, Shore::Wide);
        let open_sea = terrain.surface[0];
        assert!((HEIGHT * 92 / 100 - 2..=HEIGHT * 92 / 100 + 2).contains(&open_sea));
        assert_eq!(terrain.surface[terrain.inland.0 as usize], relief);
        assert_eq!(terrain.surface[terrain.inland.1 as usize], relief);
        let (left, _) = terrain.inland;
        for x in 0..left {
            assert!(terrain.surface[x as usize] >= terrain.surface[x as usize + 1] - 2);
        }
    }

    #[test]
    fn shape_marks_the_sea_and_the_waterline_as_occupied() {
        let mut terrain = flat_terrain(Biome::Temperate, HEIGHT * 50 / 100);
        shape(&mut terrain, 3, HEIGHT, Shore::Wide);
        let (left, right) = terrain.inland;
        assert!(terrain.is_occupied(0, left - 1));
        assert!(terrain.is_occupied(right + 1, WIDTH - 1));
        assert!(!terrain.is_occupied(left + 10, right - 10));
        let waterline = (left..right)
            .find(|&x| (terrain.surface[x as usize] - sea_level(HEIGHT)).abs() <= 3)
            .unwrap_or(0);
        assert!(waterline == 0 || terrain.is_occupied(waterline, waterline));
    }

    #[test]
    fn fill_sea_floods_the_open_columns_up_to_sea_level() {
        let mut terrain = flat_terrain(Biome::Temperate, HEIGHT * 50 / 100);
        shape(&mut terrain, 3, HEIGHT, Shore::Wide);
        let mut canvas = Canvas::new(WIDTH, HEIGHT);
        for x in 0..WIDTH {
            for y in terrain.surface[x as usize]..HEIGHT {
                canvas.set(x, y, Material::Rock);
            }
        }
        fill_sea(&mut canvas, &terrain);
        let level = sea_level(HEIGHT);
        assert_eq!(canvas.get(0, level), Material::Water);
        assert_eq!(canvas.get(0, level - 1), Material::Empty);
        assert_ne!(canvas.get(WIDTH / 2, level), Material::Water);
    }

    #[test]
    fn frozen_seas_wear_an_ice_lid() {
        let mut terrain = flat_terrain(Biome::Frozen, HEIGHT * 50 / 100);
        shape(&mut terrain, 3, HEIGHT, Shore::Wide);
        let mut canvas = Canvas::new(WIDTH, HEIGHT);
        for x in 0..WIDTH {
            for y in terrain.surface[x as usize]..HEIGHT {
                canvas.set(x, y, Material::Rock);
            }
        }
        fill_sea(&mut canvas, &terrain);
        let level = sea_level(HEIGHT);
        assert_eq!(canvas.get(0, level), Material::Ice);
        assert_eq!(canvas.get(0, level + 1), Material::Ice);
        assert_eq!(canvas.get(0, level + 2), Material::Water);
    }

    #[test]
    fn lay_beach_turns_the_shore_surface_to_sand() {
        let mut terrain = flat_terrain(Biome::Temperate, HEIGHT * 50 / 100);
        shape(&mut terrain, 3, HEIGHT, Shore::Wide);
        let mut canvas = Canvas::new(WIDTH, HEIGHT);
        for x in 0..WIDTH {
            for y in terrain.surface[x as usize]..HEIGHT {
                canvas.set(x, y, Material::Rock);
            }
        }
        lay_beach(&mut canvas, &terrain);
        let surface = terrain.surface[0];
        assert_eq!(canvas.get(0, surface), Material::Sand);
        assert_eq!(canvas.get(0, surface + 2), Material::Sand);
        assert_eq!(canvas.get(0, surface + 3), Material::Rock);
        let inland = terrain.inland.0 + 5;
        assert_eq!(
            canvas.get(inland, terrain.surface[inland as usize]),
            Material::Rock
        );
    }
}
