use crate::dev::sprite_view::{bounds, split_row};
use crate::layout::Rect;
use crate::menu_plan::MenuMetrics;
use crate::theme::theme;
use crate::ui::UiResources;
use crate::widget_style::Emphasis;
use raylib::prelude::*;

pub const LINK_QUESTION: &str = "Rejoindre un autre salon ? Vous quitterez la partie en cours.";
pub const LINK_QUESTION_JOIN: &str = "Rejoindre";
pub const LINK_QUESTION_STAY: &str = "Rester";

const DIALOG_WIDTH: i32 = 280;
const VEIL: Color = Color::new(0, 0, 0, 150);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChoiceLayout {
    pub card: Rect,
    pub title: Rect,
    pub buttons: Vec<Rect>,
}

pub fn choice_layout(
    screen: (i32, i32),
    scale: i32,
    title_height: i32,
    button_height: i32,
    count: i32,
) -> ChoiceLayout {
    let pad = 6 * scale;
    let gap = 2 * scale;
    let width = (DIALOG_WIDTH * scale).min(screen.0 - 2 * pad);
    let height = 2 * pad + title_height + gap + button_height;
    let card = Rect {
        x: (screen.0 - width) / 2,
        y: (screen.1 - height) / 2,
        w: width,
        h: height,
    };
    let title = Rect {
        x: card.x + pad,
        y: card.y + pad,
        w: width - 2 * pad,
        h: title_height,
    };
    let area = Rect {
        x: title.x,
        y: title.y + title_height + gap,
        w: title.w,
        h: button_height,
    };
    ChoiceLayout {
        card,
        title,
        buttons: split_row(area, count, gap),
    }
}

pub fn link_question_layout(screen: (i32, i32), metrics: &MenuMetrics, text: i32) -> ChoiceLayout {
    let scale = metrics.scale;
    let title = 2 * text + 4 * scale;
    let button = (text + 6 * scale).max(metrics.button() * scale);
    choice_layout(screen, scale, title, button, 2)
}

pub(crate) fn draw_choice_dialog<T: Copy>(
    d: &mut impl RaylibDraw,
    ui: &mut UiResources,
    screen: (i32, i32),
    scale: i32,
    layout: &ChoiceLayout,
    title: &str,
    choices: &[(&str, T, Emphasis)],
) -> Option<T> {
    d.draw_rectangle(0, 0, screen.0, screen.1, VEIL);
    ui.draw_card(d, &layout.card);
    ui.draw_centered(d, title, &layout.title, scale, theme().text);
    let mut picked = None;
    for (rect, (label, choice, emphasis)) in layout.buttons.iter().zip(choices) {
        if ui.press(d, bounds(rect), (label, None), *emphasis, true) {
            picked = Some(*choice);
        }
    }
    picked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::ui_scale;

    fn inside(rect: &Rect, outer: &Rect) -> bool {
        rect.x >= outer.x
            && rect.y >= outer.y
            && rect.x + rect.w <= outer.x + outer.w
            && rect.y + rect.h <= outer.y + outer.h
    }

    #[test]
    fn the_link_question_fits_the_screen() {
        for screen in [(568, 320), (844, 390), (800, 600), (1280, 720)] {
            for coarse in [true, false] {
                let scale = ui_scale(screen, coarse);
                let metrics = MenuMetrics { scale, coarse };
                let layout = link_question_layout(screen, &metrics, 10 * scale);
                let whole = Rect {
                    x: 0,
                    y: 0,
                    w: screen.0,
                    h: screen.1,
                };
                assert!(inside(&layout.card, &whole), "{screen:?} {layout:?}");
                assert_eq!(layout.buttons.len(), 2);
                assert!(inside(&layout.title, &layout.card));
                for button in &layout.buttons {
                    assert!(inside(button, &layout.card), "{screen:?}");
                    assert!(button.y >= layout.title.y + layout.title.h);
                    assert!(button.h >= metrics.button() * scale);
                }
                assert!(!layout.buttons[0].intersects(&layout.buttons[1]));
            }
        }
    }
}
