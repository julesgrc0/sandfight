use std::collections::HashSet;

use sf_assets::{FONT_CHARS, Font, GlyphPlacement, Mask, Rgba, parse_font};

const FONT_FILE: &str = include_str!("../../data/font.sfs");
const CAPITALS_WITH_MARK: &str =
    "ÉÈÊËÀÂÄÙÛÜÎÏÔÖ\u{d1}\u{c3}\u{d5}\u{c1}\u{cd}\u{d3}\u{da}\u{401}\u{419}";
const LOWERCASE_WITH_MARK: &str =
    "éèêëàâäùûüîïôö\u{f1}\u{e3}\u{f5}\u{e1}\u{ed}\u{f3}\u{fa}\u{451}\u{439}";
const SPANISH_AND_PORTUGUESE: &str = "\u{f1}\u{d1}\u{bf}\u{a1}\u{e3}\u{c3}\u{f5}\u{d5}\u{e1}\u{c1}\u{ed}\u{cd}\u{f3}\u{d3}\u{fa}\u{da}";
const RUSSIAN_LOWERCASE: &str = "\u{430}\u{431}\u{432}\u{433}\u{434}\u{435}\u{436}\u{437}\u{438}\u{439}\u{43a}\u{43b}\u{43c}\u{43d}\u{43e}\u{43f}\u{440}\u{441}\u{442}\u{443}\u{444}\u{445}\u{446}\u{447}\u{448}\u{449}\u{44a}\u{44b}\u{44c}\u{44d}\u{44e}\u{44f}\u{451}";
const RUSSIAN_CAPITALS: &str = "\u{410}\u{411}\u{412}\u{413}\u{414}\u{415}\u{416}\u{417}\u{418}\u{419}\u{41a}\u{41b}\u{41c}\u{41d}\u{41e}\u{41f}\u{420}\u{421}\u{422}\u{423}\u{424}\u{425}\u{426}\u{427}\u{428}\u{429}\u{42a}\u{42b}\u{42c}\u{42d}\u{42e}\u{42f}\u{401}";
const TWINS: [&str; 20] = [
    "A\u{410}",
    "B\u{412}",
    "E\u{415}",
    "Ë\u{401}",
    "K\u{41a}",
    "M\u{41c}",
    "H\u{41d}",
    "O\u{41e}",
    "P\u{420}",
    "C\u{421}",
    "T\u{422}",
    "X\u{425}",
    "a\u{430}",
    "e\u{435}",
    "ë\u{451}",
    "o\u{43e}",
    "p\u{440}",
    "c\u{441}",
    "y\u{443}",
    "x\u{445}",
];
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
fn latin_and_russian_letters_are_drawn() {
    assert_eq!(RUSSIAN_LOWERCASE.chars().count(), 33);
    assert_eq!(RUSSIAN_CAPITALS.chars().count(), 33);
    for ch in [SPANISH_AND_PORTUGUESE, RUSSIAN_LOWERCASE, RUSSIAN_CAPITALS]
        .concat()
        .chars()
    {
        assert!(FONT_CHARS.contains(ch), "{ch}");
    }
}

#[test]
fn glyphs_differ_except_latin_and_cyrillic_twins() {
    let font = Font::load();
    let chars: Vec<char> = FONT_CHARS.chars().collect();
    for (index, &first) in chars.iter().enumerate() {
        for &second in &chars[index + 1..] {
            let twins = TWINS
                .iter()
                .any(|pair| pair.contains(first) && pair.contains(second));
            assert_eq!(
                font.glyph(first) == font.glyph(second),
                twins,
                "{first} {second}"
            );
        }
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
