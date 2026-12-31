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

fn crowds(placed: &ViewRect, rect: &ViewRect) -> bool {
    let level = rect.y < placed.y + placed.h && placed.y < rect.y + rect.h;
    let apart = (rect.x - (placed.x + placed.w)).max(placed.x - (rect.x + rect.w));
    level && apart < rect.h / 2
}

pub(crate) fn place_label(placed: &mut Vec<ViewRect>, wanted: ViewRect) -> ViewRect {
    let mut rect = wanted;
    while let Some(blocker) = placed.iter().find(|other| crowds(other, &rect)) {
        rect.y = blocker.y - rect.h - 1;
    }
    placed.push(rect);
    rect
}

pub(crate) fn place_text(placed: &mut Vec<ViewRect>, text: ViewRect, border: i32) -> ViewRect {
    let outer = outlined(text, border);
    let lift = outer.y - place_label(placed, outer).y;
    text.shifted(0, -lift)
}

pub(crate) fn stack_labels(
    labels: &mut [(u8, ViewRect)],
    active: Option<u8>,
    placed: &mut Vec<ViewRect>,
) {
    let mut order: Vec<usize> = (0..labels.len()).collect();
    sf_core::sort_by_rank(&mut order, |&index| {
        let id = labels[index].0;
        [i64::from(active != Some(id)), i64::from(id), 0, 0]
    });
    for index in order {
        labels[index].1 = place_label(placed, labels[index].1);
    }
}

pub(crate) fn floater_top(wanted: i32, height: i32, label: Option<(ViewRect, i32)>) -> i32 {
    label.map_or(wanted, |(label, lift)| {
        (wanted - lift).min(label.y - height - 1)
    })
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

    fn label(x: i32) -> ViewRect {
        ViewRect {
            x,
            y: 100,
            w: 24,
            h: 13,
        }
    }

    #[test]
    fn eight_labels_at_the_same_spot_never_overlap() {
        let mut labels: Vec<(u8, ViewRect)> = (0..8).map(|id| (id, label(50))).collect();
        stack_labels(&mut labels, Some(5), &mut Vec::new());
        for (index, (_, rect)) in labels.iter().enumerate() {
            for (_, other) in &labels[index + 1..] {
                assert!(!rect.intersects(other), "{rect:?} {other:?}");
            }
        }
        assert_eq!(labels[5].1, label(50));
        assert_eq!(labels[0].1.y, 100 - 14);
        assert_eq!(labels[1].1.y, 100 - 28);
        assert_eq!(labels[7].1.y, 100 - 7 * 14);
    }

    #[test]
    fn a_crowded_number_settles_right_above_what_blocks_it() {
        let mut placed = vec![label(0)];
        let low = ViewRect { y: 108, ..label(0) };
        assert_eq!(place_label(&mut placed, low).y, 100 - 14);
    }

    #[test]
    fn numbers_on_one_line_keep_half_a_line_apart() {
        let mut placed = vec![label(0)];
        assert_eq!(place_label(&mut placed, label(29)).y, 100 - 14);
        assert_eq!(place_label(&mut placed, label(-30)), label(-30));
    }

    #[test]
    fn every_kind_of_number_at_one_spot_stays_readable() {
        for scale in [1, 2, 3] {
            let at = |width: i32| ViewRect {
                x: 200 - width * scale / 2,
                y: 300,
                w: width * scale,
                h: 11 * scale,
            };
            let mut placed = Vec::new();
            place_text(&mut placed, at(18), scale);
            place_text(&mut placed, at(12), scale);
            place_text(&mut placed, at(6), scale);
            let mut units = [(0, outlined(at(18), scale))];
            stack_labels(&mut units, Some(0), &mut placed);
            place_text(&mut placed, at(6), scale);
            assert_eq!(placed.len(), 5);
            for (index, rect) in placed.iter().enumerate() {
                for other in &placed[index + 1..] {
                    assert!(!crowds(rect, other), "{scale} {rect:?} {other:?}");
                }
            }
        }
    }

    #[test]
    fn a_damage_number_follows_its_label_without_covering_it() {
        assert_eq!(floater_top(40, 22, None), 40);
        assert_eq!(floater_top(40, 22, Some((label(0), 14))), 26);
        assert_eq!(floater_top(95, 22, Some((label(0), 0))), 100 - 23);
    }

    #[test]
    fn labels_apart_keep_their_place() {
        let mut labels = [(1, label(0)), (0, label(40))];
        stack_labels(&mut labels, None, &mut Vec::new());
        assert_eq!(labels, [(1, label(0)), (0, label(40))]);
    }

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
