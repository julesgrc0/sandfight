use super::SpriteView;
use super::canvas::{draw_checker, pixel_color};
use super::layout::{AID_COUNT, SpriteLayout, bounds, help_layout};
use crate::dev::sprite_editor::{Backdrop, Onion, Side, SpriteEditor, next_opacity, next_reach};
use crate::gfx::color;
use crate::input::FrameInput;
use crate::layout::Rect;
use crate::theme::theme;
use crate::ui::UiResources;
use crate::widget_style::Emphasis;
use raylib::prelude::*;
use sf_assets::{Icon, Pixel, Rgba, Team, palette_color};

const BEFORE_TINT: (u8, u8, u8) = (230, 50, 50);
const AFTER_TINT: (u8, u8, u8) = (60, 110, 240);
const DIFFERENCE_SHADE: Color = Color::new(255, 0, 220, 255);
const TINT_SHARE: u32 = 65;

pub(super) const HELP: [(&str, &str); 23] = [
    ("B", "Pinceau"),
    ("E", "Gomme"),
    ("G", "Remplissage"),
    ("L", "Ligne"),
    ("R", "Rectangle"),
    ("O", "Ellipse"),
    ("S", "Sélection"),
    ("I", "Pipette"),
    ("Clic droit", "Prendre la couleur"),
    ("Molette", "Zoom"),
    ("Espace+glisser", "Déplacer la vue"),
    ("0", "Recadrer"),
    ("H", "Grille et repère"),
    ("N", "Pelure d'oignon"),
    ("F1", "Aide"),
    ("Espace", "Lecture ou pause"),
    ("Flèches", "Image ou sélection"),
    ("Alt+flèches", "Décaler le dessin"),
    ("Suppr", "Effacer"),
    ("Maj", "Contraindre la forme"),
    ("Ctrl+Z, Ctrl+Y", "Annuler, rétablir"),
    ("Ctrl+C, X, V", "Copier, couper, coller"),
    ("Ctrl+S", "Enregistrer"),
];

fn backdrop_color(backdrop: Backdrop) -> Option<Rgba> {
    match backdrop {
        Backdrop::Checker => None,
        Backdrop::Sky => palette_color('u'),
        Backdrop::Earth => palette_color('q'),
        Backdrop::Black => Some(Rgba::hex(0x000000)),
        Backdrop::White => Some(Rgba::hex(0xffffff)),
    }
}

pub(super) fn draw_backdrop(d: &mut impl RaylibDraw, rect: &Rect, cell: i32, backdrop: Backdrop) {
    match backdrop_color(backdrop) {
        Some(plain) => d.draw_rectangle(rect.x, rect.y, rect.w, rect.h, color(plain)),
        None => draw_checker(d, rect, cell),
    }
}

fn tinted(rgba: Rgba, side: Side, alpha: u8) -> Color {
    let tint = match side {
        Side::Before => BEFORE_TINT,
        Side::After => AFTER_TINT,
    };
    let mixed = |from: u8, to: u8| {
        ((u32::from(from) * (100 - TINT_SHARE) + u32::from(to) * TINT_SHARE) / 100) as u8
    };
    Color::new(
        mixed(rgba.r, tint.0),
        mixed(rgba.g, tint.1),
        mixed(rgba.b, tint.2),
        alpha,
    )
}

struct Layer<'a> {
    pixels: &'a [Pixel],
    width: u32,
    origin: (i32, i32),
    zoom: i32,
    team: Team,
}

impl Layer<'_> {
    fn draw(&self, d: &mut impl RaylibDraw, shade: impl Fn(Rgba) -> Color) {
        for (index, pixel) in self.pixels.iter().enumerate() {
            if let Some(rgba) = pixel_color(*pixel, self.team) {
                let x = (index as u32 % self.width) as i32;
                let y = (index as u32 / self.width) as i32;
                d.draw_rectangle(
                    self.origin.0 + x * self.zoom,
                    self.origin.1 + y * self.zoom,
                    self.zoom,
                    self.zoom,
                    shade(rgba),
                );
            }
        }
    }
}

impl SpriteView {
    pub fn close_help(&mut self) -> bool {
        std::mem::take(&mut self.help)
    }

    pub(super) fn toggle_onion(editor: &mut SpriteEditor) {
        let onion = editor.aids().onion;
        editor.set_onion(Onion {
            on: !onion.on,
            ..onion
        });
    }

    pub(super) fn draw_underlay(
        &self,
        d: &mut impl RaylibDraw,
        editor: &SpriteEditor,
        origin: (i32, i32),
        zoom: i32,
    ) {
        let sprite = editor.sprite();
        let team = self.team();
        let aids = editor.aids();
        if let Some(reference) = &aids.reference {
            let offset = (
                (sprite.width as i32 - reference.width as i32) / 2,
                (sprite.height as i32 - reference.height as i32) / 2,
            );
            let alpha = (u32::from(aids.reference_opacity) * 255 / 100) as u8;
            Layer {
                pixels: &reference.pixels,
                width: reference.width,
                origin: (origin.0 + offset.0 * zoom, origin.1 + offset.1 * zoom),
                zoom,
                team,
            }
            .draw(d, |rgba| Color::new(rgba.r, rgba.g, rgba.b, alpha));
        }
        for layer in editor.onion_layers() {
            Layer {
                pixels: &sprite.frames[layer.frame],
                width: sprite.width,
                origin,
                zoom,
                team,
            }
            .draw(d, |rgba| tinted(rgba, layer.side, layer.alpha));
        }
    }

