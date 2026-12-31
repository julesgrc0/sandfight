use sf_core::IVec2;
use sf_game::tutorial::{Course, Level, MAX_STARS, Outcome, PUPIL, Subject};
use sf_game::{Buttons, Command, GameEvent, Phase, TickInput, WeaponKind};
use std::panic::{AssertUnwindSafe, catch_unwind};

const PATIENCE: u32 = 3000;
const REACTION_TICKS: u32 = 30;
pub(crate) const RETREAT_TICKS: u32 = 180;
const SIGNS: [i32; 2] = [1, -1];

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Slip {
    pub(crate) degrees: i32,
    pub(crate) power: i32,
    pub(crate) cells: i32,
    pub(crate) ticks: i32,
}

impl Slip {
    fn bound(level: Level) -> Slip {
        let (degrees, power, cells, ticks) = match level {
            Level::Easy => (3, 6, 4, 15),
            Level::Medium => (2, 4, 3, 10),
            Level::Hard => (1, 3, 2, 6),
        };
        Slip {
            degrees,
            power,
            cells,
            ticks,
        }
    }

    fn one_at_a_time(level: Level) -> Vec<Slip> {
        let bound = Slip::bound(level);
        let exact = Slip::default();
        let mut slips = vec![exact];
        for sign in SIGNS {
            slips.extend([
                Slip {
                    degrees: sign * bound.degrees,
                    ..exact
                },
                Slip {
                    power: sign * bound.power,
                    ..exact
                },
                Slip {
                    cells: sign * bound.cells,
                    ..exact
                },
                Slip {
                    ticks: sign * bound.ticks,
                    ..exact
                },
            ]);
        }
        slips
    }
}

pub(crate) fn every_slip(subject: Subject, level: Level, play: impl Fn(Slip)) {
    let failures: Vec<Slip> = Slip::one_at_a_time(level)
        .into_iter()
        .filter(|&slip| catch_unwind(AssertUnwindSafe(|| play(slip))).is_err())
        .collect();
    assert!(
        failures.is_empty(),
        "UNSTEADY {subject:?} {level:?} {failures:?}"
    );
}

pub(crate) fn steady(weapon: WeaponKind, level: Level, solve: impl Fn(&mut Pupil)) {
    every_slip(Subject::Weapon(weapon), level, |slip| {
        let mut pupil = Pupil::slipping(weapon, level, slip);
        solve(&mut pupil);
        pupil.wins();
    });
}

fn turn_started_since_the_shot(course: &Course) -> bool {
    course
        .game()
        .events()
        .iter()
        .rev()
        .take_while(|event| !matches!(event, GameEvent::WeaponFired { unit, .. } if *unit == PUPIL))
        .any(|event| matches!(event, GameEvent::TurnStarted { player, .. } if *player == PUPIL))
}

pub(crate) struct Pupil {
    pub(crate) course: Course,
    pub(crate) slip: Slip,
}

impl Pupil {
    pub(crate) fn slipping(weapon: WeaponKind, level: Level, slip: Slip) -> Pupil {
        Pupil {
            course: Course::new(Subject::Weapon(weapon), level),
            slip,
        }
    }

    pub(crate) fn at(weapon: WeaponKind, level: Level) -> Pupil {
        Pupil::slipping(weapon, level, Slip::default())
    }

    pub(crate) fn medium(weapon: WeaponKind) -> Pupil {
        Pupil::at(weapon, Level::Medium)
    }

    pub(crate) fn hard(weapon: WeaponKind) -> Pupil {
        Pupil::at(weapon, Level::Hard)
    }

    pub(crate) fn x(&self) -> i32 {
        self.course.pupil().rect().min_x
    }

    pub(crate) fn timed(&self, ticks: u32) -> u32 {
        ticks.saturating_add_signed(self.slip.ticks)
    }

    pub(crate) fn spot(&self, x: i32) -> i32 {
        x + self.slip.cells
    }

    pub(crate) fn step(&mut self, buttons: Buttons, commands: Vec<Command>) {
        self.course.tick(TickInput { buttons, commands });
    }

    pub(crate) fn hold(&mut self, buttons: Buttons, ticks: u32) {
        for _ in 0..ticks {
            self.step(buttons, Vec::new());
        }
    }

    pub(crate) fn wait(&mut self, ticks: u32) {
        self.hold(Buttons::empty(), ticks);
    }

    pub(crate) fn order(&mut self, command: Command) {
        self.step(Buttons::empty(), vec![command]);
    }

