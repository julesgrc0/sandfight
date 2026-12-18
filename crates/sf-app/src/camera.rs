use crate::anim::{damp, damp2};

pub const MIN_ZOOM: i32 = 1;
pub const MAX_ZOOM: i32 = 6;
const ZOOM_RATE: f32 = 20.0;
const ZOOM_SNAP: f32 = 0.02;
const DRIFT_RATE: f32 = 7.0;
const DRIFT_SNAP: f32 = 0.05;
const PAN_CELLS_PER_SECOND: f32 = 240.0;
const PAN_RATE: f32 = 12.0;
const PAN_STOP: f32 = 1.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PanMotion {
    velocity: (f32, f32),
}

impl PanMotion {
    pub fn advance(&mut self, direction: (f32, f32), dt: f32) -> (f32, f32) {
        let wanted = (
            direction.0.clamp(-1.0, 1.0) * PAN_CELLS_PER_SECOND,
            direction.1.clamp(-1.0, 1.0) * PAN_CELLS_PER_SECOND,
        );
        self.velocity = damp2(self.velocity, wanted, PAN_RATE, dt);
        if direction.0 == 0.0 && self.velocity.0.abs() < PAN_STOP {
            self.velocity.0 = 0.0;
        }
        if direction.1 == 0.0 && self.velocity.1.abs() < PAN_STOP {
            self.velocity.1 = 0.0;
        }
        (self.velocity.0 * dt, self.velocity.1 * dt)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Anchor {
    point: (f32, f32),
    cell: (f32, f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub zoom: f32,
    pub level: i32,
    pub center: (f32, f32),
    anchor: Option<Anchor>,
    drift: Option<(f32, f32)>,
}

impl Camera {
    pub fn fit_level(grid: (i32, i32), screen: (i32, i32)) -> i32 {
        (screen.0 / grid.0)
            .min(screen.1 / grid.1)
            .clamp(MIN_ZOOM, MAX_ZOOM)
    }

    pub fn fit(grid: (i32, i32), screen: (i32, i32)) -> Self {
        let level = Self::fit_level(grid, screen);
        Self::at(level as f32, (grid.0 as f32 / 2.0, grid.1 as f32 / 2.0))
    }

    pub fn at(zoom: f32, center: (f32, f32)) -> Self {
        Self {
            zoom,
            level: (zoom.round() as i32).clamp(MIN_ZOOM, MAX_ZOOM),
            center,
            anchor: None,
            drift: None,
        }
    }

    pub fn is_zooming(&self) -> bool {
        self.zoom != self.level as f32
    }

    pub fn origin_px(&self, screen: (i32, i32)) -> (i32, i32) {
        (
            (self.center.0 * self.zoom).floor() as i32 - screen.0 / 2,
            (self.center.1 * self.zoom).floor() as i32 - screen.1 / 2,
        )
    }

    pub fn cell_to_screen(&self, cell: (i32, i32), screen: (i32, i32)) -> (i32, i32) {
        let origin = self.origin_px(screen);
        (
            (cell.0 as f32 * self.zoom).round() as i32 - origin.0,
            (cell.1 as f32 * self.zoom).round() as i32 - origin.1,
        )
    }

    pub fn screen_to_cell(&self, point: (f32, f32), screen: (i32, i32)) -> (f32, f32) {
        let origin = self.origin_px(screen);
        (
            (point.0 + origin.0 as f32) / self.zoom,
            (point.1 + origin.1 as f32) / self.zoom,
        )
    }

    pub fn cell_at(&self, point: (f32, f32), screen: (i32, i32)) -> (i32, i32) {
        let cell = self.screen_to_cell(point, screen);
        (cell.0.floor() as i32, cell.1.floor() as i32)
    }

    pub fn zoom_by(&mut self, steps: i32, anchor: (f32, f32), screen: (i32, i32)) {
        self.level = (self.level + steps).clamp(MIN_ZOOM, MAX_ZOOM);
        self.anchor = Some(Anchor {
            point: anchor,
            cell: self.screen_to_cell(anchor, screen),
        });
        self.drift = None;
    }

    pub fn set_level(&mut self, level: i32) {
        self.level = level.clamp(MIN_ZOOM, MAX_ZOOM);
        self.anchor = None;
        self.drift = None;
    }

    pub fn glide_to(&mut self, center: (f32, f32), level: i32) {
        self.level = level.clamp(MIN_ZOOM, MAX_ZOOM);
        self.drift = Some(center);
        self.anchor = None;
    }

    pub fn step(&mut self, dt: f32, screen: (i32, i32)) {
        let level = self.level as f32;
        if self.zoom != level {
            let next = damp(self.zoom, level, ZOOM_RATE, dt);
            self.zoom = if (next - level).abs() < ZOOM_SNAP {
                level
            } else {
                next
            };
            if let Some(anchor) = self.anchor {
                self.center = (
                    anchor.cell.0 - (anchor.point.0 - screen.0 as f32 / 2.0) / self.zoom,
                    anchor.cell.1 - (anchor.point.1 - screen.1 as f32 / 2.0) / self.zoom,
                );
            }
            if self.zoom == level {
                self.anchor = None;
            }
        }
        if let Some(drift) = self.drift {
            let next = damp2(self.center, drift, DRIFT_RATE, dt);
            let close =
                (next.0 - drift.0).abs() < DRIFT_SNAP && (next.1 - drift.1).abs() < DRIFT_SNAP;
            self.center = if close { drift } else { next };
            if close {
                self.drift = None;
            }
        }
    }

    pub fn pan_screen(&mut self, delta_px: (f32, f32)) {
        self.center.0 -= delta_px.0 / self.zoom;
        self.center.1 -= delta_px.1 / self.zoom;
        self.drift = None;
    }

    pub fn pan_cells(&mut self, delta: (f32, f32)) {
        self.center.0 += delta.0;
        self.center.1 += delta.1;
        self.drift = None;
    }

    pub fn clamp_to(&mut self, grid: (i32, i32)) {
        self.clamp_beyond(grid, 0);
    }

    pub fn clamp_beyond(&mut self, grid: (i32, i32), margin: i32) {
        self.center.0 = self
            .center
            .0
            .clamp(-margin as f32, (grid.0 + margin) as f32);
        self.center.1 = self.center.1.clamp(0.0, grid.1 as f32);
    }

    pub fn clamp_below(&mut self, grid: (i32, i32), screen: (i32, i32), rows: i32) {
        let half_view = screen.1 as f32 / (2.0 * self.zoom);
        self.center.1 = self.center.1.min((grid.1 + rows) as f32 - half_view);
    }

    fn size_at(zoom: f32, screen: (i32, i32)) -> (i32, i32) {
        (
            (screen.0 as f32 / zoom).ceil() as i32 + 2,
            (screen.1 as f32 / zoom).ceil() as i32 + 2,
        )
    }

    pub fn target_size(&self, screen: (i32, i32)) -> (i32, i32) {
        Self::size_at(self.zoom, screen)
    }

    pub fn covering_size(&self, screen: (i32, i32)) -> (i32, i32) {
        Self::size_at(self.zoom.min(self.level as f32), screen)
    }

    pub fn target_origin_cell(&self, screen: (i32, i32)) -> (i32, i32) {
        let origin = self.origin_px(screen);
        (
            (origin.0 as f32 / self.zoom).floor() as i32,
            (origin.1 as f32 / self.zoom).floor() as i32,
        )
    }

    pub fn target_offset_px(&self, screen: (i32, i32)) -> (f32, f32) {
        let origin = self.origin_px(screen);
        let cell = self.target_origin_cell(screen);
        (
            cell.0 as f32 * self.zoom - origin.0 as f32,
            cell.1 as f32 * self.zoom - origin.1 as f32,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRACTIONAL_ZOOMS: [f32; 6] = [1.0, 1.5, 2.37, 4.0, 5.9, 6.0];

    fn settle(camera: &mut Camera, screen: (i32, i32), rate: u32) {
        for _ in 0..(rate * 3) {
            camera.step(1.0 / rate as f32, screen);
        }
    }

    #[test]
    fn clamp_below_keeps_the_view_inside_the_painted_rows() {
        let screen = (1280, 720);
        let grid = (480, 270);
        for zoom in [1.0, 2.0, 3.5, 6.0] {
            let mut camera = Camera::at(zoom, (240.0, 270.0));
            camera.clamp_below(grid, screen, 28);
            let bottom = camera.center.1 + screen.1 as f32 / (2.0 * zoom);
            assert!(bottom <= 298.0 + 0.001, "{zoom} {bottom}");
        }
        let mut high = Camera::at(6.0, (240.0, 10.0));
        high.clamp_below(grid, screen, 28);
        assert_eq!(high.center.1, 10.0);
    }

    #[test]
    fn fit_picks_largest_integer_zoom() {
        assert_eq!(Camera::fit((320, 180), (1280, 720)).zoom, 4.0);
        assert_eq!(Camera::fit((320, 180), (1000, 700)).zoom, 3.0);
        assert_eq!(Camera::fit((960, 540), (800, 600)).zoom, 1.0);
        assert_eq!(Camera::fit((320, 180), (4000, 3000)).zoom, 6.0);
        assert_eq!(Camera::fit((320, 180), (4000, 3000)).level, 6);
    }

    #[test]
    fn zoom_level_is_clamped_to_1_6() {
        let screen = (1280, 720);
        let mut camera = Camera::fit((480, 270), screen);
        camera.zoom_by(10, (0.0, 0.0), screen);
        assert_eq!(camera.level, 6);
        settle(&mut camera, screen, 60);
        assert_eq!(camera.zoom, 6.0);
        camera.zoom_by(-10, (0.0, 0.0), screen);
        assert_eq!(camera.level, 1);
        settle(&mut camera, screen, 60);
        assert_eq!(camera.zoom, 1.0);
    }

    #[test]
    fn zoom_glides_without_jumping_to_the_level() {
        let screen = (1280, 720);
        let mut camera = Camera::at(2.0, (240.0, 135.0));
        camera.zoom_by(1, (640.0, 360.0), screen);
        assert_eq!(camera.zoom, 2.0);
        camera.step(1.0 / 60.0, screen);
        assert!(camera.zoom > 2.0 && camera.zoom < 2.5);
        assert!(camera.is_zooming());
        settle(&mut camera, screen, 60);
        assert_eq!(camera.zoom, 3.0);
        assert!(!camera.is_zooming());
    }

    #[test]
    fn zoom_settles_in_about_a_fifth_of_a_second() {
        let screen = (1280, 720);
        let mut camera = Camera::at(2.0, (240.0, 135.0));
        camera.zoom_by(1, (640.0, 360.0), screen);
        for _ in 0..15 {
            camera.step(1.0 / 60.0, screen);
        }
        assert_eq!(camera.zoom, 3.0);
    }

    #[test]
    fn zoom_animation_is_independent_of_the_frame_rate() {
        let screen = (1280, 720);
        let after_tenth = |rate: u32| {
            let mut camera = Camera::at(2.0, (240.0, 135.0));
            camera.zoom_by(2, (640.0, 360.0), screen);
            for _ in 0..(rate / 10) {
                camera.step(1.0 / rate as f32, screen);
            }
            camera.zoom
        };
        let reference = after_tenth(60);
        for rate in [30, 120, 240] {
            assert!((after_tenth(rate) - reference).abs() < 0.02);
        }
    }

    #[test]
    fn zoom_keeps_cell_under_cursor_during_the_whole_animation() {
        let screen = (1280, 720);
        let anchor = (300.0, 200.0);
        for start in 1..=5 {
            for rate in [30, 60, 144] {
                let mut camera = Camera::at(start as f32, (240.0, 135.0));
                let before = camera.screen_to_cell(anchor, screen);
                camera.zoom_by(1, anchor, screen);
                for _ in 0..(rate / 2) {
                    camera.step(1.0 / rate as f32, screen);
                    let during = camera.screen_to_cell(anchor, screen);
                    let one_pixel = 1.0 / camera.zoom + 0.001;
                    assert!((before.0 - during.0).abs() < one_pixel);
                    assert!((before.1 - during.1).abs() < one_pixel);
                }
            }
        }
    }

    #[test]
    fn picking_matches_rendering_at_any_zoom() {
        for zoom in FRACTIONAL_ZOOMS {
            for screen in [(1280, 720), (1279, 719)] {
                for center in [(240.0, 135.0), (240.3, 135.7)] {
                    let camera = Camera::at(zoom, center);
                    for cell in [(0, 0), (17, 9), (479, 269)] {
                        let pixel = camera.cell_to_screen(cell, screen);
                        let point = (pixel.0 as f32 + zoom / 2.0, pixel.1 as f32 + zoom / 2.0);
                        assert_eq!(camera.cell_at(point, screen), cell, "{zoom} {center:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn odd_window_sizes_cover_screen_at_any_zoom() {
        for width in 641..=661 {
            for height in 361..=371 {
                for zoom in FRACTIONAL_ZOOMS {
                    let camera = Camera::at(zoom, (240.5, 135.25));
                    let screen = (width, height);
                    let offset = camera.target_offset_px(screen);
                    let size = camera.target_size(screen);
                    assert!(offset.0 <= 0.0 && offset.0 > -zoom);
                    assert!(offset.1 <= 0.0 && offset.1 > -zoom);
                    assert!(offset.0 + size.0 as f32 * zoom >= width as f32);
                    assert!(offset.1 + size.1 as f32 * zoom >= height as f32);
                }
            }
        }
    }

    #[test]
    fn covering_size_holds_the_final_zoom_while_zooming_out() {
        let screen = (1280, 720);
        let mut camera = Camera::at(6.0, (240.0, 135.0));
        camera.zoom_by(-5, (0.0, 0.0), screen);
        assert_eq!(
            camera.covering_size(screen),
            Camera::at(1.0, (0.0, 0.0)).target_size(screen)
        );
        let mut camera = Camera::at(1.0, (240.0, 135.0));
        camera.zoom_by(1, (0.0, 0.0), screen);
        assert_eq!(camera.covering_size(screen), camera.target_size(screen));
    }

    #[test]
    fn glide_moves_the_center_and_the_zoom_to_the_new_framing() {
        let screen = (1280, 720);
        let mut camera = Camera::at(2.0, (100.0, 100.0));
        camera.glide_to((300.0, 50.0), 4);
        camera.step(1.0 / 60.0, screen);
        assert!(camera.center.0 > 100.0 && camera.center.0 < 300.0);
        assert!(camera.center.1 < 100.0 && camera.center.1 > 50.0);
        settle(&mut camera, screen, 60);
        assert_eq!(camera.center, (300.0, 50.0));
        assert_eq!(camera.zoom, 4.0);
    }

    #[test]
    fn manual_pan_cancels_the_glide() {
        let screen = (1280, 720);
        let mut camera = Camera::at(2.0, (100.0, 100.0));
        camera.glide_to((300.0, 50.0), 2);
        camera.pan_screen((10.0, 0.0));
        let held = camera.center;
        camera.step(1.0, screen);
        assert_eq!(camera.center, held);
    }

    #[test]
    fn key_pan_accelerates_and_decelerates_smoothly() {
        let mut motion = PanMotion::default();
        let first = motion.advance((1.0, 0.0), 1.0 / 60.0);
        assert!(first.0 > 0.0 && first.0 < PAN_CELLS_PER_SECOND / 60.0);
        for _ in 0..120 {
            motion.advance((1.0, 0.0), 1.0 / 60.0);
        }
        let cruising = motion.advance((1.0, 0.0), 1.0 / 60.0);
        assert!((cruising.0 - PAN_CELLS_PER_SECOND / 60.0).abs() < 0.05);
        let braking = motion.advance((0.0, 0.0), 1.0 / 60.0);
        assert!(braking.0 > 0.0 && braking.0 < cruising.0);
        for _ in 0..120 {
            motion.advance((0.0, 0.0), 1.0 / 60.0);
        }
        assert_eq!(motion.advance((0.0, 0.0), 1.0 / 60.0), (0.0, 0.0));
    }

    #[test]
    fn key_pan_distance_is_independent_of_the_frame_rate() {
        let distance = |rate: u32| {
            let mut motion = PanMotion::default();
            let mut total = 0.0;
            for _ in 0..rate {
                total += motion.advance((1.0, 0.0), 1.0 / rate as f32).0;
            }
            total
        };
        let reference = distance(60);
        for rate in [30, 144] {
            assert!((distance(rate) - reference).abs() < 3.0);
        }
    }

    #[test]
    fn key_pan_ignores_oversized_directions() {
        let mut motion = PanMotion::default();
        let mut other = PanMotion::default();
        assert_eq!(
            motion.advance((3.0, 0.0), 0.1),
            other.advance((1.0, 0.0), 0.1)
        );
    }

    #[test]
    fn pan_and_clamp() {
        let mut camera = Camera::at(4.0, (100.0, 100.0));
        camera.pan_screen((40.0, 0.0));
        assert_eq!(camera.center.0, 90.0);
        camera.pan_cells((-1000.0, 5000.0));
        camera.clamp_to((480, 270));
        assert_eq!(camera.center, (0.0, 270.0));
    }
}
