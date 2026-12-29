use super::caves::{
    self, CAVE_BOX_HEIGHT, CAVE_BOX_WIDTH, COVER_ROWS, Crumbs, MOUTH_MARGIN, harden_sand, is_firm,
};
use super::strait::BRIDGE_ANCHOR;
use super::{Canvas, Terrain, soil_base};
use crate::tuning::{UNIT_HEIGHT, UNIT_WIDTH};
use sf_sim::Material;

const ROUNDS: usize = 6;
const WORTH_DIGGING: usize = 40;
const REACH: i32 = CAVE_BOX_WIDTH / 2;
const HEADINGS: [i32; 2] = [-1, 1];
const SLOPES: [i32; 3] = [0, -1, 1];
const SHUT: u32 = 0;
const OUTSIDE: u32 = 1;
const UNREACHED: u32 = u32::MAX;
const BANK_COLUMNS: i32 = BRIDGE_ANCHOR + MOUTH_MARGIN;

pub(crate) struct Voids {
    width: i32,
    labels: Vec<u32>,
    sizes: Vec<usize>,
}

fn standing_room(canvas: &Canvas) -> Vec<bool> {
    let (width, height) = (canvas.width() as usize, canvas.height() as usize);
    let mut room = vec![false; width * height];
    for y in 0..height {
        let mut run = 0;
        for x in (0..width).rev() {
            run = if canvas.cells[y * width + x] == Material::Empty {
                run + 1
            } else {
                0
            };
            room[y * width + x] = run >= UNIT_WIDTH;
        }
    }
    for x in 0..width {
        let mut run = 0;
        for y in (0..height).rev() {
            run = if room[y * width + x] { run + 1 } else { 0 };
            room[y * width + x] = run >= UNIT_HEIGHT;
        }
    }
    room
}

fn breaks_a_bank(terrain: &Terrain, (x, y): (i32, i32)) -> bool {
    terrain.strait.is_some_and(|(left, right)| {
        (left - BANK_COLUMNS..=right + BANK_COLUMNS).contains(&x)
            && y <= terrain.surface_at(x) + COVER_ROWS
    })
}

fn is_buried(terrain: &Terrain, (x, y): (i32, i32)) -> bool {
    (x..x + UNIT_WIDTH).all(|column| y > terrain.surface_at(column))
}

impl Voids {
    pub(crate) fn of(canvas: &Canvas, terrain: &Terrain) -> Voids {
        let width = canvas.width();
        let room = standing_room(canvas);
        let mut voids = Voids {
            width,
            labels: vec![SHUT; room.len()],
            sizes: vec![0, 0],
        };
        let outside: Vec<usize> = (0..room.len())
            .filter(|&index| {
                let (x, y) = (index as i32 % width, index as i32 / width);
                room[index] && (y == 0 || !is_buried(terrain, (x, y)))
            })
            .collect();
        for &index in &outside {
            voids.flood(canvas, &room, index, OUTSIDE);
        }
        for index in 0..room.len() {
            if room[index] && voids.labels[index] == SHUT {
                let label = voids.sizes.len() as u32;
                voids.sizes.push(0);
                voids.flood(canvas, &room, index, label);
            }
        }
        voids
    }

    fn flood(&mut self, canvas: &Canvas, room: &[bool], start: usize, label: u32) {
        if self.labels[start] != SHUT {
            return;
        }
        self.labels[start] = label;
        let mut stack = vec![start];
        while let Some(index) = stack.pop() {
            self.sizes[label as usize] += 1;
            let (x, y) = (index as i32 % self.width, index as i32 / self.width);
            for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                let Some(next) = canvas.index(nx, ny) else {
                    continue;
                };
                if room[next] && self.labels[next] == SHUT {
                    self.labels[next] = label;
                    stack.push(next);
                }
            }
        }
    }

    pub(crate) fn closed(&self) -> impl Iterator<Item = usize> {
        self.sizes.iter().skip(OUTSIDE as usize + 1).copied()
    }

    fn label_at(&self, (x, y): (i32, i32)) -> u32 {
        let (left, top) = (x - UNIT_WIDTH / 2, y - UNIT_HEIGHT + 1);
        if left < 0 || top < 0 || left >= self.width {
            return SHUT;
        }
        self.labels
            .get((top * self.width + left) as usize)
            .copied()
            .unwrap_or(SHUT)
    }
}

struct Ground {
    width: i32,
    height: i32,
    barred: Vec<u32>,
    firm: Vec<u32>,
}

