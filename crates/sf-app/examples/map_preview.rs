use sf_app::map_preview::{CAVE, SKY, is_ground};
use sf_assets::{Catalog, Rgba, RgbaImage, SpriteId, Team, compose_grid};
use sf_game::mapgen::SiteKind;
use sf_game::{GameSettings, Landform, MapOptions, MapScene, MapSize, mapgen};
use sf_sim::{Material, RenderPalette, World};
use std::error::Error;
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::Path;

const PLAYERS: usize = 4;
const CELL_PIXELS: i32 = 2;
const ZOOM_PIXELS: i32 = 4;
const ZOOM_MARGIN: i32 = 12;
const SHEET_SCALE: u32 = 8;
const SHEET_GAP: u32 = 8;
const SHEET_BACKDROP: Rgba = Rgba::hex(0x28201c);
const SHEET_BORDER: Rgba = Rgba::hex(0x303038);
const UNDERGROUND_SPRITES: [SpriteId; 18] = [
    SpriteId::DecorCrystal,
    SpriteId::DecorStalagmite,
    SpriteId::DecorCaveMushroom,
    SpriteId::DecorBones,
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
];
const ZOOM_OPTION: &str = "--zoom";
const SIZE_OPTION: &str = "--taille";
const LANDFORM_OPTION: &str = "--relief-type";
const USAGE: &str = "usage: map_preview [--zoom] [--taille petite|moyenne|grande|immense] [--relief-type ile|iles|pont|caverne] <dossier> <graine>...";
const DECOR_MARK: [u8; 4] = [255, 0, 255, 255];
const CRATE_MARK: [u8; 4] = [255, 220, 0, 255];
const CRATE_MARK_SIZE: i32 = 5;

struct View {
    left: i32,
    top: i32,
    columns: i32,
    rows: i32,
    pixels: i32,
}

impl View {
    fn whole(world: &World) -> View {
        View {
            left: 0,
            top: 0,
            columns: world.width(),
            rows: world.height(),
            pixels: CELL_PIXELS,
        }
    }

    fn around(world: &World, (left, top): (i32, i32), (right, bottom): (i32, i32)) -> View {
        let left = (left - ZOOM_MARGIN).max(0);
        let top = (top - ZOOM_MARGIN).max(0);
        View {
            left,
            top,
            columns: (right + ZOOM_MARGIN + 1).min(world.width()) - left,
            rows: (bottom + ZOOM_MARGIN + 1).min(world.height()) - top,
            pixels: ZOOM_PIXELS,
        }
    }

    fn size(&self) -> (u32, u32) {
        (
            (self.columns * self.pixels) as u32,
            (self.rows * self.pixels) as u32,
        )
    }

    fn paint(&self, image: &mut [u8], (x, y): (i32, i32), color: [u8; 4]) {
        let (column, row) = (x - self.left, y - self.top);
        if !(0..self.columns).contains(&column) || !(0..self.rows).contains(&row) {
            return;
        }
        for dy in 0..self.pixels {
            for dx in 0..self.pixels {
                let line = (row * self.pixels + dy) * self.columns * self.pixels;
                let index = ((line + column * self.pixels + dx) * 4) as usize;
                image[index..index + 4].copy_from_slice(&color);
            }
        }
    }
}

fn render(world: &World, crates: &[(i32, i32)], seed: u64, view: &View) -> Vec<u8> {
    let palette = RenderPalette::standard();
    let (width, height) = view.size();
    let mut pixels = vec![0; (width * height * 4) as usize];
    for x in 0..world.width() {
        let mut underground = false;
        for y in 0..world.height() {
            let material = world.material(x, y);
            underground |= is_ground(material);
            let color = match material {
                Material::Empty if underground => CAVE,
                Material::Empty => SKY,
                _ => palette.colors(material)[0],
            };
            view.paint(&mut pixels, (x, y), color);
        }
    }
    for sprite in MapScene::scan(world, seed).decor() {
        view.paint(&mut pixels, (sprite.x, sprite.y), DECOR_MARK);
    }
    for &(left, top) in crates {
        for x in left..left + CRATE_MARK_SIZE {
            for y in top..top + CRATE_MARK_SIZE {
                view.paint(&mut pixels, (x, y), CRATE_MARK);
            }
        }
    }
    pixels
}

fn write_png(
    path: &Path,
    (width, height): (u32, u32),
    pixels: &[u8],
) -> Result<(), Box<dyn Error>> {
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(path)?), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(pixels)?;
    println!("{}", path.display());
    Ok(())
}

fn site_name(kind: SiteKind) -> &'static str {
    match kind {
        SiteKind::Stairs => "escalier",
        SiteKind::Chamber => "salle",
        SiteKind::Mine => "mine",
        SiteKind::Dwelling => "sous_terrain",
    }
}

