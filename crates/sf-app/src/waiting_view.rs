use crate::layout::Rect;
use crate::theme::theme;
use crate::time_view::draw_panel;
use crate::ui::UiResources;
use raylib::prelude::*;
use sf_lang::{fill, tr};

pub fn waiting_label(name: &str) -> String {
    fill(tr("Attente de {0}"), &[&name])
}

pub fn draw_waiting(
    d: &mut impl RaylibDraw,
    ui: &UiResources,
    rect: &Rect,
    name: &str,
    scale: i32,
) {
    draw_panel(d, rect, theme().accent, scale);
    ui.draw_centered(d, &waiting_label(name), rect, scale, theme().text);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::ui_scale;
    use crate::safe_layout::{NOTCHES, SAFE_SCREENS, SafeScreen};
    use sf_assets::{FONT_CHARS, Font};
    use sf_session::MAX_NAME_CHARS;

    #[test]
    fn the_waiting_label_fits_every_screen() {
        assert_eq!(waiting_label("Alix"), "Attente de Alix");
        let font = Font::load();
        let widest = FONT_CHARS
            .chars()
            .filter(|letter| letter.is_alphabetic())
            .max_by_key(|&letter| font.advance(letter))
            .unwrap();
        let name: String = std::iter::repeat_n(widest, MAX_NAME_CHARS).collect();
        let width = font.measure(&waiting_label(&name)).0 as i32;
        let large = [(640, 360), (1280, 720), (2560, 1440)];
        for screen in SAFE_SCREENS.into_iter().chain(large) {
            for insets in NOTCHES {
                for coarse in [false, true] {
                    let scale = ui_scale(screen, coarse);
                    let prompt = SafeScreen::new(screen, insets, scale).prompt();
                    assert!(
                        width * scale <= prompt.w - 4 * scale,
                        "{screen:?} {insets:?} {coarse}"
                    );
                }
            }
        }
    }
}
