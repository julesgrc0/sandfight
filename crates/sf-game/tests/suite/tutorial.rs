use crate::pupil::{Pupil, RETREAT_TICKS, steady};
use sf_core::{IRect, IVec2};
use sf_game::tutorial::{
    Course, Defeat, Level, MAX_STARS, MarkKind, Mission, Outcome, PUPIL, Par, Subject, Tip,
};
use sf_game::{Buttons, Command, GameEvent, Phase, TickInput, VehicleKind, WeaponKind};

const PATIENCE: u32 = 3000;

fn easy(weapon: WeaponKind) -> Course {
    Course::new(Subject::Weapon(weapon), Level::Easy)
}

fn mission_of(weapon: WeaponKind) -> &'static Mission {
    Mission::of(Subject::Weapon(weapon), Level::Easy)
}

fn subjects() -> impl Iterator<Item = Subject> {
    let vehicles = [
        VehicleKind::Tank,
        VehicleKind::Helicopter,
        VehicleKind::Borer,
        VehicleKind::Submarine,
    ];
    WeaponKind::ALL
        .into_iter()
        .map(Subject::Weapon)
        .chain(vehicles.into_iter().map(Subject::Vehicle))
}

#[test]
fn rockets_hit_both_targets() {
    steady(WeaponKind::Rocket, Level::Easy, |pupil| {
        pupil.throw(25, 90);
        pupil.next_turn();
        pupil.throw(10, 60);
    });
}

#[test]
fn a_grenade_drops_in_the_hole() {
    steady(WeaponKind::Grenade, Level::Easy, |pupil| {
        pupil.fused(3, 50, 45);
    });
}

#[test]
fn one_turn_of_rifle_drops_both_targets() {
    steady(WeaponKind::Rifle, Level::Easy, |pupil| {
        pupil.shoot(0);
        pupil.shoot(10);
    });
}

#[test]
fn dynamite_needs_a_quick_retreat() {
    steady(WeaponKind::Dynamite, Level::Easy, |pupil| {
        pupil.walk_to(331);
        pupil.fire();
        pupil.retreat(Buttons::LEFT);
    });
}

#[test]
fn staying_next_to_the_dynamite_loses() {
    let mut pupil = Pupil::at(WeaponKind::Dynamite, Level::Easy);
    pupil.walk_to(328);
    pupil.fire();
    pupil.until(Buttons::empty(), |course| course.outcome().is_some());
    assert_eq!(pupil.course.outcome(), Some(Outcome::Lost(Defeat::Hurt)));
}

#[test]
fn the_drill_opens_the_way_to_the_cave() {
    steady(WeaponKind::Drill, Level::Easy, |pupil| {
        pupil.walk_to(340);
        pupil.fire();
        pupil.until(Buttons::FIRE | Buttons::DOWN, |course| {
            course.outcome().is_some()
        });
    });
}

#[test]
fn an_airstrike_reaches_behind_the_mountain() {
    steady(WeaponKind::Airstrike, Level::Easy, |pupil| {
        pupil.point(430, 125);
    });
}

#[test]
fn sand_buries_the_target() {
    steady(WeaponKind::SandBomb, Level::Easy, |pupil| {
        pupil.throw(10, 60);
    });
}

#[test]
fn water_builds_a_way_over_the_lava() {
    steady(WeaponKind::WaterBomb, Level::Easy, |pupil| {
        pupil.throw(30, 60);
        pupil.reach(1);
        pupil.next_turn();
        pupil.until(Buttons::RIGHT, |course| course.outcome().is_some());
    });
}

#[test]
fn lava_burns_the_hut_and_its_guest() {
    steady(WeaponKind::LavaCocktail, Level::Easy, |pupil| {
        pupil.throw(10, 90);
    });
}

#[test]
fn acid_melts_the_bridge_away() {
    steady(WeaponKind::AcidFlask, Level::Easy, |pupil| {
        pupil.throw(15, 68);
    });
}

#[test]
fn the_teleporter_enters_a_closed_room() {
    steady(WeaponKind::Teleporter, Level::Easy, |pupil| {
        pupil.point(405, 124);
    });
}

