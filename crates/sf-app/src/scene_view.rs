use crate::scenery_view::{SceneryMapping, SceneryView};
use raylib::prelude::*;
use sf_assets::{Rgba, SpriteId, palette_color};
use sf_game::{BridgeMaterial, DecorForm, DecorSprite, MapScene, Season, decor_look};
use sf_sim::Material;

const VIEW_MARGIN: i32 = 8;
pub const DECOR_ALPHA: f32 = 0.6;

fn faded_tint(channels: [u8; 3]) -> Color {
    let [red, green, blue] =
        channels.map(|channel| (f32::from(channel) * DECOR_ALPHA).round() as u8);
    Color::new(red, green, blue, (DECOR_ALPHA * 255.0).round() as u8)
}

fn leaning_place(at: Vector2, (width, height): (i32, i32), sink: i32) -> (Rectangle, Vector2) {
    let pivot = Vector2::new(width as f32 / 2.0, height as f32);
    let dest = Rectangle::new(
        at.x + pivot.x,
        at.y + pivot.y + sink as f32,
        width as f32,
        height as f32,
    );
    (dest, pivot)
}

pub fn bridge_rgb(material: BridgeMaterial) -> [u8; 3] {
    let cells = match material {
        BridgeMaterial::Stone => Material::Rock,
        BridgeMaterial::Timber => Material::Wood,
    };
    let [red, green, blue, _] = cells.props().colors[0];
    [red, green, blue]
}

pub fn draw_bridge(d: &mut impl RaylibDraw, mapping: &SceneryMapping, scene: &MapScene) {
    let (left, top) = mapping.origin_cell;
    let (right, bottom) = (left + mapping.size_cells.0, top + mapping.size_cells.1);
    for part in scene.bridge() {
        let outside = part.x > right + VIEW_MARGIN
            || part.x + part.w < left - VIEW_MARGIN
            || part.y > bottom + VIEW_MARGIN
            || part.y + part.h < top - VIEW_MARGIN;
        if outside {
            continue;
        }
        let from = (
            mapping.column_px(part.x as f32, 1.0),
            mapping.row_px(part.y),
        );
        let to = (
            mapping.column_px((part.x + part.w) as f32, 1.0),
            mapping.row_px(part.y + part.h),
        );
        d.draw_rectangle(
            from.0,
            from.1,
            to.0 - from.0,
            to.1 - from.1,
            faded_tint(bridge_rgb(part.material)),
        );
    }
}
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
        DecorForm::Skull => SpriteId::DecorSkull,
        DecorForm::Ribs => SpriteId::DecorRibs,
        DecorForm::Pickaxe => SpriteId::DecorPickaxe,
        DecorForm::Shovel => SpriteId::DecorShovel,
        DecorForm::Barrel => SpriteId::DecorBarrel,
        DecorForm::BrokenCrate => SpriteId::DecorBrokenCrate,
        DecorForm::Urn => SpriteId::DecorUrn,
        DecorForm::Helmet => SpriteId::DecorHelmet,
        DecorForm::Campfire => SpriteId::DecorCampfire,
        DecorForm::Fossil => SpriteId::DecorFossil,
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
        Some(DecorForm::Bones | DecorForm::Skull | DecorForm::Ribs) => &['B', 'C'],
        Some(DecorForm::Pickaxe | DecorForm::Shovel | DecorForm::Helmet) => &['n', 'p'],
        Some(DecorForm::Barrel | DecorForm::BrokenCrate) => &['p', 'q'],
        Some(DecorForm::Urn) => &['c', 'r'],
        Some(DecorForm::Campfire) => &['g', 'q'],
        Some(DecorForm::Fossil) => &['d', 'e'],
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
        let tint = faded_tint([u8::MAX; 3]);
        if sprite.tilt == 0 {
            image.draw_scaled(d, at, 1.0, tint);
        } else {
            let size = (image.width(), image.height());
            let (dest, pivot) = leaning_place(at, size, mapping.scale);
            let lean = (pivot, f32::from(sprite.tilt));
            image.draw_about(d, size.1, dest, lean, false, tint);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faded_tint_is_premultiplied() {
        assert_eq!(faded_tint([255, 255, 255]), Color::new(153, 153, 153, 153));
        assert_eq!(faded_tint([100, 50, 0]), Color::new(60, 30, 0, 153));
    }

    #[test]
    fn faded_scenery_keeps_an_opaque_target_opaque() {
        let source = faded_tint([255, 255, 255]).a;
        let kept = u32::from(u8::MAX) * u32::from(u8::MAX - source);
        let alpha = u32::from(source) + (kept + 127) / u32::from(u8::MAX);
        assert_eq!(alpha, u32::from(u8::MAX));
    }

    #[test]
    fn leaning_decor_pivots_on_its_base_and_sinks_one_cell() {
        let (dest, pivot) = leaning_place(Vector2::new(10.0, 20.0), (7, 8), 1);
        assert_eq!((pivot.x, pivot.y), (3.5, 8.0));
        assert_eq!(
            (dest.x, dest.y, dest.width, dest.height),
            (13.5, 29.0, 7.0, 8.0)
        );
    }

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
            DecorForm::Skull,
            DecorForm::Ribs,
            DecorForm::Pickaxe,
            DecorForm::Shovel,
            DecorForm::Barrel,
            DecorForm::BrokenCrate,
            DecorForm::Urn,
            DecorForm::Helmet,
            DecorForm::Campfire,
            DecorForm::Fossil,
        ] {
            assert!(sprite_for(form).name().starts_with("decor_"));
        }
    }
}
