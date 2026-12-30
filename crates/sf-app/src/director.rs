use crate::follow::shot_in_flight;
use crate::framing::Framing;
use crate::hud::hud_layout_for;
use crate::layout::ui_scale;
use sf_core::{IRect, IVec2};
use sf_game::{Behavior, Game, GameEvent, Motion, Phase, Unit};

const DAMAGE_SECONDS: f32 = 1.6;
const WALKED_CELLS: i32 = 2;
const MARGIN_CELLS: i32 = 12;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    #[default]
    Player,
    Shot,
    Damage,
}

#[derive(Clone, Copy)]
struct Impact {
    at: IVec2,
    radius: i32,
}

#[derive(Clone, Copy)]
struct Trail {
    at: IVec2,
    motion: Motion,
}

#[derive(Default)]
struct Shot {
    shooter: u8,
    burst: bool,
    moved: bool,
    impacts: Vec<Impact>,
    victims: Vec<u8>,
    trail: Option<Trail>,
    walked: i32,
    watched: f32,
}

impl Shot {
    fn record(&mut self, event: &GameEvent) {
        match *event {
            GameEvent::Explosion { x, y, radius } => self.hit(IVec2 { x, y }, radius),
            GameEvent::Payload { x, y, weapon } => self.hit(IVec2 { x, y }, weapon.spec().radius),
            GameEvent::Beam { to, .. } => self.hit(to, 0),
            GameEvent::UnitDamaged { unit, .. } | GameEvent::UnitDied { unit, .. }
                if !self.victims.contains(&unit) =>
            {
                self.victims.push(unit);
            }
            _ => {}
        }
    }

    fn hit(&mut self, at: IVec2, radius: i32) {
        self.impacts.push(Impact { at, radius });
    }

    fn left_a_mark(&self) -> bool {
        !self.impacts.is_empty() || !self.victims.is_empty()
    }

    fn follow_shooter(&mut self, unit: &Unit) {
        let now = Trail {
            at: unit.center(),
            motion: unit.motion,
        };
        let Some(before) = self.trail.replace(now) else {
            return;
        };
        match now.motion {
            Motion::Grounded if before.motion == Motion::Grounded => {
                self.walked += (now.at.x - before.at.x).abs();
                self.moved |= self.walked >= WALKED_CELLS;
            }
            Motion::Climbing | Motion::Roped | Motion::Drilling => {
                self.moved |= now.at != before.at;
            }
            _ => {}
        }
    }

    fn interrupt(&mut self) {
        self.trail = None;
        self.walked = 0;
        self.watched = 0.0;
    }

    fn is_over(&self, game: &Game) -> bool {
        let passed_on = game.active_unit().is_some_and(|unit| unit != self.shooter);
        self.watched >= DAMAGE_SECONDS && (self.moved || passed_on)
    }
}

fn burst_under_way(game: &Game) -> bool {
    let spec = game.selected_weapon().spec();
    game.phase() == Phase::Action
        && game.selected_weapon().behavior() == Behavior::Burst
        && game.shots_left() > 0
        && game.shots_left() < spec.shots
}

fn square(at: IVec2, radius: i32) -> IRect {
    IRect {
        min_x: at.x - radius,
        min_y: at.y - radius,
        max_x: at.x + radius,
        max_y: at.y + radius,
    }
}

fn enclosing(areas: impl Iterator<Item = IRect>) -> Option<IRect> {
    areas.reduce(|whole, area| IRect {
        min_x: whole.min_x.min(area.min_x),
        min_y: whole.min_y.min(area.min_y),
        max_x: whole.max_x.max(area.max_x),
        max_y: whole.max_y.max(area.max_y),
    })
}

#[derive(Default)]
pub struct Director {
    stage: Stage,
    shot: Option<Shot>,
}

impl Director {
    pub fn stage(&self) -> Stage {
        self.stage
    }

    pub fn reset(&mut self) {
        *self = Director::default();
    }