#[test]
fn a_mine_waits_for_the_walker() {
    steady(WeaponKind::Mine, Level::Easy, |pupil| {
        pupil.walk_to(354);
        pupil.fire();
        pupil.reach(1);
        pupil.hold(Buttons::LEFT, pupil.timed(170));
    });
}

#[test]
fn a_wall_bridges_the_gap() {
    steady(WeaponKind::RockWall, Level::Easy, |pupil| {
        pupil.walk_to(309);
        pupil.shoot(10);
        pupil.reach(1);
        pupil.next_turn();
        pupil.hop_right();
    });
}

#[test]
fn a_punch_sends_the_target_into_the_lava() {
    steady(WeaponKind::Fist, Level::Easy, |pupil| {
        pupil.walk_to(340);
        pupil.fire();
    });
}

#[test]
fn a_bat_swing_sends_the_target_into_the_lava() {
    steady(WeaponKind::Bat, Level::Easy, |pupil| {
        pupil.walk_to(340);
        pupil.shoot(5);
    });
}

#[test]
fn a_burst_riddles_the_target() {
    steady(WeaponKind::MachineGun, Level::Easy, |pupil| {
        pupil.hold(Buttons::FIRE, pupil.timed(160));
    });
}

#[test]
fn a_salvo_sweeps_the_grouped_targets() {
    steady(WeaponKind::GrenadeLauncher, Level::Easy, |pupil| {
        pupil.throw(20, 60);
    });
}

#[test]
fn a_salvo_clears_the_mound() {
    steady(WeaponKind::GrenadeLauncher, Level::Medium, |pupil| {
        pupil.throw(45, 60);
    });
}

#[test]
fn two_salvos_reach_the_scattered_targets() {
    steady(WeaponKind::GrenadeLauncher, Level::Hard, |pupil| {
        assert_eq!(pupil.course.game().wind(), -6);
        pupil.throw(40, 68);
        pupil.next_turn();
        pupil.throw(15, 90);
    });
}

#[test]
fn the_burst_mission_asks_to_hold_the_trigger() {
    let mission = mission_of(WeaponKind::MachineGun);
    assert_eq!(
        mission.steps[0].text,
        "Maintenir le tir pour cribler la cible"
    );
}

#[test]
fn a_girder_bridges_the_gap() {
    steady(WeaponKind::Girder, Level::Easy, |pupil| {
        pupil.point(335, 132);
        pupil.reach(1);
        pupil.next_turn();
        pupil.walk_to(366);
    });
}

#[test]
fn the_rope_swings_over_the_lava() {
    steady(WeaponKind::Grapple, Level::Easy, |pupil| {
        pupil.walk_to(320);
        pupil.shoot(55);
        pupil.hold(Buttons::RIGHT, pupil.timed(75));
        pupil.hold(Buttons::JUMP, 1);
        pupil.hold(Buttons::RIGHT, 200);
    });
}

#[test]
fn the_pill_offers_two_futures() {
    steady(WeaponKind::TimePill, Level::Easy, |pupil| {
        pupil.fire();
        for step in [1, 2] {
            pupil.reach(step);
            pupil.wait(10);
            pupil.throw(20, 68);
        }
        pupil.reach(3);
        pupil.wait(30);
        pupil.fire();
    });
}

#[test]
fn one_atomic_bomb_razes_the_fortress() {
    steady(WeaponKind::AtomicBomb, Level::Easy, |pupil| {
        pupil.point(426, 100);
    });
}

#[test]
fn one_ray_crosses_both_rooms() {
    steady(WeaponKind::XRay, Level::Easy, |pupil| {
        pupil.shoot(-20);
    });
}

#[test]
fn a_clone_walks_to_the_end_of_the_tunnel() {
    steady(WeaponKind::Clone, Level::Easy, |pupil| {
        pupil.hold(Buttons::FIRE, pupil.timed(86));
        pupil.wait(1);
    });
}

#[test]
fn one_frag_grenade_covers_the_three_targets() {
    steady(WeaponKind::FragGrenade, Level::Easy, |pupil| {
        pupil.fused(1, 15, 60);
    });
}

#[test]
fn every_weapon_has_its_mission() {
    for weapon in WeaponKind::ALL {
        let mission = mission_of(weapon);
        assert_eq!(mission.weapon(), weapon);
        assert!(!mission.title.is_empty());
        assert!(!mission.steps.is_empty());
        assert!(mission.steps.iter().all(|step| !step.tips.is_empty()));
    }
}

