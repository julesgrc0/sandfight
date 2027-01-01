use crate::app::keep_in_view;
use crate::battle_view::{Head, hp_label_rect, marker_zone, outlined, stack_heads};
use crate::camera::Camera;
use crate::layout::Rect;
use crate::mission_framing::TextMetrics;
use crate::stage_camera::StageView;
use crate::target_arrow::{Sight, bobbed};
use crate::touch::{PadLayout, PadParts};
use crate::widget_style::card_shadow;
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Crown {
    Marker,
    Arrow,
}

pub(crate) fn crowned_rects(
    camera: &Camera,
    screen: (i32, i32),
    crowned: &[(&Unit, Crown)],
    (text, scale): (&TextMetrics, i32),
    taken: &[Rect],
) -> Vec<[Rect; 3]> {
    let actors: Vec<[Rect; 2]> = crowned
        .iter()
        .map(|(unit, _)| actor_rects(camera, screen, unit, text))
        .collect();
    let heads: Vec<Head> = crowned
        .iter()
        .zip(&actors)
        .map(|(&(unit, crown), &[body, number])| {
            let marker = (crown == Crown::Marker).then(|| {
                marker_zone(
                    body.x + body.w / 2,
                    number.y + text.scale - camera.zoom.round() as i32,
                    camera.zoom,
                )
            });
            let aim = (crown == Crown::Arrow).then_some((body.x + body.w / 2, body.y + body.h / 2));
            Head {
                unit: unit.id,
                number,
                marker,
                aim,
            }
        })
        .collect();
    let sight = Sight {
        works: &[],
        targets: &[],
        area: Rect {
            x: 0,
            y: 0,
            w: screen.0,
            h: screen.1,
        },
        taken: taken.to_vec(),
        scale,
    };
    let active = crowned
        .iter()
        .find(|(_, crown)| *crown == Crown::Marker)
        .map(|(unit, _)| unit.id);
    let stacked = stack_heads(&heads, active, Some(&sight), &mut Vec::new());
    actors
        .iter()
        .zip(&heads)
        .zip(stacked)
        .map(|((&[body, number], head), stacked)| {
            let lifted = number.shifted(0, -stacked.lift);
            let crown = match (stacked.arrow, head.marker) {
                (Some(arrow), _) => bobbed(&arrow.frame, scale),
                (None, Some(marker)) => marker.shifted(0, -stacked.lift),
                (None, None) => lifted,
            };
            [body, lifted, crown]
        })
        .collect()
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
    staged: i32,
    level: i32,
    obstacles: Vec<Rect>,
    chips: Vec<Rect>,
    shift: (i32, i32),
    hidden: bool,
    spill: i32,
}

impl HeldShift {
    pub(crate) fn chips(&self) -> &[Rect] {
        &self.chips
    }
}

