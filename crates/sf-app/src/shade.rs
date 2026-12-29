use crate::gfx::skyline_solid;
use sf_core::IRect;
use sf_sim::World;

pub const SHADE_FADE: i32 = 12;
pub const SHADE_LEVELS: u32 = 6;

const STRAIGHT_COST: usize = 2;
const DIAGONAL_COST: usize = 3;
const CAP: usize = 2 * SHADE_FADE as usize;
const SOLID: u8 = u8::MAX;
const UNREACHED: u8 = u8::MAX - 1;
const STEPS: [(i32, i32); 8] = [
    (-1, 0),
    (1, 0),
    (0, -1),
    (0, 1),
    (-1, -1),
    (1, -1),
    (-1, 1),
    (1, 1),
];

#[derive(Default)]
pub struct ShadeField {
    area: Option<IRect>,
    width: i32,
    distance: Vec<u8>,
    starts: Vec<i32>,
    shaded: Vec<u32>,
    buckets: Vec<Vec<u32>>,
}

impl ShadeField {
    pub fn compute(&mut self, world: &World, skylines: &[i32], rect: IRect) {
        self.area = None;
        self.shaded.clear();
        let rect = rect.intersect(&world.bounds());
        let has_shade = (rect.min_x..=rect.max_x).any(|x| {
            skylines
                .get(x as usize)
                .is_some_and(|&line| rect.max_y > line)
        });
        if rect.is_empty() || !has_shade {
            return;
        }
        let mut area = rect.expand(SHADE_FADE).intersect(&world.bounds());
        let highest = (area.min_x..=area.max_x)
            .filter_map(|x| skylines.get(x as usize).copied())
            .min()
            .unwrap_or(area.max_y);
        area.min_y = area.min_y.max(highest + 1 - SHADE_FADE);
        self.area = Some(area);
        self.width = area.width();
        self.fill(world, skylines, area);
        self.seed(area.height());
        self.spread(area.height());
    }

    pub fn opacity(&self, x: i32, y: i32) -> u8 {
        let Some(area) = self.area else {
            return u8::MAX;
        };
        let inside =
            (area.min_x..=area.max_x).contains(&x) && (area.min_y..=area.max_y).contains(&y);
        if !inside {
            return u8::MAX;
        }
        let distance = self.distance[self.index(area, x, y)];
        if usize::from(distance) > CAP {
            return u8::MAX;
        }
        let level = (u32::from(distance) * SHADE_LEVELS / CAP as u32).min(SHADE_LEVELS);
        (level * 255 / SHADE_LEVELS) as u8
    }

    fn index(&self, area: IRect, x: i32, y: i32) -> usize {
        ((y - area.min_y) * self.width + (x - area.min_x)) as usize
    }

    fn fill(&mut self, world: &World, skylines: &[i32], area: IRect) {
        self.distance.clear();
        self.distance.resize(area.area() as usize, UNREACHED);
        self.buckets.resize_with(CAP + 1, Vec::new);
        self.buckets.iter_mut().for_each(Vec::clear);
        self.shaded.clear();
        self.starts.clear();
        self.starts.extend((area.min_x..=area.max_x).map(|x| {
            let line = |x: i32| skylines.get(x as usize).copied().unwrap_or(i32::MAX);
            line(x - 1).min(line(x)).min(line(x + 1))
        }));
        let mut at = 0;
        for y in area.min_y..=area.max_y {
            for (column, x) in (area.min_x..=area.max_x).enumerate() {
                if y >= self.starts[column] {
                    self.distance[at + column] = if skyline_solid(world.material(x, y)) {
                        SOLID
                    } else if y <= skylines[x as usize] {
                        0
                    } else {
                        self.shaded.push((at + column) as u32);
                        UNREACHED
                    };
                }
            }
            at += self.width as usize;
        }
    }

