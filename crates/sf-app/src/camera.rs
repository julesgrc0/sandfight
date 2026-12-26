use crate::anim::{damp2, spring_axis};

pub const MIN_ZOOM: i32 = 1;
pub const MAX_ZOOM: i32 = 6;
const ZOOM_RATE: f32 = 14.0;
const ZOOM_SNAP: f32 = 0.002;
const ZOOM_SNAP_SPEED: f32 = 0.05;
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

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Grip {
    #[default]
    Free,
    Pinched,
    Held,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub zoom: f32,
    pub level: i32,
    pub center: (f32, f32),
    lowest: i32,
    anchor: Option<Anchor>,
    drift: Option<(f32, f32)>,
    velocity: f32,
    grip: Grip,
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
            lowest: MIN_ZOOM,
            anchor: None,
            drift: None,
            velocity: 0.0,
            grip: Grip::Free,
        }
    }

    pub fn levels(&self) -> (i32, i32) {
        (self.lowest, MAX_ZOOM.max(self.lowest))
    }

    pub fn lowest_level(grid: (i32, i32), screen: (i32, i32), bounded: bool) -> i32 {
        if !bounded {
            return MIN_ZOOM;
        }
        let width = grid.0.max(1);
        ((screen.0.max(0) + width - 1) / width).max(MIN_ZOOM)
    }

    fn within_levels(&self, level: i32) -> i32 {
        level.clamp(self.lowest, MAX_ZOOM.max(self.lowest))
    }

    pub fn set_lowest(&mut self, level: i32) {
        self.lowest = level.max(MIN_ZOOM);
        self.level = self.within_levels(self.level);
        if self.zoom < self.lowest as f32 {
            self.zoom = self.lowest as f32;
            self.velocity = 0.0;
            if self.zoom == self.level as f32 {
                self.anchor = None;
            }
        }
    }

    pub fn hold(&mut self, grid: (i32, i32), screen: (i32, i32)) {
        let zoom = self.zoom;
        let axis = |center: f32, cells: i32, pixels: i32| {
            let half = pixels as f32 / (2.0 * zoom);
            let size = cells as f32;
            if size <= 2.0 * half {
                size / 2.0
            } else {
                center.clamp(half, size - half)
            }
        };
        self.center = (
            axis(self.center.0, grid.0, screen.0),
            axis(self.center.1, grid.1, screen.1),
        );
    }

    pub fn clamp_inside(&mut self, grid: (i32, i32), screen: (i32, i32)) {
        let half = (
            screen.0 as f32 / (2.0 * self.zoom),
            screen.1 as f32 / (2.0 * self.zoom),
        );
        let (width, height) = (grid.0 as f32, grid.1 as f32);
        self.center.0 = if width < 2.0 * half.0 {
            width / 2.0
        } else {
            let left = (screen.0 as f32 / 2.0 + 0.25) / self.zoom;
            self.center.0.max(left).min(width - half.0)
        };
        self.center.1 = self.center.1.max(0.0).min(height - half.1);
    }

    pub fn is_zooming(&self) -> bool {
        self.grip != Grip::Free || self.zoom != self.level as f32 || self.velocity != 0.0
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
        self.level = self.within_levels(self.level + steps);
        self.anchor = Some(self.anchor_at(anchor, screen));
        self.drift = None;
    }

    pub fn set_level(&mut self, level: i32) {
        self.level = self.within_levels(level);
        self.anchor = None;
        self.drift = None;
    }

    pub fn glide_to(&mut self, center: (f32, f32), level: i32) {
        self.level = self.within_levels(level);
        self.drift = Some(center);
        self.anchor = None;
    }

    pub fn pinch(&mut self, ratio: f32, point: (f32, f32), screen: (i32, i32)) {
        if !ratio.is_finite() || ratio <= 0.0 {
            return;
        }
        let anchor = self.anchor_at(point, screen);
        let (lowest, highest) = self.levels();
        self.zoom = (self.zoom * ratio).clamp(lowest as f32, highest as f32);
        self.level = self.within_levels(self.zoom.round() as i32);
        self.keep_under(anchor, screen);
        self.anchor = Some(anchor);
        self.drift = None;
        self.velocity = 0.0;
        self.grip = Grip::Pinched;
    }

    fn anchor_at(&self, point: (f32, f32), screen: (i32, i32)) -> Anchor {
        let offset = (
            point.0 - screen.0 as f32 / 2.0,
            point.1 - screen.1 as f32 / 2.0,
        );
        Anchor {
            point,
            cell: (
                self.center.0 + offset.0 / self.zoom,
                self.center.1 + offset.1 / self.zoom,
            ),
        }
    }

    fn keep_under(&mut self, anchor: Anchor, screen: (i32, i32)) {
        self.center = (
            anchor.cell.0 - (anchor.point.0 - screen.0 as f32 / 2.0) / self.zoom,
            anchor.cell.1 - (anchor.point.1 - screen.1 as f32 / 2.0) / self.zoom,
        );
    }

    fn ease_zoom(&mut self, dt: f32, screen: (i32, i32)) {
        let level = self.level as f32;
        if self.zoom == level && self.velocity == 0.0 {
            return;
        }
        let goal = level.ln();
        let from = self.zoom.ln();
        let (next, velocity) = spring_axis(from, self.velocity, goal, ZOOM_RATE, dt.max(0.0));
        let passed = (from - goal) * (next - goal) < 0.0;
        let zoom = next.exp();
        let arrived =
            passed || ((zoom / level - 1.0).abs() < ZOOM_SNAP && velocity.abs() < ZOOM_SNAP_SPEED);
        (self.zoom, self.velocity) = if arrived {
            (level, 0.0)
        } else {
            (zoom, velocity)
        };
        if let Some(anchor) = self.anchor {
            self.keep_under(anchor, screen);
        }
        if arrived {
            self.anchor = None;
        }
    }

    pub fn step(&mut self, dt: f32, screen: (i32, i32)) {
        if self.grip == Grip::Pinched {
            self.grip = Grip::Held;
        } else {
            self.grip = Grip::Free;
            self.ease_zoom(dt, screen);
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
        if let Some(anchor) = &mut self.anchor {
            anchor.point.0 += delta_px.0;
            anchor.point.1 += delta_px.1;
        }
        self.drift = None;
    }

    pub fn pan_cells(&mut self, delta: (f32, f32)) {
        self.center.0 += delta.0;
        self.center.1 += delta.1;
        if let Some(anchor) = &mut self.anchor {
            anchor.cell.0 += delta.0;
            anchor.cell.1 += delta.1;
        }
        self.drift = None;
    }

    pub fn clamp_to(&mut self, grid: (i32, i32)) {
        self.center.0 = self.center.0.clamp(0.0, grid.0 as f32);
        self.center.1 = self.center.1.clamp(0.0, grid.1 as f32);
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
        let covered = if self.grip == Grip::Free {
            self.zoom.min(self.level as f32)
        } else {
            self.zoom.floor().max(1.0)
        };
        Self::size_at(covered, screen)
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
    use crate::anim::INSTANT_SECONDS;
    use sf_game::{GameSettings, MapSize, TerrainMode};

    const WINDOWS: [(i32, i32); 5] = [
        (844, 390),
        (1280, 720),
        (1920, 1080),
        (3840, 2160),
        (5120, 1440),
    ];

    fn generated_grids() -> Vec<(i32, i32)> {
        MapSize::ALL
            .iter()
            .map(|&map_size| {
                GameSettings {
                    map_size,
                    terrain: TerrainMode::Generated,
                    ..GameSettings::default()
                }
                .grid_size()
            })
            .collect()
    }

    fn assert_inside(camera: &Camera, grid: (i32, i32), screen: (i32, i32)) {
        let origin = camera.origin_px(screen);
        let context = format!("{grid:?} {screen:?} {} {:?}", camera.zoom, camera.center);
        assert!(origin.0 >= 0, "left {context}");
        assert!(
            (origin.0 + screen.0) as f32 <= grid.0 as f32 * camera.zoom + 0.01,
            "right {context}"
        );
        assert!(
            (origin.1 + screen.1) as f32 <= grid.1 as f32 * camera.zoom + 0.01,
            "bottom {context}"
        );
    }

    #[test]
    fn a_held_scene_is_centred_when_it_fits_and_stops_at_its_edges_when_not() {
        let mut camera = Camera::at(4.0, (500.0, -30.0));
        camera.hold((180, 110), (800, 200));
        assert_eq!(camera.center, (90.0, 25.0));
        camera.center = (-10.0, 400.0);
        camera.hold((180, 110), (400, 600));
        assert_eq!(camera.center, (50.0, 55.0));
        camera.center = (60.0, 400.0);
        camera.hold((180, 110), (400, 200));
        assert_eq!(camera.center, (60.0, 85.0));
    }

    #[test]
    fn the_view_never_leaves_the_grid() {
        for screen in WINDOWS {
            for grid in generated_grids() {
                let lowest = Camera::lowest_level(grid, screen, true);
                assert!(screen.0 <= grid.0 * lowest);
                assert!(lowest == MIN_ZOOM || screen.0 > grid.0 * (lowest - 1));
                for level in lowest..=MAX_ZOOM.max(lowest) {
                    for x in [-10_000.0, 0.0, grid.0 as f32, 10_000.0] {
                        for y in [-10_000.0, 10_000.0] {
                            let mut camera = Camera::at(1.0, (x, y));
                            camera.set_lowest(lowest);
                            camera.set_level(level);
                            camera.zoom = level as f32;
                            camera.clamp_inside(grid, screen);
                            assert_inside(&camera, grid, screen);
                            assert!(camera.center.1 >= 0.0 || y < 0.0 || grid.1 < screen.1);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn zoom_round_trips_around_an_off_centre_point_do_not_drift() {
        let screen = (844, 390);
        let point = (650.0, 120.0);
        let start = (240.3, 135.7);
        let mut camera = Camera::at(3.0, start);
        for _ in 0..20 {
            for steps in [1, -1] {
                camera.zoom_by(steps, point, screen);
                for _ in 0..600 {
                    camera.step(1.0 / 60.0, screen);
                }
                assert!(!camera.is_zooming());
            }
        }
        let drift = (camera.center.0 - start.0).hypot(camera.center.1 - start.1);
        assert!(drift < 0.01, "{:?}", camera.center);
    }

    #[test]
    fn the_sky_above_stays_reachable() {
        let mut camera = Camera::at(6.0, (400.0, -500.0));
        camera.clamp_inside((800, 216), (1280, 720));
        assert_eq!(camera.center.1, 0.0);
    }

    #[test]
    fn a_grid_narrower_than_the_view_is_centered() {
        let mut camera = Camera::at(1.0, (0.0, 0.0));
        camera.clamp_inside((800, 216), (1280, 720));
        assert_eq!(camera.center.0, 400.0);
    }

    #[test]
    fn raising_the_lowest_level_applies_at_once() {
        let mut camera = Camera::at(1.0, (400.0, 100.0));
        camera.set_lowest(3);
        assert_eq!((camera.level, camera.zoom), (3, 3.0));
        assert!(!camera.is_zooming());
        camera.zoom_by(-5, (0.0, 0.0), (1280, 720));
        assert_eq!(camera.level, 3);
        camera.set_level(1);
        assert_eq!(camera.level, 3);
        camera.glide_to((0.0, 0.0), 1);
        assert_eq!(camera.level, 3);
        camera.set_lowest(8);
        assert_eq!((camera.level, camera.zoom), (8, 8.0));
        camera.zoom_by(1, (0.0, 0.0), (1280, 720));
        assert_eq!(camera.level, 8);
    }

    #[test]
    fn zooming_along_the_left_edge_stays_inside_the_grid() {
        check_zoom_along_an_edge(false);
    }

    #[test]
    fn zooming_along_the_right_edge_stays_inside_the_grid() {
        check_zoom_along_an_edge(true);
    }

    fn check_zoom_along_an_edge(right: bool) {
        for screen in [(844, 390), (1280, 720), (1900, 1000), (1920, 1080)] {
            for grid in generated_grids() {
                let lowest = Camera::lowest_level(grid, screen, true);
                let edge = if right { grid.0 as f32 } else { 0.0 };
                let anchor = (if right { screen.0 as f32 } else { 0.0 }, 0.0);
                for (from, steps) in [(lowest, MAX_ZOOM), (MAX_ZOOM.max(lowest), -MAX_ZOOM)] {
                    let mut camera = Camera::at(from as f32, (edge, grid.1 as f32));
                    camera.level = from;
                    camera.set_lowest(lowest);
                    camera.clamp_inside(grid, screen);
                    camera.zoom_by(steps, anchor, screen);
                    for _ in 0..120 {
                        camera.step(1.0 / 60.0, screen);
                        camera.clamp_inside(grid, screen);
                        assert_inside(&camera, grid, screen);
                    }
                }
                if lowest <= 3 {
                    let mut camera = Camera::at(3.5, (edge, grid.1 as f32));
                    camera.clamp_inside(grid, screen);
                    assert_inside(&camera, grid, screen);
                }
            }
        }
    }

    #[test]
    fn a_shrunk_window_brings_the_level_back_under_the_maximum() {
        let mut camera = Camera::at(1.0, (400.0, 100.0));
        camera.set_lowest(8);
        camera.set_lowest(1);
        assert_eq!(camera.level, MAX_ZOOM);
    }

    #[test]
    fn drawn_maps_keep_the_free_camera() {
        for screen in WINDOWS {
            assert_eq!(Camera::lowest_level((480, 270), screen, false), MIN_ZOOM);
        }
    }

    #[test]
    fn the_zoom_animation_stays_inside_the_grid() {
        let screen = (1280, 720);
        for grid in generated_grids() {
            let lowest = Camera::lowest_level(grid, screen, true);
            for anchor in [(0.0, 0.0), (1279.0, 719.0), (1279.0, 0.0)] {
                let mut camera = Camera::at(6.0, (grid.0 as f32, grid.1 as f32));
                camera.set_lowest(lowest);
                camera.clamp_inside(grid, screen);
                camera.zoom_by(-5, anchor, screen);
                for _ in 0..120 {
                    camera.step(1.0 / 60.0, screen);
                    camera.clamp_inside(grid, screen);
                    assert_inside(&camera, grid, screen);
                }
                assert_eq!(camera.zoom, lowest as f32);
            }
        }
    }

    const FRACTIONAL_ZOOMS: [f32; 6] = [1.0, 1.5, 2.37, 4.0, 5.9, 6.0];

    fn settle(camera: &mut Camera, screen: (i32, i32), rate: u32) {
        for _ in 0..(rate * 3) {
            camera.step(1.0 / rate as f32, screen);
        }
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

    fn zoom_steps(camera: &mut Camera, rate: u32, frames: u32) -> Vec<f32> {
        (0..frames)
            .map(|_| {
                let before = camera.zoom;
                camera.step(1.0 / rate as f32, (1280, 720));
                camera.zoom - before
            })
            .collect()
    }

    fn zooming(from: f32, steps: i32) -> Camera {
        let mut camera = Camera::at(from, (240.0, 135.0));
        camera.zoom_by(steps, (640.0, 360.0), (1280, 720));
        camera
    }

    #[test]
    fn zoom_settles_in_about_half_a_second() {
        let mut camera = zooming(2.0, 1);
        zoom_steps(&mut camera, 60, 21);
        assert!(camera.zoom >= 2.9, "{}", camera.zoom);
        zoom_steps(&mut camera, 60, 21);
        assert_eq!(camera.zoom, 3.0);
        assert!(!camera.is_zooming());
    }

    #[test]
    fn zoom_eases_in_and_out() {
        let mut camera = zooming(2.0, 1);
        let steps = zoom_steps(&mut camera, 60, 42);
        assert!(steps[0] < 0.05, "{}", steps[0]);
        let largest = (0..steps.len())
            .max_by(|&a, &b| steps[a].total_cmp(&steps[b]))
            .unwrap();
        assert!((2..21).contains(&largest), "{largest}");
        assert!(steps[0] < steps[largest] / 2.0);
        assert!(steps[41] < steps[largest] / 10.0);
    }

    #[test]
    fn zoom_never_passes_its_level() {
        for from in 1..=6 {
            for to in 1..=6 {
                let mut camera = zooming(from as f32, to - from);
                let (low, high) = (from.min(to) as f32, from.max(to) as f32);
                for _ in 0..60 {
                    camera.step(1.0 / 60.0, (1280, 720));
                    assert!(camera.zoom >= low && camera.zoom <= high, "{from} {to}");
                }
                assert_eq!(camera.zoom, to as f32);
            }
        }
        let mut camera = zooming(1.0, 5);
        while camera.zoom < 1.5 {
            camera.step(1.0 / 60.0, (1280, 720));
        }
        camera.zoom_by(-4, (640.0, 360.0), (1280, 720));
        for _ in 0..60 {
            camera.step(1.0 / 60.0, (1280, 720));
            assert!(camera.zoom <= 2.0, "{}", camera.zoom);
        }
        assert_eq!(camera.zoom, 2.0);
    }

    #[test]
    fn zoom_animation_is_independent_of_the_frame_rate() {
        let trajectory = |rate: u32| {
            let mut camera = zooming(2.0, 2);
            (0..18)
                .map(|_| {
                    zoom_steps(&mut camera, rate, rate / 30);
                    camera.zoom
                })
                .collect::<Vec<_>>()
        };
        let reference = trajectory(60);
        for rate in [30, 120] {
            for (a, b) in trajectory(rate).iter().zip(&reference) {
                assert!((a - b).abs() < 0.01, "{rate} {a} {b}");
            }
        }
    }

    #[test]
    fn a_second_press_keeps_the_zoom_speed() {
        let mut camera = zooming(2.0, 1);
        let before = zoom_steps(&mut camera, 60, 6)[5];
        camera.zoom_by(1, (640.0, 360.0), (1280, 720));
        let after = zoom_steps(&mut camera, 60, 1)[0];
        assert!(after > before * 0.9, "{before} {after}");
        zoom_steps(&mut camera, 60, 60);
        assert_eq!(camera.zoom, 4.0);
    }

    #[test]
    fn an_instant_step_arrives_at_once() {
        let mut camera = zooming(1.0, 5);
        camera.step(1.0 / 60.0, (1280, 720));
        camera.step(INSTANT_SECONDS, (1280, 720));
        assert_eq!(camera.zoom, 6.0);
        assert!(camera.center.0.is_finite() && camera.center.1.is_finite());
        assert!(!camera.is_zooming());
    }

    #[test]
    fn a_forced_zoom_stops_the_animation() {
        let mut camera = zooming(2.0, -1);
        zoom_steps(&mut camera, 60, 4);
        camera.set_lowest(5);
        assert_eq!(camera.zoom, 5.0);
        assert!(!camera.is_zooming());
        assert_eq!(zoom_steps(&mut camera, 60, 2), [0.0, 0.0]);
    }

    fn cell_under(camera: &Camera, point: (f32, f32), screen: (i32, i32)) -> (f32, f32) {
        (
            camera.center.0 + (point.0 - screen.0 as f32 / 2.0) / camera.zoom,
            camera.center.1 + (point.1 - screen.1 as f32 / 2.0) / camera.zoom,
        )
    }

    fn assert_same_cell(a: (f32, f32), b: (f32, f32)) {
        assert!(
            (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01,
            "{a:?} {b:?}"
        );
    }

    #[test]
    fn panning_during_a_zoom_is_kept() {
        let screen = (1280, 720);
        let mut plain = zooming(2.0, 1);
        let mut panned = plain;
        plain.step(1.0 / 60.0, screen);
        panned.step(1.0 / 60.0, screen);
        panned.pan_screen((40.0, 0.0));
        panned.pan_cells((0.0, 7.0));
        let offset = (
            panned.center.0 - plain.center.0,
            panned.center.1 - plain.center.1,
        );
        zoom_steps(&mut plain, 60, 60);
        zoom_steps(&mut panned, 60, 60);
        assert!(panned.center.0 - plain.center.0 <= offset.0 * 0.6);
        assert!(panned.center.0 < plain.center.0 - 5.0);
        assert!((panned.center.1 - plain.center.1 - offset.1).abs() < 0.01);
    }

    #[test]
    fn a_pinch_keeps_the_cell_under_the_fingers() {
        let screen = (1280, 720);
        let point = (300.0, 200.0);
        let mut camera = Camera::at(2.0, (240.3, 135.7));
        let held = cell_under(&camera, point, screen);
        for frame in 0..60 {
            let ratio = if frame < 30 { 1.03 } else { 0.96 };
            camera.pinch(ratio, point, screen);
            camera.step(1.0 / 60.0, screen);
            assert_same_cell(cell_under(&camera, point, screen), held);
        }
    }

    #[test]
    fn a_pinch_stays_inside_the_levels() {
        let screen = (1280, 720);
        let mut camera = Camera::at(2.0, (240.0, 135.0));
        camera.pinch(100.0, (640.0, 360.0), screen);
        assert_eq!((camera.zoom, camera.level), (6.0, 6));
        camera.pinch(0.001, (640.0, 360.0), screen);
        assert_eq!((camera.zoom, camera.level), (1.0, 1));
        camera.set_lowest(3);
        camera.pinch(0.5, (640.0, 360.0), screen);
        assert_eq!((camera.zoom, camera.level), (3.0, 3));
        let before = camera;
        for ratio in [f32::NAN, f32::INFINITY, 0.0, -1.0] {
            camera.pinch(ratio, (640.0, 360.0), screen);
            assert_eq!(camera, before);
        }
    }

    #[test]
    fn a_held_pinch_is_not_pulled_to_a_level() {
        let screen = (1280, 720);
        let mut camera = Camera::at(2.0, (240.0, 135.0));
        camera.glide_to((300.0, 100.0), 2);
        camera.pinch(1.3, (640.0, 360.0), screen);
        camera.step(1.0 / 60.0, screen);
        assert_eq!((camera.zoom, camera.level), (2.6, 3));
        assert_eq!(camera.center, (240.0, 135.0));
        assert!(camera.is_zooming());
        camera.pinch(1.0, (640.0, 360.0), screen);
        camera.step(1.0 / 60.0, screen);
        assert_eq!(camera.zoom, 2.6);
        assert!(camera.is_zooming());
    }

    #[test]
    fn a_released_pinch_eases_to_the_nearest_level() {
        let screen = (1280, 720);
        let point = (300.0, 200.0);
        for (ratio, level) in [(1.3, 3.0), (1.2, 2.0)] {
            let mut camera = Camera::at(2.0, (240.0, 135.0));
            let held = cell_under(&camera, point, screen);
            camera.pinch(ratio, point, screen);
            camera.step(1.0 / 60.0, screen);
            let released = camera.zoom;
            let distance = level - released;
            let first = zoom_steps(&mut camera, 60, 1)[0];
            assert!(first / distance > 0.0 && first / distance < 0.05);
            for _ in 0..60 {
                camera.step(1.0 / 60.0, screen);
                assert_same_cell(cell_under(&camera, point, screen), held);
            }
            assert_eq!(camera.zoom, level);
            assert!(!camera.is_zooming());
        }
    }

    #[test]
    fn a_pinch_ending_on_a_level_comes_to_rest() {
        let screen = (1280, 720);
        let mut camera = Camera::at(2.0, (240.0, 135.0));
        camera.pinch(1.5, (640.0, 360.0), screen);
        camera.step(1.0 / 60.0, screen);
        assert!(camera.is_zooming());
        camera.step(1.0 / 60.0, screen);
        assert!(!camera.is_zooming());
    }

    #[test]
    fn covering_size_holds_a_whole_zoom_while_pinching() {
        let screen = (1280, 720);
        let whole = |zoom: f32| Camera::at(zoom, (0.0, 0.0)).target_size(screen);
        let mut camera = Camera::at(3.0, (240.0, 135.0));
        for ratio in [0.95, 0.9, 1.05] {
            camera.pinch(ratio, (0.0, 0.0), screen);
            camera.step(1.0 / 60.0, screen);
            assert_eq!(camera.covering_size(screen), whole(2.0));
        }
    }

    #[test]
    fn turning_the_wheel_back_and_forth_never_moves_the_view() {
        let screen = (1280, 720);
        let point = (700.0, 450.0);
        let mut camera = Camera::at(1.0, (240.3, 135.7));
        let start = camera.center;
        for _ in 0..5 {
            camera.zoom_by(1, point, screen);
            settle(&mut camera, screen, 60);
            for _ in 0..9 {
                camera.zoom_by(-1, point, screen);
                zoom_steps(&mut camera, 60, 5);
            }
            settle(&mut camera, screen, 60);
        }
        assert_eq!(camera.zoom, 1.0);
        let moved = (camera.center.0 - start.0, camera.center.1 - start.1);
        assert!(moved.0.abs() < 0.01 && moved.1.abs() < 0.01, "{moved:?}");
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