    pub(super) fn draw_difference(
        d: &mut impl RaylibDraw,
        editor: &SpriteEditor,
        origin: (i32, i32),
        zoom: i32,
        scale: i32,
    ) {
        for (x, y) in editor.changed_cells() {
            let cell = Rect {
                x: origin.0 + x * zoom,
                y: origin.1 + y * zoom,
                w: zoom,
                h: zoom,
            };
            d.draw_rectangle_lines_ex(bounds(&cell), scale.min(zoom) as f32, DIFFERENCE_SHADE);
        }
    }

    fn apply_aid(&mut self, editor: &mut SpriteEditor, aid: usize) {
        let aids = editor.aids();
        let onion = aids.onion;
        let backdrop = aids.backdrop;
        let reference_opacity = aids.reference_opacity;
        match aid {
            0 => self.help = true,
            1 => editor.set_backdrop(backdrop.next()),
            2 => Self::toggle_onion(editor),
            3 => editor.set_onion(Onion {
                reach: next_reach(onion.reach),
                ..onion
            }),
            4 => editor.set_onion(Onion {
                opacity: next_opacity(onion.opacity),
                ..onion
            }),
            5 => editor.set_onion(Onion {
                looped: !onion.looped,
                ..onion
            }),
            6 => editor.toggle_reference(),
            7 => editor.set_reference_opacity(next_opacity(reference_opacity)),
            _ => editor.toggle_difference(),
        }
    }

    pub(super) fn draw_aids(
        &mut self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        editor: &mut SpriteEditor,
        input: &FrameInput,
        layout: &SpriteLayout,
    ) -> Option<(Rect, &'static str)> {
        let mut hint = None;
        let aids = editor.aids();
        let reach = format!("{} im.", aids.onion.reach);
        let opacity = format!("{} %", aids.onion.opacity);
        let reference_opacity = format!("{} %", aids.reference_opacity);
        let faces: [(&str, Option<Icon>, bool, &'static str); AID_COUNT] = [
            ("", Some(Icon::Info), false, "Aide (F1)"),
            (
                aids.backdrop.label(),
                None,
                false,
                "Fond du plan et de l'aperçu",
            ),
            ("", Some(Icon::Eye), aids.onion.on, "Pelure d'oignon (N)"),
            (&reach, None, false, "Pelure : images avant et après"),
            (&opacity, None, false, "Pelure : opacité"),
            (
                "",
                Some(Icon::Refresh),
                aids.onion.looped,
                "Pelure et différence en boucle",
            ),
            (
                "Réf.",
                None,
                aids.reference.is_some(),
                "Garder cette image en référence",
            ),
            (&reference_opacity, None, false, "Référence : opacité"),
            (
                "Diff.",
                None,
                aids.difference,
                "Entourer les pixels changés",
            ),
        ];
        let mut pressed = None;
        for (index, (rect, (label, icon, active, name))) in
            layout.aids.iter().zip(faces).enumerate()
        {
            let emphasis = if active {
                Emphasis::Selected
            } else {
                Emphasis::Normal
            };
            if ui.press(d, bounds(rect), (label, icon), emphasis, true) {
                pressed = Some(index);
            }
            if rect.contains(input.mouse) {
                hint = Some((*rect, name));
            }
        }
        if let Some(aid) = pressed {
            self.apply_aid(editor, aid);
        }
        hint
    }

    pub(super) fn draw_help(
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        screen: (i32, i32),
        scale: i32,
    ) {
        let layout = help_layout(screen, scale, ui.text_size(scale), HELP.len());
        ui.draw_card(d, &layout.card);
        ui.draw_centered(d, "Raccourcis", &layout.title, scale, theme().accent);
        for ((keys, label), (key, action)) in layout.rows.iter().zip(HELP) {
            for (rect, text, tint) in [(keys, key, theme().text_dim), (label, action, theme().text)]
            {
                let shown = Self::clipped(ui, text, rect.w, scale);
                ui.draw_text(d, &shown, (rect.x, rect.y), scale, tint);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dev::sprite_view::toolbar::TOOLS;

    #[test]
    fn the_help_names_every_tool_shortcut() {
        for (_, key, ..) in TOOLS {
            assert!(
                HELP.iter().any(|(keys, _)| *keys == key.name()),
                "{}",
                key.name()
            );
        }
        for key in ["N", "F1", "H", "0"] {
            assert!(HELP.iter().any(|(keys, _)| *keys == key), "{key}");
        }
    }
}
