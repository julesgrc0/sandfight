use sf_app::calendar::Theme;
use sf_app::gfx::{paint_cave_wall, skyline};
use sf_app::look::Look;
use sf_app::shade::ShadeField;
use sf_game::{GameSettings, Season, mapgen};
use sf_sim::{Material, RenderPalette, World};
use std::error::Error;
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::Path;

const PLAYERS: usize = 4;
const ZONE_WIDTH: i32 = 160;
const ZONE_HEIGHT: i32 = 100;
const ZONE_STEP: i32 = 20;
const ZONES: usize = 3;
const SCALE: i32 = 5;
const REACH: i32 = 12;
const USAGE: &str = "usage: shade_preview <dossier> <graine>";

fn is_solid(world: &World, x: i32, y: i32) -> bool {
    !world.material(x, y).is_see_through() && world.material(x, y) != Material::Water
}

fn overhang_cells(world: &World, skylines: &[i32], left: i32, top: i32) -> usize {
    let mut count = 0;
    for y in top..top + ZONE_HEIGHT {
        for x in left..left + ZONE_WIDTH {
            let shaded = y > skylines[x as usize] && !is_solid(world, x, y);
            let open = (x - REACH..=x + REACH)
                .filter(|&near| (0..world.width()).contains(&near))
                .any(|near| y <= skylines[near as usize] && !is_solid(world, near, y));
            count += usize::from(shaded && open);
        }
    }
    count
}

fn best_zones(world: &World, skylines: &[i32]) -> Vec<(i32, i32)> {
    let mut scored = Vec::new();
    let mut top = 0;
    while top + ZONE_HEIGHT <= world.height() {
        let mut left = 0;
        while left + ZONE_WIDTH <= world.width() {
            scored.push((overhang_cells(world, skylines, left, top), left, top));
            left += ZONE_STEP;
        }
        top += ZONE_STEP;
    }
    scored.sort_by(|a, b| b.cmp(a));
    let mut chosen: Vec<(i32, i32)> = Vec::new();
    for (_, left, top) in scored {
        let apart = chosen
            .iter()
            .all(|&(x, y)| (x - left).abs() >= ZONE_WIDTH || (y - top).abs() >= ZONE_HEIGHT);
        if apart {
            chosen.push((left, top));
        }
        if chosen.len() == ZONES {
            break;
        }
    }
    chosen
}

fn write_png(path: &Path, size: (u32, u32), pixels: &[u8]) -> Result<(), Box<dyn Error>> {
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(path)?), size.0, size.1);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(pixels)?;
    println!("{}", path.display());
    Ok(())
}

fn compose(pixels: &[u8], sky: [u8; 3]) -> Vec<u8> {
    let width = ZONE_WIDTH * SCALE;
    let mut out = Vec::with_capacity((width * ZONE_HEIGHT * SCALE * 4) as usize);
    for row in 0..ZONE_HEIGHT * SCALE {
        for column in 0..width {
            let at = ((row / SCALE * ZONE_WIDTH + column / SCALE) * 4) as usize;
            let alpha = u32::from(pixels[at + 3]);
            for channel in 0..3 {
                let over = u32::from(pixels[at + channel]) * alpha;
                let under = u32::from(sky[channel]) * (255 - alpha);
                out.push(((over + under) / 255) as u8);
            }
            out.push(255);
        }
    }
    out
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = std::env::args().skip(1);
    let folder = arguments.next().ok_or(USAGE)?;
    let seed: u64 = arguments.next().ok_or(USAGE)?.parse()?;
    let folder = Path::new(&folder);
    fs::create_dir_all(folder)?;
    let (world, _) = mapgen::generate_with_entrances(&GameSettings::default(), PLAYERS, seed);
    let look = Look::resolve(Some(Season::Ete), Theme::Season(Season::Ete));
    let palette: RenderPalette = look.palette();
    let sky = look.sky();
    let skylines: Vec<i32> = (0..world.width()).map(|x| skyline(&world, x)).collect();
    let mut shade = ShadeField::default();
    for (index, (left, top)) in best_zones(&world, &skylines).into_iter().enumerate() {
        let rect = sf_core::IRect::from_pos_size(left, top, ZONE_WIDTH, ZONE_HEIGHT);
        let mut pixels = Vec::new();
        world.write_rgba_with(rect, &mut pixels, &palette);
        paint_cave_wall(&mut pixels, rect, &world, &skylines, &palette, &mut shade);
        let image = compose(&pixels, [sky.r, sky.g, sky.b]);
        let size = ((ZONE_WIDTH * SCALE) as u32, (ZONE_HEIGHT * SCALE) as u32);
        write_png(
            &folder.join(format!("zone_{seed}_{index}.png")),
            size,
            &image,
        )?;
    }
    Ok(())
}
