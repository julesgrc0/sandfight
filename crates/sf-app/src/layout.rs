#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn scaled(self, factor: i32) -> Rect {
        Rect {
            x: self.x * factor,
            y: self.y * factor,
            w: self.w * factor,
            h: self.h * factor,
        }
    }

    pub fn contains(&self, p: (f32, f32)) -> bool {
        p.0 >= self.x as f32
            && p.0 < (self.x + self.w) as f32
            && p.1 >= self.y as f32
            && p.1 < (self.y + self.h) as f32
    }

    pub fn intersects(&self, other: &Rect) -> bool {
        self.x < other.x + other.w
            && other.x < self.x + self.w
            && self.y < other.y + other.h
            && other.y < self.y + self.h
    }
}

impl Rect {
    pub fn shifted(self, dx: i32, dy: i32) -> Rect {
        Rect {
            x: self.x + dx,
            y: self.y + dy,
            ..self
        }
    }
}

const INSET_LIMIT_PERCENT: i32 = 15;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Insets {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Insets {
    pub fn from_logical(sides: [f32; 4]) -> Insets {
        let [left, top, right, bottom] = sides.map(|side| side.ceil() as i32);
        Insets {
            left,
            top,
            right,
            bottom,
        }
    }

    pub fn clamped(self, screen: (i32, i32)) -> Insets {
        let bounded = |side: i32, length: i32| {
            side.clamp(
                0,
                (length.max(0) as i64 * INSET_LIMIT_PERCENT as i64 / 100) as i32,
            )
        };
        Insets {
            left: bounded(self.left, screen.0),
            top: bounded(self.top, screen.1),
            right: bounded(self.right, screen.0),
            bottom: bounded(self.bottom, screen.1),
        }
    }

    pub fn balanced(self) -> Insets {
        let side = self.left.max(self.right);
        Insets {
            left: side,
            right: side,
            ..self
        }
    }
}

pub fn safe_area(screen: (i32, i32), insets: Insets) -> Rect {
    let insets = insets.clamped(screen);
    Rect {
        x: insets.left,
        y: insets.top,
        w: screen.0 - insets.left - insets.right,
        h: screen.1 - insets.top - insets.bottom,
    }
}

pub const PANEL_WIDTH: i32 = 176;
pub const PAD: i32 = 4;
pub const ROW: i32 = 14;
pub const STATS_SIZE: (i32, i32) = (150, 76);

pub const COARSE_MIN_SIDE: i32 = 340;
pub const SCROLL_STEP: i32 = 2 * ROW;
pub const DRAG_THRESHOLD: f32 = 6.0;
pub const SCROLLBAR_WIDTH: i32 = 6;
pub const SCROLLBAR_HIT: i32 = 14;
pub const SCROLLBAR_MIN_THUMB: i32 = 8;
pub const TOUCH_ROW: i32 = 20;
const TRACK_CLEARANCE: i32 = 10;

pub const FLOATING_TIMER_WIDTH: i32 = 88;
pub const FLOATING_DONE_WIDTH: i32 = 48;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FloatingBar {
    pub group: Rect,
    pub timer: Rect,
    pub done: Rect,
    pub pause: Rect,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PanelView {
    pub scroll: i32,
    pub collapsed: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GestureStep {
    pub scroll_delta: i32,
    pub dragged: bool,
    pub captured: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PanelGesture {
    origin: Option<(f32, f32)>,
    last_y: f32,
    moved: bool,
}

impl PanelGesture {
    pub fn step(
        &mut self,
        pointer: (f32, f32),
        pressed: bool,
        down: bool,
        in_panel: bool,
        scrolls: bool,
    ) -> GestureStep {
        if !scrolls {
            *self = Self::default();
            return GestureStep::default();
        }
        if pressed && in_panel {
            self.origin = Some(pointer);
            self.last_y = pointer.1;
            self.moved = false;
        }
        let mut scroll_delta = 0;
        if let Some(origin) = self.origin
            && down
        {
            let travelled = (pointer.0 - origin.0).hypot(pointer.1 - origin.1);
            if travelled > DRAG_THRESHOLD {
                self.moved = true;
            }
            if self.moved {
                scroll_delta = (self.last_y - pointer.1).round() as i32;
            }
            self.last_y = pointer.1;
        }
        let step = GestureStep {
            scroll_delta,
            dragged: self.origin.is_some() && self.moved,
            captured: self.origin.is_some(),
        };
        if !down {
            *self = Self::default();
        }
        step
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrackStep {
    pub scroll: Option<i32>,
    pub captured: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ScrollbarGrab {
    held: Option<(f32, i32)>,
}

impl ScrollbarGrab {
    pub fn step(
        &mut self,
        layout: &Layout,
        pointer: (f32, f32),
        pressed: bool,
        down: bool,
    ) -> TrackStep {
        let (Some(track), Some(thumb)) = (layout.scroll_track(), layout.scrollbar()) else {
            *self = Self::default();
            return TrackStep::default();
        };
        if pressed && track.contains(pointer) {
            let above = pointer.1 < thumb.y as f32;
            let below = pointer.1 >= (thumb.y + thumb.h) as f32;
            if above || below {
                self.held = None;
                let direction = if above { -1 } else { 1 };
                let target = layout.scroll + direction * layout.scroll_page();
                return TrackStep {
                    scroll: Some(target.clamp(0, layout.max_scroll)),
                    captured: true,
                };
            }
            self.held = Some((pointer.1, layout.scroll));
            return TrackStep {
                scroll: None,
                captured: true,
            };
        }
        let Some((origin, start)) = self.held else {
            return TrackStep::default();
        };
        if !down {
            self.held = None;
            return TrackStep::default();
        }
        let travel = (layout.track.1 - thumb.h).max(1) as f32;
        let moved = ((pointer.1 - origin) * layout.max_scroll as f32 / travel).round() as i32;
        TrackStep {
            scroll: Some((start + moved).clamp(0, layout.max_scroll)),
            captured: true,
        }
    }
}

pub fn fitted_material_label(
    material: sf_sim::Material,
    room: i32,
    width: impl Fn(&str) -> i32,
) -> &'static str {
    use sf_sim::Material;
    let full = material.props().name_fr;
    if width(full) <= room {
        return full;
    }
    match material {
        Material::Gunpowder => "Poudre",
        Material::Obsidian => "Obsid.",
        Material::Leaves => "Feuilles",
        _ => full,
    }
}

pub const SWATCH_INSET: i32 = 2;
pub const SWATCH_MARGIN: i32 = 4;

pub fn material_label_rect(button: &Rect, side: i32) -> Rect {
    let x = button.x + SWATCH_INSET + side + SWATCH_MARGIN;
    Rect {
        x,
        w: (button.x + button.w - x).max(0),
        ..*button
    }
}

pub fn shared_widths<const N: usize>(room: i32, wanted: [i32; N]) -> [i32; N] {
    let filled = |mut widths: [i32; N]| {
        let before: i32 = widths.iter().take(N - 1).sum();
        widths[N - 1] = room - before;
        widths
    };
    let equal = filled([room / N as i32; N]);
    let total: i32 = wanted.iter().sum();
    let fits = wanted.iter().zip(equal).all(|(&want, width)| want <= width);
    if fits || total > room {
        return equal;
    }
    let spare = (room - total) / N as i32;
    filled(wanted.map(|want| want + spare))
}

pub fn wheel_scroll(wheel: f32, scale: i32) -> i32 {
    (-wheel * (SCROLL_STEP * scale) as f32).round() as i32
}

pub fn ui_scale(screen: (i32, i32), coarse: bool) -> i32 {
    let large = screen.0 >= 960 && screen.1 >= 600;
    let touch = coarse && screen.0.min(screen.1) >= COARSE_MIN_SIDE;
    if large || touch { 2 } else { 1 }
}

pub const CANVAS_PIXEL_RATIO: f32 = 1.0;

pub fn touch_ui_scale(screen_px: (i32, i32), device_pixel_ratio: f32, touch: bool) -> i32 {
    if !touch {
        return ui_scale(screen_px, false);
    }
    let ratio = if device_pixel_ratio.is_finite() && device_pixel_ratio >= 1.0 {
        device_pixel_ratio
    } else {
        1.0
    };
    let css = (
        (screen_px.0 as f32 / ratio) as i32,
        (screen_px.1 as f32 / ratio) as i32,
    );
    (ui_scale(css, true) as f32 * ratio).ceil() as i32
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub scale: i32,
    pub panel: Rect,
    pub viewport: Rect,
    pub materials: Vec<Rect>,
    pub tools: [Rect; 3],
    pub brush_slider: Rect,
    pub explosion_slider: Rect,
    pub scenes: [Rect; 4],
    pub sizes: [Rect; 4],
    pub controls: [Rect; 3],
    pub stats: Rect,
    pub content: i32,
    pub scroll: i32,
    pub max_scroll: i32,
    pub collapsed: bool,
    pub fold: Option<Rect>,
    pub floating: Option<FloatingBar>,
    pub back: Rect,
    pub header: i32,
    pub row: i32,
    pub track: (i32, i32),
}

impl Layout {
    pub fn build_pause(&self) -> Option<Rect> {
        self.fold?;
        Some(self.floating.map_or(self.tools[2], |bar| bar.pause))
    }

    pub fn over_floating(&self, p: (f32, f32)) -> bool {
        self.floating.is_some_and(|bar| bar.group.contains(p))
    }

    pub fn content_bottom(&self) -> i32 {
        self.content
    }

    pub fn scrollbar(&self) -> Option<Rect> {
        if self.max_scroll <= 0 || self.collapsed {
            return None;
        }
        let (top, track) = self.track;
        let thumb = (track * track / (track + self.max_scroll))
            .max(SCROLLBAR_MIN_THUMB * self.scale)
            .min(track);
        Some(Rect {
            x: self.panel.w - (SCROLLBAR_HIT + SCROLLBAR_WIDTH) * self.scale / 2,
            y: top + self.scroll * (track - thumb) / self.max_scroll,
            w: SCROLLBAR_WIDTH * self.scale,
            h: thumb,
        })
    }

    pub fn scroll_track(&self) -> Option<Rect> {
        (self.max_scroll > 0 && !self.collapsed).then(|| Rect {
            x: self.panel.w - SCROLLBAR_HIT * self.scale,
            y: self.track.0,
            w: SCROLLBAR_HIT * self.scale,
            h: self.track.1,
        })
    }

    pub fn scroll_page(&self) -> i32 {
        (self.track.1 - self.row * self.scale).max(1)
    }

    pub fn has_back(&self) -> bool {
        self.back.w > 0
    }

    pub fn header_band(&self) -> Rect {
        Rect {
            x: 0,
            y: 0,
            w: self.panel.w,
            h: self.header,
        }
    }

    fn placed(mut self, screen: (i32, i32), area: Rect) -> Self {
        let (dx, dy) = (area.x, area.y);
        let mut rects: Vec<&mut Rect> = self.materials.iter_mut().collect();
        rects.extend(self.tools.iter_mut());
        rects.push(&mut self.brush_slider);
        rects.push(&mut self.explosion_slider);
        rects.extend(self.scenes.iter_mut());
        rects.extend(self.sizes.iter_mut());
        rects.extend(self.controls.iter_mut());
        rects.push(&mut self.stats);
        rects.extend(self.fold.iter_mut());
        if self.back.w > 0 {
            rects.push(&mut self.back);
            self.header += dy;
        }
        if let Some(bar) = self.floating.as_mut() {
            rects.extend([
                &mut bar.group,
                &mut bar.timer,
                &mut bar.done,
                &mut bar.pause,
            ]);
        }
        for rect in rects {
            *rect = rect.shifted(dx, dy);
        }
        if !self.collapsed {
            self.panel.w += dx;
        }
        self.panel.h = screen.1.max(1);
        self.viewport = Rect {
            x: self.panel.w,
            y: 0,
            w: (screen.0 - self.panel.w).max(1),
            h: screen.1.max(1),
        };
        let right = area.x + area.w;
        if area.w < screen.0 {
            self.stats.x = self.stats.x.min(right - self.stats.w).max(area.x);
        }
        self.track = (area.y, area.h.max(1));
        self
    }

    fn with_view(mut self, screen: (i32, i32), coarse: bool, view: PanelView) -> Self {
        let scale = self.scale;
        self.max_scroll = if coarse {
            (self.content - screen.1 + PAD * scale).max(0)
        } else {
            0
        };
        self.scroll = view.scroll.clamp(0, self.max_scroll);
        self.collapsed = coarse && view.collapsed;
        let shift = self.scroll;
        let row = self.row * scale;
        let mut rects: Vec<&mut Rect> = self.materials.iter_mut().collect();
        rects.extend(self.tools.iter_mut());
        rects.push(&mut self.brush_slider);
        rects.push(&mut self.explosion_slider);
        rects.extend(self.scenes.iter_mut());
        rects.extend(self.sizes.iter_mut());
        rects.extend(self.controls.iter_mut());
        for rect in rects {
            rect.y -= shift;
        }
        if self.collapsed {
            self.panel.w = 0;
        }
        self.viewport.x = self.panel.w;
        self.viewport.w = (screen.0 - self.panel.w).max(1);
        self.stats.x = (screen.0 - STATS_SIZE.0 * scale - PAD * scale).max(self.panel.w);
        self.fold = coarse.then_some(Rect {
            x: self.panel.w,
            y: PAD * scale,
            w: row,
            h: row,
        });
        if self.has_back() && self.collapsed {
            let fold_edge = self.fold.map_or(0, |fold| fold.x + fold.w);
            self.back = Rect {
                x: fold_edge + PAD * scale,
                y: PAD * scale,
                w: row,
                h: row,
            };
        }
        self.floating = self.collapsed.then(|| {
            let gap = PAD * scale;
            let done_w = FLOATING_DONE_WIDTH * scale;
            let timer_w = FLOATING_TIMER_WIDTH * scale;
            let y = PAD * scale;
            let h = row;
            let done_x = screen.0 - gap - done_w;
            let timer_x = done_x - gap - timer_w;
            let pause_x = timer_x - gap - h;
            FloatingBar {
                group: Rect {
                    x: pause_x,
                    y,
                    w: screen.0 - gap - pause_x,
                    h,
                },
                pause: Rect {
                    x: pause_x,
                    y,
                    w: h,
                    h,
                },
                timer: Rect {
                    x: timer_x,
                    y,
                    w: timer_w,
                    h,
                },
                done: Rect {
                    x: done_x,
                    y,
                    w: done_w,
                    h,
                },
            }
        });
        self
    }

    pub fn widgets(&self) -> Vec<Rect> {
        let mut all = self.materials.clone();
        all.extend_from_slice(&self.tools);
        all.push(self.brush_slider);
        all.push(self.explosion_slider);
        all.extend_from_slice(&self.scenes);
        all.extend_from_slice(&self.sizes);
        all.extend_from_slice(&self.controls);
        all
    }

    pub fn over_ui(&self, p: (f32, f32), stats_visible: bool) -> bool {
        self.panel.contains(p)
            || self.fold.is_some_and(|fold| fold.contains(p))
            || (self.has_back() && self.back.contains(p))
            || (stats_visible && self.stats.contains(p))
    }
}

struct Cursor {
    scale: i32,
    y: i32,
    height: i32,
    clearance: i32,
}

impl Cursor {
    fn s(&self, n: i32) -> i32 {
        n * self.scale
    }

    fn cell(&self, columns: i32, column: i32, row: i32) -> Rect {
        let inner = self.s(PANEL_WIDTH - 2 * PAD - self.clearance);
        let column_width = (inner - (columns - 1) * self.s(PAD)) / columns;
        Rect {
            x: self.s(PAD) + column * (column_width + self.s(PAD)),
            y: self.y + row * (self.s(self.height) + self.s(PAD)),
            w: column_width,
            h: self.s(self.height),
        }
    }

    fn row<const N: usize>(&mut self, columns: i32) -> [Rect; N] {
        let cells =
            std::array::from_fn(|i| self.cell(columns, i as i32 % columns, i as i32 / columns));
        let rows = (N as i32 + columns - 1) / columns;
        self.y += rows * (self.s(self.height) + self.s(PAD));
        cells
    }

    fn gap(&mut self) {
        self.y += self.s(PAD);
    }
}

pub fn layout(screen: (i32, i32), material_count: usize, coarse: bool, view: PanelView) -> Layout {
    build_layout(
        screen,
        Insets::default(),
        material_count,
        coarse,
        view,
        false,
    )
}

pub fn sandbox_layout(
    screen: (i32, i32),
    material_count: usize,
    coarse: bool,
    view: PanelView,
) -> Layout {
    build_layout(
        screen,
        Insets::default(),
        material_count,
        coarse,
        view,
        true,
    )
}

pub fn inset_layout(
    screen: (i32, i32),
    insets: Insets,
    material_count: usize,
    coarse: bool,
    view: PanelView,
    with_back: bool,
) -> Layout {
    build_layout(screen, insets, material_count, coarse, view, with_back)
}

fn build_layout(
    screen: (i32, i32),
    insets: Insets,
    material_count: usize,
    coarse: bool,
    view: PanelView,
    with_back: bool,
) -> Layout {
    let area = safe_area(screen, insets);
    let size = (area.w, area.h);
    let wanted = ui_scale(screen, coarse);
    let layout = layout_at(size, material_count, wanted, coarse, with_back);
    let shrinks = wanted > 1 && !coarse && layout.content_bottom() > size.1;
    let chosen = if shrinks {
        layout_at(size, material_count, 1, coarse, with_back)
    } else {
        layout
    };
    chosen.with_view(size, coarse, view).placed(screen, area)
}

fn layout_at(
    screen: (i32, i32),
    material_count: usize,
    scale: i32,
    coarse: bool,
    with_back: bool,
) -> Layout {
    let row = if coarse { TOUCH_ROW } else { ROW };
    let mut cursor = Cursor {
        scale,
        y: PAD * scale,
        height: row,
        clearance: if coarse { TRACK_CLEARANCE } else { 0 },
    };
    let panel = Rect {
        x: 0,
        y: 0,
        w: PANEL_WIDTH * scale,
        h: screen.1.max(1),
    };
    let viewport = Rect {
        x: panel.w,
        y: 0,
        w: (screen.0 - panel.w).max(1),
        h: screen.1.max(1),
    };
    let (back, header) = if with_back {
        let [back] = cursor.row::<1>(1);
        (back, cursor.y)
    } else {
        (Rect::default(), 0)
    };
    let material_rows = material_count.div_ceil(2) as i32;
    let materials = (0..material_count as i32)
        .map(|i| cursor.cell(2, i % 2, i / 2))
        .collect();
    cursor.y += material_rows * (cursor.s(row) + cursor.s(PAD));
    cursor.gap();
    let tools = cursor.row::<3>(3);
    let [brush_slider] = cursor.row::<1>(1);
    let [explosion_slider] = cursor.row::<1>(1);
    cursor.gap();
    let scenes = cursor.row::<4>(2);
    let sizes = cursor.row::<4>(2);
    cursor.gap();
    let controls = cursor.row::<3>(3);
    let content = controls.iter().map(|r| r.y + r.h).max().unwrap_or(0);
    let stats = Rect {
        x: (screen.0 - STATS_SIZE.0 * scale - PAD * scale).max(panel.w),
        y: PAD * scale,
        w: STATS_SIZE.0 * scale,
        h: STATS_SIZE.1 * scale,
    };
    Layout {
        scale,
        panel,
        viewport,
        materials,
        tools,
        brush_slider,
        explosion_slider,
        scenes,
        sizes,
        controls,
        stats,
        content,
        scroll: 0,
        max_scroll: 0,
        collapsed: false,
        fold: None,
        floating: None,
        track: (0, screen.1.max(1)),
        back,
        header,
        row,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_scale_doubles_from_960_by_600() {
        assert_eq!(ui_scale((959, 600), false), 1);
        assert_eq!(ui_scale((960, 599), false), 1);
        assert_eq!(ui_scale((960, 600), false), 2);
        assert_eq!(ui_scale((2560, 1440), false), 2);
    }

    const PHONE_SCREENS: [(i32, i32); 3] = [(844, 390), (740, 360), (667, 375)];
    const DESKTOP_SCREENS: [(i32, i32); 3] = [(640, 360), (800, 600), (1280, 720)];

    fn sandbox_cases() -> Vec<((i32, i32), bool)> {
        PHONE_SCREENS
            .into_iter()
            .map(|screen| (screen, true))
            .chain(DESKTOP_SCREENS.into_iter().map(|screen| (screen, false)))
            .collect()
    }

    #[test]
    fn sandbox_back_button_is_on_screen_and_clear() {
        for (screen, coarse) in sandbox_cases() {
            for collapsed in [false, true] {
                if collapsed && !coarse {
                    continue;
                }
                let l = sandbox_layout(screen, 13, coarse, view(0, collapsed));
                assert!(l.has_back(), "{screen:?}");
                let back = l.back;
                assert!(back.x >= 0 && back.y >= 0, "{screen:?} {back:?}");
                assert!(back.x + back.w <= screen.0, "{screen:?} {back:?}");
                assert!(back.y + back.h <= screen.1, "{screen:?} {back:?}");
                assert!(back.h >= 20 * l.scale || !coarse, "{screen:?} {back:?}");
                for widget in l.widgets() {
                    assert!(!back.intersects(&widget), "{screen:?} {back:?} {widget:?}");
                }
                if let Some(fold) = l.fold {
                    assert!(!back.intersects(&fold), "{screen:?} {back:?} {fold:?}");
                }
                assert!(!back.intersects(&l.stats), "{screen:?} {back:?}");
                assert!(l.over_ui((back.x as f32 + 1.0, back.y as f32 + 1.0), false));
            }
        }
    }

    #[test]
    fn build_layout_has_no_back_button() {
        let l = layout((844, 390), 13, true, PanelView::default());
        assert!(!l.has_back());
        assert_eq!(l.header, 0);
    }

    #[test]
    fn touch_panel_targets_are_at_least_twenty_units() {
        for screen in PHONE_SCREENS {
            let l = sandbox_layout(screen, 13, true, PanelView::default());
            let mut targets = l.widgets();
            targets.push(l.back);
            targets.extend(l.fold);
            for target in targets {
                assert!(target.h >= 20 * l.scale, "{screen:?} {target:?}");
            }
        }
    }

    #[test]
    fn panel_scrollbar_hit_area_is_fourteen_units() {
        for screen in PHONE_SCREENS {
            let l = layout(screen, 13, true, PanelView::default());
            let track = l.scroll_track().unwrap();
            assert_eq!(track.w, 14 * l.scale);
            assert_eq!(track.x + track.w, l.panel.w);
            let thumb = l.scrollbar().unwrap();
            assert_eq!(thumb.w, 6 * l.scale);
            assert!(thumb.x >= track.x && thumb.x + thumb.w <= track.x + track.w);
            for widget in l.widgets() {
                assert!(!track.intersects(&widget), "{screen:?} {widget:?}");
            }
        }
    }

    #[test]
    fn track_tap_pages_toward_the_tap() {
        let top = layout((844, 390), 13, true, PanelView::default());
        let track = top.scroll_track().unwrap();
        let below = (track.x as f32 + 3.0, 380.0);
        let mut grab = ScrollbarGrab::default();
        let step = grab.step(&top, below, true, true);
        assert!(step.captured);
        assert_eq!(step.scroll, Some(top.scroll_page().min(top.max_scroll)));
        let bottom = layout((844, 390), 13, true, view(top.max_scroll, false));
        let above = (track.x as f32 + 3.0, 2.0);
        let step = grab.step(&bottom, above, true, true);
        assert_eq!(
            step.scroll,
            Some((bottom.max_scroll - bottom.scroll_page()).max(0))
        );
    }

    #[test]
    fn thumb_drag_follows_the_pointer() {
        let top = layout((844, 390), 13, true, PanelView::default());
        let track = top.scroll_track().unwrap();
        let thumb = top.scrollbar().unwrap();
        let x = track.x as f32 + 3.0;
        let mut grab = ScrollbarGrab::default();
        let press = grab.step(&top, (x, thumb.y as f32 + 2.0), true, true);
        assert_eq!(
            press,
            TrackStep {
                scroll: None,
                captured: true
            }
        );
        let travel = (top.panel.h - thumb.h) as f32;
        let drag = grab.step(&top, (x, thumb.y as f32 + 2.0 + travel), false, true);
        assert_eq!(drag.scroll, Some(top.max_scroll));
        let release = grab.step(&top, (x, 100.0), false, false);
        assert_eq!(release, TrackStep::default());
    }

    #[test]
    fn touch_screens_scale_up_from_340_pixels() {
        assert_eq!(ui_scale((844, 390), true), 2);
        assert_eq!(ui_scale((740, 360), true), 2);
        assert_eq!(ui_scale((667, 375), true), 2);
        assert_eq!(ui_scale((640, 339), true), 1);
        assert_eq!(ui_scale((844, 390), false), 1);
    }

    #[test]
    fn touch_screens_get_finger_sized_buttons() {
        for (screen, ratio) in [
            ((390, 844), 1.0),
            ((844, 390), 1.0),
            ((1170, 2532), 3.0),
            ((2532, 1170), 3.0),
            ((780, 1688), 2.0),
        ] {
            let scale = touch_ui_scale(screen, ratio, true);
            let metrics = crate::menu_plan::MenuMetrics {
                scale,
                coarse: true,
            };
            let button_css = metrics.button() * scale;
            assert!(button_css as f32 / ratio >= 44.0, "{screen:?} {ratio}");
            let gap_css = metrics.gap() * scale;
            assert!(gap_css as f32 / ratio >= 8.0, "{screen:?} {ratio}");
        }
        assert_eq!(touch_ui_scale((640, 339), 1.0, true), 1);
    }

    #[test]
    fn desktop_scale_is_unchanged() {
        for screen in [
            (1280, 720),
            (800, 600),
            (959, 600),
            (2560, 1440),
            (844, 390),
        ] {
            assert_eq!(touch_ui_scale(screen, 1.0, false), ui_scale(screen, false));
        }
        assert_eq!(touch_ui_scale((1280, 720), 1.0, false), 2);
    }

    fn view(scroll: i32, collapsed: bool) -> PanelView {
        PanelView { scroll, collapsed }
    }

    #[test]
    fn phone_screens_keep_scale_two_and_scroll() {
        for screen in [(844, 390), (740, 360), (667, 375)] {
            let l = layout(screen, 13, true, PanelView::default());
            assert_eq!(l.scale, 2, "{screen:?}");
            assert!(l.content_bottom() > screen.1, "{screen:?}");
            assert_eq!(
                l.max_scroll,
                l.content_bottom() - screen.1 + PAD * 2,
                "{screen:?}"
            );
            assert!(l.viewport.w >= screen.0 * 2 / 5, "{screen:?}");
        }
    }

    #[test]
    fn small_phone_screen_scrolls_at_scale_one() {
        let l = layout((568, 320), 13, true, PanelView::default());
        assert_eq!(l.scale, 1);
        assert!(l.max_scroll > 0);
    }

    #[test]
    fn scrolled_widgets_stay_in_panel_and_reach_the_bottom() {
        for screen in [(844, 390), (740, 360), (667, 375), (568, 320)] {
            let top = layout(screen, 13, true, PanelView::default());
            let l = layout(screen, 13, true, view(top.max_scroll, false));
            assert_eq!(l.scroll, top.max_scroll);
            let widgets = l.widgets();
            for (i, a) in widgets.iter().enumerate() {
                assert!(a.x >= 0 && a.x + a.w <= l.panel.w, "{screen:?}");
                for b in &widgets[i + 1..] {
                    assert!(!a.intersects(b), "{a:?} {b:?}");
                }
            }
            let last = widgets.iter().map(|r| r.y + r.h).max().unwrap();
            assert!(last <= screen.1, "{screen:?}");
            let first = widgets.iter().map(|r| r.y).min().unwrap();
            assert!(first < top.materials[0].y || top.max_scroll == 0);
        }
    }

    #[test]
    fn scroll_is_clamped_between_zero_and_the_overflow() {
        let max = layout((844, 390), 13, true, PanelView::default()).max_scroll;
        assert!(max > 0);
        assert_eq!(layout((844, 390), 13, true, view(-50, false)).scroll, 0);
        assert_eq!(
            layout((844, 390), 13, true, view(max + 99, false)).scroll,
            max
        );
        assert_eq!(layout((844, 390), 13, true, view(10, false)).scroll, 10);
        let shifted = layout((844, 390), 13, true, view(10, false));
        let origin = layout((844, 390), 13, true, PanelView::default());
        assert_eq!(shifted.materials[0].y, origin.materials[0].y - 10);
        assert_eq!(shifted.content_bottom(), origin.content_bottom());
    }

    #[test]
    fn desktop_falls_back_to_scale_one_without_scrolling() {
        let l = layout((1100, 700), 40, false, view(40, true));
        assert_eq!(l.scale, 1);
        assert_eq!(l.max_scroll, 0);
        assert_eq!(l.scroll, 0);
        assert!(!l.collapsed);
        assert!(l.fold.is_none());
        assert!(l.scrollbar().is_none());
        assert!(l.content_bottom() <= 700);
    }

    #[test]
    fn collapsed_panel_gives_the_whole_screen_to_the_viewport() {
        for screen in [(844, 390), (667, 375)] {
            let l = layout(screen, 13, true, view(0, true));
            assert!(l.collapsed);
            assert_eq!(l.panel.w, 0);
            assert_eq!(l.viewport.x, 0);
            assert_eq!(l.viewport.w, screen.0);
            assert_eq!(l.viewport.h, screen.1);
            assert!(!l.over_ui((10.0, 100.0), false));
            let fold = l.fold.unwrap();
            assert_eq!(fold.x, 0);
            assert!(l.over_ui((fold.x as f32 + 1.0, fold.y as f32 + 1.0), false));
            assert!(l.scrollbar().is_none());
        }
    }

    #[test]
    fn floating_bar_sits_top_right_inside_the_screen_clear_of_the_fold() {
        for screen in [(844, 390), (740, 360), (667, 375)] {
            let l = layout(screen, 13, true, view(0, true));
            let bar = l.floating.unwrap();
            let fold = l.fold.unwrap();
            assert!(bar.group.x >= 0 && bar.group.x + bar.group.w <= screen.0);
            assert!(bar.group.y >= 0 && bar.group.y + bar.group.h <= screen.1);
            assert!(!bar.group.intersects(&fold), "{screen:?}");
            assert!(!bar.timer.intersects(&bar.done));
            assert_eq!(bar.done.x + bar.done.w, screen.0 - PAD * l.scale);
            assert!(l.over_floating((bar.done.x as f32 + 1.0, bar.done.y as f32 + 1.0)));
            assert!(!l.over_floating((fold.x as f32 + 1.0, fold.y as f32 + 1.0)));
        }
        let open = layout((844, 390), 13, true, PanelView::default());
        assert!(open.floating.is_none());
    }

    const PHONES: [(i32, i32); 5] = [(568, 320), (667, 375), (844, 390), (932, 430), (1280, 720)];

    #[test]
    fn the_build_screen_offers_a_pause_button_on_touch_screens() {
        for screen in PHONES {
            let l = layout(screen, 10, true, PanelView::default());
            let pause = l.build_pause().expect("pause");
            assert!(pause.x >= 0 && pause.x + pause.w <= l.panel.w, "{screen:?}");
            assert!(pause.y >= 0 && pause.y + pause.h <= screen.1, "{screen:?}");
            assert_eq!((pause.w, pause.h), (l.tools[0].w, l.tools[0].h));
            assert_eq!(pause.y, l.tools[0].y);
            let others = l.materials.iter().chain([
                &l.tools[0],
                &l.tools[1],
                &l.brush_slider,
                &l.controls[0],
            ]);
            for other in others {
                assert!(!pause.intersects(other), "{screen:?} {other:?}");
            }
            assert!(l.over_ui((pause.x as f32 + 1.0, pause.y as f32 + 1.0), false));
        }
        assert_eq!(
            layout((1280, 720), 10, false, PanelView::default()).build_pause(),
            None
        );
    }

    #[test]
    fn a_folded_build_panel_keeps_the_pause_button() {
        for screen in PHONES {
            let l = layout(screen, 10, true, view(0, true));
            let bar = l.floating.unwrap();
            let fold = l.fold.unwrap();
            let pause = l.build_pause().expect("pause");
            assert_eq!(pause, bar.pause);
            assert_eq!((pause.w, pause.h), (bar.done.h, bar.done.h));
            assert!(pause.x >= 0 && pause.x + pause.w <= screen.0, "{screen:?}");
            assert!(pause.y >= 0 && pause.y + pause.h <= screen.1, "{screen:?}");
            for other in [bar.timer, bar.done, fold] {
                assert!(!pause.intersects(&other), "{screen:?} {other:?}");
            }
            assert!(l.over_floating((pause.x as f32 + 1.0, pause.y as f32 + 1.0)));
        }
    }

    #[test]
    fn floating_bar_texts_fit_their_slots() {
        use sf_assets::Font;
        let font = Font::load();
        let l = layout((844, 390), 13, true, view(0, true));
        let bar = l.floating.unwrap();
        let width = |text: &str| font.measure(text).0 as i32 * l.scale;
        assert!(width("Joueur 4 : 120 s") + PAD * l.scale <= bar.timer.w);
        assert!(width("Terminé") <= bar.done.w - 4);
    }

    #[test]
    fn fold_button_follows_the_panel_edge() {
        let l = layout((844, 390), 13, true, PanelView::default());
        let fold = l.fold.unwrap();
        assert_eq!(fold.x, l.panel.w);
        assert!(l.over_ui((fold.x as f32 + 1.0, fold.y as f32 + 1.0), false));
    }

    #[test]
    fn scrollbar_thumb_tracks_the_scroll_offset() {
        let top = layout((844, 390), 13, true, PanelView::default());
        let bottom = layout((844, 390), 13, true, view(top.max_scroll, false));
        let a = top.scrollbar().unwrap();
        let b = bottom.scrollbar().unwrap();
        assert_eq!(a.y, 0);
        assert_eq!(b.y + b.h, 390);
        assert_eq!(a.h, b.h);
        assert!(a.x + a.w <= top.panel.w);
    }

    #[test]
    fn absurd_insets_are_bounded_or_dropped() {
        let wild = Insets::from_logical([f32::NAN, -12.0, 1e9, 20.2]);
        assert_eq!(
            wild.clamped((844, 390)),
            Insets {
                left: 0,
                top: 0,
                right: 126,
                bottom: 21,
            }
        );
        let huge = Insets::from_logical([900.0, f32::INFINITY, f32::NEG_INFINITY, 400.0]);
        assert_eq!(
            huge.clamped((568, 320)),
            Insets {
                left: 85,
                top: 48,
                right: 0,
                bottom: 48,
            }
        );
        assert_eq!(wild.clamped((0, 0)), Insets::default());
        assert_eq!(wild.clamped((-5, -5)), Insets::default());
    }

    #[test]
    fn the_safe_area_is_what_the_insets_leave() {
        let notch = Insets {
            left: 59,
            top: 0,
            right: 0,
            bottom: 21,
        };
        assert_eq!(
            safe_area((844, 390), notch),
            Rect {
                x: 59,
                y: 0,
                w: 785,
                h: 369,
            }
        );
        assert_eq!(notch.balanced().right, 59);
        assert_eq!(
            safe_area((844, 390), Insets::default()),
            Rect {
                x: 0,
                y: 0,
                w: 844,
                h: 390,
            }
        );
    }

    #[test]
    fn wheel_scrolls_content_upward_for_negative_notches() {
        assert_eq!(wheel_scroll(-1.0, 2), SCROLL_STEP * 2);
        assert_eq!(wheel_scroll(1.0, 2), -SCROLL_STEP * 2);
        assert_eq!(wheel_scroll(0.0, 2), 0);
    }

    #[test]
    fn dragging_scrolls_and_blocks_buttons() {
        let mut gesture = PanelGesture::default();
        let press = gesture.step((50.0, 200.0), true, true, true, true);
        assert!(press.captured && !press.dragged);
        assert_eq!(press.scroll_delta, 0);
        let small = gesture.step((50.0, 197.0), false, true, true, true);
        assert!(!small.dragged);
        assert_eq!(small.scroll_delta, 0);
        let drag = gesture.step((50.0, 180.0), false, true, true, true);
        assert!(drag.dragged);
        assert_eq!(drag.scroll_delta, 17);
        let more = gesture.step((50.0, 190.0), false, true, true, true);
        assert_eq!(more.scroll_delta, -10);
        let release = gesture.step((50.0, 190.0), false, false, true, true);
        assert!(release.dragged && release.captured);
        let idle = gesture.step((50.0, 190.0), false, false, true, true);
        assert_eq!(idle, GestureStep::default());
    }

    #[test]
    fn tap_without_movement_is_not_a_drag() {
        let mut gesture = PanelGesture::default();
        gesture.step((50.0, 200.0), true, true, true, true);
        let release = gesture.step((52.0, 201.0), false, false, true, true);
        assert!(!release.dragged);
        assert_eq!(release.scroll_delta, 0);
    }

    #[test]
    fn press_outside_the_panel_or_without_overflow_is_ignored() {
        let mut gesture = PanelGesture::default();
        let outside = gesture.step((500.0, 200.0), true, true, false, true);
        assert_eq!(outside, GestureStep::default());
        let moved = gesture.step((500.0, 100.0), false, true, false, true);
        assert_eq!(moved, GestureStep::default());
        let fixed = gesture.step((50.0, 200.0), true, true, true, false);
        assert_eq!(fixed, GestureStep::default());
        let fixed_move = gesture.step((50.0, 100.0), false, true, true, false);
        assert_eq!(fixed_move, GestureStep::default());
    }

    #[test]
    fn layout_fits_small_and_large_windows() {
        for screen in [(800, 600), (1920, 1080)] {
            let l = layout(screen, 13, false, PanelView::default());
            let widgets = l.widgets();
            assert_eq!(widgets.len(), 13 + 3 + 2 + 4 + 4 + 3);
            for (i, a) in widgets.iter().enumerate() {
                assert!(a.x >= l.panel.x && a.x + a.w <= l.panel.x + l.panel.w);
                assert!(a.y >= 0 && a.y + a.h <= l.panel.h);
                for b in &widgets[i + 1..] {
                    assert!(!a.intersects(b), "{a:?} {b:?}");
                }
            }
            let last = l.controls.iter().map(|r| r.y + r.h).max().unwrap();
            assert!(last <= screen.1);
            assert_eq!(l.viewport.x, l.panel.x + l.panel.w);
        }
    }

    #[test]
    fn sandbox_labels_fit_on_phones() {
        use sf_assets::Font;
        use sf_sim::Material;

        let font = Font::load();
        let count = Material::paintable().count();
        for screen in PHONE_SCREENS.into_iter().chain([(844, 390), (932, 430)]) {
            for l in [
                sandbox_layout(screen, count, true, PanelView::default()),
                layout(screen, count, true, PanelView::default()),
            ] {
                let scale = l.scale;
                let width = |text: &str| font.measure(text).0 as i32 * scale;
                let side = l.row * scale - 4;
                for (rect, material) in l.materials.iter().zip(Material::paintable()) {
                    let label = material_label_rect(rect, side);
                    assert_eq!(label.x + label.w, rect.x + rect.w, "{screen:?}");
                    let room = label.w - 2;
                    let name = fitted_material_label(material, room, width);
                    assert!(width(name) <= room, "{screen:?} {name} {}", width(name));
                }
            }
        }
        let wide = |text: &str| text.len() as i32 * 6;
        assert_eq!(
            fitted_material_label(Material::Gunpowder, 1000, wide),
            Material::Gunpowder.props().name_fr
        );
    }

    #[test]
    fn labels_fit_their_buttons() {
        use crate::sandbox::{SandboxSize, Scene};
        use sf_assets::Font;
        use sf_sim::Material;

        let font = Font::load();
        let width = |text: &str, scale: i32| font.measure(text).0 as i32 * scale;
        let count = Material::paintable().count();
        for (screen, coarse) in [((800, 600), false), ((1280, 720), false)] {
            let l = layout(screen, count, coarse, PanelView::default());
            let scale = l.scale;
            let side = l.row * scale - 4;
            for (rect, material) in l.materials.iter().zip(Material::paintable()) {
                let needed =
                    SWATCH_INSET + side + SWATCH_MARGIN + width(material.props().name_fr, scale);
                assert!(
                    needed <= rect.w - 2,
                    "{} {needed} {}",
                    material.props().name_fr,
                    rect.w
                );
            }
            for (rect, scene) in l.scenes.iter().zip(Scene::ALL) {
                let needed = width(scene.label(), scale);
                assert!(
                    needed <= rect.w - 4,
                    "{} {needed} {}",
                    scene.label(),
                    rect.w
                );
            }
            for (rect, size) in l.sizes.iter().zip(SandboxSize::ALL) {
                let needed = width(size.label(), scale);
                assert!(needed <= rect.w - 4, "{} {needed} {}", size.label(), rect.w);
            }
        }
    }

    #[test]
    fn tiny_screen_does_not_panic() {
        for screen in [(0, 0), (1, 1), (-5, -5)] {
            let l = layout(screen, 13, false, PanelView::default());
            assert!(l.viewport.w >= 1);
            assert!(l.viewport.h >= 1);
        }
    }

    #[test]
    fn over_ui_respects_stats_visibility() {
        let l = layout((1280, 720), 13, false, PanelView::default());
        let in_stats = (l.stats.x as f32 + 1.0, l.stats.y as f32 + 1.0);
        assert!(l.over_ui(in_stats, true));
        assert!(!l.over_ui(in_stats, false));
        assert!(l.over_ui((1.0, 1.0), false));
        assert!(!l.over_ui((l.viewport.x as f32 + 1.0, 400.0), true));
    }
}