    fn seed(&mut self, height: i32) {
        let width = self.width;
        for position in 0..self.shaded.len() {
            let cell = self.shaded[position] as usize;
            let (column, row) = (cell as i32 % width, cell as i32 / width);
            let mut nearest = usize::MAX;
            for (dx, dy) in STEPS {
                let (nx, ny) = (column + dx, row + dy);
                if nx < 0 || ny < 0 || nx >= width || ny >= height {
                    continue;
                }
                if self.distance[(ny * width + nx) as usize] != 0 {
                    continue;
                }
                let diagonal = dx != 0 && dy != 0;
                if diagonal && self.pinched(cell, dx, dy) {
                    continue;
                }
                nearest = nearest.min(if diagonal {
                    DIAGONAL_COST
                } else {
                    STRAIGHT_COST
                });
            }
            if nearest != usize::MAX {
                self.distance[cell] = nearest as u8;
                self.buckets[nearest].push(cell as u32);
            }
        }
    }

    pub fn shaded(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        let (min_x, min_y) = self.area.map_or((0, 0), |area| (area.min_x, area.min_y));
        self.shaded.iter().map(move |&cell| {
            (
                min_x + cell as i32 % self.width,
                min_y + cell as i32 / self.width,
            )
        })
    }

    fn spread(&mut self, height: i32) {
        let width = self.width;
        for step in 0..=CAP {
            let mut cells = std::mem::take(&mut self.buckets[step]);
            for &cell in &cells {
                if usize::from(self.distance[cell as usize]) != step {
                    continue;
                }
                let (x, y) = (cell as i32 % width, cell as i32 / width);
                for (dx, dy) in STEPS {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= width || ny >= height {
                        continue;
                    }
                    let diagonal = dx != 0 && dy != 0;
                    let cost = if diagonal {
                        DIAGONAL_COST
                    } else {
                        STRAIGHT_COST
                    };
                    let reached = step + cost;
                    let next = (ny * width + nx) as usize;
                    if reached > CAP
                        || self.distance[next] == SOLID
                        || reached >= usize::from(self.distance[next])
                    {
                        continue;
                    }
                    if diagonal && self.pinched(cell as usize, dx, dy) {
                        continue;
                    }
                    self.distance[next] = reached as u8;
                    self.buckets[reached].push(next as u32);
                }
            }
            cells.clear();
            self.buckets[step] = cells;
        }
    }