#[test]
fn missions_start_at_rest_on_the_pupils_turn() {
    for weapon in WeaponKind::ALL {
        let course = easy(weapon);
        let game = course.game();
        assert_eq!(game.phase(), Phase::Action, "{weapon:?}");
        assert_eq!(game.active_player(), Some(PUPIL), "{weapon:?}");
        assert_eq!(game.selected_weapon(), weapon);
        assert!(game.world().is_settled(), "{weapon:?}");
        for unit in game.units() {
            assert!(!game.world().rect_blocked(unit.rect()), "{weapon:?}");
            assert!(unit.is_grounded(game.world()), "{weapon:?}");
        }
        assert!(!course.marks().is_empty(), "{weapon:?}");
    }
}

#[test]
fn nothing_is_won_without_acting() {
    for weapon in WeaponKind::ALL {
        let mut pupil = Pupil::at(weapon, Level::Easy);
        pupil.wait(300);
        pupil.order(Command::SkipTurn);
        pupil.next_turn();
        assert_eq!(pupil.course.step(), 0, "{weapon:?}");
        let shelled = (weapon == WeaponKind::Interceptor).then_some(Outcome::Lost(Defeat::Hurt));
        assert_eq!(pupil.course.outcome(), shelled, "{weapon:?}");
    }
}

#[test]
fn each_goal_shows_where_to_act() {
    let kinds = |weapon| -> Vec<MarkKind> {
        let course = easy(weapon);
        course.marks().iter().map(|mark| mark.kind).collect()
    };
    assert_eq!(kinds(WeaponKind::Rocket), [MarkKind::Target; 2]);
    assert_eq!(kinds(WeaponKind::Drill), [MarkKind::Zone]);
    assert_eq!(kinds(WeaponKind::RockWall), [MarkKind::Work]);
}

#[test]
fn a_fallen_target_counts_and_loses_its_mark() {
    let mut pupil = Pupil::at(WeaponKind::Rocket, Level::Easy);
    assert_eq!(pupil.course.progress(), Some((0, 2)));
    pupil.throw(45, 41);
    pupil.next_turn();
    assert_eq!(pupil.course.progress(), Some((1, 2)));
    assert_eq!(pupil.course.marks().len(), 1);
}

#[test]
fn work_progresses_up_to_its_goal() {
    let mut pupil = Pupil::at(WeaponKind::RockWall, Level::Easy);
    let (done, wanted) = pupil.course.progress().expect("a wall to build");
    assert_eq!(done, 0);
    pupil.walk_to(316);
    pupil.fire();
    pupil.reach(1);
    assert!(wanted > 0);
    assert_eq!(pupil.course.progress(), None);
}

#[test]
fn a_finished_mission_has_no_marks_left() {
    steady(WeaponKind::Grenade, Level::Easy, |pupil| {
        pupil.fused(3, 50, 45);
        pupil.wins();
        assert!(pupil.course.marks().is_empty());
        assert_eq!(pupil.course.progress(), None);
        assert_eq!(pupil.course.ended_ticks(), 0);
        pupil.wait(500);
        assert_eq!(pupil.course.ended_ticks(), 500);
        assert_eq!(pupil.course.outcome(), Some(Outcome::Won));
    });
}

#[test]
fn motionless_targets_never_take_a_turn() {
    let mut pupil = Pupil::at(WeaponKind::FragGrenade, Level::Easy);
    pupil.order(Command::SkipTurn);
    for _ in 0..PATIENCE {
        assert_eq!(pupil.course.game().active_player(), Some(PUPIL));
        assert_ne!(pupil.course.game().phase(), Phase::TurnIntro);
        pupil.wait(1);
    }
}

#[test]
fn the_grapple_comes_back_after_a_swing() {
    let mut pupil = Pupil::at(WeaponKind::Grapple, Level::Easy);
    pupil.walk_to(300);
    pupil.aim(60);
    pupil.fire();
    assert_ne!(
        pupil.course.game().selected_weapon(),
        WeaponKind::Grapple,
        "the rope is out"
    );
    pupil.hold(Buttons::JUMP, 1);
    pupil.wait(1);
    assert_eq!(pupil.course.game().selected_weapon(), WeaponKind::Grapple);
}

