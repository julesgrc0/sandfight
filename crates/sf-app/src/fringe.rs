use crate::gfx::paint_water;
use crate::look::WaterColors;
use crate::scenery_view::SceneryMapping;
use crate::ui::rgba_texture;
use raylib::prelude::*;
use sf_assets::RgbaImage;
use sf_core::{IRect, hash32};
use sf_sim::{Material, RenderPalette, World};

pub const FRINGE_COLUMNS: i32 = 64;
pub const BOTTOM_ROWS: i32 = 32;
pub const REBAKE_SECONDS: f32 = 1.0;
const EDGE_MIN: i32 = 12;
const EDGE_SPAN: i32 = 8;
const EDGE_FINE_LATTICE: i32 = 2;
const EDGE_FINE_SPAN: i32 = 2;
const EDGE_JITTER: u32 = 3;
const EDGE_LATTICE: i32 = 6;
const SEABED_LATTICE: i32 = 4;
const SEABED_BUMP: i32 = 2;
const SEABED_RAMP: i32 = 6;
const DARKEN: [(i32, u8); 4] = [(16, 70), (20, 140), (24, 210), (28, 255)];
pub const SAFE_BOTTOM_ROWS: i32 = 4;
const NOISE_SPREAD: i32 = 3;
const ABYSS_PERCENT: u32 = 30;
const FAR_TILE: i32 = 16;
const NOISE_SALT: u32 = 0xF21;
const FINE_SALT: u32 = 0xF24;
const JITTER_SALT: u32 = 0xF22;
const DITHER_SALT: u32 = 0xF23;
const LEFT_SALT: u32 = 0x1;
const RIGHT_SALT: u32 = 0x2;

type Pixel = [u8; 4];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EdgeColumns {
    pub width: i32,
    pub height: i32,
    pub left: Vec<Pixel>,
    pub right: Vec<Pixel>,
    pub left_floor: i32,
    pub right_floor: i32,
    pub bottom: Vec<Pixel>,
    pub seam_rows: i32,
    pub sample_rows: i32,
    pub deep: Pixel,
}

pub fn image_size(grid: (i32, i32)) -> (i32, i32) {
    (grid.0 + 2 * FRINGE_COLUMNS, grid.1 + BOTTOM_ROWS)
}

pub fn edges_touched(rect: IRect, grid: (i32, i32)) -> bool {
    !rect.is_empty() && (rect.min_x <= 0 || rect.max_x >= grid.0 - 1 || rect.max_y >= grid.1 - 2)
}

fn smooth(seed: u32, position: i32, lattice: i32, range: i32) -> i32 {
    let cell = position.div_euclid(lattice);
    let offset = position.rem_euclid(lattice);
    let at = |lattice_cell: i32| {
        (hash32(seed, lattice_cell as u32, NOISE_SALT) % (range as u32 + 1)) as i32
    };
    let (from, to) = (at(cell), at(cell + 1));
    from + (to - from) * offset / lattice
}

const EDGE_BAND: i32 = 8;
const SAMPLE_ROWS: i32 = 8;
const SAMPLE_SALT: u32 = 0xF25;

pub fn is_rock_at(x: i32, y: i32, seed: u32, height: i32) -> bool {
    let depth = y - (bottom_edge(x, seed, height) - EDGE_BAND / 2);
    depth <= 0
        || (depth < EDGE_BAND
            && (hash32(seed, x as u32, y as u32 ^ NOISE_SALT) % EDGE_BAND as u32) as i32 >= depth)
}

pub fn bottom_edge(x: i32, seed: u32, height: i32) -> i32 {
    let jitter = (hash32(seed, x as u32, JITTER_SALT) % EDGE_JITTER) as i32;
    let fine = smooth(seed ^ FINE_SALT, x, EDGE_FINE_LATTICE, EDGE_FINE_SPAN);
    height + EDGE_MIN + smooth(seed, x, EDGE_LATTICE, EDGE_SPAN) + fine + jitter
}

