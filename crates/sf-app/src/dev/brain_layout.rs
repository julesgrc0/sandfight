use sf_game::brain_graph::OPEN_SECTIONS;
use sf_game::{Block, BotLevel, CodeStep};

use crate::dev::brain_editor::EditorNode;
use crate::dev::brain_text::{self, NO, YES};
use crate::fit::fit_text;
use crate::layout::Rect;

pub const MIN_ZOOM: f32 = 0.25;
pub const MAX_ZOOM: f32 = 2.0;
pub const FONT_UNITS: f32 = 11.0;
pub const LINK_REACH: f32 = 8.0;
pub const HANDLE_REACH: f32 = 8.0;
pub const PANEL_WIDTH: i32 = 180;
const MARGIN: i32 = 4;
const GAP: i32 = 2;
const FIT_PADDING: f32 = 16.0;
const STUB: f32 = 14.0;
const LANE: f32 = 12.0;
const BEND_COST: f32 = 30.0;
const HIT_COST: f32 = 100_000.0;
const OVERLAP_COST: f32 = 2.0;
const PORT_SPREAD: f32 = 7.0;
const LABEL_SIZE: f32 = 10.0;
const NAME_SIZE: f32 = 11.0;
const DETAIL_SIZE: f32 = 8.0;
const CODE_SIZE: (f32, f32) = (140.0, 50.0);
const TEST_SIZE: (f32, f32) = (196.0, 80.0);
const ADJUST_SIZE: (f32, f32) = (156.0, 40.0);
const TEST_TEXT_WIDTH: f32 = 128.0;
const ADJUST_TEXT_WIDTH: f32 = 144.0;
const ICON_UNITS: f32 = 16.0;
const DUEL_BUTTON: i32 = 74;
const MAP_SHAPE: (i32, i32) = (416, 216);
const TOP_WEIGHTS: [i32; 9] = [9, 8, 7, 13, 10, 11, 14, 10, 7];

