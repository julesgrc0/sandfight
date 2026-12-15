#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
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

pub const PANEL_WIDTH: i32 = 176;
pub const PAD: i32 = 4;
pub const ROW: i32 = 14;
pub const STATS_SIZE: (i32, i32) = (150, 76);

pub const COARSE_MIN_SIDE: i32 = 340;
pub const SCROLL_STEP: i32 = 2 * ROW;
pub const DRAG_THRESHOLD: f32 = 6.0;
pub const SCROLLBAR_WIDTH: i32 = 2;
pub const SCROLLBAR_MIN_THUMB: i32 = 8;

pub const FLOATING_TIMER_WIDTH: i32 = 88;
pub const FLOATING_DONE_WIDTH: i32 = 48;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FloatingBar {
    pub group: Rect,
    pub timer: Rect,
    pub done: Rect,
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

pub fn wheel_scroll(wheel: f32, scale: i32) -> i32 {
    (-wheel * (SCROLL_STEP * scale) as f32).round() as i32
}

pub fn ui_scale(screen: (i32, i32), coarse: bool) -> i32 {
    let large = screen.0 >= 1100 && screen.1 >= 700;
    let touch = coarse && screen.0.min(screen.1) >= COARSE_MIN_SIDE;
    if large || touch { 2 } else { 1 }
}

#[derive(Clone, Debug)]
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
}

impl Layout {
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
        let track = self.panel.h;
        let thumb = (track * track / (track + self.max_scroll))
            .max(SCROLLBAR_MIN_THUMB * self.scale)
            .min(track);
        Some(Rect {
            x: self.panel.w - 4 * self.scale,
            y: self.scroll * (track - thumb) / self.max_scroll,
            w: SCROLLBAR_WIDTH * self.scale,
            h: thumb,
        })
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
            w: ROW * scale,
            h: ROW * scale,
        });
        self.floating = self.collapsed.then(|| {
            let gap = PAD * scale;
            let done_w = FLOATING_DONE_WIDTH * scale;
            let timer_w = FLOATING_TIMER_WIDTH * scale;
            let y = PAD * scale;
            let h = ROW * scale;
            let done_x = screen.0 - gap - done_w;
            let timer_x = done_x - gap - timer_w;
            FloatingBar {
                group: Rect {
                    x: timer_x,
                    y,
                    w: screen.0 - gap - timer_x,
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
            || (stats_visible && self.stats.contains(p))
    }
}

struct Cursor {
    scale: i32,
    y: i32,
}

impl Cursor {
    fn s(&self, n: i32) -> i32 {
        n * self.scale
    }

    fn cell(&self, columns: i32, column: i32, row: i32) -> Rect {
        let inner = self.s(PANEL_WIDTH - 2 * PAD);
        let column_width = (inner - (columns - 1) * self.s(PAD)) / columns;
        Rect {
            x: self.s(PAD) + column * (column_width + self.s(PAD)),
            y: self.y + row * (self.s(ROW) + self.s(PAD)),
            w: column_width,
            h: self.s(ROW),
        }
    }

    fn row<const N: usize>(&mut self, columns: i32) -> [Rect; N] {
        let cells =
            std::array::from_fn(|i| self.cell(columns, i as i32 % columns, i as i32 / columns));
        let rows = (N as i32 + columns - 1) / columns;
        self.y += rows * (self.s(ROW) + self.s(PAD));
        cells
    }

    fn gap(&mut self) {
        self.y += self.s(PAD);
    }
}

pub fn layout(screen: (i32, i32), material_count: usize, coarse: bool, view: PanelView) -> Layout {
    let wanted = ui_scale(screen, coarse);
    let layout = layout_at(screen, material_count, wanted);
    let shrinks = wanted > 1 && !coarse && layout.content_bottom() > screen.1;
    let chosen = if shrinks {
        layout_at(screen, material_count, 1)
    } else {
        layout
    };
    chosen.with_view(screen, coarse, view)
}

fn layout_at(screen: (i32, i32), material_count: usize, scale: i32) -> Layout {
    let mut cursor = Cursor {
        scale,
        y: PAD * scale,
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
    let material_rows = material_count.div_ceil(2) as i32;
    let materials = (0..material_count as i32)
        .map(|i| cursor.cell(2, i % 2, i / 2))
        .collect();
    cursor.y += material_rows * (cursor.s(ROW) + cursor.s(PAD));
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_scale_switches_at_1100x700() {
        assert_eq!(ui_scale((1099, 700), false), 1);
        assert_eq!(ui_scale((1100, 699), false), 1);
        assert_eq!(ui_scale((1100, 700), false), 2);
        assert_eq!(ui_scale((2560, 1440), false), 2);
    }

    #[test]
    fn touch_screens_scale_up_from_340_pixels() {
        assert_eq!(ui_scale((844, 390), true), 2);
        assert_eq!(ui_scale((740, 360), true), 2);
        assert_eq!(ui_scale((667, 375), true), 2);
        assert_eq!(ui_scale((640, 339), true), 1);
        assert_eq!(ui_scale((844, 390), false), 1);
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
    fn small_phone_screen_fits_at_scale_one() {
        let l = layout((568, 320), 13, true, PanelView::default());
        assert_eq!(l.scale, 1);
        assert!(l.content_bottom() <= 320);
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
    fn labels_fit_their_buttons() {
        use crate::sandbox::{SandboxSize, Scene};
        use crate::ui::{SWATCH_INSET, SWATCH_MARGIN};
        use sf_assets::Font;
        use sf_sim::Material;

        let font = Font::load();
        let width = |text: &str, scale: i32| font.measure(text).0 as i32 * scale;
        let count = Material::paintable().count();
        for screen in [(800, 600), (1280, 720)] {
            let l = layout(screen, count, false, PanelView::default());
            let scale = l.scale;
            let side = ROW * scale - 4;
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
