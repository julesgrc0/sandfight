use crate::anim::lerp;
use crate::camera::Camera;
use crate::draw_stats::{self, Category, CountingDraw};
use crate::layout::Rect as ViewRect;
use crate::look::{Look, WaterColors};
use crate::scenery::open_sea_level;
use crate::scenery_view::SceneryMapping;
use crate::shade::{SHADE_FADE, ShadeField};
use crate::upload::{DirtyBuffer, Upload, plan_upload};
use raylib::prelude::*;
use sf_assets::{Rgba, RgbaImage};
use sf_core::{IRect, hash32};
use sf_game::GameSettings;
use sf_profile::Name;
use sf_sim::{Material, MaterialKind, RenderPalette, World};

const CAVE_WALL_PERCENT: u32 = 40;
const CAVE_WALL_SALT: u32 = 0xCA5E;
const CAVE_WALL_SHADES: [usize; 2] = [0, 2];
const DEEP_WATER_DEPTH: i32 = 25;

pub fn color(rgba: Rgba) -> Color {
    Color::new(rgba.r, rgba.g, rgba.b, rgba.a)
}

pub fn faded(rgba: Rgba, alpha: f32) -> Rgba {
    Rgba {
        a: (f32::from(rgba.a) * alpha.clamp(0.0, 1.0)).round() as u8,
        ..rgba
    }
}

pub fn mixed(from: Rgba, to: Rgba, amount: f32) -> Rgba {
    let mix = |a: u8, b: u8| lerp(f32::from(a), f32::from(b), amount.clamp(0.0, 1.0)).round() as u8;
    Rgba {
        r: mix(from.r, to.r),
        g: mix(from.g, to.g),
        b: mix(from.b, to.b),
        a: mix(from.a, to.a),
    }
}

pub fn sky_blocking(material: Material) -> bool {
    matches!(
        material,
        Material::Bedrock
            | Material::Rock
            | Material::Dirt
            | Material::Sand
            | Material::Gunpowder
            | Material::Ice
            | Material::Water
            | Material::Oil
            | Material::Lava
            | Material::Acid
            | Material::Obsidian
    )
}

pub const SKYLINE_MIN_DEPTH: i32 = 3;
pub const SKYLINE_MIN_STATIC_DEPTH: i32 = 2;

pub(crate) fn skyline_solid(material: Material) -> bool {
    sky_blocking(material) && matches!(material.kind(), MaterialKind::Static | MaterialKind::Powder)
}

pub fn skyline(world: &World, x: i32) -> i32 {
    skyline_after(world, x, IRect::new(x, 0, x, world.height() - 1), 0)
}

fn skyline_after(world: &World, x: i32, changed: IRect, before: i32) -> i32 {
    let top = (changed.min_y + 1 - SKYLINE_MIN_DEPTH).max(0);
    let mut run = 0;
    let mut static_run = 0;
    for y in top..world.height() {
        let material = world.material(x, y);
        if skyline_solid(material) {
            run += 1;
            static_run = if material.kind() == MaterialKind::Static {
                static_run + 1
            } else {
                0
            };
            if run == SKYLINE_MIN_DEPTH || static_run == SKYLINE_MIN_STATIC_DEPTH {
                return y + 1 - run;
            }
        } else {
            run = 0;
            static_run = 0;
            if y > changed.max_y && before > y {
                return before;
            }
        }
    }
    world.height()
}

pub fn cave_wall_rgba(palette: &RenderPalette, x: i32, y: i32) -> [u8; 4] {
    let shade =
        CAVE_WALL_SHADES[(hash32((x / 2) as u32, (y / 2) as u32, CAVE_WALL_SALT) & 1) as usize];
    let [red, green, blue, alpha] = palette.colors(Material::Rock)[shade];
    let dark = |channel: u8| (u32::from(channel) * CAVE_WALL_PERCENT / 100) as u8;
    [dark(red), dark(green), dark(blue), alpha]
}

pub fn paint_cave_wall(
    pixels: &mut [u8],
    rect: IRect,
    world: &World,
    skylines: &[i32],
    palette: &RenderPalette,
    shade: &mut ShadeField,
) {
    let rect = rect.intersect(&world.bounds());
    if rect.is_empty() {
        return;
    }
    shade.compute(world, skylines, rect);
    let width = rect.width() as usize;
    for (x, y) in shade.shaded() {
        let inside =
            (rect.min_x..=rect.max_x).contains(&x) && (rect.min_y..=rect.max_y).contains(&y);
        if !inside || !world.material(x, y).is_see_through() {
            continue;
        }
        let opacity = shade.opacity(x, y);
        if opacity == 0 {
            continue;
        }
        let index = ((y - rect.min_y) as usize * width + (x - rect.min_x) as usize) * 4;
        let [red, green, blue, _] = cave_wall_rgba(palette, x, y);
        pixels[index..index + 4].copy_from_slice(&[red, green, blue, opacity]);
    }
}

fn water_cells_above(world: &World, x: i32, y: i32) -> i32 {
    (1..=DEEP_WATER_DEPTH)
        .take_while(|&rise| y - rise >= 0 && world.material(x, y - rise) == Material::Water)
        .count() as i32
}

fn with_shade_reach(world: &World, rect: IRect) -> IRect {
    rect.expand(SHADE_FADE).intersect(&world.bounds())
}

fn with_water_reach(world: &World, rect: IRect) -> IRect {
    let rect = rect.intersect(&world.bounds());
    let last_row = world.height() - 1;
    let water_below = |x: i32| {
        (1..=DEEP_WATER_DEPTH)
            .take_while(|&drop| {
                rect.max_y + drop <= last_row
                    && world.material(x, rect.max_y + drop) == Material::Water
            })
            .count() as i32
    };
    let reach = (rect.min_x..=rect.max_x)
        .map(water_below)
        .max()
        .unwrap_or(0);
    IRect::new(
        rect.min_x,
        rect.min_y,
        rect.max_x,
        (rect.max_y + reach.max(1)).min(last_row),
    )
}

pub struct BattleGrid {
    pub cave_wall: bool,
    pub open_sea: Option<i32>,
}

pub fn battle_grid(settings: &GameSettings, cave_wall: bool) -> BattleGrid {
    BattleGrid {
        cave_wall,
        open_sea: open_sea_level(settings),
    }
}

