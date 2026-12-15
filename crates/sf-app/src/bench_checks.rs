use crate::anim::{Easing, Tween};
use crate::camera::{Camera, PanMotion};
use crate::hud_anim::{BarAnim, HudAnim};
use crate::reveal::{Reveal, RevealStyle, screen_fade_alpha};
use serde::Serialize;

pub const SLOW_FPS: f32 = 30.0;
pub const FAST_FPS: f32 = 144.0;
pub const TOLERANCE: f32 = 0.1;
const REACHED: f32 = 0.9;
const GIVE_UP_SECONDS: f32 = 10.0;
const SCREEN: (i32, i32) = (1280, 720);

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DurationCheck {
    pub name: &'static str,
    pub seconds_at_30: f32,
    pub seconds_at_144: f32,
    pub within_tolerance: bool,
}

pub fn reach_time(fps: f32, mut progress: impl FnMut(f32) -> f32) -> f32 {
    let step = 1.0 / fps;
    let mut elapsed = 0.0;
    let mut previous = 0.0;
    while elapsed < GIVE_UP_SECONDS {
        let value = progress(step);
        elapsed += step;
        if value >= REACHED {
            let share = (REACHED - previous) / (value - previous).max(f32::EPSILON);
            return elapsed - step + step * share;
        }
        previous = value;
    }
    GIVE_UP_SECONDS
}

fn check(name: &'static str, mut progress: impl FnMut(f32) -> f32 + Clone) -> DurationCheck {
    let seconds_at_30 = reach_time(SLOW_FPS, progress.clone());
    let seconds_at_144 = reach_time(FAST_FPS, &mut progress);
    let longest = seconds_at_30.max(seconds_at_144);
    DurationCheck {
        name,
        seconds_at_30,
        seconds_at_144,
        within_tolerance: (seconds_at_30 - seconds_at_144).abs() <= longest * TOLERANCE,
    }
}

fn screen_fade() -> impl FnMut(f32) -> f32 + Clone {
    let mut age = 0.0;
    move |dt| {
        age += dt;
        1.0 - screen_fade_alpha(age)
    }
}

fn row_reveal() -> impl FnMut(f32) -> f32 + Clone {
    let mut age = 0.0;
    move |dt| {
        age += dt;
        Reveal {
            age,
            stagger: 0.0,
            style: RevealStyle::Cubic,
        }
        .row(0, 1)
        .alpha
    }
}

fn tween() -> impl FnMut(f32) -> f32 + Clone {
    let mut tween = Tween::new(0.0, 1.0, 0.3, Easing::OutCubic);
    move |dt| {
        tween.advance(dt);
        tween.value()
    }
}

fn health_bar() -> impl FnMut(f32) -> f32 + Clone {
    let mut bar = BarAnim::at(100.0);
    move |dt| {
        bar.update(0.0, dt);
        (100.0 - bar.shown()) / 100.0
    }
}

fn health_trail() -> impl FnMut(f32) -> f32 + Clone {
    let mut bar = BarAnim::at(100.0);
    bar.update(0.0, 0.0);
    move |dt| {
        bar.update(0.0, dt);
        (100.0 - bar.trail()) / 100.0
    }
}

fn weapon_menu() -> impl FnMut(f32) -> f32 + Clone {
    let mut hud = HudAnim::new();
    hud.update(0.0, &[], 0, false, true);
    move |dt| {
        hud.update(dt, &[], 0, false, true);
        hud.menu_progress()
    }
}

fn camera_zoom() -> impl FnMut(f32) -> f32 + Clone {
    let mut camera = Camera::at(1.0, (100.0, 100.0));
    camera.zoom_by(1, (640.0, 360.0), SCREEN);
    move |dt| {
        camera.step(dt, SCREEN);
        camera.zoom - 1.0
    }
}

fn camera_glide() -> impl FnMut(f32) -> f32 + Clone {
    let mut camera = Camera::at(2.0, (0.0, 0.0));
    camera.glide_to((100.0, 0.0), 2);
    move |dt| {
        camera.step(dt, SCREEN);
        camera.center.0 / 100.0
    }
}

fn keyboard_pan() -> impl FnMut(f32) -> f32 + Clone {
    let mut pan = PanMotion::default();
    move |dt| pan.advance((1.0, 0.0), dt).0 / dt / 240.0
}

pub fn animation_checks() -> Vec<DurationCheck> {
    vec![
        check("fondu d'ecran", screen_fade()),
        check("apparition des lignes", row_reveal()),
        check("interpolation", tween()),
        check("barre de vie", health_bar()),
        check("traine de la barre", health_trail()),
        check("menu des armes", weapon_menu()),
        check("zoom de la camera", camera_zoom()),
        check("glissement de la camera", camera_glide()),
        check("deplacement au clavier", keyboard_pan()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reach_time_interpolates_inside_the_frame() {
        let mut elapsed = 0.0;
        let time = reach_time(10.0, |dt| {
            elapsed += dt;
            elapsed
        });
        assert!((time - REACHED).abs() < 1e-4);
    }

    #[test]
    fn reach_time_gives_up_on_motion_that_never_ends() {
        assert_eq!(reach_time(60.0, |_| 0.0), GIVE_UP_SECONDS);
    }

    #[test]
    fn every_animation_lasts_the_same_at_30_and_144_fps() {
        for check in animation_checks() {
            assert!(check.seconds_at_30 < GIVE_UP_SECONDS, "{}", check.name);
            assert!(
                check.within_tolerance,
                "{} : {:.3} s a 30, {:.3} s a 144",
                check.name, check.seconds_at_30, check.seconds_at_144
            );
        }
    }
}
