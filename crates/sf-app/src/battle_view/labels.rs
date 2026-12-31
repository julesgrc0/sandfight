use super::*;
use crate::building_view::draw_stock;
use crate::target_arrow::{Sight, TargetArrow};
use sf_core::IRect;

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

pub(crate) fn place_block(placed: &mut Vec<ViewRect>, block: &[ViewRect]) -> i32 {
    let mut lift = 0;
    while let Some(up) = block.iter().find_map(|rect| {
        let rect = rect.shifted(0, -lift);
        let blocker = placed.iter().find(|other| crowds(other, &rect))?;
        Some(rect.y - (blocker.y - rect.h - 1))
    }) {
        lift += up;
    }
    placed.extend(block.iter().map(|rect| rect.shifted(0, -lift)));
    lift
}

pub(crate) fn place_text(placed: &mut Vec<ViewRect>, text: ViewRect, border: i32) -> ViewRect {
    let lift = place_block(placed, &[outlined(text, border)]);
    text.shifted(0, -lift)
}

fn freed(
    placed: &[ViewRect],
    solid: &[ViewRect],
    mut rect: ViewRect,
    past: impl Fn(&ViewRect, &ViewRect) -> i32,
) -> ViewRect {
    while let Some(blocker) = placed
        .iter()
        .find(|other| crowds(other, &rect))
        .or_else(|| solid.iter().find(|other| other.intersects(&rect)))
    {
        rect.y = past(&rect, blocker);
    }
    rect
}

pub(crate) fn place_near(
    placed: &mut Vec<ViewRect>,
    solid: &[ViewRect],
    text: ViewRect,
    border: i32,
    screen: &ViewRect,
) -> ViewRect {
    let mut wanted = outlined(text, border);
    wanted.x = wanted.x.min(screen.x + screen.w - wanted.w).max(screen.x);
    wanted.y = wanted.y.min(screen.y + screen.h - wanted.h).max(screen.y);
    let up = freed(placed, solid, wanted, |rect, blocker| {
        blocker.y - rect.h - 1
    });
    let down = freed(placed, solid, wanted, |_, blocker| {
        blocker.y + blocker.h + 1
    });
    let spot = [up, down]
        .into_iter()
        .filter(|rect| rect.y >= screen.y && rect.y + rect.h <= screen.y + screen.h)
        .min_by_key(|rect| (rect.y - wanted.y).abs())
        .unwrap_or(wanted);
    placed.push(spot);
    outlined(spot, -border)
}

pub(crate) fn marker_zone(center_x: i32, bottom_y: i32, zoom: f32) -> ViewRect {
    let [_, right, left] = marker_points(center_x, bottom_y, zoom, MARKER_BOB_SECONDS / 2.0);
    ViewRect {
        x: left.0,
        y: right.1,
        w: right.0 - left.0,
        h: bottom_y - right.1,
    }
}

pub(crate) struct Tag {
    pub(crate) text: String,
    pub(crate) rect: ViewRect,
    pub(crate) tint: Rgba,
}

pub(crate) struct Pending {
    pub(crate) target: Struck,
    pub(crate) number: Tag,
    pub(crate) above: Option<Tag>,
    pub(crate) marker: Option<i32>,
    pub(crate) stock: Option<ViewRect>,
    pub(crate) aim: Option<(i32, i32)>,
    pub(crate) work: Option<IRect>,
}

impl Pending {
    fn block(&self, zoom: f32, border: i32) -> Vec<ViewRect> {
        let gap = zoom.round() as i32;
        let number = outlined(self.number.rect, border);
        let above = self.above.as_ref().map(|tag| outlined(tag.rect, border));
        let marker = self
            .marker
            .filter(|_| self.aim.is_none())
            .map(|center| marker_zone(center, self.number.rect.y - gap, zoom));
        [Some(number), above, marker, self.stock]
            .into_iter()
            .flatten()
            .collect()
    }
}

pub(crate) struct Head {
    pub(crate) unit: u8,
    pub(crate) number: ViewRect,
    pub(crate) marker: Option<ViewRect>,
    pub(crate) aim: Option<(i32, i32)>,
}

