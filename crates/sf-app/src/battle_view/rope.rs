use super::*;

pub fn rope_points(
    anchors: &[(f32, f32)],
    end: (f32, f32),
    free: f32,
    blocked: impl Fn((i32, i32)) -> bool,
) -> Vec<(f32, f32)> {
    let mut points = anchors.to_vec();
    let Some(&last) = anchors.last() else {
        return points;
    };
    let slack = free - segment_length(last, end);
    if slack >= ROPE_SLACK {
        let sagging = (1..=ROPE_SAG_STEPS)
            .rev()
            .map(|step| slack / 2.0 * step as f32 / ROPE_SAG_STEPS as f32)
            .map(|depth| sag_curve(last, end, depth))
            .find(|curve| stays_clear(last, curve, &blocked));
        if let Some(curve) = sagging {
            points.extend(curve);
            return points;
        }
    }
    points.push(end);
    points
}

pub fn rope_reach(zoom: f32) -> f32 {
    (rope_thickness(zoom) / 2.0 + ROPE_OUTLINE) / zoom
}

pub fn clear_of_terrain(
    points: &[(f32, f32)],
    reach: f32,
    blocked: impl Fn((i32, i32)) -> bool,
) -> Vec<(f32, f32)> {
    let Some((&end, body)) = points.split_last() else {
        return Vec::new();
    };
    let moved: Vec<(f32, f32)> = body
        .iter()
        .map(|&point| pushed_out(point, reach, &blocked))
        .chain([end])
        .collect();
    let mut route = vec![moved[0]];
    for pair in moved.windows(2) {
        detour(
            pair[0],
            pair[1],
            reach,
            &blocked,
            ROPE_DETOUR_DEPTH,
            &mut route,
        );
    }
    route
}

fn cells_around(point: (f32, f32), reach: f32) -> impl Iterator<Item = (i32, i32)> {
    let low = move |value: f32| (value - reach).floor() as i32;
    let high = move |value: f32| (value + reach).floor() as i32;
    (low(point.1)..=high(point.1))
        .flat_map(move |y| (low(point.0)..=high(point.0)).map(move |x| (x, y)))
}

fn closest_in_cell(point: (f32, f32), cell: (i32, i32)) -> (f32, f32) {
    (
        point.0.clamp(cell.0 as f32, cell.0 as f32 + 1.0),
        point.1.clamp(cell.1 as f32, cell.1 as f32 + 1.0),
    )
}

fn pushed_out(
    mut point: (f32, f32),
    reach: f32,
    blocked: &impl Fn((i32, i32)) -> bool,
) -> (f32, f32) {
    for _ in 0..ROPE_PUSH_PASSES {
        let mut low = (0.0f32, 0.0f32);
        let mut high = (0.0f32, 0.0f32);
        for cell in cells_around(point, reach).filter(|&cell| blocked(cell)) {
            let near = closest_in_cell(point, cell);
            let gap = segment_length(near, point);
            if gap > 0.0 && gap < reach {
                let share = (reach - gap) / gap;
                let push = ((point.0 - near.0) * share, (point.1 - near.1) * share);
                low = (low.0.min(push.0), low.1.min(push.1));
                high = (high.0.max(push.0), high.1.max(push.1));
            }
        }
        if low == (0.0, 0.0) && high == (0.0, 0.0) {
            break;
        }
        point = (point.0 + low.0 + high.0, point.1 + low.1 + high.1);
    }
    point
}

