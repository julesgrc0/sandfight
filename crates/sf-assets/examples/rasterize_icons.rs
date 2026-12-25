use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Resolvers, Tree};

const ICON_SIZE: u32 = 16;
const LUCIDE_GRID: f32 = 24.0;
const LUCIDE_STROKE: &str = "stroke-width=\"2\"";
const PIXEL_STROKE: &str = "stroke-width=\"1.5\"";
const INK_ALPHA: u8 = 96;
const PIXEL_CENTER: f32 = 0.5;

fn vendored_svgs(directory: &Path) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        if path.extension().is_some_and(|extension| extension == "svg") {
            paths.push(path);
        }
    }
    paths.sort();
    Ok(paths)
}

fn rasterize(name: &str, svg: &str) -> Result<Vec<bool>, Box<dyn Error>> {
    if !svg.contains(LUCIDE_STROKE) {
        return Err(format!("{name} : attribut {LUCIDE_STROKE} introuvable").into());
    }
    let thinned = svg.replace(LUCIDE_STROKE, PIXEL_STROKE);
    let tree = Tree::from_str(&thinned, &Options::default(), &Resolvers::default())?;
    let mut pixmap = Pixmap::new(ICON_SIZE, ICON_SIZE).ok_or("pixmap impossible")?;
    let scale = ICON_SIZE as f32 / LUCIDE_GRID;
    let transform = Transform::from_row(scale, 0.0, 0.0, scale, PIXEL_CENTER, PIXEL_CENTER);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    let ink = pixmap
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&[.., alpha]| alpha >= INK_ALPHA)
        .collect();
    Ok(ink)
}

fn icon_block(name: &str, ink: &[bool]) -> String {
    let rows: Vec<String> = ink
        .chunks(ICON_SIZE as usize)
        .map(|row| {
            row.iter()
                .map(|&inked| if inked { '#' } else { '.' })
                .collect()
        })
        .collect();
    format!("icon {name}\n{}\n", rows.join("\n"))
}

fn main() -> Result<(), Box<dyn Error>> {
    let crate_dir = &PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let mut sheet = format!("icons {ICON_SIZE}\n");
    for path in vendored_svgs(&crate_dir.join("vendor/lucide"))? {
        let name = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .ok_or("nom de fichier invalide")?;
        let ink = rasterize(name, &fs::read_to_string(&path)?)?;
        sheet.push('\n');
        sheet.push_str(&icon_block(name, &ink));
    }
    fs::write(crate_dir.join("data/icons16.sfs"), sheet)?;
    Ok(())
}