    pub fn observe(&mut self, events: &[GameEvent], _game: &Game) {
        let fired = events
            .iter()
            .enumerate()
            .rev()
            .find_map(|(index, event)| match *event {
                GameEvent::WeaponFired { unit, weapon } => Some((index, unit, weapon)),
                _ => None,
            });
        if let Some((_, shooter, weapon)) = fired {
            let burst = weapon.behavior() == Behavior::Burst;
            let goes_on = burst
                && self
                    .shot
                    .as_ref()
                    .is_some_and(|shot| shot.burst && shot.shooter == shooter);
            if !goes_on {
                self.shot = Some(Shot {
                    shooter,
                    burst,
                    ..Shot::default()
                });
            }
        }
        let Some(shot) = self.shot.as_mut() else {
            return;
        };
        let after_shot = fired.map_or(0, |(index, _, _)| index + 1);
        for (index, event) in events.iter().enumerate() {
            match *event {
                GameEvent::UnitJumped { unit } if unit == shot.shooter && index >= after_shot => {
                    shot.moved = true;
                }
                _ => shot.record(event),
            }
        }
    }

    pub fn update(&mut self, game: &Game, dt: f32) {
        if burst_under_way(game) {
            self.stage = Stage::Player;
            return;
        }
        if shot_in_flight(game) {
            self.stage = Stage::Shot;
            if let Some(shot) = self.shot.as_mut() {
                shot.interrupt();
            }
            return;
        }
        let Some(shot) = self.shot.as_mut().filter(|shot| shot.left_a_mark()) else {
            self.reset();
            return;
        };
        if let Some(unit) = game.units().get(usize::from(shot.shooter)) {
            shot.follow_shooter(unit);
        }
        shot.watched += dt;
        if shot.is_over(game) {
            self.reset();
        } else {
            self.stage = Stage::Damage;
        }
    }

