use crate::camera::Camera;
use crate::hud::wind_size;
use crate::layout::{Rect, shared_widths};
use crate::menu_plan::MenuMetrics;
use crate::safe_layout::SafeScreen;
use crate::touch::{PadLayout, PadPart};
use sf_assets::Icon;
use sf_core::IRect;

const MARGIN: i32 = 3;
const PAD: i32 = 5;
const ICON: i32 = 16;
const LINE: i32 = 11;
const LINE_GAP: i32 = 2;
const PORTRAIT: i32 = 24;
const COMPACT_PORTRAIT: i32 = 12;
const COMPACT_BELOW: i32 = 240;
const WIND_PAD: i32 = 3;
const PROGRESS: i32 = 34;
const PIP: i32 = 6;
const PIP_GAP: i32 = 3;
const CAP: i32 = 17;
const CAP_GAP: i32 = 2;
const CHIP_PAD: i32 = 3;
const CHIP_GAP: i32 = 4;
const CARD_WIDTH: i32 = 224;
const CARD_PORTRAIT: i32 = 36;
const CARD_TITLE: i32 = 24;
const ICON_SLOT: i32 = 6 + ICON;
pub const MARK_MARGIN: i32 = 2;
pub const MARK_ICON: i32 = 16;
pub const MARK_GAP: i32 = 3;
pub const BOB: i32 = 2;
const STAR_SIDE: i32 = 7;
const STARS_WIDTH: i32 = 23;
const STAR_ROW: i32 = 14;

#[derive(Clone, Copy, Debug)]
pub struct PanelContent {
    pub widest_objective: i32,
    pub title_width: i32,
    pub steps: usize,
    pub measured: bool,
    pub status_width: i32,
    pub pausable: bool,
    pub starred: bool,
    pub hint: Option<i32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissionPanel {
    pub frame: Rect,
    pub portrait: Rect,
    pub title: Option<Rect>,
    pub status: Option<Rect>,
    pub icon: Rect,
    pub objective: Rect,
    pub progress: Option<Rect>,
    pub pips: Vec<Rect>,
    pub pause: Option<Rect>,
    pub stars: Option<Rect>,
    pub bulb: Option<Rect>,
    pub bulb_cap: Option<Rect>,
}

struct Column {
    pause: Option<Rect>,
    bulb: Option<Rect>,
    cap: Option<Rect>,
}

struct Buttons {
    cap: i32,
    pause: bool,
    bulb: bool,
}

impl Buttons {
    fn of(content: PanelContent, scale: i32) -> Buttons {
        Buttons {
            cap: content.hint.map_or(0, |cap| (cap + scale - 1) / scale),
            pause: content.pausable,
            bulb: content.hint.is_some(),
        }
    }

    fn pause_width(&self) -> i32 {
        if self.pause { ICON + PAD } else { 0 }
    }

    fn bulb_width(&self) -> i32 {
        let cap = if self.cap > 0 { self.cap + CAP_GAP } else { 0 };
        if self.bulb { ICON + PAD + cap } else { 0 }
    }

    fn width(&self) -> i32 {
        self.pause_width() + self.bulb_width()
    }

    fn column_height(&self) -> i32 {
        let cap = if self.cap > 0 { CAP + CAP_GAP } else { 0 };
        ICON + CAP_GAP + cap + ICON
    }

    fn column(&self, frame: Rect, columned: bool, top: i32) -> Column {
        if !columned {
            let lifted = |rect: Rect| Rect { y: top, ..rect };
            return Column {
                pause: self.pause_rect(frame),
                bulb: self.bulb_rect(frame).map(lifted),
                cap: self.cap_rect(frame).map(lifted),
            };
        }
        let x = frame.x + frame.w - PAD - ICON;
        let y = frame.y + (frame.h - self.column_height()) / 2;
        let cap = (self.cap > 0).then(|| Rect {
            x: x + (ICON - self.cap) / 2,
            y: y + ICON + CAP_GAP,
            w: self.cap,
            h: CAP,
        });
        let under = cap.map_or(y + ICON, |cap| cap.y + cap.h);
        Column {
            bulb: Some(Rect {
                x,
                y,
                w: ICON,
                h: ICON,
            }),
            cap,
            pause: Some(Rect {
                x,
                y: under + CAP_GAP,
                w: ICON,
                h: ICON,
            }),
        }
    }

    fn pause_rect(&self, frame: Rect) -> Option<Rect> {
        self.pause
            .then(|| beside_edge(frame, frame.x + frame.w - PAD - ICON, ICON, ICON))
    }

    fn bulb_x(&self, frame: Rect) -> i32 {
        frame.x + frame.w - PAD - self.pause_width() - ICON
    }

    fn bulb_rect(&self, frame: Rect) -> Option<Rect> {
        self.bulb
            .then(|| beside_edge(frame, self.bulb_x(frame), ICON, ICON))
    }