pub(crate) struct Stacked {
    pub(crate) lift: i32,
    pub(crate) arrow: Option<TargetArrow>,
}

pub(crate) fn stack_heads(
    heads: &[Head],
    active: Option<u8>,
    sight: Option<&Sight>,
    placed: &mut Vec<ViewRect>,
) -> Vec<Stacked> {
    let aimed: Vec<Option<(&Sight, (i32, i32))>> =
        heads.iter().map(|head| sight.zip(head.aim)).collect();
    let mut boxes: Vec<(u8, ViewRect, Option<ViewRect>)> = heads
        .iter()
        .zip(&aimed)
        .map(|(head, aimed)| {
            let above = match aimed {
                Some((sight, body)) => sight.reserves(*body, &head.number),
                None => head.marker,
            };
            (head.unit, head.number, above)
        })
        .collect();
    stack_labels(&mut boxes, active, placed);
    heads
        .iter()
        .zip(&aimed)
        .zip(boxes)
        .map(|((head, aimed), (_, number, above))| {
            let lift = head.number.y - number.y;
            let arrow = aimed.map(|(sight, body)| {
                let reserved = above.map(|zone| zone.shifted(0, -lift));
                sight.settle(placed, body, number, reserved)
            });
            Stacked { lift, arrow }
        })
        .collect()
}

pub(crate) fn drawn_origin(
    base: (i32, i32),
    ahead: (i32, i32),
    wall_shift: i32,
    lift: i32,
    zoom: f32,
) -> (i32, i32) {
    (
        base.0 + ahead.0 + wall_shift,
        base.1 + ahead.1 + (lift as f32 * zoom).round() as i32,
    )
}

pub(crate) fn body_center(
    origin: (i32, i32),
    (width, height): (i32, i32),
    zoom: f32,
) -> (i32, i32) {
    (
        origin.0 + (width as f32 * zoom / 2.0).round() as i32,
        origin.1 + (height as f32 * zoom / 2.0).round() as i32,
    )
}

pub(crate) fn aim_at_the_rest(
    sight: &Sight,
    game: &Game,
    placed: &mut Vec<ViewRect>,
    arrows: &mut Vec<TargetArrow>,
    on_screen: &dyn Fn(IRect) -> ViewRect,
) {
    let drawn = |area: IRect| {
        game.units()
            .iter()
            .any(|unit| unit.alive && unit.exposed() && unit.rect() == area)
            || game.vehicles().iter().any(|vehicle| vehicle.rect() == area)
            || game
                .buildings()
                .iter()
                .any(|building| building.rect() == area)
    };
    for &area in sight.targets.iter().filter(|area| !drawn(**area)) {
        let rect = on_screen(area);
        let body = (rect.x + rect.w / 2, rect.y + rect.h / 2);
        let reserved = sight.reserves(body, &rect);
        placed.extend(reserved);
        arrows.push(sight.settle(placed, body, rect, reserved));
    }
}

pub(crate) fn stack_labels(
    labels: &mut [(u8, ViewRect, Option<ViewRect>)],
    active: Option<u8>,
    placed: &mut Vec<ViewRect>,
) {
    let mut order: Vec<usize> = (0..labels.len()).collect();
    sf_core::sort_by_rank(&mut order, |&index| {
        let id = labels[index].0;
        [i64::from(active != Some(id)), i64::from(id), 0, 0]
    });
    for index in order {
        let (_, rect, marker) = labels[index];
        let lift = match marker {
            Some(marker) => place_block(placed, &[rect, marker]),
            None => place_block(placed, &[rect]),
        };
        labels[index].1 = rect.shifted(0, -lift);
    }
}

pub(crate) fn floater_top(wanted: i32, height: i32, label: Option<(ViewRect, i32)>) -> i32 {
    label.map_or(wanted, |(label, lift)| {
        (wanted - lift).min(label.y - height - 1)
    })
}

impl BattleView {
    pub(super) fn draw_marker(
        &self,
        d: &mut impl RaylibDraw,
        (center_x, bottom_y): (i32, i32),
        (zoom, seconds): (f32, f32),
        tint: Rgba,
    ) {
        let [tip, right, left] = marker_points(center_x, bottom_y, zoom, seconds);
        d.draw_triangle(
            Vector2::new(tip.0 as f32, tip.1 as f32),
            Vector2::new(right.0 as f32, right.1 as f32),
            Vector2::new(left.0 as f32, left.1 as f32),
            color(tint),
        );
    }

