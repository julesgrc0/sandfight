use crate::theme::Theme;
use sf_assets::Rgba;

pub const SHADOW: Rgba = Rgba::hex(0x000000);
const BORDER: i32 = 2;
const CARD_SHADOW: i32 = 4;

pub fn border(scale: i32) -> i32 {
    BORDER * scale
}

pub fn button_shadow(scale: i32) -> i32 {
    BORDER * scale
}

pub fn card_shadow(scale: i32) -> i32 {
    if scale <= 1 {
        CARD_SHADOW / 2
    } else {
        CARD_SHADOW * scale
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WidgetState {
    Idle,
    Hover,
    Pressed,
    Disabled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emphasis {
    Normal,
    Primary,
    Selected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ButtonLook {
    pub fill: Rgba,
    pub border: Rgba,
    pub text: Rgba,
    pub shadow: i32,
    pub offset: i32,
}

pub fn button_look(
    state: WidgetState,
    emphasis: Emphasis,
    scale: i32,
    colors: &Theme,
) -> ButtonLook {
    let shadow = button_shadow(scale);
    let (fill, text) = match (state, emphasis) {
        (WidgetState::Disabled, _) => (colors.button, colors.text_dim),
        (WidgetState::Pressed, _) | (_, Emphasis::Selected) => {
            (colors.button_pressed, colors.background)
        }
        (_, Emphasis::Primary) => (colors.accent, colors.background),
        (WidgetState::Hover, Emphasis::Normal) => (colors.button_hover, colors.text),
        (WidgetState::Idle, Emphasis::Normal) => (colors.button, colors.text),
    };
    let border = match (state, emphasis) {
        (WidgetState::Hover, Emphasis::Primary) => colors.text,
        (WidgetState::Hover | WidgetState::Pressed, _) => colors.accent,
        _ => colors.background,
    };
    match state {
        WidgetState::Disabled => ButtonLook {
            fill,
            border,
            text,
            shadow: 0,
            offset: 0,
        },
        WidgetState::Pressed => ButtonLook {
            fill,
            border,
            text,
            shadow: 0,
            offset: shadow,
        },
        _ => ButtonLook {
            fill,
            border,
            text,
            shadow,
            offset: 0,
        },
    }
}

pub fn handle_position(track_start: i32, track_length: i32, side: i32, fraction: f32) -> i32 {
    let travel = (track_length - side).max(0) as f32;
    track_start + (travel * fraction.clamp(0.0, 1.0)).round() as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::theme;

    #[test]
    fn card_shadow_is_smaller_at_scale_one() {
        assert_eq!(card_shadow(1), 2);
        assert_eq!(card_shadow(2), 8);
        assert_eq!(card_shadow(3), 12);
        assert_eq!(border(1), 2);
        assert_eq!(border(2), 4);
    }

    #[test]
    fn idle_button_has_a_shadow_and_no_offset() {
        let colors = theme();
        let look = button_look(WidgetState::Idle, Emphasis::Normal, 2, &colors);
        assert_eq!(look.fill, colors.button);
        assert_eq!(look.border, colors.background);
        assert_eq!(look.text, colors.text);
        assert_eq!((look.shadow, look.offset), (4, 0));
    }

    #[test]
    fn hover_uses_the_accent_border_and_hover_fill() {
        let colors = theme();
        let look = button_look(WidgetState::Hover, Emphasis::Normal, 1, &colors);
        assert_eq!(look.fill, colors.button_hover);
        assert_eq!(look.border, colors.accent);
        assert_eq!(look.shadow, 2);
    }

    #[test]
    fn pressed_button_moves_onto_its_shadow() {
        let colors = theme();
        for emphasis in [Emphasis::Normal, Emphasis::Primary, Emphasis::Selected] {
            let look = button_look(WidgetState::Pressed, emphasis, 2, &colors);
            assert_eq!((look.shadow, look.offset), (0, 4));
            assert_eq!(look.fill, colors.button_pressed);
            assert_eq!(look.text, colors.background);
        }
    }

    #[test]
    fn disabled_button_is_dim_and_flat() {
        let colors = theme();
        for emphasis in [Emphasis::Normal, Emphasis::Primary, Emphasis::Selected] {
            let look = button_look(WidgetState::Disabled, emphasis, 2, &colors);
            assert_eq!(look.text, colors.text_dim);
            assert_eq!((look.shadow, look.offset), (0, 0));
        }
    }

    #[test]
    fn primary_and_selected_buttons_keep_their_fill() {
        let colors = theme();
        let primary = button_look(WidgetState::Idle, Emphasis::Primary, 1, &colors);
        assert_eq!(
            (primary.fill, primary.text),
            (colors.accent, colors.background)
        );
        let selected = button_look(WidgetState::Idle, Emphasis::Selected, 1, &colors);
        assert_eq!(selected.fill, colors.button_pressed);
        let hovered = button_look(WidgetState::Hover, Emphasis::Selected, 1, &colors);
        assert_eq!(hovered.border, colors.accent);
    }

    #[test]
    fn selected_options_use_dark_text_on_the_accent_fill() {
        let colors = theme();
        for state in [WidgetState::Idle, WidgetState::Hover, WidgetState::Pressed] {
            let look = button_look(state, Emphasis::Selected, 2, &colors);
            assert_eq!(look.fill, colors.button_pressed);
            assert_eq!(look.text, colors.background);
        }
    }

    #[test]
    fn handle_follows_the_value_inside_the_track() {
        assert_eq!(handle_position(10, 100, 10, 0.0), 10);
        assert_eq!(handle_position(10, 100, 10, 1.0), 100);
        assert_eq!(handle_position(10, 100, 10, 0.5), 55);
        assert_eq!(handle_position(10, 100, 10, 2.0), 100);
        assert_eq!(handle_position(10, 5, 10, 0.5), 10);
    }
}
