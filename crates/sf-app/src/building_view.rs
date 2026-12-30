use crate::battle_view::{
    BattleView, Placement, WorldFrame, draw_range_ring, hp_label_rect, outlined,
};
use crate::gfx::{color, draw_segment, faded};
use crate::layout::Rect as ViewRect;
use crate::lightning::{arc_points, arc_seed};
use crate::sprites::building_sprite;
use crate::theme::theme;
use crate::ui::UiResources;
use raylib::prelude::*;
use sf_assets::palette_color;
use sf_core::{IRect, IVec2, hash32};
use sf_game::tuning::INTERCEPT_TICKS;
use sf_game::{Building, BuildingKind, Facing, Game, Hunt, Phase};

const BARREL_CELLS: f32 = 6.0;
const BARREL_THICKNESS: f32 = 1.6;
const PIVOT_ROW: f32 = 3.5;
const BAR_HEIGHT_CELLS: f32 = 1.0;
const TRAIL_THICKNESS: f32 = 0.8;
const MISSILE_THICKNESS: f32 = 2.0;
const MISSILE_LENGTH: f32 = 4.0;
const STOCK_GAP_CELLS: f32 = 0.6;
const BALL_ROW: f32 = 3.0;
const ARC_HALO: f32 = 1.4;
const ARC_CORE: f32 = 0.5;
const SPARK_RARITY: u32 = 4;
const SPARK_REACH: f32 = 2.0;
const GROUND_STRIKE_TICKS: u64 = 24;
const GROUND_STRIKE_RARITY: u32 = 3;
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

pub(crate) struct Flight {
    pub(crate) launch: (f32, f32),
    pub(crate) tail: (f32, f32),
    pub(crate) head: (f32, f32),
}

pub(crate) fn missile_flight(building: &Building, hunt: Hunt, target: IVec2) -> Flight {
    let launch = (building.center().x as f32 + 0.5, building.pos.y as f32);
    let end = (target.x as f32 + 0.5, target.y as f32 + 0.5);
    let flown = (INTERCEPT_TICKS + 1).saturating_sub(hunt.ticks) as f32 / INTERCEPT_TICKS as f32;
    let toward = (end.0 - launch.0, end.1 - launch.1);
    let length = toward.0.hypot(toward.1).max(f32::EPSILON);
    let head = (launch.0 + toward.0 * flown, launch.1 + toward.1 * flown);
    let back = MISSILE_LENGTH.min(length * flown);
    Flight {
        launch,
        tail: (
            head.0 - toward.0 / length * back,
            head.1 - toward.1 / length * back,
        ),
        head,
    }
}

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
            self.draw_sprite(d, id, &placement);
            if building.kind == BuildingKind::Turret {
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
                roof = draw_stock(d, building, (origin.0, top), width, zoom);
            }
            let count = if building.kind.lifetime() > 0 {
                u16::from(building.turns_left)
            } else {
                building.charges
            };
            let counter = (!stocked).then(|| (count.to_string(), theme().text));
            for (text, tint) in
                std::iter::once((building.hp.to_string(), self.team_color(player))).chain(counter)
            {
                let size = (ui.text_width(&text, scale), ui.text_size(scale));
                let label = hp_label_rect((origin.0, roof), width, None, size, gap);
                labels.push(outlined(label, scale));
                self.draw_tag(d, ui, &text, (label.x, label.y), tint, scale);
                roof = label.y;
            }
        }
        self.draw_currents(d, frame, &on_screen);
        for projectile in game.projectiles() {
            let Some(hunt) = projectile.hunted else {
                continue;
            };
            let Some(tower) = game
                .buildings()
                .iter()
                .find(|building| building.id == hunt.building)
            else {
                continue;
            };
            let flight = missile_flight(tower, hunt, projectile.pos.floor());
            let trail = TRAIL_THICKNESS * zoom;
            let body = MISSILE_THICKNESS * zoom;
            let smoke = color(theme().text_dim);
            draw_segment(
                d,
                on_screen(flight.launch),
                on_screen(flight.tail),
                trail,
                smoke,
            );
            let edge = color(theme().background);
            let fire = color(theme().accent);
            draw_segment(
                d,
                on_screen(flight.tail),
                on_screen(flight.head),
                body + 2.0,
                edge,
            );
            draw_segment(
                d,
                on_screen(flight.tail),
                on_screen(flight.head),
                body,
                fire,
            );
        }
    }
}

