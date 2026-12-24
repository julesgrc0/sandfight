use sf_assets::{PALETTE, Rgba};
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Theme {
    pub background: Rgba,
    pub panel: Rgba,
    pub button: Rgba,
    pub button_hover: Rgba,
    pub button_pressed: Rgba,
    pub text: Rgba,
    pub text_dim: Rgba,
    pub accent: Rgba,
    pub danger: Rgba,
}

fn distance(a: Rgba, b: Rgba) -> i32 {
    let channel = |x: u8, y: u8| (x as i32 - y as i32).pow(2);
    channel(a.r, b.r) + channel(a.g, b.g) + channel(a.b, b.b)
}

pub fn nearest_palette(target: Rgba) -> Rgba {
    let mut best = PALETTE[0].1;
    for (_, color) in PALETTE.iter() {
        if distance(*color, target) < distance(best, target) {
            best = *color;
        }
    }
    best
}

static THEME: LazyLock<Theme> = LazyLock::new(build_theme);

pub fn theme() -> Theme {
    *THEME
}

fn build_theme() -> Theme {
    let pick = |hex: u32| nearest_palette(Rgba::hex(hex));
    Theme {
        background: pick(0x16121c),
        panel: pick(0x2a2533),
        button: pick(0x3d3647),
        button_hover: pick(0x524a5e),
        button_pressed: pick(0xff8a1f),
        text: pick(0xfffaf0),
        text_dim: pick(0xa59fb0),
        accent: pick(0xffd23f),
        danger: pick(0xe8453c),
    }
}

pub fn raygui_color(c: Rgba) -> i32 {
    (((c.r as u32) << 24) | ((c.g as u32) << 16) | ((c.b as u32) << 8) | c.a as u32) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_uses_palette_colors() {
        let t = theme();
        for color in [
            t.background,
            t.panel,
            t.button,
            t.button_hover,
            t.button_pressed,
            t.text,
            t.text_dim,
            t.accent,
            t.danger,
        ] {
            assert!(PALETTE.iter().any(|(_, c)| *c == color));
        }
    }

    #[test]
    fn raygui_color_packs_rgba() {
        let c = Rgba {
            r: 0x12,
            g: 0x34,
            b: 0x56,
            a: 0x78,
        };
        assert_eq!(raygui_color(c), 0x12345678);
        let white = Rgba {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        };
        assert_eq!(raygui_color(white), -1);
    }
}
