use sf_game::{GameSettings, MapScene, mapgen};
use sf_sim::{Material, RenderPalette, World};
use std::error::Error;
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::Path;

const PLAYERS: usize = 4;
const CELL_PIXELS: i32 = 2;
const SKY: [u8; 4] = [120, 180, 232, 255];
const CAVE: [u8; 4] = [40, 30, 28, 255];
const DECOR_MARK: [u8; 4] = [255, 0, 255, 255];

fn paint(pixels: &mut [u8], width: i32, (x, y): (i32, i32), color: [u8; 4]) {
    for dy in 0..CELL_PIXELS {
        for dx in 0..CELL_PIXELS {
            let index = (((y * CELL_PIXELS + dy) * width * CELL_PIXELS + x * CELL_PIXELS + dx) * 4)
                as usize;
            pixels[index..index + 4].copy_from_slice(&color);
        }
    }
}

fn is_ground(material: Material) -> bool {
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

fn render(world: &World, seed: u64) -> Vec<u8> {
    let palette = RenderPalette::standard();
    let (width, height) = (world.width(), world.height());
    let mut pixels = vec![0; (width * height * CELL_PIXELS * CELL_PIXELS * 4) as usize];
    for x in 0..width {
        let mut underground = false;
        for y in 0..height {
            let material = world.material(x, y);
            underground |= is_ground(material);
            let color = match material {
                Material::Empty if underground => CAVE,
                Material::Empty => SKY,
                _ => palette.colors(material)[0],
            };
            paint(&mut pixels, width, (x, y), color);
        }
    }
    for sprite in MapScene::scan(world, seed).decor() {
        paint(&mut pixels, width, (sprite.x, sprite.y), DECOR_MARK);
    }
    pixels
}

fn write_map(folder: &Path, seed: u64) -> Result<(), Box<dyn Error>> {
    let world = mapgen::generate(&GameSettings::default(), PLAYERS, seed);
    let path = folder.join(format!("map_{seed}.png"));
    let file = BufWriter::new(File::create(&path)?);
    let mut encoder = png::Encoder::new(
        file,
        (world.width() * CELL_PIXELS) as u32,
        (world.height() * CELL_PIXELS) as u32,
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()?
        .write_image_data(&render(&world, seed))?;
    println!("{}", path.display());
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = std::env::args().skip(1);
    let folder = arguments
        .next()
        .ok_or("usage: map_preview <dossier> <graine>...")?;
    fs::create_dir_all(&folder)?;
    for seed in arguments {
        write_map(Path::new(&folder), seed.parse()?)?;
    }
    Ok(())
}
