use crate::battle_view::place_near;
use crate::layout::Rect;
use crate::mission_layout::BOB;
use crate::mission_layout::MARK_ICON;
use sf_core::IRect;

pub const ARROW_DISC: i32 = 13;
pub const ARROW_LENGTH: i32 = 16;
pub const ARROW_TIP: (i32, i32) = (7, 4);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pointing {
    Down,
    Left,
    Up,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TargetArrow {
    pub frame: Rect,
    pub pointing: Pointing,
}

pub fn arrow_size(pointing: Pointing, scale: i32) -> (i32, i32) {
    match pointing {
        Pointing::Down | Pointing::Up => (ARROW_DISC * scale, ARROW_LENGTH * scale),
        Pointing::Left | Pointing::Right => (ARROW_LENGTH * scale, ARROW_DISC * scale),
    }
}

impl TargetArrow {
    fn at(x: i32, y: i32, pointing: Pointing, scale: i32) -> TargetArrow {
        let (w, h) = arrow_size(pointing, scale);
        TargetArrow {
            frame: Rect { x, y, w, h },
            pointing,
        }
    }

    pub fn disc(&self, scale: i32) -> Rect {
        let out = (ARROW_LENGTH - ARROW_DISC) * scale;
        let (x, y) = match self.pointing {
            Pointing::Down | Pointing::Right => (0, 0),
            Pointing::Left => (out, 0),
            Pointing::Up => (0, out),
        };
        Rect {
            x: self.frame.x + x,
            y: self.frame.y + y,
            w: ARROW_DISC * scale,
            h: ARROW_DISC * scale,
        }
    }

    pub fn tip(&self, scale: i32) -> Rect {
        let (wide, deep) = (ARROW_TIP.0 * scale, ARROW_TIP.1 * scale);
        let middle = (ARROW_DISC - ARROW_TIP.0) / 2 * scale;
        let far = (ARROW_LENGTH - ARROW_TIP.1) * scale;
        let (x, y, w, h) = match self.pointing {
            Pointing::Down => (middle, far, wide, deep),
            Pointing::Up => (middle, 0, wide, deep),
            Pointing::Left => (0, middle, deep, wide),
            Pointing::Right => (far, middle, deep, wide),
        };
        Rect {
            x: self.frame.x + x,
            y: self.frame.y + y,
            w,
            h,
        }
    }

    pub fn point(&self) -> (i32, i32) {
        let frame = self.frame;
        let (x, y) = (frame.x + frame.w / 2, frame.y + frame.h / 2);
        match self.pointing {
            Pointing::Down => (x, frame.y + frame.h),
            Pointing::Up => (x, frame.y),
            Pointing::Left => (frame.x, y),
            Pointing::Right => (frame.x + frame.w, y),
        }
    }
}

pub fn bobbed(rect: &Rect, scale: i32) -> Rect {
    Rect {
        y: rect.y - BOB * scale,
        h: rect.h + 2 * BOB * scale,
        ..*rect
    }
}

fn unbobbed(rect: &Rect, scale: i32) -> Rect {
    bobbed(rect, -scale)
}

pub fn edge_side(area: &Rect, point: (i32, i32)) -> Option<Pointing> {
    let beyond = |point: i32, start: i32, length: i32| {
        (point - start).min(0) + (point - start - length + 1).max(0)
    };
    match (
        beyond(point.0, area.x, area.w),
        beyond(point.1, area.y, area.h),
    ) {
        (0, 0) => None,
        (x, y) if x.abs() >= y.abs() && x < 0 => Some(Pointing::Left),
        (x, y) if x.abs() >= y.abs() => Some(Pointing::Right),
        (_, y) if y < 0 => Some(Pointing::Up),
        _ => Some(Pointing::Down),
    }
}

#[derive(Clone, Debug)]
pub struct Sight<'a> {
    pub targets: &'a [IRect],
    pub works: &'a [IRect],
    pub area: Rect,
    pub taken: Vec<Rect>,
    pub scale: i32,
}