    fn pinched(&self, cell: usize, dx: i32, dy: i32) -> bool {
        let sideways = (cell as i32 + dx) as usize;
        let vertical = (cell as i32 + dy * self.width) as usize;
        self.distance[sideways] == SOLID && self.distance[vertical] == SOLID
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::skyline;
    use sf_sim::{Cell, Material};

    fn world_of(size: (i32, i32), solids: &[IRect]) -> World {
        let mut world = World::new(size.0, size.1, 1);
        for rect in solids {
            for y in rect.min_y..=rect.max_y {
                for x in rect.min_x..=rect.max_x {
                    world.set(x, y, Cell::spawn(Material::Rock, x, y, 1));
                }
            }
        }
        world
    }

    fn field(world: &World) -> ShadeField {
        let skylines: Vec<i32> = (0..world.width()).map(|x| skyline(world, x)).collect();
        let mut field = ShadeField::default();
        field.compute(world, &skylines, world.bounds());
        field
    }

    #[test]
    fn light_fades_over_twelve_cells() {
        let world = world_of((80, 30), &[IRect::new(0, 5, 39, 6)]);
        let field = field(&world);
        let row: Vec<u8> = (0..40).rev().map(|x| field.opacity(x, 10)).collect();
        assert_eq!(row[0], 0);
        assert!(row.windows(2).all(|pair| pair[0] <= pair[1]), "{row:?}");
        assert!(row[1..11].iter().all(|&opacity| opacity < 255), "{row:?}");
        assert!(row[11..].iter().all(|&opacity| opacity == 255), "{row:?}");
        assert!(row[10] > 0);
    }

    #[test]
    fn a_closed_cave_is_fully_dark() {
        let world = world_of(
            (40, 30),
            &[
                IRect::new(0, 5, 39, 7),
                IRect::new(0, 20, 39, 29),
                IRect::new(0, 8, 9, 19),
                IRect::new(30, 8, 39, 19),
            ],
        );
        let field = field(&world);
        for y in 8..20 {
            for x in 10..30 {
                assert_eq!(field.opacity(x, y), 255, "{x} {y}");
            }
        }
    }

    #[test]
    fn a_thin_wall_stops_the_light() {
        let open = field(&world_of((60, 30), &[IRect::new(0, 5, 29, 6)]));
        assert!(open.opacity(22, 20) < 255);
        let walled = field(&world_of(
            (60, 30),
            &[IRect::new(0, 5, 29, 6), IRect::new(24, 7, 25, 29)],
        ));
        assert_eq!(walled.opacity(22, 20), 255);
        assert!(walled.opacity(27, 20) < 255);
    }

    #[test]
    fn light_turns_around_a_corner() {
        let field = field(&world_of(
            (60, 40),
            &[IRect::new(0, 5, 25, 6), IRect::new(20, 7, 22, 20)],
        ));
        assert!(field.opacity(19, 21) < 255);
        assert!(field.opacity(19, 18) < 255);
        assert!(field.opacity(19, 18) > field.opacity(19, 21));
        assert_eq!(field.opacity(19, 12), 255);
    }

    fn pinched_world(opening: bool) -> World {
        let mut world = world_of(
            (30, 20),
            &[IRect::new(0, 8, 29, 19), IRect::new(11, 7, 11, 7)],
        );
        world.set(11, 8, Cell::EMPTY);
        if opening {
            world.set(10, 8, Cell::EMPTY);
        }
        world
    }

    fn pinched_opacity(opening: bool) -> u8 {
        let world = pinched_world(opening);
        let skylines = vec![7; 30];
        let mut field = ShadeField::default();
        field.compute(&world, &skylines, world.bounds());
        field.opacity(11, 8)
    }

    #[test]
    fn a_diagonal_gap_between_solids_lets_nothing_through() {
        assert_eq!(pinched_opacity(false), 255);
        assert!(pinched_opacity(true) < 255);
    }
    fn random_world(rng: &mut sf_core::Rng) -> World {
        let materials = [
            Material::Empty,
            Material::Rock,
            Material::Sand,
            Material::Water,
            Material::Leaves,
            Material::Empty,
        ];
        let mut world = World::new(64, 48, 5);
        for _ in 0..40 {
            let rect = IRect::from_pos_size(
                (rng.next_u32() % 64) as i32,
                (rng.next_u32() % 48) as i32,
                1 + (rng.next_u32() % 14) as i32,
                1 + (rng.next_u32() % 5) as i32,
            )
            .intersect(&world.bounds());
            let material = materials[(rng.next_u32() % 6) as usize];
            for y in rect.min_y..=rect.max_y {
                for x in rect.min_x..=rect.max_x {
                    world.set(x, y, Cell::spawn(material, x, y, 0));
                }
            }
        }
        world
    }

    #[test]
    fn shade_never_touches_the_open_sky_abruptly() {
        let mut rng = sf_core::Rng::new(19);
        let mut touching = 0;
        for _ in 0..200 {
            let world = random_world(&mut rng);
            let skylines: Vec<i32> = (0..world.width()).map(|x| skyline(&world, x)).collect();
            let mut field = ShadeField::default();
            field.compute(&world, &skylines, world.bounds());
            let open = |x: i32, y: i32| {
                world.in_bounds(x, y)
                    && !skyline_solid(world.material(x, y))
                    && y <= skylines[x as usize]
            };
            for y in 0..world.height() {
                for x in 0..world.width() {
                    let shaded = !skyline_solid(world.material(x, y)) && y > skylines[x as usize];
                    let beside_sky = [(-1, 0), (1, 0), (0, -1), (0, 1)]
                        .into_iter()
                        .any(|(dx, dy)| open(x + dx, y + dy));
                    if shaded && beside_sky {
                        touching += 1;
                        let opacity = field.opacity(x, y);
                        assert!(opacity <= (255 / SHADE_LEVELS) as u8, "{x} {y} {opacity}");
                    }
                }
            }
        }
        assert!(touching > 500, "{touching}");
    }
}
