use super::*;

pub(super) struct OutlineStyle {
    pub(super) scale: i32,
    pub(super) gap: i32,
    pub(super) tint: Rgba,
    pub(super) outline: Rgba,
}

fn hp_label_fill(team: Rgba) -> Rgba {
    mixed(team, theme().text, 0.35)
}

pub(super) fn hp_label_style(team: Rgba, scale: i32) -> OutlineStyle {
    OutlineStyle {
        scale,
        gap: scale,
        tint: hp_label_fill(team),
        outline: theme().background,
    }
}

pub(crate) fn world_text_scale(interface_scale: i32) -> i32 {
    interface_scale.max(1)
}

fn outline_offsets(gap: i32) -> [(i32, i32); 4] {
    [(-gap, 0), (gap, 0), (0, -gap), (0, gap)]
}

pub(super) fn draw_outlined(
    d: &mut impl RaylibDraw,
    ui: &UiResources,
    text: &str,
    at: (i32, i32),
    style: OutlineStyle,
) {
    for (dx, dy) in outline_offsets(style.gap) {
        ui.draw_text(d, text, (at.0 + dx, at.1 + dy), style.scale, style.outline);
    }
    ui.draw_text(d, text, at, style.scale, style.tint);
}

fn hp_label_top(unit_top: i32, canopy_top: Option<i32>, text_height: i32, gap: i32) -> i32 {
    canopy_top.map_or(unit_top, |canopy| canopy.min(unit_top)) - text_height - gap
}

pub(crate) fn hp_label_rect(
    origin: (i32, i32),
    unit_width: i32,
    canopy_top: Option<i32>,
    (width, height): (i32, i32),
    gap: i32,
) -> ViewRect {
    ViewRect {
        x: origin.0 + unit_width / 2 - width / 2,
        y: hp_label_top(origin.1, canopy_top, height, gap),
        w: width,
        h: height,
    }
}

pub(crate) fn outlined(rect: ViewRect, by: i32) -> ViewRect {
    ViewRect {
        x: rect.x - by,
        y: rect.y - by,
        w: rect.w + 2 * by,
        h: rect.h + 2 * by,
    }
}

impl BattleView {
    pub(crate) fn draw_tag(
        &self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        text: &str,
        at: (i32, i32),
        tint: Rgba,
        scale: i32,
    ) {
        draw_outlined(d, ui, text, at, hp_label_style(tint, scale));
    }

    pub fn hp_labels(&self) -> Ref<'_, [ViewRect]> {
        Ref::map(self.scratch.borrow(), |scratch| scratch.labels.as_slice())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outline_surrounds_text_on_four_sides() {
        assert_eq!(outline_offsets(1), [(-1, 0), (1, 0), (0, -1), (0, 1)]);
        assert_eq!(outline_offsets(3), [(-3, 0), (3, 0), (0, -3), (0, 3)]);
    }

    #[test]
    fn hp_label_outline_does_not_grow_with_zoom() {
        let team = Rgba {
            r: 40,
            g: 90,
            b: 200,
            a: 255,
        };
        let style = hp_label_style(team, 1);
        assert_eq!(style.gap, style.scale);
        assert_eq!(outline_offsets(style.gap), outline_offsets(1));
    }

    #[test]
    fn hp_label_scales_with_the_interface() {
        let team = Rgba {
            r: 40,
            g: 90,
            b: 200,
            a: 255,
        };
        for scale in [1, 2, 3] {
            let style = hp_label_style(team, scale);
            assert_eq!(style.scale, scale);
            assert_eq!(style.gap, scale);
        }
        assert_eq!(world_text_scale(0), 1);
        assert_eq!(world_text_scale(-2), 1);
        assert_eq!(world_text_scale(3), 3);
    }

    #[test]
    fn hp_label_fill_is_lighter_than_the_team_color() {
        let team = Rgba {
            r: 40,
            g: 90,
            b: 200,
            a: 255,
        };
        let fill = hp_label_fill(team);
        assert!(fill.r > team.r && fill.g > team.g && fill.b > team.b);
        assert_eq!(fill.a, 255);
    }

    #[test]
    fn the_health_label_stays_above_an_open_canopy() {
        let (text, gap) = (8, 2);
        assert_eq!(hp_label_top(100, None, text, gap), 90);
        for zoom in 1..=6 {
            let body = (50 * zoom, 30 * zoom);
            let canopy = canopy_origin(body, 8, (14, 8), zoom as f32).1;
            let top = hp_label_top(body.1, Some(canopy), text, gap);
            assert_eq!(top + text + gap, canopy);
        }
    }
}
