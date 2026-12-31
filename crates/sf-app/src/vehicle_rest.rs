use sf_core::IRect;
use sf_sim::{Material, World};

pub const LEAN_DEGREES_PER_SECOND: f32 = 120.0;
pub const SINK_CELLS_PER_SECOND: f32 = 24.0;
const LEAN_END_COLUMNS: i32 = 5;
const LEAN_REACH: i32 = 24;
const LEAN_VOID_DEGREES: f32 = 25.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rest {
    pub lean: f32,
    pub sink: f32,
}

pub fn ground_rest(world: &World, rect: IRect, max_lean: f32) -> Rest {
    let floor = rect.max_y + 1;
    let gap = |x: i32| {
        (0..LEAN_REACH)
            .find(|&down| {
                world.is_blocking(x, floor + down)
                    && world.material(x, floor + down) != Material::Leaves
            })
            .unwrap_or(LEAN_REACH) as f32
    };
    let under =
        |from: i32| (from..from + LEAN_END_COLUMNS).map(gap).sum::<f32>() / LEAN_END_COLUMNS as f32;
    let right_end = rect.max_x + 1 - LEAN_END_COLUMNS;
    let over_void = [rect.min_x, right_end]
        .into_iter()
        .any(|from| (from..from + LEAN_END_COLUMNS).any(|x| gap(x) >= LEAN_REACH as f32));
    let max_lean = if over_void {
        max_lean.min(LEAN_VOID_DEGREES)
    } else {
        max_lean
    };
    let drop = under(right_end) - under(rect.min_x);
    let span = (right_end - rect.min_x) as f32;
    let lean = drop.atan2(span).to_degrees().clamp(-max_lean, max_lean);
    let slope = lean.to_radians().tan();
    let center = (rect.min_x + rect.width() / 2) as f32;
    let sink = (rect.min_x..=rect.max_x)
        .map(|x| gap(x) - slope * (x as f32 + 0.5 - center))
        .fold(f32::INFINITY, f32::min)
        .max(0.0);
    Rest { lean, sink }
}

fn toward(from: f32, to: f32, step: f32) -> f32 {
    from + (to - from).clamp(-step, step)
}

fn eased(shown: Rest, target: Rest, dt: f32) -> Rest {
    Rest {
        lean: toward(shown.lean, target.lean, LEAN_DEGREES_PER_SECOND * dt),
        sink: toward(shown.sink, target.sink, SINK_CELLS_PER_SECOND * dt),
    }
}

#[derive(Default)]
pub struct VehicleRests {
    shown: Vec<(u8, Rest)>,
}

impl VehicleRests {
    pub fn settle(&mut self, targets: impl IntoIterator<Item = (u8, Rest)>, dt: f32, smooth: bool) {
        let dt = dt.max(0.0);
        self.shown = targets
            .into_iter()
            .map(|(id, target)| match self.of(id) {
                Some(shown) if smooth => (id, eased(shown, target, dt)),
                _ => (id, target),
            })
            .collect();
    }