    pub(super) fn draw_pending(
        &self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        frame: &WorldFrame,
        pending: &mut Vec<Pending>,
        (labels, anchors): (&mut Vec<ViewRect>, &mut Anchors),
        (sight, arrows, spots): (
            Option<&Sight>,
            &mut Vec<TargetArrow>,
            &mut Vec<(IRect, ViewRect)>,
        ),
    ) {
        let zoom = frame.camera.zoom;
        let gap = zoom.round() as i32;
        let scale = frame.label_scale;
        for item in pending.drain(..) {
            let aimed = sight.zip(item.aim);
            let mut block = item.block(zoom, scale);
            let number = outlined(item.number.rect, scale);
            let top = item
                .above
                .as_ref()
                .map_or(number, |above| outlined(above.rect, scale));
            let reserved = aimed.and_then(|(sight, body)| sight.reserves(body, &top));
            block.extend(reserved);
            let marked = sight
                .zip(item.work)
                .map(|(sight, area)| (sight, area, sight.mark_zone(&top)));
            block.extend(marked.map(|(_, _, zone)| zone));
            let lift = place_block(labels, &block);
            if let Some((sight, area, zone)) = marked {
                spots.push((area, sight.mark_settle(labels, zone.shifted(0, -lift))));
            }
            if let Some((sight, body)) = aimed {
                let reserved = reserved.map(|zone| zone.shifted(0, -lift));
                arrows.push(sight.settle(labels, body, top.shifted(0, -lift), reserved));
            }
            if let (Some(stock), Struck::Building(id)) = (item.stock, item.target)
                && let Some(building) = frame.game.buildings().iter().find(|other| other.id == id)
            {
                let at = (stock.x, stock.y + stock.h - lift);
                draw_stock(d, building, at, stock.w, zoom);
            }
            let number = item.number.rect.shifted(0, -lift);
            anchors.push((item.target, number, lift));
            let tint = item.number.tint;
            self.draw_tag(d, ui, &item.number.text, (number.x, number.y), tint, scale);
            if let Some(center_x) = item.marker.filter(|_| item.aim.is_none()) {
                let at = (center_x, number.y - gap);
                self.draw_marker(d, at, (zoom, frame.seconds), tint);
            }
            if let Some(above) = item.above {
                let rect = above.rect.shifted(0, -lift);
                self.draw_tag(d, ui, &above.text, (rect.x, rect.y), above.tint, scale);
            }
        }
    }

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