    pub(crate) fn until(&mut self, buttons: Buttons, done: impl Fn(&Course) -> bool) {
        for _ in 0..PATIENCE {
            if done(&self.course) || self.course.outcome().is_some() {
                return;
            }
            self.hold(buttons, 1);
        }
        panic!(
            "{:?} waited too long at step {}, x {}, phase {:?}",
            self.course.mission().subject,
            self.course.step(),
            self.x(),
            self.course.game().phase()
        );
    }

    pub(crate) fn reach(&mut self, step: usize) {
        self.until(Buttons::empty(), |course| course.step() >= step);
    }

    pub(crate) fn walk_to(&mut self, x: i32) {
        let x = self.spot(x);
        let right = self.x() < x;
        let buttons = if right { Buttons::RIGHT } else { Buttons::LEFT };
        self.until(buttons, |course| {
            let now = course.pupil().rect().min_x;
            if right { now >= x } else { now <= x }
        });
    }

    pub(crate) fn aim(&mut self, degrees: i32) {
        let degrees = degrees + self.slip.degrees;
        let buttons = if self.course.pupil().aim_degrees < degrees {
            Buttons::UP
        } else {
            Buttons::DOWN
        };
        self.until(buttons, |course| course.pupil().aim_degrees == degrees);
    }

    pub(crate) fn fire(&mut self) {
        self.hold(Buttons::FIRE, 1);
        self.wait(1);
    }

    pub(crate) fn shoot(&mut self, degrees: i32) {
        self.aim(degrees);
        self.fire();
    }

    pub(crate) fn throw(&mut self, degrees: i32, power: u32) {
        self.aim(degrees);
        self.hold(Buttons::FIRE, power.saturating_add_signed(self.slip.power));
        self.wait(1);
    }

    pub(crate) fn fused(&mut self, seconds: u8, degrees: i32, power: u32) {
        self.order(Command::SetFuse(seconds));
        self.throw(degrees, power);
    }

    pub(crate) fn point(&mut self, x: i32, y: i32) {
        let x = self.spot(x);
        self.order(Command::SetTarget(IVec2 { x, y }));
        self.fire();
    }

    pub(crate) fn mark_first_target(&mut self) {
        let target: IVec2 = self.course.game().units()[1].center();
        let x = self.spot(target.x);
        self.order(Command::SetTarget(IVec2 { x, y: target.y }));
    }

    pub(crate) fn next_turn(&mut self) {
        self.until(Buttons::empty(), |course| {
            turn_started_since_the_shot(course)
                && course.game().phase() == Phase::Action
                && course.game().active_player() == Some(PUPIL)
        });
        self.wait(REACTION_TICKS);
    }

    pub(crate) fn retreat(&mut self, buttons: Buttons) {
        self.wait(self.slip.ticks.max(0).unsigned_abs());
        self.until(buttons, |course| course.game().phase() != Phase::Retreat);
    }

    pub(crate) fn leap_away(&mut self) {
        self.wait(self.slip.ticks.max(0).unsigned_abs());
        for tick in 0..RETREAT_TICKS {
            if self.course.game().phase() != Phase::Retreat {
                return;
            }
            let jump = if tick % 20 == 0 {
                Buttons::JUMP
            } else {
                Buttons::empty()
            };
            self.hold(Buttons::LEFT | jump, 1);
        }
    }

    pub(crate) fn blow_the_sheep_at(&mut self, x: i32) {
        let mut scout = self.course.clone();
        let mut ticks = 0;
        while !scout
            .game()
            .walkers()
            .iter()
            .any(|sheep| sheep.body.center().x >= x)
        {
            assert!(ticks < PATIENCE, "the sheep never reached {x}");
            scout.tick(TickInput::default());
            ticks += 1;
        }
        self.wait(self.timed(ticks));
        self.fire();
    }

    pub(crate) fn hop_right(&mut self) {
        for tick in 0..PATIENCE {
            if self.course.outcome().is_some() {
                return;
            }
            let jump = if tick % 14 == 0 {
                Buttons::JUMP
            } else {
                Buttons::empty()
            };
            self.hold(Buttons::RIGHT | jump, 1);
        }
    }

    pub(crate) fn wins(&mut self) {
        self.until(Buttons::empty(), |course| course.outcome().is_some());
        assert_eq!(self.course.outcome(), Some(Outcome::Won));
        assert_eq!(self.course.stars(), MAX_STARS);
    }

    pub(crate) fn is_not_won(&mut self) {
        self.wait(900);
        assert_ne!(self.course.outcome(), Some(Outcome::Won));
    }
}
