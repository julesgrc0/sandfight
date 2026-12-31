use crate::pupil::{Slip, every_slip};
use sf_game::tutorial::{
    Course, Defeat, Goal, Level, MAX_STARS, Mission, Outcome, PUPIL, Signal, Subject, Tip,
};
use sf_game::{Buttons, Command, Phase, TickInput, Vehicle, VehicleKind, WeaponKind};

const PATIENCE: u32 = 20000;
const KINDS: [VehicleKind; 4] = [
    VehicleKind::Tank,
    VehicleKind::Helicopter,
    VehicleKind::Borer,
    VehicleKind::Submarine,
];

struct Driver {
    course: Course,
    slip: Slip,
}

impl Driver {
    fn new(kind: VehicleKind, level: Level) -> Driver {
        Driver::slipping(kind, level, Slip::default())
    }

    fn slipping(kind: VehicleKind, level: Level, slip: Slip) -> Driver {
        Driver {
            course: Course::new(Subject::Vehicle(kind), level),
            slip,
        }
    }

    fn vehicle(&self) -> &Vehicle {
        &self.course.game().vehicles()[0]
    }

    fn at(&self) -> i32 {
        self.vehicle().rect().min_x
    }

    fn hold(&mut self, buttons: Buttons, ticks: u32) {
        for _ in 0..ticks {
            self.course.tick(TickInput {
                buttons,
                commands: Vec::new(),
            });
        }
    }

    fn press(&mut self, buttons: Buttons) {
        self.hold(buttons, 1);
        self.hold(Buttons::empty(), 1);
    }

    fn until(&mut self, buttons: Buttons, done: impl Fn(&Course) -> bool) {
        for _ in 0..PATIENCE {
            if done(&self.course) || self.course.outcome().is_some() {
                return;
            }
            self.hold(buttons, 1);
        }
        panic!(
            "waited too long at step {}, outcome {:?}, phase {:?}, vehicles {:?}, pupil {:?}",
            self.course.step(),
            self.course.outcome(),
            self.course.game().phase(),
            self.course.game().vehicles(),
            self.course.pupil().rect()
        );
    }

    fn board(&mut self) {
        self.until(Buttons::LEFT, |course| {
            course.game().vehicle_in_reach(PUPIL).is_some()
        });
        self.press(Buttons::BACKFLIP);
        assert!(self.course.game().vehicle_of(PUPIL).is_some());
        assert_eq!(self.course.step(), 1);
    }

    fn walk_and_board_from_the_left(&mut self) {
        self.until(Buttons::RIGHT, |course| {
            course.game().vehicle_in_reach(PUPIL).is_some()
        });
        self.press(Buttons::BACKFLIP);
        assert_eq!(self.course.step(), 1);
    }

    fn roll_to(&mut self, x: i32) {
        let x = x + self.slip.cells;
        self.until(Buttons::RIGHT, |course| {
            course.game().vehicles()[0].rect().min_x >= x
        });
    }

    fn aim(&mut self, tenths: i32) {
        let tenths = tenths + 10 * self.slip.degrees;
        for _ in 0..PATIENCE {
            let now = self.vehicle().aim_tenths;
            if now == tenths || self.course.outcome().is_some() {
                return;
            }
            let buttons = if now < tenths {
                Buttons::UP
            } else {
                Buttons::DOWN
            };
            self.press(buttons);
        }
        panic!("the barrel never reached {tenths}");
    }

    fn shell(&mut self, tenths: i32) {
        self.aim(tenths);
        self.press(Buttons::FIRE);
    }

    fn next_turn(&mut self) {
        self.until(Buttons::empty(), |course| {
            course.game().phase() != Phase::Action || course.outcome().is_some()
        });
        self.until(Buttons::empty(), |course| {
            course.outcome().is_some()
                || (course.game().phase() == Phase::Action
                    && course.game().active_player() == Some(PUPIL))
        });
    }

    fn climb_to(&mut self, row: i32) {
        let row = row + self.slip.cells;
        self.until(Buttons::UP, |course| {
            course.game().vehicles()[0].rect().min_y <= row
        });
    }

    fn cross_to(&mut self, x: i32) {
        let x = x + self.slip.cells;
        let buttons = if self.at() < x {
            Buttons::RIGHT
        } else {
            Buttons::LEFT
        };
        self.until(buttons, |course| {
            let now = course.game().vehicles()[0].rect().min_x;
            if buttons == Buttons::RIGHT {
                now >= x
            } else {
                now <= x
            }
        });
    }

