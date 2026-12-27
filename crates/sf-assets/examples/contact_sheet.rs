use std::error::Error;
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::Path;

use sf_assets::look::{Look, styled};
use sf_assets::skin::{Canopy, HEAD_ROOM, Headgear, Outfit, Skin, Visor, compose};
use sf_assets::{
    Catalog, FONT_CHARS, Font, Icon, IconSet, PALETTE, Rgba, RgbaImage, SpriteId, Team,
    compose_grid,
};

const SHEET_BACKGROUND: Rgba = Rgba::hex(0x303038);
const SWATCH_SIZE: u32 = 16;
const SWATCH_GAP: u32 = 2;
const PALETTE_COLUMNS: usize = 8;
const SPRITE_SCALE: u32 = 4;
const SPRITE_GAP: u32 = 4;
const SPRITE_BACKDROP: Rgba = Rgba::hex(0x8fa3b0);
const LOOK_SCALE: u32 = 6;
const REFERENCE_SCALE: u32 = 6;
const BUOY_IDS: [SpriteId; 3] = [
    SpriteId::UnitIdle,
    SpriteId::UnitBuoy,
    SpriteId::UnitBuoySwim,
];
const PLANE_IDS: [SpriteId; 6] = [
    SpriteId::UnitIdle,
    SpriteId::PlaneCargo,
    SpriteId::PlaneCargoOpen,
    SpriteId::PlaneJet,
    SpriteId::PlaneBomber,
    SpriteId::PlaneBomberOpen,
];
const LOOK_SPRITES: [SpriteId; 11] = [
    SpriteId::CrateWeapon,
    SpriteId::CrateHealth,
    SpriteId::Parachute,
    SpriteId::PlaneCargo,
    SpriteId::PlaneCargoOpen,
    SpriteId::PlaneJet,
    SpriteId::UnitIdle,
    SpriteId::UnitBuoy,
    SpriteId::CloudMedium,
    SpriteId::SkyGull,
    SpriteId::SkyBoat,
];
const SKIN_SCALE: u32 = 6;
const FONT_SCALE: u32 = 3;
const FONT_COLUMNS: usize = 16;
const FONT_GAP: u32 = 6;
const FONT_INK: Rgba = Rgba::hex(0xfffaf0);
const GLYPH_BODY: Rgba = Rgba::hex(0x425468);
const GLYPH_DESCENT: Rgba = Rgba::hex(0x2a3a66);
const ICON_SCALE: u32 = 4;
const ICON_COLUMNS: usize = 10;
const ICON_GAP: u32 = 8;
const ICON_LABEL_GAP: u32 = 3;
const FONT_SAMPLES: [&str; 4] = [
    "SAND FIGHT",
    "Portez ce vieux whisky au juge blond qui fume !",
    "Équipe Zoé : à l'assaut, ça déménage ! 0123456789",
    "ÀÂÄÇÉÈÊËÎÏÔÖÙÛÜ àâäçéèêëîïôöùûü",
];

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

fn sprite_cell(sprite: &RgbaImage, cell_size: (u32, u32), scale: u32) -> RgbaImage {
    let (cell_width, cell_height) = cell_size;
    let scaled = sprite.scaled(scale);
    let mut cell = RgbaImage::filled(cell_width, cell_height, SPRITE_BACKDROP);
    let x = (cell_width - scaled.width) / 2;
    let y = (cell_height - scaled.height) / 2;
    cell.blit(&scaled, x as i32, y as i32);
    cell
}

fn sprite_row(
    catalog: &Catalog,
    ids: &[SpriteId],
    team: Team,
    cell_size: (u32, u32),
    scale: u32,
) -> RgbaImage {
    let cells: Vec<RgbaImage> = ids
        .iter()
        .flat_map(|&id| {
            (0..catalog.sprite(id).frames.len())
                .map(move |frame| sprite_cell(&catalog.render(id, frame, team), cell_size, scale))
        })
        .collect();
    compose_grid(&cells, cells.len(), SPRITE_GAP, SHEET_BACKGROUND)
}

fn sprite_category(id: SpriteId) -> &'static str {
    id.name().split('_').next().unwrap_or_default()
}