pub fn inside_grid(rect: IRect, width: i32) -> IRect {
    let shift = (-rect.min_x).max(0) - (rect.max_x - width + 1).max(0);
    IRect::new(
        rect.min_x + shift,
        rect.min_y,
        rect.max_x + shift,
        rect.max_y,
    )
}

pub fn edge_floor(world: &World, x: i32, sea: i32) -> i32 {
    (sea..world.height())
        .find(|&y| {
            !matches!(
                world.material(x, y),
                Material::Water | Material::Empty | Material::Ice
            )
        })
        .unwrap_or(world.height())
}

pub fn seabed_profile(floor: i32, bottom: i32, seed: u32, columns: i32) -> Vec<i32> {
    let reach = (columns - FAR_TILE - 1).max(1);
    (1..=columns)
        .map(|distance| {
            let descent = ((distance - 1) * (bottom - floor) / reach).min(bottom - floor);
            let ramp = (distance - 1).min(SEABED_RAMP);
            let bump = (smooth(seed, distance, SEABED_LATTICE, 2 * SEABED_BUMP) - SEABED_BUMP)
                * ramp
                / SEABED_RAMP;
            (floor + descent + bump).max(floor)
        })
        .collect()
}

fn column_pixels(
    world: &World,
    rect: IRect,
    palette: &RenderPalette,
    water: WaterColors,
) -> Vec<Pixel> {
    let mut bytes = Vec::new();
    world.write_rgba_with(rect, &mut bytes, palette);
    paint_water(&mut bytes, rect, world, water);
    bytes.as_chunks::<4>().0.to_vec()
}

pub fn bedrock_rows(world: &World) -> i32 {
    (0..world.height())
        .rev()
        .take_while(|&y| (0..world.width()).all(|x| world.material(x, y) == Material::Bedrock))
        .count() as i32
}

pub fn sample_edges(
    world: &World,
    palette: &RenderPalette,
    water: WaterColors,
    sea: i32,
) -> EdgeColumns {
    let (width, height) = (world.width(), world.height());
    let column = |x: i32| column_pixels(world, IRect::new(x, 0, x, height - 1), palette, water);
    let seam_rows = bedrock_rows(world);
    let sample_rows = SAMPLE_ROWS.min((height - seam_rows).max(1));
    let probe = (height - seam_rows - sample_rows).max(0);
    let bottom_rect = IRect::new(0, probe, width - 1, probe + sample_rows - 1);
    EdgeColumns {
        width,
        height,
        left: column(0),
        right: column(width - 1),
        left_floor: edge_floor(world, 0, sea),
        right_floor: edge_floor(world, width - 1, sea),
        bottom: column_pixels(world, bottom_rect, palette, water),
        seam_rows,
        sample_rows,
        deep: [water.deep.r, water.deep.g, water.deep.b, water.deep.a],
    }
}

pub fn abyss_color(deep: Pixel) -> Pixel {
    let dim = |channel: u8| (u32::from(channel) * ABYSS_PERCENT / 100) as u8;
    [dim(deep[0]), dim(deep[1]), dim(deep[2]), 255]
}

fn darkened(pixel: Pixel, deep: Pixel, x: i32, y: i32, height: i32, seed: u32) -> Pixel {
    let depth = y - height;
    let noise = (hash32(seed, x as u32, y as u32 ^ NOISE_SALT) % (2 * NOISE_SPREAD as u32 + 1))
        as i32
        - NOISE_SPREAD;
    let Some(&(_, strength)) = DARKEN
        .iter()
        .rev()
        .find(|(start, _)| depth + noise >= *start)
    else {
        return pixel;
    };
    let amount = u32::from(strength);
    let target = abyss_color(deep);
    let base = if pixel[3] == 0 { deep } else { pixel };
    let mix = |from: u8, to: u8| {
        ((u32::from(from) * (255 - amount) + u32::from(to) * amount) / 255) as u8
    };
    [
        mix(base[0], target[0]),
        mix(base[1], target[1]),
        mix(base[2], target[2]),
        255,
    ]
}

