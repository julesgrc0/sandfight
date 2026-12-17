use crate::gfx::{color, faded, mixed};
use crate::scenery::{Layer, Scenery, SceneryItem};
use crate::ui::rgba_texture;
use raylib::prelude::*;
use sf_assets::look::{Look, styled};
use sf_assets::{Catalog, Rgba, RgbaImage, SpriteId, Team, palette_color};
use sf_core::hash32;
use sf_sim::{Material, RenderPalette};

const NIGHT: Rgba = Rgba::hex(0x2a3a66);
const ISLAND_TINT: Rgba = Rgba::hex(0x6d8096);
const VALENTINE_GLOW: Rgba = Rgba::hex(0xffa0d0);
const TOP_BAND_NIGHT: f32 = 0.12;
const UPPER_BAND_NIGHT: f32 = 0.06;
const HORIZON_GLOW: f32 = 0.12;
const HALLOWEEN_GLOW: f32 = 0.22;
const VALENTINE_GLOW_AMOUNT: f32 = 0.18;
const BAND_EDGES: [f32; 3] = [0.6, 0.35, 0.15];
const BAND_BLEND_ROWS: i32 = 2;
const HORIZON_LINE_LIGHT: f32 = 0.3;
const SEA_BAND_SKY: f32 = 0.25;
const SEA_BAND_DEPTH: f32 = 0.08;
const SPARKLE_COUNT: u32 = 32;
const SPARKLE_ROWS: i32 = 6;
const SPARKLE_SECONDS: f32 = 0.5;
const ISLAND_SIZE: (i32, i32) = (1024, 32);
const ISLAND_PARALLAX: f32 = 0.2;
const ISLAND_BODY_SKY: f32 = 0.5;
const ISLAND_CREST_LIGHT: f32 = 0.25;
const ISLAND_COUNT: u32 = 9;
const ISLAND_HALF_WIDTH: (u32, u32) = (24, 70);
const ISLAND_PEAK: (u32, u32) = (6, 20);
const FAR_PARALLAX: f32 = 0.45;
const CHECKER_SIZE: (i32, i32) = (2, 2);
const REPEATED_TEXTURES: [(i32, i32); 2] = [ISLAND_SIZE, CHECKER_SIZE];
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

    pub fn width_px(&self) -> i32 {
        self.size_cells.0 * self.scale
    }
}

pub fn repeated_texture_sizes() -> [(i32, i32); 2] {
    REPEATED_TEXTURES
}

