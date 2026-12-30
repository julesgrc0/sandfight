use crate::gfx::{color, faded, mixed};
use crate::look::{Look as GameLook, WaterColors, sky_bands};
use crate::scenery::{Layer, Scenery, SceneryItem};
use crate::sprite_atlas::{Sprite, SpriteAtlas};
use raylib::prelude::*;
use sf_assets::look::{Look, styled};
use sf_assets::{Catalog, Rgba, RgbaImage, SpriteId, Team, palette_color};
use sf_core::hash32;
use sf_game::Season;
use sf_sim::Material;

const ISLAND_TINT: Rgba = Rgba::hex(0x6d8096);
const BAND_EDGES: [f32; 3] = [0.6, 0.35, 0.15];
const BAND_BLEND_ROWS: i32 = 2;
const SEA_BAND_DEPTH: f32 = 0.08;
const SEA_BAND_DEEPENING: f32 = 0.5;
const SPARKLE_COUNT: u32 = 32;
const SPARKLE_ROWS: i32 = 6;
const SPARKLE_SECONDS: f32 = 0.5;
const ISLAND_SIZE: (i32, i32) = (1024, 32);
const ISLAND_PARALLAX: f32 = 0.2;
const ISLAND_BODY_SKY: f32 = 0.5;
const ISLAND_CREST_LIGHT: f32 = 0.25;
const ISLAND_COUNT: u32 = 9;
const ISLAND_SNOW_ROWS: u32 = 3;
const SNOW_BASE: Rgba = Rgba::hex(0xf2f6ff);
const SNOW_SHADE: Rgba = Rgba::hex(0xd6e2f0);
const ISLAND_HALF_WIDTH: (u32, u32) = (24, 70);
const ISLAND_PEAK: (u32, u32) = (6, 20);
const FAR_PARALLAX: f32 = 0.45;
const CHECKER_SIZE: (i32, i32) = (256, BAND_BLEND_ROWS);
const REACH: i32 = 65536;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SceneryMapping {
    pub origin_cell: (i32, i32),
    pub size_cells: (i32, i32),
    pub scale: i32,
    pub offset_px: (i32, i32),
}

impl SceneryMapping {
    pub fn row_px(&self, row: i32) -> i32 {
        (row - self.origin_cell.1) * self.scale + self.offset_px.1
    }

    pub fn column_px(&self, column: f32, parallax: f32) -> i32 {
        let origin = self.origin_cell.0 as f32 * parallax;
        ((column - origin).round() as i32) * self.scale + self.offset_px.0
    }
}

fn base_tint() -> Rgba {
    let [r, g, b, a] = Material::Bedrock
        .props()
        .colors
        .into_iter()
        .min_by_key(|[r, g, b, _]| u32::from(*r) + u32::from(*g) + u32::from(*b))
        .unwrap_or_default();
    Rgba { r, g, b, a }
}

pub fn island_heights(seed: u64) -> Vec<u8> {
    let width = ISLAND_SIZE.0 as u32;
    let mut heights = vec![0u8; width as usize];
    let salt = (seed ^ (seed >> 32)) as u32;
    for island in 0..ISLAND_COUNT {
        let pick =
            |kind: u32, low: u32, high: u32| low + hash32(salt, island, kind) % (high - low + 1);
        let center = pick(0, 0, width - 1) as i32;
        let half = pick(1, ISLAND_HALF_WIDTH.0, ISLAND_HALF_WIDTH.1) as i32;
        let peak = pick(2, ISLAND_PEAK.0, ISLAND_PEAK.1) as f32;
        for offset in -half..=half {
            let ratio = offset as f32 / half as f32;
            let rows = (peak * (1.0 - ratio * ratio)).round() as u8;
            let column = (center + offset).rem_euclid(width as i32) as usize;
            heights[column] = heights[column].max(rows);
        }
    }
    heights
}

fn island_image(seed: u64, sky: Rgba, snowy: bool) -> RgbaImage {
    let body = mixed(sky, ISLAND_TINT, ISLAND_BODY_SKY);
    let crest = mixed(body, palette_color('w').unwrap_or(body), ISLAND_CREST_LIGHT);
    let mut image = RgbaImage::new(ISLAND_SIZE.0 as u32, ISLAND_SIZE.1 as u32);
    for (column, &rows) in island_heights(seed).iter().enumerate() {
        for row in 0..u32::from(rows) {
            let y = ISLAND_SIZE.1 as u32 - 1 - row;
            let depth = u32::from(rows) - 1 - row;
            let tint = if snowy && depth < ISLAND_SNOW_ROWS {
                if depth + 1 == ISLAND_SNOW_ROWS {
                    SNOW_SHADE
                } else {
                    SNOW_BASE
                }
            } else if row + 1 == u32::from(rows) {
                crest
            } else {
                body
            };
            image.set(column as u32, y, tint);
        }
    }
    image
}