    fn cap_rect(&self, frame: Rect) -> Option<Rect> {
        (self.cap > 0).then(|| {
            beside_edge(
                frame,
                self.bulb_x(frame) - CAP_GAP - self.cap,
                self.cap,
                CAP,
            )
        })
    }
}

fn beside_edge(frame: Rect, x: i32, w: i32, h: i32) -> Rect {
    Rect {
        x,
        y: frame.y + (frame.h - h) / 2,
        w,
        h,
    }
}

fn pips_width(steps: usize) -> i32 {
    if steps < 2 {
        return 0;
    }
    steps as i32 * (PIP + PIP_GAP) - PIP_GAP
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindBox {
    pub frame: Rect,
    pub label: Rect,
    pub gauge: Rect,
}

pub fn wind_box(safe: &SafeScreen, panel: &Rect, label: (i32, i32)) -> WindBox {
    let scale = safe.scale;
    let gap = MARGIN * scale;
    let pad = WIND_PAD * scale;
    let (width, height) = wind_size(scale);
    let taken = label.0 + pad;
    let (w, h) = (taken + width + 2 * pad, height + 2 * pad);
    let beside = panel.x + panel.w + gap;
    let lacks_height = safe.area.h / scale < COMPACT_BELOW;
    let (x, y) = if lacks_height && beside + w <= safe.area.x + safe.area.w {
        (beside, panel.y + ((panel.h - h) / 2).max(0))
    } else {
        (panel.x + (panel.w - w) / 2, panel.y + panel.h + gap)
    };
    WindBox {
        frame: Rect { x, y, w, h },
        label: Rect {
            x: x + pad,
            y: y + (h - label.1) / 2,
            w: label.0,
            h: label.1,
        },
        gauge: Rect {
            x: x + pad + taken,
            y: y + pad,
            w: width,
            h: height,
        },
    }
}

pub fn mission_panel(safe: &SafeScreen, content: PanelContent) -> MissionPanel {
    let scale = safe.scale;
    let room = safe.area.w / scale - 2 * MARGIN;
    let compact = safe.area.h / scale < COMPACT_BELOW;
    let portrait = if compact { COMPACT_PORTRAIT } else { PORTRAIT };
    let pips = pips_width(content.steps);
    let after = |width: i32| if width > 0 { width + PAD } else { 0 };
    let tail = if content.measured { PROGRESS } else { 0 };
    let right = if compact {
        after(tail) + after(pips)
    } else {
        after(tail.max(pips))
    };
    let buttons = Buttons::of(content, scale);
    let fixed = PAD + portrait + PAD + PAD + right + buttons.width();
    let units = |pixels: i32| (pixels + scale - 1) / scale;
    let status = units(content.status_width);
    let starred = after(if content.starred { STARS_WIDTH } else { 0 });
    let title = starred
        + match compact {
            true => status,
            false if status > 0 => units(content.title_width) + PAD + status,
            false => units(content.title_width),
        };
    let wanted = title.max(ICON + LINE_GAP + units(content.widest_objective));
    if !compact && wanted > room - fixed {
        return stacked_panel(safe, content);
    }
    let text = wanted.min(room - fixed).max(1);
    let lines = if ICON + LINE_GAP + units(content.widest_objective) <= text {
        1
    } else {
        2
    };
    let written = lines * LINE;
    let heading = if compact && status == 0 {
        0
    } else {
        LINE + LINE_GAP
    };
    let inner = (heading + written).max(portrait).max(ICON);
    let width = fixed + text;
    let frame = Rect {
        x: safe.area.x / scale + (safe.area.w / scale - width) / 2,
        y: safe.area.y / scale + MARGIN,
        w: width,
        h: inner + 2 * CHIP_PAD + LINE_GAP,
    };
    let top = frame.y + (frame.h - heading - written) / 2;
    let text_x = frame.x + PAD + portrait + PAD;
    let right_x = text_x + text + PAD;
    let middle = |x: i32, w: i32, h: i32| Rect {
        x,
        y: frame.y + (frame.h - h) / 2,
        w,
        h,
    };
    let row = |x: i32, y: i32, w: i32| Rect { x, y, w, h: LINE };
    let below = top + heading;
    let pips_row = if compact {
        frame.y + (frame.h - PIP) / 2
    } else {
        top + (LINE - PIP) / 2
    };
    let pips_x = right_x + if compact { after(tail) } else { 0 };
    let beside = if status > 0 { status + PAD } else { 0 };
    let status_left = if compact { 0 } else { text - status };
    let status_room = if compact && content.starred {
        status.min(text - starred)
    } else {
        text - status_left
    };
    let title_room = text - beside - starred;
    let titled = if content.starred {
        units(content.title_width).min(title_room)
    } else {
        title_room
    };
    let after_text = if compact { status_room } else { titled };
    MissionPanel {
        stars: content
            .starred
            .then(|| stars_rect(text_x + after_text + PAD, top).scaled(scale)),
        portrait: middle(frame.x + PAD, portrait, portrait).scaled(scale),
        title: (!compact).then(|| row(text_x, top, titled).scaled(scale)),
        status: (status > 0).then(|| row(text_x + status_left, top, status_room).scaled(scale)),
        icon: Rect {
            x: text_x,
            y: below + (written - ICON) / 2,
            w: ICON,
            h: ICON,
        }
        .scaled(scale),
        objective: Rect {
            x: text_x + ICON + LINE_GAP,
            y: below,
            w: text - ICON - LINE_GAP,
            h: written,
        }
        .scaled(scale),
        progress: content
            .measured
            .then(|| row(right_x, below + (written - LINE) / 2, PROGRESS).scaled(scale)),
        pips: (0..if pips > 0 { content.steps as i32 } else { 0 })
            .map(|index| {
                Rect {
                    x: pips_x + index * (PIP + PIP_GAP),
                    y: pips_row,
                    w: PIP,
                    h: PIP,
                }
                .scaled(scale)
            })
            .collect(),
        pause: buttons.pause_rect(frame).map(|rect| rect.scaled(scale)),
        bulb: buttons.bulb_rect(frame).map(|rect| rect.scaled(scale)),
        bulb_cap: buttons.cap_rect(frame).map(|rect| rect.scaled(scale)),
        frame: frame.scaled(scale),
    }
}

fn stars_rect(x: i32, top: i32) -> Rect {
    Rect {
        x,
        y: top + (LINE - STAR_SIDE) / 2,
        w: STARS_WIDTH,
        h: STAR_SIDE,
    }
}

fn stacked_panel(safe: &SafeScreen, content: PanelContent) -> MissionPanel {
    let scale = safe.scale;
    let room = safe.area.w / scale - 2 * MARGIN;
    let pips = pips_width(content.steps);
    let buttons = Buttons::of(content, scale);
    let fixed = PAD + PORTRAIT + PAD + PAD + buttons.pause_width();
    let text = (room - fixed).max(1);
    let objective = ICON + LINE_GAP + (content.widest_objective + scale - 1) / scale;
    let written = if objective <= text { LINE } else { 2 * LINE };
    let second = if content.status_width > 0 {
        LINE + LINE_GAP
    } else {
        0
    };
    let heading = LINE + LINE_GAP + second;
    let columned = buttons.bulb && buttons.pause;
    let topped = buttons.bulb && !buttons.pause;
    let heading = if topped { heading.max(CAP) } else { heading };
    let headed = if topped {
        text - buttons.bulb_width()
    } else {
        text
    };
    let title_width = (content.title_width + scale - 1) / scale;
    let pips_room = if pips > 0 { pips + PAD } else { 0 };
    let lowered = topped && second > 0 && title_width > headed - pips_room;
    let top_pips = if lowered { 0 } else { pips_room };
    let pips_line = if lowered { PIP + LINE_GAP } else { 0 };
    let heading = heading + pips_line;
    let beside = content.starred && title_width + PAD + STARS_WIDTH <= headed - top_pips;
    let under = content.starred && !beside;
    let counted = PORTRAIT + if content.measured { LINE_GAP + LINE } else { 0 };
    let side = counted + if under { LINE_GAP + STAR_SIDE } else { 0 };
    let frame = Rect {
        x: safe.area.x / scale + MARGIN,
        y: safe.area.y / scale + MARGIN,
        w: fixed + text,
        h: (heading + written)
            .max(side)
            .max(if columned { buttons.column_height() } else { 0 })
            + 2 * CHIP_PAD
            + LINE_GAP,
    };
    let top = frame.y + (frame.h - heading - written) / 2;
    let below = top + heading;
    let column = buttons.column(frame, columned, top);
    let left = frame.x + PAD;
    let left_top = frame.y + (frame.h - side) / 2;
    let text_x = left + PORTRAIT + PAD;
    let rect = |x: i32, y: i32, w: i32, h: i32| Rect { x, y, w, h }.scaled(scale);
    let titled = if beside {
        title_width
    } else {
        headed - top_pips
    };
    let stars = if beside {
        stars_rect(text_x + titled + PAD, top)
    } else {
        Rect {
            x: left + (PORTRAIT - STARS_WIDTH) / 2,
            y: left_top + counted + LINE_GAP,
            w: STARS_WIDTH,
            h: STAR_SIDE,
        }
    };
    MissionPanel {
        stars: content.starred.then(|| stars.scaled(scale)),
        portrait: rect(left, left_top, PORTRAIT, PORTRAIT),
        title: Some(rect(text_x, top, titled, LINE)),
        status: (second > 0).then(|| rect(text_x, top + LINE + LINE_GAP, headed, LINE)),
        icon: rect(text_x, below + (written - ICON) / 2, ICON, ICON),
        objective: rect(
            text_x + ICON + LINE_GAP,
            below,
            text - ICON - LINE_GAP,
            written,
        ),
        progress: content
            .measured
            .then(|| rect(left, left_top + PORTRAIT + LINE_GAP, PORTRAIT, LINE)),
        pips: (0..if pips > 0 { content.steps as i32 } else { 0 })
            .map(|index| {
                let x = text_x + headed - pips + index * (PIP + PIP_GAP);
                let y = if lowered {
                    below - LINE_GAP - PIP
                } else {
                    top + (LINE - PIP) / 2
                };
                rect(x, y, PIP, PIP)
            })
            .collect(),
        pause: column.pause.map(|rect| rect.scaled(scale)),
        bulb: column.bulb.map(|rect| rect.scaled(scale)),
        bulb_cap: column.cap.map(|rect| rect.scaled(scale)),
        frame: frame.scaled(scale),
    }
}

pub fn counter_text(done: u32, wanted: u32, width: i32, scale: i32) -> String {
    if width < PROGRESS * scale {
        format!("{done}/{wanted}")
    } else {
        format!("{done} / {wanted}")
    }
}

pub fn mark_rect(camera: &Camera, screen: (i32, i32), area: IRect, margin: i32) -> Rect {
    let from = camera.cell_to_screen((area.min_x - margin, area.min_y - margin), screen);
    let to = camera.cell_to_screen((area.max_x + 1 + margin, area.max_y + 1 + margin), screen);
    Rect {
        x: from.0,
        y: from.1,
        w: to.0 - from.0,
        h: to.1 - from.1,
    }
}

pub fn mark_slot(rect: &Rect, avoid: &[Rect], area: &Rect, side: i32, gap: i32) -> Rect {
    let above = Rect {
        x: rect.x + rect.w / 2 - side / 2,
        y: rect.y - gap - side,
        w: side,
        h: side,
    };
    let seen = above.y >= area.y && above.y + above.h <= area.y + area.h;
    if seen && !avoid.iter().any(|taken| above.intersects(taken)) {
        return above;
    }
    Rect {
        y: rect.y + rect.h + gap,
        ..above
    }
}

pub fn target_frame(rect: &Rect, labels: &[Rect], gap: i32) -> Rect {
    let middle = 2 * rect.x + rect.w;
    let own = labels
        .iter()
        .filter(|label| {
            let center = 2 * label.x + label.w;
            center >= 2 * rect.x
                && center < 2 * (rect.x + rect.w)
                && label.y + label.h >= rect.y - rect.h
                && label.y < rect.y + rect.h
        })
        .min_by_key(|label| {
            (
                (2 * label.x + label.w - middle).abs(),
                (label.y + label.h - rect.y).abs(),
            )
        });
    let Some(label) = own else {
        return *rect;
    };
    union(
        rect,
        &Rect {
            x: label.x - gap,
            y: label.y - gap,
            w: label.w + 2 * gap,
            h: label.h + 2 * gap,
        },
    )
}

pub fn union(first: &Rect, second: &Rect) -> Rect {
    let left = first.x.min(second.x);
    let top = first.y.min(second.y);
    let right = (first.x + first.w).max(second.x + second.w);
    let bottom = (first.y + first.h).max(second.y + second.h);
    Rect {
        x: left,
        y: top,
        w: right - left,
        h: bottom - top,
    }
}

pub fn shared_frames(mut frames: Vec<Rect>, icon: i32) -> Vec<Rect> {
    let reach = |frame: &Rect| {
        if frame.w >= icon {
            return *frame;
        }
        Rect {
            x: frame.x + frame.w / 2 - icon / 2,
            w: icon,
            ..*frame
        }
    };
    let mut first = 0;
    while first < frames.len() {
        let near = reach(&frames[first]);
        match (first + 1..frames.len()).find(|&next| near.intersects(&reach(&frames[next]))) {
            Some(next) => {
                let other = frames.remove(next);
                frames[first] = union(&frames[first], &other);
                first = 0;
            }
            None => first += 1,
        }
    }
    frames
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChipSize {
    pub caps: Vec<i32>,
    pub label: (i32, i32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HintChip {
    pub frame: Rect,
    pub caps: Vec<Rect>,
    pub label: Rect,
}

impl HintChip {
    pub fn shifted(&self, dx: i32, dy: i32) -> HintChip {
        HintChip {
            frame: self.frame.shifted(dx, dy),
            caps: self.caps.iter().map(|cap| cap.shifted(dx, dy)).collect(),
            label: self.label.shifted(dx, dy),
        }
    }
}

pub fn cap_width(text: i32, scale: i32) -> i32 {
    (text + 6 * scale).max(CAP * scale)
}

impl ChipSize {
    pub fn width(&self, scale: i32) -> i32 {
        let caps: i32 = self.caps.iter().map(|cap| cap + CAP_GAP * scale).sum();
        2 * CHIP_PAD * scale + caps + CAP_GAP * scale + self.label.0
    }
}

struct Gap {
    left: i32,
    right: i32,
    top: i32,
}

fn pad_gap(safe: &SafeScreen, pad: &PadLayout) -> Gap {
    let margin = MARGIN * safe.scale;
    let start = safe.area.x + margin;
    let end = safe.area.x + safe.area.w - margin;
    let lower: Vec<(PadPart, Rect)> = pad
        .parts()
        .into_iter()
        .filter(|(_, rect)| rect.y > safe.area.y + safe.area.h / 2)
        .collect();
    let half = start + (end - start) / 2;
    let left = lower
        .iter()
        .filter(|(_, rect)| rect.x < half)
        .map(|(_, rect)| rect.x + rect.w)
        .fold(start, i32::max)
        + margin;
    let right = lower
        .iter()
        .filter(|(_, rect)| rect.x >= half)
        .map(|(_, rect)| rect.x)
        .fold(end, i32::min)
        - margin;
    let top = lower
        .iter()
        .map(|(_, rect)| rect.y)
        .fold(safe.area.y + safe.area.h - margin, i32::min);
    Gap { left, right, top }
}

pub fn hint_zone(safe: &SafeScreen, pad: Option<&PadLayout>, widest: i32) -> Rect {
    let margin = MARGIN * safe.scale;
    let area = Rect {
        x: safe.area.x + margin,
        y: safe.area.y,
        w: safe.area.w - 2 * margin,
        h: safe.area.h - margin,
    };
    let Some(pad) = pad else {
        return area;
    };
    let gap = pad_gap(safe, pad);
    if gap.right - gap.left >= widest {
        return Rect {
            x: gap.left,
            w: gap.right - gap.left,
            ..area
        };
    }
    Rect {
        h: gap.top - margin - area.y,
        ..area
    }
}

pub fn clear_rects(safe: &SafeScreen, pad: Option<&PadLayout>, top: i32, band: i32) -> Vec<Rect> {
    let room = |x: i32, w: i32, bottom: i32| Rect {
        x,
        y: top,
        w,
        h: bottom - top,
    };
    let full = |bottom: i32| room(safe.area.x, safe.area.w, bottom);
    let rooms = match pad.map(|pad| pad_gap(safe, pad)) {
        None => vec![full(band)],
        Some(gap) => vec![
            room(gap.left, gap.right - gap.left, band),
            full(gap.top.min(band)),
        ],
    };
    rooms
        .into_iter()
        .filter(|room| room.w > 0 && room.h > 0)
        .collect()
}

pub fn edge_arrow(
    area: &Rect,
    panel: &Rect,
    target: (i32, i32),
    side: i32,
) -> Option<(Rect, Icon)> {
    let beyond = |point: i32, start: i32, length: i32| {
        (point - start).min(0) + (point - start - length + 1).max(0)
    };
    let off = (
        beyond(target.0, area.x, area.w),
        beyond(target.1, area.y, area.h),
    );
    if off == (0, 0) {
        return None;
    }
    let icon = match off {
        (x, y) if x.abs() >= y.abs() && x < 0 => Icon::ChevronLeft,
        (x, y) if x.abs() >= y.abs() => Icon::ChevronRight,
        (_, y) if y < 0 => Icon::ChevronUp,
        _ => Icon::ChevronDown,
    };
    let mut card = Rect {
        x: (target.0 - side / 2).clamp(area.x, area.x + area.w - side),
        y: (target.1 - side / 2).clamp(area.y, area.y + area.h - side),
        w: side,
        h: side,
    };
    if card.intersects(panel) {
        card.y = panel.y + panel.h;
    }
    Some((card, icon))
}

fn hint_rows(widths: &[i32], room: i32, gap: i32) -> Vec<Vec<usize>> {
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut used = 0;
    for (index, width) in widths.iter().enumerate() {
        match rows.last_mut() {
            Some(row) if used + gap + width <= room => {
                row.push(index);
                used += gap + width;
            }
            _ => {
                rows.push(vec![index]);
                used = *width;
            }
        }
    }
    rows
}

pub fn hint_chips(zone: &Rect, scale: i32, sizes: &[ChipSize]) -> Vec<HintChip> {
    let gap = CHIP_GAP * scale;
    let inner = sizes
        .iter()
        .map(|size| size.label.1)
        .fold(CAP * scale, i32::max);
    let height = inner + 2 * CHIP_PAD * scale;
    let widths: Vec<i32> = sizes.iter().map(|size| size.width(scale)).collect();
    let rows = hint_rows(&widths, zone.w, gap);
    let tall = rows.len() as i32 * (height + gap) - gap;
    let mut chips = Vec::new();
    for (row, members) in rows.iter().enumerate() {
        let total: i32 = members.iter().map(|index| widths[*index]).sum::<i32>()
            + gap * (members.len() as i32 - 1);
        let mut x = zone.x + (zone.w - total) / 2;
        let y = zone.y + zone.h - tall + row as i32 * (height + gap);
        for index in members {
            chips.push(chip(&sizes[*index], (x, y), inner, scale));
            x += widths[*index] + gap;
        }
    }
    chips
}

pub fn hatch_chip(
    zone: &Rect,
    scale: i32,
    sizes: &[ChipSize],
    bodies: &[Rect],
    raised_top: i32,
    buttons: &[Rect],
) -> Vec<HintChip> {
    let low = hint_chips(zone, scale, sizes);
    let hides = |chip: &HintChip| bodies.iter().any(|body| chip.frame.intersects(body));
    if !low.iter().any(hides) {
        return low;
    }
    let tall = low
        .iter()
        .map(|chip| chip.frame.y + chip.frame.h - low[0].frame.y)
        .fold(0, i32::max);
    let raised = |top: i32| {
        let band = Rect {
            y: top,
            h: tall,
            ..*zone
        };
        hint_chips(&band, scale, sizes)
    };
    let mut ordered = buttons.to_vec();
    sf_core::sort_by_rank(&mut ordered, |button| [i64::from(button.y), 0, 0, 0]);
    let top = ordered.iter().fold(raised_top, |top, button| {
        if raised(top).iter().any(|chip| chip.frame.intersects(button)) {
            button.y + button.h + CHIP_GAP * scale
        } else {
            top
        }
    });
    raised(top)
}

fn chip(size: &ChipSize, (x, y): (i32, i32), inner: i32, scale: i32) -> HintChip {
    let top = y + CHIP_PAD * scale;
    let tall = CAP * scale;
    let mut left = x + CHIP_PAD * scale;
    let caps = size
        .caps
        .iter()
        .map(|width| {
            let cap = Rect {
                x: left,
                y: top + (inner - tall) / 2,
                w: *width,
                h: tall,
            };
            left += width + CAP_GAP * scale;
            cap
        })
        .collect();
    HintChip {
        frame: Rect {
            x,
            y,
            w: size.width(scale),
            h: inner + 2 * CHIP_PAD * scale,
        },
        caps,
        label: Rect {
            x: left + CAP_GAP * scale,
            y: top,
            w: size.label.0,
            h: inner,
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EndCard {
    pub frame: Rect,
    pub title: Rect,
    pub stars: Option<Rect>,
    pub portrait: Rect,
    pub name: Rect,
    pub note: Rect,
    pub hint: Option<Rect>,
    pub primary: Rect,
    pub others: [Rect; 2],
}

pub fn iconed_room(rect: &Rect, metrics: &MenuMetrics) -> i32 {
    let inset = metrics.text_pad().max(ICON_SLOT) * metrics.scale;
    rect.w - 2 * inset
}

impl EndCard {
    pub fn span_single_other(&mut self) {
        if self.others[0].y == self.primary.y {
            return;
        }
        self.others[0] = Rect {
            x: self.primary.x,
            w: self.primary.w,
            ..self.others[0]
        };
    }

    pub fn share_others(&mut self, wanted: [i32; 2]) {
        let [first, second] = self.others;
        let total = first.w + second.w;
        let fits = wanted[0] <= first.w && wanted[1] <= second.w;
        if fits || wanted[0] + wanted[1] > total {
            return;
        }
        let [left, right] = shared_widths(total, wanted);
        self.others = [
            Rect { w: left, ..first },
            Rect {
                x: second.x + second.w - right,
                w: right,
                ..second
            },
        ];
    }
}

pub fn title_scale(double_width: i32, room: i32, scale: i32) -> i32 {
    if double_width <= room {
        2 * scale
    } else {
        scale
    }
}

pub fn end_card(
    area: &Rect,
    metrics: &MenuMetrics,
    note_lines: usize,
    starred: bool,
    hint_lines: usize,
) -> EndCard {
    let scale = metrics.scale;
    let pad = metrics.pad() + 2;
    let gap = metrics.gap() + 1;
    let button = metrics.button();
    let width = CARD_WIDTH.min(area.w / scale - 2 * MARGIN);
    let hinted = if hint_lines > 0 {
        hint_lines as i32 * LINE + gap
    } else {
        0
    };
    let stacked = pad + CARD_TITLE + gap + CARD_PORTRAIT + gap + hinted + 2 * button + gap + pad;
    let paired = hinted > 0 && stacked > area.h / scale;
    let unstarred = if paired {
        stacked - button - gap
    } else {
        stacked
    };
    let starred = starred && (hinted == 0 || unstarred + STAR_ROW + gap <= area.h / scale);
    let starry = if starred { STAR_ROW + gap } else { 0 };
    let height = unstarred + starry;
    let frame = Rect {
        x: area.x / scale + (area.w / scale - width) / 2,
        y: area.y / scale + ((area.h / scale - height) / 2).max(0),
        w: width,
        h: height,
    };
    let inner = Rect {
        x: frame.x + pad,
        w: frame.w - 2 * pad,
        ..frame
    };
    let row = |y: i32, h: i32| Rect { y, h, ..inner };
    let title = row(frame.y + pad, CARD_TITLE);
    let middle = row(title.y + title.h + gap + starry, CARD_PORTRAIT);
    let beside = Rect {
        x: middle.x + CARD_PORTRAIT + 2 * gap,
        w: middle.w - CARD_PORTRAIT - 2 * gap,
        h: CARD_PORTRAIT / 2,
        ..middle
    };
    let note_height = if note_lines > 1 {
        2 * (LINE + 1)
    } else {
        beside.h
    };
    let below_middle = middle.y + middle.h + gap;
    let primary = row(below_middle + hinted, button);
    let second = row(primary.y + primary.h + gap, button);
    let half = (second.w - gap) / 2;
    let other = |x: i32| Rect {
        x,
        w: half,
        ..second
    };
    let name = Rect {
        h: CARD_PORTRAIT - note_height,
        ..beside
    };
    let (primary, others) = if paired {
        let right = other(second.x + second.w - half);
        let row = Rect {
            y: primary.y,
            ..right
        };
        (Rect { w: half, ..primary }, [row, row])
    } else {
        (
            primary,
            [other(second.x), other(second.x + second.w - half)],
        )
    };
    EndCard {
        frame: frame.scaled(scale),
        title: title.scaled(scale),
        stars: starred.then(|| row(title.y + title.h + gap, STAR_ROW).scaled(scale)),
        portrait: Rect {
            w: CARD_PORTRAIT,
            ..middle
        }
        .scaled(scale),
        name: name.scaled(scale),
        note: Rect {
            y: name.y + name.h,
            h: note_height,
            ..beside
        }
        .scaled(scale),
        hint: (hinted > 0).then(|| row(below_middle, hinted - gap).scaled(scale)),
        primary: primary.scaled(scale),
        others: others.map(|rect| rect.scaled(scale)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{Insets, ui_scale};
    use crate::safe_layout::{NOTCHES, within};
    use crate::setup_layout::TEST_SCREENS;
    use crate::widget_style::border;

    fn safes() -> Vec<(SafeScreen, bool)> {
        TEST_SCREENS
            .into_iter()
            .flat_map(|(screen, coarse)| {
                let scale = ui_scale(screen, coarse);
                let insets = if coarse { &NOTCHES[..] } else { &NOTCHES[..1] };
                insets
                    .iter()
                    .map(move |notch| (SafeScreen::new(screen, *notch, scale), coarse))
            })
            .collect()
    }

    fn content(scale: i32, steps: usize, measured: bool) -> PanelContent {
        PanelContent {
            widest_objective: 199 * scale,
            title_width: 105 * scale,
            steps,
            measured,
            status_width: 0,
            pausable: true,
            starred: false,
            hint: None,
        }
    }

    fn hatch(bodies: &[Rect], buttons: &[Rect]) -> Rect {
        let zone = Rect {
            x: 0,
            y: 50,
            w: 640,
            h: 270,
        };
        let size = ChipSize {
            caps: vec![16],
            label: (40, 8),
        };
        hatch_chip(&zone, 1, &[size], bodies, 52, buttons)[0].frame
    }

    #[test]
    fn the_hatch_help_stays_at_the_bottom_while_it_hides_nothing() {
        let free = hatch(&[], &[]);
        assert_eq!(free.y + free.h, 320);
        let aside = Rect {
            x: 0,
            y: 290,
            w: 40,
            h: 40,
        };
        assert_eq!(hatch(&[aside], &[]), free);
    }

    #[test]
    fn the_hatch_help_climbs_under_the_health_bars_when_it_would_hide_a_body() {
        let free = hatch(&[], &[]);
        let body = Rect {
            x: free.x + 4,
            y: free.y + 4,
            w: 8,
            h: 8,
        };
        let raised = hatch(&[body], &[]);
        assert_eq!((raised.x, raised.y), (free.x, 52));
        let button = Rect {
            x: raised.x,
            y: 51,
            w: 30,
            h: 25,
        };
        assert_eq!(hatch(&[body], &[button]).y, button.y + button.h + CHIP_GAP);
    }

    #[test]
    fn the_stars_sit_beside_the_title_without_hiding_anything() {
        for (safe, _) in safes() {
            let scale = safe.scale;
            let wanted = PanelContent {
                status_width: 100 * scale,
                starred: true,
                ..content(scale, 2, true)
            };
            let panel = mission_panel(&safe, wanted);
            let stars = panel.stars.expect("stars");
            assert!(within(&stars, &panel.frame), "{safe:?} {panel:?}");
            let beside = panel.title.or(panel.status).expect("heading");
            let under = stars.y >= panel.portrait.y + panel.portrait.h;
            assert!(
                under || stars.x >= beside.x + beside.w,
                "{safe:?} {panel:?}"
            );
            let parts = [panel.title, panel.status, panel.progress, panel.pause]
                .into_iter()
                .flatten()
                .chain([panel.portrait, panel.icon, panel.objective])
                .chain(panel.pips.iter().copied());
            for part in parts {
                assert!(!stars.intersects(&part), "{safe:?} {part:?}");
            }
        }
    }

    #[test]
    fn the_panel_keeps_its_parts_inside_and_apart() {
        for (safe, _) in safes() {
            for steps in [1, 4] {
                for measured in [false, true] {
                    let panel = mission_panel(&safe, content(safe.scale, steps, measured));
                    assert!(within(&panel.frame, &safe.area), "{safe:?} {panel:?}");
                    let mut parts = vec![panel.portrait, panel.icon, panel.objective];
                    parts.extend(panel.title);
                    parts.extend(panel.progress);
                    parts.extend(panel.pause);
                    parts.extend(&panel.pips);
                    for (index, part) in parts.iter().enumerate() {
                        assert!(within(part, &panel.frame), "{safe:?} {part:?}");
                        for other in &parts[index + 1..] {
                            assert!(!part.intersects(other), "{safe:?} {part:?} {other:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_bulb_touches_neither_the_stars_nor_the_pause_nor_the_progress() {
        for (safe, coarse) in safes() {
            let scale = safe.scale;
            for steps in [1, 4] {
                let plain = PanelContent {
                    status_width: 100 * scale,
                    starred: true,
                    pausable: !coarse,
                    ..content(scale, steps, true)
                };
                let without = mission_panel(&safe, plain);
                assert_eq!((without.bulb, without.bulb_cap), (None, None));
                let cap = if coarse { 0 } else { CAP * scale };
                let hint = Some(cap);
                let panel = mission_panel(&safe, PanelContent { hint, ..plain });
                assert!(within(&panel.frame, &safe.area), "{safe:?} {panel:?}");
                assert_eq!(panel.bulb_cap.is_some(), !coarse);
                let bulb = panel.bulb.expect("bulb");
                assert_eq!((bulb.w, bulb.h), (ICON * scale, ICON * scale));
                let others: Vec<Rect> = [
                    panel.title,
                    panel.status,
                    panel.stars,
                    panel.progress,
                    panel.pause,
                ]
                .into_iter()
                .flatten()
                .chain([panel.portrait, panel.icon, panel.objective])
                .chain(panel.pips.iter().copied())
                .collect();
                for part in [Some(bulb), panel.bulb_cap].into_iter().flatten() {
                    assert!(within(&part, &panel.frame), "{safe:?} {part:?}");
                    for other in &others {
                        assert!(!part.intersects(other), "{safe:?} {part:?} {other:?}");
                    }
                }
                assert!(panel.bulb_cap.is_none_or(|cap| !cap.intersects(&bulb)));
            }
        }
    }

    #[test]
    fn a_short_objective_takes_one_line() {
        let safe = SafeScreen::new((1280, 720), Insets::default(), 2);
        let short = mission_panel(
            &safe,
            PanelContent {
                widest_objective: 200,
                ..content(2, 1, true)
            },
        );
        assert_eq!(short.objective.h, LINE * 2);
        assert!(short.title.is_some());
        assert!(short.pips.is_empty());
        let phone = SafeScreen::new((844, 390), Insets::default(), 2);
        let compact = mission_panel(&phone, content(2, 4, false));
        assert!(compact.title.is_none());
        assert_eq!(compact.pips.len(), 4);
        assert!(compact.frame.h < short.frame.h);
    }

    fn sizes(scale: i32) -> Vec<ChipSize> {
        [(2, 60, 1), (1, 24, 1), (1, 58, 2)]
            .into_iter()
            .map(|(caps, label, lines)| ChipSize {
                caps: vec![CAP * scale; caps],
                label: (label * scale, lines * LINE * scale),
            })
            .collect()
    }

    #[test]
    fn hints_stay_clear_of_the_touch_pad() {
        for (safe, coarse) in safes() {
            let sizes = sizes(safe.scale);
            let widest = sizes.iter().map(|size| size.width(safe.scale)).max();
            let pad = coarse.then(|| safe.under_panel(60 * safe.scale).pad());
            let zone = hint_zone(&safe, pad.as_ref(), widest.unwrap());
            let chips = hint_chips(&zone, safe.scale, &sizes);
            assert_eq!(chips.len(), sizes.len());
            for (index, chip) in chips.iter().enumerate() {
                assert!(within(&chip.frame, &safe.area), "{safe:?} {chip:?}");
                assert!(within(&chip.label, &chip.frame), "{safe:?} {chip:?}");
                for cap in &chip.caps {
                    assert!(within(cap, &chip.frame), "{safe:?} {chip:?}");
                    assert!(!cap.intersects(&chip.label), "{safe:?} {chip:?}");
                }
                for other in &chips[index + 1..] {
                    assert!(!chip.frame.intersects(&other.frame), "{safe:?}");
                }
                for (part, rect) in pad.iter().flat_map(PadLayout::parts) {
                    assert!(!chip.frame.intersects(&rect), "{safe:?} {part:?}");
                }
            }
        }
    }

    #[test]
    fn the_end_card_fits_every_screen() {
        for (safe, coarse) in safes() {
            let metrics = MenuMetrics {
                scale: safe.scale,
                coarse,
            };
            for lines in [1, 2] {
                let card = end_card(&safe.area, &metrics, lines, true, 0);
                assert!(within(&card.frame, &safe.area), "{safe:?} {card:?}");
                let parts = [
                    card.title,
                    card.portrait,
                    card.name,
                    card.note,
                    card.primary,
                    card.others[0],
                    card.others[1],
                ];
                for (index, part) in parts.iter().enumerate() {
                    assert!(within(part, &card.frame), "{safe:?} {part:?}");
                    for other in &parts[index + 1..] {
                        assert!(!part.intersects(other), "{safe:?} {part:?} {other:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_secondary_buttons_share_their_row_only_when_one_label_needs_it() {
        let metrics = MenuMetrics {
            scale: 2,
            coarse: true,
        };
        let area = Rect {
            x: 0,
            y: 0,
            w: 360,
            h: 800,
        };
        let plain = end_card(&area, &metrics, 1, true, 0);
        let mut card = plain;
        card.share_others([100, 100]);
        assert_eq!(card.others, plain.others);
        card.share_others([170, 112]);
        assert_eq!(card.others.map(|rect| rect.w), [181, 123]);
        assert_eq!(card.others[0].x, plain.others[0].x);
        assert_eq!(
            card.others[1].x + card.others[1].w,
            plain.others[1].x + plain.others[1].w
        );
        assert_eq!(title_scale(316, 316, 2), 4);
        assert_eq!(title_scale(352, 346, 2), 2);
    }

    #[test]
    fn a_mark_out_of_sight_gets_an_arrow_on_the_edge() {
        let area = Rect {
            x: 10,
            y: 0,
            w: 400,
            h: 300,
        };
        let panel = Rect {
            x: 110,
            y: 6,
            w: 200,
            h: 40,
        };
        assert_eq!(edge_arrow(&area, &panel, (200, 150), 20), None);
        let cases = [
            ((-40, 150), Icon::ChevronLeft),
            ((900, 150), Icon::ChevronRight),
            ((60, -90), Icon::ChevronUp),
            ((200, 700), Icon::ChevronDown),
        ];
        for (target, icon) in cases {
            let (card, chevron) = edge_arrow(&area, &panel, target, 20).unwrap();
            assert_eq!(chevron, icon, "{target:?}");
            assert!(within(&card, &area), "{card:?}");
        }
        let (under, _) = edge_arrow(&area, &panel, (210, -50), 20).unwrap();
        assert_eq!(under.y, panel.y + panel.h);
        assert!(!under.intersects(&panel));
    }

    #[test]
    fn the_status_line_has_its_own_room_on_every_screen() {
        for (screen, coarse) in [((1280, 720), false), ((568, 320), true), ((390, 844), true)] {
            let scale = ui_scale(screen, coarse);
            let safe = SafeScreen::new(screen, Insets::default(), scale);
            let plain = mission_panel(&safe, content(scale, 2, true));
            assert_eq!(plain.status, None);
            let panel = mission_panel(
                &safe,
                PanelContent {
                    status_width: 100 * scale,
                    ..content(scale, 2, true)
                },
            );
            let status = panel.status.unwrap();
            assert!(status.w >= 100 * scale, "{screen:?} {status:?}");
            for part in [panel.objective, panel.portrait, panel.icon]
                .into_iter()
                .chain(panel.title)
                .chain(panel.progress)
                .chain(panel.pause)
                .chain(panel.pips.iter().copied())
            {
                assert!(!status.intersects(&part), "{screen:?} {status:?} {part:?}");
            }
            assert!(status.y + status.h <= panel.frame.y + panel.frame.h);
            assert!(status.x + status.w <= panel.frame.x + panel.frame.w);
        }
    }

    #[test]
    fn a_narrow_screen_stacks_the_progress_under_the_weapon() {
        let safe = SafeScreen::new((390, 844), Insets::default(), 2);
        let panel = mission_panel(&safe, content(2, 1, true));
        let progress = panel.progress.unwrap();
        assert_eq!(progress.x, panel.portrait.x);
        assert_eq!(progress.w, panel.portrait.w);
        assert!(progress.y >= panel.portrait.y + panel.portrait.h);
        assert_eq!(counter_text(1, 3, progress.w, 2), "1/3");
        assert_eq!(counter_text(1, 3, PROGRESS * 2, 2), "1 / 3");
    }

    #[test]
    fn a_mark_covers_every_cell_of_its_area() {
        let camera = Camera::at(4.0, (100.0, 100.0));
        let rect = mark_rect(&camera, (800, 600), IRect::new(90, 90, 94, 98), 0);
        assert_eq!((rect.w, rect.h), (20, 36));
    }

    #[test]
    fn a_mark_icon_moves_under_a_zone_that_reaches_the_panel() {
        let area = Rect {
            x: 0,
            y: 0,
            w: 400,
            h: 600,
        };
        let panel = Rect {
            x: 50,
            y: 6,
            w: 300,
            h: 80,
        };
        let low = Rect {
            x: 180,
            y: 300,
            w: 40,
            h: 60,
        };
        assert_eq!(mark_slot(&low, &[panel], &area, 32, 6).y, 262);
        let tall = Rect { y: 100, ..low };
        assert_eq!(mark_slot(&tall, &[panel], &area, 32, 6).y, 166);
        let top = Rect { x: 0, y: 10, ..low };
        assert_eq!(mark_slot(&top, &[panel], &area, 32, 6).y, 76);
    }

    #[test]
    fn a_mark_icon_moves_under_a_zone_that_reaches_the_pause_button() {
        let area = Rect {
            x: 0,
            y: 0,
            w: 400,
            h: 600,
        };
        let panel = Rect {
            x: 0,
            y: 0,
            w: 100,
            h: 40,
        };
        let pause = Rect {
            x: 170,
            y: 260,
            w: 60,
            h: 30,
        };
        let low = Rect {
            x: 180,
            y: 300,
            w: 40,
            h: 60,
        };
        assert_eq!(mark_slot(&low, &[panel], &area, 32, 6).y, 262);
        assert_eq!(mark_slot(&low, &[panel, pause], &area, 32, 6).y, 366);
    }

    const UNIT: Rect = Rect {
        x: 100,
        y: 200,
        w: 36,
        h: 52,
    };

    fn label(x: i32, y: i32, w: i32) -> Rect {
        Rect { x, y, w, h: 20 }
    }

    #[test]
    fn a_target_without_a_label_keeps_its_rect() {
        assert_eq!(target_frame(&UNIT, &[], 4), UNIT);
    }

    #[test]
    fn a_target_frame_takes_in_the_label_above_with_its_margin() {
        let framed = target_frame(&UNIT, &[label(108, 184, 20)], 4);
        assert_eq!(
            framed,
            Rect {
                x: 100,
                y: 180,
                w: 36,
                h: 72,
            }
        );
    }

    #[test]
    fn a_target_frame_widens_to_a_label_broader_than_the_target() {
        let framed = target_frame(&UNIT, &[label(88, 184, 60)], 4);
        assert_eq!(
            framed,
            Rect {
                x: 84,
                y: 180,
                w: 68,
                h: 72,
            }
        );
    }

    #[test]
    fn a_target_frame_ignores_the_label_of_a_neighbour() {
        let own = label(108, 184, 20);
        let beside = label(130, 184, 20);
        let close = label(114, 184, 20);
        let far_above = label(108, 120, 20);
        let under = label(108, 260, 20);
        assert_eq!(target_frame(&UNIT, &[beside], 4), UNIT);
        assert_eq!(target_frame(&UNIT, &[far_above, under], 4), UNIT);
        let alone = target_frame(&UNIT, &[own], 4);
        assert_eq!(target_frame(&UNIT, &[close, own, beside], 4), alone);
    }

    #[test]
    fn a_target_frame_follows_a_label_lifted_by_a_canopy() {
        let framed = target_frame(&UNIT, &[label(108, 130, 20)], 4);
        assert_eq!(
            framed,
            Rect {
                x: 100,
                y: 126,
                w: 36,
                h: 126,
            }
        );
    }

    fn frame(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect { x, y, w, h }
    }

    #[test]
    fn frames_that_stand_apart_stay_as_they_are() {
        let apart = vec![frame(0, 0, 40, 60), frame(100, 0, 40, 60)];
        assert_eq!(shared_frames(apart.clone(), 32), apart);
        assert_eq!(shared_frames(Vec::new(), 32), Vec::new());
    }

    #[test]
    fn three_neighbours_share_one_frame() {
        let near = vec![
            frame(0, 0, 40, 60),
            frame(30, 10, 40, 60),
            frame(60, 0, 40, 60),
        ];
        assert_eq!(shared_frames(near, 32), vec![frame(0, 0, 100, 70)]);
    }

    #[test]
    fn a_union_takes_in_the_frames_it_reaches() {
        let chain = vec![
            frame(0, 0, 40, 40),
            frame(300, 0, 40, 40),
            frame(50, 50, 40, 40),
            frame(30, 30, 30, 30),
        ];
        assert_eq!(
            shared_frames(chain, 32),
            vec![frame(0, 0, 90, 90), frame(300, 0, 40, 40)]
        );
        let grown = vec![
            frame(0, 100, 40, 40),
            frame(100, 0, 40, 40),
            frame(30, 0, 80, 110),
        ];
        assert_eq!(shared_frames(grown, 32), vec![frame(0, 0, 140, 140)]);
    }

    #[test]
    fn frames_whose_icons_would_touch_share_one_frame() {
        let narrow = vec![frame(0, 0, 20, 40), frame(28, 0, 20, 40)];
        assert_eq!(shared_frames(narrow.clone(), 20), narrow);
        assert_eq!(shared_frames(narrow, 32), vec![frame(0, 0, 48, 40)]);
    }

    #[test]
    fn a_target_icon_never_touches_the_label_while_it_bobs() {
        let area = Rect {
            x: 0,
            y: 0,
            w: 800,
            h: 600,
        };
        for scale in [1, 2, 3] {
            for top in [300, 30] {
                let unit = Rect { y: top, ..UNIT };
                let number = label(108, top - 16, 20);
                let frame = target_frame(&unit, &[number], border(scale));
                let slot = mark_slot(&frame, &[], &area, MARK_ICON * scale, MARK_GAP * scale);
                assert_eq!(slot.y < frame.y, top == 300, "{scale} {slot:?}");
                for bob in -BOB * scale..=BOB * scale {
                    let icon = slot.shifted(0, bob);
                    assert!(!icon.intersects(&number), "{scale} {icon:?}");
                    assert!(!icon.intersects(&frame), "{scale} {icon:?}");
                }
            }
        }
    }
}
