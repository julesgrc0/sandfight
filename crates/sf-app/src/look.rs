use crate::calendar::{Holiday, Theme};
use crate::gfx::mixed;
use sf_assets::look::Look as SpriteLook;
use sf_assets::{Rgba, palette_color};
use sf_game::Season;
use sf_sim::{Accent, Material, RenderPalette};

const HORIZON_LINE_LIGHT: f32 = 0.3;
const SEA_BAND_SKY: f32 = 0.25;
const WATER_ALPHA: u8 = 190;
const LAVA_ALPHA: u8 = 220;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct WaterColors {
    pub surface: Rgba,
    pub body: Rgba,
    pub deep: Rgba,
}

fn composed(source: Rgba, under: Rgba) -> Rgba {
    let alpha = u32::from(source.a);
    let channel = |top: u8, below: u8| {
        ((u32::from(top) * alpha + u32::from(below) * (255 - alpha) + 127) / 255) as u8
    };
    Rgba {
        r: channel(source.r, under.r),
        g: channel(source.g, under.g),
        b: channel(source.b, under.b),
        a: 255,
    }
}

impl WaterColors {
    pub fn over_deep_sea(self, sky: Rgba) -> WaterColors {
        let backdrop = composed(self.deep, sky);
        WaterColors {
            surface: composed(self.surface, backdrop),
            body: composed(self.body, backdrop),
            deep: composed(self.deep, backdrop),
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Look {
    pub season: Season,
    pub holiday: Option<Holiday>,
}

const TENDER_GRASS: [[u8; 3]; 4] = [
    [132, 206, 98],
    [146, 216, 110],
    [118, 194, 88],
    [160, 226, 124],
];
const VIVID_GRASS: [[u8; 3]; 4] = [[58, 172, 40], [72, 188, 50], [48, 156, 34], [88, 202, 62]];

fn shades(colors: [[u8; 3]; 4]) -> [[u8; 4]; 4] {
    colors.map(|[red, green, blue]| [red, green, blue, 255])
}

fn accent(first: [u8; 3], second: [u8; 3], chance: u8) -> Option<Accent> {
    let opaque = |[red, green, blue]: [u8; 3]| [red, green, blue, 255];
    Some(Accent {
        colors: [opaque(first), opaque(second)],
        chance,
    })
}

pub fn sky_bands(look: SpriteLook) -> [Rgba; 4] {
    let hexes = match look {
        SpriteLook::Printemps => [0x4a80c8, 0x5e96d4, 0x7cb0e0, 0xc4e2ee],
        SpriteLook::Ete => [0x3a78d0, 0x4c90de, 0x68aae8, 0xb4dcf0],
        SpriteLook::Automne => [0x5873a6, 0x6f86b0, 0x8c9cb8, 0xd8b088],
        SpriteLook::Hiver => [0x6f8fc0, 0x86a3cc, 0x9fb8d8, 0xcfdcea],
        SpriteLook::Noel => [0x2a3c70, 0x3e5488, 0x5a70a2, 0xb8c8de],
        SpriteLook::NouvelAn => [0x1a2048, 0x26305e, 0x3a4476, 0x7a6aa8],
        SpriteLook::Halloween => [0x2c1e4e, 0x45286a, 0x6a3a7c, 0xe07a3a],
        SpriteLook::Paques => [0x4a86cc, 0x64a0da, 0x86bce6, 0xf0e2a0],
        SpriteLook::FeteNationale => [0x3a78d0, 0x4c90de, 0x68aae8, 0xe8eef0],
        SpriteLook::SaintValentin => [0x6f8fc0, 0x8ea2cc, 0xb4a8cc, 0xf0b8cc],
    };
    hexes.map(Rgba::hex)
}

fn season_water(season: Season) -> [[u8; 4]; 4] {
    match season {
        Season::Printemps => shades([
            [52, 150, 176],
            [60, 162, 188],
            [44, 138, 164],
            [72, 174, 198],
        ]),
        Season::Ete => Material::Water.props().colors,
        Season::Automne => shades([
            [44, 120, 132],
            [52, 132, 144],
            [38, 108, 120],
            [62, 144, 154],
        ]),
        Season::Hiver => shades([
            [36, 100, 140],
            [42, 112, 152],
            [30, 88, 128],
            [52, 124, 164],
        ]),
    }
}

pub fn water_colors(look: Look) -> WaterColors {
    let mut shades: Vec<Rgba> = season_water(look.season)
        .iter()
        .map(|&[r, g, b, a]| Rgba { r, g, b, a })
        .collect();
    sf_core::sort_by_rank(&mut shades, |shade| [i64::from(shade.luma()), 0, 0, 0]);
    let sky = look.sky();
    let white = palette_color('w').unwrap_or(sky);
    let translucent = |color: Rgba| Rgba {
        a: WATER_ALPHA,
        ..color
    };
    WaterColors {
        surface: translucent(mixed(shades[3], white, HORIZON_LINE_LIGHT)),
        body: translucent(mixed(shades[2], sky, SEA_BAND_SKY)),
        deep: translucent(shades[0]),
    }
}

fn natural_season(theme_of_day: Theme) -> Season {
    match theme_of_day {
        Theme::Season(season) => season,
        Theme::Holiday(Holiday::Noel | Holiday::NouvelAn | Holiday::SaintValentin) => Season::Hiver,
        Theme::Holiday(Holiday::Paques) => Season::Printemps,
        Theme::Holiday(Holiday::FeteNationale) => Season::Ete,
        Theme::Holiday(Holiday::Halloween) => Season::Automne,
    }
}

fn season_palette(palette: &mut RenderPalette, season: Season) {
    match season {
        Season::Printemps => {
            palette.set_colors(Material::Grass, shades(TENDER_GRASS));
            palette.set_accent(Material::Grass, accent([255, 250, 240], [255, 210, 63], 14));
            palette.set_colors(
                Material::Leaves,
                shades([[70, 150, 64], [84, 166, 74], [60, 136, 56], [98, 180, 86]]),
            );
            palette.set_accent(
                Material::Leaves,
                accent([255, 250, 240], [255, 160, 208], 20),
            );
        }
        Season::Ete => {
            palette.set_colors(Material::Grass, shades(VIVID_GRASS));
            palette.set_colors(
                Material::Leaves,
                shades([[34, 104, 44], [42, 118, 52], [28, 90, 38], [52, 132, 60]]),
            );
            palette.set_colors(
                Material::Sand,
                shades([
                    [236, 196, 116],
                    [246, 208, 130],
                    [224, 184, 104],
                    [252, 218, 144],
                ]),
            );
        }
        Season::Automne => {
            palette.set_colors(
                Material::Grass,
                shades([
                    [138, 130, 58],
                    [152, 140, 64],
                    [120, 112, 50],
                    [166, 152, 72],
                ]),
            );
            palette.set_accent(Material::Grass, accent([232, 128, 48], [208, 80, 42], 18));
            palette.set_colors(
                Material::Leaves,
                shades([[232, 128, 48], [208, 80, 42], [240, 176, 64], [168, 64, 32]]),
            );
            palette.set_colors(
                Material::Wood,
                shades([[122, 80, 46], [134, 90, 52], [110, 70, 40], [146, 100, 58]]),
            );
        }
        Season::Hiver => {
            palette.set_colors(
                Material::Grass,
                shades([
                    [150, 184, 168],
                    [168, 200, 186],
                    [134, 168, 152],
                    [186, 214, 202],
                ]),
            );
            palette.set_accent(
                Material::Grass,
                accent([240, 244, 250], [250, 252, 255], 40),
            );
            palette.set_colors(
                Material::Leaves,
                shades([[36, 88, 64], [44, 100, 72], [30, 76, 56], [52, 112, 82]]),
            );
            palette.set_accent(
                Material::Leaves,
                accent([240, 244, 250], [250, 252, 255], 72),
            );
            palette.set_colors(
                Material::Dirt,
                shades([[100, 76, 60], [110, 86, 68], [90, 68, 54], [120, 94, 76]]),
            );
            palette.set_colors(
                Material::Snow,
                shades([
                    [242, 246, 255],
                    [246, 249, 255],
                    [242, 246, 255],
                    [214, 226, 240],
                ]),
            );
            palette.set_colors(
                Material::Sand,
                shades([
                    [214, 196, 160],
                    [224, 206, 172],
                    [202, 184, 148],
                    [232, 216, 184],
                ]),
            );
        }
    }
}

fn holiday_palette(palette: &mut RenderPalette, holiday: Holiday) {
    let (material, first, second, chance) = match holiday {
        Holiday::Noel => (Material::Leaves, [224, 56, 31], [255, 210, 63], 14),
        Holiday::NouvelAn => (Material::Leaves, [255, 210, 63], [255, 250, 240], 12),
        Holiday::Halloween => (Material::Grass, [255, 138, 31], [86, 84, 95], 10),
        Holiday::Paques => (Material::Grass, [127, 208, 232], [255, 210, 63], 10),
        Holiday::SaintValentin => (Material::Leaves, [224, 56, 31], [255, 160, 208], 14),
        Holiday::FeteNationale => (Material::Grass, [255, 210, 63], [58, 154, 208], 6),
    };
    palette.set_accent(material, accent(first, second, chance));
}

fn sprite_season(season: Season) -> SpriteLook {
    match season {
        Season::Printemps => SpriteLook::Printemps,
        Season::Ete => SpriteLook::Ete,
        Season::Automne => SpriteLook::Automne,
        Season::Hiver => SpriteLook::Hiver,
    }
}

fn sprite_holiday(holiday: Holiday) -> SpriteLook {
    match holiday {
        Holiday::Noel => SpriteLook::Noel,
        Holiday::NouvelAn => SpriteLook::NouvelAn,
        Holiday::Halloween => SpriteLook::Halloween,
        Holiday::Paques => SpriteLook::Paques,
        Holiday::FeteNationale => SpriteLook::FeteNationale,
        Holiday::SaintValentin => SpriteLook::SaintValentin,
    }
}

impl Look {
    pub fn resolve(game_season: Option<Season>, theme_of_day: Theme) -> Look {
        Look {
            season: game_season.unwrap_or_else(|| natural_season(theme_of_day)),
            holiday: match theme_of_day {
                Theme::Holiday(holiday) => Some(holiday),
                Theme::Season(_) => None,
            },
        }
    }

    pub fn palette(self) -> RenderPalette {
        let mut palette = RenderPalette::standard();
        season_palette(&mut palette, self.season);
        if let Some(holiday) = self.holiday {
            holiday_palette(&mut palette, holiday);
        }
        let body = water_colors(self).body;
        palette.set_colors(Material::Water, [[body.r, body.g, body.b, body.a]; 4]);
        palette.set_accent(Material::Water, None);
        let lava = palette
            .colors(Material::Lava)
            .map(|[r, g, b, _]| [r, g, b, LAVA_ALPHA]);
        palette.set_colors(Material::Lava, lava);
        palette
    }

    pub fn sky_bands(self) -> [Rgba; 4] {
        sky_bands(self.sprites())
    }

    pub fn water(self) -> WaterColors {
        water_colors(self)
    }

    pub fn sky(self) -> Rgba {
        self.sky_bands()[2]
    }

    pub fn sprites(self) -> SpriteLook {
        self.holiday
            .map_or_else(|| sprite_season(self.season), sprite_holiday)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_sim::Cell;

    fn luminance(color: Rgba) -> f32 {
        0.299 * f32::from(color.r) + 0.587 * f32::from(color.g) + 0.114 * f32::from(color.b)
    }

    const HOLIDAYS: [Holiday; 6] = [
        Holiday::Noel,
        Holiday::NouvelAn,
        Holiday::Halloween,
        Holiday::Paques,
        Holiday::FeteNationale,
        Holiday::SaintValentin,
    ];

    fn colors_of(look: Look, material: Material) -> Vec<[u8; 4]> {
        let palette = look.palette();
        (0..4)
            .map(|shade| {
                let mut cell = Cell::spawn(material, 0, 0, 1);
                cell.shade = shade;
                palette.rgba(cell, 0, 0)
            })
            .collect()
    }

    #[test]
    fn spring_and_summer_grass_are_green_and_summer_is_the_more_vivid() {
        let green = |look: Look| look.palette().colors(Material::Grass).to_vec();
        let spring = green(Look::resolve(None, Theme::Season(Season::Printemps)));
        let summer = green(Look::resolve(None, Theme::Season(Season::Ete)));
        let valentine = green(crate::backdrop::home_look(Theme::Holiday(
            Holiday::SaintValentin,
        )));
        for shade in spring.iter().chain(&summer).chain(&valentine) {
            let [red, green, blue] = [
                i32::from(shade[0]),
                i32::from(shade[1]),
                i32::from(shade[2]),
            ];
            assert!(green > red + 40 && green > blue + 80, "{shade:?}");
        }
        for (tender, vivid) in spring.iter().zip(&summer) {
            assert!(tender[0] > vivid[0] && tender[2] > vivid[2]);
        }
    }

    #[test]
    fn grass_follows_the_match_season_not_the_holiday() {
        let winter = Look::resolve(Some(Season::Hiver), Theme::Season(Season::Hiver));
        let valentine = Look::resolve(Some(Season::Hiver), Theme::Holiday(Holiday::SaintValentin));
        assert_eq!(
            valentine.palette().colors(Material::Grass),
            winter.palette().colors(Material::Grass)
        );
    }

    #[test]
    fn game_season_wins_over_the_calendar_season() {
        let look = Look::resolve(Some(Season::Hiver), Theme::Season(Season::Ete));
        assert_eq!(look.season, Season::Hiver);
        assert_eq!(look.holiday, None);
    }

    #[test]
    fn holiday_comes_from_the_calendar() {
        let look = Look::resolve(Some(Season::Ete), Theme::Holiday(Holiday::Noel));
        assert_eq!(look.season, Season::Ete);
        assert_eq!(look.holiday, Some(Holiday::Noel));
        assert_eq!(look.sprites(), SpriteLook::Noel);
        assert_eq!(
            Look::resolve(Some(Season::Ete), Theme::Season(Season::Ete)).sprites(),
            SpriteLook::Ete
        );
    }

    #[test]
    fn holiday_without_game_season_uses_its_natural_season() {
        let expected = [
            (Holiday::Noel, Season::Hiver),
            (Holiday::NouvelAn, Season::Hiver),
            (Holiday::SaintValentin, Season::Hiver),
            (Holiday::Paques, Season::Printemps),
            (Holiday::FeteNationale, Season::Ete),
            (Holiday::Halloween, Season::Automne),
        ];
        for (holiday, season) in expected {
            let look = Look::resolve(None, Theme::Holiday(holiday));
            assert_eq!(look.season, season);
            assert_eq!(look.holiday, Some(holiday));
        }
        for season in Season::ALL {
            assert_eq!(Look::resolve(None, Theme::Season(season)).season, season);
        }
    }

    #[test]
    fn the_four_seasons_give_distinct_palettes() {
        let palettes: Vec<RenderPalette> = Season::ALL
            .into_iter()
            .map(|season| Look::resolve(Some(season), Theme::Season(season)).palette())
            .collect();
        for (index, palette) in palettes.iter().enumerate() {
            assert_ne!(*palette, RenderPalette::standard());
            for other in &palettes[index + 1..] {
                assert_ne!(palette, other);
            }
        }
    }

    #[test]
    fn winter_leaves_have_snow_accents() {
        let palette = Look::resolve(None, Theme::Season(Season::Hiver)).palette();
        let cell = Cell::spawn(Material::Leaves, 0, 0, 1);
        let snowy = (0..40)
            .flat_map(|y| (0..40).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let [red, _, _, _] = palette.rgba(cell, x, y);
                red >= 240
            })
            .count();
        assert!(snowy > 300 && snowy < 600, "{snowy}");
    }

    #[test]
    fn holiday_accents_replace_the_season_accent() {
        let winter = colors_of(
            Look::resolve(None, Theme::Season(Season::Hiver)),
            Material::Leaves,
        );
        let noel = Look::resolve(None, Theme::Holiday(Holiday::Noel)).palette();
        let cell = Cell::spawn(Material::Leaves, 0, 0, 1);
        let reds = (0..40)
            .flat_map(|y| (0..40).map(move |x| (x, y)))
            .filter(|&(x, y)| noel.rgba(cell, x, y)[..3] == [224, 56, 31])
            .count();
        assert!(reds > 0);
        assert_eq!(winter.len(), 4);
        for holiday in HOLIDAYS {
            let palette = Look::resolve(None, Theme::Holiday(holiday)).palette();
            assert_ne!(
                palette,
                Look::resolve(None, Theme::Season(Season::Hiver)).palette()
            );
        }
    }

    #[test]
    fn sky_bands_lighten_toward_the_horizon() {
        for look in SpriteLook::ALL {
            let bands = sky_bands(look);
            for pair in bands.windows(2) {
                assert!(luminance(pair[0]) < luminance(pair[1]), "{look:?}");
            }
        }
    }

    #[test]
    fn day_skies_are_light() {
        for look in [
            SpriteLook::Printemps,
            SpriteLook::Ete,
            SpriteLook::Automne,
            SpriteLook::Hiver,
            SpriteLook::Paques,
            SpriteLook::FeteNationale,
            SpriteLook::SaintValentin,
        ] {
            assert!(luminance(sky_bands(look)[2]) >= 140.0, "{look:?}");
        }
    }

    #[test]
    fn evening_skies_stay_dark() {
        for look in [
            SpriteLook::Halloween,
            SpriteLook::Noel,
            SpriteLook::NouvelAn,
        ] {
            assert!(luminance(sky_bands(look)[0]) <= 70.0, "{look:?}");
        }
    }

    #[test]
    fn halloween_horizon_turns_orange() {
        let horizon = sky_bands(SpriteLook::Halloween)[3];
        assert!(horizon.r > horizon.g && horizon.g > horizon.b);
    }

    #[test]
    fn every_look_has_its_own_sky() {
        for (index, first) in SpriteLook::ALL.iter().enumerate() {
            for second in &SpriteLook::ALL[index + 1..] {
                assert_ne!(sky_bands(*first), sky_bands(*second));
            }
        }
    }

    #[test]
    fn sky_is_the_middle_band() {
        for season in [
            Season::Printemps,
            Season::Ete,
            Season::Automne,
            Season::Hiver,
        ] {
            let plain = Look::resolve(None, Theme::Season(season));
            assert_eq!(plain.sky(), plain.sky_bands()[2]);
            for holiday in HOLIDAYS {
                let look = Look {
                    season,
                    holiday: Some(holiday),
                };
                assert_eq!(look.sky(), look.sky_bands()[2]);
            }
        }
    }

    #[test]
    fn sky_follows_the_holiday() {
        let halloween = Look::resolve(None, Theme::Holiday(Holiday::Halloween));
        let autumn = Look::resolve(None, Theme::Season(Season::Automne));
        assert_ne!(halloween.sky(), autumn.sky());
        assert_eq!(autumn.sky(), sky_bands(SpriteLook::Automne)[2]);
        for holiday in HOLIDAYS {
            let look = Look::resolve(None, Theme::Holiday(holiday));
            assert_ne!(look.sky(), autumn.sky());
        }
    }
}
