use std::sync::OnceLock;

use crate::catalog::{Catalog, SpriteId};
use crate::image::{Rgba, RgbaImage};
use crate::palette::{Team, palette_color};
use crate::sheet::{Pixel, SheetSprite, parse_sprites};

const LAYERS_TEXT: &str = include_str!("../data/sprites/looks.sfs");
const SCARF_ROW_OFFSET: u32 = 4;
const SCARF_MIN_PIXELS: usize = 3;
const SCARF_COLUMNS: std::ops::RangeInclusive<u32> = 1..=6;
const HELMET_COLUMNS: std::ops::RangeInclusive<u32> = 2..=5;
const OUTLINE_KEY: char = 'k';
const SNOW_KEY: char = 'w';
const SNOW_SHADE_KEY: char = 'm';
const SNOW_SPRITES: [SpriteId; 5] = [
    SpriteId::CrateWeapon,
    SpriteId::CrateHealth,
    SpriteId::Parachute,
    SpriteId::PlaneCargo,
    SpriteId::PlaneJet,
];

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Look {
    Printemps,
    Ete,
    Automne,
    Hiver,
    Noel,
    NouvelAn,
    Halloween,
    Paques,
    FeteNationale,
    SaintValentin,
}

impl Look {
    pub const ALL: [Look; 10] = [
        Look::Printemps,
        Look::Ete,
        Look::Automne,
        Look::Hiver,
        Look::Noel,
        Look::NouvelAn,
        Look::Halloween,
        Look::Paques,
        Look::FeteNationale,
        Look::SaintValentin,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Look::Printemps => "printemps",
            Look::Ete => "ete",
            Look::Automne => "automne",
            Look::Hiver => "hiver",
            Look::Noel => "noel",
            Look::NouvelAn => "nouvel-an",
            Look::Halloween => "halloween",
            Look::Paques => "paques",
            Look::FeteNationale => "fete-nationale",
            Look::SaintValentin => "saint-valentin",
        }
    }

    fn has_snow_cap(self) -> bool {
        matches!(self, Look::Hiver | Look::Noel | Look::NouvelAn)
    }

    fn scarf(self) -> Option<(char, char)> {
        match self {
            Look::Hiver => Some(('x', 'w')),
            Look::Noel => Some(('l', 'w')),
            Look::NouvelAn => Some(('y', 'z')),
            _ => None,
        }
    }
}