pub type Point = (f32, f32);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Panels {
    pub trial: bool,
    pub duel: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrainLayout {
    pub back: Rect,
    pub tabs: [Rect; 4],
    pub undo: Rect,
    pub redo: Rect,
    pub save: Rect,
    pub trial_buttons: [Rect; 2],
    pub duel: Option<Rect>,
    pub trial: Option<Rect>,
    pub canvas: Rect,
    pub panel: Rect,
    pub content: Rect,
    pub add_test: Rect,
    pub add_adjust: Rect,
    pub fit: Rect,
    pub problem: Rect,
    pub status: Rect,
}

impl BrainLayout {
    pub fn rects(&self) -> Vec<Rect> {
        let mut rects = vec![
            self.back,
            self.undo,
            self.redo,
            self.save,
            self.canvas,
            self.panel,
            self.add_test,
            self.add_adjust,
            self.fit,
            self.problem,
            self.status,
        ];
        rects.extend(self.tabs);
        rects.extend(self.trial_buttons);
        rects.extend(self.duel);
        rects.extend(self.trial);
        rects
    }
}

pub fn row_height(scale: i32, text: i32) -> i32 {
    text + 8 * scale
}

pub fn brain_layout(screen: (i32, i32), scale: i32, text: i32, panels: Panels) -> BrainLayout {
    let margin = MARGIN * scale;
    let gap = GAP * scale;
    let row = row_height(scale, text);
    let width = screen.0 - 2 * margin;
    let back = Rect {
        x: margin,
        y: margin,
        w: row,
        h: row,
    };
    let room = width - row - gap * TOP_WEIGHTS.len() as i32;
    let total: i32 = TOP_WEIGHTS.iter().sum();
    let mut x = back.x + back.w + gap;
    let cells = TOP_WEIGHTS.map(|weight| {
        let cell = Rect {
            x,
            y: margin,
            w: room * weight / total,
            h: row,
        };
        x += cell.w + gap;
        cell
    });
    let mut top = margin + row + gap;
    let duel = panels.duel.then(|| {
        let line = Rect {
            x: margin,
            y: top,
            w: width,
            h: row,
        };
        top += row + gap;
        line
    });
    let foot = 2 * text + 4 * scale;
    let foot_y = screen.1 - margin - foot;
    let tool = 74 * scale;
    let tools = [0, 1, 2].map(|index| Rect {
        x: margin + index * (tool + gap),
        y: foot_y + (foot - row) / 2,
        w: tool,
        h: row,
    });
    let info_x = tools[2].x + tool + 2 * gap;
    let info = screen.0 - margin - info_x;
    let problem = Rect {
        x: info_x,
        y: foot_y,
        w: info,
        h: foot / 2,
    };
    let status = Rect {
        y: foot_y + foot / 2,
        ..problem
    };
    let bottom = foot_y - gap;
    let panel_width = PANEL_WIDTH * scale;
    let panel = Rect {
        x: screen.0 - margin - panel_width,
        y: top,
        w: panel_width,
        h: bottom - top,
    };
    let free = panel.x - gap - margin;
    let trial = panels.trial.then(|| Rect {
        x: margin,
        y: top,
        w: free * 2 / 5,
        h: bottom - top,
    });
    let canvas_x = trial.map_or(margin, |band| band.x + band.w + gap);
    let canvas = Rect {
        x: canvas_x,
        y: top,
        w: panel.x - gap - canvas_x,
        h: bottom - top,
    };
    let content = Rect {
        w: panel.x + panel.w - canvas.x,
        ..canvas
    };
    BrainLayout {
        back,
        tabs: [cells[0], cells[1], cells[2], cells[3]],
        undo: cells[4],
        redo: cells[5],
        save: cells[6],
        trial_buttons: [cells[7], cells[8]],
        duel,
        trial,
        canvas,
        panel,
        content,
        add_test: tools[0],
        add_adjust: tools[1],
        fit: tools[2],
        problem,
        status,
    }
}

pub fn duel_cells(line: Rect, scale: i32) -> (Rect, Rect) {
    let gap = GAP * scale;
    let button = DUEL_BUTTON * scale;
    let text = Rect {
        w: line.w - button - gap,
        ..line
    };
    let stop = Rect {
        x: line.x + line.w - button,
        w: button,
        ..line
    };
    (text, stop)
}

pub fn value_box(at: Point, width: f32, size: f32) -> Rect {
    let pad = (size / 5.0).ceil();
    let (left, top) = ((at.0 - pad).floor(), (at.1 - pad).floor());
    Rect {
        x: left as i32,
        y: top as i32,
        w: ((at.0 + width + pad).ceil() - left) as i32,
        h: ((at.1 + size + pad).ceil() - top) as i32,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Area {
    pub fn around(center: Point, size: (f32, f32)) -> Area {
        Area {
            x: center.0 - size.0 / 2.0,
            y: center.1 - size.1 / 2.0,
            w: size.0,
            h: size.1,
        }
    }

    pub fn center(&self) -> Point {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    pub fn contains(&self, p: Point) -> bool {
        p.0 >= self.x && p.0 <= self.x + self.w && p.1 >= self.y && p.1 <= self.y + self.h
    }

    pub fn union(&self, other: &Area) -> Area {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        Area {
            x,
            y,
            w: (self.x + self.w).max(other.x + other.w) - x,
            h: (self.y + self.h).max(other.y + other.h) - y,
        }
    }

    fn crossed_by(&self, a: Point, b: Point) -> bool {
        let inner = 1.0;
        a.0.min(b.0) < self.x + self.w - inner
            && a.0.max(b.0) > self.x + inner
            && a.1.min(b.1) < self.y + self.h - inner
            && a.1.max(b.1) > self.y + inner
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Code,
    Test,
    Adjust,
}

pub fn shape(block: Block) -> Shape {
    match block {
        Block::Code(_) => Shape::Code,
        Block::Test { .. } => Shape::Test,
        Block::Adjust { .. } => Shape::Adjust,
    }
}

pub fn block_size(block: Block) -> (f32, f32) {
    match shape(block) {
        Shape::Code => CODE_SIZE,
        Shape::Test => TEST_SIZE,
        Shape::Adjust => ADJUST_SIZE,
    }
}

pub fn center_of(node: &EditorNode) -> Point {
    (node.at.0 as f32, node.at.1 as f32)
}

pub fn area_of(node: &EditorNode) -> Area {
    Area::around(center_of(node), block_size(node.block))
}

pub fn covers(node: &EditorNode, p: Point) -> bool {
    let area = area_of(node);
    if shape(node.block) != Shape::Test {
        return area.contains(p);
    }
    let center = area.center();
    (p.0 - center.0).abs() / (area.w / 2.0) + (p.1 - center.1).abs() / (area.h / 2.0) <= 1.0
}

pub fn block_at(nodes: &[EditorNode], p: Point) -> Option<u16> {
    nodes
        .iter()
        .rev()
        .find(|node| covers(node, p))
        .map(|node| node.id)
}

pub fn editable_source(block: Block) -> bool {
    match block {
        Block::Code(step) => OPEN_SECTIONS.contains(&step),
        _ => true,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub from: u16,
    pub outlet: usize,
    pub to: u16,
    pub points: Vec<Point>,
    pub editable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outlet {
    pub from: u16,
    pub outlet: usize,
    pub at: Point,
    pub linked: bool,
    pub label: Option<(&'static str, Point)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

impl Side {
    const ALL: [Side; 4] = [Side::Right, Side::Bottom, Side::Left, Side::Top];

    fn heading(self) -> Point {
        match self {
            Side::Left => (-1.0, 0.0),
            Side::Right => (1.0, 0.0),
            Side::Top => (0.0, -1.0),
            Side::Bottom => (0.0, 1.0),
        }
    }

    fn anchor(self, area: &Area, slide: f32) -> Point {
        let center = area.center();
        match self {
            Side::Left => (area.x, center.1 + slide),
            Side::Right => (area.x + area.w, center.1 + slide),
            Side::Top => (center.0 + slide, area.y),
            Side::Bottom => (center.0 + slide, area.y + area.h),
        }
    }
}

fn ahead(p: Point, side: Side, length: f32) -> Point {
    let heading = side.heading();
    (p.0 + heading.0 * length, p.1 + heading.1 * length)
}

fn simplified(points: Vec<Point>) -> Vec<Point> {
    let mut kept: Vec<Point> = Vec::with_capacity(points.len());
    for point in points {
        if kept.last() == Some(&point) {
            continue;
        }
        if let [.., before, last] = kept[..] {
            let straight = (before.0 == last.0 && last.0 == point.0)
                || (before.1 == last.1 && last.1 == point.1);
            let onward =
                (last.0 - before.0) * (point.0 - last.0) + (last.1 - before.1) * (point.1 - last.1);
            if straight && onward >= 0.0 {
                kept.pop();
            }
        }
        kept.push(point);
    }
    kept
}

fn length(a: Point, b: Point) -> f32 {
    (a.0 - b.0).abs() + (a.1 - b.1).abs()
}

fn shared(a: (Point, Point), b: (Point, Point)) -> f32 {
    let along = |from: f32, to: f32, other_from: f32, other_to: f32| {
        (from.max(to).min(other_from.max(other_to)) - from.min(to).max(other_from.min(other_to)))
            .max(0.0)
    };
    if a.0.1 == a.1.1 && b.0.1 == b.1.1 && (a.0.1 - b.0.1).abs() < 3.0 {
        along(a.0.0, a.1.0, b.0.0, b.1.0)
    } else if a.0.0 == a.1.0 && b.0.0 == b.1.0 && (a.0.0 - b.0.0).abs() < 3.0 {
        along(a.0.1, a.1.1, b.0.1, b.1.1)
    } else {
        0.0
    }
}

fn cost(points: &[Point], areas: &[Area]) -> f32 {
    let mut total = BEND_COST * points.len().saturating_sub(2) as f32;
    for pair in points.windows(2) {
        total += length(pair[0], pair[1]);
        total += HIT_COST
            * areas
                .iter()
                .filter(|area| area.crossed_by(pair[0], pair[1]))
                .count() as f32;
    }
    for triple in points.windows(3) {
        let onward = (triple[1].0 - triple[0].0) * (triple[2].0 - triple[1].0)
            + (triple[1].1 - triple[0].1) * (triple[2].1 - triple[1].1);
        if onward < 0.0 {
            total += HIT_COST;
        }
    }
    total
}

fn overlap(points: &[Point], to: u16, routed: &[Link]) -> f32 {
    let mut total = 0.0;
    for other in routed.iter().filter(|other| other.to != to) {
        for pair in points.windows(2) {
            for held in other.points.windows(2) {
                total += shared((pair[0], pair[1]), (held[0], held[1]));
            }
        }
    }
    total * OVERLAP_COST
}

fn lanes(areas: &[Area], a: Point, b: Point) -> (Vec<f32>, Vec<f32>) {
    let mut xs = vec![(a.0 + b.0) / 2.0];
    let mut ys = vec![(a.1 + b.1) / 2.0];
    let Some(all) = areas.iter().copied().reduce(|all, area| all.union(&area)) else {
        return (xs, ys);
    };
    let reach = 240.0;
    for area in areas {
        for x in [area.x - LANE, area.x + area.w + LANE] {
            if x > a.0.min(b.0) - reach && x < a.0.max(b.0) + reach {
                xs.push(x);
            }
        }
        for y in [area.y - LANE, area.y + area.h + LANE] {
            if y > a.1.min(b.1) - reach && y < a.1.max(b.1) + reach {
                ys.push(y);
            }
        }
    }
    xs.extend([all.x - LANE, all.x + all.w + LANE]);
    ys.extend([all.y - LANE, all.y + all.h + LANE]);
    for values in [&mut xs, &mut ys] {
        values.sort_by(f32::total_cmp);
        values.dedup();
    }
    (xs, ys)
}

fn connections(a: Point, b: Point, areas: &[Area]) -> Vec<Vec<Point>> {
    let (xs, ys) = lanes(areas, a, b);
    let mut found = vec![vec![a, (b.0, a.1), b], vec![a, (a.0, b.1), b]];
    found.extend(xs.into_iter().map(|x| vec![a, (x, a.1), (x, b.1), b]));
    found.extend(ys.into_iter().map(|y| vec![a, (a.0, y), (b.0, y), b]));
    found
}

struct Route<'a> {
    areas: &'a [Area],
    routed: &'a [Link],
    from: Area,
    to: Area,
    slide: f32,
    target: u16,
}

impl Route<'_> {
    fn best(&self, exits: &[Side]) -> (Side, Vec<Point>) {
        let mut best = (f32::INFINITY, Side::Right, Vec::new());
        for &exit in exits {
            let start = exit.anchor(&self.from, self.slide);
            for entry in Side::ALL {
                let end = entry.anchor(&self.to, 0.0);
                let a = ahead(start, exit, STUB);
                let b = ahead(end, entry, STUB);
                for middle in connections(a, b, self.areas) {
                    let mut points = vec![start];
                    points.extend(middle);
                    points.push(end);
                    let points = simplified(points);
                    let base = cost(&points, self.areas);
                    if base >= best.0 {
                        continue;
                    }
                    let total = base + overlap(&points, self.target, self.routed);
                    if total < best.0 {
                        best = (total, exit, points);
                    }
                }
            }
        }
        (best.1, best.2)
    }
}

fn outlet_label(
    node: &EditorNode,
    outlet: usize,
    at: Point,
    side: Side,
) -> Option<(&'static str, Point)> {
    if shape(node.block) != Shape::Test {
        return None;
    }
    let text = if outlet == 0 { YES } else { NO };
    let out = ahead(at, side, 11.0);
    let aside = match side {
        Side::Left | Side::Right => (out.0, out.1 - 8.0),
        Side::Top | Side::Bottom => (out.0 + 13.0, out.1),
    };
    Some((text, aside))
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wiring {
    pub links: Vec<Link>,
    pub outlets: Vec<Outlet>,
}

pub fn wiring(nodes: &[EditorNode]) -> Wiring {
    let areas: Vec<Area> = nodes.iter().map(area_of).collect();
    let mut links: Vec<Link> = Vec::new();
    let mut outlets = Vec::new();
    let mut order: Vec<&EditorNode> = nodes.iter().collect();
    order.sort_by_key(|node| editable_source(node.block));
    for node in order {
        let from = area_of(node);
        let test = shape(node.block) == Shape::Test;
        let mut taken: Vec<Side> = Vec::new();
        for (outlet, next) in node.next.iter().enumerate() {
            let slide = if shape(node.block) == Shape::Code {
                (outlet as f32 - (node.next.len() as f32 - 1.0) / 2.0) * PORT_SPREAD
            } else {
                0.0
            };
            let free: Vec<Side> = Side::ALL
                .into_iter()
                .filter(|side| !(test && taken.contains(side)))
                .collect();
            let target = next.and_then(|id| nodes.iter().find(|held| held.id == id));
            let (side, at) = match target {
                Some(target) => {
                    let route = Route {
                        areas: &areas,
                        routed: &links,
                        from,
                        to: area_of(target),
                        slide,
                        target: target.id,
                    };
                    let (side, points) = route.best(&free);
                    let at = points.first().copied().unwrap_or_else(|| from.center());
                    links.push(Link {
                        from: node.id,
                        outlet,
                        to: target.id,
                        points,
                        editable: editable_source(node.block),
                    });
                    (side, at)
                }
                None => {
                    let side = free.first().copied().unwrap_or(Side::Right);
                    (side, side.anchor(&from, slide))
                }
            };
            taken.push(side);
            if editable_source(node.block) {
                outlets.push(Outlet {
                    from: node.id,
                    outlet,
                    at,
                    linked: target.is_some(),
                    label: outlet_label(node, outlet, at, side),
                });
            }
        }
    }
    Wiring { links, outlets }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LinkAspect {
    Faded,
    Usual,
    Trail,
    Lit,
}

pub fn link_aspect(link: &Link, focus: Option<u16>, trail: &[(u16, usize)]) -> LinkAspect {
    if focus.is_some_and(|id| link.from == id || link.to == id) {
        LinkAspect::Lit
    } else if trail.contains(&(link.from, link.outlet)) {
        LinkAspect::Trail
    } else if focus.is_some() {
        LinkAspect::Faded
    } else {
        LinkAspect::Usual
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrialLayout {
    pub pause: Rect,
    pub restart: Rect,
    pub speeds: [Rect; 3],
    pub next: Rect,
    pub view: Rect,
    pub info: [Rect; 4],
}

impl TrialLayout {
    pub fn rects(&self) -> Vec<Rect> {
        let mut rects = vec![self.pause, self.restart, self.next, self.view];
        rects.extend(self.speeds);
        rects.extend(self.info);
        rects
    }
}

pub fn trial_layout(band: Rect, scale: i32, text: i32) -> TrialLayout {
    let gap = GAP * scale;
    let row = row_height(scale, text);
    let line = text + 2 * scale;
    let cell = |line_index: i32, column: i32, columns: i32| {
        let width = (band.w - (columns - 1) * gap) / columns;
        Rect {
            x: band.x + column * (width + gap),
            y: band.y + line_index * (row + gap),
            w: width,
            h: row,
        }
    };
    let top = band.y + 3 * (row + gap);
    let room = band.y + band.h - top - gap - 4 * line;
    let height = (band.w * MAP_SHAPE.1 / MAP_SHAPE.0).min(room);
    let view = Rect {
        x: band.x,
        y: top,
        w: band.w,
        h: height,
    };
    let info = [0, 1, 2, 3].map(|index| Rect {
        x: band.x,
        y: view.y + view.h + gap + index * line,
        w: band.w,
        h: line,
    });
    TrialLayout {
        pause: cell(0, 0, 2),
        restart: cell(0, 1, 2),
        speeds: [cell(1, 0, 3), cell(1, 1, 3), cell(1, 2, 3)],
        next: cell(2, 0, 1),
        view,
        info,
    }
}

fn distance_to_segment(p: Point, a: Point, b: Point) -> f32 {
    let along = (b.0 - a.0, b.1 - a.1);
    let squared = along.0 * along.0 + along.1 * along.1;
    let ratio = if squared == 0.0 {
        0.0
    } else {
        (((p.0 - a.0) * along.0 + (p.1 - a.1) * along.1) / squared).clamp(0.0, 1.0)
    };
    let near = (a.0 + along.0 * ratio, a.1 + along.1 * ratio);
    ((p.0 - near.0).powi(2) + (p.1 - near.1).powi(2)).sqrt()
}

pub fn link_at(links: &[Link], p: Point, reach: f32, without: Option<u16>) -> Option<(u16, usize)> {
    links
        .iter()
        .filter(|link| link.editable && without != Some(link.from) && without != Some(link.to))
        .filter_map(|link| {
            link.points
                .windows(2)
                .map(|pair| distance_to_segment(p, pair[0], pair[1]))
                .min_by(f32::total_cmp)
                .filter(|&distance| distance <= reach)
                .map(|distance| (distance, link))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, link)| (link.from, link.outlet))
}

pub fn outlet_at(outlets: &[Outlet], p: Point, reach: f32) -> Option<(u16, usize)> {
    outlets
        .iter()
        .find(|outlet| length(outlet.at, p) <= reach * 1.5)
        .map(|outlet| (outlet.from, outlet.outlet))
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextLine {
    pub text: String,
    pub center: Point,
    pub size: f32,
    pub width: f32,
    pub dim: bool,
    pub whole: bool,
}

pub struct CodeBadge {
    pub icon: Point,
    pub side: f32,
}

pub fn code_badge(node: &EditorNode) -> CodeBadge {
    let area = area_of(node);
    CodeBadge {
        icon: (area.x + 12.0, area.y + 12.0),
        side: ICON_UNITS,
    }
}

pub fn pixel_size(line: &TextLine, unit: f32, measured: f32) -> f32 {
    let wanted = line.size * unit;
    if wanted < FONT_UNITS && measured <= line.width * unit {
        FONT_UNITS
    } else {
        wanted
    }
}

pub fn units_wide(measured: i32, size: f32) -> f32 {
    measured as f32 * size / FONT_UNITS
}

fn wrapped(
    text: &str,
    size: f32,
    width: f32,
    measure: &impl Fn(&str) -> i32,
) -> (Vec<String>, bool) {
    let limit = (width * FONT_UNITS / size) as i32;
    let fitted = fit_text(text, limit, 2, measure);
    let whole = fitted.is_whole();
    (fitted.lines().map(str::to_string).collect(), whole)
}

pub fn block_text(node: &EditorNode, measure: &impl Fn(&str) -> i32) -> Vec<TextLine> {
    let center = center_of(node);
    let line = |text: String, offset: Point, size: f32, width: f32, dim: bool| {
        let whole = units_wide(measure(&text), size) <= width;
        TextLine {
            text,
            center: (center.0 + offset.0, center.1 + offset.1),
            size,
            width,
            dim,
            whole,
        }
    };
    let stacked = |text: String, width: f32| {
        let (lines, whole) = wrapped(&text, LABEL_SIZE, width, measure);
        let count = lines.len() as f32;
        lines
            .into_iter()
            .enumerate()
            .map(|(index, part)| {
                let y = (index as f32 - (count - 1.0) / 2.0) * (LABEL_SIZE + 2.0);
                let mut shown = line(part, (0.0, y), LABEL_SIZE, width, false);
                shown.whole &= whole;
                shown
            })
            .collect::<Vec<_>>()
    };
    match node.block {
        Block::Code(step) => code_lines(step, line),
        Block::Test {
            fact,
            compare,
            value,
        } => stacked(brain_text::sentence(fact, compare, value), TEST_TEXT_WIDTH),
        Block::Adjust { dial, percent } => stacked(
            brain_text::adjust_sentence(dial, percent),
            ADJUST_TEXT_WIDTH,
        ),
    }
}

fn code_lines(
    step: CodeStep,
    line: impl Fn(String, Point, f32, f32, bool) -> TextLine,
) -> Vec<TextLine> {
    let source = step.source();
    let wide = CODE_SIZE.0 - 8.0;
    vec![
        line(
            brain_text::code_name(step).to_string(),
            (8.0, -13.0),
            NAME_SIZE,
            wide - 2.0 * ICON_UNITS,
            false,
        ),
        line(source.file.to_string(), (0.0, 3.0), DETAIL_SIZE, wide, true),
        line(
            source.item.to_string(),
            (0.0, 15.0),
            DETAIL_SIZE,
            wide,
            true,
        ),
    ]
}

pub fn bounding(nodes: &[EditorNode], wiring: &Wiring) -> Area {
    let blocks = nodes.iter().map(area_of);
    let points = wiring
        .links
        .iter()
        .flat_map(|link| link.points.iter())
        .map(|&point| Area::around(point, (0.0, 0.0)));
    blocks
        .chain(points)
        .reduce(|all, area| all.union(&area))
        .unwrap_or_else(|| Area::around((0.0, 0.0), CODE_SIZE))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub zoom: f32,
    pub pan: Point,
}

impl Camera {
    pub fn to_screen(&self, p: Point, scale: i32) -> Point {
        let unit = self.unit(scale);
        (p.0 * unit + self.pan.0, p.1 * unit + self.pan.1)
    }

    pub fn to_graph(&self, p: Point, scale: i32) -> Point {
        let unit = self.unit(scale);
        ((p.0 - self.pan.0) / unit, (p.1 - self.pan.1) / unit)
    }

    pub fn unit(&self, scale: i32) -> f32 {
        self.zoom * scale as f32
    }

    pub fn zoomed(&self, pointer: Point, factor: f32, scale: i32) -> Camera {
        let held = self.to_graph(pointer, scale);
        let zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        let unit = zoom * scale as f32;
        Camera {
            zoom,
            pan: (pointer.0 - held.0 * unit, pointer.1 - held.1 * unit),
        }
    }

    pub fn centered(zoom: f32, target: Point, canvas: &Rect, scale: i32) -> Camera {
        let unit = zoom * scale as f32;
        let middle = (
            canvas.x as f32 + canvas.w as f32 / 2.0,
            canvas.y as f32 + canvas.h as f32 / 2.0,
        );
        Camera {
            zoom,
            pan: (middle.0 - target.0 * unit, middle.1 - target.1 * unit),
        }
    }

    pub fn fitting(all: Area, canvas: &Rect, scale: i32) -> Camera {
        let wanted = (all.w + 2.0 * FIT_PADDING, all.h + 2.0 * FIT_PADDING);
        let zoom = (canvas.w as f32 / (wanted.0 * scale as f32))
            .min(canvas.h as f32 / (wanted.1 * scale as f32))
            .clamp(MIN_ZOOM, MAX_ZOOM);
        Camera::centered(zoom, all.center(), canvas, scale)
    }
}

pub fn faulty_block(problem: &str) -> Option<(BotLevel, u16)> {
    let (level, rest) = problem.split_once(" : ")?;
    let level = [BotLevel::Faible, BotLevel::Moyen, BotLevel::Fort]
        .into_iter()
        .find(|held| format!("{held:?}") == level)?;
    let id = rest.match_indices("bloc ").find_map(|(start, found)| {
        let digits: String = rest[start + found.len()..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        digits.parse().ok()
    })?;
    Some((level, id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dev::brain_duel::{DuelState, IDENTICAL, duel_text, seeded_text};
    use crate::dev::brain_editor::BrainEditor;
    use crate::layout::ui_scale;
    use sf_assets::Font;
    use sf_game::{Brains, Compare, Dial, Fact};

    const SCREENS: [(i32, i32); 6] = [
        (960, 540),
        (1280, 720),
        (1366, 768),
        (1600, 900),
        (1920, 1080),
        (2560, 1440),
    ];
    const LEVELS: [BotLevel; 3] = [BotLevel::Faible, BotLevel::Moyen, BotLevel::Fort];

    fn panels() -> [Panels; 4] {
        [(false, false), (true, false), (false, true), (true, true)]
            .map(|(trial, duel)| Panels { trial, duel })
    }

    fn measure(font: &Font) -> impl Fn(&str) -> i32 + '_ {
        |text| text.chars().map(|ch| font.advance(ch)).sum::<u32>() as i32
    }

    fn editor() -> BrainEditor {
        BrainEditor::new(Brains::shipped().as_ref().clone())
    }

    fn grown() -> BrainEditor {
        let mut editor = editor();
        let first = editor.add_test((110, 70)).unwrap();
        assert!(editor.insert_on_link(1, 0, first));
        let second = editor.add_test((110, 210)).unwrap();
        assert!(editor.insert_on_link(3, 0, second));
        for (at, from, outlet) in [
            ((330, 70), first, 1),
            ((330, 210), 2, 0),
            ((550, 70), second, 1),
        ] {
            let id = editor.add_adjust(at).unwrap();
            assert!(editor.insert_on_link(from, outlet, id));
        }
        assert_eq!(editor.problem(), None);
        editor
    }

    fn inside(rect: &Rect, screen: (i32, i32)) -> bool {
        rect.w > 0
            && rect.h > 0
            && rect.x >= 0
            && rect.y >= 0
            && rect.x + rect.w <= screen.0
            && rect.y + rect.h <= screen.1
    }

    #[test]
    fn a_focused_block_lights_its_links_and_fades_the_others() {
        let link = Link {
            from: 1,
            outlet: 0,
            to: 2,
            points: Vec::new(),
            editable: false,
        };
        assert_eq!(link_aspect(&link, None, &[]), LinkAspect::Usual);
        assert_eq!(link_aspect(&link, Some(1), &[]), LinkAspect::Lit);
        assert_eq!(link_aspect(&link, Some(2), &[]), LinkAspect::Lit);
        assert_eq!(link_aspect(&link, Some(3), &[]), LinkAspect::Faded);
        assert_eq!(link_aspect(&link, None, &[(1, 0)]), LinkAspect::Trail);
        assert_eq!(link_aspect(&link, Some(3), &[(1, 0)]), LinkAspect::Trail);
        assert_eq!(link_aspect(&link, Some(2), &[(1, 0)]), LinkAspect::Lit);
    }

    #[test]
    fn the_value_box_covers_its_text() {
        let held = value_box((10.4, 20.6), 31.2, 10.0);
        assert!(held.x < 10 && held.y < 20);
        assert!(held.x + held.w > 42 && held.y + held.h > 31);
    }

    #[test]
    fn a_usual_duel_line_shows_its_seed_on_a_wide_screen() {
        let font = Font::load();
        let tally = sf_game::duel::Tally {
            wins: 61,
            losses: 39,
            ..sf_game::duel::Tally::default()
        };
        let plain = duel_text(BotLevel::Fort, DuelState::Done, 100, 100, &tally);
        let shown = seeded_text(&plain, 999_999);
        let screen = (1920, 1080);
        let scale = ui_scale(screen, false);
        let panels = Panels {
            trial: false,
            duel: true,
        };
        let line = brain_layout(screen, scale, 11 * scale, panels)
            .duel
            .unwrap();
        let (text, _) = duel_cells(line, scale);
        assert!(measure(&font)(&shown) * scale <= text.w, "{shown}");
    }

    #[test]
    fn the_duel_line_holds_its_longest_text() {
        let font = Font::load();
        let tally = sf_game::duel::Tally {
            wins: 100,
            draws: 100,
            ..sf_game::duel::Tally::default()
        };
        let texts = [
            duel_text(BotLevel::Faible, DuelState::Done, 100, 100, &tally),
            duel_text(BotLevel::Moyen, DuelState::Stopped, 100, 100, &tally),
            "Duel Faible 100/100 : 100 victoires, 100 nuls, 100 % +/- 100 : Pas de différence nette"
                .to_string(),
            IDENTICAL.to_string(),
        ];
        for screen in SCREENS {
            for panels in panels().into_iter().filter(|panels| panels.duel) {
                let scale = ui_scale(screen, false);
                let line = brain_layout(screen, scale, 11 * scale, panels)
                    .duel
                    .unwrap();
                let (text, stop) = duel_cells(line, scale);
                assert!(!text.intersects(&stop));
                assert!(stop.x + stop.w <= line.x + line.w);
                for shown in &texts {
                    assert!(
                        measure(&font)(shown) * scale <= text.w,
                        "{screen:?} {shown}"
                    );
                }
                for label in ["Arrêter", "Fermer"] {
                    assert!(measure(&font)(label) * scale <= stop.w - 16 * scale);
                }
            }
        }
    }

    #[test]
    fn the_trial_band_holds_its_controls_and_the_match() {
        let (width, height) = sf_game::MapSize::Small.dimensions();
        assert_eq!(MAP_SHAPE, (width, height));
        let font = Font::load();
        for screen in SCREENS {
            for panels in panels().into_iter().filter(|panels| panels.trial) {
                let scale = ui_scale(screen, false);
                let band = brain_layout(screen, scale, 11 * scale, panels)
                    .trial
                    .unwrap();
                let layout = trial_layout(band, scale, 11 * scale);
                let rects = layout.rects();
                for (index, rect) in rects.iter().enumerate() {
                    assert!(
                        rect.x >= band.x
                            && rect.y >= band.y
                            && rect.x + rect.w <= band.x + band.w
                            && rect.y + rect.h <= band.y + band.h,
                        "{screen:?} {rect:?} {band:?}"
                    );
                    for other in &rects[index + 1..] {
                        assert!(!rect.intersects(other), "{screen:?} {rect:?} {other:?}");
                    }
                }
                assert_eq!(layout.view.h, band.w * 216 / 416, "{screen:?}");
                for (rect, label) in [
                    (layout.pause, "Pause"),
                    (layout.pause, "Reprendre"),
                    (layout.restart, "Recommencer"),
                    (layout.next, "Tour suivant"),
                    (layout.speeds[0], "x1"),
                    (layout.speeds[1], "x4"),
                    (layout.speeds[2], "x16"),
                ] {
                    assert!(
                        measure(&font)(label) * scale <= rect.w - 16 * scale,
                        "{screen:?} {label} {}",
                        rect.w
                    );
                }
                for text in brain_text::trial_longest_lines() {
                    assert!(
                        measure(&font)(&text) * scale <= layout.info[0].w,
                        "{screen:?} {text}"
                    );
                }
            }
        }
    }

    #[test]
    fn showing_everything_holds_a_spread_graph_of_sixty_four_blocks() {
        let nodes: Vec<EditorNode> = (0..64)
            .map(|index| EditorNode {
                id: index + 1,
                at: (i32::from(index % 8) * 210, i32::from(index / 8) * 120),
                block: Block::Test {
                    fact: Fact::Danger,
                    compare: Compare::Below,
                    value: 1,
                },
                next: vec![None, None],
            })
            .collect();
        let all = bounding(&nodes, &Wiring::default());
        for screen in SCREENS {
            let scale = ui_scale(screen, false);
            let canvas = brain_layout(screen, scale, 11 * scale, Panels::default()).canvas;
            let camera = Camera::fitting(all, &canvas, scale);
            for node in &nodes {
                let area = area_of(node);
                for corner in [(area.x, area.y), (area.x + area.w, area.y + area.h)] {
                    let (x, y) = camera.to_screen(corner, scale);
                    assert!(
                        x >= canvas.x as f32
                            && x <= (canvas.x + canvas.w) as f32
                            && y >= canvas.y as f32
                            && y <= (canvas.y + canvas.h) as f32,
                        "{screen:?} {x} {y}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_page_fits_every_screen_without_overlap() {
        for screen in SCREENS {
            for panels in panels() {
                let scale = ui_scale(screen, false);
                let layout = brain_layout(screen, scale, 11 * scale, panels);
                let rects = layout.rects();
                for (index, rect) in rects.iter().enumerate() {
                    assert!(
                        inside(rect, screen),
                        "{screen:?} {panels:?} {index} {rect:?}"
                    );
                    for other in &rects[index + 1..] {
                        assert!(!rect.intersects(other), "{screen:?} {rect:?} {other:?}");
                    }
                }
                assert!(inside(&layout.content, screen));
                let wide = if panels.trial { 160 } else { 500 };
                assert!(
                    layout.canvas.w >= wide && layout.canvas.h >= 300,
                    "{screen:?} {panels:?}"
                );
                assert_eq!(layout.duel.is_some(), panels.duel);
                assert_eq!(layout.trial.is_some(), panels.trial);
            }
        }
    }

    #[test]
    fn top_and_tool_labels_fit_their_buttons() {
        let font = Font::load();
        for screen in SCREENS {
            let scale = ui_scale(screen, false);
            let layout = brain_layout(screen, scale, 11 * scale, Panels::default());
            let cells = layout.tabs.into_iter().chain([
                layout.undo,
                layout.redo,
                layout.save,
                layout.trial_buttons[0],
                layout.trial_buttons[1],
                layout.add_test,
                layout.add_adjust,
                layout.fit,
            ]);
            let labels = [
                "Faible",
                "Moyen",
                "Fort",
                "Caractères",
                "Annuler",
                "Rétablir",
                "Enregistrer",
                "Essayer",
                "Duel",
                "Test",
                "Réglage",
                "Tout voir",
            ];
            for (cell, label) in cells.zip(labels) {
                assert!(
                    measure(&font)(label) * scale <= cell.w - 16 * scale,
                    "{screen:?} {label}"
                );
            }
        }
    }

    #[test]
    fn every_block_text_is_whole() {
        let font = Font::load();
        let measure = measure(&font);
        let mut blocks: Vec<Block> = editor().nodes().iter().map(|node| node.block).collect();
        for fact in Fact::all() {
            for compare in [Compare::Below, Compare::AtLeast] {
                for value in [-1000, 0, 1, 5000] {
                    blocks.push(Block::Test {
                        fact,
                        compare,
                        value,
                    });
                }
            }
        }
        for dial in Dial::all() {
            blocks.push(Block::Adjust { dial, percent: 400 });
        }
        for block in blocks {
            let node = EditorNode {
                id: 0,
                at: (0, 0),
                block,
                next: Vec::new(),
            };
            for line in block_text(&node, &measure) {
                assert!(line.whole, "{block:?} {}", line.text);
            }
        }
    }

    #[test]
    fn small_text_keeps_the_native_font_size_when_it_fits() {
        let line = TextLine {
            text: "bot.rs".to_string(),
            center: (0.0, 0.0),
            size: 8.0,
            width: 100.0,
            dim: true,
            whole: true,
        };
        assert_eq!(pixel_size(&line, 1.0, 40.0), FONT_UNITS);
        assert_eq!(pixel_size(&line, 2.0, 40.0), 16.0);
        assert_eq!(pixel_size(&line, 0.5, 80.0), 4.0);
    }

    #[test]
    fn the_camera_converts_both_ways_and_zooms_around_the_pointer() {
        let camera = Camera {
            zoom: 1.0,
            pan: (40.0, 20.0),
        };
        for scale in [1, 2] {
            let graph = (123.0, -45.0);
            let back = camera.to_graph(camera.to_screen(graph, scale), scale);
            assert!((back.0 - graph.0).abs() < 0.01 && (back.1 - graph.1).abs() < 0.01);
            let pointer = (300.0, 200.0);
            let held = camera.to_graph(pointer, scale);
            for factor in [1.1, 0.5, 10.0, 0.01] {
                let zoomed = camera.zoomed(pointer, factor, scale);
                assert!((MIN_ZOOM..=MAX_ZOOM).contains(&zoomed.zoom));
                let now = zoomed.to_graph(pointer, scale);
                assert!((now.0 - held.0).abs() < 0.01 && (now.1 - held.1).abs() < 0.01);
            }
        }
    }

    #[test]
    fn the_first_view_shows_the_whole_graph() {
        for screen in SCREENS {
            let scale = ui_scale(screen, false);
            let canvas = brain_layout(screen, scale, 11 * scale, Panels::default()).canvas;
            for editor in [editor(), grown()] {
                let all = bounding(editor.nodes(), &wiring(editor.nodes()));
                let camera = Camera::fitting(all, &canvas, scale);
                for corner in [(all.x, all.y), (all.x + all.w, all.y + all.h)] {
                    let p = camera.to_screen(corner, scale);
                    assert!(
                        canvas.contains(p),
                        "{screen:?} {all:?} zoom {} {p:?}",
                        camera.zoom
                    );
                }
            }
        }
    }

    fn assert_clean(nodes: &[EditorNode]) {
        for (index, node) in nodes.iter().enumerate() {
            for other in &nodes[index + 1..] {
                let (a, b) = (area_of(node), area_of(other));
                assert!(
                    !a.crossed_by((b.x, b.y), (b.x + b.w, b.y + b.h)),
                    "{} {}",
                    node.id,
                    other.id
                );
            }
        }
        let wiring = wiring(nodes);
        let linked = nodes
            .iter()
            .flat_map(|node| node.next.iter().flatten())
            .count();
        assert_eq!(wiring.links.len(), linked);
        for link in &wiring.links {
            for pair in link.points.windows(2) {
                assert!(pair[0].0 == pair[1].0 || pair[0].1 == pair[1].1, "{link:?}");
                for node in nodes {
                    assert!(
                        !area_of(node).crossed_by(pair[0], pair[1]),
                        "{link:?} crosses {}",
                        node.id
                    );
                }
            }
            let target = nodes.iter().find(|node| node.id == link.to).unwrap();
            let end = *link.points.last().unwrap();
            assert!(area_of(target).contains(end), "{link:?}");
        }
    }

    #[test]
    fn blocks_do_not_overlap_and_links_go_around_them() {
        for level in LEVELS {
            let mut editor = editor();
            editor.set_level(level);
            assert_clean(editor.nodes());
            for link in wiring(editor.nodes()).links {
                assert_eq!(link.editable, !(4..=11).contains(&link.from), "{link:?}");
            }
        }
        assert_clean(grown().nodes());
    }

    #[test]
    fn a_test_has_two_distinct_labelled_outlets() {
        let editor = grown();
        let wiring = wiring(editor.nodes());
        for node in editor.nodes() {
            if shape(node.block) != Shape::Test {
                continue;
            }
            let outlets: Vec<&Outlet> = wiring
                .outlets
                .iter()
                .filter(|outlet| outlet.from == node.id)
                .collect();
            assert_eq!(outlets.len(), 2);
            assert_ne!(outlets[0].at, outlets[1].at);
            assert_eq!(outlets[0].label.unwrap().0, "oui");
            assert_eq!(outlets[1].label.unwrap().0, "non");
        }
    }

    #[test]
    fn an_unlinked_outlet_keeps_a_handle() {
        let mut editor = editor();
        let id = editor.add_test((300, 500)).unwrap();
        let wiring = wiring(editor.nodes());
        let loose: Vec<&Outlet> = wiring
            .outlets
            .iter()
            .filter(|outlet| !outlet.linked)
            .collect();
        assert_eq!(loose.len(), 2);
        for outlet in loose {
            assert_eq!(
                outlet_at(&wiring.outlets, outlet.at, HANDLE_REACH),
                Some((id, outlet.outlet))
            );
        }
    }

    #[test]
    fn pointing_finds_blocks_and_editable_links_only() {
        let editor = grown();
        let nodes = editor.nodes();
        let wiring = wiring(nodes);
        for node in nodes {
            assert_eq!(block_at(nodes, center_of(node)), Some(node.id));
            if shape(node.block) == Shape::Test {
                let area = area_of(node);
                assert!(!covers(node, (area.x + 2.0, area.y + 2.0)));
            }
        }
        assert_eq!(block_at(nodes, (-500.0, -500.0)), None);
        for link in &wiring.links {
            let middle = link
                .points
                .windows(2)
                .max_by(|a, b| length(a[0], a[1]).total_cmp(&length(b[0], b[1])))
                .map(|pair| ((pair[0].0 + pair[1].0) / 2.0, (pair[0].1 + pair[1].1) / 2.0))
                .unwrap();
            match link_at(&wiring.links, middle, 1.0, None) {
                Some((from, outlet)) => assert!(
                    wiring
                        .links
                        .iter()
                        .any(|held| held.from == from && held.outlet == outlet && held.editable)
                ),
                None => assert!(!link.editable, "{link:?}"),
            }
            if let Some((from, _)) = link_at(&wiring.links, middle, 1.0, Some(link.from)) {
                assert_ne!(from, link.from);
            }
        }
    }

    #[test]
    fn the_faulty_block_is_read_from_every_message() {
        for (message, expected) in [
            (
                "Faible : bloc 12 : sortie non reliée",
                (BotLevel::Faible, 12),
            ),
            (
                "Moyen : boucle sans bloc de code au bloc 5",
                (BotLevel::Moyen, 5),
            ),
            (
                "Fort : bloc 7 relié à aucun bloc de code",
                (BotLevel::Fort, 7),
            ),
            (
                "Fort : bloc 9 : la sortie doit mener au bloc de code Plan",
                (BotLevel::Fort, 9),
            ),
            (
                "Faible : bloc 4 : ce fait n'est connu qu'entre Plan et Choose",
                (BotLevel::Faible, 4),
            ),
        ] {
            assert_eq!(faulty_block(message), Some(expected), "{message}");
        }
        assert_eq!(faulty_block("Faible : 70 blocs, 64 au plus"), None);
        assert_eq!(faulty_block("Rien"), None);
    }
}
