use sf_assets::look::Look;
use sf_assets::skin::{Skin, compose};
use sf_assets::{Catalog, Rgba, RgbaImage, SpriteId, Team};

use crate::theme::theme;

pub const DISPLAYED_SEATS: usize = 8;

pub fn is_unit_sprite(id: SpriteId) -> bool {
    id.name().starts_with("unit_")
}

pub fn unit_sprites() -> Vec<SpriteId> {
    SpriteId::ALL
        .into_iter()
        .filter(|&id| is_unit_sprite(id))
        .collect()
}

pub fn default_skins(players: usize) -> Vec<Skin> {
    (0..players).map(Skin::default_for).collect()
}

pub fn player_color(teams: &[Team], player: u8) -> Rgba {
    teams
        .get(usize::from(player))
        .map_or(theme().text, |team| team.colors().base)
}

pub fn winner_color(teams: &[Team], winner: Option<u8>) -> Rgba {
    winner.map_or(theme().text, |player| player_color(teams, player))
}

pub fn resolved_skins(wanted: &[Skin]) -> Vec<Skin> {
    let colors: Vec<Team> = wanted.iter().map(|skin| skin.color).collect();
    wanted
        .iter()
        .zip(sf_assets::skin::resolve_colors(&colors))
        .map(|(skin, color)| Skin { color, ..*skin })
        .collect()
}

pub fn skin_images(
    catalog: &Catalog,
    skins: &[Skin],
    look: Option<Look>,
    ids: &[SpriteId],
) -> Vec<(usize, SpriteId, Vec<RgbaImage>)> {
    skins
        .iter()
        .enumerate()
        .flat_map(|(player, skin)| {
            ids.iter().map(move |&id| {
                let frames = (0..catalog.sprite(id).frames.len())
                    .map(|frame| compose(catalog, id, frame, skin, look))
                    .collect();
                (player, id, frames)
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_assets::skin::{Canopy, Headgear, Outfit, Visor};

    #[test]
    fn player_colors_follow_the_resolved_table() {
        let teams = [Team::Pink, Team::Cyan, Team::Red];
        assert_eq!(player_color(&teams, 0), Team::Pink.colors().base);
        assert_eq!(player_color(&teams, 2), Team::Red.colors().base);
        assert_eq!(player_color(&teams, 3), theme().text);
        assert_eq!(winner_color(&teams, Some(1)), Team::Cyan.colors().base);
        assert_eq!(winner_color(&teams, None), theme().text);
    }

    #[test]
    fn skin_textures_are_built_per_player() {
        let catalog = Catalog::load();
        let ids = unit_sprites();
        assert!(ids.contains(&SpriteId::UnitGrave));
        for players in [2, 4] {
            let images = skin_images(&catalog, &default_skins(players), None, &ids);
            assert_eq!(images.len(), players * ids.len());
            for (player, id, frames) in &images {
                assert!(*player < players);
                assert_eq!(frames.len(), catalog.sprite(*id).frames.len());
            }
        }
    }

    #[test]
    fn skin_images_differ_between_players() {
        let catalog = Catalog::load();
        let skins = [
            Skin::default_for(0),
            Skin {
                color: Team::Red,
                headgear: Headgear::Couronne,
                visor: Visor::Or,
                outfit: Outfit::Acier,
                canopy: Canopy::Classique,
            },
        ];
        let images = skin_images(&catalog, &skins, None, &[SpriteId::UnitIdle]);
        assert_ne!(images[0].2, images[1].2);
    }

    #[test]
    fn resolved_skins_replace_duplicate_colors() {
        let wanted = [Skin::default_for(0), Skin::default_for(0)];
        let resolved = resolved_skins(&wanted);
        assert_eq!(resolved[0].color, Team::Red);
        assert_eq!(resolved[1].color, Team::Blue);
    }
}
