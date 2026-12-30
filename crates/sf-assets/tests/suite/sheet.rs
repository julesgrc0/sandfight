use proptest::prelude::*;
use sf_assets::{
    Mask, PALETTE, Pixel, Rgba, RgbaImage, SheetError, SheetErrorKind, Team, compose_grid,
    palette_color, parse_font, parse_icons, parse_sprites,
};

#[test]
fn parse_minimal_sprite() {
    let sprites = parse_sprites("sprite dot 2 2 1\nk.\n.k\n").unwrap();
    let k = Pixel::Color(palette_color('k').unwrap());
    assert_eq!(
        sprites[0].frames,
        vec![vec![k, Pixel::Clear, Pixel::Clear, k]]
    );
}

#[test]
fn team_placeholders_render_team_colors() {
    let sprite = &parse_sprites("sprite t 3 1 1\n123\n").unwrap()[0];
    let image = sprite.render(0, Team::Blue);
    let c = Team::Blue.colors();
    assert_eq!(
        [image.get(0, 0), image.get(1, 0), image.get(2, 0)],
        [c.light, c.base, c.dark]
    );
    assert!(sprite.uses_team());
}

#[test]
fn malformed_sheets_report_line() {
    let cases = [
        (
            "sprite a 2 1 1\nk",
            2,
            SheetErrorKind::RowWidth {
                expected: 2,
                found: 1,
            },
        ),
        ("sprite a 1 2 1\nk\n", 1, SheetErrorKind::MissingRows),
        ("sprite a 1 1 1\n@", 2, SheetErrorKind::UnknownKey('@')),
        (
            "sprite a 1 1 1\nk\n\nsprite a 1 1 1\nk",
            4,
            SheetErrorKind::Duplicate("a".into()),
        ),
        (
            "sprit a 1 1 1",
            1,
            SheetErrorKind::BadHeader("sprit a 1 1 1".into()),
        ),
        (
            "sprite a 0 1 1",
            1,
            SheetErrorKind::BadHeader("sprite a 0 1 1".into()),
        ),
    ];
    for (text, line, kind) in cases {
        assert_eq!(parse_sprites(text), Err(SheetError { line, kind }));
    }
}

#[test]
fn crlf_and_trailing_spaces_are_accepted() {
    let sprites = parse_sprites("sprite a 1 1 1  \r\nk  \r\n").unwrap();
    assert_eq!(sprites.len(), 1);
    assert_eq!(sprites[0].name, "a");
}

#[test]
fn multi_frame_sprite() {
    let sprite = &parse_sprites("sprite a 2 1 2\nk.\n.k\n").unwrap()[0];
    let k = Pixel::Color(palette_color('k').unwrap());
    assert_eq!(
        sprite.frames,
        vec![vec![k, Pixel::Clear], vec![Pixel::Clear, k]]
    );
    assert_eq!(sprite.render(2, Team::Red), sprite.render(0, Team::Red));
    assert_eq!(sprite.render(1, Team::Red).get(0, 0), Rgba::TRANSPARENT);
    assert!(!sprite.uses_team());
}

#[test]
fn font_and_icons_parse() {
    let font = parse_font("font 2 1\nglyph space 2\n..\n..\n\nglyph A 3\n.#.\n###\n").unwrap();
    assert_eq!((font.height, font.baseline), (2, 1));
    assert_eq!(font.glyphs.len(), 2);
    assert_eq!(font.glyphs[0].0, ' ');
    assert_eq!(font.glyphs[0].1.ink_count(), 0);
    assert_eq!(font.glyphs[1].0, 'A');
    assert_eq!(font.glyphs[1].1.ink_count(), 4);
    assert!(font.glyphs[1].1.get(1, 0));

    let icons = parse_icons("icons 2\nicon arrow-up\n#.\n.#\n").unwrap();
    assert_eq!(icons.size, 2);
    assert_eq!(icons.icons[0].0, "arrow-up");
    assert_eq!(icons.icons[0].1.ink_count(), 2);

    let missing_font = SheetError {
        line: 1,
        kind: SheetErrorKind::BadHeader("glyph A 1".into()),
    };
    assert_eq!(parse_font("glyph A 1\n#\n"), Err(missing_font));
    let missing_icons = SheetError {
        line: 1,
        kind: SheetErrorKind::BadHeader("icon a".into()),
    };
    assert_eq!(parse_icons("icon a\n"), Err(missing_icons));
    assert_eq!(parse_font("").unwrap_err().line, 1);
}

#[test]
fn image_operations() {
    let red = Rgba::opaque(255, 0, 0);
    let blue = Rgba::opaque(0, 0, 255);
    let mut canvas = RgbaImage::filled(3, 3, blue);
    let mut stamp = RgbaImage::new(2, 2);
    stamp.set(0, 0, red);
    stamp.set(1, 1, red);
    canvas.blit(&stamp, -1, -1);
    assert_eq!(canvas.get(0, 0), red);
    assert_eq!(canvas.get(1, 0), blue);
    assert_eq!(canvas.get(2, 2), blue);
    canvas.blit(&stamp, 2, 2);
    assert_eq!(canvas.get(2, 2), red);

    let doubled = stamp.scaled(2);
    assert_eq!((doubled.width, doubled.height), (4, 4));
    assert_eq!(doubled.get(1, 1), red);
    assert_eq!(doubled.get(2, 2), red);
    assert_eq!(doubled.get(2, 0), Rgba::TRANSPARENT);

    let mirrored = stamp.mirrored();
    assert_eq!(mirrored.get(1, 0), red);
    assert_eq!(mirrored.get(0, 1), red);
    assert_eq!(mirrored.get(0, 0), Rgba::TRANSPARENT);

    let mask = Mask {
        width: 2,
        height: 1,
        bits: vec![true, false],
    };
    let image = mask.to_image(red);
    assert_eq!(image.get(0, 0), red);
    assert_eq!(image.get(1, 0), Rgba::TRANSPARENT);
}

