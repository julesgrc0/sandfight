use crate::battle_view::{
    Anchors, BattleView, Placement, WorldFrame, draw_range_ring, hp_label_rect, place_text,
};
use crate::building_fx::barrel_angle;
use crate::effects::Struck;
use crate::gfx::{color, draw_segment, faded};
use crate::layout::Rect as ViewRect;
use crate::sprites::building_sprite;
use crate::staging::unfold_height;
use crate::theme::theme;
use crate::ui::UiResources;
use raylib::prelude::*;
use sf_core::{IRect, IVec2, hash32};
use sf_game::{Building, BuildingKind, Facing};

const BARREL_CELLS: f32 = 6.0;
const BARREL_THICKNESS: f32 = 1.6;
pub(crate) const PIVOT_ROW: f32 = 3.5;
const BAR_HEIGHT_CELLS: f32 = 1.0;
const STOCK_GAP_CELLS: f32 = 0.6;
const BLADE_TICKS: u64 = 4;
const BLADE_FRAMES: u64 = 3;
const STREAK_LANES: i32 = 6;
const STREAKS_PER_LANE: i32 = 2;
const STREAK_CELLS: i32 = 6;
const STREAK_THICKNESS: f32 = 0.5;
const STREAK_ALPHA: f32 = 0.35;

pub(crate) fn wind_streaks(zone: IRect, facing: Facing, tick: u64) -> Vec<(IVec2, i32)> {
    if zone.is_empty() {
        return Vec::new();
    }
    let width = zone.width();
    let travel = (tick % width as u64) as i32;
    (0..STREAK_LANES * STREAKS_PER_LANE)
        .map(|index| {
            let lane = index % STREAK_LANES;
            let start = hash32(index as u32, lane as u32, 7) % width as u32;
            let along = (start as i32 + travel) % width;
            let length = STREAK_CELLS.min(width - along);
            let x = match facing {
                Facing::Right => zone.min_x + along,
                Facing::Left => zone.max_x - along - length + 1,
            };
            let y = zone.min_y + (2 * lane + 1) * zone.height() / (2 * STREAK_LANES);
            (IVec2 { x, y }, length)
        })
        .collect()
}

pub(crate) fn barrel_line(building: &Building, angle: f32) -> ((f32, f32), (f32, f32)) {
    let center = building.center();
    let pivot = (center.x as f32 + 0.5, building.pos.y as f32 + PIVOT_ROW);
    let tip = (
        pivot.0 + angle.cos() * BARREL_CELLS,
        pivot.1 + angle.sin() * BARREL_CELLS,
    );
    (pivot, tip)
}

impl BattleView {
    pub(crate) fn draw_buildings(
        &self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        frame: &WorldFrame,
        (labels, anchors): (&mut Vec<ViewRect>, &mut Anchors),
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
            let spins = building.kind == BuildingKind::Fan && frame.animations;
            let placement = Placement {
                team: self.team_index(player),
                frame: if spins {
                    (game.tick() / BLADE_TICKS % BLADE_FRAMES) as usize
                } else {
                    0
                },
                at: origin,
                zoom,
                mirrored: building.facing == Facing::Left,
            };
            if let Some(progress) = frame.effects.staging().unfolding(building.id) {
                self.draw_rising(d, id, &placement, unfold_height(progress));
                continue;
            }
            self.draw_sprite(d, id, &placement);
            if building.kind == BuildingKind::Turret {
                let angle = barrel_angle(frame, building);
                let (pivot, tip) = barrel_line(building, angle);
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
            }
            if building.kind == BuildingKind::Fan {
                let tint = color(faded(theme().text, STREAK_ALPHA));
                let tick = if frame.animations { game.tick() } else { 0 };
                let zone = building.wind_zone(game.world());
                for (from, length) in wind_streaks(zone, building.facing, tick) {
                    let row = from.y as f32 + 0.5;
                    draw_segment(
                        d,
                        on_screen((from.x as f32, row)),
                        on_screen(((from.x + length) as f32, row)),
                        (STREAK_THICKNESS * zoom).max(1.0),
                        tint,
                    );
                }
            }
            let scale = frame.scale.max(1);
            let gap = zoom.round() as i32;
            let width = (building.rect().width() as f32 * zoom).round() as i32;
            let bar = (BAR_HEIGHT_CELLS * zoom).round().max(2.0) as i32;
            let top = origin.1 - 2 * bar;
            d.draw_rectangle(origin.0, top, width, bar, color(theme().background));
            let filled = width * building.hp.max(0) / building.kind.max_hp().max(1);
            d.draw_rectangle(origin.0, top, filled, bar, color(self.team_color(player)));
            let mut roof = top;
            if building.kind == BuildingKind::Tesla {
                draw_range_ring(d, (building.center(), building.radius()), zoom, to_screen);
            }
            let stocked = building.kind == BuildingKind::Interceptor;
            if stocked {
                draw_range_ring(d, (building.center(), building.radius()), zoom, to_screen);
                roof = stock_top(building, top, width, zoom);
            }
            let count = if building.kind.lifetime() > 0 {
                u16::from(building.turns_left)
            } else {
                building.charges
            };
            let counter = (!stocked).then(|| (count.to_string(), theme().text));
            let mut stocked_top = stocked.then_some(roof);
            let mut health = true;
            for (text, tint) in
                std::iter::once((building.hp.to_string(), self.team_color(player))).chain(counter)
            {
                let size = (ui.text_width(&text, scale), ui.text_size(scale));
                let wanted = hp_label_rect((origin.0, roof), width, None, size, gap);
                let label = place_text(labels, wanted, scale);
                if let Some(stock) = stocked_top.take() {
                    let lift = wanted.y - label.y;
                    draw_stock(d, building, (origin.0, top - lift), width, zoom);
                    labels.push(ViewRect {
                        x: origin.0,
                        y: stock - lift,
                        w: width,
                        h: top - stock,
                    });
                }
                if health {
                    let target = Struck::Building(building.id);
                    anchors.push((target, label, wanted.y - label.y));
                    health = false;
                }
                self.draw_tag(d, ui, &text, (label.x, label.y), tint, scale);
                roof = label.y;
            }
        }
    }
}

