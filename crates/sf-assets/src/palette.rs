use crate::image::Rgba;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Team {
    Red,
    Blue,
    Green,
    Yellow,
    Purple,
    Cyan,
    Orange,
    Pink,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct TeamColors {
    pub light: Rgba,
    pub base: Rgba,
    pub dark: Rgba,
}

impl Team {
    pub const ALL: [Team; 8] = [
        Team::Red,
        Team::Blue,
        Team::Green,
        Team::Yellow,
        Team::Purple,
        Team::Cyan,
        Team::Orange,
        Team::Pink,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(index: usize) -> Option<Team> {
        Team::ALL.get(index).copied()
    }

    pub fn colors(self) -> TeamColors {
        let (light, base, dark) = match self {
            Team::Red => (0xff7a6a, 0xe0342e, 0x8a1a22),
            Team::Blue => (0x7ab8ff, 0x2f6fe0, 0x1a3a8a),
            Team::Green => (0x8ae070, 0x3aa83a, 0x1e6a2a),
            Team::Yellow => (0xfff07a, 0xf0c020, 0xa87a10),
            Team::Purple => (0xc09aff, 0x8a52d8, 0x4e2a8a),
            Team::Cyan => (0x7af0f0, 0x20b8c8, 0x107a8a),
            Team::Orange => (0xffb060, 0xf07820, 0xa04210),
            Team::Pink => (0xffa0d0, 0xe85aa8, 0x9a2a6a),
        };
        TeamColors {
            light: Rgba::hex(light),
            base: Rgba::hex(base),
            dark: Rgba::hex(dark),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Team::Red => "Rouge",
            Team::Blue => "Bleu",
            Team::Green => "Vert",
            Team::Yellow => "Jaune",
            Team::Purple => "Violet",
            Team::Cyan => "Cyan",
            Team::Orange => "Orange",
            Team::Pink => "Rose",
        }
    }
}

pub const NEUTRAL_TEAM: TeamColors = TeamColors {
    light: Rgba::hex(0xb4b0b0),
    base: Rgba::hex(0x82808a),
    dark: Rgba::hex(0x56545f),
};

pub const PALETTE: [(char, Rgba); 34] = [
    ('k', Rgba::hex(0x16121c)),
    ('w', Rgba::hex(0xfffaf0)),
    ('s', Rgba::hex(0xf2d89a)),
    ('d', Rgba::hex(0xd9b46c)),
    ('e', Rgba::hex(0xb38a4a)),
    ('f', Rgba::hex(0x80602f)),
    ('c', Rgba::hex(0xd08a55)),
    ('r', Rgba::hex(0xa95a3a)),
    ('t', Rgba::hex(0x7a3a2a)),
    ('g', Rgba::hex(0xb4b0b0)),
    ('h', Rgba::hex(0x82808a)),
    ('i', Rgba::hex(0x56545f)),
    ('j', Rgba::hex(0x34323c)),
    ('m', Rgba::hex(0xa8b8c8)),
    ('n', Rgba::hex(0x6d8096)),
    ('o', Rgba::hex(0x425468)),
    ('p', Rgba::hex(0x9a6a3c)),
    ('q', Rgba::hex(0x6a4326)),
    ('u', Rgba::hex(0x7fd0e8)),
    ('v', Rgba::hex(0x3a9ad0)),
    ('x', Rgba::hex(0x2062a8)),
    ('y', Rgba::hex(0xffd23f)),
    ('z', Rgba::hex(0xff8a1f)),
    ('l', Rgba::hex(0xe0381f)),
    ('b', Rgba::hex(0xb6f03c)),
    ('G', Rgba::hex(0x6cb04a)),
    ('H', Rgba::hex(0x3c7a3a)),
    ('B', Rgba::hex(0xf6e6c8)),
    ('C', Rgba::hex(0xe0c498)),
    ('D', Rgba::hex(0xbd9a70)),
    ('N', Rgba::hex(0x2a3a66)),
    ('O', Rgba::hex(0x1a2444)),
    ('R', Rgba::hex(0xff5a48)),
    ('T', Rgba::hex(0x9c1f1a)),
];

pub fn palette_key(color: Rgba) -> Option<char> {
    PALETTE
        .iter()
        .find(|(_, palette_color)| *palette_color == color)
        .map(|(key, _)| *key)
}

pub fn palette_color(key: char) -> Option<Rgba> {
    PALETTE
        .iter()
        .find(|(palette_key, _)| *palette_key == key)
        .map(|(_, color)| *color)
}