#[test]
fn a_dead_pupil_loses() {
    let mut pupil = Pupil::at(WeaponKind::RockWall, Level::Easy);
    pupil.until(Buttons::RIGHT, |course| course.outcome().is_some());
    assert_eq!(pupil.course.outcome(), Some(Outcome::Lost(Defeat::Dead)));
}

#[test]
fn hints_follow_the_drill() {
    let mut pupil = Pupil::at(WeaponKind::Drill, Level::Easy);
    assert_eq!(pupil.course.tips(), [Tip::Fire]);
    pupil.fire();
    assert_eq!(pupil.course.tips(), [Tip::Dig]);
}

#[test]
fn hints_change_on_the_rope() {
    let mut pupil = Pupil::at(WeaponKind::Grapple, Level::Easy);
    assert_eq!(pupil.course.tips(), [Tip::Aim, Tip::Fire]);
    pupil.walk_to(300);
    pupil.aim(60);
    pupil.fire();
    assert_eq!(pupil.course.tips(), [Tip::Swing, Tip::Reel, Tip::Release]);
}

#[test]
fn the_pill_is_swallowed_before_any_aim() {
    let mut pupil = Pupil::at(WeaponKind::TimePill, Level::Easy);
    assert_eq!(pupil.course.tips(), [Tip::Fire]);
    pupil.fire();
    pupil.reach(1);
    pupil.until(Buttons::empty(), |course| !course.tips().is_empty());
    assert_eq!(pupil.course.tips(), [Tip::Aim, Tip::Fire]);
}

#[test]
fn hints_wait_for_the_end_of_the_shot() {
    let mut pupil = Pupil::at(WeaponKind::Dynamite, Level::Easy);
    assert_eq!(pupil.course.tips(), [Tip::Move, Tip::Fire]);
    pupil.fire();
    assert_eq!(pupil.course.tips(), [Tip::Move]);
    pupil.until(Buttons::empty(), |course| {
        course.game().phase() == Phase::Resolve
    });
    assert!(pupil.course.tips().is_empty());
}

#[test]
fn the_stage_shows_every_actor_and_every_goal() {
    for weapon in WeaponKind::ALL {
        let course = easy(weapon);
        let stage = course.stage();
        let whole = |area: IRect| stage.union(&area) == stage;
        assert!(
            course.game().units().iter().all(|unit| whole(unit.rect())),
            "{weapon:?}"
        );
        assert!(
            course.marks().iter().all(|mark| whole(mark.area)),
            "{weapon:?}"
        );
        let landmark = mission_of(weapon).landmark;
        assert!(landmark.is_empty() || whole(landmark), "{weapon:?}");
        assert!(stage.width() <= 216 && stage.height() <= 170, "{weapon:?}");
    }
}

#[test]
fn the_bubble_holds_against_the_armed_mine() {
    steady(WeaponKind::Bubble, Level::Easy, |pupil| {
        assert_eq!(pupil.course.game().mines().len(), 1);
        pupil.fire();
        assert_eq!(pupil.course.outcome(), None);
        pupil.until(Buttons::RIGHT, |course| course.outcome().is_some());
        pupil.wins();
        assert!(pupil.course.game().mines().is_empty());
    });
}

#[test]
fn walking_on_the_mine_without_the_bubble_loses() {
    let mut pupil = Pupil::at(WeaponKind::Bubble, Level::Easy);
    pupil.until(Buttons::RIGHT, |course| course.outcome().is_some());
    assert_eq!(pupil.course.outcome(), Some(Outcome::Lost(Defeat::Hurt)));
}

#[test]
fn a_blessed_grenade_sweeps_the_three_targets() {
    steady(WeaponKind::BlessedGrenade, Level::Easy, |pupil| {
        pupil.fused(3, 15, 60);
    });
}

#[test]
fn a_bunch_of_bananas_reaches_both_targets() {
    steady(WeaponKind::Banana, Level::Easy, |pupil| {
        pupil.fused(3, 50, 45);
    });
}

#[test]
fn napalm_scorches_the_three_targets() {
    steady(WeaponKind::Napalm, Level::Easy, |pupil| {
        pupil.point(379, 128);
    });
}

