use crate::dev::sprite_editor::SpriteEditor;
use crate::sprites::{timed_frame, usual_ticks};
use crate::vehicle_view::{
    HELICOPTER_BODY_AT, HELICOPTER_ROTOR_AT, HELICOPTER_TAIL_AT, TANK_BARREL_MOUNT, TANK_BODY_AT,
    TANK_TURRET_AT,
};
use sf_assets::{RgbaImage, SheetSprite, Team};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Piece {
    name: &'static str,
    at: (i32, i32),
    centred_on_height: bool,
}

const fn piece(name: &'static str, at: (i32, i32)) -> Piece {
    Piece {
        name,
        at,
        centred_on_height: false,
    }
}

const TANK: [Piece; 3] = [
    Piece {
        name: "tank_barrel",
        at: TANK_BARREL_MOUNT,
        centred_on_height: true,
    },
    piece("tank_body", TANK_BODY_AT),
    piece("tank_turret", TANK_TURRET_AT),
];

const HELICOPTER: [Piece; 3] = [
    piece("helicopter_body", HELICOPTER_BODY_AT),
    piece("helicopter_tail", HELICOPTER_TAIL_AT),
    piece("helicopter_rotor", HELICOPTER_ROTOR_AT),
];

fn vehicle_of(name: &str) -> Option<&'static [Piece]> {
    [&TANK[..], &HELICOPTER[..]]
        .into_iter()
        .find(|pieces| pieces.iter().any(|piece| piece.name == name))
}

fn named<'a>(editor: &'a SpriteEditor, name: &str) -> Option<&'a SheetSprite> {
    editor
        .files()
        .iter()
        .flat_map(|file| file.sprites.iter())
        .find(|sprite| sprite.name == name)
}

pub(super) fn assembled(
    editor: &SpriteEditor,
    frame: usize,
    ticks: u64,
    team: Team,
) -> Option<RgbaImage> {
    let edited = &editor.sprite().name;
    let parts: Vec<((i32, i32), RgbaImage)> = vehicle_of(edited)?
        .iter()
        .filter_map(|piece| {
            let sprite = named(editor, piece.name)?;
            let shown = if piece.name == edited {
                frame
            } else {
                let usual = usual_ticks(piece.name);
                timed_frame(ticks, &sprite.timing, sprite.frames.len(), usual)
            };
            let drop = if piece.centred_on_height {
                sprite.height as i32 / 2
            } else {
                0
            };
            Some(((piece.at.0, piece.at.1 - drop), sprite.render(shown, team)))
        })
        .collect();
    Some(composed(&parts))
}

fn composed(parts: &[((i32, i32), RgbaImage)]) -> RgbaImage {
    let left = parts.iter().map(|(at, _)| at.0).min().unwrap_or(0);
    let top = parts.iter().map(|(at, _)| at.1).min().unwrap_or(0);
    let right = parts
        .iter()
        .map(|(at, image)| at.0 + image.width as i32)
        .max()
        .unwrap_or(left);
    let bottom = parts
        .iter()
        .map(|(at, image)| at.1 + image.height as i32)
        .max()
        .unwrap_or(top);
    let mut whole = RgbaImage::new((right - left) as u32, (bottom - top) as u32);
    for (at, image) in parts {
        for y in 0..image.height {
            for x in 0..image.width {
                let pixel = image.get(x, y);
                if pixel.a > 0 {
                    whole.set((at.0 - left) as u32 + x, (at.1 - top) as u32 + y, pixel);
                }
            }
        }
    }
    whole
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_assets::{Rgba, SpriteFile, parse_sprites};

    fn editor(text: &str) -> SpriteEditor {
        SpriteEditor::new(vec![SpriteFile {
            path: "data/sprites/test.sfs",
            sprites: parse_sprites(text).unwrap(),
        }])
    }

    fn open(name: &str) -> SpriteEditor {
        let mut editor = SpriteEditor::new(sf_assets::sprite_files());
        let found = editor
            .files()
            .iter()
            .enumerate()
            .find_map(|(file, content)| {
                let sprite = content
                    .sprites
                    .iter()
                    .position(|sprite| sprite.name == name)?;
                Some((file, sprite))
            })
            .unwrap();
        editor.open(found.0, found.1);
        editor
    }

    #[test]
    fn every_vehicle_part_shows_the_whole_vehicle() {
        for pieces in [TANK, HELICOPTER] {
            let whole: Vec<RgbaImage> = pieces
                .iter()
                .map(|piece| assembled(&open(piece.name), 0, 0, Team::ALL[0]).unwrap())
                .collect();
            assert!(whole.iter().all(|image| image == &whole[0]));
            for piece in pieces {
                let alone = open(piece.name);
                assert!(whole[0].width >= alone.sprite().width);
                assert!(whole[0].height >= alone.sprite().height);
            }
        }
        assert!(assembled(&open("unit_idle"), 0, 0, Team::ALL[0]).is_none());
    }

    #[test]
    fn the_edited_piece_sits_at_its_place_with_its_shown_frame() {
        let mut editor =
            editor("sprite helicopter_body 1 1 1\nk\nsprite helicopter_rotor 2 1 2\nw.\n.w\n");
        editor.open(0, 1);
        let ink = |key| sf_assets::palette_color(key).unwrap();
        let clear = Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 0,
        };
        let first = assembled(&editor, 0, 0, Team::ALL[0]).unwrap();
        assert_eq!((first.width, first.height), (2, 3));
        assert_eq!((first.get(0, 0), first.get(1, 0)), (ink('w'), clear));
        assert_eq!(first.get(0, 2), ink('k'));
        let second = assembled(&editor, 1, 0, Team::ALL[0]).unwrap();
        assert_eq!(second.get(1, 0), ink('w'));
    }
}
