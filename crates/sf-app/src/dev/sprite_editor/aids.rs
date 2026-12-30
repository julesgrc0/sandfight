use super::SpriteEditor;
use sf_assets::Pixel;

pub const MAX_ONION: u8 = 3;
pub const MIN_OPACITY: u8 = 10;
pub const MAX_OPACITY: u8 = 80;
const OPACITY_STEP: u8 = 10;
const DEFAULT_OPACITY: u8 = 40;

pub fn next_opacity(opacity: u8) -> u8 {
    if opacity >= MAX_OPACITY {
        MIN_OPACITY
    } else {
        opacity + OPACITY_STEP
    }
}

pub fn next_reach(reach: u8) -> u8 {
    reach % MAX_ONION + 1
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Onion {
    pub on: bool,
    pub reach: u8,
    pub opacity: u8,
    pub looped: bool,
}

impl Default for Onion {
    fn default() -> Onion {
        Onion {
            on: false,
            reach: 1,
            opacity: DEFAULT_OPACITY,
            looped: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Before,
    After,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OnionLayer {
    pub frame: usize,
    pub side: Side,
    pub alpha: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reference {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<Pixel>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Backdrop {
    #[default]
    Checker,
    Sky,
    Earth,
    Black,
    White,
}

impl Backdrop {
    pub fn next(self) -> Backdrop {
        match self {
            Backdrop::Checker => Backdrop::Sky,
            Backdrop::Sky => Backdrop::Earth,
            Backdrop::Earth => Backdrop::Black,
            Backdrop::Black => Backdrop::White,
            Backdrop::White => Backdrop::Checker,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Backdrop::Checker => "Damier",
            Backdrop::Sky => "Ciel",
            Backdrop::Earth => "Terre",
            Backdrop::Black => "Noir",
            Backdrop::White => "Blanc",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Aids {
    pub onion: Onion,
    pub reference: Option<Reference>,
    pub reference_opacity: u8,
    pub difference: bool,
    pub backdrop: Backdrop,
}

impl Default for Aids {
    fn default() -> Aids {
        Aids {
            onion: Onion::default(),
            reference: None,
            reference_opacity: DEFAULT_OPACITY,
            difference: false,
            backdrop: Backdrop::default(),
        }
    }
}

impl SpriteEditor {
    pub fn aids(&self) -> &Aids {
        &self.aids
    }

    pub fn set_onion(&mut self, onion: Onion) {
        self.aids.onion = Onion {
            reach: onion.reach.clamp(1, MAX_ONION),
            opacity: onion.opacity.clamp(MIN_OPACITY, MAX_OPACITY),
            ..onion
        };
    }

    pub fn set_reference_opacity(&mut self, opacity: u8) {
        self.aids.reference_opacity = opacity.clamp(MIN_OPACITY, MAX_OPACITY);
    }

    pub fn toggle_reference(&mut self) {
        self.aids.reference = match self.aids.reference {
            Some(_) => None,
            None => {
                let sprite = self.sprite();
                Some(Reference {
                    width: sprite.width,
                    height: sprite.height,
                    pixels: sprite.frames[self.frame].clone(),
                })
            }
        };
    }

    pub fn toggle_difference(&mut self) {
        self.aids.difference = !self.aids.difference;
    }

    pub fn set_backdrop(&mut self, backdrop: Backdrop) {
        self.aids.backdrop = backdrop;
    }

    fn neighbour(&self, offset: i32) -> Option<usize> {
        let count = self.frame_count() as i32;
        let wanted = self.frame as i32 + offset;
        if self.aids.onion.looped {
            Some(wanted.rem_euclid(count) as usize)
        } else {
            (0..count).contains(&wanted).then_some(wanted as usize)
        }
    }

    pub fn onion_layers(&self) -> Vec<OnionLayer> {
        let onion = self.aids.onion;
        let mut layers: Vec<OnionLayer> = Vec::new();
        if !onion.on {
            return layers;
        }
        for distance in 1..=onion.reach {
            let alpha = u32::from(onion.opacity) * 255 * u32::from(onion.reach - distance + 1)
                / (100 * u32::from(onion.reach));
            for (side, sign) in [(Side::Before, -1), (Side::After, 1)] {
                let Some(frame) = self.neighbour(sign * i32::from(distance)) else {
                    continue;
                };
                if frame != self.frame && layers.iter().all(|layer| layer.frame != frame) {
                    layers.push(OnionLayer {
                        frame,
                        side,
                        alpha: alpha as u8,
                    });
                }
            }
        }
        layers.sort_by_key(|layer| layer.alpha);
        layers
    }

    pub fn changed_cells(&self) -> Vec<(i32, i32)> {
        if !self.aids.difference {
            return Vec::new();
        }
        let Some(previous) = self.neighbour(-1) else {
            return Vec::new();
        };
        let sprite = self.sprite();
        let width = sprite.width as usize;
        sprite.frames[self.frame]
            .iter()
            .zip(&sprite.frames[previous])
            .enumerate()
            .filter(|(_, (now, before))| now != before)
            .map(|(index, _)| ((index % width) as i32, (index / width) as i32))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_assets::{SpriteFile, parse_sprites};

    fn editor() -> SpriteEditor {
        let sprites =
            parse_sprites("sprite dot 2 1 4\nk.\nkk\n.k\n..\nsprite tiny 1 1 1\nw\n").unwrap();
        SpriteEditor::new(vec![SpriteFile {
            path: "data/sprites/test.sfs",
            sprites,
        }])
    }

    fn layers(editor: &SpriteEditor) -> Vec<(usize, Side, u8)> {
        editor
            .onion_layers()
            .into_iter()
            .map(|layer| (layer.frame, layer.side, layer.alpha))
            .collect()
    }

    #[test]
    fn onion_layers_go_from_the_farthest_to_the_nearest() {
        let mut editor = editor();
        assert!(editor.onion_layers().is_empty());
        editor.set_onion(Onion {
            on: true,
            reach: 2,
            opacity: 40,
            looped: false,
        });
        editor.set_frame(2);
        assert_eq!(
            layers(&editor),
            [
                (0, Side::Before, 51),
                (1, Side::Before, 102),
                (3, Side::After, 102)
            ]
        );
    }

    #[test]
    fn a_looped_onion_wraps_without_repeating_a_frame() {
        let mut editor = editor();
        editor.set_onion(Onion {
            on: true,
            reach: 3,
            opacity: 80,
            looped: true,
        });
        let shown = layers(&editor);
        let frames: Vec<usize> = shown.iter().map(|layer| layer.0).collect();
        assert_eq!(frames, [2, 3, 1]);
        assert_eq!(shown[1].1, Side::Before);
        assert_eq!(shown[2].1, Side::After);
    }

    #[test]
    fn onion_settings_stay_in_their_bounds() {
        let mut editor = editor();
        editor.set_onion(Onion {
            on: true,
            reach: 9,
            opacity: 5,
            looped: false,
        });
        assert_eq!(
            (editor.aids().onion.reach, editor.aids().onion.opacity),
            (3, 10)
        );
        assert_eq!(next_opacity(10), 20);
        assert_eq!(next_opacity(80), 10);
        assert_eq!(next_reach(3), 1);
    }

    #[test]
    fn changed_cells_compare_with_the_previous_frame() {
        let mut editor = editor();
        assert!(editor.changed_cells().is_empty());
        editor.toggle_difference();
        assert_eq!(editor.changed_cells(), [(0, 0)]);
        editor.set_frame(1);
        assert_eq!(editor.changed_cells(), [(1, 0)]);
        editor.set_frame(0);
        editor.set_onion(Onion {
            looped: false,
            ..editor.aids().onion
        });
        assert!(editor.changed_cells().is_empty());
    }

    #[test]
    fn the_reference_keeps_its_picture_after_changing_sprite() {
        let mut editor = editor();
        editor.toggle_reference();
        let kept = editor.aids().reference.clone().unwrap();
        assert_eq!((kept.width, kept.height), (2, 1));
        editor.open(0, 1);
        assert_eq!(editor.aids().reference, Some(kept));
        editor.toggle_reference();
        assert_eq!(editor.aids().reference, None);
    }

    #[test]
    fn aids_never_reach_the_saved_pixels() {
        let mut editor = editor();
        let before = editor.file_text(0).unwrap();
        editor.set_onion(Onion {
            on: true,
            reach: 3,
            opacity: 80,
            looped: true,
        });
        editor.toggle_reference();
        editor.toggle_difference();
        editor.set_backdrop(Backdrop::Earth);
        editor.set_frame(2);
        editor.onion_layers();
        editor.changed_cells();
        assert_eq!(editor.file_text(0).unwrap(), before);
        assert!(!editor.is_dirty());
    }

    #[test]
    fn backdrops_cycle_through_the_five_choices() {
        let mut backdrop = Backdrop::default();
        let mut seen = Vec::new();
        loop {
            seen.push(backdrop.label());
            backdrop = backdrop.next();
            if backdrop == Backdrop::default() {
                break;
            }
        }
        assert_eq!(seen, ["Damier", "Ciel", "Terre", "Noir", "Blanc"]);
    }
}