fn take_value(arguments: &mut Vec<String>, option: &str) -> Result<Option<String>, Box<dyn Error>> {
    let Some(slot) = arguments.iter().position(|argument| argument == option) else {
        return Ok(None);
    };
    if slot + 1 >= arguments.len() {
        return Err(USAGE.into());
    }
    let name = arguments.remove(slot + 1).to_lowercase();
    arguments.remove(slot);
    Ok(Some(name))
}

fn take_landform(arguments: &mut Vec<String>) -> Result<MapOptions, Box<dyn Error>> {
    let (landform, great_bridge) = match take_value(arguments, LANDFORM_OPTION)?.as_deref() {
        None | Some("ile") => (Landform::Island, false),
        Some("iles") => (Landform::Twins, false),
        Some("pont") => (Landform::Twins, true),
        Some("caverne") => (Landform::Cavern, false),
        Some(_) => return Err(USAGE.into()),
    };
    Ok(MapOptions {
        landform,
        great_bridge,
        ..MapOptions::default()
    })
}

fn take_size(arguments: &mut Vec<String>) -> Result<MapSize, Box<dyn Error>> {
    let Some(name) = take_value(arguments, SIZE_OPTION)? else {
        return Ok(GameSettings::default().map_size);
    };
    MapSize::ALL
        .into_iter()
        .find(|size| size.name_fr().to_lowercase() == name)
        .ok_or_else(|| USAGE.into())
}

fn write_map(
    folder: &Path,
    (map_size, map): (MapSize, MapOptions),
    seed: u64,
    zoom: Option<&Path>,
) -> Result<(), Box<dyn Error>> {
    let settings = GameSettings {
        map_size,
        map,
        ..GameSettings::default()
    };
    let (world, layout) = mapgen::generate_with_entrances(&settings, PLAYERS, seed);
    let view = View::whole(&world);
    let path = folder.join(format!("map_{seed}.png"));
    let crates = &layout.buried_crates;
    write_png(&path, view.size(), &render(&world, crates, seed, &view))?;
    let Some(zoom) = zoom else {
        return Ok(());
    };
    for (index, site) in layout.sites.iter().enumerate() {
        let view = View::around(&world, (site.left, site.top), (site.right, site.bottom));
        let path = zoom.join(format!("map_{seed}_{}_{index}.png", site_name(site.kind)));
        write_png(&path, view.size(), &render(&world, crates, seed, &view))?;
    }
    for (index, &(left, top)) in crates.iter().enumerate() {
        let end = (left + CRATE_MARK_SIZE - 1, top + CRATE_MARK_SIZE - 1);
        let view = View::around(&world, (left, top), end);
        let path = zoom.join(format!("map_{seed}_caisse_{index}.png"));
        write_png(&path, view.size(), &render(&world, crates, seed, &view))?;
    }
    Ok(())
}

fn sprite_sheet(catalog: &Catalog) -> RgbaImage {
    let sprites: Vec<RgbaImage> = UNDERGROUND_SPRITES
        .iter()
        .flat_map(|&id| {
            (0..catalog.sprite(id).frames.len())
                .map(move |frame| catalog.render(id, frame, Team::ALL[0]).scaled(SHEET_SCALE))
        })
        .collect();
    let width = sprites.iter().map(|sprite| sprite.width).max().unwrap_or(1);
    let height = sprites
        .iter()
        .map(|sprite| sprite.height)
        .max()
        .unwrap_or(1);
    let cells: Vec<RgbaImage> = sprites
        .iter()
        .map(|sprite| {
            let mut cell = RgbaImage::filled(width, height, SHEET_BACKDROP);
            cell.blit(
                sprite,
                ((width - sprite.width) / 2) as i32,
                (height - sprite.height) as i32,
            );
            cell
        })
        .collect();
    compose_grid(&cells, UNDERGROUND_SPRITES.len(), SHEET_GAP, SHEET_BORDER)
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments: Vec<String> = std::env::args().skip(1).collect();
    let zoomed = arguments.iter().any(|argument| argument == ZOOM_OPTION);
    arguments.retain(|argument| argument != ZOOM_OPTION);
    let map_size = take_size(&mut arguments)?;
    let map = take_landform(&mut arguments)?;
    let mut arguments = arguments.into_iter();
    let folder = arguments.next().ok_or(USAGE)?;
    let folder = Path::new(&folder);
    fs::create_dir_all(folder)?;
    let zoom = folder.join("zoom");
    if zoomed {
        fs::create_dir_all(&zoom)?;
        let sheet = sprite_sheet(&Catalog::load());
        write_png(
            &zoom.join("decor_souterrain.png"),
            (sheet.width, sheet.height),
            &sheet.pixels,
        )?;
    }
    for seed in arguments {
        let zoom = zoomed.then_some(zoom.as_path());
        write_map(folder, (map_size, map), seed.parse()?, zoom)?;
    }
    Ok(())
}
