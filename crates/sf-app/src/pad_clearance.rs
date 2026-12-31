use crate::app::keep_in_view;
use crate::battle_view::{hp_label_rect, outlined};
use crate::camera::Camera;
use crate::layout::Rect;
use crate::mission_framing::TextMetrics;
use crate::stage_camera::StageView;
use crate::touch::{PadLayout, PadParts};
use sf_core::IRect;
use sf_game::{Motion, Unit, WeaponKind};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Stamp {
    pub step: usize,
    pub weapon: WeaponKind,
    pub bubble: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldShift {
    stamp: Stamp,
    screen: (i32, i32),
    level: i32,
    obstacles: Vec<Rect>,
    shift: (i32, i32),
    hidden: bool,
    spill: i32,
}

pub(crate) struct Staging<'a> {
    pub stamp: Stamp,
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

    fn spill(&self, camera: &Camera, slack: i32) -> i32 {
        self.core.map_or(0, |(core, room)| {
            let from = camera.cell_to_screen((core.min_x, core.min_y), self.screen);
            let to = camera.cell_to_screen((core.max_x + 1, core.max_y + 1), self.screen);
            [
                room.x - slack - from.0,
                room.y - slack - from.1,
                to.0 - room.x - room.w - slack,
                to.1 - room.y - room.h - slack,
            ]
            .into_iter()
            .map(|over| over.max(0))
            .sum()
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

    fn standing(&self, view: StageView) -> (bool, i32) {
        let camera = self.camera(view);
        let pieces = actor_rects(&camera, self.screen, self.pupil, self.text);
        (
            self.hidden(&pieces, (0, 0)),
            self.spill(&camera, view.level),
        )
    }

    fn cost(&self, view: StageView, seen: &Seen) -> (bool, bool, bool) {
        let camera = self.camera(view);
        let at = camera.cell_to_screen((0, 0), self.screen);
        let moved = (at.0 - seen.anchor.0, at.1 - seen.anchor.1);
        (
            self.hidden(&seen.pupil, moved),
            self.spill(&camera, view.level) > 0,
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

    fn offsets(&self, view: StageView, seen: &Seen) -> (Vec<i32>, Vec<i32>) {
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
        (across, down)
    }

    fn search(&self, view: StageView, from: (i32, i32)) -> (i32, i32) {
        let seen = self.seen(view);
        let (across, down) = self.offsets(view, &seen);
        let single: Vec<(i32, i32)> = across
            .iter()
            .flat_map(|dx| [(*dx, 0), (*dx, from.1)])
            .chain(down.iter().flat_map(|dy| [(0, *dy), (from.0, *dy)]))
            .chain([from])
            .collect();
        let mut best = (self.cost(view, &seen), (0, 0));
        self.improve(view, &seen, from, single, &mut best);
        if best.0.0 {
            let pairs = across
                .iter()
                .flat_map(|dx| down.iter().map(|dy| (*dx, *dy)))
                .collect();
            self.improve(view, &seen, from, pairs, &mut best);
        }
        best.1
    }

    fn improve(
        &self,
        view: StageView,
        seen: &Seen,
        from: (i32, i32),
        mut shifts: Vec<(i32, i32)>,
        best: &mut ((bool, bool, bool), (i32, i32)),
    ) {
        let away = |(dx, dy): (i32, i32)| (dx - from.0).abs() + (dy - from.1).abs();
        shifts.sort_unstable_by_key(|shift| (away(*shift), *shift));
        for shift in shifts {
            let cost = self.cost(self.shifted(view, shift), seen);
            if (cost, away(shift)) < (best.0, away(best.1)) {
                *best = (cost, shift);
            }
            if cost == (false, false, false) {
                break;
            }
        }
    }

    pub(crate) fn clear(
        &self,
        view: StageView,
        held: Option<&HeldShift>,
    ) -> (StageView, HeldShift) {
        let held = held.filter(|held| {
            held.stamp == self.stamp
                && held.screen == self.screen
                && held.level == view.level
                && held.obstacles == self.obstacles
        });
        if let Some(held) = held {
            let moved = self.shifted(view, held.shift);
            let (hidden, spill) = self.standing(moved);
            if hidden <= held.hidden && spill <= held.spill {
                return (moved, held.clone());
            }
        }
        let shift = self.search(view, held.map_or((0, 0), |held| held.shift));
        let moved = self.shifted(view, shift);
        let (hidden, spill) = self.standing(moved);
        let held = HeldShift {
            stamp: self.stamp,
            screen: self.screen,
            level: view.level,
            obstacles: self.obstacles.clone(),
            shift,
            hidden,
            spill,
        };
        (moved, held)
    }
}

struct Seen {
    anchor: (i32, i32),
    pupil: [Rect; 2],
    target: Option<[Rect; 2]>,
}