fn release_the_sheep() -> Pupil {
    let mut pupil = Pupil::at(WeaponKind::Sheep, Level::Easy);
    pupil.fire();
    pupil
}

#[test]
fn the_sheep_is_blown_up_beside_the_target() {
    steady(WeaponKind::Sheep, Level::Easy, |pupil| {
        pupil.fire();
        pupil.blow_the_sheep_at(381);
    });
}

#[test]
fn a_sheep_left_alone_runs_past_the_target() {
    let mut pupil = release_the_sheep();
    pupil.until(Buttons::empty(), |course| {
        course.game().walkers().is_empty()
    });
    pupil.wait(120);
    assert_ne!(pupil.course.outcome(), Some(Outcome::Won));
    assert!(pupil.course.game().units()[1].alive);
}

#[test]
fn the_missile_goes_round_the_wall() {
    steady(WeaponKind::HomingMissile, Level::Easy, |pupil| {
        pupil.mark_first_target();
        pupil.throw(70, 90);
    });
}

#[test]
fn every_subject_has_three_levels() {
    for subject in subjects() {
        let ammo = Level::ALL.map(|level| {
            let mission = Mission::of(subject, level);
            assert_eq!(mission.subject, subject);
            assert!(!mission.title.is_empty());
            assert!(!mission.steps.is_empty());
            mission.ammo
        });
        match subject {
            Subject::Weapon(_) => assert_eq!(ammo[0], -1, "{subject:?}"),
            Subject::Vehicle(_) => assert_eq!(ammo, [-1; 3], "{subject:?}"),
        }
    }
}

#[test]
fn every_level_starts_at_rest_with_its_ammunition() {
    for subject in subjects() {
        for level in Level::ALL {
            let course = Course::new(subject, level);
            let game = course.game();
            let mission = course.mission();
            assert_eq!(course.level(), level);
            assert_eq!(game.phase(), Phase::Action, "{subject:?}");
            assert_eq!(game.ammo(PUPIL, mission.weapon()), mission.ammo);
            assert!(game.world().is_settled(), "{subject:?}");
            assert_eq!(game.wind(), mission.wind);
            for unit in game.units() {
                assert!(unit.is_grounded(game.world()), "{subject:?}");
            }
        }
    }
}

#[test]
fn vehicle_missions_park_their_vehicle() {
    for kind in [
        VehicleKind::Tank,
        VehicleKind::Helicopter,
        VehicleKind::Borer,
        VehicleKind::Submarine,
    ] {
        let mut course = Course::new(Subject::Vehicle(kind), Level::Easy);
        let parked = course.game().vehicles()[0].pos;
        assert_eq!(course.game().vehicles()[0].kind, kind);
        for _ in 0..120 {
            course.tick(TickInput::default());
        }
        assert_eq!(course.game().vehicles()[0].pos, parked, "{kind:?}");
    }
}

fn waste_a_shot(pupil: &mut Pupil) {
    pupil.throw(80, 10);
    pupil.next_turn();
}

#[test]
fn the_last_rocket_is_waited_for_before_losing() {
    let mut pupil = Pupil::at(WeaponKind::Rocket, Level::Hard);
    waste_a_shot(&mut pupil);
    waste_a_shot(&mut pupil);
    assert_eq!(pupil.course.outcome(), None);
    pupil.throw(80, 30);
    assert!(!pupil.course.game().projectiles().is_empty());
    while !pupil.course.game().projectiles().is_empty() {
        assert_eq!(pupil.course.outcome(), None);
        pupil.wait(1);
    }
    pupil.until(Buttons::empty(), |course| course.outcome().is_some());
    assert_eq!(pupil.course.outcome(), Some(Outcome::Lost(Defeat::Empty)));
}

#[test]
fn a_walking_sheep_is_waited_for_before_losing() {
    let mut pupil = Pupil::at(WeaponKind::Sheep, Level::Hard);
    pupil.hold(Buttons::LEFT, 30);
    pupil.wait(1);
    assert_eq!(pupil.course.outcome(), None);
    pupil.fire();
    assert!(!pupil.course.game().walkers().is_empty());
    while !pupil.course.game().walkers().is_empty() {
        assert_eq!(pupil.course.outcome(), None);
        pupil.wait(1);
    }
    pupil.until(Buttons::empty(), |course| course.outcome().is_some());
    assert_eq!(pupil.course.outcome(), Some(Outcome::Lost(Defeat::Empty)));
}

