use crate::pupil::Pupil;
use sf_core::IVec2;
use sf_game::tutorial::{Course, Level, Outcome, PUPIL, Subject};
use sf_game::{Buttons, Command, Phase, TickInput, WeaponKind};

const VERDICT_TICKS: u32 = 30 * 60;
const PATIENCE: u32 = 4 * 60 * 60;
const HESITATION_TICKS: u32 = 15 * 60;
const STRIDES: u32 = 100;
const STRIDE_TICKS: u32 = 12;
const WALK_AWAY_TICKS: u32 = 90;
const CHARGE_TICKS: u32 = 10;
const PLACES: [(i32, i32); 4] = [(-30, 0), (-12, -12), (24, -8), (-60, 0)];

fn waste(course: &Course, elapsed: u32, weapon: WeaponKind) -> TickInput {
    let mut input = TickInput::default();
    let feet = course.pupil().center();
    match elapsed {
        0..WALK_AWAY_TICKS => input.buttons = Buttons::LEFT,
        WALK_AWAY_TICKS => input.commands.push(Command::SelectWeapon(weapon)),
        t if t % (CHARGE_TICKS * 6) == CHARGE_TICKS * 3 => {
            let (dx, dy) = PLACES[(t / (CHARGE_TICKS * 6)) as usize % PLACES.len()];
            input.commands.push(Command::SetTarget(IVec2 {
                x: feet.x + dx,
                y: feet.y + dy,
            }));
        }
        t if t % (CHARGE_TICKS * 6) < CHARGE_TICKS => input.buttons = Buttons::FIRE,
        t if t % (CHARGE_TICKS * 6) >= CHARGE_TICKS * 4 => input.buttons = Buttons::UP,
        _ => {}
    }
    input
}

fn verdict_after_the_last_shot(weapon: WeaponKind, level: Level) -> Option<u32> {
    let mut course = Course::new(Subject::Weapon(weapon), level);
    let mut elapsed = 0;
    let mut empty_since = None;
    for tick in 0..PATIENCE {
        if course.outcome().is_some() {
            return Some(tick - empty_since.unwrap_or(tick));
        }
        let playing =
            course.game().phase() == Phase::Action && course.game().active_player() == Some(PUPIL);
        let armed = course.ammo_left() != Some(0);
        if !armed {
            empty_since.get_or_insert(tick);
        }
        let input = if playing {
            elapsed += 1;
            waste(&course, elapsed - 1, weapon)
        } else {
            elapsed = 0;
            TickInput::default()
        };
        course.tick(input);
    }
    empty_since.map(|_| PATIENCE)
}

fn finite_lessons() -> Vec<(WeaponKind, Level)> {
    WeaponKind::ALL
        .into_iter()
        .flat_map(|weapon| Level::ALL.map(|level| (weapon, level)))
        .filter(|&(weapon, level)| {
            Course::new(Subject::Weapon(weapon), level)
                .ammo_left()
                .is_some()
        })
        .collect()
}

#[test]
fn a_player_who_wastes_every_shot_hears_a_verdict_within_thirty_seconds() {
    let mut unspent = Vec::new();
    let mut late = Vec::new();
    for (weapon, level) in finite_lessons() {
        match verdict_after_the_last_shot(weapon, level) {
            None => unspent.push((weapon, level)),
            Some(ticks) if ticks >= VERDICT_TICKS => late.push((weapon, level, ticks)),
            Some(_) => {}
        }
    }
    assert_eq!(late, []);
    assert_eq!(
        unspent,
        [
            (WeaponKind::Grapple, Level::Hard),
            (WeaponKind::Fort, Level::Hard)
        ]
    );
}

#[test]
fn a_slow_walk_after_the_last_wall_still_wins() {
    let mut pupil = Pupil::at(WeaponKind::Fort, Level::Medium);
    pupil.walk_to(310);
    pupil.wait(20);
    pupil.fire();
    pupil.next_turn();
    assert_eq!(pupil.course.ammo_left(), Some(0));
    pupil.wait(HESITATION_TICKS);
    for _ in 0..STRIDES {
        if pupil.x() >= 342 {
            break;
        }
        pupil.hold(Buttons::RIGHT, STRIDE_TICKS);
        pupil.wait(STRIDE_TICKS);
    }
    pupil.until(Buttons::empty(), |course| course.outcome().is_some());
    assert_eq!(pupil.course.outcome(), Some(Outcome::Won));
}
