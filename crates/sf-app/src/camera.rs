pub const MIN_ZOOM: i32 = 1;
pub const MAX_ZOOM: i32 = 6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub zoom: i32,
    pub center: (f32, f32),
}

impl Camera {
    pub fn fit(grid: (i32, i32), screen: (i32, i32)) -> Self {
        Self {
            zoom: (screen.0 / grid.0)
                .min(screen.1 / grid.1)
                .clamp(MIN_ZOOM, MAX_ZOOM),
            center: (grid.0 as f32 / 2.0, grid.1 as f32 / 2.0),
        }
    }

    pub fn origin_px(&self, screen: (i32, i32)) -> (i32, i32) {
        (
            (self.center.0 * self.zoom as f32).floor() as i32 - screen.0 / 2,
            (self.center.1 * self.zoom as f32).floor() as i32 - screen.1 / 2,
        )
    }

    pub fn cell_to_screen(&self, cell: (i32, i32), screen: (i32, i32)) -> (i32, i32) {
        let origin = self.origin_px(screen);
        (cell.0 * self.zoom - origin.0, cell.1 * self.zoom - origin.1)
    }

    pub fn screen_to_cell(&self, point: (f32, f32), screen: (i32, i32)) -> (f32, f32) {
        let origin = self.origin_px(screen);
        let zoom = self.zoom as f32;
        (
            (point.0 + origin.0 as f32) / zoom,
            (point.1 + origin.1 as f32) / zoom,
        )
    }

    pub fn cell_at(&self, point: (f32, f32), screen: (i32, i32)) -> (i32, i32) {
        let cell = self.screen_to_cell(point, screen);
        (cell.0.floor() as i32, cell.1.floor() as i32)
    }

    pub fn zoom_by(&mut self, steps: i32, anchor: (f32, f32), screen: (i32, i32)) {
        let before = self.screen_to_cell(anchor, screen);
        self.zoom = (self.zoom + steps).clamp(MIN_ZOOM, MAX_ZOOM);
        let after = self.screen_to_cell(anchor, screen);
        self.center.0 += before.0 - after.0;
        self.center.1 += before.1 - after.1;
    }

    pub fn pan_screen(&mut self, delta_px: (f32, f32)) {
        let zoom = self.zoom as f32;
        self.center.0 -= delta_px.0 / zoom;
        self.center.1 -= delta_px.1 / zoom;
    }

    pub fn pan_cells(&mut self, delta: (f32, f32)) {
        self.center.0 += delta.0;
        self.center.1 += delta.1;
    }

    pub fn clamp_to(&mut self, grid: (i32, i32)) {
        self.center.0 = self.center.0.clamp(0.0, grid.0 as f32);
        self.center.1 = self.center.1.clamp(0.0, grid.1 as f32);
    }

    pub fn target_size(&self, screen: (i32, i32)) -> (i32, i32) {
        (screen.0 / self.zoom + 2, screen.1 / self.zoom + 2)
    }

    pub fn target_origin_cell(&self, screen: (i32, i32)) -> (i32, i32) {
        let origin = self.origin_px(screen);
        (
            origin.0.div_euclid(self.zoom),
            origin.1.div_euclid(self.zoom),
        )
    }

    pub fn target_offset_px(&self, screen: (i32, i32)) -> (i32, i32) {
        let origin = self.origin_px(screen);
        let cell = self.target_origin_cell(screen);
        (cell.0 * self.zoom - origin.0, cell.1 * self.zoom - origin.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_picks_largest_integer_zoom() {
        assert_eq!(Camera::fit((320, 180), (1280, 720)).zoom, 4);
        assert_eq!(Camera::fit((320, 180), (1000, 700)).zoom, 3);
        assert_eq!(Camera::fit((960, 540), (800, 600)).zoom, 1);
        assert_eq!(Camera::fit((320, 180), (4000, 3000)).zoom, 6);
    }

    #[test]
    fn zoom_is_clamped_to_1_6() {
        let mut camera = Camera::fit((480, 270), (1280, 720));
        camera.zoom_by(10, (0.0, 0.0), (1280, 720));
        assert_eq!(camera.zoom, 6);
        camera.zoom_by(-10, (0.0, 0.0), (1280, 720));
        assert_eq!(camera.zoom, 1);
    }

    #[test]
    fn zoom_keeps_cell_under_cursor() {
        let screen = (1280, 720);
        let anchor = (300.0, 200.0);
        for start in 1..=5 {
            let mut camera = Camera::fit((480, 270), screen);
            camera.zoom = start;
            let before = camera.screen_to_cell(anchor, screen);
            camera.zoom_by(1, anchor, screen);
            let after = camera.screen_to_cell(anchor, screen);
            let one_pixel = 1.0 / camera.zoom as f32 + 0.001;
            assert!((before.0 - after.0).abs() < one_pixel);
            assert!((before.1 - after.1).abs() < one_pixel);
        }
    }

    #[test]
    fn picking_matches_rendering() {
        for zoom in 1..=6 {
            for screen in [(1280, 720), (1279, 719)] {
                for center in [(240.0, 135.0), (240.3, 135.7)] {
                    let camera = Camera { zoom, center };
                    for cell in [(0, 0), (17, 9), (479, 269)] {
                        let pixel = camera.cell_to_screen(cell, screen);
                        let point = ((pixel.0 + zoom / 2) as f32, (pixel.1 + zoom / 2) as f32);
                        assert_eq!(camera.cell_at(point, screen), cell);
                    }
                }
            }
        }
    }

    #[test]
    fn odd_window_sizes_cover_screen() {
        for width in 641..=661 {
            for height in 361..=371 {
                for zoom in 1..=6 {
                    let camera = Camera {
                        zoom,
                        center: (240.5, 135.25),
                    };
                    let screen = (width, height);
                    let offset = camera.target_offset_px(screen);
                    let size = camera.target_size(screen);
                    assert!(offset.0 <= 0 && offset.0 > -zoom);
                    assert!(offset.1 <= 0 && offset.1 > -zoom);
                    assert!(offset.0 + size.0 * zoom >= width);
                    assert!(offset.1 + size.1 * zoom >= height);
                }
            }
        }
    }

    #[test]
    fn pan_and_clamp() {
        let mut camera = Camera {
            zoom: 4,
            center: (100.0, 100.0),
        };
        camera.pan_screen((40.0, 0.0));
        assert_eq!(camera.center.0, 90.0);
        camera.pan_cells((-1000.0, 5000.0));
        camera.clamp_to((480, 270));
        assert_eq!(camera.center, (0.0, 270.0));
    }
}