#[test]
fn a_turret_catches_the_walker() {
    steady(WeaponKind::Turret, Level::Easy, |pupil| {
        pupil.point(330, 129);
    });
}

#[test]
fn one_turret_covers_both_walkers() {
    steady(WeaponKind::Turret, Level::Medium, |pupil| {
        pupil.order(Command::SetTarget(IVec2 {
            x: 280 + 30,
            y: 129,
        }));
        pupil.fire();
    });
}

#[test]
fn two_rockets_wreck_the_enemy_turret() {
    steady(WeaponKind::Turret, Level::Hard, |pupil| {
        pupil.order(Command::SelectWeapon(WeaponKind::Rocket));
        pupil.throw(40, 60);
        pupil.next_turn();
        pupil.order(Command::SelectWeapon(WeaponKind::Rocket));
        pupil.throw(40, 60);
    });
}

#[test]
fn the_ammunition_left_is_counted_only_when_it_is_limited() {
    let rocket = Subject::Weapon(WeaponKind::Rocket);
    assert_eq!(Course::new(rocket, Level::Easy).ammo_left(), None);
    assert_eq!(Course::new(rocket, Level::Medium).ammo_left(), None);
    assert_eq!(Course::new(rocket, Level::Hard).ammo_left(), Some(3));
}

#[test]
fn shot_stars_follow_their_limits() {
    let par = Par::Shots { three: 2, two: 3 };
    assert_eq!(par.stars(0, 90_000), 3);
    assert_eq!(par.stars(2, 90_000), 3);
    assert_eq!(par.stars(3, 0), 2);
    assert_eq!(par.stars(4, 0), 1);
    assert_eq!(par.stars(u8::MAX, 0), 1);
}

#[test]
fn time_stars_follow_their_limits() {
    let par = Par::Seconds { three: 20, two: 40 };
    assert_eq!(par.stars(9, 1200), 3);
    assert_eq!(par.stars(0, 1201), 2);
    assert_eq!(par.stars(0, 2400), 2);
    assert_eq!(par.stars(0, 2401), 1);
}

#[test]
fn a_level_won_slowly_is_worth_one_star() {
    let mut pupil = Pupil::at(WeaponKind::Teleporter, Level::Easy);
    assert_eq!(pupil.course.stars(), MAX_STARS);
    pupil.wait(6000);
    assert_eq!(pupil.course.stars(), 1);
    pupil.point(405, 124);
    pupil.until(Buttons::empty(), |course| course.outcome().is_some());
    assert_eq!(pupil.course.outcome(), Some(Outcome::Won));
    assert_eq!(pupil.course.stars(), 1);
}

#[test]
fn a_won_level_keeps_its_stars() {
    steady(WeaponKind::Teleporter, Level::Easy, |pupil| {
        pupil.point(405, 124);
        pupil.wins();
        pupil.wait(6000);
        assert_eq!(pupil.course.stars(), MAX_STARS);
    });
}

#[test]
fn a_lost_level_is_worth_no_star() {
    let mut pupil = Pupil::at(WeaponKind::Dynamite, Level::Easy);
    pupil.walk_to(328);
    pupil.fire();
    pupil.until(Buttons::empty(), |course| course.outcome().is_some());
    assert_eq!(pupil.course.stars(), 0);
}

fn fired(course: &Course) -> usize {
    course
        .game()
        .events()
        .iter()
        .filter(|event| matches!(event, GameEvent::WeaponFired { unit, .. } if *unit == PUPIL))
        .count()
}

fn everything_lies_still(course: &Course) -> bool {
    let game = course.game();
    game.projectiles().is_empty()
        && game.world().is_settled()
        && game
            .units()
            .iter()
            .filter(|unit| unit.alive)
            .all(|unit| unit.is_grounded(game.world()))
}

fn pupil_acts(course: &Course) -> bool {
    course.game().phase() == Phase::Action && course.game().active_player() == Some(PUPIL)
}