    pub fn mark_spots(&self) -> Ref<'_, [(IRect, ViewRect)]> {
        Ref::map(self.scratch.borrow(), |scratch| scratch.spots.as_slice())
    }

    pub fn target_arrows(&self) -> Ref<'_, [TargetArrow]> {
        Ref::map(self.scratch.borrow(), |scratch| scratch.arrows.as_slice())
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
        let mut labels: Vec<_> = (0..8).map(|id| (id, label(50), None)).collect();
        stack_labels(&mut labels, Some(5), &mut Vec::new());
        for (index, (_, rect, _)) in labels.iter().enumerate() {
            for (_, other, _) in &labels[index + 1..] {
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
        assert_eq!(place_text(&mut placed, low, 0).y, 100 - 14);
    }

    #[test]
    fn numbers_on_one_line_keep_half_a_line_apart() {
        let mut placed = vec![label(0)];
        assert_eq!(place_text(&mut placed, label(29), 0).y, 100 - 14);
        assert_eq!(place_text(&mut placed, label(-30), 0), label(-30));
    }

    const ZOOM: f32 = 4.0;

    fn number(x: i32, width: i32, y: i32) -> Tag {
        Tag {
            text: String::new(),
            rect: ViewRect {
                x: x - width / 2,
                y,
                w: width,
                h: 16,
            },
            tint: theme().text,
        }
    }

    fn turret(x: i32) -> Pending {
        Pending {
            target: Struck::Building(0),
            number: number(x, 24, 300),
            above: Some(number(x, 12, 280)),
            marker: None,
            stock: None,
            aim: None,
            work: None,
        }
    }

    fn soldier(x: i32) -> (u8, ViewRect, Option<ViewRect>) {
        let rect = number(x, 36, 300).rect;
        (0, outlined(rect, 2), None)
    }

    fn assert_readable(placed: &[ViewRect]) {
        for (index, rect) in placed.iter().enumerate() {
            for other in &placed[index + 1..] {
                assert!(!crowds(rect, other), "{rect:?} {other:?}");
            }
        }
    }

    #[test]
    fn a_soldier_keeps_its_place_and_the_turret_beside_it_climbs() {
        let mut units = [soldier(200)];
        let mut placed = Vec::new();
        stack_labels(&mut units, None, &mut placed);
        assert_eq!(units[0].1, soldier(200).1);
        let turret = turret(230);
        let lift = place_block(&mut placed, &turret.block(ZOOM, 2));
        assert_eq!(lift, outlined(turret.number.rect, 2).h + 1);
        assert_eq!(placed[0], soldier(200).1);
        assert_eq!(placed[1].y, placed[0].y - placed[1].h - 1);
        assert!(placed[2].y + placed[2].h <= placed[1].y);
        assert_readable(&placed[..2]);
    }

    #[test]
    fn no_number_covers_the_marker_of_the_active_soldier() {
        let (id, rect, _) = soldier(200);
        let marker = marker_zone(200, rect.y - 4, ZOOM);
        let mut units = [(id, rect, Some(marker))];
        let mut placed = Vec::new();
        stack_labels(&mut units, Some(id), &mut placed);
        assert_eq!(units[0].1, rect);
        place_block(&mut placed, &turret(200).block(ZOOM, 2));
        assert_eq!(placed[1], marker);
        for other in &placed[2..] {
            assert!(!other.intersects(&marker), "{other:?} {marker:?}");
        }
    }

    #[test]
    fn a_driven_vehicle_climbs_until_its_marker_is_free_too() {
        let mut placed = vec![outlined(number(200, 36, 270).rect, 2)];
        let vehicle = Pending {
            target: Struck::Vehicle(0),
            number: number(200, 36, 300),
            above: None,
            marker: Some(200),
            stock: None,
            aim: None,
            work: None,
        };
        place_block(&mut placed, &vehicle.block(ZOOM, 2));
        assert_readable(&placed[..2]);
        assert!(!placed[2].intersects(&placed[0]));
    }

    #[test]
    fn neighbouring_turrets_keep_their_numbers_apart() {
        let mut placed = Vec::new();
        for x in [200, 220] {
            place_block(&mut placed, &turret(x).block(ZOOM, 2));
        }
        assert_eq!(placed.len(), 4);
        assert_readable(&placed);
    }

    #[test]
    fn every_kind_of_number_at_one_spot_stays_readable() {
        for scale in [1, 2, 3] {
            let tag = |width: i32, y: i32| Tag {
                text: String::new(),
                rect: ViewRect {
                    x: 200 - width * scale / 2,
                    y,
                    w: width * scale,
                    h: 11 * scale,
                },
                tint: theme().text,
            };
            let mut units = [(0, outlined(tag(18, 300).rect, scale), None)];
            let mut placed = Vec::new();
            stack_labels(&mut units, Some(0), &mut placed);
            place_text(&mut placed, tag(6, 300).rect, scale);
            for target in [Struck::Vehicle(0), Struck::Building(0)] {
                let pending = Pending {
                    target,
                    number: tag(12, 300),
                    above: Some(tag(6, 300 - 14 * scale)),
                    marker: None,
                    stock: None,
                    aim: None,
                    work: None,
                };
                place_block(&mut placed, &pending.block(ZOOM, scale));
            }
            assert_eq!(placed.len(), 6);
            assert_readable(&placed);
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
        let mut labels = [(1, label(0), None), (0, label(40), None)];
        stack_labels(&mut labels, None, &mut Vec::new());
        assert_eq!(labels, [(1, label(0), None), (0, label(40), None)]);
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
