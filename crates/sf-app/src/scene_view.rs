use crate::scenery_view::{SceneryMapping, SceneryView};
use crate::ui::rgba_texture;
use raylib::prelude::*;
use sf_assets::{Rgba, RgbaImage, SpriteId, palette_color};
use sf_game::{
    BuildingInterior, BuildingKind, DecorForm, DecorSprite, MapScene, Season, decor_look,
};

pub const INTERIOR_DIM: f32 = 0.45;
pub const FADE_SECONDS: f32 = 0.25;
const VIEW_MARGIN: i32 = 8;
const PLANK_WIDTH: i32 = 4;
const PLANK_TONES: [Rgba; 3] = [
    Rgba::hex(0x8a6340),
    Rgba::hex(0x7a5736),
    Rgba::hex(0x96704a),
];
const PLANK_SEAM: Rgba = Rgba::hex(0x4d3720);
const PLANK_NAIL: Rgba = Rgba::hex(0xb89466);
const BRICK_HEIGHT: i32 = 3;
const BRICK_WIDTH: i32 = 6;
const BRICK_TONES: [Rgba; 2] = [Rgba::hex(0x45454f), Rgba::hex(0x3d3d47)];
const BRICK_SEAM: Rgba = Rgba::hex(0x2c2c34);

#[derive(Clone, Debug, Default)]
pub struct InteriorFade {
    current: Option<usize>,
    level: f32,
}

impl InteriorFade {
    pub fn new() -> InteriorFade {
        InteriorFade::default()
    }

    pub fn reset(&mut self) {
        *self = InteriorFade::default();
    }

    pub fn update(&mut self, dt: f32, inside: Option<usize>) {
        let step = dt.max(0.0) / FADE_SECONDS;
        if inside != self.current {
            self.level = (self.level - step).max(0.0);
            if self.level <= 0.0 {
                self.current = inside;
            }
        }
        if inside.is_some() && inside == self.current {
            self.level = (self.level + step).min(1.0);
        }
    }

    pub fn dim(&self) -> Option<(usize, f32)> {
        self.current
            .filter(|_| self.level > 0.0)
            .map(|index| (index, self.level * INTERIOR_DIM))
    }
}

pub fn back_wall_color(kind: BuildingKind, x: i32, y: i32) -> Rgba {
    match kind {
        BuildingKind::House | BuildingKind::Hut => {
            let column = x.rem_euclid(PLANK_WIDTH);
            if column == 0 {
                PLANK_SEAM
            } else if column == 2 && y.rem_euclid(6) == 1 {
                PLANK_NAIL
            } else {
                PLANK_TONES
                    [(x.div_euclid(PLANK_WIDTH)).rem_euclid(PLANK_TONES.len() as i32) as usize]
            }
        }
        BuildingKind::Bunker => {
            let row = y.div_euclid(BRICK_HEIGHT);
            let shift = if row.rem_euclid(2) == 0 {
                0
            } else {
                BRICK_WIDTH / 2
            };
            let column = (x + shift).rem_euclid(BRICK_WIDTH);
            if y.rem_euclid(BRICK_HEIGHT) == 0 || column == 0 {
                BRICK_SEAM
            } else {
                let brick = (x + shift).div_euclid(BRICK_WIDTH) + row;
                BRICK_TONES[brick.rem_euclid(BRICK_TONES.len() as i32) as usize]
            }
        }
    }
}

pub fn back_wall_image(interior: &BuildingInterior) -> RgbaImage {
    let rect = interior.rect;
    let mut image = RgbaImage::new(rect.width() as u32, rect.height() as u32);
    for y in rect.min_y..=rect.max_y {
        for x in rect.min_x..=rect.max_x {
            if interior.back_wall_at(x, y) {
                image.set(
                    (x - rect.min_x) as u32,
                    (y - rect.min_y) as u32,
                    back_wall_color(interior.kind, x, y),
                );
            }
        }
    }
    image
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
    }
}

pub fn dust_palette(sprite: &DecorSprite, season: Option<Season>) -> Vec<Rgba> {
    let keys: &[char] = match decor_look(sprite, season).map(|look| look.form) {
        Some(DecorForm::Flower) => &['l', 'y', 'G'],
        Some(DecorForm::Bush | DecorForm::Reed | DecorForm::Cactus) => &['G', 'H'],
        Some(DecorForm::Mushroom) => &['l', 'B'],
        Some(DecorForm::LeafPile) => &['z', 'y', 't'],
        Some(DecorForm::DryGrass) => &['d', 'e'],
        Some(DecorForm::Pebble) | None => &['g', 'h', 'i'],
    };
    keys.iter().filter_map(|&key| palette_color(key)).collect()
}

#[derive(Default)]
pub struct BuildingTextures {
    textures: Vec<Texture2D>,
    revision: Option<u32>,
}

impl BuildingTextures {
    pub fn invalidate(&mut self) {
        self.revision = None;
    }

    pub fn sync(&mut self, rl: &mut RaylibHandle, thread: &RaylibThread, scene: &MapScene) {
        if self.revision == Some(scene.revision()) {
            return;
        }
        self.revision = Some(scene.revision());
        self.textures = scene
            .interiors()
            .iter()
            .map(|interior| rgba_texture(rl, thread, &back_wall_image(interior)))
            .collect();
    }