fn sprite_sheet() -> RgbaImage {
    let catalog = Catalog::load();
    let cell_size = SpriteId::ALL
        .into_iter()
        .fold((0, 0), |(width, height), id| {
            let sprite = catalog.sprite(id);
            (
                width.max(sprite.width * SPRITE_SCALE),
                height.max(sprite.height * SPRITE_SCALE),
            )
        });
    let (team_ids, other_ids): (Vec<SpriteId>, Vec<SpriteId>) = SpriteId::ALL
        .into_iter()
        .partition(|&id| catalog.sprite(id).uses_team());
    let mut rows: Vec<RgbaImage> = Team::ALL
        .into_iter()
        .map(|team| sprite_row(&catalog, &team_ids, team, cell_size, SPRITE_SCALE))
        .collect();
    rows.extend(
        other_ids
            .chunk_by(|a, b| sprite_category(*a) == sprite_category(*b))
            .map(|group| sprite_row(&catalog, group, Team::Red, cell_size, SPRITE_SCALE)),
    );
    rows.extend(reference_rows(&catalog));
    compose_grid(&rows, 1, 0, SHEET_BACKGROUND)
}

fn reference_rows(catalog: &Catalog) -> Vec<RgbaImage> {
    let cell_size_for = |ids: &[SpriteId]| {
        ids.iter().fold((0, 0), |(width, height), &id| {
            let sprite = catalog.sprite(id);
            (
                width.max(sprite.width * REFERENCE_SCALE),
                height.max(sprite.height * REFERENCE_SCALE),
            )
        })
    };
    let buoy_size = cell_size_for(&BUOY_IDS);
    let plane_size = cell_size_for(&PLANE_IDS);
    let mut rows: Vec<RgbaImage> = Team::ALL
        .into_iter()
        .map(|team| sprite_row(catalog, &BUOY_IDS, team, buoy_size, REFERENCE_SCALE))
        .collect();
    rows.push(sprite_row(
        catalog,
        &PLANE_IDS,
        Team::Red,
        plane_size,
        REFERENCE_SCALE,
    ));
    rows
}

fn sprite_named(name: &str) -> Option<SpriteId> {
    SpriteId::ALL.into_iter().find(|id| id.name() == name)
}

fn weapons_sheet() -> RgbaImage {
    let catalog = Catalog::load();
    let cell_size = (28 * REFERENCE_SCALE, 24 * REFERENCE_SCALE);
    let mut rows: Vec<RgbaImage> = SpriteId::ALL
        .into_iter()
        .filter_map(|card| {
            let weapon = card.name().strip_prefix("card_")?;
            let carried = if weapon == "airstrike" {
                "radio"
            } else {
                weapon
            };
            let ids: Vec<SpriteId> = [
                Some(card),
                sprite_named(&format!("weapon_{carried}")),
                sprite_named(&format!("held_{weapon}")),
            ]
            .into_iter()
            .flatten()
            .collect();
            Some(sprite_row(
                &catalog,
                &ids,
                Team::Red,
                cell_size,
                REFERENCE_SCALE,
            ))
        })
        .collect();
    let projectiles: Vec<SpriteId> = SpriteId::ALL
        .into_iter()
        .filter(|&id| sprite_category(id) == "proj")
        .collect();
    rows.push(sprite_row(
        &catalog,
        &projectiles,
        Team::Red,
        cell_size,
        REFERENCE_SCALE,
    ));
    compose_grid(&rows, 1, SPRITE_GAP, SHEET_BACKGROUND)
}

fn looks_sheet() -> RgbaImage {
    let catalog = Catalog::load();
    let cell_size = LOOK_SPRITES.iter().fold((0, 0), |(width, height), &id| {
        let sprite = catalog.sprite(id);
        (
            width.max(sprite.width * LOOK_SCALE),
            height.max(sprite.height * LOOK_SCALE),
        )
    });
    let rows: Vec<RgbaImage> = Look::ALL
        .into_iter()
        .map(|look| {
            let cells: Vec<RgbaImage> = LOOK_SPRITES
                .iter()
                .map(|&id| {
                    let image = styled(&catalog, id, 0, Team::Red, look).scaled(LOOK_SCALE);
                    let mut cell = RgbaImage::filled(cell_size.0, cell_size.1, SPRITE_BACKDROP);
                    let x = (cell_size.0 - image.width) / 2;
                    let y = (cell_size.1 - image.height) / 2;
                    cell.blit(&image, x as i32, y as i32);
                    cell
                })
                .collect();
            compose_grid(&cells, cells.len(), SPRITE_GAP, SHEET_BACKGROUND)
        })
        .collect();
    compose_grid(&rows, 1, SPRITE_GAP, SHEET_BACKGROUND)
}

