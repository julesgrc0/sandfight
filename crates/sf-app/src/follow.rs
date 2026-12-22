use crate::anim::Spring;
use crate::interp::mean;
use sf_game::{Flyover, FlyoverKind, Game, Phase};

const PROJECTILE_RATE: f32 = 20.0;
const UNIT_RATE: f32 = 12.0;
const MAX_SPEED: f32 = 480.0;
const SETTLE_DISTANCE: f32 = 0.1;
const SETTLE_SPEED: f32 = 4.0;
const INSTANT_STEP: f32 = 1.0;
const PLANE_FOCUS_DEPTH: i32 = 20;

pub struct Follow {
    pub focus: (f32, f32),
    spring: Spring,
    started: bool,
}

impl Default for Follow {
    fn default() -> Follow {
        Follow::new()
    }
}

fn flyover_target(game: &Game, kind: impl Fn(FlyoverKind) -> bool) -> Option<(f32, f32)> {
    let width = game.world().width();
    game.flyovers()
        .iter()
        .find(|flyover| kind(flyover.kind))
        .map(|flyover| {
            (
                flyover.center_x(game.tick(), width) as f32,
                (flyover.top(game.world().height()) + PLANE_FOCUS_DEPTH) as f32,
            )
        })
}

fn is_loaded_attacker(flyover: &Flyover) -> bool {
    matches!(
        flyover.kind,
        FlyoverKind::Strike { .. } | FlyoverKind::Bomber { .. }
    ) && !flyover.cargo.is_empty()
}

fn target_of(game: &Game) -> ((f32, f32), f32) {
    if game.phase() == Phase::Drop
        && let Some(point) = flyover_target(game, |kind| kind == FlyoverKind::Transport)
    {
        return (point, UNIT_RATE);
    }
    if let Some(flyover) = game
        .flyovers()
        .iter()
        .find(|flyover| is_loaded_attacker(flyover))
    {
        let width = game.world().width();
        let point = (
            flyover.center_x(game.tick(), width) as f32,
            (flyover.top(game.world().height()) + PLANE_FOCUS_DEPTH) as f32,
        );
        return (point, PROJECTILE_RATE);
    }
    let shards: Vec<(f32, f32)> = game
        .projectiles()
        .iter()
        .filter(|projectile| projectile.shard)
        .map(|projectile| {
            let cell = projectile.pos.floor();
            (cell.x as f32, cell.y as f32)
        })
        .collect();
    if !shards.is_empty() {
        return (mean(&shards), PROJECTILE_RATE);
    }
    if let Some(projectile) = game.projectiles().last() {
        let cell = projectile.pos.floor();
        return ((cell.x as f32, cell.y as f32), PROJECTILE_RATE);
    }
    if let Some(walker) = game.walkers().last() {
        let center = walker.body.center();
        return ((center.x as f32, center.y as f32), UNIT_RATE);
    }
    if let Some(unit) = game
        .active_unit()
        .and_then(|id| game.units().get(usize::from(id)))
    {
        let center = unit.center();
        return ((center.x as f32, center.y as f32), UNIT_RATE);
    }
    (
        (
            (game.world().width() / 2) as f32,
            (game.world().height() / 2) as f32,
        ),
        UNIT_RATE,
    )
}

pub fn shot_in_flight(game: &Game) -> bool {
    !game.projectiles().is_empty()
        || !game.walkers().is_empty()
        || game.flyovers().iter().any(is_loaded_attacker)
}

pub fn transport_in_view(game: &Game) -> bool {
    game.phase() == Phase::Drop
        && flyover_target(game, |kind| kind == FlyoverKind::Transport).is_some()
}

pub fn active_unit_center(game: &Game) -> Option<(f32, f32)> {
    let unit = game
        .active_unit()
        .and_then(|id| game.units().get(usize::from(id)))?;
    let center = unit.center();
    Some((center.x as f32, center.y as f32))
}