    pub fn draw(&self, d: &mut impl RaylibDraw, mapping: &SceneryMapping, scene: &MapScene) {
        for (interior, texture) in scene.interiors().iter().zip(&self.textures) {
            if !visible(mapping, interior) {
                continue;
            }
            d.draw_texture_pro(
                texture,
                Rectangle::new(0.0, 0.0, texture.width as f32, texture.height as f32),
                Rectangle::new(
                    mapping.column_px(interior.rect.min_x as f32, 1.0) as f32,
                    mapping.row_px(interior.rect.min_y) as f32,
                    (texture.width * mapping.scale) as f32,
                    (texture.height * mapping.scale) as f32,
                ),
                Vector2::zero(),
                0.0,
                Color::WHITE,
            );
        }
    }
}

fn visible(mapping: &SceneryMapping, interior: &BuildingInterior) -> bool {
    let origin = mapping.origin_cell;
    interior.outer.max_x >= origin.0
        && interior.outer.min_x <= origin.0 + mapping.size_cells.0
        && interior.outer.max_y >= origin.1
        && interior.outer.min_y <= origin.1 + mapping.size_cells.1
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
        let Some(texture) = view.sprite_texture(sprite_for(look.form), usize::from(look.frame))
        else {
            continue;
        };
        d.draw_texture(
            texture,
            mapping.column_px((sprite.x - texture.width() / 2) as f32, 1.0),
            mapping.row_px(sprite.y - texture.height()),
            Color::WHITE,
        );
    }
}

pub fn draw_dim(
    d: &mut impl RaylibDraw,
    mapping: &SceneryMapping,
    scene: &MapScene,
    dim: Option<(usize, f32)>,
) {
    let Some((index, alpha)) = dim else {
        return;
    };
    let Some(interior) = scene.interiors().get(index) else {
        return;
    };
    let tint = Color::new(0, 0, 0, (alpha * 255.0) as u8);
    let outer = interior.outer;
    let body_top = outer.min_y + interior.roof_rows;
    let left = mapping.column_px(outer.min_x as f32, 1.0);
    d.draw_rectangle(
        left,
        mapping.row_px(body_top),
        outer.width() * mapping.scale,
        (outer.max_y - body_top + 1) * mapping.scale,
        tint,
    );
    for row in 0..interior.roof_rows {
        let y = body_top - 1 - row;
        d.draw_rectangle(
            mapping.column_px((outer.min_x + 2 * row) as f32, 1.0),
            mapping.row_px(y),
            (outer.width() - 4 * row) * mapping.scale,
            mapping.scale,
            tint,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_core::IRect;

    fn scene_with_house() -> MapScene {
        let rect = IRect::new(10, 10, 19, 19);
        let outer = IRect::new(8, 6, 21, 20);
        let interior = BuildingInterior::new(BuildingKind::House, rect, outer, 3, vec![true; 100]);
        MapScene::default().with_interiors(vec![interior])
    }

    fn dim_of(fade: &InteriorFade) -> f32 {
        fade.dim().map_or(0.0, |(_, alpha)| alpha)
    }

    #[test]
    fn interior_dims_when_the_followed_unit_is_inside() {
        let scene = scene_with_house();
        let mut fade = InteriorFade::new();
        let inside = scene.interior_at(15, 15);
        assert_eq!(inside, Some(0));
        fade.update(0.0, inside);
        assert_eq!(dim_of(&fade), 0.0);
        fade.update(FADE_SECONDS / 2.0, inside);
        let half = dim_of(&fade);
        assert!(half > 0.0 && half < INTERIOR_DIM);
        fade.update(FADE_SECONDS, inside);
        assert!((dim_of(&fade) - INTERIOR_DIM).abs() < 1e-6);
        let outside = scene.interior_at(40, 15);
        fade.update(FADE_SECONDS / 2.0, outside);
        assert!(dim_of(&fade) < INTERIOR_DIM);
        fade.update(FADE_SECONDS, outside);
        assert_eq!(dim_of(&fade), 0.0);
        assert_eq!(fade.dim(), None);
    }

    #[test]
    fn back_wall_follows_the_mask() {
        let mut scene = scene_with_house();
        scene.explode(12, 12, 2);
        let image = back_wall_image(&scene.interiors()[0]);
        assert_eq!(image.get(2, 2).a, 0);
        assert_eq!(image.get(9, 9).a, 255);
    }

    #[test]
    fn plank_walls_are_readable_brown_without_black() {
        for kind in [BuildingKind::House, BuildingKind::Hut] {
            let mut colors: Vec<Rgba> = Vec::new();
            for y in 0..8 {
                for x in 0..16 {
                    let color = back_wall_color(kind, x, y);
                    if !colors.contains(&color) {
                        colors.push(color);
                    }
                }
            }
            assert!(colors.len() >= 3);
            for color in colors {
                assert!(color.r > color.g && color.g > color.b, "{color:?}");
                assert!(color.r >= 0x48, "{color:?}");
            }
        }
    }

    #[test]
    fn back_wall_patterns_have_seams() {
        let planks: Vec<Rgba> = (0..8)
            .map(|x| back_wall_color(BuildingKind::House, x, 0))
            .collect();
        assert!(planks.contains(&PLANK_SEAM));
        let bricks: Vec<Rgba> = (0..12)
            .map(|x| back_wall_color(BuildingKind::Bunker, x, 1))
            .collect();
        assert!(bricks.contains(&BRICK_SEAM));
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
        ] {
            assert!(sprite_for(form).name().starts_with("decor_"));
        }
    }
}
