use crate::camera::Camera;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoomSource {
    Wheel,
    Keys,
}

pub fn zoom_camera(
    camera: &mut Camera,
    steps: i32,
    source: ZoomSource,
    cursor: (f32, f32),
    screen: (i32, i32),
) -> bool {
    if steps == 0 {
        return false;
    }
    match source {
        ZoomSource::Wheel => {
            camera.zoom_by(steps, cursor, screen);
            true
        }
        ZoomSource::Keys => {
            let middle = (screen.0 as f32 / 2.0, screen.1 as f32 / 2.0);
            camera.zoom_by(steps, middle, screen);
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: (i32, i32) = (1280, 720);

    fn settle(camera: &mut Camera) {
        for _ in 0..600 {
            camera.step(1.0 / 60.0, SCREEN);
        }
    }

    fn close(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 0.6 && (a.1 - b.1).abs() < 0.6
    }

    #[test]
    fn wheel_keeps_the_cell_under_the_cursor_in_place() {
        let mut camera = Camera::at(2.0, (300.0, 200.0));
        let cursor = (900.0, 200.0);
        let before = camera.screen_to_cell(cursor, SCREEN);
        assert!(zoom_camera(
            &mut camera,
            1,
            ZoomSource::Wheel,
            cursor,
            SCREEN
        ));
        settle(&mut camera);
        assert_eq!(camera.zoom, 3.0);
        assert!(close(camera.screen_to_cell(cursor, SCREEN), before));
        assert_ne!(camera.center, (300.0, 200.0));
    }

    #[test]
    fn wheel_zoom_out_also_stays_under_the_cursor() {
        let mut camera = Camera::at(4.0, (300.0, 200.0));
        let cursor = (100.0, 600.0);
        let before = camera.screen_to_cell(cursor, SCREEN);
        zoom_camera(&mut camera, -1, ZoomSource::Wheel, cursor, SCREEN);
        settle(&mut camera);
        assert_eq!(camera.zoom, 3.0);
        assert!(close(camera.screen_to_cell(cursor, SCREEN), before));
    }

    #[test]
    fn keys_zoom_around_the_screen_center_and_keep_following() {
        let mut camera = Camera::at(2.0, (300.0, 200.0));
        let cursor = (900.0, 200.0);
        assert!(!zoom_camera(
            &mut camera,
            1,
            ZoomSource::Keys,
            cursor,
            SCREEN
        ));
        settle(&mut camera);
        assert_eq!(camera.zoom, 3.0);
        assert!(close(camera.center, (300.0, 200.0)));
    }

    #[test]
    fn no_step_changes_nothing() {
        let mut camera = Camera::at(2.0, (300.0, 200.0));
        let before = camera;
        assert!(!zoom_camera(
            &mut camera,
            0,
            ZoomSource::Wheel,
            (10.0, 10.0),
            SCREEN
        ));
        assert_eq!(camera, before);
    }
}