fn recolors(look: Look, id: SpriteId) -> &'static [(char, char)] {
    match (id, look) {
        (SpriteId::CrateWeapon, Look::Ete) => &[('e', 'd'), ('p', 'e'), ('q', 'p')],
        (SpriteId::CrateWeapon, Look::Noel) => &[('e', 'l'), ('p', 'r'), ('q', 't')],
        (SpriteId::CrateWeapon, Look::Halloween) => &[('e', 'z'), ('p', 'z'), ('q', 'r')],
        (SpriteId::CrateWeapon, Look::Paques) => &[('e', 'B'), ('p', 'C'), ('q', 'D')],
        (SpriteId::CrateWeapon, Look::SaintValentin) => &[('e', 'c'), ('p', 'c'), ('q', 'r')],
        (SpriteId::PlaneCargo, Look::Printemps) => &[('d', 'B'), ('e', 'G'), ('f', 'H')],
        (SpriteId::PlaneCargo, Look::Automne) => &[('d', 'c'), ('e', 'r'), ('f', 't')],
        (SpriteId::PlaneCargo, Look::Hiver) => &[('d', 'm'), ('e', 'n'), ('f', 'o')],
        (SpriteId::PlaneCargo, Look::Noel) => &[('d', 'l'), ('e', 'r'), ('f', 't'), ('m', 'y')],
        (SpriteId::PlaneCargo, Look::NouvelAn) => &[('d', 'n'), ('e', 'o'), ('f', 'N'), ('m', 'y')],
        (SpriteId::PlaneCargo, Look::Halloween) => {
            &[('d', 'i'), ('e', 'j'), ('f', 'k'), ('m', 'z')]
        }
        (SpriteId::PlaneCargo, Look::Paques) => &[('d', 'B'), ('e', 'u'), ('f', 'v')],
        (SpriteId::PlaneCargo, Look::SaintValentin) => &[('d', 'w'), ('e', 'l'), ('f', 't')],
        (SpriteId::PlaneCargo, Look::FeteNationale) => &[('d', 'w'), ('e', 'x'), ('f', 'N')],
        (SpriteId::PlaneJet, Look::Halloween) => &[('h', 'i'), ('i', 'j')],
        (SpriteId::Parachute, Look::Printemps) => &[('l', 'G'), ('t', 'H')],
        (SpriteId::Parachute, Look::Ete) => &[('w', 'y'), ('l', 'z'), ('t', 'r')],
        (SpriteId::Parachute, Look::Automne) => &[('w', 'c'), ('l', 'z'), ('t', 'r')],
        (SpriteId::Parachute, Look::Hiver) => &[('l', 'v'), ('t', 'x')],
        (SpriteId::Parachute, Look::NouvelAn) => &[('l', 'y'), ('t', 'z')],
        (SpriteId::Parachute, Look::Halloween) => &[('w', 'z'), ('l', 'j'), ('t', 'k')],
        (SpriteId::Parachute, Look::Paques) => &[('w', 'B'), ('l', 'u'), ('t', 'v')],
        (SpriteId::Parachute, Look::FeteNationale) => &[('l', 'x'), ('t', 'N')],
        (
            SpriteId::CloudSmall
            | SpriteId::CloudMedium
            | SpriteId::CloudLarge
            | SpriteId::CloudPuff,
            Look::Halloween,
        ) => &[('w', 'g'), ('m', 'h')],
        (
            SpriteId::CloudSmall
            | SpriteId::CloudMedium
            | SpriteId::CloudLarge
            | SpriteId::CloudPuff,
            Look::Automne,
        ) => &[('m', 'g')],
        (SpriteId::SkyBoat, Look::FeteNationale) => &[('r', 'x'), ('t', 'N')],
        _ => &[],
    }
}

fn layers() -> &'static [SheetSprite] {
    static LAYERS: OnceLock<Vec<SheetSprite>> = OnceLock::new();
    LAYERS.get_or_init(|| {
        parse_sprites(LAYERS_TEXT)
            .unwrap_or_else(|error| panic!("calques invalides dans looks.sfs : {error}"))
    })
}

fn layer_name(look: Look, id: SpriteId) -> String {
    format!("look_{}_{}", look.name().replace('-', "_"), id.name())
}

fn layer_in(layers: &[SheetSprite], look: Look, id: SpriteId) -> Option<&SheetSprite> {
    let name = layer_name(look, id);
    layers.iter().find(|layer| layer.name == name)
}

fn layer(look: Look, id: SpriteId) -> Option<&'static SheetSprite> {
    layer_in(layers(), look, id)
}

fn wears_scarf(id: SpriteId) -> bool {
    id.name().starts_with("unit_") && id != SpriteId::UnitGrave
}

pub(crate) fn key_color(key: char) -> Rgba {
    palette_color(key).unwrap_or_else(|| panic!("cle de palette inconnue : {key}"))
}

fn is_opaque(color: Rgba) -> bool {
    color.a > 0
}

pub fn head_top(sprite: &SheetSprite, frame: usize) -> Option<u32> {
    let outline = Pixel::Color(key_color(OUTLINE_KEY));
    let pixels = &sprite.frames[frame % sprite.frames.len()];
    (0..sprite.height).find(|&row| {
        HELMET_COLUMNS.clone().all(|column| {
            pixels
                .get((row * sprite.width + column) as usize)
                .is_some_and(|pixel| *pixel == outline)
        })
    })
}