impl Ground {
    fn of(canvas: &Canvas, terrain: &Terrain) -> Ground {
        let (width, height) = (canvas.width(), canvas.height());
        let wet = caves::wet_mask(canvas);
        let stride = width as usize + 1;
        let mut barred = vec![0; stride * (height as usize + 1)];
        let mut firm = vec![0; width as usize * (height as usize + 1)];
        for y in 0..height as usize {
            for x in 0..width as usize {
                let index = y * width as usize + x;
                let material = canvas.cells[index];
                let bar = wet[index]
                    || canvas.built[index]
                    || material == Material::Bedrock
                    || breaks_a_bank(terrain, (x as i32, y as i32));
                barred[(y + 1) * stride + x + 1] =
                    u32::from(bar) + barred[y * stride + x + 1] + barred[(y + 1) * stride + x]
                        - barred[y * stride + x];
                firm[index + width as usize] = firm[index] + u32::from(is_firm(material));
            }
        }
        Ground {
            width,
            height,
            barred,
            firm,
        }
    }

    fn holds(&self, (x, y): (i32, i32)) -> bool {
        let (left, right) = (x - REACH, x + REACH + 1);
        let (top, bottom) = (y - CAVE_BOX_HEIGHT + 1, y + 1);
        if left < 0 || top < 0 || right > self.width || bottom > self.height {
            return false;
        }
        let stride = self.width as usize + 1;
        let at = |x: i32, y: i32| self.barred[y as usize * stride + x as usize];
        at(right, bottom) + at(left, top) == at(left, bottom) + at(right, top)
    }

    fn firm_in_column(&self, x: i32, y: i32) -> u32 {
        let row = |row: i32| self.firm[(row * self.width + x) as usize];
        row(y + 1) - row(y - CAVE_BOX_HEIGHT + 1)
    }
}

struct Spread {
    heading: i32,
    costs: Vec<u32>,
    slopes: Vec<i32>,
}

impl Spread {
    fn from_outside(ground: &Ground, voids: &Voids, heading: i32) -> Spread {
        let (width, height) = (ground.width, ground.height);
        let size = (width * height) as usize;
        let mut spread = Spread {
            heading,
            costs: vec![UNREACHED; size],
            slopes: vec![0; size],
        };
        for step in 0..width {
            let x = if heading > 0 { step } else { width - 1 - step };
            for y in 0..height {
                if !ground.holds((x, y)) {
                    continue;
                }
                let index = (y * width + x) as usize;
                if voids.label_at((x, y)) == OUTSIDE {
                    spread.costs[index] = 0;
                    continue;
                }
                let before = x - heading;
                if !(0..width).contains(&before) {
                    continue;
                }
                let opened = ground.firm_in_column(x + heading * REACH, y);
                for slope in SLOPES {
                    let row = y - slope;
                    if !(0..height).contains(&row) {
                        continue;
                    }
                    let from = spread.costs[(row * width + before) as usize];
                    let cost = from.saturating_add(1 + opened + u32::from(slope != 0));
                    if cost < spread.costs[index] {
                        spread.costs[index] = cost;
                        spread.slopes[index] = slope;
                    }
                }
            }
        }
        spread
    }

    fn path(&self, width: i32, end: usize) -> Vec<(i32, i32)> {
        let (mut x, mut y) = (end as i32 % width, end as i32 / width);
        let mut path = vec![(x, y)];
        loop {
            let index = (y * width + x) as usize;
            if self.costs[index] == 0 {
                break;
            }
            y -= self.slopes[index];
            x -= self.heading;
            path.push((x, y));
        }
        path.reverse();
        path
    }
}

fn cheapest_paths(canvas: &Canvas, terrain: &Terrain, voids: &Voids) -> Vec<Vec<(i32, i32)>> {
    let ground = Ground::of(canvas, terrain);
    let spreads = HEADINGS.map(|heading| Spread::from_outside(&ground, voids, heading));
    let mut best: Vec<Option<(u32, usize, usize)>> = vec![None; voids.sizes.len()];
    for (sense, spread) in spreads.iter().enumerate() {
        for (index, &cost) in spread.costs.iter().enumerate() {
            if cost == UNREACHED {
                continue;
            }
            let at = (index as i32 % ground.width, index as i32 / ground.width);
            let label = voids.label_at(at);
            if label <= OUTSIDE {
                continue;
            }
            let found = (cost, sense, index);
            let slot = &mut best[label as usize];
            if slot.is_none_or(|kept| found < kept) {
                *slot = Some(found);
            }
        }
    }
    let mut chosen: Vec<(u32, usize, usize)> = best.into_iter().flatten().collect();
    chosen.sort_unstable();
    chosen
        .into_iter()
        .map(|(_, sense, index)| spreads[sense].path(ground.width, index))
        .collect()
}