struct Side<'a> {
    column: &'a [Pixel],
    floor: i32,
    floor_here: i32,
    x: i32,
    seed: u32,
    height: i32,
    deep: Pixel,
}

impl Side<'_> {
    fn pixel(&self, y: i32) -> Pixel {
        let last = self.height - 1;
        let sunk = self.floor_here - self.floor;
        if y < self.floor {
            return self.column[y.min(last) as usize];
        }
        if y < self.floor_here {
            return self.column[(self.floor - 1).clamp(0, last) as usize];
        }
        if !is_rock_at(self.x, y, self.seed, self.height) {
            return self.deep;
        }
        let source = (y - sunk).min(last);
        let dither = (hash32(self.seed, self.x as u32, y as u32 ^ DITHER_SALT) & 1) as i32;
        self.column[(source + dither).min(last) as usize]
    }
}

fn put(image: &mut RgbaImage, x: i32, y: i32, pixel: Pixel) {
    let index = (y as usize * image.width as usize + x as usize) * 4;
    image.pixels[index..index + 4].copy_from_slice(&pixel);
}

pub fn compose(edges: &EdgeColumns, seed: u32) -> RgbaImage {
    let (width, height) = (edges.width, edges.height);
    let (image_width, image_height) = image_size((width, height));
    let mut image = RgbaImage::new(image_width as u32, image_height as u32);
    let bottom_target = height + BOTTOM_ROWS + SEABED_BUMP;
    let sides = [
        (&edges.left, edges.left_floor, seed ^ LEFT_SALT, true),
        (&edges.right, edges.right_floor, seed ^ RIGHT_SALT, false),
    ];
    for (column, floor, side_seed, is_left) in sides {
        let profile = seabed_profile(floor, bottom_target, side_seed, FRINGE_COLUMNS);
        for distance in 1..=FRINGE_COLUMNS {
            let (image_x, x) = if is_left {
                (FRINGE_COLUMNS - distance, -distance)
            } else {
                (FRINGE_COLUMNS + width + distance - 1, width - 1 + distance)
            };
            let side = Side {
                column,
                floor,
                floor_here: profile[(distance - 1) as usize],
                x,
                seed: side_seed,
                height,
                deep: edges.deep,
            };
            for y in 0..image_height {
                let pixel = darkened(side.pixel(y), edges.deep, x, y, height, side_seed);
                put(&mut image, image_x, y, pixel);
            }
        }
    }
    for x in 0..width {
        for y in height - edges.seam_rows..image_height {
            let pixel = if is_rock_at(x, y, seed, height) {
                let noise = hash32(seed, x as u32, (y as u32) << 8 ^ SAMPLE_SALT);
                let row = (noise % edges.sample_rows as u32) as usize;
                let shift = ((noise >> 8) % 3) as i32 - 1;
                let column = (x + shift).clamp(0, width - 1) as usize;
                let sample = edges.bottom[row * width as usize + column];
                if sample[3] == 0 { edges.deep } else { sample }
            } else {
                edges.deep
            };
            put(
                &mut image,
                FRINGE_COLUMNS + x,
                y,
                darkened(pixel, edges.deep, x, y, height, seed),
            );
        }
    }
    image
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FarTile {
    pub dest_x: i32,
    pub width: i32,
    pub flipped: bool,
}

pub fn far_tiles(edge: i32, direction: i32, span: i32) -> Vec<FarTile> {
    let width = FAR_TILE;
    let mut tiles = Vec::new();
    let mut index = 0;
    loop {
        let dest_x = if direction < 0 {
            edge - (index + 1) * width
        } else {
            edge + index * width
        };
        let visible = if direction < 0 {
            dest_x + width > 0
        } else {
            dest_x < span
        };
        if !visible || (direction < 0 && edge <= 0) || (direction > 0 && edge >= span) {
            return tiles;
        }
        tiles.push(FarTile {
            dest_x,
            width,
            flipped: index % 2 == 0,
        });
        index += 1;
    }
}

pub struct Fringe {
    texture: Texture2D,
    grid: (i32, i32),
    abyss: Color,
    seam_rows: i32,
}

impl Fringe {
    pub fn new(
        rl: &mut RaylibHandle,
        thread: &RaylibThread,
        image: &RgbaImage,
        grid: (i32, i32),
        seam_rows: i32,
    ) -> Fringe {
        let last = image.get(0, image.height - 1);
        Fringe {
            texture: rgba_texture(rl, thread, image),
            grid,
            abyss: Color::new(last.r, last.g, last.b, 255),
            seam_rows,
        }
    }

    pub fn draw_seam(&self, d: &mut impl RaylibDraw, mapping: &SceneryMapping) {
        let (width, height) = self.grid;
        let scale = mapping.scale;
        let rows = self.seam_rows;
        if rows == 0 {
            return;
        }
        d.draw_texture_pro(
            &self.texture,
            Rectangle::new(
                FRINGE_COLUMNS as f32,
                (height - rows) as f32,
                width as f32,
                rows as f32,
            ),
            Rectangle::new(
                mapping.column_px(0.0, 1.0) as f32,
                mapping.row_px(height - rows) as f32,
                (width * scale) as f32,
                (rows * scale) as f32,
            ),
            Vector2::zero(),
            0.0,
            Color::WHITE,
        );
    }

    pub fn draw(&self, d: &mut impl RaylibDraw, mapping: &SceneryMapping) {
        let (image_width, image_height) = image_size(self.grid);
        let scale = mapping.scale;
        let left = mapping.column_px(-FRINGE_COLUMNS as f32, 1.0);
        let top = mapping.row_px(0);
        let (width_px, height_px) = (image_width * scale, image_height * scale);
        let (target_width, target_height) = (mapping.width_px(), mapping.size_cells.1 * scale);
        d.draw_texture_pro(
            &self.texture,
            Rectangle::new(0.0, 0.0, image_width as f32, image_height as f32),
            Rectangle::new(left as f32, top as f32, width_px as f32, height_px as f32),
            Vector2::zero(),
            0.0,
            Color::WHITE,
        );
        let tile_px = FAR_TILE * scale;
        let sides = [
            (left, -1, 0.0),
            (left + width_px, 1, (image_width - FAR_TILE) as f32),
        ];
        for (edge, direction, source_x) in sides {
            for tile in far_tiles(edge, direction, target_width) {
                let sign = if tile.flipped { -1.0 } else { 1.0 };
                let source =
                    Rectangle::new(source_x, 0.0, sign * FAR_TILE as f32, image_height as f32);
                let dest = Rectangle::new(
                    tile.dest_x as f32,
                    top as f32,
                    tile_px as f32,
                    height_px as f32,
                );
                d.draw_texture_pro(
                    &self.texture,
                    source,
                    dest,
                    Vector2::zero(),
                    0.0,
                    Color::WHITE,
                );
            }
        }
        let below = top + height_px;
        if below < target_height {
            d.draw_rectangle(0, below, target_width, target_height - below, self.abyss);
        }
    }
}

pub fn fringe_seed(world_seed: u64) -> u32 {
    (world_seed ^ (world_seed >> 32)) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::Look;
    use sf_game::Season;

    const WIDTH: i32 = 40;
    const HEIGHT: i32 = 120;
    const SEA: i32 = 30;
    const BED: i32 = 100;

    fn look() -> Look {
        Look {
            season: Season::Printemps,
            holiday: None,
        }
    }

    fn sea_world() -> World {
        let mut world = World::new(WIDTH, HEIGHT, 4);
        for x in 0..WIDTH {
            for y in SEA..HEIGHT {
                let material = if y >= HEIGHT - 2 {
                    Material::Bedrock
                } else if y >= BED {
                    Material::Rock
                } else {
                    Material::Water
                };
                world.place(x, y, material);
            }
        }
        world
    }

    fn edges() -> EdgeColumns {
        let look = look();
        sample_edges(&sea_world(), &look.palette(), look.water(), SEA)
    }

    fn pixel_at(image: &RgbaImage, x: i32, y: i32) -> Pixel {
        let color = image.get(x as u32, y as u32);
        [color.r, color.g, color.b, color.a]
    }

    #[test]
    fn off_grid_sea_matches_the_edge_column_colors() {
        let edges = edges();
        assert_eq!(edges.left_floor, BED);
        let image = compose(&edges, 9);
        for distance in 1..=FRINGE_COLUMNS {
            let left = FRINGE_COLUMNS - distance;
            let right = FRINGE_COLUMNS + WIDTH + distance - 1;
            for y in 0..BED {
                assert_eq!(
                    pixel_at(&image, left, y),
                    edges.left[y as usize],
                    "{distance} {y}"
                );
                assert_eq!(
                    pixel_at(&image, right, y),
                    edges.right[y as usize],
                    "{distance} {y}"
                );
            }
        }
        let water = look().water();
        assert_eq!(
            edges.left[SEA as usize],
            [
                water.surface.r,
                water.surface.g,
                water.surface.b,
                water.surface.a
            ]
        );
        assert_eq!(
            edges.left[BED as usize - 1],
            [water.deep.r, water.deep.g, water.deep.b, water.deep.a]
        );
    }

    #[test]
    fn seabed_profile_starts_at_the_edge_floor() {
        for seed in 0..32 {
            let profile = seabed_profile(
                BED,
                HEIGHT + BOTTOM_ROWS + SEABED_BUMP,
                seed,
                FRINGE_COLUMNS,
            );
            assert_eq!(profile.len(), FRINGE_COLUMNS as usize);
            assert_eq!(profile[0], BED);
            assert!(profile.iter().all(|&floor| floor >= BED));
            assert!(profile[FRINGE_COLUMNS as usize - 1] >= HEIGHT + BOTTOM_ROWS);
            assert!(
                profile[(FRINGE_COLUMNS - FAR_TILE) as usize..]
                    .iter()
                    .all(|&floor| floor >= HEIGHT + BOTTOM_ROWS)
            );
            assert!(
                profile
                    .windows(2)
                    .all(|pair| pair[1] >= pair[0] - 2 * SEABED_BUMP)
            );
        }
    }

    #[test]
    fn grid_bottom_edge_is_not_straight() {
        let image = compose(&edges(), 5);
        let mut ends: Vec<i32> = (0..480).map(|x| bottom_edge(x, 5, HEIGHT)).collect();
        assert!(
            ends.iter()
                .all(|&end| (HEIGHT + 12..=HEIGHT + 24).contains(&end))
        );
        ends.sort_unstable();
        ends.dedup();
        assert!(ends.len() >= 8, "{ends:?}");
        for x in 0..WIDTH {
            let end = bottom_edge(x, 5, HEIGHT);
            assert_eq!(pixel_at(&image, FRINGE_COLUMNS + x, HEIGHT)[3], 255);
            if end < HEIGHT + DARKEN[0].0 - NOISE_SPREAD {
                assert_eq!(
                    pixel_at(&image, FRINGE_COLUMNS + x, end + EDGE_BAND),
                    edges().deep
                );
                assert_ne!(
                    pixel_at(&image, FRINGE_COLUMNS + x, end - EDGE_BAND),
                    edges().deep
                );
            }
        }
    }

    #[test]
    fn the_island_underside_dithers_into_deep_water_over_the_band() {
        let (mut rock, mut water) = (0, 0);
        for x in 0..480 {
            let start = bottom_edge(x, 5, HEIGHT) - EDGE_BAND / 2;
            for y in start..start + EDGE_BAND {
                if is_rock_at(x, y, 5, HEIGHT) {
                    rock += 1;
                } else {
                    water += 1;
                }
            }
        }
        assert!(rock > 480 && water > 480, "{rock} {water}");
    }

    #[test]
    fn the_underside_has_no_vertical_stripes() {
        let image = compose(&edges(), 5);
        let (mut equal, mut total) = (0, 0);
        for x in 0..WIDTH - 1 {
            for y in HEIGHT..HEIGHT + 8 {
                total += 1;
                if pixel_at(&image, FRINGE_COLUMNS + x, y)
                    == pixel_at(&image, FRINGE_COLUMNS + x + 1, y)
                {
                    equal += 1;
                }
            }
        }
        assert!(equal * 2 < total, "{equal} {total}");
    }

    #[test]
    fn no_straight_horizontal_edge_below_the_grid() {
        for seed in 0..8 {
            let image = compose(&edges(), seed);
            for y in HEIGHT + 1..image.height as i32 {
                let unchanged = (0..image.width as i32)
                    .filter(|&x| pixel_at(&image, x, y) == pixel_at(&image, x, y - 1))
                    .count();
                assert!(unchanged > 0, "seed {seed} row {y}");
            }
        }
    }

    #[test]
    fn the_bedrock_rows_are_hidden_behind_the_continued_rock() {
        let edges = edges();
        assert_eq!(edges.seam_rows, 2);
        let image = compose(&edges, 5);
        let bedrock = RenderPalette::standard().colors(Material::Bedrock);
        for row in 0..edges.seam_rows {
            for x in 0..WIDTH {
                let pixel = pixel_at(&image, FRINGE_COLUMNS + x, HEIGHT - edges.seam_rows + row);
                assert!(!bedrock.iter().any(|shade| shade[..3] == pixel[..3]));
                assert_eq!(pixel[3], 255);
            }
        }
    }

    #[test]
    fn the_last_row_is_one_dark_deep_water_color() {
        let edges = edges();
        let image = compose(&edges, 5);
        let last = image.height as i32 - 1;
        let expected = abyss_color(edges.deep);
        for x in 0..image.width as i32 {
            assert_eq!(pixel_at(&image, x, last), expected);
        }
        assert_eq!(expected[3], 255);
        assert!(expected[2] > expected[0]);
    }

    #[test]
    fn rows_below_the_grid_are_never_transparent() {
        let image = compose(&edges(), 5);
        for y in HEIGHT..image.height as i32 {
            for x in 0..image.width as i32 {
                assert!(pixel_at(&image, x, y)[3] > 0, "{x} {y}");
            }
        }
    }

    #[test]
    fn the_far_tile_mirrors_the_outer_columns() {
        let spans = far_tiles(100, -1, 400);
        assert!(spans.iter().all(|tile| tile.width == FAR_TILE));
        assert_eq!(spans[0].dest_x, 100 - FAR_TILE);
        assert!(spans[0].flipped);
        assert!(!spans[1].flipped);
        assert!(spans.last().is_some_and(|tile| tile.dest_x + FAR_TILE > 0));
        assert!(far_tiles(0, -1, 400).is_empty());
    }

    #[test]
    fn rects_outside_the_grid_sample_the_edge_column() {
        assert_eq!(
            inside_grid(IRect::new(-7, 3, -3, 12), 40),
            IRect::new(0, 3, 4, 12)
        );
        assert_eq!(
            inside_grid(IRect::new(38, 3, 42, 12), 40),
            IRect::new(35, 3, 39, 12)
        );
        assert_eq!(
            inside_grid(IRect::new(10, 3, 14, 12), 40),
            IRect::new(10, 3, 14, 12)
        );
    }

    #[test]
    fn only_edge_changes_stale_the_fringe() {
        let grid = (480, 270);
        assert!(edges_touched(IRect::new(0, 10, 3, 20), grid));
        assert!(edges_touched(IRect::new(470, 10, 479, 20), grid));
        assert!(edges_touched(IRect::new(100, 260, 120, 269), grid));
        assert!(!edges_touched(IRect::new(100, 10, 120, 20), grid));
        assert!(!edges_touched(IRect::EMPTY, grid));
    }
}
