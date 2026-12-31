use crate::battle_view::{
    BattleView, Pending, Placement, Tag, WorldFrame, draw_range_ring, hp_label_rect,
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
use sf_assets::{Rgba, SpriteId};
use sf_core::{IRect, IVec2, hash32};
use sf_game::{Building, BuildingKind, Facing};

const BARREL_CELLS: f32 = 11.0;
const BARREL_PIVOT: (f32, f32) = (1.0, 3.0);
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

struct BarrelPose {
    dest: Rectangle,
    origin: Vector2,
    degrees: f32,
    mirrored: bool,
}

fn barrel_pose(
    building: &Building,
    angle: f32,
    (left, top): (f32, f32),
    zoom: f32,
    (width, height): (f32, f32),
) -> BarrelPose {
    let ((x, y), _) = barrel_line(building, angle);
    let mirrored = angle.cos() < 0.0;
    let across = if mirrored {
        width - BARREL_PIVOT.0
    } else {
        BARREL_PIVOT.0
    };
    let degrees = if mirrored {
        angle.to_degrees() - 180.0
    } else {
        angle.to_degrees()
    };
    BarrelPose {
        dest: Rectangle::new(
            left + (x - building.pos.x as f32) * zoom,
            top + (y - building.pos.y as f32) * zoom,
            width * zoom,
            height * zoom,
        ),
        origin: Vector2::new(across * zoom, BARREL_PIVOT.1 * zoom),
        degrees,
        mirrored,
    }
}

impl BattleView {
    pub(crate) fn draw_buildings(
        &self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        frame: &WorldFrame,
        pending: &mut Vec<Pending>,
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
            if building.kind == BuildingKind::Turret {
                let barrel = &self.frames(SpriteId::BuildingTurretBarrel, placement.team)[0];
                let size = (barrel.width() as f32, barrel.height() as f32);
                let pose = barrel_pose(
                    building,
                    barrel_angle(frame, building),
                    (origin.0 as f32, origin.1 as f32),
                    zoom,
                    size,
                );
                barrel.draw_about(
                    d,
                    barrel.height(),
                    pose.dest,
                    (pose.origin, pose.degrees),
                    pose.mirrored,
                    Color::WHITE,
                );
            }
            self.draw_sprite(d, id, &placement);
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
            let scale = frame.label_scale;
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
            let tag = |text: String, roof: i32, air: i32, tint: Rgba| {
                let size = (ui.text_width(&text, scale), ui.text_size(scale));
                let rect = hp_label_rect((origin.0, roof), width, None, size, air);
                Tag { text, rect, tint }
            };
            let number = tag(building.hp.to_string(), roof, gap, self.team_color(player));
            let above = counter.map(|(text, tint)| {
                let air = gap.max(2 * scale);
                tag(text, number.rect.y, air, tint)
            });
            pending.push(Pending {
                target: Struck::Building(building.id),
                number,
                above,
                marker: None,
                aim: frame
                    .sight
                    .as_ref()
                    .filter(|sight| sight.aims_at(building.rect()))
                    .map(|_| (origin.0 + width / 2, (roof + top) / 2)),
                work: frame
                    .sight
                    .as_ref()
                    .filter(|sight| sight.owns(building.rect()))
                    .map(|_| building.rect()),
                stock: stocked.then_some(ViewRect {
                    x: origin.0,
                    y: roof,
                    w: width,
                    h: top - roof,
                }),
            });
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

pub(crate) fn draw_stock(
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

    fn muzzle_on_screen(pose: &BarrelPose, zoom: f32) -> (f32, f32) {
        let width = sf_assets::Catalog::load()
            .sprite(SpriteId::BuildingTurretBarrel)
            .width as f32;
        let tip = if pose.mirrored { 0.0 } else { width * zoom };
        let along = tip - pose.origin.x;
        let (sin, cos) = pose.degrees.to_radians().sin_cos();
        (pose.dest.x + along * cos, pose.dest.y + along * sin)
    }

    #[test]
    fn the_barrel_sprite_ends_at_the_muzzle() {
        let catalog = sf_assets::Catalog::load();
        let sprite = catalog.sprite(SpriteId::BuildingTurretBarrel);
        assert_eq!((BARREL_PIVOT, BARREL_CELLS), ((1.0, 3.0), 11.0));
        assert_eq!(sprite.width as f32 - BARREL_PIVOT.0, BARREL_CELLS);
        assert_eq!(2.0 * BARREL_PIVOT.1, sprite.height as f32);
    }

    #[test]
    fn the_drawn_barrel_follows_its_line_at_any_zoom() {
        let turret = turret(Facing::Right);
        for zoom in [1.0, 1.7, 3.0] {
            let origin = (40.0, 20.0);
            for step in 0..72 {
                let angle = step as f32 * std::f32::consts::TAU / 72.0;
                let (pivot, tip) = barrel_line(&turret, angle);
                let pose = barrel_pose(&turret, angle, origin, zoom, (12.0, 6.0));
                let held = |(x, y): (f32, f32)| {
                    (
                        origin.0 + (x - turret.pos.x as f32) * zoom,
                        origin.1 + (y - turret.pos.y as f32) * zoom,
                    )
                };
                let (at, muzzle) = (held(pivot), held(tip));
                assert!((pose.dest.x - at.0).abs() < 1e-3 && (pose.dest.y - at.1).abs() < 1e-3);
                let drawn = muzzle_on_screen(&pose, zoom);
                let off = (drawn.0 - muzzle.0).hypot(drawn.1 - muzzle.1);
                assert!(off < 1e-2, "{angle} {zoom} {off}");
            }
        }
    }

    #[test]
    fn the_barrel_keeps_its_light_on_top() {
        let turret = turret(Facing::Right);
        let pose =
            |degrees: f32| barrel_pose(&turret, degrees.to_radians(), (0.0, 0.0), 1.0, (12.0, 6.0));
        for degrees in [-80.0, 0.0, 45.0, 80.0] {
            assert!(!pose(degrees).mirrored, "{degrees}");
        }
        for degrees in [100.0, 180.0, 260.0, -100.0] {
            assert!(pose(degrees).mirrored, "{degrees}");
        }
        assert_eq!(pose(180.0).degrees.rem_euclid(360.0), 0.0);
    }
}
