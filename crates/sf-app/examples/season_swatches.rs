use sf_app::calendar::{Holiday, Theme};
use sf_app::look::Look;
use sf_assets::{Rgba, RgbaImage, compose_grid};
use sf_game::Season;
use sf_sim::{Material, RenderPalette};
use std::error::Error;
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::Path;

const BACKGROUND: Rgba = Rgba::hex(0x303038);
const EMPTY: Rgba = Rgba::hex(0x425468);
const SWATCH_SIZE: u32 = 12;
const SWATCH_GAP: u32 = 2;
const GROUP_GAP: u32 = 10;
const MATERIALS: [Material; 6] = [
    Material::Grass,
    Material::Leaves,
    Material::Wood,
    Material::Water,
    Material::Sand,
    Material::Dirt,
];
const HOLIDAYS: [Holiday; 6] = [
    Holiday::Noel,
    Holiday::NouvelAn,
    Holiday::Halloween,
    Holiday::Paques,
    Holiday::FeteNationale,
    Holiday::SaintValentin,
];

fn swatch(color: Rgba) -> RgbaImage {
    RgbaImage::filled(SWATCH_SIZE, SWATCH_SIZE, color)
}

fn from_bytes([red, green, blue, _]: [u8; 4]) -> Rgba {
    Rgba::opaque(red, green, blue)
}

fn material_group(palette: &RenderPalette, material: Material) -> RgbaImage {
    let mut cells: Vec<RgbaImage> = palette
        .colors(material)
        .into_iter()
        .map(|shade| swatch(from_bytes(shade)))
        .collect();
    match palette.accent(material) {
        Some(accent) => cells.extend(
            accent
                .colors
                .into_iter()
                .map(|color| swatch(from_bytes(color))),
        ),
        None => cells.extend([swatch(EMPTY), swatch(EMPTY)]),
    }
    compose_grid(&cells, cells.len(), SWATCH_GAP, BACKGROUND)
}

fn look_row(look: Look) -> RgbaImage {
    let palette = look.palette();
    let groups: Vec<RgbaImage> = MATERIALS
        .into_iter()
        .map(|material| material_group(&palette, material))
        .collect();
    compose_grid(&groups, groups.len(), GROUP_GAP, BACKGROUND)
}

fn sheet() -> RgbaImage {
    let looks = Season::ALL
        .into_iter()
        .map(|season| Look::resolve(None, Theme::Season(season)))
        .chain(
            HOLIDAYS
                .into_iter()
                .map(|holiday| Look::resolve(None, Theme::Holiday(holiday))),
        );
    let rows: Vec<RgbaImage> = looks.map(look_row).collect();
    compose_grid(&rows, 1, GROUP_GAP, BACKGROUND)
}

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

fn main() -> Result<(), Box<dyn Error>> {
    let out_dir = std::env::args()
        .nth(1)
        .ok_or("usage : season_swatches <dossier_de_sortie>")?;
    let out_dir = Path::new(&out_dir);
    fs::create_dir_all(out_dir)?;
    write_png(&out_dir.join("seasons.png"), &sheet())?;
    Ok(())
}