fn distance_to_segment(point: (f32, f32), from: (f32, f32), to: (f32, f32)) -> f32 {
    let along = (to.0 - from.0, to.1 - from.1);
    let length = along.0 * along.0 + along.1 * along.1;
    let t = if length > 0.0 {
        (((point.0 - from.0) * along.0 + (point.1 - from.1) * along.1) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    segment_length(point, (from.0 + along.0 * t, from.1 + along.1 * t))
}

fn crosses_cell(from: (f32, f32), to: (f32, f32), cell: (i32, i32)) -> bool {
    let mut span = (0.0f32, 1.0f32);
    for (start, delta, low) in [
        (from.0, to.0 - from.0, cell.0 as f32),
        (from.1, to.1 - from.1, cell.1 as f32),
    ] {
        if delta == 0.0 {
            if start < low || start > low + 1.0 {
                return false;
            }
        } else {
            let first = (low - start) / delta;
            let second = (low + 1.0 - start) / delta;
            span = (span.0.max(first.min(second)), span.1.min(first.max(second)));
        }
    }
    span.0 <= span.1
}

fn segment_gap(from: (f32, f32), to: (f32, f32), cell: (i32, i32)) -> f32 {
    if crosses_cell(from, to, cell) {
        return 0.0;
    }
    let ends = [from, to]
        .into_iter()
        .map(|end| segment_length(end, closest_in_cell(end, cell)));
    let (x, y) = (cell.0 as f32, cell.1 as f32);
    let corners = [(x, y), (x + 1.0, y), (x, y + 1.0), (x + 1.0, y + 1.0)]
        .into_iter()
        .map(|corner| distance_to_segment(corner, from, to));
    ends.chain(corners).fold(f32::MAX, f32::min)
}

fn intruders(
    from: (f32, f32),
    to: (f32, f32),
    reach: f32,
    blocked: &impl Fn((i32, i32)) -> bool,
) -> Vec<((i32, i32), f32)> {
    let steps = segment_length(from, to).ceil().max(1.0) as u32;
    let mut found: Vec<((i32, i32), f32)> = Vec::new();
    for step in 0..=steps {
        let t = step as f32 / steps as f32;
        let sample = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
        for cell in cells_around(sample, reach + 0.5) {
            if found.iter().any(|&(known, _)| known == cell) || !blocked(cell) {
                continue;
            }
            let ends = [from, to].map(|end| segment_length(end, closest_in_cell(end, cell)));
            let allowed = reach.min(ends[0]).min(ends[1]);
            let gap = segment_gap(from, to, cell);
            if gap < allowed - ROPE_CLEARANCE_SLACK {
                found.push((cell, gap));
            }
        }
    }
    found
}

fn detour_point(
    from: (f32, f32),
    to: (f32, f32),
    reach: f32,
    cells: &[((i32, i32), f32)],
    blocked: &impl Fn((i32, i32)) -> bool,
) -> Option<(f32, f32)> {
    let length = segment_length(from, to);
    if length <= 0.0 {
        return None;
    }
    let normal = ((from.1 - to.1) / length, (to.0 - from.0) / length);
    let center = |cell: (i32, i32)| (cell.0 as f32 + 0.5, cell.1 as f32 + 0.5);
    let &(deepest, _) = cells.iter().min_by(|a, b| a.1.total_cmp(&b.1))?;
    let inside = center(deepest);
    let offset = (from.0 - inside.0) * normal.0 + (from.1 - inside.1) * normal.1;
    let side = if offset < 0.0 { -1.0 } else { 1.0 };
    let outward = (normal.0 * side, normal.1 * side);
    let height = |cell: (i32, i32)| {
        let at = center(cell);
        at.0 * outward.0 + at.1 * outward.1
    };
    let &(extreme, _) = cells
        .iter()
        .max_by(|a, b| height(a.0).total_cmp(&height(b.0)))?;
    let lean = |value: f32| {
        if value.abs() < ROPE_DETOUR_LEAN {
            0.0
        } else {
            value.signum()
        }
    };
    let corner = center(extreme);
    let away = 0.5 + reach;
    let point = pushed_out(
        (
            corner.0 + lean(outward.0) * away,
            corner.1 + lean(outward.1) * away,
        ),
        reach,
        blocked,
    );
    let moved = segment_length(point, from) > ROPE_CLEARANCE_SLACK
        && segment_length(point, to) > ROPE_CLEARANCE_SLACK;
    moved.then_some(point)
}

fn detour(
    from: (f32, f32),
    to: (f32, f32),
    reach: f32,
    blocked: &impl Fn((i32, i32)) -> bool,
    depth: u32,
    route: &mut Vec<(f32, f32)>,
) {
    let cells = intruders(from, to, reach, blocked);
    let around = (depth > 0 && !cells.is_empty())
        .then(|| detour_point(from, to, reach, &cells, blocked))
        .flatten();
    match around {
        Some(point) => {
            detour(from, point, reach, blocked, depth - 1, route);
            detour(point, to, reach, blocked, depth - 1, route);
        }
        None => route.push(to),
    }
}

fn sag_curve(from: (f32, f32), to: (f32, f32), depth: f32) -> Vec<(f32, f32)> {
    (1..=ROPE_SAG_PIECES)
        .map(|piece| {
            let t = piece as f32 / ROPE_SAG_PIECES as f32;
            (
                from.0 + (to.0 - from.0) * t,
                from.1 + (to.1 - from.1) * t + depth * 4.0 * t * (1.0 - t),
            )
        })
        .collect()
}

fn stays_clear(
    start: (f32, f32),
    curve: &[(f32, f32)],
    blocked: impl Fn((i32, i32)) -> bool,
) -> bool {
    let mut from = start;
    curve.iter().all(|&to| {
        let samples = (segment_length(from, to) / ROPE_SAMPLE_CELLS)
            .ceil()
            .max(1.0) as u32;
        let clear = (1..=samples).all(|sample| {
            let t = sample as f32 / samples as f32;
            let x = from.0 + (to.0 - from.0) * t;
            let y = from.1 + (to.1 - from.1) * t;
            !blocked((x.floor() as i32, y.floor() as i32))
        });
        from = to;
        clear
    })
}

fn segment_length(from: (f32, f32), to: (f32, f32)) -> f32 {
    (to.0 - from.0).hypot(to.1 - from.1)
}

pub fn rope_thickness(zoom: f32) -> f32 {
    zoom.max(ROPE_MIN_THICKNESS)
}

pub fn drawn_rope_length(free: f32, last: (f32, f32), body: (f32, f32), end: (f32, f32)) -> f32 {
    free - segment_length(last, body) + segment_length(last, end)
}

pub fn thrown_rope(points: &[(f32, f32)], progress: f32) -> Vec<(f32, f32)> {
    let total: f32 = points
        .windows(2)
        .map(|pair| segment_length(pair[0], pair[1]))
        .sum();
    let mut left = total * progress.clamp(0.0, 1.0);
    let mut from_unit = points.iter().rev();
    let Some(&start) = from_unit.next() else {
        return Vec::new();
    };
    let mut drawn = vec![start];
    let mut previous = start;
    for &point in from_unit {
        let length = segment_length(previous, point);
        if length >= left {
            let t = if length > 0.0 { left / length } else { 0.0 };
            drawn.push((
                previous.0 + (point.0 - previous.0) * t,
                previous.1 + (point.1 - previous.1) * t,
            ));
            break;
        }
        drawn.push(point);
        left -= length;
        previous = point;
    }
    drawn
}

impl BattleView {
    pub(super) fn draw_rope(
        &self,
        d: &mut impl RaylibDraw,
        frame: &WorldFrame,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        let game = frame.game;
        let Some(rope) = game.rope() else {
            return;
        };
        let Some(unit) = game.units().get(usize::from(rope.unit)) else {
            return;
        };
        let zoom = frame.camera.zoom;
        let anchors: Vec<(f32, f32)> = rope
            .anchors
            .iter()
            .map(|anchor| (anchor.cell.x as f32 + 0.5, anchor.cell.y as f32 + 0.5))
            .collect();
        let Some(&last) = anchors.last() else {
            return;
        };
        let center = rope_center(unit);
        let body = (center.x.to_f32(), center.y.to_f32());
        let ahead = frame.blend.map_or((0.0, 0.0), |blend| {
            blend.motion.unit_lead(unit, blend.alpha)
        });
        let end = (body.0 + ahead.0, body.1 + ahead.1);
        let length = drawn_rope_length(rope.free().to_f32(), last, body, end);
        let world = game.world();
        let ground = |(x, y): (i32, i32)| {
            world.in_bounds(x, y)
                && world.is_blocking(x, y)
                && world.material(x, y) != Material::Body
        };
        let sagging = rope_points(&anchors, end, length, ground);
        let mut points = clear_of_terrain(&sagging, rope_reach(zoom), ground);
        let progress = frame.effects.rope_progress();
        if progress < 1.0 {
            points = thrown_rope(&points, progress);
        }
        let thickness = rope_thickness(zoom);
        let hook = (progress >= 1.0).then(|| screen_point(anchors[0], zoom, to_screen));
        let side = (HOOK_CELLS * zoom).max(HOOK_MIN_SIDE);
        for (tint, outline) in [(theme().background, ROPE_OUTLINE), (theme().text, 0.0)] {
            for pair in points.windows(2) {
                draw_segment(
                    d,
                    screen_point(pair[0], zoom, to_screen),
                    screen_point(pair[1], zoom, to_screen),
                    thickness + 2.0 * outline,
                    color(tint),
                );
            }
            if let Some(center) = hook {
                let size = side + 2.0 * outline;
                d.draw_rectangle_v(
                    Vector2::new(center.x - size / 2.0, center.y - size / 2.0),
                    Vector2::new(size, size),
                    color(tint),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_core::{Fx, IRect, IVec2};
    use sf_game::{Anchor, Rope, RopeControl, step_rope};
    use sf_sim::World;

    #[test]
    fn rope_points_follow_the_anchors() {
        let anchors = [(10.5, 5.5), (20.5, 5.5)];
        let taut = rope_points(&anchors, (20.5, 15.5), 10.2, |_| false);
        assert_eq!(taut, [(10.5, 5.5), (20.5, 5.5), (20.5, 15.5)]);
        let slack = rope_points(&anchors, (28.5, 5.5), 14.0, |_| false);
        assert_eq!(slack.len(), 10);
        assert_eq!(&slack[..2], &anchors);
        assert_eq!(slack[5], (24.5, 8.5));
        assert_eq!(slack[9], (28.5, 5.5));
        assert!(slack[3].1 > 5.5 && slack[3].1 < 8.5);
    }

    #[test]
    fn the_sag_stays_out_of_the_ground() {
        let anchors = [(10.5, 5.5)];
        let end = (30.5, 5.5);
        let free = rope_points(&anchors, end, 40.0, |_| false);
        assert!(free.iter().any(|point| point.1 > 12.0));
        let floor = |(_, y): (i32, i32)| y >= 9;
        let held = rope_points(&anchors, end, 40.0, floor);
        assert!(held.len() > 2);
        assert!(held.iter().any(|point| point.1 > 6.0));
        for pair in held.windows(2) {
            for sample in 0..=20 {
                let t = sample as f32 / 20.0;
                let y = pair[0].1 + (pair[1].1 - pair[0].1) * t;
                assert!(y < 9.0, "{held:?}");
            }
        }
        let tight = rope_points(&anchors, end, 40.0, |(_, y)| y >= 6);
        assert_eq!(tight, [(10.5, 5.5), end]);
    }

    const SCENE_PIVOT: IVec2 = IVec2 { x: 120, y: 24 };

    fn scene(rock: Option<IRect>) -> World {
        let mut world = World::new(240, 160, 11);
        for rect in [Some(IRect::new(0, 20, 239, 23)), rock]
            .into_iter()
            .flatten()
        {
            for y in rect.min_y..=rect.max_y {
                for x in rect.min_x..=rect.max_x {
                    world.place(x, y, Material::Rock);
                }
            }
        }
        world
    }

    fn hanging(x: i32, y: i32) -> (Unit, Rope) {
        let mut unit = Unit::new(0, 0, IVec2 { x, y }, 100);
        unit.motion = UnitMotion::Roped;
        let center = rope_center(&unit);
        let span = (
            center.x.to_f32() - SCENE_PIVOT.x as f32 - 0.5,
            center.y.to_f32() - SCENE_PIVOT.y as f32 - 0.5,
        );
        let rope = Rope {
            unit: 0,
            anchors: vec![Anchor {
                cell: SCENE_PIVOT,
                hook: IVec2 {
                    x: SCENE_PIVOT.x,
                    y: SCENE_PIVOT.y - 1,
                },
                side: 0,
            }],
            length: Fx::from_ratio((span.0.hypot(span.1) * 256.0) as i32, 256),
        };
        (unit, rope)
    }

    fn gap_to_cell(from: (f32, f32), to: (f32, f32), cell: (i32, i32)) -> f32 {
        let steps = (segment_length(from, to) * 16.0).ceil().max(1.0) as u32;
        (0..=steps)
            .map(|step| {
                let t = step as f32 / steps as f32;
                let x = from.0 + (to.0 - from.0) * t;
                let y = from.1 + (to.1 - from.1) * t;
                let dx = (cell.0 as f32 - x).max(x - cell.0 as f32 - 1.0).max(0.0);
                let dy = (cell.1 as f32 - y).max(y - cell.1 as f32 - 1.0).max(0.0);
                dx.hypot(dy)
            })
            .fold(f32::MAX, f32::min)
    }

    fn assert_stroke_clear(points: &[(f32, f32)], reach: f32, world: &World, label: &str) {
        for pair in points.windows(2) {
            let span = |a: f32, b: f32, size: i32| {
                let low = (a.min(b) - reach - 1.0).floor().max(0.0) as i32;
                let high = (a.max(b) + reach + 1.0).ceil() as i32;
                low..high.min(size)
            };
            for y in span(pair[0].1, pair[1].1, world.height()) {
                for x in span(pair[0].0, pair[1].0, world.width()) {
                    if world.is_blocking(x, y) {
                        let gap = gap_to_cell(pair[0], pair[1], (x, y));
                        assert!(
                            gap >= reach - 0.05,
                            "{label}: {pair:?} passes {gap} from ({x}, {y}), needs {reach}"
                        );
                    }
                }
            }
        }
    }

    fn drawn(rope: &Rope, unit: &Unit, world: &World, zoom: f32) -> Vec<(f32, f32)> {
        let anchors: Vec<(f32, f32)> = rope
            .anchors
            .iter()
            .map(|anchor| (anchor.cell.x as f32 + 0.5, anchor.cell.y as f32 + 0.5))
            .collect();
        let center = rope_center(unit);
        let end = (center.x.to_f32(), center.y.to_f32());
        let blocked = |(x, y): (i32, i32)| world.in_bounds(x, y) && world.is_blocking(x, y);
        let points = rope_points(&anchors, end, rope.free().to_f32(), blocked);
        clear_of_terrain(&points, rope_reach(zoom), blocked)
    }

    #[test]
    fn the_drawn_rope_stays_off_the_ground() {
        let corner = IRect::new(128, 40, 132, 44);
        let column = IRect::new(118, 49, 118, 50);
        let swing = RopeControl::default();
        let climb = RopeControl {
            up: true,
            ..RopeControl::default()
        };
        let scenes = [
            ("swing", None, (66, 50), swing),
            ("corner", Some(corner), (90, 73), swing),
            ("column", Some(column), (118, 80), climb),
        ];
        for (name, rock, start, control) in scenes {
            let world = scene(rock);
            let (mut unit, mut rope) = hanging(start.0, start.1);
            let mut wrapped = 1;
            for tick in 0..200 {
                assert!(step_rope(&mut rope, &mut unit, &world, control));
                wrapped = wrapped.max(rope.anchors.len());
                if tick % 4 != 0 {
                    continue;
                }
                let center = rope_center(&unit);
                let end = (center.x.to_f32(), center.y.to_f32());
                for zoom in 1..=6 {
                    let reach = rope_reach(zoom as f32);
                    let points = drawn(&rope, &unit, &world, zoom as f32);
                    assert_eq!(points.last(), Some(&end), "{name}");
                    let hook = (
                        rope.anchors[0].cell.x as f32 + 0.5,
                        rope.anchors[0].cell.y as f32 + 0.5,
                    );
                    assert!(
                        segment_length(points[0], hook) <= reach,
                        "{name}: {points:?}"
                    );
                    assert_stroke_clear(&points, reach, &world, name);
                }
            }
            if name == "corner" {
                assert!(wrapped > 1);
            }
        }
    }

    #[test]
    fn a_rope_in_the_open_is_drawn_as_it_is() {
        let points = [(10.5, 5.5), (20.5, 5.5), (20.5, 15.5)];
        assert_eq!(clear_of_terrain(&points, 2.0, |_| false), points);
    }

    #[test]
    fn the_drawn_slack_is_that_of_the_simulated_position() {
        let last = (10.0, 0.0);
        let body = (10.0, 8.0);
        assert_eq!(drawn_rope_length(8.0, last, body, body), 8.0);
        assert_eq!(drawn_rope_length(8.0, last, body, (10.0, 7.25)), 7.25);
        assert_eq!(drawn_rope_length(11.0, last, body, (10.0, 7.25)), 10.25);
        let taut = drawn_rope_length(8.0, last, body, (10.0, 7.25));
        assert_eq!(
            rope_points(&[last], (10.0, 7.25), taut, |_| false),
            [last, (10.0, 7.25)]
        );
    }

    #[test]
    fn the_rope_stays_thick_enough_to_be_seen() {
        for (zoom, thickness) in [(0.5, 2.0), (1.0, 2.0), (2.0, 2.0), (4.0, 4.0)] {
            assert_eq!(rope_thickness(zoom), thickness, "{zoom}");
        }
    }

    #[test]
    fn a_thrown_rope_grows_from_the_unit() {
        let rope = [(0.0, 0.0), (0.0, 10.0), (10.0, 10.0)];
        assert_eq!(thrown_rope(&rope, 0.0), [(10.0, 10.0), (10.0, 10.0)]);
        assert_eq!(thrown_rope(&rope, 0.25), [(10.0, 10.0), (5.0, 10.0)]);
        assert_eq!(
            thrown_rope(&rope, 0.75),
            [(10.0, 10.0), (0.0, 10.0), (0.0, 5.0)]
        );
        assert_eq!(
            thrown_rope(&rope, 1.0),
            [(10.0, 10.0), (0.0, 10.0), (0.0, 0.0)]
        );
    }
}