    pub fn damage_framing(
        &self,
        game: &Game,
        screen: (i32, i32),
        preferred: i32,
        lowest: i32,
    ) -> Option<Framing> {
        let shot = self.shot.as_ref().filter(|_| self.stage == Stage::Damage)?;
        let impacts = enclosing(
            shot.impacts
                .iter()
                .map(|impact| square(impact.at, impact.radius)),
        );
        let victims = enclosing(
            shot.victims
                .iter()
                .filter_map(|&unit| game.units().get(usize::from(unit)))
                .map(|unit| square(unit.center(), 0)),
        );
        let whole = enclosing(impacts.into_iter().chain(victims))?;
        let bar = hud_layout_for(screen, ui_scale(screen, true), game.scores().len())
            .top_bar
            .h;
        let lowest = lowest.max(1);
        let fits = |level: &i32| {
            (whole.max_x - whole.min_x + 2 * MARGIN_CELLS) * level <= screen.0
                && (whole.max_y - whole.min_y + 2 * MARGIN_CELLS) * level <= screen.1 - bar
        };
        let (level, area) = match (lowest..=(preferred - 1).max(lowest)).rev().find(fits) {
            Some(level) => (level, whole),
            None => (lowest, impacts.or(victims)?),
        };
        Some(Framing {
            focus: (
                (area.min_x + area.max_x) as f32 / 2.0,
                (area.min_y + area.max_y) as f32 / 2.0 - bar as f32 / (2 * level) as f32,
            ),
            level,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Camera;
    use crate::framing::AutoZoom;
    use crate::hud::hud_layout;
    use crate::test_game::{arena, game_in_action};
    use sf_game::{Buttons, Command, GameSettings, TickInput, WeaponKind};

    const FRAME: f32 = 1.0 / 60.0;
    const SHORT_OF_DAMAGE: usize = 94;
    const PAST_DAMAGE: usize = 100;
    const SCREEN: (i32, i32) = (1280, 720);

    struct Rig {
        game: Game,
        director: Director,
        events: Vec<GameEvent>,
    }

    impl Rig {
        fn over(game: Game) -> Rig {
            Rig {
                game,
                director: Director::default(),
                events: Vec::new(),
            }
        }

        fn new() -> Rig {
            let mut game = game_in_action();
            game.drain_events();
            Rig::over(game)
        }

        fn step(&mut self, buttons: Buttons, commands: Vec<Command>) {
            self.game.step(&TickInput { buttons, commands });
            let events = self.game.drain_events();
            self.director.observe(&events, &self.game);
            self.director.update(&self.game, FRAME);
            self.events.extend(events);
        }

        fn hold(&mut self, buttons: Buttons, ticks: usize) {
            for _ in 0..ticks {
                self.step(buttons, Vec::new());
            }
        }

        fn command(&mut self, command: Command) {
            self.step(Buttons::empty(), vec![command]);
        }

        fn shooter(&self) -> u8 {
            self.game.active_unit().expect("an active unit")
        }

        fn unit(&self, id: u8) -> &Unit {
            &self.game.units()[usize::from(id)]
        }

        fn fire_rocket(&mut self, ticks: usize) {
            self.hold(Buttons::FIRE, ticks);
            self.hold(Buttons::empty(), 1);
        }

        fn until_damage(&mut self) {
            for _ in 0..600 {
                if self.director.stage() == Stage::Damage {
                    return;
                }
                assert_eq!(self.director.stage(), Stage::Shot);
                self.hold(Buttons::empty(), 1);
            }
            panic!("never damaged");
        }

        fn damage_frames(&mut self, buttons: Buttons) -> usize {
            let mut frames = 1;
            while self.director.stage() == Stage::Damage {
                assert!(frames < 3000, "never left the damage");
                self.hold(buttons, 1);
                frames += 1;
            }
            frames - 1
        }

        fn framing(&self, preferred: i32, lowest: i32) -> Framing {
            self.director
                .damage_framing(&self.game, SCREEN, preferred, lowest)
                .expect("framing")
        }

        fn report(&mut self, events: &[GameEvent]) {
            self.director.observe(events, &self.game);
            self.director.update(&self.game, FRAME);
        }
    }

    fn fired(unit: u8, weapon: WeaponKind) -> GameEvent {
        GameEvent::WeaponFired { unit, weapon }
    }

    fn blast(x: i32, y: i32) -> GameEvent {
        GameEvent::Explosion { x, y, radius: 4 }
    }

    #[test]
    fn a_rocket_is_followed_then_its_damage_is_watched() {
        let mut rig = Rig::new();
        assert_eq!(rig.director.stage(), Stage::Player);
        rig.fire_rocket(30);
        assert_eq!(rig.director.stage(), Stage::Shot);
        rig.until_damage();
        assert!(rig.damage_frames(Buttons::empty()) > SHORT_OF_DAMAGE);
        assert_eq!(rig.director.stage(), Stage::Player);
    }

    #[test]
    fn a_still_shooter_stays_on_the_damage_until_the_next_turn() {
        let mut rig = Rig::new();
        let shooter = rig.shooter();
        rig.fire_rocket(30);
        rig.until_damage();
        let mut frames = 0;
        while rig
            .game
            .active_unit()
            .is_none_or(|active| active == shooter)
        {
            assert_eq!(rig.director.stage(), Stage::Damage);
            rig.hold(Buttons::empty(), 1);
            frames += 1;
            assert!(frames < 3000);
        }
        assert!(frames > PAST_DAMAGE);
        assert_eq!(rig.director.stage(), Stage::Player);
    }

    fn returns_to_the_shooter(buttons: Buttons) {
        let mut rig = Rig::new();
        let shooter = rig.shooter();
        rig.fire_rocket(30);
        rig.until_damage();
        let frames = rig.damage_frames(buttons);
        assert!((SHORT_OF_DAMAGE..PAST_DAMAGE).contains(&frames), "{frames}");
        assert_eq!(rig.game.active_unit(), Some(shooter));
        assert_eq!(rig.director.stage(), Stage::Player);
    }

    #[test]
    fn a_walking_shooter_is_recentred_after_the_damage() {
        returns_to_the_shooter(Buttons::LEFT);
    }

    #[test]
    fn a_jumping_shooter_is_recentred_after_the_damage() {
        returns_to_the_shooter(Buttons::JUMP);
    }

    #[test]
    fn a_shooter_thrown_by_its_own_blast_has_not_moved() {
        let mut rig = Rig::new();
        let shooter = rig.shooter();
        let start = rig.unit(shooter).center();
        rig.hold(Buttons::DOWN, 200);
        rig.fire_rocket(1);
        rig.until_damage();
        rig.hold(Buttons::empty(), PAST_DAMAGE);
        assert!((rig.unit(shooter).center().x - start.x).abs() >= WALKED_CELLS);
        assert_eq!(rig.game.active_unit(), Some(shooter));
        assert_eq!(rig.director.stage(), Stage::Damage);
    }

    #[test]
    fn a_next_turn_does_not_cut_the_damage_short() {
        let mut rig = Rig::new();
        let other = rig.shooter() + 1;
        rig.report(&[fired(other, WeaponKind::Rocket), blast(60, 70)]);
        for _ in 1..SHORT_OF_DAMAGE {
            rig.report(&[]);
            assert_eq!(rig.director.stage(), Stage::Damage);
        }
        for _ in SHORT_OF_DAMAGE..PAST_DAMAGE {
            rig.report(&[]);
        }
        assert_eq!(rig.director.stage(), Stage::Player);
    }

    #[test]
    fn without_an_active_unit_the_damage_stays() {
        let mut rig = Rig::over(Game::new(GameSettings::default(), 2, &arena(), 1));
        assert_eq!(rig.game.active_unit(), None);
        rig.report(&[fired(0, WeaponKind::Rocket), blast(60, 70)]);
        for _ in 0..600 {
            rig.report(&[]);
        }
        assert_eq!(rig.director.stage(), Stage::Damage);
    }

    #[test]
    fn an_instant_beam_goes_straight_to_the_damage() {
        let mut rig = Rig::new();
        rig.command(Command::SelectWeapon(WeaponKind::XRay));
        rig.hold(Buttons::FIRE, 1);
        assert!(
            rig.events
                .iter()
                .any(|event| matches!(event, GameEvent::Beam { .. }))
        );
        assert_eq!(rig.director.stage(), Stage::Damage);
        let framing = rig.framing(3, 1);
        assert!(framing.focus.0 > 0.0);
    }

    #[test]
    fn a_shot_without_impact_hands_back_to_the_player() {
        let mut rig = Rig::new();
        rig.command(Command::SelectWeapon(WeaponKind::RockWall));
        rig.hold(Buttons::FIRE, 1);
        assert!(
            rig.events
                .iter()
                .any(|event| matches!(event, GameEvent::WeaponFired { .. }))
        );
        assert_eq!(rig.director.stage(), Stage::Player);
    }

    #[test]
    fn the_events_of_the_firing_tick_are_kept() {
        let mut rig = Rig::new();
        let shooter = rig.shooter();
        rig.report(&[
            GameEvent::UnitJumped { unit: shooter },
            blast(60, 70),
            fired(shooter, WeaponKind::Rifle),
        ]);
        assert_eq!(rig.director.stage(), Stage::Damage);
        assert!(!rig.director.shot.as_ref().expect("shot").moved);
    }

    #[test]
    fn a_salvo_gathers_every_blast_in_the_box() {
        let mut rig = Rig::new();
        rig.command(Command::SelectWeapon(WeaponKind::Airstrike));
        rig.command(Command::SetTarget(IVec2 { x: 80, y: 40 }));
        rig.hold(Buttons::FIRE, 1);
        rig.until_damage();
        let blasts: Vec<i32> = rig
            .events
            .iter()
            .filter_map(|event| match *event {
                GameEvent::Explosion { x, .. } => Some(x),
                _ => None,
            })
            .collect();
        assert!(blasts.len() > 1);
        assert_eq!(
            rig.director.shot.as_ref().expect("shot").impacts.len(),
            blasts.len()
        );
    }

    #[test]
    fn a_burst_under_way_keeps_the_camera_on_the_gunner() {
        let mut rig = Rig::new();
        rig.command(Command::SelectWeapon(WeaponKind::MachineGun));
        let mut blasts = 0;
        for _ in 0..80 {
            rig.events.clear();
            rig.hold(Buttons::FIRE, 1);
            blasts += rig
                .events
                .iter()
                .filter(|event| matches!(event, GameEvent::Explosion { .. }))
                .count();
            assert_eq!(rig.director.stage(), Stage::Player);
        }
        assert!(blasts > 1);
        assert_eq!(
            rig.director.shot.as_ref().expect("shot").impacts.len(),
            blasts
        );
        rig.hold(Buttons::FIRE, 90);
        assert_eq!(rig.director.stage(), Stage::Damage);
    }

    #[test]
    fn a_new_shot_forgets_the_former_one() {
        let mut rig = Rig::new();
        let shooter = rig.shooter();
        rig.report(&[fired(shooter, WeaponKind::Rifle), blast(10, 70)]);
        rig.report(&[blast(150, 70), fired(shooter, WeaponKind::Rifle)]);
        assert_eq!(rig.director.shot.as_ref().expect("shot").impacts.len(), 1);
        assert_eq!(rig.framing(4, 1).focus.0, 150.0);
    }

    fn placed(at: IVec2, motion: Motion) -> Unit {
        let mut unit = Rig::new().unit(0).clone();
        unit.pos = sf_core::FxVec2::new(sf_core::Fx::from_int(at.x), sf_core::Fx::from_int(at.y));
        unit.motion = motion;
        unit
    }

    fn moved_between(from: Motion, to: Motion, step: i32) -> bool {
        let mut shot = Shot::default();
        shot.follow_shooter(&placed(IVec2 { x: 40, y: 40 }, from));
        shot.follow_shooter(&placed(
            IVec2 {
                x: 40 + step,
                y: 40,
            },
            to,
        ));
        shot.moved
    }

    #[test]
    fn only_a_willing_move_counts() {
        assert!(moved_between(Motion::Grounded, Motion::Grounded, 2));
        assert!(!moved_between(Motion::Grounded, Motion::Grounded, 1));
        assert!(!moved_between(Motion::Airborne, Motion::Grounded, 5));
        assert!(!moved_between(Motion::Grounded, Motion::Airborne, 5));
        for motion in [Motion::Climbing, Motion::Roped, Motion::Drilling] {
            assert!(moved_between(motion, motion, 1));
            assert!(!moved_between(motion, motion, 0));
        }
    }

    #[test]
    fn the_box_holds_the_blasts_and_the_victims() {
        let mut rig = Rig::new();
        let victim = 3;
        let at = rig.unit(victim).center();
        rig.report(&[
            fired(0, WeaponKind::Rocket),
            blast(40, 30),
            GameEvent::UnitDied {
                unit: victim,
                by: Some(0),
            },
        ]);
        let framing = rig.framing(3, 1);
        let bar = hud_layout(SCREEN, ui_scale(SCREEN, true)).top_bar.h;
        assert_eq!(framing.level, 2);
        assert_eq!(framing.focus.0, (36 + at.x) as f32 / 2.0);
        assert_eq!(framing.focus.1, (26 + at.y) as f32 / 2.0 - bar as f32 / 4.0);
    }

    #[test]
    fn the_damage_is_zoomed_out_by_one_level_and_never_below_the_lowest() {
        let mut rig = Rig::new();
        rig.report(&[fired(0, WeaponKind::Rocket), blast(60, 70)]);
        assert_eq!(rig.framing(4, 1).level, 3);
        assert_eq!(rig.framing(4, 4).level, 4);
        assert_eq!(rig.framing(1, 1).level, 1);
    }

    #[test]
    fn a_box_too_large_centres_on_the_blasts() {
        let mut rig = Rig::new();
        rig.report(&[
            fired(0, WeaponKind::Rocket),
            blast(2000, 30),
            GameEvent::UnitDamaged {
                unit: 0,
                amount: 10,
                by: None,
            },
        ]);
        let framing = rig.framing(4, 2);
        assert_eq!((framing.level, framing.focus.0), (2, 2000.0));
    }

    #[test]
    fn the_zoom_does_not_drift_while_framing_the_damage() {
        let mut rig = Rig::new();
        rig.report(&[fired(0, WeaponKind::Rocket), blast(60, 70)]);
        let mut auto = AutoZoom::default();
        let mut level = 4;
        let lowest = Camera::lowest_level((160, 90), SCREEN, false);
        for _ in 0..300 {
            let preferred = auto.preferred(level);
            let wanted = rig.framing(preferred, lowest).level;
            if let Some(next) = auto.update(Some(wanted), level, false) {
                level = next;
            }
            assert_eq!(level, 3);
        }
        assert_eq!(auto.update(None, level, false), Some(4));
    }

    #[test]
    fn a_reset_forgets_the_shot() {
        let mut rig = Rig::new();
        rig.report(&[fired(0, WeaponKind::Rocket), blast(60, 70)]);
        rig.director.reset();
        rig.report(&[]);
        assert_eq!(rig.director.stage(), Stage::Player);
        assert!(
            rig.director
                .damage_framing(&rig.game, SCREEN, 4, 1)
                .is_none()
        );
    }
}