    pub fn of(&self, vehicle: u8) -> Option<Rest> {
        self.shown
            .iter()
            .find(|&&(id, _)| id == vehicle)
            .map(|&(_, rest)| rest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vehicle_view::LEAN_MAX_DEGREES;
    use sf_game::{BORER_WIDTH, TANK_WIDTH};

    const FLOOR: i32 = 60;

    fn ground(surface: impl Fn(i32) -> i32) -> World {
        let mut world = World::new(120, 100, 1);
        for x in 0..120 {
            for y in surface(x)..100 {
                world.place(x, y, Material::Rock);
            }
        }
        world
    }

    fn resting(world: &World) -> IRect {
        parked(world, 24)
    }

    fn parked(world: &World, width: i32) -> IRect {
        let bottom = (40..40 + width)
            .flat_map(|x| (0..100).find(|&y| world.is_blocking(x, y)))
            .min()
            .unwrap_or(FLOOR)
            - 1;
        IRect::from_pos_size(40, bottom - 12, width, 13)
    }

    fn tracks_gap(world: &World, rect: IRect, rest: Rest, x: i32) -> f32 {
        let floor = rect.max_y + 1;
        let surface = (floor..100)
            .find(|&y| world.is_blocking(x, y))
            .unwrap_or(100);
        let line = floor as f32
            + rest.sink
            + rest.lean.to_radians().tan()
                * (x as f32 + 0.5 - (rect.min_x + rect.width() / 2) as f32);
        surface as f32 - line
    }

    #[test]
    fn a_tank_on_flat_ground_stays_level() {
        let world = ground(|_| FLOOR);
        let rest = ground_rest(&world, resting(&world), 25.0);
        assert_eq!(rest, Rest::default());
    }

    #[test]
    fn a_tank_on_a_slope_touches_it_everywhere() {
        touches_every_slope(TANK_WIDTH);
    }

    #[test]
    fn a_borer_on_a_slope_touches_it_everywhere() {
        touches_every_slope(BORER_WIDTH);
    }

    fn touches_every_slope(width: i32) {
        for degrees in [10.0_f32, 20.0, 30.0, 40.0] {
            let slope = degrees.to_radians().tan();
            for side in [1.0, -1.0] {
                let world = ground(|x| {
                    (FLOOR as f32 + side * slope * (x as f32 + 0.5 - 52.0)).round() as i32
                });
                let rect = parked(&world, width);
                let rest = ground_rest(&world, rect, LEAN_MAX_DEGREES);
                assert!((rest.lean - side * degrees).abs() < 2.0, "{rest:?}");
                for x in rect.min_x..=rect.max_x {
                    let gap = tracks_gap(&world, rect, rest, x);
                    assert!(gap.abs() < 1.0, "{degrees} {x} {gap} {rest:?}");
                }
            }
        }
    }

    #[test]
    fn a_bump_under_the_middle_holds_the_tank() {
        let world = ground(|x| {
            if (50..54).contains(&x) {
                FLOOR - 4
            } else {
                FLOOR
            }
        });
        assert_eq!(ground_rest(&world, resting(&world), 25.0).sink, 0.0);
    }

    #[test]
    fn a_tank_on_a_cliff_edge_touches_it() {
        let world = ground(|x| if x < 52 { FLOOR } else { 100 });
        let rect = resting(&world);
        let rest = ground_rest(&world, rect, LEAN_MAX_DEGREES);
        assert_eq!(rest.lean, 25.0);
        assert_eq!(ground_rest(&world, rect, 12.0).lean, 12.0);
        assert!(tracks_gap(&world, rect, rest, 51).abs() < 1.0, "{rest:?}");
    }

    #[test]
    fn the_lean_follows_the_ground_and_stops_at_its_limit() {
        let rising = ground(|x| FLOOR - (x - 52) / 4);
        let up = ground_rest(&rising, resting(&rising), 25.0).lean;
        assert!(up < -10.0 && up > -18.0, "{up}");
        let steep = ground(|x| FLOOR - (x - 52).max(-4));
        assert_eq!(ground_rest(&steep, resting(&steep), 25.0).lean, -25.0);
        assert_eq!(ground_rest(&steep, resting(&steep), 12.0).lean, -12.0);
    }

    #[test]
    fn leaves_do_not_hold_the_tracks() {
        let mut world = ground(|_| FLOOR);
        let rect = resting(&world);
        for x in 40..64 {
            world.place(x, FLOOR, Material::Leaves);
        }
        assert_eq!(ground_rest(&world, rect, 25.0).sink, 1.0);
    }

    #[test]
    fn the_shown_rest_moves_no_faster_than_its_limits() {
        let mut shown = Rest::default();
        let target = Rest {
            lean: -25.0,
            sink: 6.0,
        };
        let dt = 0.1;
        shown = eased(shown, target, dt);
        assert_eq!(shown.lean, -LEAN_DEGREES_PER_SECOND * dt);
        assert_eq!(shown.sink, SINK_CELLS_PER_SECOND * dt);
        for _ in 0..10 {
            shown = eased(shown, target, dt);
        }
        assert_eq!(shown, target);
    }

    #[test]
    fn rests_follow_their_vehicles_and_forget_the_gone_ones() {
        let flat = ground(|_| FLOOR);
        let tilted = Rest {
            lean: 10.0,
            sink: 2.0,
        };
        let mut rests = VehicleRests::default();
        rests.settle([(3, tilted)], 0.1, false);
        assert_eq!(rests.of(3), Some(tilted));
        rests.settle([(3, ground_rest(&flat, resting(&flat), 25.0))], 0.05, true);
        assert_eq!(rests.of(3).map(|rest| rest.sink), Some(2.0 - 1.2));
        rests.settle([], 0.1, true);
        assert_eq!(rests.of(3), None);
    }
}
