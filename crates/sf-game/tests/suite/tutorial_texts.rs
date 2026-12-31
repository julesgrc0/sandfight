use crate::pupil::Pupil;
use sf_core::IRect;
use sf_game::tutorial::{Course, LESSONS, Level, Mission, Subject};
use sf_game::{Buttons, Command, VehicleKind, WeaponKind};
use sf_sim::Material;
use std::collections::HashSet;

const TITLE_LENGTH: usize = 24;
const GOAL_LENGTH: usize = 60;
const HINT_LENGTH: usize = 110;
const VEHICLES: [VehicleKind; 4] = [
    VehicleKind::Tank,
    VehicleKind::Helicopter,
    VehicleKind::Borer,
    VehicleKind::Submarine,
];

fn subjects() -> impl Iterator<Item = Subject> {
    WeaponKind::ALL
        .into_iter()
        .map(Subject::Weapon)
        .chain(VEHICLES.into_iter().map(Subject::Vehicle))
}

fn missions() -> impl Iterator<Item = &'static Mission> {
    subjects().flat_map(|subject| Level::ALL.map(|level| Mission::of(subject, level)))
}

#[test]
fn every_level_has_its_own_title() {
    let mut seen = HashSet::new();
    for mission in missions() {
        assert!(!mission.title.is_empty());
        assert!(
            mission.title.chars().count() <= TITLE_LENGTH,
            "{}",
            mission.title
        );
        assert!(seen.insert(mission.title), "{}", mission.title);
    }
}

#[test]
fn goals_and_hints_are_short_and_never_missing() {
    for mission in missions() {
        for step in mission.steps {
            assert!(step.text.chars().count() <= GOAL_LENGTH, "{}", step.text);
        }
        assert!(!mission.hint.is_empty(), "{}", mission.title);
        assert!(
            mission.hint.chars().count() <= HINT_LENGTH,
            "{}",
            mission.hint
        );
    }
    for task in LESSONS.iter().flat_map(|lesson| lesson.tasks) {
        assert!(task.text.chars().count() <= GOAL_LENGTH, "{}", task.text);
        assert!(!task.hint.is_empty(), "{}", task.text);
        assert!(task.hint.chars().count() <= HINT_LENGTH, "{}", task.hint);
    }
}

#[test]
fn the_levels_of_a_subject_never_share_a_first_goal() {
    let shared = |subject| {
        matches!(
            subject,
            Subject::Vehicle(_) | Subject::Weapon(WeaponKind::TimePill)
        )
    };
    for subject in subjects().filter(|&subject| !shared(subject)) {
        let goals: HashSet<&str> = Level::ALL
            .map(|level| Mission::of(subject, level).steps[0].text)
            .into_iter()
            .collect();
        assert_eq!(goals.len(), Level::ALL.len(), "{subject:?}");
    }
}

fn won(weapon: WeaponKind, level: Level, play: impl Fn(&mut Pupil)) {
    let mut pupil = Pupil::at(weapon, level);
    play(&mut pupil);
    pupil.wins();
}

#[test]
fn the_figures_rounded_in_the_hints_still_win() {
    won(WeaponKind::LavaCocktail, Level::Medium, |pupil| {
        pupil.throw(55, 68);
    });
    won(WeaponKind::Fort, Level::Hard, |pupil| {
        pupil.fire();
        pupil.next_turn();
        pupil.walk_to(290);
        pupil.wait(20);
        pupil.order(Command::SelectWeapon(WeaponKind::Rifle));
        pupil.shoot(-20);
        pupil.fire();
    });
    won(WeaponKind::Clone, Level::Easy, |pupil| {
        pupil.hold(Buttons::FIRE, 86);
        pupil.wait(1);
    });
    won(WeaponKind::Clone, Level::Hard, |pupil| {
        pupil.walk_to(288);
        pupil.wait(60);
        pupil.hold(Buttons::RIGHT, 2);
        pupil.wait(5);
        pupil.hold(Buttons::FIRE, 81);
        pupil.wait(1);
    });
}

#[test]
fn no_target_stands_on_the_roof_it_should_hide_under() {
    let sheltered = [
        WeaponKind::Grenade,
        WeaponKind::FragGrenade,
        WeaponKind::Dynamite,
    ];
    for weapon in sheltered {
        let course = Course::new(Subject::Weapon(weapon), Level::Hard);
        let game = course.game();
        for unit in &game.units()[1..] {
            let body = unit.rect();
            let above = IRect::new(body.min_x, 0, body.max_x, body.min_y - 1);
            let roof = game
                .world()
                .count_in_rect(above, |material| material == Material::Rock);
            assert!(roof > 0, "{weapon:?} {body:?}");
        }
    }
}