fn stock_slot(building: &Building, width: i32, zoom: f32) -> (i32, i32, i32) {
    let slots = i32::from(building.kind.max_charges()).max(1);
    let gap = (STOCK_GAP_CELLS * zoom).round().max(1.0) as i32;
    let slot = ((width - gap * (slots - 1)) / slots).max(2);
    (slots, gap, slot)
}

fn stock_top(building: &Building, top: i32, width: i32, zoom: f32) -> i32 {
    let (_, gap, slot) = stock_slot(building, width, zoom);
    top - (2 * slot).max(4) - gap
}

fn draw_stock(
    d: &mut impl RaylibDraw,
    building: &Building,
    (left, top): (i32, i32),
    width: i32,
    zoom: f32,
) {
    let (slots, gap, slot) = stock_slot(building, width, zoom);
    let tall = (2 * slot).max(4);
    let y = stock_top(building, top, width, zoom);
    for index in 0..slots {
        let x = left + index * (slot + gap);
        let tint = if index < i32::from(building.charges) {
            theme().accent
        } else {
            theme().background
        };
        d.draw_rectangle(x, y + slot / 2, slot, tall - slot / 2, color(tint));
        d.draw_rectangle(x + slot / 4, y, (slot / 2).max(1), slot / 2, color(tint));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
            aim: None,
            charge: 0,
            shots: Vec::new(),
        }
    }

    #[test]
    fn the_streaks_stay_in_the_zone_and_drift_downwind() {
        let zone = IRect::new(10, 20, 79, 40);
        for facing in [Facing::Right, Facing::Left] {
            for tick in 0..200 {
                for (from, length) in wind_streaks(zone, facing, tick) {
                    assert!(zone.contains(from.x, from.y));
                    assert!(zone.contains(from.x + length - 1, from.y));
                }
            }
        }
        let first = wind_streaks(zone, Facing::Right, 0)[0].0;
        let later = wind_streaks(zone, Facing::Right, 1)[0].0;
        assert_eq!((later.x - first.x).rem_euclid(zone.width()), 1);
        assert!(wind_streaks(IRect::EMPTY, Facing::Left, 0).is_empty());
    }

    #[test]
    fn the_barrel_points_where_it_is_turned() {
        let (pivot, right) = barrel_line(&turret(Facing::Right), 0.0);
        assert_eq!(right, (pivot.0 + BARREL_CELLS, pivot.1));
        let (_, down) = barrel_line(&turret(Facing::Left), std::f32::consts::FRAC_PI_2);
        assert!((down.0 - pivot.0).abs() < 0.1);
        assert!(down.1 > pivot.1 + BARREL_CELLS - 0.1);
    }
}