    fn strafe(&mut self, target: usize) {
        let under = self.course.game().units()[target].center().x;
        self.cross_to(under - 14);
        for _ in 0..PATIENCE {
            let unit = &self.course.game().units()[target];
            if !unit.alive || self.course.outcome().is_some() {
                return;
            }
            let gap = unit.center().x - self.vehicle().center().x;
            let buttons = match gap {
                4.. => Buttons::RIGHT | Buttons::FIRE,
                ..=-4 => Buttons::LEFT | Buttons::FIRE,
                _ => Buttons::FIRE,
            };
            self.hold(buttons, 1);
        }
        panic!("the target {target} survived the strafing");
    }

    fn land(&mut self) {
        self.press(Buttons::BACKFLIP);
    }

    fn start_boring(&mut self) {
        self.board();
        self.press(Buttons::FIRE);
    }

    fn bore_until(&mut self, heading: Buttons, done: impl Fn(&Course) -> bool) {
        self.until(Buttons::FIRE.union(heading), |course| {
            course.outcome().is_some() || done(course)
        });
    }

    fn walk_and_dive(&mut self, heading: Buttons) {
        self.until(heading, |course| {
            course.game().vehicle_in_reach(PUPIL).is_some()
        });
        self.press(Buttons::BACKFLIP);
        assert!(self.course.game().vehicle_of(PUPIL).is_some());
        assert_eq!(self.course.step(), 1);
    }

    fn near(&self, value: i32) -> i32 {
        value + self.slip.cells
    }

    fn linger(&mut self, ticks: u32) {
        let ticks = ticks.saturating_add_signed(self.slip.ticks);
        self.hold(Buttons::empty(), ticks);
    }

    fn launch(&mut self, target: usize) {
        self.until(Buttons::empty(), |course| {
            course.game().projectiles().is_empty()
        });
        let mut at = self.course.game().units()[target].center();
        at.x = self.near(at.x);
        self.course.tick(TickInput {
            buttons: Buttons::empty(),
            commands: vec![Command::SetTarget(at)],
        });
        self.press(Buttons::FIRE);
        self.until(Buttons::empty(), |course| {
            course.game().projectiles().is_empty()
        });
        assert!(
            !self.course.game().units()[target].alive || self.course.outcome().is_some(),
            "target {target}"
        );
    }

    fn wins(&mut self) {
        self.until(Buttons::empty(), |course| course.outcome().is_some());
        assert_eq!(self.course.outcome(), Some(Outcome::Won));
        assert_eq!(self.course.stars(), MAX_STARS);
    }
}

fn steady(kind: VehicleKind, level: Level, solve: impl Fn(&mut Driver)) {
    every_slip(Subject::Vehicle(kind), level, |slip| {
        let mut driver = Driver::slipping(kind, level, slip);
        solve(&mut driver);
        driver.wins();
    });
}

#[test]
fn the_submarine_hits_three_targets_in_sight() {
    steady(VehicleKind::Submarine, Level::Easy, |driver| {
        driver.walk_and_dive(Buttons::LEFT);
        for target in 1..4 {
            driver.launch(target);
        }
    });
}

#[test]
fn the_submarine_reaches_behind_the_cliff() {
    steady(VehicleKind::Submarine, Level::Medium, |driver| {
        driver.walk_and_dive(Buttons::LEFT);
        for target in 1..3 {
            driver.launch(target);
        }
    });
}

fn cross_the_tunnel_and_fire(driver: &mut Driver) {
    driver.walk_and_dive(Buttons::RIGHT);
    let deep = driver.near(152);
    driver.until(Buttons::DOWN, |course| {
        course.game().vehicles()[0].rect().min_y >= deep
    });
    driver.linger(30);
    let past = driver.near(286);
    driver.until(Buttons::RIGHT, |course| {
        course.game().vehicles()[0].rect().min_x >= past
    });
    driver.until(Buttons::UP, |course| course.step() >= 2);
    driver.linger(30);
    for target in 1..4 {
        driver.launch(target);
    }
    assert_eq!(driver.course.step(), 3);
}