fn dig(canvas: &mut Canvas, terrain: &mut Terrain, path: Vec<(i32, i32)>) {
    let mut carved = Vec::new();
    for &(cx, cy) in &path {
        for x in cx - REACH..=cx + REACH {
            for y in cy - CAVE_BOX_HEIGHT + 1..=cy {
                if is_firm(canvas.get(x, y)) {
                    canvas.set(x, y, Material::Empty);
                    carved.push((x, y));
                }
            }
        }
    }
    harden_sand(canvas, &carved);
    let mouth = carved
        .iter()
        .filter(|&&(x, y)| y <= terrain.surface_at(x))
        .fold(None, |span: Option<(i32, i32)>, &(x, _)| {
            Some(span.map_or((x, x), |(left, right)| (left.min(x), right.max(x))))
        });
    if let Some((left, right)) = mouth {
        terrain
            .occupied
            .push((left - MOUTH_MARGIN, right + MOUTH_MARGIN));
    }
    terrain.routes.push(path);
}

pub(crate) fn open_sealed(canvas: &mut Canvas, terrain: &mut Terrain) {
    let mut crumbs = Crumbs::new(canvas);
    for _ in 0..ROUNDS {
        let voids = Voids::of(canvas, terrain);
        if voids.closed().all(|size| size < WORTH_DIGGING) {
            break;
        }
        let paths = cheapest_paths(canvas, terrain, &voids);
        if paths.is_empty() {
            break;
        }
        for path in paths {
            dig(canvas, terrain, path);
        }
        crumbs.drop_all(canvas);
    }
}

fn covered_cells(canvas: &Canvas, voids: &Voids, wanted: impl Fn(u32) -> bool) -> Vec<bool> {
    let width = canvas.width() as usize;
    let mut covered = vec![false; canvas.cells.len()];
    for (index, &label) in voids.labels.iter().enumerate() {
        if label == SHUT || !wanted(label) {
            continue;
        }
        for row in 0..UNIT_HEIGHT as usize {
            let from = index + row * width;
            covered[from..from + UNIT_WIDTH as usize].fill(true);
        }
    }
    covered
}