fn skins_sheet() -> RgbaImage {
    let catalog = Catalog::load();
    let idle = catalog.sprite(SpriteId::UnitIdle);
    let cell_size = (
        idle.width * SKIN_SCALE,
        (idle.height + HEAD_ROOM) * SKIN_SCALE,
    );
    let rows: Vec<RgbaImage> = Headgear::ALL
        .into_iter()
        .map(|headgear| {
            let cells: Vec<RgbaImage> = [None, Some(Look::Hiver)]
                .into_iter()
                .flat_map(|look| Outfit::ALL.into_iter().map(move |outfit| (look, outfit)))
                .map(|(look, outfit)| {
                    let skin = Skin {
                        color: Team::Blue,
                        headgear,
                        visor: Visor::Lunettes,
                        outfit,
                        canopy: Canopy::Classique,
                    };
                    let image =
                        compose(&catalog, SpriteId::UnitIdle, 0, &skin, look).scaled(SKIN_SCALE);
                    let mut cell = RgbaImage::filled(cell_size.0, cell_size.1, SPRITE_BACKDROP);
                    cell.blit(&image, 0, 0);
                    cell
                })
                .collect();
            compose_grid(&cells, cells.len(), SPRITE_GAP, SHEET_BACKGROUND)
        })
        .collect();
    compose_grid(&rows, 1, SPRITE_GAP, SHEET_BACKGROUND)
}

fn glyph_cell(font: &Font, ch: char) -> RgbaImage {
    let glyph = font.glyph(ch);
    let mut cell = RgbaImage::filled(glyph.width, font.height(), GLYPH_BODY);
    let descent = RgbaImage::filled(glyph.width, font.height() - font.baseline(), GLYPH_DESCENT);
    cell.blit(&descent, 0, font.baseline() as i32);
    cell.blit(&glyph.to_image(FONT_INK), 0, 0);
    cell.scaled(FONT_SCALE)
}

fn font_sheet() -> RgbaImage {
    let font = Font::load();
    let cells: Vec<RgbaImage> = FONT_CHARS.chars().map(|ch| glyph_cell(&font, ch)).collect();
    let glyphs = compose_grid(&cells, FONT_COLUMNS, FONT_GAP, SHEET_BACKGROUND);
    let samples = font
        .render(&FONT_SAMPLES.join("\n"), FONT_INK)
        .scaled(FONT_SCALE);
    let width = glyphs.width.max(samples.width + 2 * FONT_GAP);
    let height = glyphs.height + samples.height + FONT_GAP;
    let mut sheet = RgbaImage::filled(width, height, SHEET_BACKGROUND);
    sheet.blit(&glyphs, 0, 0);
    sheet.blit(&samples, FONT_GAP as i32, glyphs.height as i32);
    sheet
}

fn icon_cell(icons: &IconSet, font: &Font, icon: Icon) -> RgbaImage {
    let mut picture = RgbaImage::filled(icons.size(), icons.size(), GLYPH_BODY);
    picture.blit(&icons.render(icon, FONT_INK), 0, 0);
    let picture = picture.scaled(ICON_SCALE);
    let label = font.render(icon.lucide_name(), FONT_INK);
    let width = picture.width.max(label.width);
    let height = picture.height + ICON_LABEL_GAP + label.height;
    let mut cell = RgbaImage::filled(width, height, SHEET_BACKGROUND);
    cell.blit(&picture, 0, 0);
    cell.blit(&label, 0, (picture.height + ICON_LABEL_GAP) as i32);
    cell
}

fn icon_sheet() -> RgbaImage {
    let icons = IconSet::load();
    let font = Font::load();
    let cells: Vec<RgbaImage> = Icon::ALL
        .into_iter()
        .map(|icon| icon_cell(&icons, &font, icon))
        .collect();
    compose_grid(&cells, ICON_COLUMNS, ICON_GAP, SHEET_BACKGROUND)
}

fn main() -> Result<(), Box<dyn Error>> {
    let out_dir = std::env::args()
        .nth(1)
        .ok_or("usage : contact_sheet <dossier_de_sortie>")?;
    let out_dir = Path::new(&out_dir);
    fs::create_dir_all(out_dir)?;
    write_png(&out_dir.join("palette.png"), &palette_sheet())?;
    write_png(&out_dir.join("sprites.png"), &sprite_sheet())?;
    write_png(&out_dir.join("looks.png"), &looks_sheet())?;
    write_png(&out_dir.join("weapons.png"), &weapons_sheet())?;
    write_png(&out_dir.join("skins.png"), &skins_sheet())?;
    write_png(&out_dir.join("font.png"), &font_sheet())?;
    write_png(&out_dir.join("icons.png"), &icon_sheet())?;
    Ok(())
}