fn fire_once(pupil: &mut Pupil) {
    if pupil
        .course
        .game()
        .selected_weapon()
        .spec()
        .aiming
        .needs_target()
    {
        let at = pupil.course.pupil().rect();
        let target = IVec2 {
            x: at.max_x + 12,
            y: at.max_y,
        };
        pupil.order(Command::SetTarget(target));
    }
    pupil.hold(Buttons::FIRE, 20);
    pupil.wait(1);
}

fn flies_on_its_own(weapon: WeaponKind) -> bool {
    !matches!(
        weapon,
        WeaponKind::Airstrike | WeaponKind::AtomicBomb | WeaponKind::Napalm | WeaponKind::Sheep
    )
}

fn nothing_moves(course: &Course) -> bool {
    let game = course.game();
    everything_lies_still(course)
        && game.walkers().is_empty()
        && game.drill().is_none()
        && game.rope().is_none()
        && game.mines().iter().all(|mine| mine.fuse.is_none())
        && game
            .buildings()
            .iter()
            .all(|building| building.shots.is_empty())
}

#[test]
fn the_pupil_is_never_frozen_after_a_shot() {
    let mut frozen = Vec::new();
    for weapon in WeaponKind::ALL {
        for level in Level::ALL {
            let mut pupil = Pupil::at(weapon, level);
            fire_once(&mut pupil);
            let mut idle = 0;
            let mut longest = 0;
            let mut cut_short = false;
            for tick in 0..1200 {
                pupil.wait(1);
                let course = &pupil.course;
                let resolving = course.game().phase() == Phase::Resolve
                    && course.game().active_player() == Some(PUPIL)
                    && course.pupil().alive
                    && course.outcome().is_none();
                cut_short |= resolving
                    && tick < 500
                    && flies_on_its_own(weapon)
                    && !course.game().projectiles().is_empty();
                idle = if resolving && nothing_moves(course) {
                    idle + 1
                } else {
                    0
                };
                longest = longest.max(idle);
            }
            if longest > 20 || cut_short {
                frozen.push((weapon, level, longest, cut_short));
            }
        }
    }
    assert!(frozen.is_empty(), "{frozen:?}");
}

#[test]
fn the_weapon_comes_back_a_quarter_second_after_the_dust() {
    let mut rocket = Pupil::at(WeaponKind::Rocket, Level::Easy);
    rocket.throw(80, 10);
    let mut fist = Pupil::at(WeaponKind::Fist, Level::Easy);
    fist.fire();
    for mut pupil in [rocket, fist] {
        assert_eq!(fired(&pupil.course), 1);
        pupil.until(Buttons::empty(), everything_lies_still);
        let mut ticks = 0;
        while !pupil_acts(&pupil.course) {
            pupil.wait(1);
            ticks += 1;
            assert!(ticks <= 20, "{:?}", pupil.course.mission().subject);
        }
    }
}

#[test]
fn the_pupil_walks_while_the_shot_flies() {
    let mut pupil = Pupil::at(WeaponKind::Grenade, Level::Easy);
    pupil.fused(5, 50, 45);
    let start = pupil.x();
    let mut flight = 0;
    while !pupil.course.game().projectiles().is_empty() {
        assert_eq!(pupil.course.game().phase(), Phase::Retreat);
        pupil.hold(Buttons::RIGHT, 1);
        flight += 1;
    }
    assert!(flight > 180);
    assert!(pupil.x() > start);
}

#[test]
fn the_pupil_keeps_the_retreat_when_a_walker_comes_next() {
    let mut pupil = Pupil::medium(WeaponKind::Mine);
    pupil.walk_to(360);
    pupil.hold(Buttons::FIRE, 1);
    let mut ticks = 1;
    while pupil.course.game().phase() == Phase::Retreat {
        pupil.wait(1);
        ticks += 1;
    }
    assert_eq!(ticks, RETREAT_TICKS);
}

#[test]
fn a_fire_button_held_through_the_shot_does_not_shoot_again() {
    let mut pupil = Pupil::at(WeaponKind::Rocket, Level::Easy);
    pupil.throw(80, 10);
    pupil.hold(Buttons::FIRE, 400);
    assert!(pupil_acts(&pupil.course));
    assert_eq!(fired(&pupil.course), 1);
    pupil.wait(1);
    pupil.throw(80, 10);
    assert_eq!(fired(&pupil.course), 2);
}

