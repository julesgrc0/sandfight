use super::*;
use crate::staging::Staging;

impl BattleView {
    pub(super) fn draw_waves(
        &self,
        d: &mut impl RaylibDraw,
        staging: &Staging,
        zoom: f32,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        for (wave, look) in staging.waves() {
            let center = to_screen(wave.at);
            let tint = color(faded(wave.tint, look.alpha));
            let radius = look.radius * zoom;
            d.draw_circle_lines(center.0, center.1, radius, tint);
            d.draw_circle_lines(center.0, center.1, radius - 1.0, tint);
        }
    }
}