impl Follow {
    pub fn new() -> Follow {
        Follow {
            focus: (0.0, 0.0),
            spring: Spring::default(),
            started: false,
        }
    }

    pub fn restart_from(&mut self, center: (f32, f32)) {
        self.focus = center;
        self.spring = Spring::at(center);
        self.started = true;
    }

    pub fn update(
        &mut self,
        game: &Game,
        dt: f32,
        manual_pan: bool,
        camera_center: (f32, f32),
        lead: (f32, f32),
    ) -> (f32, f32) {
        if manual_pan {
            self.restart_from(camera_center);
            return self.focus;
        }
        let (target, rate) = target_of(game);
        let target = (target.0 + lead.0, target.1 + lead.1);
        self.chase(target, rate, dt)
    }

    pub fn at_focus(&self, target: (f32, f32), distance: f32) -> bool {
        (self.focus.0 - target.0).abs() < distance && (self.focus.1 - target.1).abs() < distance
    }

    pub fn update_to(&mut self, target: (f32, f32), dt: f32) -> (f32, f32) {
        self.chase(target, UNIT_RATE, dt)
    }

    fn chase(&mut self, target: (f32, f32), rate: f32, dt: f32) -> (f32, f32) {
        if !self.started || dt >= INSTANT_STEP {
            self.restart_from(target);
        } else {
            self.spring.step(target, rate, MAX_SPEED, dt);
            let close = (self.spring.position.0 - target.0).abs() < SETTLE_DISTANCE
                && (self.spring.position.1 - target.1).abs() < SETTLE_DISTANCE
                && self.spring.speed() < SETTLE_SPEED;
            if close {
                self.spring = Spring::at(target);
            }
            self.focus = self.spring.position;
        }
        self.focus
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_game::game_in_action;
    use sf_core::IVec2;
    use sf_game::{Buttons, Command, GameSettings, TickInput, WeaponKind};

    const FRAME: f32 = 1.0 / 60.0;

    fn fire_until_projectile(game: &mut Game) {
        let hold = TickInput {
            buttons: Buttons::FIRE,
            commands: Vec::new(),
        };
        for _ in 0..30 {
            game.step(&hold);
        }
        for _ in 0..30 {
            game.step(&TickInput::default());
            if !game.projectiles().is_empty() {
                return;
            }
        }
    }

    fn unit_center(game: &Game) -> (f32, f32) {
        let center = game.units()[usize::from(game.active_unit().unwrap())].center();
        (center.x as f32, center.y as f32)
    }

    fn started_game(phase: Phase) -> Game {
        let mut game = Game::new(GameSettings::default(), 2, &crate::test_game::arena(), 1);
        while game.phase() != phase {
            game.step(&TickInput::default());
        }
        game.step(&TickInput::default());
        game
    }

    #[test]
    fn update_to_eases_toward_the_target_and_settles() {
        let mut follow = Follow::new();
        follow.restart_from((0.0, 0.0));
        let first = follow.update_to((100.0, 50.0), FRAME);
        assert!(first.0 > 0.0 && first.0 < 100.0);
        let mut focus = first;
        for _ in 0..600 {
            focus = follow.update_to((100.0, 50.0), FRAME);
        }
        assert_eq!(focus, (100.0, 50.0));
    }

    #[test]
    fn update_to_starts_on_the_target_after_a_long_pause() {
        let mut follow = Follow::new();
        assert_eq!(follow.update_to((40.0, 20.0), 2.0), (40.0, 20.0));
    }

    #[test]
    fn camera_follows_the_transport_during_drop() {
        let mut game = started_game(Phase::Drop);
        for _ in 0..30 {
            game.step(&TickInput::default());
        }
        let flyover = &game.flyovers()[0];
        let expected = (
            flyover.center_x(game.tick(), game.world().width()) as f32,
            (flyover.top(game.world().height()) + 20) as f32,
        );
        let mut follow = Follow::new();
        assert_eq!(
            follow.update(&game, 2.0, false, (0.0, 0.0), (0.0, 0.0)),
            expected
        );
    }

    #[test]
    fn camera_follows_the_jet_until_release() {
        let mut game = game_in_action();
        let command = |command| TickInput {
            buttons: Buttons::empty(),
            commands: vec![command],
        };
        game.step(&command(Command::SelectWeapon(WeaponKind::Airstrike)));
        game.step(&command(Command::SetTarget(IVec2 { x: 80, y: 40 })));
        game.step(&TickInput {
            buttons: Buttons::FIRE,
            commands: Vec::new(),
        });
        let mut follow = Follow::new();
        let mut tracked_jet = false;
        for _ in 0..200 {
            game.step(&TickInput::default());
            let boarded = game
                .flyovers()
                .iter()
                .find(|flyover| {
                    matches!(flyover.kind, FlyoverKind::Strike { .. }) && !flyover.cargo.is_empty()
                })
                .cloned();
            let focus = follow.update(&game, 2.0, false, (0.0, 0.0), (0.0, 0.0));
            if let Some(flyover) = boarded {
                tracked_jet = true;
                assert_eq!(
                    focus,
                    (
                        flyover.center_x(game.tick(), game.world().width()) as f32,
                        (flyover.top(game.world().height()) + 20) as f32
                    )
                );
            } else if let Some(projectile) = game.projectiles().last() {
                let cell = projectile.pos.floor();
                assert_eq!(focus, (cell.x as f32, cell.y as f32));
                assert!(tracked_jet);
                return;
            }
        }
        panic!("the jet never released a missile");
    }

    #[test]
    fn camera_follows_the_loaded_bomber() {
        let mut game = game_in_action();
        let command = |command| TickInput {
            buttons: Buttons::empty(),
            commands: vec![command],
        };
        game.step(&command(Command::SelectWeapon(WeaponKind::AtomicBomb)));
        game.step(&command(Command::SetTarget(IVec2 { x: 80, y: 40 })));
        game.step(&TickInput {
            buttons: Buttons::FIRE,
            commands: Vec::new(),
        });
        assert!(shot_in_flight(&game));
        let flyover = game.flyovers()[0].clone();
        assert!(matches!(flyover.kind, FlyoverKind::Bomber { .. }));
        let mut follow = Follow::new();
        assert_eq!(
            follow.update(&game, 2.0, false, (0.0, 0.0), (0.0, 0.0)),
            (
                flyover.center_x(game.tick(), game.world().width()) as f32,
                (flyover.top(game.world().height()) + 20) as f32
            )
        );
    }

    #[test]
    fn first_update_places_the_focus_on_the_active_unit() {
        let game = game_in_action();
        let mut follow = Follow::new();
        assert_eq!(
            follow.update(&game, FRAME, false, (0.0, 0.0), (0.0, 0.0)),
            unit_center(&game)
        );
    }

    #[test]
    fn follow_prefers_projectiles_and_converges_without_overshoot() {
        let mut game = game_in_action();
        let mut follow = Follow::new();
        follow.update(&game, FRAME, false, (0.0, 0.0), (0.0, 0.0));
        fire_until_projectile(&mut game);
        let projectile = game.projectiles().last().expect("projectile").pos.floor();
        let target = (projectile.x as f32, projectile.y as f32);
        let distance = |focus: (f32, f32)| (focus.0 - target.0).hypot(focus.1 - target.1);
        let mut previous = distance(follow.focus);
        assert!(previous > 0.0);
        for _ in 0..240 {
            let focus = follow.update(&game, FRAME, false, (0.0, 0.0), (0.0, 0.0));
            assert!(distance(focus) <= previous);
            previous = distance(focus);
        }
        assert_eq!(follow.focus, target);
    }

    #[test]
    fn projectiles_are_followed_faster_than_units() {
        let mut game = game_in_action();
        let mut slow = Follow::new();
        slow.restart_from((0.0, 0.0));
        let unit = unit_center(&game);
        slow.update(&game, FRAME, false, (0.0, 0.0), (0.0, 0.0));
        let unit_progress = slow.focus.0 / unit.0;
        fire_until_projectile(&mut game);
        let projectile = game.projectiles().last().unwrap().pos.floor();
        let mut fast = Follow::new();
        fast.restart_from((0.0, 0.0));
        fast.update(&game, FRAME, false, (0.0, 0.0), (0.0, 0.0));
        let projectile_progress = fast.focus.0 / projectile.x as f32;
        assert!(projectile_progress > unit_progress);
    }

    #[test]
    fn follow_is_independent_of_the_frame_rate() {
        let game = game_in_action();
        let after_a_third_of_a_second = |rate: u32| {
            let mut follow = Follow::new();
            follow.restart_from((0.0, 0.0));
            for _ in 0..(rate / 3) {
                follow.update(&game, 1.0 / rate as f32, false, (0.0, 0.0), (0.0, 0.0));
            }
            follow.focus
        };
        let reference = after_a_third_of_a_second(60);
        for rate in [30, 120, 240] {
            let focus = after_a_third_of_a_second(rate);
            assert!((focus.0 - reference.0).abs() < 1.5, "{rate}");
            assert!((focus.1 - reference.1).abs() < 1.5, "{rate}");
        }
    }

    fn travel(rate: u32, zoom: f32) -> (f32, f32, bool) {
        let game = game_in_action();
        let unit = unit_center(&game);
        let mut follow = Follow::new();
        follow.restart_from((unit.0 - 300.0, unit.1));
        let mut previous = follow.focus;
        let mut largest = 0.0f32;
        let frame = 1.0 / rate as f32;
        for index in 1..=(rate * 3) {
            let focus = follow.update(&game, frame, false, (0.0, 0.0), (0.0, 0.0));
            largest = largest.max((focus.0 - previous.0).hypot(focus.1 - previous.1) * zoom);
            previous = focus;
            if focus == unit {
                return (largest, index as f32 * frame, true);
            }
        }
        (largest, 3.0, false)
    }

    #[test]
    fn a_far_target_is_reached_in_small_steps() {
        let (largest, seconds, reached) = travel(60, 3.0);
        assert!(reached);
        assert!(largest <= 25.0, "{largest}");
        assert!(seconds < 1.2, "{seconds}");
    }

    #[test]
    fn the_first_step_toward_a_far_target_is_gentle() {
        let game = game_in_action();
        let unit = unit_center(&game);
        let mut follow = Follow::new();
        follow.restart_from((unit.0 - 300.0, unit.1));
        let focus = follow.update(&game, FRAME, false, (0.0, 0.0), (0.0, 0.0));
        assert!((focus.0 - (unit.0 - 300.0)) * 3.0 < 20.0);
    }

    #[test]
    fn the_far_target_trajectory_matches_at_other_frame_rates() {
        let reference = travel(60, 3.0).1;
        for rate in [30, 144] {
            let (_, seconds, reached) = travel(rate, 3.0);
            assert!(reached, "{rate}");
            assert!((seconds - reference).abs() < 0.1, "{rate} {seconds}");
        }
    }

    #[test]
    fn manual_pan_hands_the_camera_position_to_the_focus() {
        let mut game = game_in_action();
        let mut follow = Follow::new();
        follow.update(&game, FRAME, false, (0.0, 0.0), (0.0, 0.0));
        fire_until_projectile(&mut game);
        let panned = (12.0, 34.0);
        assert_eq!(
            follow.update(&game, FRAME, true, panned, (0.0, 0.0)),
            panned
        );
        assert_eq!(follow.focus, panned);
    }

    #[test]
    fn follow_resumes_from_the_panned_position_without_a_jump() {
        let game = game_in_action();
        let mut follow = Follow::new();
        let panned = (12.0, 34.0);
        follow.update(&game, FRAME, true, panned, (0.0, 0.0));
        let target = unit_center(&game);
        let resumed = follow.update(&game, FRAME, false, panned, (0.0, 0.0));
        let step = (resumed.0 - panned.0).hypot(resumed.1 - panned.1);
        let gap = (target.0 - panned.0).hypot(target.1 - panned.1);
        assert!(step > 0.0);
        assert!(step < gap * 0.2);
    }

    #[test]
    fn restart_from_makes_the_focus_glide_to_the_new_target() {
        let game = game_in_action();
        let mut follow = Follow::new();
        follow.update(&game, FRAME, false, (0.0, 0.0), (0.0, 0.0));
        follow.restart_from((5.0, 5.0));
        let resumed = follow.update(&game, FRAME, false, (0.0, 0.0), (0.0, 0.0));
        assert!(resumed != unit_center(&game));
        assert!(resumed.0 > 5.0);
    }

    #[test]
    fn lead_shifts_the_target_and_vanishes_when_zero() {
        let game = game_in_action();
        let unit = unit_center(&game);
        let mut follow = Follow::new();
        let focus = follow.update(&game, FRAME, false, (0.0, 0.0), (-3.0, 2.0));
        assert_eq!(focus, (unit.0 - 3.0, unit.1 + 2.0));
        let settled = follow.update(&game, 10.0, false, (0.0, 0.0), (0.0, 0.0));
        assert_eq!(settled, unit);
    }

    #[test]
    fn follow_falls_back_to_the_map_center() {
        let game = Game::new(
            sf_game::GameSettings::default(),
            2,
            &crate::test_game::arena(),
            1,
        );
        let mut follow = Follow::new();
        assert_eq!(
            follow.update(&game, FRAME, false, (0.0, 0.0), (0.0, 0.0)),
            (80.0, 45.0)
        );
    }

    fn charge_and_release(game: &mut Game, weapon: WeaponKind) {
        game.step(&TickInput {
            buttons: Buttons::empty(),
            commands: vec![Command::SelectWeapon(weapon)],
        });
        for _ in 0..30 {
            game.step(&TickInput {
                buttons: Buttons::FIRE,
                commands: Vec::new(),
            });
        }
        game.step(&TickInput::default());
    }

    fn settled_focus(game: &Game) -> (f32, f32) {
        Follow::new().update(game, 2.0, false, (0.0, 0.0), (0.0, 0.0))
    }

    #[test]
    fn a_clone_is_followed_until_it_explodes() {
        let mut game = game_in_action();
        charge_and_release(&mut game, WeaponKind::Clone);
        assert!(game.projectiles().is_empty());
        let mut followed = 0;
        for _ in 0..600 {
            let Some(walker) = game.walkers().last() else {
                break;
            };
            let center = walker.body.center();
            assert!(shot_in_flight(&game));
            assert_eq!(settled_focus(&game), (center.x as f32, center.y as f32));
            followed += 1;
            game.step(&TickInput::default());
        }
        assert!(followed > 30, "{followed}");
        assert!(game.walkers().is_empty());
        assert!(!shot_in_flight(&game));
    }

    #[test]
    fn the_camera_follows_the_middle_of_the_shards() {
        let mut game = game_in_action();
        charge_and_release(&mut game, WeaponKind::FragGrenade);
        for _ in 0..600 {
            if game.projectiles().iter().any(|projectile| projectile.shard) {
                break;
            }
            game.step(&TickInput::default());
        }
        for _ in 0..10 {
            game.step(&TickInput::default());
        }
        let cells: Vec<IVec2> = game
            .projectiles()
            .iter()
            .filter(|projectile| projectile.shard)
            .map(|projectile| projectile.pos.floor())
            .collect();
        assert!(cells.len() > 1, "{}", cells.len());
        let count = cells.len() as f32;
        let middle = (
            cells.iter().map(|cell| cell.x as f32).sum::<f32>() / count,
            cells.iter().map(|cell| cell.y as f32).sum::<f32>() / count,
        );
        assert_eq!(settled_focus(&game), middle);
    }
}