pub(crate) fn recolor(image: &mut RgbaImage, pairs: &[(char, char)]) {
    if pairs.is_empty() {
        return;
    }
    let pairs: Vec<(Rgba, Rgba)> = pairs
        .iter()
        .map(|&(from, to)| (key_color(from), key_color(to)))
        .collect();
    for y in 0..image.height {
        for x in 0..image.width {
            let current = image.get(x, y);
            if let Some((_, to)) = pairs.iter().find(|(from, _)| *from == current) {
                image.set(x, y, *to);
            }
        }
    }
}

fn overlay(image: &mut RgbaImage, layer: &SheetSprite, frame: usize) {
    let pixels = &layer.frames[frame % layer.frames.len()];
    for (index, pixel) in pixels.iter().enumerate() {
        if let Pixel::Color(color) = pixel {
            image.set(
                index as u32 % layer.width,
                index as u32 / layer.width,
                *color,
            );
        }
    }
}

fn snow_cap(image: &mut RgbaImage) {
    let outline = key_color(OUTLINE_KEY);
    for x in 0..image.width {
        let mut opaque_rows = (0..image.height).filter(|&y| is_opaque(image.get(x, y)));
        let first = opaque_rows.next();
        let second = opaque_rows.next();
        if let Some(y) = first {
            image.set(x, y, key_color(SNOW_KEY));
        }
        if let Some(y) = second
            && x % 2 == 0
            && image.get(x, y) != outline
        {
            image.set(x, y, key_color(SNOW_SHADE_KEY));
        }
    }
}

fn scarf_row(image: &RgbaImage, head_top: u32) -> Option<u32> {
    let outline = key_color(OUTLINE_KEY);
    let width = image.width;
    (head_top + SCARF_ROW_OFFSET..image.height).find(|&row| {
        let outlines: Vec<u32> = (0..width)
            .filter(|&x| image.get(x, row) == outline)
            .collect();
        let interior_is_clear = match (outlines.first(), outlines.last()) {
            (Some(&first), Some(&last)) => outlines.iter().all(|&x| x <= first || x >= last),
            _ => true,
        };
        let covered = SCARF_COLUMNS
            .filter(|&x| x < width)
            .filter(|&x| is_opaque(image.get(x, row)) && image.get(x, row) != outline)
            .count();
        interior_is_clear && covered >= SCARF_MIN_PIXELS
    })
}

fn scarf(image: &mut RgbaImage, head_top: u32, (even, odd): (char, char)) {
    let Some(row) = scarf_row(image, head_top) else {
        return;
    };
    let outline = key_color(OUTLINE_KEY);
    let width = image.width;
    for x in SCARF_COLUMNS.filter(|&x| x < width) {
        let current = image.get(x, row);
        if is_opaque(current) && current != outline {
            image.set(x, row, key_color(if x % 2 == 0 { even } else { odd }));
        }
    }
}

pub fn styled(catalog: &Catalog, id: SpriteId, frame: usize, team: Team, look: Look) -> RgbaImage {
    styled_with(catalog, layers(), id, frame, team, look)
}

pub fn styled_with(
    catalog: &Catalog,
    layers: &[SheetSprite],
    id: SpriteId,
    frame: usize,
    team: Team,
    look: Look,
) -> RgbaImage {
    let mut image = catalog.render(id, frame, team);
    apply_look_with(&mut image, catalog, layers, id, frame, look);
    image
}

pub fn apply_look(
    image: &mut RgbaImage,
    catalog: &Catalog,
    id: SpriteId,
    frame: usize,
    look: Look,
) {
    apply_look_with(image, catalog, layers(), id, frame, look);
}

