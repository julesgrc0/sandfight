use std::collections::HashSet;

use sf_assets::{FONT_CHARS, Font, GlyphPlacement, Mask, Rgba, parse_font};

const FONT_FILE: &str = include_str!("../../data/font.sfs");
const CAPITALS_WITH_MARK: &str = "ÉÈÊËÀÂÄÙÛÜÎÏÔÖ";
const LOWERCASE_WITH_MARK: &str = "éèêëàâäùûüîïôö";
const UNKNOWN_CHARS: [&str; 4] = ["\u{20ac}", "\t", "\u{6f22}", "\u{1f600}"];

fn ink_rows(mask: &Mask) -> Vec<u32> {
    (0..mask.height)
        .filter(|&y| (0..mask.width).any(|x| mask.get(x, y)))
        .collect()
}

fn ink_span(mask: &Mask) -> (u32, u32) {
    let rows = ink_rows(mask);
    (rows[0], rows[rows.len() - 1])
}

#[test]
fn font_covers_required_chars() {
    let sheet = parse_font(FONT_FILE).unwrap();
    let required: HashSet<char> = FONT_CHARS.chars().collect();
    assert_eq!(required.len(), FONT_CHARS.chars().count());
    let drawn: HashSet<char> = sheet.glyphs.iter().map(|(ch, _)| *ch).collect();
    assert_eq!(drawn, required);
    assert_eq!(sheet.glyphs.len(), required.len());
    let font = Font::load();
    for (ch, mask) in &sheet.glyphs {
        assert_eq!(font.glyph(*ch), mask, "{ch}");
        assert_eq!(mask.ink_count() == 0, *ch == ' ', "{ch}");
    }
}

#[test]
fn metrics() {
    let font = Font::load();
    assert_eq!(font.height(), 11);
    assert_eq!(font.baseline(), 9);
    assert_eq!(font.line_height(), 12);
    assert_eq!(font.glyph(' ').width, 3);
    let w_a = font.glyph('A').width;
    let w_b = font.glyph('B').width;
    assert_eq!(font.advance('A'), w_a + 1);
    assert_eq!(font.measure(""), (0, 11));
    assert_eq!(font.measure("A"), (w_a, 11));
    assert_eq!(font.measure("AB"), (w_a + 1 + w_b, 11));
    assert!(2 * w_b + 1 > w_a);
    assert_eq!(font.measure("A\nBB"), (2 * w_b + 1, 23));
    assert_eq!(font.measure("BB\nA"), (2 * w_b + 1, 23));
    assert_eq!(font.measure("\n"), (0, 23));
}

#[test]
fn unknown_chars_use_fallback() {
    let font = Font::load();
    let ink = Rgba::hex(0xfffaf0);
    for unknown in UNKNOWN_CHARS {
        let ch = unknown.chars().next().unwrap();
        assert!(!FONT_CHARS.contains(ch), "{ch:?}");
        assert_eq!(font.glyph(ch), font.glyph('?'), "{ch:?}");
        assert_eq!(font.advance(ch), font.advance('?'), "{ch:?}");
        assert_eq!(font.measure(unknown), font.measure("?"), "{ch:?}");
        assert_eq!(font.render(unknown, ink), font.render("?", ink), "{ch:?}");
    }
    assert_eq!(font.measure("a\r"), font.measure("a"));
    assert_eq!(font.render("a\r", ink), font.render("a", ink));
}

#[test]
fn vertical_zones() {
    let font = Font::load();
    let span = |ch: char| ink_span(font.glyph(ch));
    let has_ink_in = |ch: char, rows: [u32; 2]| {
        let inked = ink_rows(font.glyph(ch));
        rows.iter().all(|row| inked.contains(row))
    };
    for ch in ('A'..='Z').chain('0'..='9') {
        let (top, bottom) = span(ch);
        assert_eq!(top, 2, "{ch}");
        let lowest = if ch == 'Q' { 9 } else { 8 };
        assert!((8..=lowest).contains(&bottom), "{ch}");
    }
    for ch in "acemnorsuvwxz".chars() {
        assert_eq!(span(ch), (4, 8), "{ch}");
    }
    for ch in "bdfhklt".chars() {
        assert_eq!(span(ch), (2, 8), "{ch}");
    }
    for ch in "gpqy".chars() {
        assert_eq!(span(ch), (4, 10), "{ch}");
        assert!(has_ink_in(ch, [9, 10]), "{ch}");
    }
    assert_eq!(span('i'), (2, 8));
    assert_eq!(span('j'), (2, 10));
    for ch in CAPITALS_WITH_MARK.chars() {
        let (top, bottom) = span(ch);
        assert!(top <= 1, "{ch}");
        assert_eq!(bottom, 8, "{ch}");
    }
    for ch in LOWERCASE_WITH_MARK.chars() {
        let (top, bottom) = span(ch);
        assert!((2..=3).contains(&top), "{ch}");
        assert_eq!(bottom, 8, "{ch}");
    }
    assert_eq!(span('Ç'), (2, 10));
    assert_eq!(span('ç'), (4, 10));
    assert!(has_ink_in('Ç', [9, 10]));
    assert!(has_ink_in('ç', [9, 10]));
    let unmarked = FONT_CHARS
        .chars()
        .filter(|&ch| !CAPITALS_WITH_MARK.contains(ch));
    for ch in unmarked {
        let inked = ink_rows(font.glyph(ch));
        assert!(inked.iter().all(|&row| row >= 2), "{ch}");
    }
}

#[test]
fn layout_positions() {
    let font = Font::load();
    let expected = vec![
        GlyphPlacement {
            ch: 'A',
            x: 0,
            y: 0,
        },
        GlyphPlacement {
            ch: 'b',
            x: font.advance('A') as i32,
            y: 0,
        },
        GlyphPlacement {
            ch: 'c',
            x: 0,
            y: 12,
        },
    ];
    assert_eq!(font.layout("Ab\nc"), expected);
    let drawn: String = font
        .layout("a b\r\n")
        .iter()
        .map(|placement| placement.ch)
        .collect();
    assert_eq!(drawn, "a b");
}

#[test]
fn render_matches_measure() {
    let font = Font::load();
    let ink = Rgba::hex(0xffd23f);
    let samples = [
        "",
        "A",
        "SAND FIGHT",
        "Équipe Zoé : à l'assaut, ça déménage !\n0123456789",
        "\u{20ac}\t?",
    ];
    for text in samples {
        let image = font.render(text, ink);
        assert_eq!((image.width, image.height), font.measure(text), "{text}");
        let pixels: Vec<Rgba> = (0..image.height)
            .flat_map(|y| (0..image.width).map(move |x| (x, y)))
            .map(|(x, y)| image.get(x, y))
            .collect();
        assert!(
            pixels
                .iter()
                .all(|&pixel| pixel == ink || pixel == Rgba::TRANSPARENT),
            "{text}"
        );
        let inked = pixels.iter().filter(|&&pixel| pixel == ink).count();
        let expected: usize = font
            .layout(text)
            .iter()
            .map(|placement| font.glyph(placement.ch).ink_count())
            .sum();
        assert_eq!(inked, expected, "{text}");
    }
}
