use crate::battle_view::place_near;
use crate::camera::Camera;
use crate::hud::wind_size;
use crate::layout::{Rect, shared_widths};
use crate::menu_plan::MenuMetrics;
use crate::mission_framing::TextMetrics;
use crate::safe_layout::SafeScreen;
use crate::touch::{PadControl, PadLayout, PadPart};
use crate::widget_style::{border, card_shadow};
use sf_assets::Icon;
use sf_core::IRect;

const MARGIN: i32 = 3;
const NEAREST_EDGE: i32 = 2;
const EDGE: i32 = 6;
const PAD: i32 = 5;
const ICON: i32 = 16;
const LINE: i32 = 11;
const LINE_GAP: i32 = 2;
const PORTRAIT: i32 = 24;
const PANEL_WIDTH: i32 = 424;
const NARROW_BELOW: i32 = 139;
const ONE_LINE_ROOM: i32 = 299;
const TWO_LINE_ROOM: i32 = 149;
const ONE_LINE_TITLE: i32 = 130;
const PIP_INSET: i32 = 1;
const PIP_CLEAR: i32 = 3;
const PORTRAIT_INSET: i32 = 4;
const SHORT_SCREEN: i32 = 200;
const UNTITLED_PORTRAIT: i32 = 12;
const TOUCH_PIXELS: i32 = 44;
const TEXT_ICON: i32 = 11;
const ICON_GAP: i32 = 3;
pub const SHORT_STAR: i32 = STAR_SIDE + 2;
const WIND_PAD: (i32, i32) = (4, 3);
const PROGRESS: i32 = 34;
const PIP: i32 = 4;
const PIP_GAP: i32 = 3;
const CAP: i32 = 17;
const CAP_GAP: i32 = 2;
const CHIP_PAD: i32 = 3;
pub const CHIP_GAP: i32 = 4;
const CARD_WIDTH: i32 = 224;
const CARD_PORTRAIT: i32 = 36;
const CARD_TITLE: i32 = 24;
const ICON_SLOT: i32 = 6 + ICON;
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
    pub short_width: i32,
    pub tap: bool,
    pub starred: bool,
    pub untitled: bool,
    pub hint: Option<i32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissionPanel {
    pub frame: Rect,
    pub portrait: Rect,
    pub title: Option<Rect>,
    pub status: Option<Rect>,
    pub short: bool,
    pub compact: bool,
    pub icon: Rect,
    pub objective: Rect,
    pub progress: Option<Rect>,
    pub pips: Vec<Rect>,
    pub pause: Option<Rect>,
    pub pause_tap: Option<Rect>,
    pub stars: Option<Rect>,
    pub bulb: Option<Rect>,
    pub bulb_cap: Option<Rect>,
}

#[derive(Clone, Copy)]
struct Buttons {
    cap: i32,
    pause: i32,
    tap: bool,
    bulb: bool,
}

impl Buttons {
    fn of(content: PanelContent, scale: i32) -> Buttons {
        let pause = if content.tap {
            units(TOUCH_PIXELS, scale).max(ICON)
        } else {
            ICON
        };
        Buttons {
            cap: content.hint.map_or(0, |cap| units(cap, scale)),
            pause,
            tap: content.tap,
            bulb: content.hint.is_some(),
        }
    }

    fn fullest(&self) -> Buttons {
        Buttons {
            bulb: true,
            ..*self
        }
    }

    fn width(&self) -> i32 {
        let cap = if self.cap > 0 { self.cap + CAP_GAP } else { 0 };
        let bulb = if self.bulb { cap + ICON + PAD } else { 0 };
        let edge = if self.tap { 0 } else { PAD };
        PAD + bulb + self.pause + edge
    }

    fn tap_rect(&self, frame: Rect, row: i32) -> Rect {
        if self.tap {
            return Rect {
                x: frame.x + frame.w - self.pause,
                w: self.pause,
                ..frame
            };
        }
        Rect {
            x: frame.x + frame.w - PAD - ICON,
            y: row - ICON / 2,
            w: ICON,
            h: ICON,
        }
    }

    fn pause_rect(&self, frame: Rect, row: i32) -> Rect {
        let tap = self.tap_rect(frame, row);
        Rect {
            x: tap.x + (tap.w - ICON) / 2,
            y: row - ICON / 2,
            w: ICON,
            h: ICON,
        }
    }

