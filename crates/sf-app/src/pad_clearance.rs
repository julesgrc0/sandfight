use crate::app::keep_in_view;
use crate::battle_view::{hp_label_rect, outlined};
use crate::camera::Camera;
use crate::layout::Rect;
use crate::mission_framing::TextMetrics;
use crate::stage_camera::StageView;
use crate::touch::{PadLayout, PadParts};
use sf_core::IRect;
use sf_game::{Motion, Unit};

pub(crate) const ACTOR_SPRITE: (i32, i32) = (8, 10);

pub(crate) fn actor_rects(
    camera: &Camera,
    screen: (i32, i32),
    unit: &Unit,
    text: &TextMetrics,
) -> [Rect; 2] {
    let (width, height) = ACTOR_SPRITE;
    let body = unit.rect();
    let left = (body.min_x + body.max_x + 1) / 2 - width / 2;
    let bottom = body.max_y + 1;
    let from = camera.cell_to_screen((left, bottom - height), screen);
    let to = camera.cell_to_screen((left + width, bottom), screen);
    let label = hp_label_rect(
        from,
        (width as f32 * camera.zoom).round() as i32,
        None,
        ((text.measure)(&unit.hp.to_string()), text.line),
        camera.zoom.round() as i32,
    );
    [
        Rect {
            x: from.0,
            y: from.1,
            w: to.0 - from.0,
            h: to.1 - from.1,
        },
        outlined(label, text.scale),
    ]
}

pub(crate) fn veiled_parts(
    pad: &PadLayout,
    camera: &Camera,
    screen: (i32, i32),
    units: &[Unit],
    text: &TextMetrics,
) -> PadParts {
    let pieces: Vec<Rect> = units
        .iter()
        .filter(|unit| unit.alive && unit.motion != Motion::Aboard)
        .flat_map(|unit| actor_rects(camera, screen, unit, text))
        .collect();
    let mut veiled = PadParts::default();
    for (part, rect) in pad.parts() {
        if pieces.iter().any(|piece| piece.intersects(&rect)) {
            veiled.insert(part);
        }
    }
    veiled
}

pub(crate) struct Staging<'a> {
    pub screen: (i32, i32),
    pub grid: (i32, i32),
    pub bounded: bool,
    pub obstacles: Vec<Rect>,
    pub pupil: &'a Unit,
    pub target: Option<&'a Unit>,
    pub core: Option<(IRect, Rect)>,
    pub text: &'a TextMetrics<'a>,
}

impl Staging<'_> {
    fn shifted(&self, view: StageView, (dx, dy): (i32, i32)) -> StageView {
        let level = view.level as f32;
        StageView {
            center: (
                view.center.0 - dx as f32 / level,
                view.center.1 - dy as f32 / level,
            ),
            covered: view.covered + (-dy).max(0),
            ..view
        }
    }

    fn camera(&self, view: StageView) -> Camera {
        let mut camera = Camera::at(view.level as f32, view.center);
        let reach = view.reach(self.grid, camera.zoom);
        keep_in_view(&mut camera, reach, self.screen, self.bounded);
        camera
    }

    fn spills(&self, camera: &Camera, slack: i32) -> bool {
        self.core.is_some_and(|(core, room)| {
            let from = camera.cell_to_screen((core.min_x, core.min_y), self.screen);
            let to = camera.cell_to_screen((core.max_x + 1, core.max_y + 1), self.screen);
            from.0 < room.x - slack
                || from.1 < room.y - slack
                || to.0 > room.x + room.w + slack
                || to.1 > room.y + room.h + slack
        })
    }

    fn hidden(&self, pieces: &[Rect; 2], (dx, dy): (i32, i32)) -> bool {
        pieces.iter().any(|piece| {
            let piece = piece.shifted(dx, dy);
            piece.x < 0
                || piece.y < 0
                || piece.x + piece.w > self.screen.0
                || piece.y + piece.h > self.screen.1
                || self.obstacles.iter().any(|rect| piece.intersects(rect))
        })
    }

    fn cost(&self, view: StageView, seen: &Seen) -> (bool, bool, bool) {
        let camera = self.camera(view);
        let at = camera.cell_to_screen((0, 0), self.screen);
        let moved = (at.0 - seen.anchor.0, at.1 - seen.anchor.1);
        (
            self.hidden(&seen.pupil, moved),
            self.spills(&camera, view.level),
            seen.target
                .is_some_and(|target| self.hidden(&target, moved)),
        )
    }

    fn seen(&self, view: StageView) -> Seen {
        let camera = self.camera(view);
        let pieces = |unit: &Unit| actor_rects(&camera, self.screen, unit, self.text);
        Seen {
            anchor: camera.cell_to_screen((0, 0), self.screen),
            pupil: pieces(self.pupil),
            target: self.target.map(pieces),
        }
    }

    fn shifts(&self, view: StageView, seen: &Seen) -> Vec<(i32, i32)> {
        let mut across = vec![0];
        let mut down = vec![0];
        if let Some((core, room)) = self.core {
            let camera = self.camera(view);
            let from = camera.cell_to_screen((core.min_x, core.min_y), self.screen);
            let to = camera.cell_to_screen((core.max_x + 1, core.max_y + 1), self.screen);
            let slack = view.level;
            across.extend([room.x - slack - from.0, room.x + room.w + slack - to.0]);
            down.extend([room.y - slack - from.1, room.y + room.h + slack - to.1]);
        }
        for piece in seen.pupil.iter().chain(seen.target.iter().flatten()) {
            across.extend([-piece.x, self.screen.0 - piece.x - piece.w]);
            down.extend([-piece.y, self.screen.1 - piece.y - piece.h]);
            for rect in &self.obstacles {
                across.extend([rect.x - piece.x - piece.w, rect.x + rect.w - piece.x]);
                down.extend([rect.y - piece.y - piece.h, rect.y + rect.h - piece.y]);
            }
        }
        for axis in [&mut across, &mut down] {
            axis.sort_unstable();
            axis.dedup();
        }
        let mut shifts: Vec<(i32, i32)> = across
            .iter()
            .flat_map(|dx| down.iter().map(|dy| (*dx, *dy)))
            .collect();
        shifts.sort_unstable_by_key(|(dx, dy)| (dx.abs() + dy.abs(), *dx, *dy));
        shifts
    }

    pub(crate) fn clear(&self, view: StageView) -> StageView {
        let seen = self.seen(view);
        let clear = (false, false, false);
        let mut best = (self.cost(view, &seen), view);
        if best.0 == clear {
            return view;
        }
        for shift in self.shifts(view, &seen) {
            let moved = self.shifted(view, shift);
            let cost = self.cost(moved, &seen);
            if cost < best.0 {
                best = (cost, moved);
                if cost == clear {
                    break;
                }
            }
        }
        best.1
    }
}

struct Seen {
    anchor: (i32, i32),
    pupil: [Rect; 2],
    target: Option<[Rect; 2]>,
}