#[test]
fn palette_rules() {
    assert_eq!(PALETTE.len(), 34);
    for (index, (key, color)) in PALETTE.iter().enumerate() {
        assert!(key.is_ascii_alphabetic(), "{key}");
        assert_eq!(color.a, 255);
        for (other_key, other_color) in &PALETTE[index + 1..] {
            assert_ne!(key, other_key);
            assert_ne!(color, other_color);
        }
    }
    assert!(palette_color('k').unwrap().luma() < 40);
    assert!(palette_color('w').unwrap().luma() > 220);
    for key in ['.', '#', '@', '1', '2', '3'] {
        assert_eq!(palette_color(key), None);
    }
}

#[test]
fn team_rules() {
    let names = [
        "Rouge", "Bleu", "Vert", "Jaune", "Violet", "Cyan", "Orange", "Rose",
    ];
    let mut colors = Vec::new();
    for (index, team) in Team::ALL.iter().enumerate() {
        assert_eq!(team.index(), index);
        assert_eq!(Team::from_index(index), Some(*team));
        assert_eq!(team.name(), names[index]);
        let c = team.colors();
        assert!(c.light.luma() > c.base.luma() && c.base.luma() > c.dark.luma());
        colors.extend([c.light, c.base, c.dark]);
    }
    assert_eq!(Team::from_index(8), None);
    for (index, color) in colors.iter().enumerate() {
        assert!(!colors[index + 1..].contains(color));
    }
}

fn parse_everything(text: &str) {
    let _ = parse_sprites(text);
    let _ = parse_font(text);
    let _ = parse_icons(text);
}

proptest! {
    #[test]
    fn parser_never_panics(text in "\\PC{0,300}") {
        parse_everything(&text);
    }

    #[test]
    fn parser_never_panics_on_near_valid_text(
        rows in proptest::collection::vec("[.k123#@ \\r]{0,5}", 0..6),
        header in prop::sample::select(vec![
            "sprite a 3 2 1",
            "sprite a 3 1 2",
            "font 2 1\nglyph A 3",
            "icons 2\nicon a",
        ]),
    ) {
        parse_everything(&format!("{header}\n{}", rows.join("\n")));
    }
}

#[test]
fn grid_layout() {
    let red = Rgba::opaque(255, 0, 0);
    let green = Rgba::opaque(0, 255, 0);
    let blue = Rgba::opaque(0, 0, 255);
    let background = Rgba::opaque(10, 10, 10);
    let items = [
        RgbaImage::filled(2, 2, red),
        RgbaImage::filled(2, 2, green),
        RgbaImage::filled(3, 1, blue),
    ];
    let grid = compose_grid(&items, 2, 1, background);
    assert_eq!((grid.width, grid.height), (9, 7));
    assert_eq!(grid.get(1, 1), red);
    assert_eq!(grid.get(5, 1), green);
    assert_eq!(grid.get(1, 4), blue);
    assert_eq!(grid.get(0, 0), background);
    assert_eq!(grid.get(8, 6), background);

    let empty = compose_grid(&[], 3, 4, background);
    assert_eq!((empty.width, empty.height), (1, 1));
    assert_eq!(empty.get(0, 0), background);

    let single_column = compose_grid(&items[..2], 0, 1, background);
    assert_eq!((single_column.width, single_column.height), (4, 7));
}

#[test]
fn a_timing_line_gives_each_frame_its_duration() {
    let sprites = parse_sprites("sprite a 1 1 3\ntiming 8 1 120\nk\nk\nk\n").unwrap();
    assert_eq!(sprites[0].timing, [8, 1, 120]);
    assert_eq!(sprites[0].frames.len(), 3);
    let plain = parse_sprites("sprite a 1 1 1\nk\n").unwrap();
    assert!(plain[0].timing.is_empty());
}

#[test]
fn a_bad_timing_line_is_reported_with_its_line() {
    let cases = [
        (
            "sprite a 1 1 2\ntiming 8\nk\nk\n",
            2,
            SheetErrorKind::TimingCount {
                expected: 2,
                found: 1,
            },
        ),
        (
            "sprite a 1 1 1\ntiming 8 8\nk\n",
            2,
            SheetErrorKind::TimingCount {
                expected: 1,
                found: 2,
            },
        ),
        (
            "\nsprite a 1 1 1\ntiming 0\nk\n",
            3,
            SheetErrorKind::TimingValue("0".into()),
        ),
        (
            "sprite a 1 1 1\ntiming 121\nk\n",
            2,
            SheetErrorKind::TimingValue("121".into()),
        ),
        (
            "sprite a 1 1 1\ntiming +8\nk\n",
            2,
            SheetErrorKind::TimingValue("+8".into()),
        ),
    ];
    for (text, line, kind) in cases {
        assert_eq!(
            parse_sprites(text),
            Err(SheetError { line, kind }),
            "{text:?}"
        );
    }
}