    fn bulb_rect(&self, frame: Rect, row: i32) -> Option<Rect> {
        let tap = self.tap_rect(frame, row);
        self.bulb.then_some(Rect {
            x: tap.x - PAD - ICON,
            y: row - ICON / 2,
            w: ICON,
            h: ICON,
        })
    }

    fn cap_rect(&self, frame: Rect, row: i32) -> Option<Rect> {
        let bulb = self.bulb_rect(frame, row).filter(|_| self.cap > 0)?;
        Some(Rect {
            x: bulb.x - CAP_GAP - self.cap,
            y: row - CAP / 2,
            w: self.cap,
            h: CAP,
        })
    }
}

fn units(pixels: i32, scale: i32) -> i32 {
    (pixels + scale - 1) / scale
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindBox {
    pub frame: Rect,
    pub label: Rect,
    pub gauge: Rect,
}

pub fn wind_box(safe: &SafeScreen, panel: &Rect, label: (i32, i32)) -> WindBox {
    let scale = safe.scale;
    let gap = card_shadow(scale) + MARGIN * scale;
    let (side, top) = (WIND_PAD.0 * scale, WIND_PAD.1 * scale);
    let (width, height) = wind_size(scale);
    let taken = label.0 + side;
    let (w, h) = (taken + width + 2 * side, height + 2 * top);
    let (x, y) = (panel.x + (panel.w - w) / 2, panel.y + panel.h + gap);
    WindBox {
        frame: Rect { x, y, w, h },
        label: Rect {
            x: x + side,
            y: y + (h - label.1) / 2,
            w: label.0,
            h: label.1,
        },
        gauge: Rect {
            x: x + side + taken,
            y: y + top,
            w: width,
            h: height,
        },
    }
}

fn panel_room(safe: &SafeScreen) -> Rect {
    let scale = safe.scale;
    let width = safe.area.w / scale;
    let side = MARGIN.max((card_shadow(scale) + 3 * scale - 1) / scale);
    let lead = (2 * MARGIN - side).max(NEAREST_EDGE);
    let w = (width - lead - side).min(PANEL_WIDTH);
    Rect {
        x: safe.area.x / scale + ((width - w) / 2).min(width - side - w),
        y: safe.area.y / scale + MARGIN,
        w,
        h: 0,
    }
}

struct Heading {
    title: i32,
    status: i32,
    short: bool,
    starred: bool,
}

fn heading(content: PanelContent, room: i32, scale: i32) -> Heading {
    let title = units(content.title_width, scale);
    let long = units(content.status_width, scale);
    let short = units(content.short_width, scale);
    let stars = if content.starred {
        STARS_WIDTH + PAD
    } else {
        0
    };
    let beside = |status: i32| if status > 0 { status + PAD } else { 0 };
    let fits = |stars: i32, status: i32| title + stars + beside(status) <= room;
    let (status, short, starred) = if fits(stars, long) {
        (long, false, content.starred)
    } else if fits(stars, short) {
        (short, short > 0, content.starred)
    } else if fits(0, short) {
        (short, short > 0, false)
    } else {
        (0, false, false)
    };
    Heading {
        title: title.min(room),
        status,
        short,
        starred,
    }
}

fn pip_column(frame: Rect, x: i32, steps: usize, inset: i32) -> Vec<Rect> {
    let count = if steps > 1 { steps as i32 } else { 0 };
    let room = frame.h - 2 * inset;
    let side = ((room - (count - 1).max(0)) / count.max(1)).min(PIP);
    let gap = if count > 1 {
        ((room - count * side) / (count - 1)).clamp(1, PIP_GAP)
    } else {
        0
    };
    let tall = count * side + (count - 1).max(0) * gap;
    let top = frame.y + (frame.h - tall) / 2;
    (0..count)
        .map(|index| Rect {
            x,
            y: top + index * (side + gap),
            w: side,
            h: side,
        })
        .collect()
}

pub fn mission_panel(safe: &SafeScreen, content: PanelContent) -> MissionPanel {
    let scale = safe.scale;
    let buttons = Buttons::of(content, scale);
    let room = panel_room(safe);
    let text_x = PORTRAIT_INSET + PORTRAIT + PIP_CLEAR + PIP + PIP_CLEAR;
    let end = room.w - buttons.width() + PAD - ICON_GAP;
    let text = end - text_x;
    let counted = text - PROGRESS;
    if counted < NARROW_BELOW - PROGRESS {
        return narrow_panel(safe, content);
    }
    let worst = counted - TEXT_ICON - ICON_GAP;
    let column = if content.measured { PROGRESS } else { 0 };
    let room_for_words = text - column - TEXT_ICON - ICON_GAP;
    let objective = units(content.widest_objective, scale);
    let lines = if content.untitled {
        if objective <= room_for_words { 1 } else { 2 }
    } else if worst >= ONE_LINE_ROOM
        || safe.area.h < SHORT_SCREEN * scale && objective <= room_for_words
    {
        1
    } else if worst >= TWO_LINE_ROOM {
        2
    } else {
        3
    };
    let below = lines * LINE;
    let (head, portrait) = if content.untitled {
        (0, UNTITLED_PORTRAIT)
    } else {
        (LINE + LINE_GAP, PORTRAIT)
    };
    let inner = (head + below).max(portrait);
    let frame = Rect {
        h: inner + 2 * CHIP_PAD + LINE_GAP,
        ..room
    };
    let top = frame.y + (frame.h - head - below) / 2;
    let second = top + head;
    let left = frame.x + text_x;
    let end = frame.x + end;
    let told = heading(content, end - left, scale);
    let rect = |x: i32, y: i32, w: i32, h: i32| Rect { x, y, w, h }.scaled(scale);
    let row = frame.y + frame.h / 2;
    MissionPanel {
        portrait: rect(
            frame.x + PORTRAIT_INSET + (PORTRAIT - portrait) / 2,
            frame.y + (frame.h - portrait) / 2,
            portrait,
            portrait,
        ),
        title: (!content.untitled).then(|| rect(left, top, told.title, LINE)),
        stars: told
            .starred
            .then(|| stars_rect(left + told.title + PAD, top).scaled(scale)),
        status: (told.status > 0).then(|| rect(end - told.status, top, told.status, LINE)),
        short: told.short,
        compact: room.w < PANEL_WIDTH,
        icon: rect(left, second + (below - TEXT_ICON) / 2, TEXT_ICON, TEXT_ICON),
        objective: rect(left + TEXT_ICON + ICON_GAP, second, room_for_words, below),
        progress: content
            .measured
            .then(|| rect(end - PROGRESS, second + (below - LINE) / 2, PROGRESS, LINE)),
        pips: pip_column(
            frame,
            frame.x + PORTRAIT_INSET + PORTRAIT + PIP_CLEAR,
            content.steps,
            border(1) + PIP_CLEAR,
        )
        .into_iter()
        .map(|pip| pip.scaled(scale))
        .collect(),
        pause: Some(buttons.pause_rect(frame, row).scaled(scale)),
        pause_tap: Some(buttons.tap_rect(frame, row).scaled(scale)),
        bulb: buttons.bulb_rect(frame, row).map(|rect| rect.scaled(scale)),
        bulb_cap: buttons.cap_rect(frame, row).map(|rect| rect.scaled(scale)),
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

fn narrow_panel(safe: &SafeScreen, content: PanelContent) -> MissionPanel {
    let scale = safe.scale;
    let buttons = Buttons::of(content, scale);
    let room = panel_room(safe);
    let span = room.w - PAD - buttons.pause - if buttons.tap { PAD } else { 2 * PAD };
    let beside_buttons = room.w - buttons.width() - PAD - PAD;
    let beside_bulb = room.w - buttons.fullest().width() - PAD - PAD;
    let title_lines = if beside_bulb >= ONE_LINE_TITLE { 1 } else { 2 };
    let head = (title_lines * LINE).max(ICON);
    let words = (span - TEXT_ICON - ICON_GAP).max(1);
    let lines = if words >= TWO_LINE_ROOM { 2 } else { 3 };
    let written = lines * LINE;
    let frame = Rect {
        h: head + LINE_GAP + PORTRAIT + LINE_GAP + written + 2 * CHIP_PAD + LINE_GAP,
        ..room
    };
    let top = frame.y + CHIP_PAD + 1;
    let left = frame.x + PAD;
    let middle = top + head + LINE_GAP;
    let below = middle + PORTRAIT + LINE_GAP;
    let pips_x = left + PORTRAIT + ICON_GAP;
    let beside_x = pips_x + PIP + PAD;
    let end = left + span;
    let rect = |x: i32, y: i32, w: i32, h: i32| Rect { x, y, w, h }.scaled(scale);
    let long = units(content.status_width, scale);
    let room_for_status = end - beside_x;
    let short = long > room_for_status;
    let status = if short {
        units(content.short_width, scale)
    } else {
        long
    };
    let second = middle + LINE + LINE_GAP;
    let row = top + head / 2;
    let beside_portrait = Rect {
        y: middle,
        h: PORTRAIT,
        ..frame
    };
    MissionPanel {
        portrait: rect(left, middle, PORTRAIT, PORTRAIT),
        title: Some(rect(left, top, beside_buttons, title_lines * LINE)),
        stars: content
            .starred
            .then(|| stars_rect(beside_x, middle).scaled(scale)),
        status: (status > 0).then(|| rect(beside_x, second, status.min(room_for_status), LINE)),
        short: short && status > 0,
        compact: true,
        icon: rect(
            left,
            below + (written - TEXT_ICON) / 2,
            TEXT_ICON,
            TEXT_ICON,
        ),
        objective: rect(left + TEXT_ICON + ICON_GAP, below, words, written),
        progress: content
            .measured
            .then(|| rect(end - PROGRESS, middle, PROGRESS, LINE)),
        pips: pip_column(beside_portrait, pips_x, content.steps, PIP_INSET)
            .into_iter()
            .map(|pip| pip.scaled(scale))
            .collect(),
        pause: Some(buttons.pause_rect(frame, row).scaled(scale)),
        pause_tap: Some(buttons.tap_rect(frame, row).scaled(scale)),
        bulb: buttons.bulb_rect(frame, row).map(|rect| rect.scaled(scale)),
        bulb_cap: buttons.cap_rect(frame, row).map(|rect| rect.scaled(scale)),
        frame: frame.scaled(scale),
    }
}

impl MissionPanel {
    pub fn status_shown<'a>(
        &self,
        long: &'a str,
        short: &'a str,
        starred: bool,
    ) -> (&'a str, bool) {
        if self.short || self.compact && starred {
            (short, starred)
        } else {
            (long, false)
        }
    }
}

pub fn counter_text(done: u32, wanted: u32) -> String {
    format!("{done} / {wanted}")
}

pub fn shadowed(rect: Rect, scale: i32) -> Rect {
    Rect {
        w: rect.w + card_shadow(scale),
        h: rect.h + card_shadow(scale),
        ..rect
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

pub fn mark_spot(rect: &Rect, numbers: &[Rect], taken: &[Rect], area: &Rect, scale: i32) -> Rect {
    let wanted = mark_slot(rect, taken, area, MARK_ICON * scale, MARK_GAP * scale);
    place_near(&mut numbers.to_vec(), taken, wanted, 0, area)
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChipSize {
    pub caps: Vec<i32>,
    pub label: (i32, i32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sentence {
    pub size: (i32, i32),
    pub lines: i32,
    pub caps: Vec<Rect>,
    pub runs: Vec<(String, Rect)>,
}

impl Sentence {
    pub fn chip_size(&self) -> ChipSize {
        ChipSize {
            caps: Vec::new(),
            label: self.size,
        }
    }
}

pub fn sentence_room(zone: &Rect, scale: i32) -> i32 {
    zone.w - (2 * CHIP_PAD + CAP_GAP) * scale
}

#[derive(Clone, Copy)]
enum Piece<'a> {
    Word(&'a str),
    Symbol,
}

enum Segment {
    Words(String),
    Symbol,
}

fn segments(pieces: &[Piece]) -> Vec<Segment> {
    let mut segments: Vec<Segment> = Vec::new();
    for piece in pieces {
        match (piece, segments.last_mut()) {
            (Piece::Word(word), Some(Segment::Words(run))) => {
                run.push(' ');
                run.push_str(word);
            }
            (Piece::Word(word), _) => segments.push(Segment::Words((*word).to_string())),
            (Piece::Symbol, _) => segments.push(Segment::Symbol),
        }
    }
    segments
}

pub fn sentence(text: &str, caps: &[i32], room: i32, metrics: &TextMetrics) -> Sentence {
    let gap = CAP_GAP * metrics.scale;
    let symbol = caps.iter().sum::<i32>() + gap * (caps.len() as i32 - 1).max(0);
    let (before, after) = text.split_once("{}").unwrap_or((text, ""));
    let mut pieces: Vec<Piece> = before.split_whitespace().map(Piece::Word).collect();
    pieces.push(Piece::Symbol);
    pieces.extend(after.split_whitespace().map(Piece::Word));
    let wide = |segment: &Segment| match segment {
        Segment::Words(run) => (metrics.measure)(run),
        Segment::Symbol => symbol,
    };
    let width = |pieces: &[Piece]| {
        let segments = segments(pieces);
        segments.iter().map(wide).sum::<i32>() + gap * (segments.len() as i32 - 1).max(0)
    };
    let mut lines: Vec<Vec<Piece>> = Vec::new();
    for piece in pieces {
        match lines.last_mut() {
            Some(line) if width(&[line.as_slice(), &[piece]].concat()) <= room => line.push(piece),
            _ => lines.push(vec![piece]),
        }
    }
    let tall = CAP * metrics.scale;
    let row = tall.max(metrics.line);
    let across = lines.iter().map(|line| width(line)).max().unwrap_or(0);
    let count = lines.len() as i32;
    let mut said = Sentence {
        size: (across, count * row + (count - 1).max(0) * gap),
        lines: count,
        caps: Vec::new(),
        runs: Vec::new(),
    };
    for (index, line) in lines.iter().enumerate() {
        let y = index as i32 * (row + gap);
        let mut x = (across - width(line)) / 2;
        for segment in segments(line) {
            let w = wide(&segment);
            match segment {
                Segment::Words(run) => said.runs.push((run, Rect { x, y, w, h: row })),
                Segment::Symbol => {
                    let mut left = x;
                    for cap in caps {
                        said.caps.push(Rect {
                            x: left,
                            y: y + (row - tall) / 2,
                            w: *cap,
                            h: tall,
                        });
                        left += cap + gap;
                    }
                }
            }
            x += w + gap;
        }
    }
    said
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
        h: safe.area.h - EDGE * safe.scale - card_shadow(safe.scale),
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

fn face_floor(safe: &SafeScreen, pad: Option<&PadLayout>) -> i32 {
    let weapons = PadPart::Button(PadControl::Triangle);
    let lower = pad.map(|pad| PadLayout {
        shown: if pad.sights_only {
            pad.shown.without(weapons)
        } else {
            pad.shown
        },
        ..pad.clone()
    });
    lower.map_or(safe.area.y + safe.area.h, |pad| pad_gap(safe, &pad).top)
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
            full(face_floor(safe, pad).min(band)),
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

pub(crate) fn hint_rows(widths: &[i32], room: i32, gap: i32) -> Vec<Vec<usize>> {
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
    let touches = |chips: &[HintChip], rects: &[Rect]| {
        chips
            .iter()
            .any(|chip| rects.iter().any(|rect| chip.frame.intersects(rect)))
    };
    let clear = |chips: &[HintChip]| !touches(chips, bodies) && !touches(chips, buttons);
    if clear(&low) {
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
    let mut tops: Vec<i32> = buttons
        .iter()
        .map(|button| button.y + button.h + CHIP_GAP * scale)
        .filter(|top| *top > raised_top && *top + tall <= zone.y + zone.h)
        .collect();
    tops.push(raised_top);
    sf_core::sort_by_rank(&mut tops, |top| [i64::from(*top), 0, 0, 0]);
    let places: Vec<Vec<HintChip>> = tops.into_iter().map(raised).collect();
    places
        .iter()
        .find(|chips| clear(chips))
        .or_else(|| places.iter().find(|chips| !touches(chips, buttons)))
        .cloned()
        .unwrap_or(low)
}

const SENTENCE_ROOMS: [i32; 4] = [8, 6, 5, 4];
const SENTENCE_LINES: i32 = 2;

pub fn sentence_chips(
    wrap: impl Fn(i32) -> Sentence,
    others: &[ChipSize],
    (zone, scale): (&Rect, i32),
    bodies: &[Rect],
    raised_top: i32,
    buttons: &[Rect],
) -> (Sentence, Vec<HintChip>) {
    let place = |eighths: i32| {
        let said = wrap(sentence_room(zone, scale) * eighths / 8);
        let mut sizes = vec![said.chip_size()];
        sizes.extend_from_slice(others);
        let chips = hatch_chip(zone, scale, &sizes, bodies, raised_top, buttons);
        (said, chips)
    };
    let fits = |(said, chips): &(Sentence, Vec<HintChip>)| {
        said.lines <= SENTENCE_LINES
            && !chips
                .iter()
                .any(|chip| buttons.iter().any(|button| chip.frame.intersects(button)))
    };
    SENTENCE_ROOMS
        .into_iter()
        .map(place)
        .find(fits)
        .unwrap_or_else(|| place(SENTENCE_ROOMS[0]))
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

    #[test]
    fn a_sentence_wraps_around_its_symbol() {
        let measure = |text: &str| text.chars().count() as i32 * 10;
        let metrics = TextMetrics {
            scale: 2,
            line: 20,
            measure: &measure,
        };
        let text = "Appuyer sur {} pour entrer";
        let wide = sentence(text, &[34], 1000, &metrics);
        assert_eq!(wide.lines, 1);
        let [(before, first), (after, second)] = &wide.runs[..] else {
            panic!("{:?}", wide.runs);
        };
        assert_eq!(
            (before.as_str(), after.as_str()),
            ("Appuyer sur", "pour entrer")
        );
        assert!(first.x + first.w < wide.caps[0].x);
        assert!(wide.caps[0].x + wide.caps[0].w < second.x);
        let narrow = sentence(text, &[34], 200, &metrics);
        assert_eq!(narrow.lines, 2);
        assert!(narrow.size.0 <= 200 && narrow.size.1 > wide.size.1);
    }
    use crate::layout::{Insets, mission_scale};
    use crate::safe_layout::{NOTCHES, within};
    use crate::setup_layout::TEST_SCREENS;
    use crate::widget_style::card_shadow;

    fn safes() -> Vec<(SafeScreen, bool)> {
        TEST_SCREENS
            .into_iter()
            .flat_map(|(screen, coarse)| {
                let scale = mission_scale(screen, coarse);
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
            tap: false,
            short_width: 0,
            starred: false,
            untitled: false,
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
    fn the_panel_shadow_stays_clear_of_the_right_edge() {
        for (safe, _) in safes() {
            let scale = safe.scale;
            for steps in [1, 4] {
                let panel = mission_panel(&safe, content(scale, steps, true));
                let shadow = panel.frame.x + panel.frame.w + card_shadow(scale);
                assert!(
                    shadow <= safe.area.x + safe.area.w - 2 * scale,
                    "{:?} {:?}",
                    safe.screen,
                    panel.frame
                );
            }
        }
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
            let under = stars.y >= beside.y + beside.h;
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
                    tap: coarse,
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
        let untitled = PanelContent {
            untitled: true,
            ..content(2, 4, false)
        };
        let compact = mission_panel(&phone, untitled);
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
            let pad = coarse.then(|| {
                let mut pad = safe.under_panel(60 * safe.scale).pad();
                crate::mission_framing::mission_layout(&mut pad, true);
                pad
            });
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
            let scale = mission_scale(screen, coarse);
            let safe = SafeScreen::new(screen, Insets::default(), scale);
            let plain = mission_panel(&safe, content(scale, 2, true));
            assert_eq!(plain.status, None);
            let panel = mission_panel(
                &safe,
                PanelContent {
                    status_width: 70 * scale,
                    ..content(scale, 2, true)
                },
            );
            let status = panel.status.unwrap();
            assert!(status.w >= 70 * scale, "{screen:?} {status:?}");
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
        assert!(progress.x >= panel.portrait.x + panel.portrait.w);
        assert!(progress.y < panel.objective.y);
        assert!(progress.w >= PROGRESS * 2);
        assert_eq!(counter_text(1, 3), "1 / 3");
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
}