pub(crate) struct Staging<'a> {
    pub stamp: Stamp,
    pub screen: (i32, i32),
    pub grid: (i32, i32),
    pub bounded: bool,
    pub obstacles: Vec<Rect>,
    pub covered: Vec<Rect>,
    pub chips: Vec<Rect>,
    pub pupil: &'a Unit,
    pub targets: Vec<&'a Unit>,
    pub marked: Vec<(IRect, i32)>,
    pub scale: i32,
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

    fn pieces(&self, camera: &Camera) -> Vec<[Rect; 3]> {
        let crowned: Vec<(&Unit, Crown)> = std::iter::once((self.pupil, Crown::Marker))
            .chain(self.targets.iter().map(|&unit| (unit, Crown::Arrow)))
            .collect();
        let taken: Vec<Rect> = self
            .covered
            .iter()
            .map(|rect| Rect {
                w: rect.w + card_shadow(self.scale),
                h: rect.h + card_shadow(self.scale),
                ..*rect
            })
            .collect();
        crowned_rects(
            camera,
            self.screen,
            &crowned,
            (self.text, self.scale),
            &taken,
        )
    }

    fn marked_pieces(&self, camera: &Camera) -> impl Iterator<Item = [Rect; 3]> {
        let sight = Sight {
            works: &[],
            targets: &[],
            area: Rect {
                x: 0,
                y: 0,
                w: self.screen.0,
                h: self.screen.1,
            },
            taken: Vec::new(),
            scale: self.scale,
        };
        let camera = *camera;
        self.marked.iter().map(move |&(area, hp)| {
            let from = camera.cell_to_screen((area.min_x, area.min_y), self.screen);
            let to = camera.cell_to_screen((area.max_x + 1, area.max_y + 1), self.screen);
            let body = Rect {
                x: from.0,
                y: from.1,
                w: to.0 - from.0,
                h: to.1 - from.1,
            };
            let digits = hp.to_string();
            let written = ((self.text.measure)(&digits), self.text.line);
            let gap = camera.zoom.round() as i32;
            let number = hp_label_rect((body.x, body.y), body.w, None, written, gap);
            let number = outlined(number, self.text.scale);
            [body, number, sight.mark_zone(&number)]
        })
    }

    fn hidden(&self, pieces: &[Rect], (dx, dy): (i32, i32)) -> bool {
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
        let pieces = self.pieces(&camera);
        (
            self.hidden(&pieces[0], (0, 0)),
            self.spill(&camera, view.level),
        )
    }

    fn cost(&self, view: StageView, seen: &Seen) -> Cost {
        let camera = self.camera(view);
        let at = camera.cell_to_screen((0, 0), self.screen);
        let moved = (at.0 - seen.anchor.0, at.1 - seen.anchor.1);
        (
            self.hidden(&seen.pupil, moved),
            self.spill(&camera, view.level) > 0,
            seen.targets
                .iter()
                .flatten()
                .filter(|piece| self.hidden(std::slice::from_ref(piece), moved))
                .count(),
            self.under_chips(seen, moved),
        )
    }

    pub(crate) fn veiled(&self, view: StageView) -> usize {
        self.under_chips(&self.seen(view), (0, 0))
    }

    fn under_chips(&self, seen: &Seen, (dx, dy): (i32, i32)) -> usize {
        std::iter::once(&seen.pupil)
            .chain(&seen.targets)
            .flatten()
            .map(|piece| piece.shifted(dx, dy))
            .filter(|piece| self.chips.iter().any(|chip| chip.intersects(piece)))
            .count()
    }

    fn seen(&self, view: StageView) -> Seen {
        let camera = self.camera(view);
        let pieces = self.pieces(&camera);
        Seen {
            anchor: camera.cell_to_screen((0, 0), self.screen),
            pupil: pieces[0],
            targets: pieces[1..]
                .iter()
                .copied()
                .chain(self.marked_pieces(&camera))
                .collect(),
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
        for piece in seen.pupil.iter().chain(seen.targets.iter().flatten()) {
            across.extend([-piece.x, self.screen.0 - piece.x - piece.w]);
            down.extend([-piece.y, self.screen.1 - piece.y - piece.h]);
            for rect in &self.obstacles {
                across.extend([rect.x - piece.x - piece.w, rect.x + rect.w - piece.x]);
                down.extend([rect.y - piece.y - piece.h, rect.y + rect.h - piece.y]);
            }
        }
        for body in std::iter::once(&seen.pupil).chain(&seen.targets).flatten() {
            for chip in &self.chips {
                across.extend([chip.x - body.x - body.w, chip.x + chip.w - body.x]);
                down.extend([chip.y - body.y - body.h, chip.y + chip.h - body.y]);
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
        if best.0.0 || best.0.2 > 0 || best.0.3 > 0 {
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
        best: &mut (Cost, (i32, i32)),
    ) {
        let away = |(dx, dy): (i32, i32)| (dx - from.0).abs() + (dy - from.1).abs();
        shifts.sort_unstable_by_key(|shift| (away(*shift), *shift));
        for shift in shifts {
            let cost = self.cost(self.shifted(view, shift), seen);
            if (cost, away(shift)) < (best.0, away(best.1)) {
                *best = (cost, shift);
            }
            if cost == CLEAR {
                break;
            }
        }
    }

    fn widest(&self, views: &[StageView], from: (i32, i32)) -> (StageView, (i32, i32)) {
        let found = |view: &StageView| {
            let shift = self.search(*view, from);
            let seen = self.seen(*view);
            let cost = self.cost(self.shifted(*view, shift), &seen);
            (cost, (*view, shift))
        };
        let first = found(&views[0]);
        if first.0 == CLEAR {
            return first.1;
        }
        views[1..]
            .iter()
            .map(found)
            .find(|(cost, _)| *cost == CLEAR)
            .unwrap_or(first)
            .1
    }

    pub(crate) fn clear(
        &self,
        views: &[StageView],
        held: Option<&HeldShift>,
    ) -> (StageView, HeldShift) {
        let staged = views[0].level;
        let held = held.filter(|held| {
            held.stamp == self.stamp
                && held.screen == self.screen
                && held.staged == staged
                && held.obstacles == self.obstacles
                && held.chips == self.chips
        });
        let kept = held.and_then(|held| {
            let view = views.iter().find(|view| view.level == held.level)?;
            Some((held, *view))
        });
        if let Some((held, view)) = kept {
            let moved = self.shifted(view, held.shift);
            let (hidden, spill) = self.standing(moved);
            if hidden <= held.hidden && spill <= held.spill {
                return (moved, held.clone());
            }
        }
        let settled = kept.map(|(_, view)| view);
        let choices = settled.as_ref().map_or(views, std::slice::from_ref);
        let (view, shift) = self.widest(choices, held.map_or((0, 0), |held| held.shift));
        let moved = self.shifted(view, shift);
        let (hidden, spill) = self.standing(moved);
        let held = HeldShift {
            stamp: self.stamp,
            screen: self.screen,
            staged,
            level: view.level,
            obstacles: self.obstacles.clone(),
            chips: self.chips.clone(),
            shift,
            hidden,
            spill,
        };
        (moved, held)
    }
}

type Cost = (bool, bool, usize, usize);

const CLEAR: Cost = (false, false, 0, 0);

struct Seen {
    anchor: (i32, i32),
    pupil: [Rect; 3],
    targets: Vec<[Rect; 3]>,
}