#[test]
fn the_submarine_is_left_before_it_blows_up() {
    steady(VehicleKind::Submarine, Level::Hard, |driver| {
        cross_the_tunnel_and_fire(driver);
        driver.press(Buttons::BACKFLIP);
        driver.next_turn();
        assert!(driver.course.game().vehicle_of(PUPIL).is_none());
        let shelter = driver.near(345);
        driver.until(Buttons::RIGHT, |course| {
            course.pupil().rect().min_x >= shelter
        });
        driver.wins();
        assert_eq!(driver.course.pupil().hp, 100);
    });
}

#[test]
fn staying_aboard_a_scuttled_submarine_is_a_defeat() {
    let mut driver = Driver::new(VehicleKind::Submarine, Level::Hard);
    cross_the_tunnel_and_fire(&mut driver);
    driver.until(Buttons::empty(), |course| course.outcome().is_some());
    assert_eq!(driver.course.outcome(), Some(Outcome::Lost(Defeat::Hurt)));
}

#[test]
fn the_borer_pierces_the_mound() {
    steady(VehicleKind::Borer, Level::Easy, |driver| {
        driver.start_boring();
        driver.bore_until(Buttons::RIGHT, |_| false);
    });
}

#[test]
fn the_borer_digs_into_the_cave_and_grinds_the_target() {
    steady(VehicleKind::Borer, Level::Medium, |driver| {
        driver.start_boring();
        let depth = driver.near(147);
        driver.bore_until(Buttons::RIGHT | Buttons::DOWN, |course| {
            course.game().vehicles()[0].rect().min_y >= depth
        });
        driver.bore_until(Buttons::RIGHT, |_| false);
    });
}

#[test]
fn the_borer_enters_the_bunker_from_below() {
    steady(VehicleKind::Borer, Level::Hard, |driver| {
        driver.start_boring();
        let depth = driver.near(138);
        driver.bore_until(Buttons::RIGHT | Buttons::DOWN, |course| {
            course.game().vehicles()[0].rect().min_y >= depth
        });
        driver.bore_until(Buttons::RIGHT, |_| false);
    });
}

#[test]
fn the_bunker_leaves_a_third_of_the_fuel() {
    let mut driver = Driver::new(VehicleKind::Borer, Level::Hard);
    driver.start_boring();
    let mut used = 0;
    while driver.course.outcome().is_none() {
        let heading = if driver.vehicle().rect().min_y >= 138 {
            Buttons::RIGHT
        } else {
            Buttons::RIGHT | Buttons::DOWN
        };
        driver.hold(Buttons::FIRE | heading, 1);
        used += 1;
    }
    assert_eq!(driver.course.outcome(), Some(Outcome::Won));
    assert!(used <= 400, "{used}");
}

#[test]
fn the_tank_shells_its_first_target() {
    steady(VehicleKind::Tank, Level::Easy, |driver| {
        driver.board();
        driver.shell(-50);
    });
}

#[test]
fn the_tank_climbs_the_low_wall_then_shells_two_targets() {
    steady(VehicleKind::Tank, Level::Medium, |driver| {
        driver.board();
        driver.roll_to(316);
        driver.until(Buttons::empty(), |course| course.step() >= 2);
        driver.shell(-50);
        driver.next_turn();
        driver.hold(Buttons::empty(), 5);
        driver.shell(-50);
        driver.next_turn();
    });
}

#[test]
fn the_tank_tops_the_hill_to_reach_the_hidden_target() {
    steady(VehicleKind::Tank, Level::Hard, |driver| {
        driver.board();
        driver.roll_to(285);
        driver.shell(-90);
        driver.wins();
        assert_eq!(driver.course.pupil().hp, 100);
    });
}

#[test]
fn the_rounded_tank_hint_still_wins() {
    let mut driver = Driver::new(VehicleKind::Tank, Level::Hard);
    driver.board();
    driver.roll_to(285);
    driver.shell(-100);
    driver.wins();
}

#[test]
fn the_helicopter_reaches_the_zone_in_flight() {
    steady(VehicleKind::Helicopter, Level::Easy, |driver| {
        driver.board();
        driver.climb_to(70);
        driver.until(Buttons::RIGHT, |course| course.outcome().is_some());
    });
}