pub struct OpenSea {
    pub level: i32,
    pub colors: WaterColors,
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

pub fn paint_water(
    pixels: &mut [u8],
    rect: IRect,
    world: &World,
    water: WaterColors,
    sea: Option<&OpenSea>,
) {
    let rect = rect.intersect(&world.bounds());
    if rect.is_empty() {
        return;
    }
    let width = rect.width() as usize;
    for x in rect.min_x..=rect.max_x {
        let mut depth = water_cells_above(world, x, rect.min_y);
        for y in rect.min_y..=rect.max_y {
            if world.material(x, y) != Material::Water {
                depth = 0;
                continue;
            }
            let opaque = sea.filter(|sea| y >= sea.level).map(|sea| sea.colors);
            let colors = opaque.unwrap_or(water);
            let tint = if y > 0 && world.material(x, y - 1).is_see_through() {
                Some(colors.surface)
            } else if depth >= DEEP_WATER_DEPTH {
                Some(colors.deep)
            } else {
                opaque.map(|colors| colors.body)
            };
            if let Some(tint) = tint {
                let index = ((y - rect.min_y) as usize * width + (x - rect.min_x) as usize) * 4;
                pixels[index..index + 4].copy_from_slice(&[tint.r, tint.g, tint.b, tint.a]);
            }
            depth += 1;
        }
    }
}

fn count_columns(columns: usize) {
    sf_profile::counter(
        Name::SkylineColumns,
        u32::try_from(columns).unwrap_or(u32::MAX),
    );
}

pub fn refresh_skylines(world: &World, skylines: &mut Vec<i32>, dirty: &[IRect]) -> Vec<IRect> {
    let _skyline = sf_profile::span(Name::Skyline);
    let width = world.width() as usize;
    if skylines.len() != width {
        *skylines = (0..world.width()).map(|x| skyline(world, x)).collect();
        if sf_profile::ENABLED {
            count_columns(skylines.len());
        }
        return Vec::new();
    }
    let mut columns: Vec<(i32, i32, i32)> = Vec::new();
    let mut recalculated = 0_usize;
    for rect in dirty {
        let rect = rect.intersect(&world.bounds());
        if rect.is_empty() {
            continue;
        }
        for x in rect.min_x..=rect.max_x {
            let before = skylines[x as usize];
            if rect.min_y >= before + SKYLINE_MIN_DEPTH {
                continue;
            }
            if sf_profile::ENABLED {
                recalculated += 1;
            }
            let after = skyline_after(world, x, rect, before);
            if before != after {
                skylines[x as usize] = after;
                columns.push((x, before.min(after), before.max(after)));
            }
        }
    }
    if sf_profile::ENABLED {
        count_columns(recalculated);
    }
    columns.sort_unstable();
    columns.dedup();
    let mut rects: Vec<IRect> = Vec::new();
    for (x, low, high) in columns {
        let column = IRect::new(x, low, x, high.min(world.height() - 1));
        match rects.last_mut() {
            Some(last) if last.max_x + 1 >= x && last.max_x <= x => *last = last.union(&column),
            _ => rects.push(column),
        }
    }
    rects
}

pub struct SharedState;

impl RaylibDraw for SharedState {}

fn segment_corners(from: Vector2, to: Vector2, thickness: f32) -> Option<[Vector2; 4]> {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let length = (dx * dx + dy * dy).sqrt();
    if length <= 0.0 || thickness <= 0.0 {
        return None;
    }
    let scale = thickness / (2.0 * length);
    let side = Vector2::new(-scale * dy, scale * dx);
    Some([
        Vector2::new(from.x - side.x, from.y - side.y),
        Vector2::new(from.x + side.x, from.y + side.y),
        Vector2::new(to.x - side.x, to.y - side.y),
        Vector2::new(to.x + side.x, to.y + side.y),
    ])
}

pub fn draw_segment(
    d: &mut impl RaylibDraw,
    from: Vector2,
    to: Vector2,
    thickness: f32,
    tint: Color,
) {
    if let Some(corners) = segment_corners(from, to, thickness) {
        d.draw_triangle(corners[2], corners[0], corners[1], tint);
        d.draw_triangle(corners[3], corners[2], corners[1], tint);
    }
}

fn point_filtered_texture(
    rl: &mut RaylibHandle,
    thread: &RaylibThread,
    size: (i32, i32),
) -> Texture2D {
    let image = Image::gen_image_color(size.0, size.1, Color::BLANK);
    let texture = rl.load_texture_from_image(thread, &image).expect("texture");
    texture.set_texture_filter(thread, TextureFilter::TEXTURE_FILTER_POINT);
    texture
}

pub(crate) fn rgba_texture(
    rl: &mut RaylibHandle,
    thread: &RaylibThread,
    image: &RgbaImage,
) -> Texture2D {
    let mut texture = point_filtered_texture(rl, thread, (image.width as i32, image.height as i32));
    texture
        .update_texture(&image.pixels)
        .expect("update_texture");
    texture
}

fn point_filtered_target(
    rl: &mut RaylibHandle,
    thread: &RaylibThread,
    size: (i32, i32),
) -> RenderTexture2D {
    let target = rl
        .load_render_texture(thread, size.0 as u32, size.1 as u32)
        .expect("render texture");
    target
        .texture()
        .set_texture_filter(thread, TextureFilter::TEXTURE_FILTER_POINT);
    target
}

fn target_needs_reallocation(allocated: (i32, i32), wanted: (i32, i32), zooming: bool) -> bool {
    if zooming {
        allocated.0 < wanted.0 || allocated.1 < wanted.1
    } else {
        allocated != wanted
    }
}

pub fn palette_changed(old: &RenderPalette, new: &RenderPalette) -> bool {
    old != new
}

#[derive(Default)]
struct CaveWall {
    skylines: Vec<i32>,
    shade: ShadeField,
}

struct TerrainSettings {
    palette: RenderPalette,
    water: Option<WaterColors>,
    cave_wall: bool,
    open_water: Option<WaterColors>,
    open_sea_level: Option<i32>,
    needs_whole_upload: bool,
}

impl TerrainSettings {
    fn new() -> Self {
        Self {
            palette: RenderPalette::standard(),
            water: None,
            cave_wall: false,
            open_water: None,
            open_sea_level: None,
            needs_whole_upload: true,
        }
    }

    fn set_open_sea(&mut self, level: Option<i32>) {
        if self.open_sea_level != level {
            self.open_sea_level = level;
            self.needs_whole_upload = true;
        }
    }

    fn set_cave_wall(&mut self, enabled: bool) {
        if self.cave_wall != enabled {
            self.cave_wall = enabled;
            self.needs_whole_upload = true;
        }
    }

    fn set_palette(&mut self, palette: RenderPalette) {
        if palette_changed(&self.palette, &palette) {
            self.palette = palette;
            self.needs_whole_upload = true;
        }
    }

    fn set_look(&mut self, look: Look) {
        self.set_palette(look.palette());
        let water = Some(look.water());
        let open_water = Some(look.water().over_deep_sea(look.sky()));
        if self.water != water || self.open_water != open_water {
            self.water = water;
            self.open_water = open_water;
            self.needs_whole_upload = true;
        }
    }

    fn prepare_battle(&mut self, setup: BattleGrid, look: Look) {
        self.set_cave_wall(setup.cave_wall);
        self.set_open_sea(setup.open_sea);
        self.set_look(look);
    }

