use crate::aim_guide::{gauge_rects, power_percent};
use crate::battle_view::{place_near, world_text_scale};
use crate::layout::Rect as ViewRect;
use crate::sprites::{CROSSHAIR_DISTANCE, crosshair_cell};
use sf_core::{Angle, Fx, IVec2};
use sf_game::tutorial::{Course, PUPIL};
use sf_game::{Aiming, Facing, Game, GameEvent, POWER_TICKS, Phase, Unit, VehicleKind};

pub const READOUT_TICKS: u64 = 90;
const NOTCH_PERCENTS: [i32; 3] = [25, 50, 75];
pub(crate) const RING_HALF_CELLS: f32 = 3.5;
const SKY_CELLS: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sight {
    pub from: IVec2,
    pub degrees: i32,
    pub facing: Facing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Charge {
    pub power: u32,
    pub foot: IVec2,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Readout {
    pub sight: Option<Sight>,
    pub charge: Option<Charge>,
}

#[derive(Default)]
pub struct AimReadout {
    live: Option<Readout>,
    held: Option<(Readout, u64)>,
}

impl AimReadout {
    pub fn observe(&mut self, course: Option<&Course>, events: &[GameEvent], fire_held: bool) {
        let Some(game) = course.map(Course::game) else {
            *self = AimReadout::default();
            return;
        };
        let fired = events.iter().any(|event| {
            matches!(
                event,
                GameEvent::WeaponFired { unit: PUPIL, .. }
                    | GameEvent::VehicleFired { unit: PUPIL, .. }
            )
        });
        if let Some(mut shot) = self.live.filter(|_| fired) {
            if let Some(charge) = &mut shot.charge
                && fire_held
                && charge.power + 1 == POWER_TICKS
            {
                charge.power = POWER_TICKS;
            }
            self.held = Some((shot, game.tick()));
        }
        self.live = Some(reading(game));
    }

    pub fn shown(&self, tick: u64) -> Option<Readout> {
        let live = self.live?;
        let held = self
            .held
            .filter(|(_, at)| tick.checked_sub(*at).is_some_and(|age| age < READOUT_TICKS))
            .map(|(shot, _)| shot)
            .unwrap_or_default();
        Some(Readout {
            sight: live.sight.or(held.sight),
            charge: live.charge.or(held.charge),
        })
    }
}

fn tank_degrees(tenths: i32) -> i32 {
    (tenths + 5).div_euclid(10)
}

fn acting_unit(game: &Game) -> Option<&Unit> {
    game.active_unit()
        .filter(|_| game.phase() == Phase::Action)
        .and_then(|id| game.units().get(usize::from(id)))
}

pub fn sight_of(game: &Game) -> Option<Sight> {
    let unit = acting_unit(game)?;
    if let Some(vehicle) = game.vehicle_of(unit.id) {
        return (vehicle.kind == VehicleKind::Tank).then(|| {
            let aim = Angle::from_tenths(vehicle.aim_tenths);
            let aim = match vehicle.facing {
                Facing::Right => aim,
                Facing::Left => aim.mirrored(),
            };
            let offset = aim.dir().scale(Fx::from_int(CROSSHAIR_DISTANCE / 2));
            let muzzle = vehicle.muzzle();
            Sight {
                from: IVec2 {
                    x: muzzle.x + offset.x.round(),
                    y: muzzle.y + offset.y.round(),
                },
                degrees: tank_degrees(vehicle.aim_tenths),
                facing: vehicle.facing,
            }
        });
    }
    let angled = matches!(
        game.selected_weapon().spec().aiming,
        Aiming::Angle | Aiming::AngleAndPower | Aiming::TargetAndPower
    );
    angled.then(|| Sight {
        from: crosshair_cell(unit),
        degrees: unit.aim_degrees,
        facing: unit.facing,
    })
}

fn reading(game: &Game) -> Readout {
    let unit = acting_unit(game).filter(|_| game.active_player() == Some(PUPIL));
    let Some(unit) = unit else {
        return Readout::default();
    };
    let aiming = game.selected_weapon().spec().aiming;
    let charging = game.vehicle_of(unit.id).is_none() && game.charging() && aiming.charges();
    let rect = unit.rect();
    Readout {
        sight: sight_of(game),
        charge: charging.then(|| Charge {
            power: game.power(),
            foot: IVec2 {
                x: (rect.min_x + rect.max_x + 1) / 2,
                y: rect.max_y + 1,
            },
        }),
    }
}

pub fn readout_scale(interface_scale: i32) -> i32 {
    world_text_scale(interface_scale) + 1
}

pub fn angle_text(degrees: i32) -> String {
    degrees.to_string()
}

pub fn percent_text(power: u32) -> String {
    format!("{} %", power_percent(power))
}

pub fn gauge_notches(track: &ViewRect, zoom: f32) -> [ViewRect; 3] {
    let width = (zoom.round() as i32 / 2).max(1);
    NOTCH_PERCENTS.map(|percent| ViewRect {
        x: track.x + track.w * percent / 100 - width / 2,
        w: width,
        ..*track
    })
}

pub struct ReadoutView<'a> {
    pub screen: ViewRect,
    pub zoom: f32,
    pub scale: i32,
    pub body: ViewRect,
    pub to_screen: &'a dyn Fn((i32, i32)) -> (i32, i32),
}

#[derive(Debug)]
pub struct ReadoutPlaces {
    pub angle: Option<ViewRect>,
    pub power: Option<ViewRect>,
}

fn gauge_frame(charge: &Charge, view: &ReadoutView) -> ViewRect {
    let foot = (view.to_screen)((charge.foot.x, charge.foot.y));
    let top = foot.1 + view.zoom.round() as i32;
    gauge_rects(foot.0, top, view.zoom, charge.power, None).frame
}

fn power_box(gauge: &ViewRect, border: i32, (w, h): (i32, i32)) -> ViewRect {
    ViewRect {
        x: gauge.x + gauge.w + (h + 2 * border) / 2 + border,
        y: gauge.y + gauge.h / 2 - h / 2,
        w,
        h,
    }
}

pub(crate) fn ring_centre(sight: &Sight, view: &ReadoutView) -> (f32, f32) {
    let cell = (view.to_screen)((sight.from.x, sight.from.y));
    let half = view.zoom / 2.0;
    (cell.0 as f32 + half, cell.1 as f32 + half)
}

pub(crate) fn ring_sky(sight: &Sight, view: &ReadoutView) -> ViewRect {
    let (x, y) = ring_centre(sight, view);
    let reach = (RING_HALF_CELLS + SKY_CELLS) * view.zoom;
    let left = (x - reach).floor() as i32;
    let top = (y - reach).floor() as i32;
    ViewRect {
        x: left,
        y: top,
        w: (x + reach).ceil() as i32 - left,
        h: (y + reach).ceil() as i32 - top,
    }
}

fn angle_box(sight: &Sight, view: &ReadoutView, (w, h): (i32, i32)) -> ViewRect {
    let (x, y) = ring_centre(sight, view);
    let angle = (sight.degrees as f32).to_radians();
    let side = match sight.facing {
        Facing::Right => 1.0,
        Facing::Left => -1.0,
    };
    let (dx, dy) = (side * angle.cos(), -angle.sin());
    let ring = (RING_HALF_CELLS + SKY_CELLS) * view.zoom + 1.0;
    let border = view.scale as f32;
    let apart = |length: i32, direction: f32| {
        (ring + length as f32 / 2.0 + border) / direction.abs().max(f32::EPSILON)
    };
    let reach = apart(w, dx).min(apart(h, dy));
    ViewRect {
        x: (x + dx * reach - w as f32 / 2.0).round() as i32,
        y: (y + dy * reach - h as f32 / 2.0).round() as i32,
        w,
        h,
    }
}

pub fn readout_places(
    readout: &Readout,
    (angle, power): ((i32, i32), (i32, i32)),
    view: &ReadoutView,
    mut placed: Vec<ViewRect>,
) -> ReadoutPlaces {
    placed.push(view.body);
    let border = view.scale;
    let ring: Vec<ViewRect> = readout
        .sight
        .iter()
        .map(|sight| ring_sky(sight, view))
        .collect();
    let power = readout.charge.map(|charge| {
        let gauge = gauge_frame(&charge, view);
        placed.push(gauge);
        let wanted = power_box(&gauge, border, power);
        place_near(&mut placed, &ring, wanted, border, &view.screen)
    });
    let angle = readout.sight.map(|sight| {
        let wanted = angle_box(&sight, view, angle);
        place_near(&mut placed, &ring, wanted, border, &view.screen)
    });
    ReadoutPlaces { angle, power }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle_view::{hp_label_rect, marker_zone, outlined};
    use crate::layout::ui_scale;
    use crate::setup_layout::TEST_SCREENS;
    use sf_game::tutorial::{Level, Subject};
    use sf_game::{Buttons, TickInput, UNIT_HEIGHT, UNIT_WIDTH, WeaponKind};

    fn mission(subject: Subject) -> Course {
        let mut course = Course::new(subject, Level::Easy);
        for _ in 0..1200 {
            if course.game().phase() == Phase::Action {
                break;
            }
            course.tick(TickInput::default());
        }
        course.game_mut().drain_events();
        course
    }

    fn play(readout: &mut AimReadout, course: &mut Course, buttons: Buttons) {
        course.tick(TickInput {
            buttons,
            commands: Vec::new(),
        });
        let events = course.game_mut().drain_events();
        readout.observe(Some(course), &events, buttons.contains(Buttons::FIRE));
    }

    fn charged(ticks: u32) -> (AimReadout, Course) {
        let mut course = mission(Subject::Weapon(WeaponKind::Rocket));
        let mut readout = AimReadout::default();
        for _ in 0..ticks {
            play(&mut readout, &mut course, Buttons::FIRE);
        }
        (readout, course)
    }

    fn shown(readout: &AimReadout, course: &Course) -> Readout {
        readout.shown(course.game().tick()).expect("mission")
    }

    #[test]
    fn the_readout_gives_the_angle_and_the_power() {
        assert_eq!([-20, 0, 25, 90].map(angle_text), ["-20", "0", "25", "90"]);
        assert_eq!(
            [0, 45, 60, 68, 90].map(percent_text),
            ["0 %", "50 %", "67 %", "76 %", "100 %"]
        );
        assert_eq!([250, 254, 255, -204].map(tank_degrees), [25, 25, 26, -20]);
        let (readout, course) = charged(60);
        let now = shown(&readout, &course);
        let unit = course.pupil();
        assert_eq!(now.sight.expect("sight").degrees, unit.aim_degrees);
        assert_eq!(now.charge.expect("charge").power, 60);
    }

    #[test]
    fn a_shot_leaves_its_numbers_on_screen_for_a_moment() {
        let (mut readout, mut course) = charged(60);
        let aimed = shown(&readout, &course);
        play(&mut readout, &mut course, Buttons::empty());
        assert!(!course.game().charging());
        let fired = course.game().tick();
        assert_eq!(readout.shown(fired), Some(aimed));
        for _ in 1..READOUT_TICKS {
            play(&mut readout, &mut course, Buttons::empty());
        }
        assert_eq!(shown(&readout, &course).charge, aimed.charge);
        assert_eq!(shown(&readout, &course).sight, aimed.sight);
        play(&mut readout, &mut course, Buttons::empty());
        assert_eq!(shown(&readout, &course).charge, None);
    }

    #[test]
    fn a_shot_held_to_the_end_reads_full_power() {
        let (readout, course) = charged(POWER_TICKS);
        assert!(!course.game().charging());
        assert_eq!(
            shown(&readout, &course).charge.expect("charge").power,
            POWER_TICKS
        );
    }

    #[test]
    fn the_rock_wall_and_the_tank_give_their_angle() {
        let mut readout = AimReadout::default();
        let mut wall = mission(Subject::Weapon(WeaponKind::RockWall));
        play(&mut readout, &mut wall, Buttons::empty());
        assert!(shown(&readout, &wall).sight.is_some());
        let mut tank = mission(Subject::Vehicle(VehicleKind::Tank));
        for _ in 0..600 {
            if tank.game().vehicle_in_reach(PUPIL).is_some() {
                break;
            }
            let toward = tank.game().vehicles()[0].center().x - tank.pupil().center().x;
            let walk = if toward < 0 {
                Buttons::LEFT
            } else {
                Buttons::RIGHT
            };
            play(&mut readout, &mut tank, walk);
        }
        play(&mut readout, &mut tank, Buttons::BACKFLIP);
        play(&mut readout, &mut tank, Buttons::empty());
        assert!(tank.game().vehicle_of(PUPIL).is_some());
        for _ in 0..30 {
            play(&mut readout, &mut tank, Buttons::UP);
        }
        let barrel = tank.game().vehicle_of(PUPIL).expect("tank").aim_tenths;
        assert_eq!(
            shown(&readout, &tank).sight.expect("sight").degrees,
            tank_degrees(barrel)
        );
    }

    #[test]
    fn a_plain_battle_shows_no_readout() {
        let mut game = crate::test_game::game_in_action();
        crate::test_game::press(&mut game, Buttons::UP);
        let mut readout = AimReadout::default();
        readout.observe(None, &[], true);
        assert_eq!(readout.shown(game.tick()), None);
    }

    #[test]
    fn the_readout_stays_clear_of_the_soldier_and_its_labels() {
        let mut checked = 0;
        for (screen, coarse) in TEST_SCREENS {
            let scale = ui_scale(screen, coarse);
            let window = ViewRect {
                x: 0,
                y: 0,
                w: screen.0,
                h: screen.1,
            };
            for zoom in [2, scale + 2, 6] {
                for at in [
                    (screen.0 / 2, screen.1 / 2),
                    (12 * zoom, screen.1 / 2),
                    (screen.0 - 12 * zoom, screen.1 / 2),
                ] {
                    for facing in [Facing::Left, Facing::Right] {
                        for degrees in (-90..=90).step_by(5) {
                            check_places(&window, (zoom, scale), at, (facing, degrees));
                            checked += 1;
                        }
                    }
                }
            }
        }
        assert!(checked > 5000, "{checked}");
    }

    fn check_places(
        window: &ViewRect,
        (zoom, scale): (i32, i32),
        at: (i32, i32),
        (facing, degrees): (Facing, i32),
    ) {
        let to_screen = |cell: (i32, i32)| (at.0 + cell.0 * zoom, at.1 + cell.1 * zoom);
        let body = ViewRect {
            x: at.0 - UNIT_WIDTH * zoom / 2,
            y: at.1 - UNIT_HEIGHT * zoom / 2,
            w: UNIT_WIDTH * zoom,
            h: UNIT_HEIGHT * zoom,
        };
        let number = readout_scale(scale);
        let text = (4 * 6 * number, 11 * number);
        let label_size = (3 * 6 * scale, 11 * scale);
        let label = hp_label_rect((body.x, body.y), body.w, None, label_size, zoom);
        let marker = marker_zone(at.0, label.y - zoom, zoom as f32);
        let angle = Angle::from_degrees(degrees);
        let angle = match facing {
            Facing::Right => angle,
            Facing::Left => angle.mirrored(),
        };
        let reach = angle.dir().scale(Fx::from_int(CROSSHAIR_DISTANCE));
        let readout = Readout {
            sight: Some(Sight {
                from: IVec2 {
                    x: reach.x.round(),
                    y: reach.y.round(),
                },
                degrees,
                facing,
            }),
            charge: Some(Charge {
                power: 60,
                foot: IVec2 {
                    x: 0,
                    y: UNIT_HEIGHT / 2,
                },
            }),
        };
        let view = ReadoutView {
            screen: *window,
            zoom: zoom as f32,
            scale: number,
            body,
            to_screen: &to_screen,
        };
        let labels = vec![outlined(label, scale), marker];
        let places = readout_places(&readout, (text, text), &view, labels.clone());
        let angle = outlined(places.angle.expect("angle"), number);
        let power = outlined(places.power.expect("power"), number);
        let from = readout.sight.expect("sight").from;
        let corner = to_screen((from.x - 3, from.y - 3));
        let ring = ViewRect {
            x: corner.0,
            y: corner.1,
            w: 7 * zoom,
            h: 7 * zoom,
        };
        let sky = outlined(ring, zoom);
        let gauge = gauge_frame(&readout.charge.expect("charge"), &view);
        let case = (window, zoom, at, facing, degrees);
        assert!(!angle.intersects(&power), "{case:?} {angle:?} {power:?}");
        for rect in [angle, power] {
            for other in labels.iter().chain([&body, &gauge, &sky]) {
                assert!(!rect.intersects(other), "{case:?} {rect:?} {other:?}");
            }
            assert!(
                rect.x >= 0 && rect.x + rect.w <= window.w,
                "{case:?} {rect:?}"
            );
            assert!(
                rect.y >= 0 && rect.y + rect.h <= window.h,
                "{case:?} {rect:?}"
            );
        }
    }

    #[test]
    fn the_gauge_is_notched_at_each_quarter() {
        let track = ViewRect {
            x: 100,
            y: 10,
            w: 80,
            h: 8,
        };
        let notches = gauge_notches(&track, 4.0);
        assert_eq!(notches.map(|notch| notch.x + notch.w / 2), [120, 140, 160]);
        assert!(notches.iter().all(|notch| (notch.y, notch.h) == (10, 8)));
    }
}