#[test]
fn the_helicopter_threads_the_pass_and_strafes_the_target() {
    steady(VehicleKind::Helicopter, Level::Medium, |driver| {
        driver.board();
        driver.climb_to(92);
        driver.until(Buttons::RIGHT, |course| course.step() >= 2);
        driver.strafe(1);
    });
}

#[test]
fn one_flight_strafes_both_sides_of_the_mountain_and_lands() {
    steady(VehicleKind::Helicopter, Level::Hard, |driver| {
        driver.board();
        driver.climb_to(80);
        driver.strafe(1);
        driver.climb_to(50);
        driver.strafe(2);
        driver.climb_to(70);
        driver.cross_to(360);
        driver.land();
    });
}

#[test]
fn a_drowned_tank_is_a_defeat() {
    let mut driver = Driver::new(VehicleKind::Tank, Level::Easy);
    driver.board();
    driver.until(Buttons::LEFT, |course| course.outcome().is_some());
    assert_eq!(
        driver.course.outcome(),
        Some(Outcome::Lost(Defeat::Wrecked))
    );
}

#[test]
fn a_helicopter_landed_in_lava_is_a_defeat() {
    let mut driver = Driver::new(VehicleKind::Helicopter, Level::Easy);
    driver.board();
    driver.climb_to(100);
    driver.cross_to(304);
    driver.land();
    driver.until(Buttons::empty(), |course| course.outcome().is_some());
    assert_eq!(
        driver.course.outcome(),
        Some(Outcome::Lost(Defeat::Wrecked))
    );
}

#[test]
fn the_third_shell_is_the_last_turn() {
    let mut driver = Driver::new(VehicleKind::Tank, Level::Hard);
    assert_eq!(driver.course.turns_left(), Some(3));
    assert_eq!(driver.course.ammo_left(), None);
    driver.board();
    for left in [2, 1] {
        driver.shell(400);
        driver.next_turn();
        assert_eq!(driver.course.outcome(), None);
        assert_eq!(driver.course.turns_left(), Some(left));
    }
    driver.shell(400);
    driver.next_turn();
    assert_eq!(
        driver.course.outcome(),
        Some(Outcome::Lost(Defeat::OutOfTurns))
    );
    assert_eq!(driver.course.turns_left(), Some(0));
}

#[test]
fn vehicle_missions_never_claim_to_limit_the_rocket() {
    for kind in KINDS {
        for level in Level::ALL {
            let course = Course::new(Subject::Vehicle(kind), level);
            assert_eq!(Mission::of(Subject::Vehicle(kind), level).ammo, -1);
            assert_eq!(course.ammo_left(), None);
        }
    }
}

#[test]
fn the_hard_helicopter_gets_a_single_flight() {
    let mut driver = Driver::new(VehicleKind::Helicopter, Level::Hard);
    driver.walk_and_board_from_the_left();
    driver.land();
    driver.until(Buttons::empty(), |course| course.outcome().is_some());
    assert_eq!(
        driver.course.outcome(),
        Some(Outcome::Lost(Defeat::OutOfTurns))
    );
}

#[test]
fn only_the_hard_levels_count_turns() {
    let turns = |kind| Level::ALL.map(|level| Mission::of(Subject::Vehicle(kind), level).turns);
    assert_eq!(turns(VehicleKind::Tank), [None, None, Some(3)]);
    assert_eq!(turns(VehicleKind::Helicopter), [None, None, Some(1)]);
    assert_eq!(turns(VehicleKind::Borer), [None, None, Some(1)]);
}

#[test]
fn vehicle_stages_stay_small_and_show_the_vehicle() {
    for kind in KINDS {
        for level in Level::ALL {
            let course = Course::new(Subject::Vehicle(kind), level);
            let stage = course.stage();
            let parked = course.game().vehicles()[0].rect();
            assert_eq!(stage.union(&parked), stage, "{kind:?} {level:?}");
            assert!(
                stage.width() <= 216 && stage.height() <= 170,
                "{kind:?} {level:?} {stage:?}"
            );
            for mark in course.marks() {
                assert_eq!(stage.union(&mark.area), stage, "{kind:?} {level:?}");
            }
            assert!(!course.marks().is_empty(), "{kind:?} {level:?}");
        }
    }
}