fn checker_image() -> RgbaImage {
    let mut image = RgbaImage::new(CHECKER_SIZE.0 as u32, CHECKER_SIZE.1 as u32);
    let white = Rgba::hex(0xffffff);
    for y in 0..image.height {
        for x in (y % 2..image.width).step_by(2) {
            image.set(x, y, white);
        }
    }
    image
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SeaColors {
    pub horizon: Rgba,
    pub shallow: [Rgba; 2],
    pub deep: Rgba,
}

pub fn sea_colors(water: WaterColors) -> SeaColors {
    SeaColors {
        horizon: water.surface,
        shallow: [
            water.body,
            mixed(water.body, water.deep, SEA_BAND_DEEPENING),
        ],
        deep: water.deep,
    }
}

pub struct SceneryView {
    catalog: Catalog,
    sprites: Vec<Vec<Sprite>>,
    look: Option<Look>,
    sky: Rgba,
    seed: u64,
    snowy: bool,
    bands: [Rgba; 4],
    sea: SeaColors,
    islands: Sprite,
    checker: Sprite,
    applied: Option<(Look, WaterColors)>,
}

fn repeated_columns(first: i32, count: i32, period: i32) -> impl Iterator<Item = (i32, i32, i32)> {
    let mut at = 0;
    std::iter::from_fn(move || {
        if at >= count {
            return None;
        }
        let from = (first + at).rem_euclid(period);
        let length = (period - from).min(count - at);
        let piece = (from, length, at);
        at += length;
        Some(piece)
    })
}

fn sprite_ids() -> impl Iterator<Item = SpriteId> {
    [
        SpriteId::SkyGull,
        SpriteId::SkyGoose,
        SpriteId::SkyBat,
        SpriteId::CloudSmall,
        SpriteId::CloudMedium,
        SpriteId::CloudLarge,
        SpriteId::CloudPuff,
        SpriteId::SkyBoat,
        SpriteId::SkyFloe,
        SpriteId::DecorFlower,
        SpriteId::DecorBush,
        SpriteId::DecorPebble,
        SpriteId::DecorMushroom,
        SpriteId::DecorReed,
        SpriteId::DecorCactus,
        SpriteId::DecorDryGrass,
        SpriteId::DecorLeaves,
        SpriteId::DecorCrystal,
        SpriteId::DecorBones,
        SpriteId::DecorCaveMushroom,
        SpriteId::DecorStalagmite,
        SpriteId::DecorMineSupport,
        SpriteId::DecorLantern,
        SpriteId::DecorMineCart,
        SpriteId::DecorRails,
        SpriteId::DecorSkull,
        SpriteId::DecorRibs,
        SpriteId::DecorPickaxe,
        SpriteId::DecorShovel,
        SpriteId::DecorBarrel,
        SpriteId::DecorBrokenCrate,
        SpriteId::DecorUrn,
        SpriteId::DecorHelmet,
        SpriteId::DecorCampfire,
        SpriteId::DecorFossil,
    ]
    .into_iter()
}

impl SceneryView {
    pub fn load(atlas: &mut SpriteAtlas, catalog: Catalog) -> SceneryView {
        let bands = sky_bands(Look::Printemps);
        let sky = bands[2];
        let water = GameLook {
            season: Season::Printemps,
            holiday: None,
        }
        .water();
        let mut view = SceneryView {
            catalog,
            sprites: SpriteId::ALL.iter().map(|_| Vec::new()).collect(),
            look: None,
            sky,
            seed: 0,
            snowy: false,
            bands,
            sea: sea_colors(water),
            islands: atlas.insert(&island_image(0, sky, false)),
            checker: atlas.insert(&checker_image()),
            applied: None,
        };
        view.reload_sprites(atlas, Look::Printemps);
        view
    }

    pub fn reload(&mut self, atlas: &mut SpriteAtlas, catalog: Catalog) {
        self.catalog = catalog;
        self.reload_sprites(atlas, self.look.unwrap_or(Look::Printemps));
    }

    fn reload_sprites(&mut self, atlas: &mut SpriteAtlas, look: Look) {
        for id in sprite_ids() {
            let frames = self.catalog.sprite(id).frames.len();
            let old = std::mem::take(&mut self.sprites[id as usize]);
            self.sprites[id as usize] = (0..frames)
                .map(|frame| {
                    let image = styled(&self.catalog, id, frame, Team::Red, look);
                    atlas.store(old.get(frame), &image)
                })
                .collect();
        }
    }

    pub fn set_seed(&mut self, atlas: &mut SpriteAtlas, seed: u64) {
        if self.seed != seed {
            self.seed = seed;
            let image = island_image(seed, self.sky, self.snowy);
            self.islands = atlas.store(Some(&self.islands), &image);
        }
    }

    pub fn set_look(&mut self, atlas: &mut SpriteAtlas, look: Look, water: WaterColors) {
        let wanted = (look, water);
        if self.applied.as_ref() == Some(&wanted) {
            return;
        }
        self.applied = Some(wanted);
        self.bands = sky_bands(look);
        let sky = self.bands[2];
        self.sea = sea_colors(water);
        let snowy = matches!(look, Look::Hiver | Look::Noel | Look::NouvelAn);
        if self.sky != sky || self.snowy != snowy {
            self.sky = sky;
            self.snowy = snowy;
            let image = island_image(self.seed, sky, self.snowy);
            self.islands = atlas.store(Some(&self.islands), &image);
        }
        if self.look != Some(look) {
            self.reload_sprites(atlas, look);
            self.look = Some(look);
        }
    }

    pub fn sprite(&self, id: SpriteId, frame: usize) -> Option<&Sprite> {
        self.sprites[id as usize].get(frame)
    }

    fn fill_rows(d: &mut impl RaylibDraw, mapping: &SceneryMapping, rows: (i32, i32), tint: Rgba) {
        let (top, bottom) = (mapping.row_px(rows.0), mapping.row_px(rows.1));
        if bottom > top {
            d.draw_rectangle(-REACH, top, REACH * 2, bottom - top, color(tint));
        }
    }

    pub fn draw_base(&self, d: &mut impl RaylibDraw, mapping: &SceneryMapping, row: i32) {
        let bottom = mapping.origin_cell.1 + mapping.size_cells.1;
        Self::fill_rows(d, mapping, (row, bottom), base_tint());
    }

    pub fn draw(
        &self,
        d: &mut impl RaylibDraw,
        scenery: &Scenery,
        mapping: &SceneryMapping,
        seconds: f32,
    ) {
        let config = scenery.config();
        let horizon = config.sea_level;
        let height = config.world.1 as f32;
        self.draw_sky(d, mapping, horizon, height);
        self.draw_islands(d, mapping, horizon);
        if config.painted_sea {
            self.draw_sea(d, mapping, horizon, height, seconds, config.seed);
        }
        for item in scenery.items().filter(|item| item.layer == Layer::Far) {
            self.draw_item(d, mapping, &item, FAR_PARALLAX);
        }
        self.draw_cloud_pixels(d, scenery, mapping, Layer::Far, FAR_PARALLAX);
        for item in scenery.items().filter(|item| item.layer == Layer::Near) {
            self.draw_item(d, mapping, &item, 1.0);
        }
        self.draw_cloud_pixels(d, scenery, mapping, Layer::Near, 1.0);
    }

    fn draw_sky(
        &self,
        d: &mut impl RaylibDraw,
        mapping: &SceneryMapping,
        horizon: i32,
        height: f32,
    ) {
        let edges: Vec<i32> = BAND_EDGES
            .iter()
            .map(|fraction| horizon - (fraction * height) as i32)
            .collect();
        let tops = [mapping.origin_cell.1 - REACH, edges[0], edges[1], edges[2]];
        let bottoms = [edges[0], edges[1], edges[2], horizon];
        for index in 0..4 {
            Self::fill_rows(d, mapping, (tops[index], bottoms[index]), self.bands[index]);
        }
        let first = mapping.origin_cell.0;
        for (index, edge) in edges.iter().enumerate() {
            let left = mapping.column_px(first as f32, 1.0);
            let columns = mapping.size_cells.0 + 2;
            for (from, length, at) in repeated_columns(first + edge, columns, CHECKER_SIZE.0) {
                self.checker.draw_part(
                    d,
                    Rectangle::new(from as f32, 0.0, length as f32, BAND_BLEND_ROWS as f32),
                    Rectangle::new(
                        (left + at * mapping.scale) as f32,
                        mapping.row_px(*edge) as f32,
                        (length * mapping.scale) as f32,
                        (BAND_BLEND_ROWS * mapping.scale) as f32,
                    ),
                    false,
                    color(self.bands[index]),
                );
            }
        }
    }

    fn draw_islands(&self, d: &mut impl RaylibDraw, mapping: &SceneryMapping, horizon: i32) {
        let first = (mapping.origin_cell.0 as f32 * ISLAND_PARALLAX).floor() as i32;
        for (from, length, at) in repeated_columns(first, mapping.size_cells.0, ISLAND_SIZE.0) {
            self.islands.draw_part(
                d,
                Rectangle::new(from as f32, 0.0, length as f32, ISLAND_SIZE.1 as f32),
                Rectangle::new(
                    (mapping.offset_px.0 + at * mapping.scale) as f32,
                    mapping.row_px(horizon - ISLAND_SIZE.1) as f32,
                    (length * mapping.scale) as f32,
                    (ISLAND_SIZE.1 * mapping.scale) as f32,
                ),
                false,
                Color::WHITE,
            );
        }
    }

    fn draw_sea(
        &self,
        d: &mut impl RaylibDraw,
        mapping: &SceneryMapping,
        horizon: i32,
        height: f32,
        seconds: f32,
        seed: u64,
    ) {
        let shallow_rows = (SEA_BAND_DEPTH * height) as i32;
        let half = (shallow_rows / 2).max(1);
        Self::fill_rows(d, mapping, (horizon, horizon + 1), self.sea.horizon);
        Self::fill_rows(
            d,
            mapping,
            (horizon + 1, horizon + 1 + half),
            self.sea.shallow[0],
        );
        Self::fill_rows(
            d,
            mapping,
            (horizon + 1 + half, horizon + 1 + shallow_rows),
            self.sea.shallow[1],
        );
        Self::fill_rows(
            d,
            mapping,
            (
                horizon + 1 + shallow_rows,
                mapping.origin_cell.1 + mapping.size_cells.1 + REACH,
            ),
            self.sea.deep,
        );
        let step = (seconds / SPARKLE_SECONDS).max(0.0) as u32;
        let salt = (seed ^ (seed >> 32)) as u32 ^ step;
        let white = palette_color('w').unwrap_or(self.sea.horizon);
        for index in 0..SPARKLE_COUNT {
            let hash = hash32(salt, index, 0x5EA);
            let column = mapping.origin_cell.0 + (hash % mapping.size_cells.0.max(1) as u32) as i32;
            let row = horizon + 1 + ((hash >> 16) % SPARKLE_ROWS as u32) as i32;
            d.draw_rectangle(
                mapping.column_px(column as f32, 1.0),
                mapping.row_px(row),
                mapping.scale,
                mapping.scale,
                color(white),
            );
        }
    }

    pub fn draw_foreground(
        &self,
        d: &mut impl RaylibDraw,
        scenery: &Scenery,
        zoom: f32,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        for item in scenery.foreground_items() {
            let Some(sprite) = self.sprites[item.id as usize].get(item.frame) else {
                continue;
            };
            let at = to_screen((item.x.round() as i32, item.y.round() as i32));
            sprite.draw_scaled(
                d,
                Vector2::new(at.0 as f32, at.1 as f32),
                zoom,
                color(faded(Rgba::hex(0xffffff), item.alpha)),
            );
        }
    }

    fn draw_cloud_pixels(
        &self,
        d: &mut impl RaylibDraw,
        scenery: &Scenery,
        mapping: &SceneryMapping,
        layer: Layer,
        parallax: f32,
    ) {
        for pixel in scenery.cloud_pixels().filter(|pixel| pixel.layer == layer) {
            let Some(sprite) = self.sprites[pixel.id as usize].first() else {
                continue;
            };
            let dest = Rectangle::new(
                mapping.column_px(pixel.x, parallax) as f32,
                mapping.row_px(pixel.y.round() as i32) as f32,
                mapping.scale as f32,
                mapping.scale as f32,
            );
            sprite.draw_part(
                d,
                Rectangle::new(pixel.source.0 as f32, pixel.source.1 as f32, 1.0, 1.0),
                dest,
                false,
                color(faded(Rgba::hex(0xffffff), pixel.alpha)),
            );
        }
    }

    fn draw_item(
        &self,
        d: &mut impl RaylibDraw,
        mapping: &SceneryMapping,
        item: &SceneryItem,
        parallax: f32,
    ) {
        let Some(sprite) = self.sprites[item.id as usize].get(item.frame) else {
            return;
        };
        let dest = Rectangle::new(
            mapping.column_px(item.x, parallax) as f32,
            mapping.row_px(item.y.round() as i32) as f32,
            (sprite.width() * mapping.scale) as f32,
            (sprite.height() * mapping.scale) as f32,
        );
        let tint = color(faded(Rgba::hex(0xffffff), item.alpha));
        sprite.draw(d, dest, item.mirrored, tint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_pixels_of_decor_sprites_carry_no_color() {
        let catalog = Catalog::load();
        let decor = sprite_ids().filter(|id| id.name().starts_with("decor_"));
        for id in decor {
            for frame in 0..catalog.sprite(id).frames.len() {
                for look in Look::ALL {
                    let image = styled(&catalog, id, frame, Team::Red, look);
                    let tinted = image
                        .pixels
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .any(|pixel| pixel[3] == 0 && *pixel != [0; 4]);
                    assert!(!tinted, "{} {frame} {}", id.name(), look.name());
                }
            }
        }
    }

    fn water() -> WaterColors {
        GameLook {
            season: Season::Printemps,
            holiday: None,
        }
        .water()
    }

    fn sky() -> Rgba {
        Rgba::hex(0x8fa3b0)
    }

    #[test]
    fn mapping_puts_the_horizon_on_the_sea_level() {
        let mapping = SceneryMapping {
            origin_cell: (10, 20),
            size_cells: (200, 100),
            scale: 4,
            offset_px: (3, 5),
        };
        assert_eq!(mapping.row_px(100), (100 - 20) * 4 + 5);
        assert_eq!(mapping.row_px(20), 5);
        assert_eq!(mapping.column_px(10.0, 1.0), 3);
        assert_eq!(mapping.column_px(30.0, 1.0), 83);
        let shifted = mapping.column_px(30.0, 0.5);
        assert_eq!(shifted, (30 - 5) * 4 + 3);
    }

    #[test]
    fn repeated_columns_cover_the_view_without_gap() {
        for (first, count, period) in [(0, 10, 4), (-7, 23, 5), (1020, 30, 1024), (3, 1, 256)] {
            let mut covered = Vec::new();
            for (from, length, at) in repeated_columns(first, count, period) {
                assert_eq!(at, covered.len() as i32);
                assert!(from >= 0 && from + length <= period);
                covered.extend(from..from + length);
            }
            let expected: Vec<i32> = (first..first + count)
                .map(|column| column.rem_euclid(period))
                .collect();
            assert_eq!(covered, expected);
        }
    }

    #[test]
    fn the_checker_alternates_when_repeated() {
        let image = checker_image();
        let filled =
            |x: i32, y: i32| image.get(x.rem_euclid(CHECKER_SIZE.0) as u32, y as u32).a > 0;
        for y in 0..CHECKER_SIZE.1 {
            for x in -3..CHECKER_SIZE.0 + 3 {
                assert_eq!(filled(x, y), (x + y).rem_euclid(2) == 0, "{x} {y}");
            }
        }
    }

    #[test]
    fn snowy_islands_have_white_crests() {
        let snowy = island_image(5, sky(), true);
        let plain = island_image(5, sky(), false);
        assert_ne!(snowy, plain);
        let heights = island_heights(5);
        let column = heights.iter().position(|&rows| rows > 4).unwrap();
        let top = ISLAND_SIZE.1 as u32 - u32::from(heights[column]);
        assert_eq!(snowy.get(column as u32, top), SNOW_BASE);
    }

    #[test]
    fn islands_rise_from_the_horizon_and_wrap() {
        let heights = island_heights(5);
        assert_eq!(heights.len(), 1024);
        assert!(heights.iter().any(|&rows| rows >= 6));
        assert!(heights.iter().all(|&rows| rows <= 20));
        assert_eq!(heights, island_heights(5));
        assert_ne!(heights, island_heights(6));
        let image = island_image(5, sky(), false);
        assert_eq!(image.get(0, 0).a, 0);
    }

    #[test]
    fn sea_gets_darker_with_depth() {
        let sea = sea_colors(water());
        assert!(sea.deep.luma() < sea.shallow[0].luma());
        assert!(sea.horizon.luma() > sea.shallow[1].luma());
    }
}
