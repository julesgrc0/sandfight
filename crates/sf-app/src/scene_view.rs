use crate::scenery_view::{SceneryMapping, SceneryView};
use raylib::prelude::*;
use sf_assets::{Rgba, SpriteId, palette_color};
use sf_game::{DecorForm, DecorSprite, MapScene, Season, decor_look};

const VIEW_MARGIN: i32 = 8;
pub fn sprite_for(form: DecorForm) -> SpriteId {
    match form {
        DecorForm::Flower => SpriteId::DecorFlower,
        DecorForm::Bush => SpriteId::DecorBush,
        DecorForm::Pebble => SpriteId::DecorPebble,
        DecorForm::Mushroom => SpriteId::DecorMushroom,
        DecorForm::Reed => SpriteId::DecorReed,
        DecorForm::Cactus => SpriteId::DecorCactus,
        DecorForm::DryGrass => SpriteId::DecorDryGrass,
        DecorForm::LeafPile => SpriteId::DecorLeaves,
        DecorForm::Crystal => SpriteId::DecorCrystal,
        DecorForm::Bones => SpriteId::DecorBones,
        DecorForm::CaveMushroom => SpriteId::DecorCaveMushroom,
        DecorForm::Stalagmite => SpriteId::DecorStalagmite,
        DecorForm::MineSupport => SpriteId::DecorMineSupport,
        DecorForm::Lantern => SpriteId::DecorLantern,
        DecorForm::MineCart => SpriteId::DecorMineCart,
        DecorForm::Rails => SpriteId::DecorRails,
    }
}

pub fn dust_palette(sprite: &DecorSprite, season: Option<Season>) -> Vec<Rgba> {
    let keys: &[char] = match decor_look(sprite, season).map(|look| look.form) {
        Some(DecorForm::Flower) => &['l', 'y', 'G'],
        Some(DecorForm::Bush | DecorForm::Reed | DecorForm::Cactus) => &['G', 'H'],
        Some(DecorForm::Mushroom) => &['l', 'B'],
        Some(DecorForm::LeafPile) => &['z', 'y', 't'],
        Some(DecorForm::DryGrass) => &['d', 'e'],
        Some(DecorForm::Crystal) => &['u', 'v', 'b'],
        Some(DecorForm::Bones) => &['B', 'C'],
        Some(DecorForm::CaveMushroom) => &['b', 'w'],
        Some(DecorForm::MineSupport) => &['p', 'q'],
        Some(DecorForm::Lantern) => &['n', 'y', 'z'],
        Some(DecorForm::MineCart) => &['n', 'o', 'h'],
        Some(DecorForm::Rails) => &['n', 'q'],
        Some(DecorForm::Pebble | DecorForm::Stalagmite) | None => &['g', 'h', 'i'],
    };
    keys.iter().filter_map(|&key| palette_color(key)).collect()
}

pub fn draw_decor(
    d: &mut impl RaylibDraw,
    view: &SceneryView,
    mapping: &SceneryMapping,
    scene: &MapScene,
    season: Option<Season>,
) {
    let origin = mapping.origin_cell;
    let columns = (
        origin.0 - VIEW_MARGIN,
        origin.0 + mapping.size_cells.0 + VIEW_MARGIN,
    );
    let rows = (
        origin.1 - VIEW_MARGIN,
        origin.1 + mapping.size_cells.1 + VIEW_MARGIN,
    );
    for sprite in scene.decor_in_columns(columns.0, columns.1) {
        if sprite.y < rows.0 || sprite.y > rows.1 {
            continue;
        }
        let Some(look) = decor_look(sprite, season) else {
            continue;
        };
        let Some(image) = view.sprite(sprite_for(look.form), usize::from(look.frame)) else {
            continue;
        };
        let at = Vector2::new(
            mapping.column_px((sprite.x - image.width() / 2) as f32, 1.0) as f32,
            mapping.row_px(sprite.y - image.height()) as f32,
        );
        image.draw_scaled(d, at, 1.0, Color::WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_decor_form_has_a_sprite() {
        for form in [
            DecorForm::Flower,
            DecorForm::Bush,
            DecorForm::Pebble,
            DecorForm::Mushroom,
            DecorForm::Reed,
            DecorForm::Cactus,
            DecorForm::DryGrass,
            DecorForm::LeafPile,
            DecorForm::Crystal,
            DecorForm::Bones,
            DecorForm::CaveMushroom,
            DecorForm::Stalagmite,
            DecorForm::MineSupport,
            DecorForm::Lantern,
            DecorForm::MineCart,
            DecorForm::Rails,
        ] {
            assert!(sprite_for(form).name().starts_with("decor_"));
        }
    }
}