impl BattleView {
    fn draw_currents(
        &self,
        d: &mut impl RaylibDraw,
        frame: &WorldFrame,
        on_screen: &impl Fn((f32, f32)) -> Vector2,
    ) {
        let game = frame.game;
        let zoom = frame.camera.zoom;
        let seed = arc_seed(game.tick(), frame.animations);
        for tower in game.buildings() {
            if tower.kind != BuildingKind::Tesla {
                continue;
            }
            let ball = tesla_ball(tower);
            let victims = game
                .units()
                .iter()
                .filter(|unit| unit.alive && unit.shocked() && tower.struck.contains(&unit.id));
            for unit in victims {
                let center = unit.center();
                let to = (center.x as f32 + 0.5, center.y as f32 + 0.5);
                let arc = arc_points(ball, to, seed ^ u32::from(unit.id));
                draw_arc(d, &arc, zoom, on_screen);
            }
            if let Some(to) = ground_strike(game, tower).filter(|_| frame.animations) {
                draw_arc(d, &arc_points(ball, to, seed), zoom, on_screen);
            }
        }
        for cells in frame.effects.live_water() {
            for (index, cell) in cells.iter().enumerate() {
                let draw = hash32(seed, index as u32, 0);
                if !draw.is_multiple_of(SPARK_RARITY) {
                    continue;
                }
                let from = (cell.x as f32 + 0.5, cell.y as f32);
                let lean = if draw & 4 == 0 {
                    -SPARK_REACH
                } else {
                    SPARK_REACH
                };
                let to = (from.0 + lean, from.1 - 1.0);
                draw_arc(
                    d,
                    &[from, (from.0, from.1 - SPARK_REACH), to],
                    zoom,
                    on_screen,
                );
            }
        }
    }
}

fn tesla_ball(tower: &Building) -> (f32, f32) {
    (tower.center().x as f32 + 0.5, tower.pos.y as f32 + BALL_ROW)
}

fn ground_strike(game: &Game, tower: &Building) -> Option<(f32, f32)> {
    let fighting = matches!(game.phase(), Phase::Action | Phase::Retreat);
    let beat = (game.tick() / GROUND_STRIKE_TICKS) as u32;
    let id = u32::from(tower.id);
    if !fighting || !hash32(beat, id, 1).is_multiple_of(GROUND_STRIKE_RARITY) {
        return None;
    }
    let reach = tower.radius();
    let x = tower.center().x - reach + (hash32(beat, id, 2) % (2 * reach as u32 + 1)) as i32;
    let world = game.world();
    (tower.pos.y..=tower.center().y + reach)
        .find(|&y| world.in_bounds(x, y) && world.is_blocking(x, y))
        .map(|y| (x as f32 + 0.5, y as f32))
}

fn draw_arc(
    d: &mut impl RaylibDraw,
    points: &[(f32, f32)],
    zoom: f32,
    on_screen: &impl Fn((f32, f32)) -> Vector2,
) {
    for (key, thickness) in [('v', ARC_HALO), ('w', ARC_CORE)] {
        let Some(tint) = palette_color(key) else {
            continue;
        };
        for pair in points.windows(2) {
            let (from, to) = (on_screen(pair[0]), on_screen(pair[1]));
            draw_segment(d, from, to, (thickness * zoom).max(1.0), color(tint));
        }
    }
}

fn draw_stock(
    d: &mut impl RaylibDraw,
    building: &Building,
    (left, top): (i32, i32),
    width: i32,
    zoom: f32,
) -> i32 {
    let slots = i32::from(building.kind.max_charges()).max(1);
    let gap = (STOCK_GAP_CELLS * zoom).round().max(1.0) as i32;
    let slot = ((width - gap * (slots - 1)) / slots).max(2);
    let tall = (2 * slot).max(4);
    let y = top - tall - gap;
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
    y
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
    fn the_missile_leaves_the_tower_and_reaches_its_prey() {
        let tower = turret(Facing::Right);
        let hunt = |ticks| Hunt { building: 0, ticks };
        let prey = IVec2 { x: 105, y: 0 };
        let launch = missile_flight(&tower, hunt(INTERCEPT_TICKS), prey);
        let close = missile_flight(&tower, hunt(1), prey);
        assert_eq!(launch.launch, (105.5, 50.0));
        assert!(launch.head.1 > close.head.1);
        assert_eq!(close.head, (105.5, 0.5));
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
