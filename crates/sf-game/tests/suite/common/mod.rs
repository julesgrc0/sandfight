use sf_core::IVec2;
use sf_game::{BuildCanvas, GameSettings};
use sf_sim::Material;

pub fn painted_canvas(
    settings: &GameSettings,
    player_count: usize,
    index: usize,
    mat: Material,
) -> BuildCanvas {
    let mut canvas = BuildCanvas::new(settings, player_count, index, 1);
    let zone = canvas.zone();
    let y = (zone.min_y + zone.max_y) / 2;
    let from = IVec2 { x: zone.min_x, y };
    let to = IVec2 { x: zone.max_x, y };
    canvas.stroke(from, to, 3, mat);
    canvas
}