    fn take_whole_upload(&mut self) -> bool {
        std::mem::take(&mut self.needs_whole_upload)
    }
}

pub struct GridView {
    texture: Texture2D,
    target: RenderTexture2D,
    staging: Vec<u8>,
    grid_size: (i32, i32),
    target_size: (i32, i32),
    pending: DirtyBuffer,
    upload_interval: Option<f32>,
    settings: TerrainSettings,
    cave_wall: CaveWall,
}

impl GridView {
    pub fn new(
        rl: &mut RaylibHandle,
        thread: &RaylibThread,
        grid_size: (i32, i32),
        target_size: (i32, i32),
    ) -> Self {
        Self {
            texture: point_filtered_texture(rl, thread, grid_size),
            target: point_filtered_target(rl, thread, target_size),
            staging: Vec::new(),
            grid_size,
            target_size,
            pending: DirtyBuffer::new(),
            upload_interval: None,
            settings: TerrainSettings::new(),
            cave_wall: CaveWall::default(),
        }
    }

    pub fn prepare_battle(&mut self, setup: BattleGrid, look: Look) {
        self.settings.prepare_battle(setup, look);
    }

    pub fn set_open_sea(&mut self, level: Option<i32>) {
        self.settings.set_open_sea(level);
    }

    pub fn set_cave_wall(&mut self, enabled: bool) {
        self.settings.set_cave_wall(enabled);
    }

    pub fn set_palette(&mut self, palette: RenderPalette) {
        self.settings.set_palette(palette);
    }

    pub fn palette(&self) -> &RenderPalette {
        &self.settings.palette
    }

    pub fn set_look(&mut self, look: Look) {
        self.settings.set_look(look);
    }

    pub fn set_upload_interval(&mut self, interval: Option<f32>) {
        self.upload_interval = interval;
    }

    pub fn upload_pending(&self) -> bool {
        self.settings.needs_whole_upload
    }

    pub fn invalidate(&mut self) {
        self.settings.needs_whole_upload = true;
    }

    pub fn sync(
        &mut self,
        rl: &mut RaylibHandle,
        thread: &RaylibThread,
        world: &mut World,
        dt: f32,
    ) {
        let dirty = world.take_render_dirty();
        self.sync_dirty(rl, thread, world, dirty, dt);
    }

    pub fn sync_dirty(
        &mut self,
        rl: &mut RaylibHandle,
        thread: &RaylibThread,
        world: &World,
        dirty: Vec<IRect>,
        dt: f32,
    ) {
        if sf_profile::ENABLED {
            let cells: i64 = dirty.iter().map(IRect::area).sum();
            sf_profile::counter(Name::DirtyCells, u32::try_from(cells).unwrap_or(u32::MAX));
        }
        let size = (world.width(), world.height());
        if size != self.grid_size {
            self.texture = point_filtered_texture(rl, thread, size);
            self.grid_size = size;
            self.settings.needs_whole_upload = true;
        }
        let mut ready = self.pending.collect(dirty, dt, self.upload_interval);
        let whole = self.settings.take_whole_upload();
        if self.settings.cave_wall {
            if whole {
                self.cave_wall.skylines.clear();
            }
            ready.extend(refresh_skylines(
                world,
                &mut self.cave_wall.skylines,
                &ready,
            ));
            for rect in ready.iter_mut().filter(|rect| !rect.is_empty()) {
                *rect = with_shade_reach(world, *rect);
            }
        }
        if self.settings.water.is_some() {
            for rect in ready.iter_mut().filter(|rect| !rect.is_empty()) {
                *rect = with_water_reach(world, *rect);
            }
        }
        let plan = if whole {
            self.pending.clear();
            Upload::Whole
        } else {
            plan_upload(&ready, size)
        };
        match plan {
            Upload::Nothing => {}
            Upload::Whole => {
                self.paint(world, world.bounds());
                let _texture = sf_profile::span(Name::Texture);
                self.texture
                    .update_texture(&self.staging)
                    .expect("update_texture");
                self.count_upload();
            }
            Upload::Rects(rects) => {
                for rect in rects {
                    self.upload_rect(world, rect);
                }
            }
        }
    }

    fn paint_cave_wall(&mut self, world: &World, rect: IRect) {
        if self.settings.cave_wall {
            paint_cave_wall(
                &mut self.staging,
                rect,
                world,
                &self.cave_wall.skylines,
                &self.settings.palette,
                &mut self.cave_wall.shade,
            );
        }
    }

    fn paint_water(&mut self, world: &World, rect: IRect) {
        if let Some(water) = self.settings.water {
            let sea = self
                .settings
                .open_sea_level
                .zip(self.settings.open_water)
                .map(|(level, colors)| OpenSea { level, colors });
            paint_water(&mut self.staging, rect, world, water, sea.as_ref());
        }
    }

    fn paint(&mut self, world: &World, rect: IRect) {
        let _colors = sf_profile::span(Name::Colors);
        world.write_rgba_with(rect, &mut self.staging, &self.settings.palette);
        self.paint_cave_wall(world, rect);
        self.paint_water(world, rect);
    }

    fn count_upload(&self) {
        sf_profile::counter(
            Name::UploadedBytes,
            u32::try_from(self.staging.len()).unwrap_or(u32::MAX),
        );
    }

    fn upload_rect(&mut self, world: &World, rect: IRect) {
        self.paint(world, rect);
        let area = Rectangle::new(
            rect.min_x as f32,
            rect.min_y as f32,
            (rect.max_x - rect.min_x + 1) as f32,
            (rect.max_y - rect.min_y + 1) as f32,
        );
        let _texture = sf_profile::span(Name::Texture);
        self.texture
            .update_texture_rec(area, &self.staging)
            .expect("update_texture_rec");
        self.count_upload();
    }

    pub fn render(
        &mut self,
        rl: &mut RaylibHandle,
        thread: &RaylibThread,
        camera: &Camera,
        viewport: &ViewRect,
        background: Rgba,
    ) {
        self.render_with(
            rl,
            thread,
            camera,
            viewport,
            background,
            (|_, _| {}, |_, _, _| {}),
        );
    }

    pub fn render_with(
        &mut self,
        rl: &mut RaylibHandle,
        thread: &RaylibThread,
        camera: &Camera,
        viewport: &ViewRect,
        background: Rgba,
        (under, over): (
            impl FnOnce(&mut RaylibTextureMode<'_, '_, RaylibHandle>, SceneryMapping),
            impl FnOnce(&mut RaylibTextureMode<'_, '_, RaylibHandle>, SceneryMapping, &Texture2D),
        ),
    ) {
        let screen = (viewport.w, viewport.h);
        let wanted = camera.covering_size(screen);
        if target_needs_reallocation(self.target_size, wanted, camera.is_zooming()) {
            self.target = point_filtered_target(rl, thread, wanted);
            self.target_size = wanted;
        }
        let origin = camera.target_origin_cell(screen);
        let mut mode = rl.begin_texture_mode(thread, &mut self.target);
        draw_stats::record_state_change();
        mode.clear_background(color(background));
        let mapping = SceneryMapping {
            origin_cell: origin,
            size_cells: self.target_size,
            scale: 1,
            offset_px: (0, 0),
        };
        under(&mut mode, mapping);
        draw_stats::section(Category::World);
        CountingDraw::new(&mut mode).draw_texture(
            &self.texture,
            -origin.0,
            -origin.1,
            Color::WHITE,
        );
        over(&mut mode, mapping, &self.texture);
        let _batches = sf_profile::span(Name::Batches);
        drop(mode);
        draw_stats::record_state_change();
    }

