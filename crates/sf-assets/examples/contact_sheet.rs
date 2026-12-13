use std::error::Error;
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::Path;

use sf_assets::{PALETTE, Rgba, RgbaImage, Team, compose_grid};

const SHEET_BACKGROUND: Rgba = Rgba::hex(0x303038);
const SWATCH_SIZE: u32 = 16;
const SWATCH_GAP: u32 = 2;
const PALETTE_COLUMNS: usize = 8;

fn write_png(path: &Path, image: &RgbaImage) -> Result<(), Box<dyn Error>> {
    let mut encoder = png::Encoder::new(
        BufWriter::new(File::create(path)?),
        image.width,
        image.height,
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&image.pixels)?;
    Ok(())
}

fn swatch(color: Rgba) -> RgbaImage {
    RgbaImage::filled(SWATCH_SIZE, SWATCH_SIZE, color)
}

fn palette_sheet() -> RgbaImage {
    let mut swatches: Vec<RgbaImage> = PALETTE.iter().map(|(_, color)| swatch(*color)).collect();
    for team in Team::ALL {
        let colors = team.colors();
        swatches.extend([colors.light, colors.base, colors.dark].map(swatch));
        let padding = PALETTE_COLUMNS - 3;
        swatches.extend((0..padding).map(|_| swatch(SHEET_BACKGROUND)));
    }
    compose_grid(&swatches, PALETTE_COLUMNS, SWATCH_GAP, SHEET_BACKGROUND)
}

fn main() -> Result<(), Box<dyn Error>> {
    let out_dir = std::env::args()
        .nth(1)
        .ok_or("usage : contact_sheet <dossier_de_sortie>")?;
    let out_dir = Path::new(&out_dir);
    fs::create_dir_all(out_dir)?;
    write_png(&out_dir.join("palette.png"), &palette_sheet())?;
    Ok(())
}
