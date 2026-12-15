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
    pub scenes: [Rect; 3],
    pub sizes: [Rect; 4],
    pub controls: [Rect; 3],
    pub stats: Rect,
}

impl Layout {
    pub fn content_bottom(&self) -> i32 {
        self.controls.iter().map(|r| r.y + r.h).max().unwrap_or(0)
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
        self.panel.contains(p) || (stats_visible && self.stats.contains(p))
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

pub fn layout(screen: (i32, i32), material_count: usize, coarse: bool) -> Layout {
    let wanted = ui_scale(screen, coarse);
    let layout = layout_at(screen, material_count, wanted);
    if wanted > 1 && layout.content_bottom() > screen.1 {
        layout_at(screen, material_count, 1)
    } else {
        layout
    }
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
    let scenes = cursor.row::<3>(3);
    let sizes = cursor.row::<4>(2);
    cursor.gap();
    let controls = cursor.row::<3>(3);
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

    #[test]
    fn layout_fits_phone_screens_in_both_scales() {
        for screen in [(844, 390), (740, 360), (667, 375), (568, 320)] {
            let l = layout(screen, 13, true);
            assert!(l.content_bottom() <= screen.1, "{screen:?}");
            for (i, a) in l.widgets().iter().enumerate() {
                assert!(a.x >= 0 && a.x + a.w <= l.panel.w);
                assert!(a.y >= 0 && a.y + a.h <= screen.1);
                for b in &l.widgets()[i + 1..] {
                    assert!(!a.intersects(b), "{a:?} {b:?}");
                }
            }
            assert!(l.viewport.w >= screen.0 / 2, "{screen:?}");
        }
    }

    #[test]
    fn layout_fits_small_and_large_windows() {
        for screen in [(800, 600), (1920, 1080)] {
            let l = layout(screen, 13, false);
            let widgets = l.widgets();
            assert_eq!(widgets.len(), 13 + 3 + 2 + 3 + 4 + 3);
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
            let l = layout(screen, count, false);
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
            let l = layout(screen, 13, false);
            assert!(l.viewport.w >= 1);
            assert!(l.viewport.h >= 1);
        }
    }

    #[test]
    fn over_ui_respects_stats_visibility() {
        let l = layout((1280, 720), 13, false);
        let in_stats = (l.stats.x as f32 + 1.0, l.stats.y as f32 + 1.0);
        assert!(l.over_ui(in_stats, true));
        assert!(!l.over_ui(in_stats, false));
        assert!(l.over_ui((1.0, 1.0), false));
        assert!(!l.over_ui((l.viewport.x as f32 + 1.0, 400.0), true));
    }
}
