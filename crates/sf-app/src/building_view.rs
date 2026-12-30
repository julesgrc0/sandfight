use crate::battle_view::{BattleView, Placement, WorldFrame, hp_label_rect, outlined};
use crate::gfx::{color, draw_segment};
use crate::layout::Rect as ViewRect;
use crate::sprites::building_sprite;
use crate::theme::theme;
use crate::ui::UiResources;
use raylib::prelude::*;
use sf_game::{Building, Facing};

const BARREL_CELLS: f32 = 6.0;
const BARREL_THICKNESS: f32 = 1.6;
const PIVOT_ROW: f32 = 3.5;
const BAR_HEIGHT_CELLS: f32 = 1.0;

pub(crate) fn barrel_line(
    building: &Building,
    aim: Option<(i32, i32)>,
) -> ((f32, f32), (f32, f32)) {
    let center = building.center();
    let pivot = (center.x as f32 + 0.5, building.pos.y as f32 + PIVOT_ROW);
    let toward = aim.map_or_else(
        || {
            let side = match building.facing {
                Facing::Right => 1.0,
                Facing::Left => -1.0,
            };
            (side, 0.0)
        },
        |(x, y)| (x as f32 + 0.5 - pivot.0, y as f32 + 0.5 - pivot.1),
    );
    let length = toward.0.hypot(toward.1).max(f32::EPSILON);
    let tip = (
        pivot.0 + toward.0 / length * BARREL_CELLS,
        pivot.1 + toward.1 / length * BARREL_CELLS,
    );
    (pivot, tip)
}

impl BattleView {
    pub(crate) fn draw_buildings(
        &self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        frame: &WorldFrame,
        labels: &mut Vec<ViewRect>,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        let game = frame.game;
        let zoom = frame.camera.zoom;
        let origin_of_world = to_screen((0, 0));
        let on_screen = |(x, y): (f32, f32)| {
            Vector2::new(
                origin_of_world.0 as f32 + x * zoom,
                origin_of_world.1 as f32 + y * zoom,
            )
        };
        for building in game.buildings() {
            let Some(id) = building_sprite(building.kind) else {
                continue;
            };
            let player = game
                .units()
                .get(usize::from(building.owner))
                .map_or(0, |owner| owner.player);
            let origin = to_screen((building.pos.x, building.pos.y));
            let placement = Placement {
                team: self.team_index(player),
                frame: 0,
                at: origin,
                zoom,
                mirrored: building.facing == Facing::Left,
            };
            self.draw_sprite(d, id, &placement);
            let (pivot, tip) = barrel_line(building, frame.effects.turret_aim(building.id));
            let outline = BARREL_THICKNESS * zoom + 2.0;
            let edge = color(theme().background);
            draw_segment(d, on_screen(pivot), on_screen(tip), outline, edge);
            draw_segment(
                d,
                on_screen(pivot),
                on_screen(tip),
                BARREL_THICKNESS * zoom,
                color(theme().text),
            );
            let scale = frame.scale.max(1);
            let gap = zoom.round() as i32;
            let width = (building.rect().width() as f32 * zoom).round() as i32;
            let bar = (BAR_HEIGHT_CELLS * zoom).round().max(2.0) as i32;
            let top = origin.1 - 2 * bar;
            d.draw_rectangle(origin.0, top, width, bar, color(theme().background));
            let filled = width * building.hp.max(0) / building.kind.max_hp().max(1);
            d.draw_rectangle(origin.0, top, filled, bar, color(self.team_color(player)));
            let mut roof = top;
            for (text, tint) in [
                (building.hp.to_string(), self.team_color(player)),
                (building.charges.to_string(), theme().text),
            ] {
                let size = (ui.text_width(&text, scale), ui.text_size(scale));
                let label = hp_label_rect((origin.0, roof), width, None, size, gap);
                labels.push(outlined(label, scale));
                self.draw_tag(d, ui, &text, (label.x, label.y), tint, scale);
                roof = label.y;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_core::IVec2;
    use sf_game::BuildingKind;

    fn turret(facing: Facing) -> Building {
        Building {
            id: 0,
            kind: BuildingKind::Turret,
            owner: 0,
            pos: IVec2 { x: 100, y: 50 },
            facing,
            hp: 60,
            charges: 80,
            turns_left: 0,
            clock: 0,
            alert: 0,
            grounded: true,
            struck: Vec::new(),
        }
    }

    #[test]
    fn the_barrel_follows_the_facing_until_it_has_shot() {
        let (pivot, right) = barrel_line(&turret(Facing::Right), None);
        let (_, left) = barrel_line(&turret(Facing::Left), None);
        assert_eq!(right, (pivot.0 + BARREL_CELLS, pivot.1));
        assert_eq!(left, (pivot.0 - BARREL_CELLS, pivot.1));
    }

    #[test]
    fn the_barrel_turns_toward_the_last_target() {
        let (pivot, tip) = barrel_line(&turret(Facing::Right), Some((105, 100)));
        assert!((tip.0 - pivot.0).abs() < 0.1);
        assert!(tip.1 > pivot.1 + BARREL_CELLS - 0.1);
    }
}