pub fn sky_bands(sky: Rgba, look: Look) -> [Rgba; 4] {
    let glow = match look {
        Look::Halloween => (palette_color('z').unwrap_or(sky), HALLOWEEN_GLOW),
        Look::SaintValentin => (VALENTINE_GLOW, VALENTINE_GLOW_AMOUNT),
        _ => (palette_color('w').unwrap_or(sky), HORIZON_GLOW),
    };
    [
        mixed(sky, NIGHT, TOP_BAND_NIGHT),
        mixed(sky, NIGHT, UPPER_BAND_NIGHT),
        sky,
        mixed(sky, glow.0, glow.1),
    ]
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

fn island_image(seed: u64, sky: Rgba) -> RgbaImage {
    let body = mixed(sky, ISLAND_TINT, ISLAND_BODY_SKY);
    let crest = mixed(body, palette_color('w').unwrap_or(body), ISLAND_CREST_LIGHT);
    let mut image = RgbaImage::new(ISLAND_SIZE.0 as u32, ISLAND_SIZE.1 as u32);
    for (column, &rows) in island_heights(seed).iter().enumerate() {
        for row in 0..u32::from(rows) {
            let y = ISLAND_SIZE.1 as u32 - 1 - row;
            image.set(
                column as u32,
                y,
                if row + 1 == u32::from(rows) {
                    crest
                } else {
                    body
                },
            );
        }
    }
    image
}

fn checker_image() -> RgbaImage {
    let mut image = RgbaImage::new(CHECKER_SIZE.0 as u32, CHECKER_SIZE.1 as u32);
    let white = Rgba::hex(0xffffff);
    image.set(0, 0, white);
    image.set(1, 1, white);
    image
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SeaColors {
    pub horizon: Rgba,
    pub shallow: [Rgba; 2],
    pub deep: Rgba,
}

pub fn sea_colors(palette: &RenderPalette, sky: Rgba) -> SeaColors {
    let mut shades: Vec<Rgba> = palette
        .colors(Material::Water)
        .iter()
        .map(|&[r, g, b, a]| Rgba { r, g, b, a })
        .collect();
    shades.sort_by_key(|shade| shade.luma());
    let white = palette_color('w').unwrap_or(sky);
    SeaColors {
        horizon: mixed(shades[3], white, HORIZON_LINE_LIGHT),
        shallow: [
            mixed(shades[2], sky, SEA_BAND_SKY),
            mixed(shades[1], sky, SEA_BAND_SKY),
        ],
        deep: shades[0],
    }
}

pub struct SceneryView {
    catalog: Catalog,
    sprites: Vec<Vec<Texture2D>>,
    look: Option<Look>,
    sky: Rgba,
    seed: u64,
    bands: [Rgba; 4],
    sea: SeaColors,
    islands: Texture2D,
    checker: Texture2D,
    applied: Option<(Look, Rgba, RenderPalette)>,
}

fn repeated(texture: Texture2D, thread: &RaylibThread) -> Texture2D {
    texture.set_texture_wrap(thread, TextureWrap::TEXTURE_WRAP_REPEAT);
    texture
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
    ]
    .into_iter()
}

impl SceneryView {
    pub fn load(rl: &mut RaylibHandle, thread: &RaylibThread, catalog: Catalog) -> SceneryView {
        let sky = Rgba::hex(0x8fa3b0);
        let palette = RenderPalette::standard();
        let mut view = SceneryView {
            catalog,
            sprites: SpriteId::ALL.iter().map(|_| Vec::new()).collect(),
            look: None,
            sky,
            seed: 0,
            bands: sky_bands(sky, Look::Printemps),
            sea: sea_colors(&palette, sky),
            islands: repeated(rgba_texture(rl, thread, &island_image(0, sky)), thread),
            checker: repeated(rgba_texture(rl, thread, &checker_image()), thread),
            applied: None,
        };
        view.reload_sprites(rl, thread, Look::Printemps);
        view
    }

    pub fn reload(&mut self, rl: &mut RaylibHandle, thread: &RaylibThread, catalog: Catalog) {
        self.catalog = catalog;
        self.reload_sprites(rl, thread, self.look.unwrap_or(Look::Printemps));
    }

    fn reload_sprites(&mut self, rl: &mut RaylibHandle, thread: &RaylibThread, look: Look) {
        for id in sprite_ids() {
            let frames = self.catalog.sprite(id).frames.len();
            self.sprites[id as usize] = (0..frames)
                .map(|frame| {
                    let image = styled(&self.catalog, id, frame, Team::Red, look);
                    rgba_texture(rl, thread, &image)
                })
                .collect();
        }
    }

    pub fn set_seed(&mut self, rl: &mut RaylibHandle, thread: &RaylibThread, seed: u64) {
        if self.seed != seed {
            self.seed = seed;
            self.islands = repeated(
                rgba_texture(rl, thread, &island_image(seed, self.sky)),
                thread,
            );
        }
    }

    pub fn set_look(
        &mut self,
        rl: &mut RaylibHandle,
        thread: &RaylibThread,
        look: Look,
        sky: Rgba,
        palette: &RenderPalette,
    ) {
        let wanted = (look, sky, palette.clone());
        if self.applied.as_ref() == Some(&wanted) {
            return;
        }
        self.applied = Some(wanted);
        self.sea = sea_colors(palette, sky);
        self.bands = sky_bands(sky, look);
        if self.sky != sky {
            self.sky = sky;
            self.islands = repeated(
                rgba_texture(rl, thread, &island_image(self.seed, sky)),
                thread,
            );
        }
        if self.look != Some(look) {
            self.reload_sprites(rl, thread, look);
            self.look = Some(look);
        }
    }

    fn fill_rows(d: &mut impl RaylibDraw, mapping: &SceneryMapping, rows: (i32, i32), tint: Rgba) {
        let (top, bottom) = (mapping.row_px(rows.0), mapping.row_px(rows.1));
        if bottom > top {
            d.draw_rectangle(-REACH, top, REACH * 2, bottom - top, color(tint));
        }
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
        self.draw_sea(d, mapping, horizon, height, seconds, config.seed);
        for item in scenery.items().filter(|item| item.layer == Layer::Far) {
            self.draw_item(d, mapping, &item, FAR_PARALLAX);
        }
        for item in scenery.items().filter(|item| item.layer == Layer::Near) {
            self.draw_item(d, mapping, &item, 1.0);
        }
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
            let source = Rectangle::new(
                first as f32,
                *edge as f32,
                (mapping.size_cells.0 + 2) as f32,
                BAND_BLEND_ROWS as f32,
            );
            let dest = Rectangle::new(
                mapping.column_px(first as f32, 1.0) as f32,
                mapping.row_px(*edge) as f32,
                ((mapping.size_cells.0 + 2) * mapping.scale) as f32,
                (BAND_BLEND_ROWS * mapping.scale) as f32,
            );
            d.draw_texture_pro(
                &self.checker,
                source,
                dest,
                Vector2::zero(),
                0.0,
                color(self.bands[index]),
            );
        }
    }

    fn draw_islands(&self, d: &mut impl RaylibDraw, mapping: &SceneryMapping, horizon: i32) {
        let source_x = (mapping.origin_cell.0 as f32 * ISLAND_PARALLAX).floor();
        let source = Rectangle::new(
            source_x,
            0.0,
            mapping.size_cells.0 as f32,
            ISLAND_SIZE.1 as f32,
        );
        let dest = Rectangle::new(
            mapping.offset_px.0 as f32,
            mapping.row_px(horizon - ISLAND_SIZE.1) as f32,
            mapping.width_px() as f32,
            (ISLAND_SIZE.1 * mapping.scale) as f32,
        );
        d.draw_texture_pro(
            &self.islands,
            source,
            dest,
            Vector2::zero(),
            0.0,
            Color::WHITE,
        );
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

    fn draw_item(
        &self,
        d: &mut impl RaylibDraw,
        mapping: &SceneryMapping,
        item: &SceneryItem,
        parallax: f32,
    ) {
        let Some(texture) = self.sprites[item.id as usize].get(item.frame) else {
            return;
        };
        let (width, height) = (texture.width() as f32, texture.height() as f32);
        let source_width = if item.mirrored { -width } else { width };
        let dest = Rectangle::new(
            mapping.column_px(item.x, parallax) as f32,
            mapping.row_px(item.y.round() as i32) as f32,
            width * mapping.scale as f32,
            height * mapping.scale as f32,
        );
        d.draw_texture_pro(
            texture,
            Rectangle::new(0.0, 0.0, source_width, height),
            dest,
            Vector2::zero(),
            0.0,
            color(faded(Rgba::hex(0xffffff), item.alpha)),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sky() -> Rgba {
        Rgba::hex(0x8fa3b0)
    }

    #[test]
    fn sky_bands_lighten_toward_the_horizon() {
        for look in [
            Look::Printemps,
            Look::Hiver,
            Look::Halloween,
            Look::SaintValentin,
        ] {
            let bands = sky_bands(sky(), look);
            assert_eq!(bands[2], sky());
            assert!(bands[0].luma() < bands[1].luma(), "{look:?}");
            assert!(bands[1].luma() < bands[2].luma(), "{look:?}");
            assert!(bands[2].luma() < bands[3].luma(), "{look:?}");
        }
    }

    #[test]
    fn halloween_horizon_turns_orange() {
        let plain = sky_bands(sky(), Look::Printemps)[3];
        let spooky = sky_bands(sky(), Look::Halloween)[3];
        assert!(spooky.r > plain.r);
        assert!(
            i32::from(spooky.r) - i32::from(spooky.b) > i32::from(plain.r) - i32::from(plain.b)
        );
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
    fn repeated_textures_are_powers_of_two() {
        for (width, height) in repeated_texture_sizes() {
            assert!((width as u32).is_power_of_two());
            assert!((height as u32).is_power_of_two());
        }
    }

    #[test]
    fn islands_rise_from_the_horizon_and_wrap() {
        let heights = island_heights(5);
        assert_eq!(heights.len(), 1024);
        assert!(heights.iter().any(|&rows| rows >= 6));
        assert!(heights.iter().all(|&rows| rows <= 20));
        assert_eq!(heights, island_heights(5));
        assert_ne!(heights, island_heights(6));
        let image = island_image(5, sky());
        assert_eq!(image.get(0, 0).a, 0);
    }

    #[test]
    fn sea_gets_darker_with_depth() {
        let sea = sea_colors(&RenderPalette::standard(), sky());
        assert!(sea.deep.luma() < sea.shallow[0].luma());
        assert!(sea.horizon.luma() > sea.shallow[1].luma());
    }
}