impl Sight<'_> {
    pub fn aims_at(&self, area: IRect) -> bool {
        self.targets.contains(&area)
    }

    fn clear(&self, rect: &Rect) -> bool {
        let area = self.area;
        rect.x >= area.x
            && rect.y >= area.y
            && rect.x + rect.w <= area.x + area.w
            && rect.y + rect.h <= area.y + area.h
            && !self.taken.iter().any(|taken| taken.intersects(rect))
    }

    pub fn owns(&self, area: IRect) -> bool {
        self.works.contains(&area)
    }

    pub fn mark_zone(&self, number: &Rect) -> Rect {
        let side = MARK_ICON * self.scale;
        let above = Rect {
            x: number.x + number.w / 2 - side / 2,
            y: number.y - side - 1,
            w: side,
            h: side,
        };
        if self.clear(&above) {
            return above;
        }
        Rect {
            x: number.x + number.w + number.h / 2,
            y: number.y + number.h / 2 - side / 2,
            ..above
        }
    }

    pub fn mark_settle(&self, placed: &mut Vec<Rect>, zone: Rect) -> Rect {
        if self.clear(&zone) {
            return zone;
        }
        place_near(placed, &self.taken, zone, 0, &self.area)
    }

    pub(crate) fn over(&self, number: &Rect) -> Rect {
        let (w, h) = arrow_size(Pointing::Down, self.scale);
        let tall = h + 2 * BOB * self.scale;
        Rect {
            x: number.x + number.w / 2 - w / 2,
            y: number.y - tall - 1,
            w,
            h: tall,
        }
    }

    pub fn reserves(&self, body: (i32, i32), number: &Rect) -> Option<Rect> {
        let seen = edge_side(&self.area, body).is_none();
        Some(self.over(number)).filter(|zone| seen && self.clear(zone))
    }

    pub fn settle(
        &self,
        placed: &mut Vec<Rect>,
        body: (i32, i32),
        number: Rect,
        reserved: Option<Rect>,
    ) -> TargetArrow {
        if let Some(pointing) = edge_side(&self.area, body) {
            return self.at_edge(placed, body, pointing);
        }
        if let Some(zone) = reserved.filter(|zone| self.clear(zone)) {
            return self.pointing_down(&unbobbed(&zone, self.scale));
        }
        self.beside(placed, number)
    }

    fn pointing_down(&self, frame: &Rect) -> TargetArrow {
        TargetArrow::at(frame.x, frame.y, Pointing::Down, self.scale)
    }

    fn beside(&self, placed: &mut Vec<Rect>, number: Rect) -> TargetArrow {
        let scale = self.scale;
        let y = number.y + number.h / 2 - ARROW_DISC * scale / 2;
        let width = ARROW_LENGTH * scale;
        let sides = [
            (number.x + number.w + number.h / 2, Pointing::Left),
            (number.x - number.h / 2 - width, Pointing::Right),
        ]
        .map(|(x, pointing)| TargetArrow::at(x, y, pointing, scale));
        let free = sides.into_iter().find(|arrow| {
            let zone = bobbed(&arrow.frame, scale);
            self.clear(&zone) && !placed.iter().any(|other| other.intersects(&zone))
        });
        match free {
            Some(arrow) => {
                placed.push(bobbed(&arrow.frame, scale));
                arrow
            }
            None => self.settled(placed, sides[0]),
        }
    }

    fn settled(&self, placed: &mut Vec<Rect>, arrow: TargetArrow) -> TargetArrow {
        let zone = bobbed(&arrow.frame, self.scale);
        let spot = place_near(placed, &self.taken, zone, 0, &self.area);
        let frame = unbobbed(&spot, self.scale);
        TargetArrow { frame, ..arrow }
    }

    fn at_edge(
        &self,
        placed: &mut Vec<Rect>,
        target: (i32, i32),
        pointing: Pointing,
    ) -> TargetArrow {
        let (w, h) = arrow_size(pointing, self.scale);
        let area = self.area;
        let bob = BOB * self.scale;
        let x = (target.0 - w / 2).clamp(area.x, area.x + area.w - w);
        let y = (target.1 - h / 2).clamp(area.y + bob, area.y + area.h - h - bob);
        self.settled(placed, TargetArrow::at(x, y, pointing, self.scale))
    }
}
