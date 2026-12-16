use crate::calendar::{Holiday, Theme};
use crate::gfx::mixed;
use crate::season_view::season_tint;
use crate::theme::theme;
use sf_assets::Rgba;
use sf_assets::look::Look as SpriteLook;
use sf_game::Season;
use sf_sim::{Accent, Material, RenderPalette};

const SKY_TINT_AMOUNT: f32 = 0.16;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Look {
    pub season: Season,
    pub holiday: Option<Holiday>,
}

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

pub fn season_sky(season: Season) -> Rgba {
    mixed(theme().background, season_tint(season), SKY_TINT_AMOUNT)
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

fn holiday_tint(holiday: Holiday) -> Rgba {
    Rgba::hex(match holiday {
        Holiday::Halloween => 0x8a52d8,
        Holiday::Noel => 0xaad6e2,
        Holiday::NouvelAn => 0x6d8096,
        Holiday::Paques => 0xffd23f,
        Holiday::FeteNationale => 0x7ab8ff,
        Holiday::SaintValentin => 0xffa0d0,
    })
}

fn season_palette(palette: &mut RenderPalette, season: Season) {
    match season {
        Season::Printemps => {
            palette.set_colors(
                Material::Grass,
                shades([[96, 186, 64], [110, 200, 74], [82, 170, 56], [124, 212, 86]]),
            );
            palette.set_accent(Material::Grass, accent([255, 250, 240], [255, 210, 63], 14));
            palette.set_colors(
                Material::Leaves,
                shades([[70, 150, 64], [84, 166, 74], [60, 136, 56], [98, 180, 86]]),
            );
            palette.set_accent(
                Material::Leaves,
                accent([255, 250, 240], [255, 160, 208], 20),
            );
            palette.set_colors(
                Material::Water,
                shades([
                    [52, 150, 176],
                    [60, 162, 188],
                    [44, 138, 164],
                    [72, 174, 198],
                ]),
            );
        }
        Season::Ete => {
            palette.set_colors(
                Material::Grass,
                shades([
                    [150, 170, 60],
                    [164, 182, 70],
                    [134, 154, 52],
                    [178, 194, 84],
                ]),
            );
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
            palette.set_colors(
                Material::Water,
                shades([
                    [44, 120, 132],
                    [52, 132, 144],
                    [38, 108, 120],
                    [62, 144, 154],
                ]),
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
                Material::Water,
                shades([
                    [36, 100, 140],
                    [42, 112, 152],
                    [30, 88, 128],
                    [52, 124, 164],
                ]),
            );
            palette.set_colors(
                Material::Dirt,
                shades([[100, 76, 60], [110, 86, 68], [90, 68, 54], [120, 94, 76]]),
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
        palette
    }

    pub fn sky(self) -> Rgba {
        let tint = self
            .holiday
            .map_or_else(|| season_tint(self.season), holiday_tint);
        mixed(theme().background, tint, SKY_TINT_AMOUNT)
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
    fn sky_follows_the_holiday() {
        let halloween = Look::resolve(None, Theme::Holiday(Holiday::Halloween));
        let autumn = Look::resolve(None, Theme::Season(Season::Automne));
        assert_ne!(halloween.sky(), autumn.sky());
        assert_eq!(autumn.sky(), season_sky(Season::Automne));
        for holiday in HOLIDAYS {
            let look = Look::resolve(None, Theme::Holiday(holiday));
            assert_ne!(look.sky(), theme().background);
        }
    }
}