pub(crate) fn fill_unreachable(canvas: &mut Canvas, terrain: &Terrain) {
    let (width, height) = (canvas.width(), canvas.height());
    let soil = soil_base(height);
    loop {
        let voids = Voids::of(canvas, terrain);
        let closed = covered_cells(canvas, &voids, |label| label != OUTSIDE);
        let open = covered_cells(canvas, &voids, |label| label == OUTSIDE);
        let mut filled = false;
        for y in 0..height {
            for x in 0..width {
                let index = (y * width + x) as usize;
                let surface = terrain.surface_at(x);
                let sealed = closed[index] && !open[index] && y > surface;
                if sealed && canvas.cells[index] == Material::Empty {
                    canvas.cells[index] = if y < surface + soil {
                        Material::Dirt
                    } else {
                        Material::Rock
                    };
                    filled = true;
                }
            }
        }
        if !filled {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Biome, drafted};
    use super::*;
    use crate::map_options::{Landform, MapOptions};
    use crate::settings::{GameSettings, MapSize, TerrainMode};
    use std::ops::RangeInclusive;

    const SEEDS: RangeInclusive<u64> = 1..=12;
    const MAX_FILLED_PERCENT: usize = 25;
    const WIDTH: i32 = 120;
    const HEIGHT: i32 = 100;
    const GROUND: i32 = 40;
    const CAVE: (i32, i32, i32, i32) = (45, 70, 70, 84);
    const INSIDE: (i32, i32) = (55, 80);
    const SKY: (i32, i32) = (5, 5);

    fn settings(size: MapSize, great_bridge: bool) -> GameSettings {
        GameSettings {
            map_size: size,
            terrain: TerrainMode::Generated,
            map: MapOptions {
                landform: Landform::Twins,
                great_bridge,
                ..MapOptions::default()
            },
            ..GameSettings::default()
        }
    }

    fn buried_void(canvas: &Canvas, terrain: &Terrain) -> usize {
        (0..canvas.width())
            .map(|x| {
                (terrain.surface_at(x) + 1..canvas.height())
                    .filter(|&y| canvas.get(x, y) == Material::Empty)
                    .count()
            })
            .sum()
    }

    fn each_draft(mut check: impl FnMut(MapSize, u64, bool, Canvas, Terrain)) {
        for great_bridge in [false, true] {
            for size in MapSize::ALL {
                for seed in SEEDS {
                    let (canvas, terrain) = drafted(&settings(size, great_bridge), 2, seed);
                    check(size, seed, great_bridge, canvas, terrain);
                }
            }
        }
    }

    #[test]
    fn every_cave_of_the_twin_islands_opens_to_the_outside() {
        each_draft(|size, seed, great_bridge, mut canvas, terrain| {
            fill_unreachable(&mut canvas, &terrain);
            let closed = Voids::of(&canvas, &terrain).closed().count();
            assert_eq!(closed, 0, "{size:?} {seed} bridge {great_bridge}");
        });
    }

    #[test]
    fn most_caves_are_opened_rather_than_filled() {
        let mut totals = [(0usize, 0usize); MapSize::ALL.len()];
        each_draft(|size, _, _, mut canvas, terrain| {
            let before = buried_void(&canvas, &terrain);
            fill_unreachable(&mut canvas, &terrain);
            let slot = MapSize::ALL.iter().position(|&other| other == size);
            let total = &mut totals[slot.expect("size")];
            total.0 += before - buried_void(&canvas, &terrain);
            total.1 += before;
        });
        for (size, (filled, void)) in MapSize::ALL.into_iter().zip(totals) {
            println!("{size:?}: {filled} filled out of {void}");
            assert!(
                filled * 100 <= void * MAX_FILLED_PERCENT,
                "{size:?}: {filled}/{void}"
            );
        }
    }

    fn cavern_under_flat_ground() -> (Canvas, Terrain) {
        let mut canvas = Canvas::new(WIDTH, HEIGHT);
        for x in 0..WIDTH {
            for y in GROUND..HEIGHT {
                canvas.set(x, y, Material::Rock);
            }
            canvas.set(x, HEIGHT - 1, Material::Bedrock);
        }
        let (left, right, top, bottom) = CAVE;
        for x in left..=right {
            for y in top..=bottom {
                canvas.set(x, y, Material::Empty);
            }
        }
        let surface = vec![GROUND; WIDTH as usize];
        let terrain = Terrain::bare(Biome::Temperate, surface, (0, WIDTH - 1));
        (canvas, terrain)
    }

    #[test]
    fn a_gallery_opens_a_sealed_cave() {
        let (mut canvas, mut terrain) = cavern_under_flat_ground();
        assert_eq!(Voids::of(&canvas, &terrain).closed().count(), 1);
        open_sealed(&mut canvas, &mut terrain);
        assert_eq!(Voids::of(&canvas, &terrain).closed().count(), 0);
        assert!(caves::reaches(&canvas, SKY, INSIDE));
        assert_eq!(terrain.routes.len(), 1);
        assert_eq!(terrain.occupied.len(), 1);
        for pair in terrain.routes[0].windows(2) {
            assert_eq!((pair[1].0 - pair[0].0).abs(), 1);
            assert!((pair[1].1 - pair[0].1).abs() <= 1);
        }
    }

    #[test]
    fn a_cave_surrounded_by_water_is_filled_and_the_water_stays() {
        let (mut canvas, mut terrain) = cavern_under_flat_ground();
        let (left, right, top, bottom) = CAVE;
        for x in left - 1..=right + 1 {
            canvas.set(x, top - 1, Material::Water);
            canvas.set(x, bottom + 1, Material::Water);
        }
        for y in top..=bottom {
            canvas.set(left - 1, y, Material::Water);
            canvas.set(right + 1, y, Material::Water);
        }
        let water = |canvas: &Canvas| {
            canvas
                .cells
                .iter()
                .filter(|&&material| material == Material::Water)
                .count()
        };
        let before = water(&canvas);
        open_sealed(&mut canvas, &mut terrain);
        assert!(terrain.routes.is_empty());
        fill_unreachable(&mut canvas, &terrain);
        assert_eq!(Voids::of(&canvas, &terrain).closed().count(), 0);
        assert_eq!(canvas.get(INSIDE.0, INSIDE.1), Material::Rock);
        assert_eq!(water(&canvas), before);
    }
}
