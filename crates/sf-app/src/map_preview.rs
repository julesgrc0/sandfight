use crate::scene_view::{DECOR_ALPHA, bridge_rgb};
use sf_game::mapgen::{bridge_parts, generate_scene};
use sf_game::{BridgePart, GameSettings, MapOptions, MapSize, TerrainMode};
use sf_sim::{Material, RenderPalette, World};
#[cfg(not(target_os = "emscripten"))]
use std::sync::mpsc::{self, Receiver, TryRecvError};
#[cfg(not(target_os = "emscripten"))]
use std::thread;

pub const SKY: [u8; 4] = [120, 180, 232, 255];
pub const CAVE: [u8; 4] = [40, 30, 28, 255];

#[cfg(target_os = "emscripten")]
const SETTLE_SECONDS: f64 = 0.35;
#[cfg(not(target_os = "emscripten"))]
const SETTLE_SECONDS: f64 = 0.0;

const CHANNELS: usize = 4;

pub fn is_ground(material: Material) -> bool {
    matches!(
        material,
        Material::Dirt
            | Material::Rock
            | Material::Grass
            | Material::Sand
            | Material::Ice
            | Material::Snow
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreviewKey {
    pub size: MapSize,
    pub options: MapOptions,
    pub players: usize,
    pub seed: u64,
}

impl PreviewKey {
    pub fn of(settings: &GameSettings, players: usize, seed: u64) -> Option<PreviewKey> {
        if settings.terrain == TerrainMode::Drawn {
            return None;
        }
        Some(PreviewKey {
            size: settings.map_size,
            options: settings.map,
            players,
            seed,
        })
    }

    fn settings(&self) -> GameSettings {
        GameSettings {
            map_size: self.size,
            map: self.options,
            terrain: TerrainMode::Generated,
            ..GameSettings::default()
        }
    }

    pub fn world(&self) -> World {
        generate_scene(&self.settings(), self.players, self.seed).0
    }

    pub fn image(&self) -> MapImage {
        let world = self.world();
        let parts = bridge_parts(&self.settings(), &world, self.seed);
        MapImage::of(&world).with_bridge(&parts)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl MapImage {
    pub fn of(world: &World) -> MapImage {
        let palette = RenderPalette::standard();
        let (width, height) = (world.width() as usize, world.height() as usize);
        let mut rgba = vec![0; width * height * CHANNELS];
        for x in 0..width {
            let mut underground = false;
            for y in 0..height {
                let material = world.material(x as i32, y as i32);
                underground |= is_ground(material);
                let color = match material {
                    Material::Empty if underground => CAVE,
                    Material::Empty => SKY,
                    _ => palette.colors(material)[0],
                };
                let [red, green, blue, _] = color;
                let index = (y * width + x) * CHANNELS;
                rgba[index..index + CHANNELS].copy_from_slice(&[red, green, blue, u8::MAX]);
            }
        }
        MapImage {
            width: width as u32,
            height: height as u32,
            rgba,
        }
    }

    pub fn with_bridge(mut self, parts: &[BridgePart]) -> MapImage {
        let (width, height) = (self.width as i32, self.height as i32);
        for part in parts {
            let over = bridge_rgb(part.material);
            for y in part.y.max(0)..(part.y + part.h).min(height) {
                for x in part.x.max(0)..(part.x + part.w).min(width) {
                    let index = (y * width + x) as usize * CHANNELS;
                    for (channel, &shade) in self.rgba[index..].iter_mut().zip(&over) {
                        *channel = blended(*channel, shade);
                    }
                }
            }
        }
        self
    }

    pub fn middle(&self, columns: u32) -> MapImage {
        let width = columns.max(1);
        let first = (self.width as i32 - width as i32) / 2;
        let last = self.width as i32 - 1;
        let cells: Vec<usize> = (first..first + width as i32)
            .map(|x| x.clamp(0, last) as usize * CHANNELS)
            .collect();
        let rgba = self
            .rgba
            .chunks_exact(self.width as usize * CHANNELS)
            .flat_map(|row| cells.iter().flat_map(|&cell| &row[cell..cell + CHANNELS]))
            .copied()
            .collect();
        MapImage {
            width,
            height: self.height,
            rgba,
        }
    }

    pub fn resized(&self, width: u32, height: u32) -> MapImage {
        let (width, height) = (width.max(1), height.max(1));
        if (width, height) == (self.width, self.height) {
            return self.clone();
        }
        let (old_width, old_height) = (self.width as usize, self.height as usize);
        let (new_width, new_height) = (width as usize, height as usize);
        let columns = averaged(
            (&self.rgba, old_width),
            (new_width, old_height),
            (old_width, new_width),
            old_height,
            |row, column, stride| row * stride + column,
        );
        let rgba = averaged(
            (&columns, new_width),
            (new_width, new_height),
            (old_height, new_height),
            new_width,
            |column, row, stride| row * stride + column,
        );
        MapImage {
            width,
            height,
            rgba,
        }
    }
}

fn blended(under: u8, over: u8) -> u8 {
    (f32::from(under) * (1.0 - DECOR_ALPHA) + f32::from(over) * DECOR_ALPHA).round() as u8
}

fn averaged(
    (source, source_width): (&[u8], usize),
    (target_width, target_height): (usize, usize),
    (length, target): (usize, usize),
    lanes: usize,
    cell: impl Fn(usize, usize, usize) -> usize,
) -> Vec<u8> {
    let mut pixels = vec![u8::MAX; target_width * target_height * CHANNELS];
    for lane in 0..lanes {
        for position in 0..target {
            let (start, end) = (position * length, (position + 1) * length);
            let mut sums = [0; CHANNELS - 1];
            for index in start / target..end.div_ceil(target) {
                let covered = end.min((index + 1) * target) - start.max(index * target);
                let from = cell(lane, index, source_width) * CHANNELS;
                for (channel, sum) in sums.iter_mut().enumerate() {
                    *sum += usize::from(source[from + channel]) * covered;
                }
            }
            let to = cell(lane, position, target_width) * CHANNELS;
            for (channel, sum) in sums.into_iter().enumerate() {
                pixels[to + channel] = ((sum + length / 2) / length) as u8;
            }
        }
    }
    pixels
}

pub fn fitted((width, height): (u32, u32), area: (i32, i32)) -> (u32, u32) {
    let (width, height) = (u64::from(width.max(1)), u64::from(height.max(1)));
    let (room_width, room_height) = (area.0.max(0) as u64, area.1.max(0) as u64);
    let (fit_width, fit_height) = if room_width * height <= room_height * width {
        (room_width, room_width * height / width)
    } else {
        (room_height * width / height, room_height)
    };
    (fit_width.max(1) as u32, fit_height.max(1) as u32)
}

pub fn shown_columns((island, height): (u32, u32), area: (i32, i32)) -> u32 {
    let (room_width, room_height) = (area.0.max(1) as u64, area.1.max(1) as u64);
    let filling = u64::from(height) * room_width / room_height;
    (filling as u32).max(island)
}

#[derive(Default)]
pub struct MapPreview {
    requested: Option<(PreviewKey, f64)>,
    ready: Option<(PreviewKey, MapImage)>,
    failed: Vec<PreviewKey>,
    #[cfg(not(target_os = "emscripten"))]
    worker: Option<(PreviewKey, Receiver<MapImage>)>,
}

impl MapPreview {
    pub fn new() -> MapPreview {
        MapPreview::default()
    }

    pub fn request(&mut self, key: Option<PreviewKey>, now: f64) {
        if key == self.requested_key() {
            return;
        }
        self.requested = key.map(|key| (key, now));
        if key.is_none() {
            self.ready = None;
        }
    }

    pub fn update(&mut self, now: f64) {
        self.collect();
        let Some((key, asked)) = self.requested else {
            return;
        };
        let drawn = self.ready.as_ref().is_some_and(|(ready, _)| *ready == key);
        if drawn || self.failed.contains(&key) || now - asked < SETTLE_SECONDS {
            return;
        }
        self.draw(key);
    }

    pub fn image(&self) -> Option<&MapImage> {
        self.requested?;
        self.ready.as_ref().map(|(_, image)| image)
    }

    pub fn shown_key(&self) -> Option<PreviewKey> {
        self.requested?;
        self.ready.as_ref().map(|(key, _)| *key)
    }

    pub fn is_current(&self) -> bool {
        self.requested_key()
            .is_none_or(|key| self.ready.as_ref().is_some_and(|(ready, _)| *ready == key))
    }

    fn requested_key(&self) -> Option<PreviewKey> {
        self.requested.map(|(key, _)| key)
    }

    #[cfg(not(target_os = "emscripten"))]
    fn collect(&mut self) {
        let Some((key, receiver)) = &self.worker else {
            return;
        };
        let key = *key;
        match receiver.try_recv() {
            Ok(image) => {
                if self.requested.is_some() {
                    self.ready = Some((key, image));
                }
            }
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => self.failed.push(key),
        }
        self.worker = None;
    }

    #[cfg(target_os = "emscripten")]
    fn collect(&mut self) {}

    #[cfg(not(target_os = "emscripten"))]
    fn draw(&mut self, key: PreviewKey) {
        if self.worker.is_some() {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        let spawned = thread::Builder::new()
            .name("map-preview".into())
            .spawn(move || {
                let _ = sender.send(key.image());
            });
        match spawned {
            Ok(_) => self.worker = Some((key, receiver)),
            Err(error) => {
                log::warn!("aperçu de carte non calculé : {error}");
                self.failed.push(key);
            }
        }
    }

    #[cfg(target_os = "emscripten")]
    fn draw(&mut self, key: PreviewKey) {
        self.ready = Some((key, key.image()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hotseat::HotSeatBuild;
    use crate::setup::LocalSetup;
    use sf_game::{
        AimGuide, BridgeMaterial, Caves, Climate, Lakes, Landform, LavaPools, Relief, SeasonMode,
        Structures, Vegetation,
    };
    use std::thread;
    use std::time::{Duration, Instant};

    fn small_setup() -> LocalSetup {
        let mut setup = LocalSetup::new();
        setup.settings.map_size = MapSize::Small;
        setup.settings.map.caves = Caves::Few;
        setup
    }

    fn key_of(settings: &GameSettings, players: usize, seed: u64) -> PreviewKey {
        PreviewKey::of(settings, players, seed).unwrap()
    }

    fn pixel(image: &MapImage, x: u32, y: u32) -> [u8; 4] {
        let index = ((y * image.width + x) * 4) as usize;
        image.rgba[index..index + 4].try_into().unwrap()
    }

    fn halves() -> MapImage {
        let row = [[0, 0, 0, 255], [0, 0, 0, 255], [255; 4], [255; 4]].concat();
        MapImage {
            width: 4,
            height: 2,
            rgba: row.repeat(2),
        }
    }

    #[test]
    fn the_preview_is_the_map_that_will_be_played() {
        for seed in [3, 9] {
            let setup = small_setup();
            let preview = key_of(&setup.settings, setup.seats.len(), seed).world();
            let played = HotSeatBuild::new(&setup, seed).into_match();
            assert_eq!(preview.checksum(), played.game().world().checksum());
        }
    }

    #[test]
    fn a_drawn_terrain_has_no_preview() {
        let settings = GameSettings {
            terrain: TerrainMode::Drawn,
            ..GameSettings::default()
        };
        assert_eq!(PreviewKey::of(&settings, 2, 3), None);
    }

    #[test]
    fn only_what_shapes_the_map_changes_the_key() {
        let base = small_setup().settings;
        let key = key_of(&base, 2, 3);
        let changed = |change: fn(&mut GameSettings)| {
            let mut settings = base.clone();
            change(&mut settings);
            key_of(&settings, 2, 3)
        };
        assert_eq!(changed(|s| s.wind = !s.wind), key);
        assert_eq!(changed(|s| s.units_per_player = 4), key);
        assert_eq!(changed(|s| s.turn_seconds = 60), key);
        assert_eq!(changed(|s| s.aim_guide = AimGuide::Full), key);
        assert_eq!(changed(|s| s.seasons = SeasonMode::Auto), key);
        assert_ne!(changed(|s| s.map_size = MapSize::Medium), key);
        assert_ne!(changed(|s| s.map.climate = Climate::Desert), key);
        assert_ne!(changed(|s| s.map.relief = Relief::Flat), key);
        assert_ne!(changed(|s| s.map.caves = Caves::None), key);
        assert_ne!(changed(|s| s.map.structures = Structures::None), key);
        assert_ne!(changed(|s| s.map.lakes = Lakes::None), key);
        assert_ne!(changed(|s| s.map.lava = LavaPools::None), key);
        assert_ne!(changed(|s| s.map.vegetation = Vegetation::None), key);
        assert_ne!(changed(|s| s.map.landform = Landform::Twins), key);
        assert_ne!(changed(|s| s.map.great_bridge = true), key);
        assert_ne!(key_of(&base, 3, 3), key);
        assert_ne!(key_of(&base, 2, 4), key);
    }

    #[test]
    fn a_hollow_below_the_ground_is_not_sky() {
        let mut world = World::new(8, 8, 1);
        for x in 0..8 {
            world.place(x, 3, Material::Rock);
        }
        let image = MapImage::of(&world);
        let rock = RenderPalette::standard().colors(Material::Rock)[0];
        assert_eq!((image.width, image.height), (8, 8));
        assert_eq!(pixel(&image, 2, 1), SKY);
        assert_eq!(pixel(&image, 2, 3), rock);
        assert_eq!(pixel(&image, 2, 5), CAVE);
    }

    #[test]
    fn the_great_bridge_shows_faded_over_the_sky() {
        let part = BridgePart {
            x: 2,
            y: 1,
            w: 3,
            h: 2,
            material: BridgeMaterial::Stone,
        };
        let image = MapImage::of(&World::new(8, 8, 1)).with_bridge(&[part]);
        let rock = bridge_rgb(BridgeMaterial::Stone);
        let faded = [0, 1, 2].map(|channel| blended(SKY[channel], rock[channel]));
        assert_eq!(pixel(&image, 2, 1), [faded[0], faded[1], faded[2], 255]);
        assert_eq!(pixel(&image, 4, 2), pixel(&image, 2, 1));
        assert_eq!(pixel(&image, 5, 1), SKY);
        assert_ne!(pixel(&image, 2, 1), SKY);
    }

    #[test]
    fn the_preview_of_a_bridged_map_draws_the_structure() {
        let mut settings = small_setup().settings;
        settings.map.landform = Landform::Twins;
        settings.map.great_bridge = true;
        let key = key_of(&settings, 2, 3);
        assert_ne!(key.image(), MapImage::of(&key.world()));
    }

    #[test]
    fn resizing_keeps_the_average_color() {
        let image = halves();
        let narrow = image.resized(2, 1);
        assert_eq!(pixel(&narrow, 0, 0), [0, 0, 0, 255]);
        assert_eq!(pixel(&narrow, 1, 0), [255; 4]);
        let single = image.resized(1, 1);
        let [red, green, blue, alpha] = pixel(&single, 0, 0);
        for channel in [red, green, blue] {
            assert!((127..=128).contains(&channel), "{channel}");
        }
        assert_eq!(alpha, 255);
        assert_eq!(image.resized(4, 2), image);
        let large = image.resized(8, 4);
        assert_eq!((large.width, large.height), (8, 4));
        assert_eq!(large.rgba.len(), 8 * 4 * 4);
        assert_eq!(pixel(&large, 0, 0), [0, 0, 0, 255]);
        assert_eq!(pixel(&large, 0, 3), [0, 0, 0, 255]);
        assert_eq!(pixel(&large, 7, 0), [255; 4]);
        assert_eq!(pixel(&large, 7, 3), [255; 4]);
    }

    #[test]
    fn resizing_one_side_keeps_the_other() {
        let image = halves();
        let black = [0, 0, 0, 255];
        let white = [255; 4];
        let flat = image.resized(4, 1);
        assert_eq!(flat.rgba, [black, black, white, white].concat());
        let narrow = image.resized(2, 2);
        assert_eq!(narrow.rgba, [black, white, black, white].concat());
    }

    #[test]
    fn the_middle_drops_as_much_on_both_sides() {
        let image = halves();
        let black = [0, 0, 0, 255];
        let white = [255; 4];
        let middle = image.middle(2);
        assert_eq!((middle.width, middle.height), (2, 2));
        assert_eq!(middle.rgba, [black, white, black, white].concat());
        assert_eq!(image.middle(4), image);
        assert_eq!(image.middle(0).width, 1);
    }

    #[test]
    fn the_middle_repeats_the_edges_when_it_is_wider() {
        let image = halves();
        let black = [0, 0, 0, 255];
        let white = [255; 4];
        let wide = image.middle(8);
        let row = [[black; 4], [white; 4]].concat().concat();
        assert_eq!((wide.width, wide.height), (8, 2));
        assert_eq!(wide.rgba, row.repeat(2));
    }

    #[test]
    fn the_sea_grows_or_shrinks_to_fill_the_room_but_the_island_stays_whole() {
        let island = (640, 324);
        assert_eq!(shown_columns(island, (800, 370)), 700);
        assert_eq!(shown_columns(island, (900, 100)), 2916);
        assert_eq!(shown_columns(island, (300, 600)), 640);
        assert_eq!(shown_columns(island, (0, 0)), 640);
    }

    #[test]
    fn the_fitted_size_keeps_the_ratio() {
        assert_eq!(fitted((640, 324), (400, 100)), (197, 100));
        assert_eq!(fitted((640, 324), (320, 400)), (320, 162));
        assert_eq!(fitted((640, 324), (0, 0)), (1, 1));
    }

    #[test]
    fn the_last_request_wins() {
        let setup = small_setup();
        let first = key_of(&setup.settings, 2, 1);
        let second = key_of(&setup.settings, 2, 2);
        let mut preview = MapPreview::new();
        preview.request(Some(first), 0.0);
        preview.update(1.0);
        preview.request(Some(second), 1.0);
        let started = Instant::now();
        while !preview.is_current() {
            assert!(started.elapsed() < Duration::from_secs(60));
            preview.update(2.0);
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(preview.image(), Some(&second.image()));
        preview.request(None, 3.0);
        assert_eq!(preview.image(), None);
        assert!(preview.is_current());
    }
}