    pub fn draw_cover(&self, d: &mut impl RaylibDraw, screen: (i32, i32)) {
        let cover = crate::backdrop::Cover::new(self.grid_size, screen);
        d.draw_texture_pro(
            &self.texture,
            Rectangle::new(0.0, 0.0, self.grid_size.0 as f32, self.grid_size.1 as f32),
            cover.world_rect(),
            Vector2::zero(),
            0.0,
            Color::WHITE,
        );
    }

    pub fn draw(&self, d: &mut impl RaylibDraw, camera: &Camera, viewport: &ViewRect) {
        let offset = camera.target_offset_px((viewport.w, viewport.h));
        let (width, height) = (self.target_size.0 as f32, self.target_size.1 as f32);
        let zoom = camera.zoom;
        d.draw_texture_pro(
            &self.target,
            Rectangle::new(0.0, 0.0, width, -height),
            Rectangle::new(
                viewport.x as f32 + offset.0,
                viewport.y as f32 + offset.1,
                width * zoom,
                height * zoom,
            ),
            Vector2::zero(),
            0.0,
            Color::WHITE,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::Holiday;
    use crate::scenery_view::sea_colors;
    use sf_game::stress::{Scenario, StressConfig, observe};
    use sf_game::{MapSize, Season, TerrainMode};
    use sf_sim::{Accent, Cell};

    fn slab(x: i32, top: i32, material: Material) -> Vec<(i32, i32, Material)> {
        (top..top + SKYLINE_MIN_DEPTH)
            .map(|y| (x, y, material))
            .collect()
    }

    fn world_with(columns: &[(i32, i32, Material)]) -> World {
        let mut world = World::new(8, 12, 1);
        for &(x, y, material) in columns {
            world.set(x, y, Cell::spawn(material, x, y, 1));
        }
        world
    }

    fn pool(depth: i32) -> World {
        let mut world = World::new(4, depth + 8, 1);
        for y in 4..4 + depth {
            for x in 0..4 {
                world.set(x, y, Cell::spawn(Material::Water, x, y, 1));
            }
        }
        world
    }

    fn painted(world: &World, look: Look) -> Vec<u8> {
        let mut pixels = Vec::new();
        world.write_rgba_with(world.bounds(), &mut pixels, &look.palette());
        paint_water(&mut pixels, world.bounds(), world, look.water(), None);
        pixels
    }

    fn pixel(pixels: &[u8], width: i32, x: i32, y: i32) -> [u8; 4] {
        let at = ((y * width + x) * 4) as usize;
        [pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]]
    }

    const HOLIDAYS: [Holiday; 6] = [
        Holiday::Noel,
        Holiday::NouvelAn,
        Holiday::Halloween,
        Holiday::Paques,
        Holiday::FeteNationale,
        Holiday::SaintValentin,
    ];

    fn every_look() -> Vec<Look> {
        let mut looks = Vec::new();
        for season in Season::ALL {
            looks.push(Look {
                season,
                holiday: None,
            });
            for holiday in HOLIDAYS {
                looks.push(Look {
                    season,
                    holiday: Some(holiday),
                });
            }
        }
        looks
    }

    #[test]
    fn terrain_water_matches_the_background_sea() {
        for look in every_look() {
            let sea = sea_colors(look.water());
            let world = pool(6);
            let pixels = painted(&world, look);
            let rgb = |color: Rgba| [color.r, color.g, color.b];
            for x in 0..4 {
                assert_eq!(
                    pixel(&pixels, 4, x, 7)[..3],
                    rgb(sea.shallow[0]),
                    "{look:?}"
                );
                assert_eq!(pixel(&pixels, 4, x, 4)[..3], rgb(sea.horizon), "{look:?}");
            }
        }
    }

    fn composited(source: Rgba, under: [f32; 3]) -> [f32; 3] {
        let alpha = f32::from(source.a) / 255.0;
        let channel = |top: u8, below: f32| f32::from(top) * alpha + below * (1.0 - alpha);
        [
            channel(source.r, under[0]),
            channel(source.g, under[1]),
            channel(source.b, under[2]),
        ]
    }

    fn generated_settings(terrain: TerrainMode) -> GameSettings {
        GameSettings {
            terrain,
            ..GameSettings::default()
        }
    }

    #[test]
    fn the_open_sea_is_opaque_and_keeps_its_tint() {
        for look in every_look() {
            let water = look.water();
            let sky = look.sky();
            let world = pool(40);
            let level = 10;
            let sea = OpenSea {
                level,
                colors: water.over_deep_sea(sky),
            };
            let mut pixels = Vec::new();
            world.write_rgba_with(world.bounds(), &mut pixels, &look.palette());
            paint_water(&mut pixels, world.bounds(), &world, water, Some(&sea));
            for y in 4..44 {
                for x in 0..4 {
                    let alpha = pixel(&pixels, 4, x, y)[3];
                    let expected = if y < level { 190 } else { 255 };
                    assert_eq!(alpha, expected, "{look:?} {x} {y}");
                }
            }
            let under = [f32::from(sky.r), f32::from(sky.g), f32::from(sky.b)];
            let old = composited(water.deep, composited(water.deep, under));
            let new = pixel(&pixels, 4, 2, 43);
            for channel in 0..3 {
                assert!(
                    (f32::from(new[channel]) - old[channel]).abs() <= 1.0,
                    "{look:?} {new:?} {old:?}"
                );
            }
        }
    }

    #[test]
    fn a_battle_passes_its_open_sea_to_the_grid() {
        let settings = generated_settings(TerrainMode::Generated);
        let setup = battle_grid(&settings, true);
        assert!(setup.cave_wall);
        assert!(setup.open_sea.is_some());
        assert_eq!(setup.open_sea, open_sea_level(&settings));
    }

    #[test]
    fn a_partial_upload_of_the_open_sea_matches_the_whole_one() {
        let look = every_look()[0];
        let world = pool(40);
        let sea = OpenSea {
            level: 10,
            colors: look.water().over_deep_sea(look.sky()),
        };
        let paint = |rect: IRect| {
            let mut pixels = Vec::new();
            world.write_rgba_with(rect, &mut pixels, &look.palette());
            paint_water(&mut pixels, rect, &world, look.water(), Some(&sea));
            pixels
        };
        let whole = paint(world.bounds());
        let part = paint(IRect::new(0, 8, 3, 30));
        for y in 8..=30 {
            for x in 0..4 {
                assert_eq!(pixel(&part, 4, x, y - 8), pixel(&whole, 4, x, y), "{x} {y}");
            }
        }
        assert_eq!(pixel(&part, 4, 1, 0)[3], 190);
        assert_eq!(pixel(&part, 4, 2, 12)[3], 255);
    }

    #[test]
    fn drawn_maps_keep_translucent_water() {
        assert_eq!(
            open_sea_level(&generated_settings(TerrainMode::Drawn)),
            None
        );
        assert!(open_sea_level(&generated_settings(TerrainMode::Generated)).is_some());
        for look in every_look() {
            let world = pool(40);
            let pixels = painted(&world, look);
            for y in 4..44 {
                assert_eq!(pixel(&pixels, 4, 2, y)[3], 190, "{look:?} {y}");
            }
        }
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
    fn water_surface_cells_use_the_surface_color() {
        let look = every_look()[0];
        let water = look.water();
        let mut world = pool(6);
        world.set(1, 4, Cell::EMPTY);
        let pixels = painted(&world, look);
        let color = |color: Rgba| [color.r, color.g, color.b, color.a];
        assert_eq!(pixel(&pixels, 4, 0, 4), color(water.surface));
        assert_eq!(pixel(&pixels, 4, 1, 5), color(water.surface));
        assert_eq!(pixel(&pixels, 4, 1, 6), color(water.body));
        assert_ne!(color(water.surface), color(water.body));
    }

    #[test]
    fn deep_water_uses_the_deep_color() {
        let look = every_look()[0];
        let water = look.water();
        let world = pool(40);
        let pixels = painted(&world, look);
        let color = |color: Rgba| [color.r, color.g, color.b, color.a];
        assert_eq!(pixel(&pixels, 4, 2, 4 + 24), color(water.body));
        assert_eq!(pixel(&pixels, 4, 2, 4 + 25), color(water.deep));
        assert_eq!(pixel(&pixels, 4, 2, 4 + 39), color(water.deep));
        let mut rect_pixels = Vec::new();
        let rect = IRect::new(0, 30, 3, 36);
        world.write_rgba_with(rect, &mut rect_pixels, &look.palette());
        paint_water(&mut rect_pixels, rect, &world, water, None);
        assert_eq!(pixel(&rect_pixels, 4, 1, 0), color(water.deep));
    }

    #[test]
    fn water_and_lava_are_translucent() {
        for look in every_look() {
            let palette = look.palette();
            for shade in 0..4 {
                let mut water = Cell::spawn(Material::Water, 0, 0, 1);
                water.shade = shade;
                assert_eq!(palette.rgba(water, 3, 4)[3], 190, "{look:?}");
                let mut lava = Cell::spawn(Material::Lava, 0, 0, 1);
                lava.shade = shade;
                assert_eq!(palette.rgba(lava, 3, 4)[3], 220, "{look:?}");
            }
        }
    }

    #[test]
    fn leaves_wood_and_gas_do_not_block_the_sky() {
        for material in [
            Material::Empty,
            Material::Wood,
            Material::Fire,
            Material::Smoke,
            Material::Steam,
            Material::Body,
            Material::Grass,
            Material::Leaves,
            Material::Snow,
        ] {
            assert!(!sky_blocking(material), "{material:?}");
        }
        for material in [
            Material::Bedrock,
            Material::Rock,
            Material::Dirt,
            Material::Sand,
            Material::Gunpowder,
            Material::Ice,
            Material::Water,
            Material::Oil,
            Material::Lava,
            Material::Acid,
            Material::Obsidian,
        ] {
            assert!(sky_blocking(material), "{material:?}");
        }
    }

    fn painted_wall_cells(world: &World) -> usize {
        let palette = RenderPalette::standard();
        let skylines: Vec<i32> = (0..world.width()).map(|x| skyline(world, x)).collect();
        let mut pixels = Vec::new();
        world.write_rgba_with(world.bounds(), &mut pixels, &palette);
        let before = pixels.clone();
        paint_cave_wall(
            &mut pixels,
            world.bounds(),
            world,
            &skylines,
            &palette,
            &mut ShadeField::default(),
        );
        before
            .chunks(4)
            .zip(pixels.chunks(4))
            .filter(|(a, b)| a != b)
            .count()
    }

    #[test]
    fn a_single_floating_cell_casts_no_cave_shadow() {
        let world = world_with(&[(3, 2, Material::Dirt), (6, 3, Material::Sand)]);
        assert_eq!(skyline(&world, 3), world.height());
        assert_eq!(skyline(&world, 6), world.height());
        assert_eq!(painted_wall_cells(&world), 0);
    }

    #[test]
    fn rain_casts_no_cave_shadow() {
        let cells: Vec<_> = (0..8).flat_map(|x| slab(x, 9, Material::Rock)).collect();
        let mut world = world_with(&cells);
        for (x, y) in [(1, 2), (4, 5), (6, 7), (4, 8)] {
            world.set(x, y, Cell::spawn(Material::Water, x, y, 1));
        }
        for x in [1, 4, 6] {
            assert_eq!(skyline(&world, x), 9);
        }
    }

    #[test]
    fn a_thick_overhang_still_shades_the_cave() {
        let cells: Vec<_> = (1..7)
            .flat_map(|x| {
                [
                    (x, 2, Material::Dirt),
                    (x, 3, Material::Dirt),
                    (x, 4, Material::Rock),
                ]
            })
            .collect();
        let world = world_with(&cells);
        assert_eq!(skyline(&world, 3), 2);
        let painted = painted_wall_cells(&world);
        assert!(painted > 0 && painted < 6 * 7, "{painted}");
    }

    fn rock_world(size: (i32, i32), rects: &[IRect]) -> World {
        let mut world = World::new(size.0, size.1, 1);
        for rect in rects {
            for y in rect.min_y..=rect.max_y {
                for x in rect.min_x..=rect.max_x {
                    world.set(x, y, Cell::spawn(Material::Rock, x, y, 1));
                }
            }
        }
        world
    }

    fn painted_mask(world: &World) -> Vec<bool> {
        let palette = RenderPalette::standard();
        let skylines: Vec<i32> = (0..world.width()).map(|x| skyline(world, x)).collect();
        let mut pixels = vec![0; (world.width() * world.height() * 4) as usize];
        paint_cave_wall(
            &mut pixels,
            world.bounds(),
            world,
            &skylines,
            &palette,
            &mut ShadeField::default(),
        );
        pixels.chunks(4).map(|pixel| pixel[3] != 0).collect()
    }

    #[test]
    fn a_flat_wall_of_two_cells_casts_a_shadow() {
        let world = rock_world((40, 20), &[IRect::new(10, 5, 29, 6)]);
        let mask = painted_mask(&world);
        for y in 0..20 {
            for x in 0..40 {
                let outside = !(10..30).contains(&x) || y <= 6;
                if outside {
                    assert!(!mask[(y * 40 + x) as usize], "{x} {y}");
                }
            }
        }
        assert!(mask[(10 * 40 + 20) as usize]);
    }

    #[test]
    fn two_cells_of_sand_cast_no_shadow() {
        let world = world_with(&[
            (2, 3, Material::Sand),
            (2, 4, Material::Rock),
            (4, 3, Material::Sand),
            (4, 4, Material::Sand),
            (5, 3, Material::Sand),
            (5, 4, Material::Rock),
            (5, 5, Material::Rock),
        ]);
        assert_eq!(skyline(&world, 2), world.height());
        assert_eq!(skyline(&world, 4), world.height());
        assert_eq!(skyline(&world, 5), 3);
    }

    fn scattered_world(rng: &mut sf_core::Rng) -> World {
        let materials = [
            Material::Empty,
            Material::Rock,
            Material::Sand,
            Material::Water,
            Material::Body,
            Material::Leaves,
            Material::Empty,
        ];
        let mut world = World::new(64, 48, 5);
        for _ in 0..40 {
            let x = (rng.next_u32() % 64) as i32;
            let y = (rng.next_u32() % 48) as i32;
            let w = 1 + (rng.next_u32() % 14) as i32;
            let h = 1 + (rng.next_u32() % 5) as i32;
            let material = materials[(rng.next_u32() % 7) as usize];
            let rect = IRect::from_pos_size(x, y, w, h).intersect(&world.bounds());
            for cy in rect.min_y..=rect.max_y {
                for cx in rect.min_x..=rect.max_x {
                    world.set(cx, cy, Cell::spawn(material, cx, cy, 0));
                }
            }
        }
        world
    }

    #[test]
    fn repainting_the_reach_of_a_change_matches_a_full_repaint() {
        let palette = RenderPalette::standard();
        let mut rng = sf_core::Rng::new(41);
        let mut world = scattered_world(&mut rng);
        let mut skylines = Vec::new();
        refresh_skylines(&world, &mut skylines, &[]);
        let width = world.width();
        let paint = |world: &World, rect: IRect, skylines: &[i32]| {
            let mut pixels = Vec::new();
            world.write_rgba_with(rect, &mut pixels, &palette);
            paint_cave_wall(
                &mut pixels,
                rect,
                world,
                skylines,
                &palette,
                &mut ShadeField::default(),
            );
            pixels
        };
        let mut canvas = paint(&world, world.bounds(), &skylines);
        let materials = [Material::Empty, Material::Rock, Material::Sand];
        for round in 0..3000 {
            let x = (rng.next_u32() % 64) as i32;
            let y = (rng.next_u32() % 48) as i32;
            let size = (
                1 + (rng.next_u32() % 4) as i32,
                1 + (rng.next_u32() % 3) as i32,
            );
            let material = materials[(rng.next_u32() % 3) as usize];
            let rect = IRect::from_pos_size(x, y, size.0, size.1).intersect(&world.bounds());
            for cy in rect.min_y..=rect.max_y {
                for cx in rect.min_x..=rect.max_x {
                    world.set(cx, cy, Cell::spawn(material, cx, cy, 0));
                }
            }
            let mut ready = vec![rect];
            ready.extend(refresh_skylines(&world, &mut skylines, &ready));
            for rect in ready {
                let rect = with_shade_reach(&world, rect);
                let row_bytes = rect.width() as usize * 4;
                for (row, line) in paint(&world, rect, &skylines).chunks(row_bytes).enumerate() {
                    let at = ((rect.min_y + row as i32) * width + rect.min_x) as usize * 4;
                    canvas[at..at + row_bytes].copy_from_slice(line);
                }
            }
            assert!(
                canvas == paint(&world, world.bounds(), &skylines),
                "{round}"
            );
        }
    }

    fn carve_disc(world: &mut World, center: (i32, i32), radius: i32, material: Material) -> IRect {
        let rect = IRect::new(
            center.0 - radius,
            center.1 - radius,
            center.0 + radius,
            center.1 + radius,
        )
        .intersect(&world.bounds());
        for y in rect.min_y..=rect.max_y {
            for x in rect.min_x..=rect.max_x {
                let (dx, dy) = (x - center.0, y - center.1);
                if dx * dx + dy * dy <= radius * radius {
                    world.set(x, y, Cell::spawn(material, x, y, 0));
                }
            }
        }
        rect
    }

    #[test]
    fn partial_repaints_match_a_full_paint() {
        let palette = RenderPalette::standard();
        let mut rng = sf_core::Rng::new(77);
        let mut shade = ShadeField::default();
        for trial in 0..60 {
            let mut world = rock_world((96, 96), &[IRect::new(0, 40, 95, 95)]);
            for _ in 0..6 {
                let center = (
                    (rng.next_u32() % 96) as i32,
                    30 + (rng.next_u32() % 66) as i32,
                );
                carve_disc(
                    &mut world,
                    center,
                    3 + (rng.next_u32() % 6) as i32,
                    Material::Empty,
                );
            }
            let mut skylines = Vec::new();
            refresh_skylines(&world, &mut skylines, &[]);
            let paint = |world: &World, rect: IRect, skylines: &[i32], shade: &mut ShadeField| {
                let mut pixels = Vec::new();
                world.write_rgba_with(rect, &mut pixels, &palette);
                paint_cave_wall(&mut pixels, rect, world, skylines, &palette, shade);
                pixels
            };
            let mut canvas = paint(&world, world.bounds(), &skylines, &mut shade);
            let edits = 1 + (rng.next_u32() % 20);
            let mut dirty = Vec::new();
            for _ in 0..edits {
                let center = ((rng.next_u32() % 96) as i32, (rng.next_u32() % 96) as i32);
                let radius = 2 + (rng.next_u32() % 7) as i32;
                let material = if rng.next_u32().is_multiple_of(2) {
                    Material::Empty
                } else {
                    Material::Rock
                };
                dirty.push(carve_disc(&mut world, center, radius, material));
            }
            let mut ready = dirty.clone();
            ready.extend(refresh_skylines(&world, &mut skylines, &dirty));
            for rect in ready {
                let rect = with_shade_reach(&world, rect);
                let row_bytes = rect.width() as usize * 4;
                for (row, line) in paint(&world, rect, &skylines, &mut shade)
                    .chunks(row_bytes)
                    .enumerate()
                {
                    let at = ((rect.min_y + row as i32) * 96 + rect.min_x) as usize * 4;
                    canvas[at..at + row_bytes].copy_from_slice(line);
                }
            }
            let full = paint(&world, world.bounds(), &skylines, &mut shade);
            assert!(canvas == full, "{trial}");
        }
    }

    fn painted_rect(
        world: &World,
        rect: IRect,
        skylines: &[i32],
        palette: &RenderPalette,
    ) -> Vec<u8> {
        let shade = |value: u8| Rgba {
            r: value,
            g: 1,
            b: 2,
            a: 255,
        };
        let water = WaterColors {
            surface: shade(10),
            body: shade(20),
            deep: shade(30),
        };
        let mut pixels = Vec::new();
        world.write_rgba_with(rect, &mut pixels, palette);
        paint_cave_wall(
            &mut pixels,
            rect,
            world,
            skylines,
            palette,
            &mut ShadeField::default(),
        );
        paint_water(&mut pixels, rect, world, water, None);
        pixels
    }

    fn stale_pixels(scenario: Scenario) -> usize {
        let palette = RenderPalette::standard();
        let config = StressConfig {
            size: MapSize::Medium,
            seed: 1,
            ticks: 600,
        };
        let mut canvas: Vec<u8> = Vec::new();
        let mut skylines = Vec::new();
        let mut ticks = 0u32;
        let mut stale = 0;
        observe(scenario, config, &mut |game, dirty| {
            let world = game.world();
            let mut ready = dirty;
            ready.extend(refresh_skylines(world, &mut skylines, &ready));
            if canvas.is_empty() {
                canvas = painted_rect(world, world.bounds(), &skylines, &palette);
            }
            for rect in ready.iter().filter(|rect| !rect.is_empty()) {
                let rect = with_water_reach(world, with_shade_reach(world, *rect));
                let row_bytes = rect.width() as usize * 4;
                let pixels = painted_rect(world, rect, &skylines, &palette);
                for (row, line) in pixels.chunks(row_bytes).enumerate() {
                    let cell =
                        (rect.min_y as usize + row) * world.width() as usize + rect.min_x as usize;
                    canvas[cell * 4..cell * 4 + row_bytes].copy_from_slice(line);
                }
            }
            ticks += 1;
            if ticks.is_multiple_of(10) {
                let full = painted_rect(world, world.bounds(), &skylines, &palette);
                let line = world.width() as usize * 4;
                for (kept_line, wanted_line) in canvas.chunks(line).zip(full.chunks(line)) {
                    if kept_line != wanted_line {
                        stale += kept_line
                            .chunks(4)
                            .zip(wanted_line.chunks(4))
                            .filter(|(kept, wanted)| kept != wanted)
                            .count();
                    }
                }
            }
        });
        stale
    }

    #[test]
    fn dirty_uploads_match_a_full_repaint_with_everything() {
        assert_eq!(stale_pixels(Scenario::Everything), 0);
    }

    #[test]
    fn dirty_uploads_match_a_full_repaint_in_a_flood() {
        assert_eq!(stale_pixels(Scenario::Flood), 0);
    }

    #[test]
    fn dirty_uploads_match_a_full_repaint_with_flyovers() {
        assert_eq!(stale_pixels(Scenario::Flyovers), 0);
    }

    #[test]
    fn a_unit_does_not_change_the_wall_or_the_water_around_it() {
        let build = || {
            let mut cells: Vec<_> = (0..7).flat_map(|x| slab(x, 2, Material::Rock)).collect();
            cells.extend((0..8).flat_map(|x| slab(x, 9, Material::Rock)));
            cells.extend((4..7).map(|x| (x, 8, Material::Water)));
            world_with(&cells)
        };
        let bare = build();
        let mut occupied = build();
        for (x, y) in [(1, 6), (5, 7)] {
            occupied.set(x, y, Cell::spawn(Material::Body, x, y, 1));
        }
        let palette = RenderPalette::standard();
        let paint = |world: &World| {
            let skylines: Vec<i32> = (0..world.width()).map(|x| skyline(world, x)).collect();
            painted_rect(world, world.bounds(), &skylines, &palette)
        };
        assert_eq!(skyline(&bare, 1), 2);
        assert_eq!(paint(&occupied), paint(&bare));
    }

    #[test]
    fn incremental_skylines_match_a_full_scan() {
        let mut rng = sf_core::Rng::new(11);
        let mut world = World::new(96, 80, 5);
        let mut skylines = Vec::new();
        refresh_skylines(&world, &mut skylines, &[]);
        let materials = [
            Material::Empty,
            Material::Rock,
            Material::Sand,
            Material::Water,
        ];
        for _ in 0..4000 {
            let mut rects = Vec::new();
            for _ in 0..1 + rng.next_u32() % 4 {
                let x = (rng.next_u32() % 96) as i32;
                let y = (rng.next_u32() % 80) as i32;
                let w = 1 + (rng.next_u32() % 12) as i32;
                let h = 1 + (rng.next_u32() % 12) as i32;
                let rect = IRect::from_pos_size(x, y, w, h).intersect(&world.bounds());
                for cy in rect.min_y..=rect.max_y {
                    for cx in rect.min_x..=rect.max_x {
                        let material = materials[(rng.next_u32() % 4) as usize];
                        world.set(cx, cy, Cell::spawn(material, cx, cy, 0));
                    }
                }
                rects.push(rect);
            }
            let flat = IRect::from_pos_size(
                (rng.next_u32() % 96) as i32,
                (rng.next_u32() % 80) as i32,
                20,
                2,
            )
            .intersect(&world.bounds());
            for cy in flat.min_y..=flat.max_y {
                for cx in flat.min_x..=flat.max_x {
                    world.set(cx, cy, Cell::spawn(Material::Rock, cx, cy, 0));
                }
            }
            rects.push(flat);
            refresh_skylines(&world, &mut skylines, &rects);
            let full: Vec<i32> = (0..world.width()).map(|x| skyline(&world, x)).collect();
            assert_eq!(skylines, full);
        }
    }

    #[test]
    fn skyline_finds_the_first_blocking_cell() {
        let world = world_with(&[
            (1, 3, Material::Grass),
            (1, 5, Material::Dirt),
            (1, 6, Material::Dirt),
            (1, 7, Material::Rock),
            (1, 9, Material::Rock),
            (2, 2, Material::Leaves),
        ]);
        assert_eq!(skyline(&world, 1), 5);
        assert_eq!(skyline(&world, 2), 12);
        assert_eq!(skyline(&world, 0), 12);
    }

    #[test]
    fn cave_cells_get_the_wall_color() {
        let mut cells: Vec<_> = (0..6).flat_map(|x| slab(x, 3, Material::Dirt)).collect();
        cells.extend(slab(1, 8, Material::Rock));
        let world = world_with(&cells);
        let palette = RenderPalette::standard();
        let skylines: Vec<i32> = (0..8).map(|x| skyline(&world, x)).collect();
        let mut pixels = Vec::new();
        world.write_rgba_with(world.bounds(), &mut pixels, &palette);
        let before = pixels.clone();
        paint_cave_wall(
            &mut pixels,
            world.bounds(),
            &world,
            &skylines,
            &palette,
            &mut ShadeField::default(),
        );
        let at = |x: i32, y: i32| ((y * 8 + x) * 4) as usize;
        let wall = cave_wall_rgba(&palette, 1, 6);
        assert_eq!(pixels[at(1, 6)..at(1, 6) + 3], wall[..3]);
        assert_ne!(pixels[at(1, 6) + 3], 0);
        assert_eq!(
            pixels[at(1, 2)..at(1, 2) + 4],
            before[at(1, 2)..at(1, 2) + 4]
        );
        assert_eq!(
            pixels[at(1, 3)..at(1, 3) + 4],
            before[at(1, 3)..at(1, 3) + 4]
        );
        assert_eq!(
            pixels[at(1, 8)..at(1, 8) + 4],
            before[at(1, 8)..at(1, 8) + 4]
        );
        assert_eq!(
            pixels[at(7, 10)..at(7, 10) + 4],
            before[at(7, 10)..at(7, 10) + 4]
        );
        let rock = palette.colors(Material::Rock)[0];
        let wall = cave_wall_rgba(&palette, 0, 0);
        assert!(wall[0] <= rock[0] * 2 / 5 + 1);
    }

    #[test]
    fn opening_a_cave_reuploads_the_column() {
        let mut cells = slab(3, 2, Material::Rock);
        cells.extend(slab(3, 9, Material::Rock));
        let mut world = world_with(&cells);
        let mut skylines = Vec::new();
        assert!(refresh_skylines(&world, &mut skylines, &[]).is_empty());
        assert_eq!(skylines[3], 2);
        for y in 2..5 {
            world.set(3, y, Cell::default());
        }
        let rects = refresh_skylines(&world, &mut skylines, &[IRect::new(2, 1, 4, 5)]);
        assert_eq!(rects, vec![IRect::new(3, 2, 3, 9)]);
        assert_eq!(skylines[3], 9);
        assert!(refresh_skylines(&world, &mut skylines, &[IRect::new(2, 1, 4, 5)]).is_empty());
        for y in 2..5 {
            world.set(3, y, Cell::spawn(Material::Rock, 3, y, 1));
        }
        let rects = refresh_skylines(&world, &mut skylines, &[IRect::new(3, 2, 3, 4)]);
        assert_eq!(rects, vec![IRect::new(3, 2, 3, 9)]);
    }

    #[test]
    fn adjacent_opened_columns_share_one_rect() {
        let mut cells = Vec::new();
        for x in [2, 3] {
            cells.extend(slab(x, 2, Material::Rock));
            cells.extend(slab(x, 8, Material::Rock));
        }
        let mut world = world_with(&cells);
        let mut skylines = Vec::new();
        refresh_skylines(&world, &mut skylines, &[]);
        for (x, y) in [2, 3].into_iter().flat_map(|x| (2..5).map(move |y| (x, y))) {
            world.set(x, y, Cell::default());
        }
        let rects = refresh_skylines(&world, &mut skylines, &[IRect::new(2, 2, 3, 4)]);
        assert_eq!(rects, vec![IRect::new(2, 2, 3, 8)]);
    }

    #[test]
    #[ignore]
    fn cave_wall_cost_on_a_huge_map() {
        let settings = sf_game::GameSettings {
            map_size: sf_game::MapSize::Huge,
            ..sf_game::GameSettings::default()
        };
        let world = sf_game::mapgen::generate(&settings, 2, 1);
        let palette = RenderPalette::standard();
        let runs = 50;
        let mut pixels = Vec::new();
        let started = std::time::Instant::now();
        for _ in 0..runs {
            world.write_rgba_with(world.bounds(), &mut pixels, &palette);
        }
        let plain = started.elapsed().as_secs_f64() * 1000.0 / f64::from(runs);
        let mut shade = ShadeField::default();
        let started = std::time::Instant::now();
        for _ in 0..runs {
            world.write_rgba_with(world.bounds(), &mut pixels, &palette);
            let mut skylines = Vec::new();
            refresh_skylines(&world, &mut skylines, &[]);
            paint_cave_wall(
                &mut pixels,
                world.bounds(),
                &world,
                &skylines,
                &palette,
                &mut shade,
            );
        }
        let walled = started.elapsed().as_secs_f64() * 1000.0 / f64::from(runs);
        println!("whole upload plain {plain:.3} ms, with cave wall {walled:.3} ms");
        assert!(walled < plain + 4.0);
    }

    #[test]
    fn cave_wall_is_off_by_default() {
        let cave_wall = CaveWall::default();
        assert!(!TerrainSettings::new().cave_wall);
        assert!(cave_wall.skylines.is_empty());
    }

    #[test]
    fn a_match_start_paints_the_terrain_once() {
        let look = Look::resolve(
            None,
            crate::calendar::Theme::Season(sf_game::Season::Automne),
        );
        let setup = || BattleGrid {
            cave_wall: true,
            open_sea: Some(40),
        };
        let mut settings = TerrainSettings::new();
        let mut paints = 0;
        for _ in 0..3 {
            settings.prepare_battle(setup(), look);
            paints += usize::from(settings.take_whole_upload());
        }
        assert_eq!(paints, 1);
    }

    #[test]
    fn palette_change_forces_a_full_upload() {
        let standard = RenderPalette::standard();
        assert!(!palette_changed(&standard, &RenderPalette::standard()));
        let mut accented = RenderPalette::standard();
        accented.set_accent(
            Material::Grass,
            Some(Accent {
                colors: [[255, 255, 255, 255]; 2],
                chance: 10,
            }),
        );
        assert!(palette_changed(&standard, &accented));
        let mut recolored = RenderPalette::standard();
        recolored.set_colors(Material::Sand, [[1, 2, 3, 255]; 4]);
        assert!(palette_changed(&standard, &recolored));
    }

    #[test]
    fn faded_scales_only_the_alpha() {
        let rgba = Rgba {
            r: 10,
            g: 20,
            b: 30,
            a: 200,
        };
        assert_eq!(
            faded(rgba, 0.5),
            Rgba {
                r: 10,
                g: 20,
                b: 30,
                a: 100
            }
        );
        assert_eq!(faded(rgba, 2.0).a, 200);
        assert_eq!(faded(rgba, -1.0).a, 0);
    }

    #[test]
    fn mixed_blends_every_channel() {
        let black = Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 255,
        };
        let white = Rgba {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        };
        assert_eq!(mixed(black, white, 0.0), black);
        assert_eq!(mixed(black, white, 1.0), white);
        assert_eq!(mixed(black, white, 0.5).r, 128);
    }

    #[test]
    fn target_is_kept_while_zooming_unless_too_small() {
        assert!(!target_needs_reallocation((300, 200), (250, 150), true));
        assert!(!target_needs_reallocation((300, 200), (300, 200), true));
        assert!(target_needs_reallocation((300, 200), (301, 200), true));
        assert!(target_needs_reallocation((300, 200), (300, 201), true));
    }

    #[test]
    fn target_is_resized_exactly_once_at_rest() {
        assert!(!target_needs_reallocation((300, 200), (300, 200), false));
        assert!(target_needs_reallocation((300, 200), (250, 150), false));
        assert!(target_needs_reallocation((300, 200), (350, 200), false));
    }

    #[test]
    fn a_segment_has_its_thickness_on_both_sides() {
        let at = |x, y| Vector2::new(x, y);
        let corners = segment_corners(at(2.0, 5.0), at(12.0, 5.0), 4.0).unwrap();
        assert_eq!(
            corners,
            [at(2.0, 3.0), at(2.0, 7.0), at(12.0, 3.0), at(12.0, 7.0)]
        );
        assert_eq!(segment_corners(at(1.0, 1.0), at(1.0, 1.0), 4.0), None);
        assert_eq!(segment_corners(at(1.0, 1.0), at(9.0, 1.0), 0.0), None);
    }
}