#[test]
fn a_weapon_change_during_the_charge_or_the_flight_is_ignored() {
    let mut pupil = Pupil::at(WeaponKind::Turret, Level::Hard);
    pupil.order(Command::SelectWeapon(WeaponKind::Rocket));
    pupil.hold(Buttons::FIRE, 5);
    pupil.step(
        Buttons::FIRE,
        vec![Command::SelectWeapon(WeaponKind::Turret)],
    );
    assert_eq!(pupil.course.game().selected_weapon(), WeaponKind::Rocket);
    pupil.wait(1);
    assert_eq!(fired(&pupil.course), 1);
    pupil.order(Command::SelectWeapon(WeaponKind::Turret));
    assert_eq!(pupil.course.game().selected_weapon(), WeaponKind::Rocket);
    pupil.until(Buttons::empty(), pupil_acts);
    pupil.order(Command::SelectWeapon(WeaponKind::Turret));
    assert_eq!(pupil.course.game().selected_weapon(), WeaponKind::Turret);
}

#[test]
fn a_turn_never_ends_with_a_sentry_shot_in_flight() {
    let mut pupil = Pupil::at(WeaponKind::Turret, Level::Easy);
    pupil.order(Command::SetTarget(IVec2 { x: 330, y: 129 }));
    pupil.fire();
    let mut seen = 0;
    let mut flew = false;
    let mut in_flight = false;
    for _ in 0..3000 {
        pupil.wait(1);
        let game = pupil.course.game();
        let turns = game
            .events()
            .iter()
            .filter(|event| matches!(event, GameEvent::TurnStarted { .. }))
            .count();
        assert!(turns == seen || !in_flight);
        seen = turns;
        in_flight = game
            .buildings()
            .iter()
            .any(|building| !building.shots.is_empty());
        flew |= in_flight;
    }
    assert!(flew);
}

#[test]
fn a_counted_lesson_spends_one_turn_at_a_time() {
    for kind in [
        VehicleKind::Tank,
        VehicleKind::Helicopter,
        VehicleKind::Borer,
    ] {
        let mut course = Course::new(Subject::Vehicle(kind), Level::Hard);
        let total = course.turns_left().expect("counted turns");
        for spent in 1..total {
            course.tick(TickInput {
                buttons: Buttons::empty(),
                commands: vec![Command::SkipTurn],
            });
            for _ in 0..600 {
                if pupil_acts(&course) {
                    break;
                }
                course.tick(TickInput::default());
            }
            assert_eq!(course.turns_left(), Some(total - spent), "{kind:?}");
        }
    }
}

#[test]
fn every_second_weapon_is_announced() {
    for subject in subjects() {
        for level in Level::ALL {
            let course = Course::new(subject, level);
            let mission = course.mission();
            let second = WeaponKind::ALL
                .into_iter()
                .any(|weapon| weapon != mission.weapon() && course.game().ammo(PUPIL, weapon) != 0);
            let announced = mission
                .steps
                .iter()
                .any(|step| step.tips.contains(&Tip::Switch));
            let pill = subject == Subject::Weapon(WeaponKind::TimePill);
            assert_eq!(announced, second && !pill, "{subject:?} {level:?}");
        }
    }
    let turret = Course::new(Subject::Weapon(WeaponKind::Turret), Level::Hard);
    assert_eq!(turret.other_weapon(), Some(WeaponKind::Rocket));
    let rocket = Course::new(Subject::Weapon(WeaponKind::Rocket), Level::Easy);
    assert_eq!(rocket.other_weapon(), None);
}

#[test]
fn the_rifle_comes_after_the_fort() {
    let mut pupil = Pupil::hard(WeaponKind::Fort);
    pupil.fire();
    pupil.next_turn();
    assert_eq!(pupil.course.game().selected_weapon(), WeaponKind::Rifle);
}

#[test]
fn raising_the_fan_is_the_first_step() {
    let mut pupil = Pupil::at(WeaponKind::Fan, Level::Easy);
    assert_eq!(pupil.course.step(), 0);
    pupil.point(256, 129);
    pupil.reach(1);
    assert_eq!(pupil.course.game().buildings().len(), 1);
    assert_eq!(pupil.course.outcome(), None);
}