fn apply_look_with(
    image: &mut RgbaImage,
    catalog: &Catalog,
    layers: &[SheetSprite],
    id: SpriteId,
    frame: usize,
    look: Look,
) {
    recolor(image, recolors(look, id));
    if let Some(layer) = layer_in(layers, look, id) {
        overlay(image, layer, frame);
    }
    if look.has_snow_cap() && SNOW_SPRITES.contains(&id) {
        snow_cap(image);
    }
    if let Some(colors) = look.scarf().filter(|_| wears_scarf(id))
        && let Some(top) = head_top(catalog.sprite(id), frame)
    {
        scarf(image, top, colors);
    }
}

pub fn changed_sprites(look: Look) -> Vec<SpriteId> {
    SpriteId::ALL
        .into_iter()
        .filter(|&id| {
            !recolors(look, id).is_empty()
                || layer(look, id).is_some()
                || (look.has_snow_cap() && SNOW_SPRITES.contains(&id))
                || (look.scarf().is_some() && wears_scarf(id))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny(text: &str) -> SheetSprite {
        parse_sprites(text).unwrap().remove(0)
    }

    #[test]
    fn every_look_has_a_unique_name() {
        let mut names: Vec<&str> = Look::ALL.iter().map(|look| look.name()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), Look::ALL.len());
    }

    #[test]
    fn overlays_match_their_sprite_size() {
        let catalog = Catalog::load();
        let mut matched = 0;
        for look in Look::ALL {
            for id in SpriteId::ALL {
                if let Some(layer) = layer(look, id) {
                    let sprite = catalog.sprite(id);
                    assert_eq!((layer.width, layer.height), (sprite.width, sprite.height));
                    assert_eq!(layer.frames.len(), sprite.frames.len());
                    matched += 1;
                }
            }
        }
        assert_eq!(matched, layers().len());
    }

    #[test]
    fn recolors_use_known_palette_keys() {
        let catalog = Catalog::load();
        for look in Look::ALL {
            for id in SpriteId::ALL {
                let base = catalog.render(id, 0, Team::Red);
                for &(from, to) in recolors(look, id) {
                    assert!(palette_color(from).is_some() && palette_color(to).is_some());
                    let source = key_color(from);
                    assert!(
                        (0..base.height).any(|y| (0..base.width).any(|x| base.get(x, y) == source)),
                        "{} {} : {from} absent",
                        look.name(),
                        id.name()
                    );
                }
            }
        }
    }

    #[test]
    fn snow_cap_whitens_the_top_of_each_column() {
        let catalog = Catalog::load();
        let snow = key_color('w');
        for id in SNOW_SPRITES {
            let base = catalog.render(id, 0, Team::Red);
            let capped = styled(&catalog, id, 0, Team::Red, Look::Hiver);
            for x in 0..base.width {
                if let Some(y) = (0..base.height).find(|&y| is_opaque(base.get(x, y))) {
                    assert_eq!(capped.get(x, y), snow);
                }
            }
        }
        let crate_cap = styled(&catalog, SpriteId::CrateWeapon, 0, Team::Red, Look::Hiver);
        assert_eq!(crate_cap.get(2, 0), snow);
        assert_eq!(crate_cap.get(2, 1), key_color('m'));
        assert_eq!(crate_cap.get(3, 1), key_color('e'));
        assert_eq!(crate_cap.get(4, 1), key_color('m'));
    }

    #[test]
    fn the_scarf_sits_on_the_neck_below_the_eyes() {
        let catalog = Catalog::load();
        let base = catalog.render(SpriteId::UnitIdle, 0, Team::Red);
        let scarfed = styled(&catalog, SpriteId::UnitIdle, 0, Team::Red, Look::Hiver);
        let row = 6;
        assert_eq!(scarf_row(&base, 0), Some(row));
        assert_eq!(scarfed.get(1, row), key_color('w'));
        assert_eq!(scarfed.get(2, row), key_color('x'));
        assert_eq!(scarfed.get(0, row), base.get(0, row));
        assert_eq!(scarfed.get(7, row), base.get(7, row));
        for y in (0..base.height).filter(|&y| y != row) {
            for x in 0..base.width {
                assert_eq!(scarfed.get(x, y), base.get(x, y));
            }
        }
    }

    #[test]
    fn the_scarf_never_covers_the_eyes() {
        let catalog = Catalog::load();
        let outline = key_color('k');
        for id in SpriteId::ALL.into_iter().filter(|&id| wears_scarf(id)) {
            for frame in 0..catalog.sprite(id).frames.len() {
                let base = catalog.render(id, frame, Team::Red);
                for look in [Look::Hiver, Look::Noel, Look::NouvelAn] {
                    let scarfed = styled(&catalog, id, frame, Team::Red, look);
                    for y in 0..base.height {
                        for x in 0..base.width {
                            if base.get(x, y) == outline {
                                assert_eq!(scarfed.get(x, y), outline, "{} {frame}", id.name());
                            }
                        }
                    }
                    if let Some(top) = head_top(catalog.sprite(id), frame)
                        && let Some(row) = scarf_row(&base, top)
                    {
                        let outlines: Vec<u32> = (0..base.width)
                            .filter(|&x| base.get(x, row) == outline)
                            .collect();
                        if let (Some(&first), Some(&last)) = (outlines.first(), outlines.last()) {
                            assert!((first + 1..last).all(|x| base.get(x, row) != outline));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn scarf_is_skipped_without_head_top_or_below_the_sprite() {
        let mut image = RgbaImage::filled(8, 3, key_color('s'));
        let before = image.clone();
        scarf(&mut image, 4, ('x', 'w'));
        assert_eq!(image, before);
        let headless = tiny("sprite t 8 2 1\n........\n........\n");
        assert_eq!(head_top(&headless, 0), None);
    }

    #[test]
    fn head_top_finds_the_helmet_outline() {
        let catalog = Catalog::load();
        assert_eq!(head_top(catalog.sprite(SpriteId::UnitIdle), 0), Some(0));
        let lower = tiny("sprite t 8 3 1\n........\n.k.....k\n..kkkk..\n");
        assert_eq!(head_top(&lower, 0), Some(2));
    }

    #[test]
    fn styled_without_changes_equals_render() {
        let catalog = Catalog::load();
        for frame in 0..2 {
            assert_eq!(
                styled(&catalog, SpriteId::UnitIdle, frame, Team::Blue, Look::Ete),
                catalog.render(SpriteId::UnitIdle, frame, Team::Blue)
            );
        }
    }

    #[test]
    fn changed_sprites_lists_every_touched_sprite() {
        let winter = changed_sprites(Look::Hiver);
        for id in [
            SpriteId::CrateWeapon,
            SpriteId::CrateHealth,
            SpriteId::Parachute,
            SpriteId::PlaneCargo,
            SpriteId::PlaneJet,
            SpriteId::UnitIdle,
            SpriteId::UnitSwim,
        ] {
            assert!(winter.contains(&id), "{}", id.name());
        }
        assert!(!winter.contains(&SpriteId::UnitGrave));
        let summer = changed_sprites(Look::Ete);
        assert_eq!(summer, vec![SpriteId::CrateWeapon, SpriteId::Parachute]);
        assert_eq!(
            changed_sprites(Look::Printemps),
            vec![
                SpriteId::CrateWeapon,
                SpriteId::CrateHealth,
                SpriteId::Parachute,
                SpriteId::PlaneCargo
            ]
        );
        for look in Look::ALL {
            let catalog = Catalog::load();
            let changed = changed_sprites(look);
            for id in SpriteId::ALL {
                let same =
                    styled(&catalog, id, 0, Team::Red, look) == catalog.render(id, 0, Team::Red);
                assert!(
                    same || changed.contains(&id),
                    "{} {}",
                    look.name(),
                    id.name()
                );
            }
        }
    }
}