#[test]
fn hints_follow_the_driver() {
    let mut driver = Driver::new(VehicleKind::Tank, Level::Easy);
    assert_eq!(driver.course.tips(), [Tip::Move]);
    driver.board();
    assert_eq!(driver.course.tips(), [Tip::Aim, Tip::Fire, Tip::Drive]);
    let mut digger = Driver::new(VehicleKind::Borer, Level::Easy);
    digger.board();
    assert_eq!(digger.course.tips(), [Tip::Drive, Tip::Fire]);
    let mut pilot = Driver::new(VehicleKind::Helicopter, Level::Hard);
    pilot.walk_and_board_from_the_left();
    assert_eq!(pilot.course.tips(), [Tip::Fly, Tip::Fire]);
}

#[test]
fn a_pupil_who_leaves_the_tank_is_told_to_board_again() {
    let mut driver = Driver::new(VehicleKind::Tank, Level::Easy);
    driver.board();
    driver.press(Buttons::BACKFLIP);
    assert!(driver.course.game().vehicle_of(PUPIL).is_none());
    driver.course.tick(TickInput {
        buttons: Buttons::empty(),
        commands: vec![Command::SkipTurn],
    });
    driver.next_turn();
    assert_eq!(driver.course.tips(), [Tip::Board]);
}

#[test]
fn nobody_shoots_on_foot_in_a_vehicle_mission() {
    for kind in KINDS {
        for level in Level::ALL {
            let mut course = Course::new(Subject::Vehicle(kind), level);
            let health = |course: &Course| -> Vec<i32> {
                course.game().units().iter().map(|unit| unit.hp).collect()
            };
            let before = health(&course);
            let target = course.game().units().last().map(|unit| unit.center());
            for tick in 0..600 {
                let buttons = if tick % 200 < 120 {
                    Buttons::FIRE
                } else {
                    Buttons::empty()
                };
                let commands = vec![
                    Command::SelectWeapon(WeaponKind::Grenade),
                    Command::SetTarget(target.expect("a unit")),
                ];
                course.tick(TickInput { buttons, commands });
                let game = course.game();
                assert!(game.projectiles().is_empty(), "{kind:?} {level:?}");
                assert_eq!(game.selected_weapon(), WeaponKind::Rocket);
                assert_eq!(game.target(), None, "{kind:?} {level:?}");
            }
            assert_eq!(health(&course), before, "{kind:?} {level:?}");
            assert_eq!(course.step(), 0, "{kind:?} {level:?}");
        }
    }
}

#[test]
fn a_pupil_on_foot_still_walks_in_a_vehicle_mission() {
    let mut driver = Driver::new(VehicleKind::Tank, Level::Easy);
    let start = driver.course.pupil().rect().min_x;
    driver.hold(Buttons::LEFT | Buttons::FIRE, 30);
    assert!(driver.course.pupil().rect().min_x < start);
}

#[test]
fn the_frame_moves_to_the_hatch_once_the_pupil_can_board() {
    for (kind, level) in [
        (VehicleKind::Tank, Level::Medium),
        (VehicleKind::Helicopter, Level::Easy),
    ] {
        let mut driver = Driver::new(kind, level);
        assert!(driver.course.game().vehicle_in_reach(PUPIL).is_none());
        assert_eq!(driver.course.tips(), [Tip::Move], "{kind:?}");
        let parked = driver.course.game().vehicles()[0].center().x;
        let toward = if parked < driver.course.pupil().center().x {
            Buttons::LEFT
        } else {
            Buttons::RIGHT
        };
        driver.until(toward, |course| {
            course.game().vehicle_in_reach(PUPIL).is_some()
        });
        assert_eq!(driver.course.tips(), [Tip::Board], "{kind:?}");
    }
}

#[test]
fn vehicle_missions_say_the_words_of_the_hatch_button() {
    let mut boardings = 0;
    for kind in KINDS {
        for level in Level::ALL {
            let mission = Mission::of(Subject::Vehicle(kind), level);
            let steps = mission.steps.iter().map(|step| step.text);
            for text in steps.chain([mission.title, mission.hint]) {
                for old in ["à bord", "Descendre", "Quitter"] {
                    assert!(!text.contains(old), "{kind:?} {level:?} {text}");
                }
            }
            for step in mission.steps {
                if matches!(step.goal, Goal::See(Signal::Boarded, _)) {
                    boardings += 1;
                    assert!(step.text.starts_with("Entrer"), "{}", step.text);
                }
            }
        }
    }
    assert!(boardings > 0);
}
