use std::collections::HashSet;
use std::fs;

use sf_assets::look::{Look, styled, styled_with};
use sf_assets::{
    Catalog, PALETTE, Pixel, Rgba, SheetWriteError, SpriteId, Team, palette_color, palette_key,
    parse_sprites, source_dir, sprite_files, write_sprites,
};

#[test]
fn palette_key_inverts_palette_color() {
    for (key, color) in PALETTE {
        assert_eq!(palette_color(key), Some(color));
        assert_eq!(palette_key(color), Some(key));
    }
    assert_eq!(palette_key(Rgba::hex(0x123456)), None);
}

#[test]
fn write_sprites_round_trips_every_sprite_file() {
    for file in sprite_files() {
        let text = write_sprites(&file.sprites).unwrap();
        let on_disk = fs::read_to_string(source_dir().join(file.path)).unwrap();
        assert_eq!(text, on_disk, "{}", file.path);
        assert_eq!(parse_sprites(&text).unwrap(), file.sprites, "{}", file.path);
    }
}

#[test]
fn write_sprites_rejects_a_color_outside_the_palette() {
    let mut sprites = parse_sprites("sprite dot 2 1 1\n.1\n").unwrap();
    sprites[0].frames[0][1] = Pixel::Color(Rgba::hex(0x123456));
    assert_eq!(
        write_sprites(&sprites),
        Err(SheetWriteError::UnknownColor {
            sprite: "dot".to_string(),
            frame: 0,
            x: 1,
            y: 0
        })
    );
}

#[test]
fn sprite_files_cover_every_sprite_id() {
    let names: HashSet<String> = sprite_files()
        .into_iter()
        .flat_map(|file| file.sprites)
        .map(|sprite| sprite.name)
        .collect();
    for id in SpriteId::ALL {
        assert!(names.contains(id.name()), "{}", id.name());
    }
}

#[test]
fn sprite_files_list_every_sheet_on_disk() {
    let listed: HashSet<String> = sprite_files()
        .into_iter()
        .map(|file| file.path.to_string())
        .collect();
    let directory = source_dir().join("data/sprites");
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|extension| extension == "sfs") {
            let name = path.file_name().unwrap().to_str().unwrap();
            assert!(listed.contains(&format!("data/sprites/{name}")), "{name}");
        }
    }
}

#[test]
fn catalog_from_files_matches_load() {
    let from_files = Catalog::from_files(&sprite_files());
    let loaded = Catalog::load();
    for id in SpriteId::ALL {
        assert_eq!(from_files.sprite(id), loaded.sprite(id), "{}", id.name());
    }
}

#[test]
fn styled_with_the_shipped_layers_matches_styled() {
    let files = sprite_files();
    let catalog = Catalog::from_files(&files);
    let layers = &files
        .iter()
        .find(|file| file.path == "data/sprites/looks.sfs")
        .unwrap()
        .sprites;
    for look in Look::ALL {
        for id in SpriteId::ALL {
            let sprite = catalog.sprite(id);
            for frame in 0..sprite.frames.len() {
                assert_eq!(
                    styled_with(&catalog, layers, id, frame, Team::Blue, look),
                    styled(&catalog, id, frame, Team::Blue, look),
                    "{} {frame}",
                    id.name()
                );
            }
        }
    }
}

#[test]
fn write_sprites_keeps_timing_lines_and_adds_none() {
    let text = "sprite a 1 1 2\ntiming 4 12\nk\n.\n\nsprite b 1 1 1\nk\n";
    let sprites = parse_sprites(text).unwrap();
    assert_eq!(write_sprites(&sprites).unwrap(), text);
}

#[test]
fn the_catalog_gives_the_timing_of_each_sprite() {
    let mut files = sprite_files();
    let catalog = Catalog::from_files(&files);
    for id in SpriteId::ALL {
        assert!(catalog.timing(id).is_empty(), "{}", id.name());
    }
    let walk = files
        .iter_mut()
        .flat_map(|file| file.sprites.iter_mut())
        .find(|sprite| sprite.name == SpriteId::UnitWalk.name())
        .unwrap();
    walk.timing = vec![5; walk.frames.len()];
    let timing = walk.timing.clone();
    assert_eq!(
        Catalog::from_files(&files).timing(SpriteId::UnitWalk),
        timing
    );
}
