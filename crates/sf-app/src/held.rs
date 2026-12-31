use crate::aim_guide::power_fraction;
use crate::idle;
use crate::sprites::{UnitTracker, held_sprite};
use sf_assets::SpriteId;
use sf_game::{Drill, Facing, Game, Motion, Phase, Unit, WeaponKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    Shoulder,
    TwoHands,
    Throw,
    Place,
    Remote,
    Device,
    Fist,
    Drill,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeldInput {
    pub weapon: WeaponKind,
    pub aim_degrees: i32,
    pub facing: Facing,
    pub charge: f32,
    pub since_selected: f32,
    pub since_fired: Option<f32>,
    pub seconds: f32,
    pub animated: bool,
    pub breath: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeldPose {
    pub body: SpriteId,
    pub body_frame: usize,
    pub frame: usize,
    pub hand: (f32, f32),
    pub angle: f32,
    pub kick: (f32, f32),
    pub visible: bool,
}

pub const HELD_SCALE: f32 = 0.7;
const HALF_WIDTH: f32 = 4.0;
const STANDING_SHOULDER: (f32, f32) = (3.5, 6.5);
const AIMING_SHOULDER: (f32, f32) = (5.5, 7.0);
const THROWING_ARM: (f32, f32) = (3.5, 1.0);
const DRAWN_BACK_ARM: (f32, f32) = (-2.5, -2.0);
const PILL_ARM: (f32, f32) = (3.0, 2.0);
const FIST_REST_ARM: (f32, f32) = (1.75, 0.25);
const FIST_PUNCH_ARM: (f32, f32) = (3.5, 0.0);
const PUNCH_SETTLE_SECONDS: f32 = 0.1;
const MOUTH_ARM: (f32, f32) = (1.0, 0.5);
const CROUCHING_SHOULDER: (f32, f32) = (3.5, 7.5);
const DRAW_SECONDS: f32 = 0.2;
const DRAW_DROP_CELLS: f32 = 3.0;
const FIRE_SECONDS: f32 = 0.15;
const RETURN_SECONDS: f32 = 0.35;
const DRAW_BACK_DEGREES: f32 = 60.0;
const RELEASE_DEGREES: f32 = 30.0;
const SHOULDER_KICK_CELLS: f32 = 2.0;
const TWO_HANDS_KICK_CELLS: f32 = 1.5;
const IDLE_BLINKS_PER_SECOND: f32 = 2.0;
const TARGETED_BLINKS_PER_SECOND: f32 = 8.0;
const BIT_FRAMES_PER_SECOND: f32 = 15.0;
const BORE_SHAKE_CELLS: f32 = 0.5;
const HANGING_DEGREES: i32 = -90;
const READY_FRAME: usize = 1;
const FIRE_FRAME: usize = 2;

pub fn grip(weapon: WeaponKind) -> Grip {
    match weapon {
        WeaponKind::Rocket | WeaponKind::HomingMissile => Grip::Shoulder,
        WeaponKind::Rifle
        | WeaponKind::XRay
        | WeaponKind::Grapple
        | WeaponKind::Bat
        | WeaponKind::MachineGun
        | WeaponKind::GrenadeLauncher => Grip::TwoHands,
        WeaponKind::Grenade
        | WeaponKind::FragGrenade
        | WeaponKind::BlessedGrenade
        | WeaponKind::Banana
        | WeaponKind::SandBomb
        | WeaponKind::WaterBomb
        | WeaponKind::LavaCocktail
        | WeaponKind::AcidFlask => Grip::Throw,
        WeaponKind::Dynamite | WeaponKind::Mine | WeaponKind::RockWall => Grip::Place,
        WeaponKind::Airstrike | WeaponKind::AtomicBomb | WeaponKind::Napalm => Grip::Remote,
        WeaponKind::Teleporter
        | WeaponKind::Clone
        | WeaponKind::Bubble
        | WeaponKind::TimePill
        | WeaponKind::Girder
        | WeaponKind::Turret
        | WeaponKind::Stairs
        | WeaponKind::Fort
        | WeaponKind::Interceptor
        | WeaponKind::Tesla
        | WeaponKind::Fan
        | WeaponKind::Sheep => Grip::Device,
        WeaponKind::Fist => Grip::Fist,
        WeaponKind::Drill => Grip::Drill,
    }
}

pub fn grip_pixel(weapon: WeaponKind) -> (f32, f32) {
    match weapon {
        WeaponKind::Rocket | WeaponKind::HomingMissile => (13.0, 10.0),
        WeaponKind::Grenade
        | WeaponKind::SandBomb
        | WeaponKind::WaterBomb
        | WeaponKind::LavaCocktail
        | WeaponKind::AcidFlask
        | WeaponKind::FragGrenade
        | WeaponKind::BlessedGrenade
        | WeaponKind::Banana => (6.0, 12.0),
        WeaponKind::Rifle => (9.0, 9.0),
        WeaponKind::Dynamite => (5.0, 8.0),
        WeaponKind::Drill => (7.0, 10.0),
        WeaponKind::Airstrike | WeaponKind::AtomicBomb | WeaponKind::Napalm => (4.0, 13.0),
        WeaponKind::Teleporter => (5.0, 13.0),
        WeaponKind::Mine => (5.0, 6.0),
        WeaponKind::RockWall => (4.0, 11.0),
        WeaponKind::Fist => (3.0, 7.0),
        WeaponKind::Grapple => (6.0, 9.0),
        WeaponKind::TimePill => (5.0, 13.0),
        WeaponKind::XRay => (5.0, 9.0),
        WeaponKind::Clone => (5.0, 13.0),
        WeaponKind::Bubble => (5.0, 14.0),
        WeaponKind::Bat => (7.0, 9.0),
        WeaponKind::MachineGun | WeaponKind::GrenadeLauncher => (9.0, 9.0),
        WeaponKind::Girder => (7.0, 13.0),
        WeaponKind::Turret
        | WeaponKind::Stairs
        | WeaponKind::Fort
        | WeaponKind::Interceptor
        | WeaponKind::Tesla
        | WeaponKind::Fan => (5.0, 13.0),
        WeaponKind::Sheep => (7.0, 12.0),
    }
}

fn joint(grip: Grip) -> (f32, f32) {
    let (x, y) = match grip {
        Grip::Place => CROUCHING_SHOULDER,
        Grip::Shoulder | Grip::TwoHands | Grip::Drill | Grip::Fist => AIMING_SHOULDER,
        _ => STANDING_SHOULDER,
    };
    (x - HALF_WIDTH, y)
}

pub fn shoulder(grip: Grip, facing: Facing) -> (f32, f32) {
    let (x, y) = joint(grip);
    (x * facing.sign() as f32, y)
}

fn between(from: (f32, f32), to: (f32, f32), progress: f32) -> (f32, f32) {
    let progress = progress.clamp(0.0, 1.0);
    (
        from.0 + (to.0 - from.0) * progress,
        from.1 + (to.1 - from.1) * progress,
    )
}

fn placing_arm(weapon: WeaponKind, set_down: bool) -> (f32, f32) {
    let (forward, held_up, grounded) = match weapon {
        WeaponKind::Dynamite => (1.75, -1.0, 0.5),
        WeaponKind::Mine => (1.75, -1.0, 0.5),
        _ => (2.75, -0.5, 1.0),
    };
    (forward, if set_down { grounded } else { held_up })
}

fn punch_extension(since: f32) -> f32 {
    let out = FIRE_SECONDS / 3.0;
    let back = FIRE_SECONDS + PUNCH_SETTLE_SECONDS;
    let share = if since < out {
        since / out
    } else {
        (back - since) / (back - out)
    };
    share.clamp(0.0, 1.0)
}

fn arm(input: &HeldInput, since_shot: Option<f32>) -> (f32, f32) {
    let firing = since_shot.is_some_and(|since| since < FIRE_SECONDS);
    match grip(input.weapon) {
        Grip::Shoulder | Grip::TwoHands | Grip::Drill => (1.5, 1.25),
        Grip::Throw if firing || !input.animated => THROWING_ARM,
        Grip::Throw => between(THROWING_ARM, DRAWN_BACK_ARM, input.charge),
        Grip::Place => placing_arm(input.weapon, firing),
        Grip::Remote => (3.5, 0.0),
        Grip::Device if input.weapon == WeaponKind::TimePill => {
            let swallowed = since_shot.map_or(0.0, |since| since / FIRE_SECONDS);
            between(PILL_ARM, MOUTH_ARM, swallowed)
        }
        Grip::Device => (2.75, 2.25),
        Grip::Fist => {
            let extended = since_shot.map_or(0.0, punch_extension);
            between(FIST_REST_ARM, FIST_PUNCH_ARM, extended)
        }
    }
}

pub fn passes_behind(weapon: WeaponKind, pose: &HeldPose, facing: Facing) -> bool {
    grip(weapon) == Grip::Throw && pose.angle * (facing.sign() as f32) < 0.0
}

fn leaves_the_hand(grip: Grip) -> bool {
    matches!(grip, Grip::Throw | Grip::Place | Grip::Device)
}

fn alternating(seconds: f32, frames_per_second: f32) -> usize {
    (seconds.max(0.0) * frames_per_second) as usize % 2
}

fn has_gauge(weapon: WeaponKind) -> bool {
    weapon != WeaponKind::Clone && weapon.spec().aiming.charges()
}

fn held_frame(grip: Grip, input: &HeldInput, firing: bool) -> usize {
    if !input.animated {
        return 0;
    }
    if firing {
        return FIRE_FRAME;
    }
    let charged = input.charge > 0.0;
    match grip {
        Grip::Remote => {
            let blinks = if charged {
                TARGETED_BLINKS_PER_SECOND
            } else {
                IDLE_BLINKS_PER_SECOND
            };
            alternating(input.seconds, 2.0 * blinks)
        }
        Grip::Drill if charged => alternating(input.seconds, BIT_FRAMES_PER_SECOND),
        Grip::Drill => 0,
        _ if charged => READY_FRAME,
        _ if !has_gauge(input.weapon)
            && input.since_fired.is_none()
            && input.since_selected >= DRAW_SECONDS =>
        {
            READY_FRAME
        }
        _ => 0,
    }
}

fn body(grip: Grip, input: &HeldInput) -> (SpriteId, usize) {
    let breath = if input.animated { input.breath } else { 0 };
    if let Some(since) = input.since_fired
        && leaves_the_hand(grip)
    {
        let shown = if input.animated { since } else { f32::MAX };
        return match grip {
            Grip::Throw if shown < FIRE_SECONDS => (SpriteId::UnitThrow, 1),
            Grip::Throw if shown < RETURN_SECONDS => (SpriteId::UnitThrow, 2),
            Grip::Place if shown < RETURN_SECONDS => (SpriteId::UnitCrouch, 0),
            Grip::Device if shown < FIRE_SECONDS => (SpriteId::UnitHold, breath),
            _ => (SpriteId::UnitIdle, breath),
        };
    }
    match grip {
        Grip::Throw => (SpriteId::UnitThrow, 0),
        Grip::Place => (SpriteId::UnitCrouch, 0),
        _ => (SpriteId::UnitHold, breath),
    }
}

pub fn held_pose(input: &HeldInput) -> HeldPose {
    let grip = grip(input.weapon);
    let since_shot = input.since_fired.filter(|_| input.animated);
    let firing = since_shot.is_some_and(|since| since < FIRE_SECONDS);
    let aim = input.aim_degrees as f32;
    let angle = match grip {
        Grip::Shoulder | Grip::TwoHands | Grip::Drill => -aim,
        Grip::Throw if firing => RELEASE_DEGREES,
        Grip::Throw if input.animated => -DRAW_BACK_DEGREES * input.charge.clamp(0.0, 1.0),
        _ => 0.0,
    };
    let (reach_x, reach_y) = arm(input, since_shot);
    let turned = if grip == Grip::Throw && !firing {
        0.0
    } else {
        angle
    };
    let (sin, cos) = turned.to_radians().sin_cos();
    let pivot = joint(grip);
    let raised = if input.animated {
        1.0 - (input.since_selected / DRAW_SECONDS).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (body, body_frame) = body(grip, input);
    let sunk = if matches!(body, SpriteId::UnitHold | SpriteId::UnitIdle) {
        body_frame as f32
    } else {
        0.0
    };
    let hand = (
        pivot.0 + reach_x * cos - reach_y * sin,
        pivot.1 + reach_x * sin + reach_y * cos + raised * DRAW_DROP_CELLS + sunk,
    );
    let recoil = match (grip, since_shot) {
        (Grip::Shoulder, Some(since)) if firing => {
            SHOULDER_KICK_CELLS * (1.0 - since / FIRE_SECONDS)
        }
        (Grip::TwoHands, Some(since)) if firing => {
            TWO_HANDS_KICK_CELLS * (1.0 - since / FIRE_SECONDS)
        }
        (Grip::Drill, _) if input.animated && input.charge > 0.0 => {
            if alternating(input.seconds, BIT_FRAMES_PER_SECOND) == 0 {
                BORE_SHAKE_CELLS
            } else {
                -BORE_SHAKE_CELLS
            }
        }
        _ => 0.0,
    };
    let kick = if recoil != 0.0 {
        (-recoil * cos, -recoil * sin)
    } else {
        (0.0, 0.0)
    };
    let visible = !(leaves_the_hand(grip) && input.since_fired.is_some() && !firing);
    let sign = input.facing.sign() as f32;
    HeldPose {
        body,
        body_frame,
        frame: held_frame(grip, input, firing),
        hand: (hand.0 * sign, hand.1),
        angle: angle * sign,
        kick: (kick.0 * sign, kick.1),
        visible,
    }
}

pub fn weapon_point(
    weapon: WeaponKind,
    pose: &HeldPose,
    facing: Facing,
    (x, y): (f32, f32),
) -> (f32, f32) {
    let (grip_x, grip_y) = grip_pixel(weapon);
    let density = held_sprite(weapon).density() as f32 / HELD_SCALE;
    let across = (x - grip_x) * facing.sign() as f32 / density;
    let down = (y - grip_y) / density;
    let (sin, cos) = pose.angle.to_radians().sin_cos();
    (
        pose.hand.0 + pose.kick.0 + across * cos - down * sin,
        pose.hand.1 + pose.kick.1 + across * sin + down * cos,
    )
}

pub fn carried_weapon(game: &Game, unit: &Unit, floating: bool) -> Option<WeaponKind> {
    let turn = matches!(
        game.phase(),
        Phase::TurnIntro | Phase::Action | Phase::Retreat
    );
    if !turn || !unit.alive || floating || game.active_unit() != Some(unit.id) {
        return None;
    }
    match unit.motion {
        Motion::Parachute | Motion::Aboard | Motion::Driving => None,
        Motion::Drilling => Some(WeaponKind::Drill),
        Motion::Grounded | Motion::Airborne | Motion::Climbing | Motion::Roped => {
            let drilling = game.drill().is_some_and(|drill| drill.unit == unit.id);
            Some(if drilling {
                WeaponKind::Drill
            } else {
                game.selected_weapon()
            })
        }
    }
}

pub struct Moment<'a> {
    pub tracker: &'a UnitTracker,
    pub alpha: f32,
    pub seconds: f32,
    pub animated: bool,
}

fn bore_aim(drill: Drill, facing: Facing) -> (i32, Facing) {
    if (drill.dx, drill.dy) == (0, 0) {
        return (HANGING_DEGREES, facing);
    }
    let across = f32::from(drill.dx).abs();
    let aim = (-f32::from(drill.dy)).atan2(across).to_degrees().round() as i32;
    let side = match drill.dx.signum() {
        -1 => Facing::Left,
        1 => Facing::Right,
        _ => facing,
    };
    (aim, side)
}

pub fn held_input(game: &Game, unit: &Unit, weapon: WeaponKind, moment: &Moment) -> HeldInput {
    let tick = game.tick();
    let bore = game.drill().filter(|drill| drill.unit == unit.id);
    let (aim_degrees, facing) = match bore {
        Some(drill) if unit.motion == Motion::Drilling => bore_aim(drill, unit.facing),
        Some(_) => (HANGING_DEGREES, unit.facing),
        None => (unit.aim_degrees, unit.facing),
    };
    let charge = match grip(weapon) {
        Grip::Remote if game.target().is_some() => 1.0,
        Grip::Drill if unit.motion == Motion::Drilling => 1.0,
        Grip::Remote | Grip::Drill => 0.0,
        _ if game.charging() => power_fraction(game.power()),
        _ => 0.0,
    };
    let unrecorded = (game.phase() == Phase::Retreat).then_some(f32::MAX);
    HeldInput {
        weapon,
        aim_degrees,
        facing,
        charge,
        since_selected: moment.tracker.since_drawn(tick, moment.alpha),
        since_fired: moment
            .tracker
            .since_fired(unit.id, tick, moment.alpha)
            .or(unrecorded),
        seconds: moment.seconds,
        animated: moment.animated,
        breath: idle::breath(
            unit.id,
            moment.seconds,
            idle::weary(unit.hp, game.settings().unit_hp),
            moment.animated,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_game::game_in_action;
    use sf_assets::{Catalog, Pixel, palette_color};

    fn input(weapon: WeaponKind) -> HeldInput {
        HeldInput {
            weapon,
            aim_degrees: 0,
            facing: Facing::Right,
            charge: 0.0,
            since_selected: 10.0,
            since_fired: None,
            seconds: 0.0,
            animated: true,
            breath: 0,
        }
    }

    fn fired(weapon: WeaponKind, since: f32) -> HeldInput {
        HeldInput {
            since_fired: Some(since),
            ..input(weapon)
        }
    }

    fn length((x, y): (f32, f32)) -> f32 {
        x.hypot(y)
    }

    #[test]
    fn the_weapon_follows_the_breathing_body() {
        for weapon in [WeaponKind::Rifle, WeaponKind::Rocket, WeaponKind::Turret] {
            let out = held_pose(&input(weapon));
            let sunk = held_pose(&HeldInput {
                breath: 1,
                ..input(weapon)
            });
            assert_eq!(sunk.body_frame, 1, "{weapon:?}");
            assert_eq!(sunk.hand, (out.hand.0, out.hand.1 + 1.0), "{weapon:?}");
        }
    }

    #[test]
    fn the_drill_shakes_only_while_it_bores() {
        let idle = held_pose(&input(WeaponKind::Drill));
        assert_eq!(idle.kick, (0.0, 0.0));
        let boring = |seconds| {
            held_pose(&HeldInput {
                charge: 1.0,
                seconds,
                ..input(WeaponKind::Drill)
            })
        };
        assert_eq!(boring(0.0).kick.0, -BORE_SHAKE_CELLS);
        assert_eq!(boring(1.5 / BIT_FRAMES_PER_SECOND).kick.0, BORE_SHAKE_CELLS);
    }

    #[test]
    fn the_drill_points_where_it_bores_and_hangs_when_let_go() {
        let bit = |dx, dy| Drill {
            unit: 0,
            dx,
            dy,
            idle: 0,
        };
        assert_eq!(bore_aim(bit(1, 0), Facing::Left), (0, Facing::Right));
        assert_eq!(bore_aim(bit(-1, -1), Facing::Right), (45, Facing::Left));
        assert_eq!(bore_aim(bit(0, 1), Facing::Left), (-90, Facing::Left));
        assert_eq!(bore_aim(bit(0, 0), Facing::Right), (-90, Facing::Right));
        let mut game = game_in_action();
        press_drill(&mut game);
        let id = usize::from(game.drill().expect("drill").unit);
        game.step(&sf_game::TickInput::default());
        let unit = &game.units()[id];
        let moment = Moment {
            tracker: &UnitTracker::new(),
            alpha: 0.0,
            seconds: 0.0,
            animated: true,
        };
        assert_eq!(carried_weapon(&game, unit, false), Some(WeaponKind::Drill));
        let shown = held_input(&game, unit, WeaponKind::Drill, &moment);
        assert_eq!((shown.aim_degrees, shown.charge), (-90, 0.0));
    }

    fn press_drill(game: &mut Game) {
        game.step(&sf_game::TickInput {
            buttons: sf_game::Buttons::empty(),
            commands: vec![sf_game::Command::SelectWeapon(WeaponKind::Drill)],
        });
        game.step(&sf_game::TickInput {
            buttons: sf_game::Buttons::FIRE,
            commands: Vec::new(),
        });
    }

    #[test]
    fn every_weapon_has_its_grip() {
        use Grip::*;
        use WeaponKind as W;
        let expected = [
            (W::Rocket, Shoulder),
            (W::Grenade, Throw),
            (W::Rifle, TwoHands),
            (W::Dynamite, Place),
            (W::Drill, Drill),
            (W::Airstrike, Remote),
            (W::SandBomb, Throw),
            (W::WaterBomb, Throw),
            (W::LavaCocktail, Throw),
            (W::AcidFlask, Throw),
            (W::Teleporter, Device),
            (W::Mine, Place),
            (W::RockWall, Place),
            (W::Fist, Fist),
            (W::Grapple, TwoHands),
            (W::TimePill, Device),
            (W::AtomicBomb, Remote),
            (W::XRay, TwoHands),
            (W::Clone, Device),
            (W::FragGrenade, Throw),
            (W::Bubble, Device),
            (W::Bat, TwoHands),
            (W::MachineGun, TwoHands),
            (W::Girder, Device),
            (W::BlessedGrenade, Throw),
            (W::Banana, Throw),
            (W::Napalm, Remote),
            (W::Sheep, Device),
            (W::HomingMissile, Shoulder),
            (W::GrenadeLauncher, TwoHands),
            (W::Turret, Device),
            (W::Stairs, Device),
            (W::Fort, Device),
            (W::Interceptor, Device),
            (W::Tesla, Device),
            (W::Fan, Device),
        ];
        assert_eq!(expected.len(), W::COUNT);
        for (weapon, held) in expected {
            assert_eq!(grip(weapon), held, "{weapon:?}");
            let body = match held {
                Throw => SpriteId::UnitThrow,
                Place => SpriteId::UnitCrouch,
                _ => SpriteId::UnitHold,
            };
            assert_eq!(held_pose(&input(weapon)).body, body, "{weapon:?}");
        }
    }

    #[test]
    fn the_gun_follows_the_aim() {
        for weapon in [
            WeaponKind::Rocket,
            WeaponKind::Rifle,
            WeaponKind::Grapple,
            WeaponKind::Drill,
        ] {
            let flat = held_pose(&input(weapon));
            let up = held_pose(&HeldInput {
                aim_degrees: 90,
                ..input(weapon)
            });
            let down = held_pose(&HeldInput {
                aim_degrees: -90,
                ..input(weapon)
            });
            assert_eq!((flat.angle, up.angle, down.angle), (0.0, -90.0, 90.0));
            assert!(up.hand.1 < flat.hand.1, "{weapon:?}");
            assert!(down.hand.1 > flat.hand.1, "{weapon:?}");
            let joint = shoulder(grip(weapon), Facing::Right);
            let reach = |pose: HeldPose| length((pose.hand.0 - joint.0, pose.hand.1 - joint.1));
            assert!((reach(up) - reach(flat)).abs() < 0.01);
            assert!(reach(flat) < 2.5);
        }
    }

    #[test]
    fn the_throwing_hand_draws_back_with_the_power() {
        let at = |charge| {
            held_pose(&HeldInput {
                charge,
                ..input(WeaponKind::Grenade)
            })
        };
        let (rest, half, full) = (at(0.0), at(0.5), at(1.0));
        assert_eq!((rest.angle, half.angle, full.angle), (0.0, -30.0, -60.0));
        assert!(half.hand.0 < rest.hand.0);
        assert!(full.hand.0 < half.hand.0);
        assert_eq!(full.body_frame, 0);
        let thrown = held_pose(&fired(WeaponKind::Grenade, 0.0));
        assert!(thrown.angle > 0.0 && thrown.hand.0 > full.hand.0);
        for (pose, behind) in [(rest, false), (half, true), (full, true), (thrown, false)] {
            assert_eq!(
                passes_behind(WeaponKind::Grenade, &pose, Facing::Right),
                behind
            );
        }
        assert_eq!((thrown.body_frame, thrown.frame), (1, 2));
    }

    #[test]
    fn a_thrown_object_leaves_the_hand() {
        for weapon in [
            WeaponKind::Grenade,
            WeaponKind::Dynamite,
            WeaponKind::Mine,
            WeaponKind::RockWall,
            WeaponKind::TimePill,
            WeaponKind::Clone,
            WeaponKind::Bubble,
            WeaponKind::Teleporter,
            WeaponKind::Sheep,
        ] {
            assert!(held_pose(&input(weapon)).visible);
            let leaving = held_pose(&fired(weapon, 0.1));
            assert!(leaving.visible && leaving.frame == 2, "{weapon:?}");
            assert!(!held_pose(&fired(weapon, 0.16)).visible, "{weapon:?}");
            assert!(!held_pose(&fired(weapon, 30.0)).visible, "{weapon:?}");
        }
        let back = held_pose(&fired(WeaponKind::Grenade, 0.2));
        assert_eq!((back.body, back.body_frame), (SpriteId::UnitThrow, 2));
        let done = held_pose(&fired(WeaponKind::Grenade, 1.0));
        assert_eq!(done.body, SpriteId::UnitIdle);
    }

    #[test]
    fn a_gun_stays_in_hand_after_the_shot() {
        for (weapon, cells) in [
            (WeaponKind::Rocket, 2.0),
            (WeaponKind::Rifle, 1.5),
            (WeaponKind::XRay, 1.5),
        ] {
            let shot = held_pose(&fired(weapon, 0.0));
            assert!(shot.visible && shot.frame == 2);
            assert_eq!(shot.kick, (-cells, 0.0), "{weapon:?}");
            let later = held_pose(&fired(weapon, 0.2));
            assert!(later.visible && later.frame == 0);
            assert_eq!(later.kick, (0.0, 0.0));
        }
        for weapon in [WeaponKind::Drill, WeaponKind::Fist, WeaponKind::Airstrike] {
            assert!(held_pose(&fired(weapon, 30.0)).visible, "{weapon:?}");
        }
        let armed = held_pose(&input(WeaponKind::Fist));
        let struck = held_pose(&fired(WeaponKind::Fist, FIRE_SECONDS / 3.0));
        assert!(armed.hand.0 >= 2.5 && struck.hand.0 >= armed.hand.0 + 1.5);
    }

    #[test]
    fn the_fist_is_held_in_front_of_the_body() {
        let catalog = Catalog::load();
        let weapon = WeaponKind::Fist;
        for facing in [Facing::Right, Facing::Left] {
            for since_selected in [0.3, 10.0] {
                for breath in [0, 1] {
                    let held = HeldInput {
                        facing,
                        since_selected,
                        breath,
                        ..input(weapon)
                    };
                    let glove = drawn(&catalog, &held);
                    for (body, frame) in [
                        (SpriteId::UnitHold, breath),
                        (SpriteId::UnitJump, 0),
                        (SpriteId::UnitFall, 0),
                    ] {
                        let body_cells: Vec<(f32, f32)> = cells(&catalog, body, frame)
                            .into_iter()
                            .map(|(x, y, _)| {
                                let left = match facing {
                                    Facing::Right => x - 4,
                                    Facing::Left => 3 - x,
                                };
                                (left as f32, y as f32)
                            })
                            .collect();
                        let covering = glove
                            .iter()
                            .filter(|((x, y), _)| {
                                body_cells.iter().any(|&(left, top)| {
                                    *x >= left && *x < left + 1.0 && *y >= top && *y < top + 1.0
                                })
                            })
                            .count();
                        assert!(
                            covering * 4 < glove.len(),
                            "{facing:?} {body:?} {covering} of {}",
                            glove.len()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_punch_goes_and_comes_back_without_a_jump() {
        let at = |since| held_pose(&fired(WeaponKind::Fist, since)).hand;
        let rest = held_pose(&input(WeaponKind::Fist)).hand;
        assert_eq!(at(0.0), rest);
        let reached = FIST_PUNCH_ARM.0 - FIST_REST_ARM.0;
        assert!((at(FIRE_SECONDS / 3.0).0 - rest.0 - reached).abs() < 1e-4);
        assert_eq!(at(FIRE_SECONDS + 0.1), rest);
        assert_eq!(at(30.0), rest);
        let step = 0.002;
        for index in 0..200 {
            let since = index as f32 * step;
            assert!((at(since + step).0 - at(since).0).abs() <= 0.1, "{since}");
        }
        let still = HeldInput {
            animated: false,
            ..fired(WeaponKind::Fist, FIRE_SECONDS / 3.0)
        };
        assert_eq!(held_pose(&still).hand, rest);
    }

    #[test]
    fn strikes_use_the_remote() {
        for weapon in [WeaponKind::Airstrike, WeaponKind::AtomicBomb] {
            assert_eq!(grip(weapon), Grip::Remote);
            let lamp = |charge, seconds| {
                held_pose(&HeldInput {
                    charge,
                    seconds,
                    ..input(weapon)
                })
                .frame
            };
            let changes = |charge| {
                (1..200)
                    .filter(|&step| {
                        lamp(charge, step as f32 * 0.01) != lamp(charge, (step - 1) as f32 * 0.01)
                    })
                    .count()
            };
            assert!(changes(0.0) > 0);
            assert!(changes(1.0) > 2 * changes(0.0), "{weapon:?}");
            assert_eq!(held_pose(&fired(weapon, 0.05)).frame, 2);
        }
    }

    #[test]
    fn no_weapon_in_hand_under_a_parachute() {
        let game = game_in_action();
        let active = game.active_unit().expect("active unit");
        let unit = game.units()[usize::from(active)].clone();
        assert_eq!(
            carried_weapon(&game, &unit, false),
            Some(game.selected_weapon())
        );
        for motion in [Motion::Parachute, Motion::Aboard, Motion::Driving] {
            let mut moved = unit.clone();
            moved.motion = motion;
            assert_eq!(carried_weapon(&game, &moved, false), None, "{motion:?}");
        }
        let mut drilling = unit.clone();
        drilling.motion = Motion::Drilling;
        assert_eq!(
            carried_weapon(&game, &drilling, false),
            Some(WeaponKind::Drill)
        );
        for motion in [Motion::Airborne, Motion::Climbing, Motion::Roped] {
            let mut moved = unit.clone();
            moved.motion = motion;
            assert!(carried_weapon(&game, &moved, false).is_some(), "{motion:?}");
        }
        assert_eq!(carried_weapon(&game, &unit, true), None);
        let mut dead = unit.clone();
        dead.alive = false;
        assert_eq!(carried_weapon(&game, &dead, false), None);
        let mut other = unit.clone();
        other.id = active + 1;
        assert_eq!(carried_weapon(&game, &other, false), None);
    }

    #[test]
    fn a_weapon_is_drawn_from_the_hip() {
        let at = |since_selected| {
            held_pose(&HeldInput {
                since_selected,
                ..input(WeaponKind::Rifle)
            })
            .hand
            .1
        };
        assert!(at(0.0) > at(0.1) && at(0.1) > at(0.2));
        assert_eq!(at(0.2), at(10.0));
    }

    #[test]
    fn without_animations_the_pose_is_still() {
        for weapon in WeaponKind::ALL {
            let still = HeldInput {
                animated: false,
                aim_degrees: 30,
                ..input(weapon)
            };
            let busy = HeldInput {
                charge: 1.0,
                since_selected: 0.0,
                seconds: 7.3,
                ..still
            };
            assert_eq!(held_pose(&busy), held_pose(&still), "{weapon:?}");
            let shot = held_pose(&HeldInput {
                since_fired: Some(0.0),
                ..still
            });
            assert_eq!((shot.frame, shot.kick), (0, (0.0, 0.0)));
            let kept = matches!(
                grip(weapon),
                Grip::Shoulder | Grip::TwoHands | Grip::Drill | Grip::Fist | Grip::Remote
            );
            assert_eq!(shot.visible, kept, "{weapon:?}");
        }
    }

    #[test]
    fn poses_mirror_on_the_left() {
        for weapon in WeaponKind::ALL {
            for since_fired in [None, Some(0.0)] {
                let right = HeldInput {
                    aim_degrees: 45,
                    charge: 0.5,
                    since_fired,
                    ..input(weapon)
                };
                let left = held_pose(&HeldInput {
                    facing: Facing::Left,
                    ..right
                });
                let right = held_pose(&right);
                assert_eq!(left.hand, (-right.hand.0, right.hand.1), "{weapon:?}");
                assert_eq!(left.kick, (-right.kick.0, right.kick.1));
                assert_eq!(left.angle, -right.angle);
                assert_eq!(
                    (left.body, left.body_frame, left.frame, left.visible),
                    (right.body, right.body_frame, right.frame, right.visible)
                );
            }
        }
    }

    const BODY_CENTRE_ROW: f32 = 5.0;

    fn half_texel(weapon: WeaponKind) -> f32 {
        0.5 * HELD_SCALE / held_sprite(weapon).density() as f32
    }

    const GLOVE_KEYS: [char; 3] = ['B', 'C', 'D'];

    fn shade(key: char) -> Pixel {
        Pixel::Color(palette_color(key).expect("palette key"))
    }

    fn cells(catalog: &Catalog, id: SpriteId, frame: usize) -> Vec<(i32, i32, Pixel)> {
        let sprite = catalog.sprite(id);
        sprite.frames[frame]
            .iter()
            .enumerate()
            .filter(|(_, pixel)| **pixel != Pixel::Clear)
            .map(|(index, pixel)| {
                let index = index as i32;
                let width = sprite.width as i32;
                (index % width, index / width, *pixel)
            })
            .collect()
    }

    fn drawn(catalog: &Catalog, input: &HeldInput) -> Vec<((f32, f32), Pixel)> {
        let pose = held_pose(input);
        cells(catalog, held_sprite(input.weapon), pose.frame)
            .into_iter()
            .map(|(x, y, pixel)| {
                let centre = (x as f32 + 0.5, y as f32 + 0.5);
                (
                    weapon_point(input.weapon, &pose, input.facing, centre),
                    pixel,
                )
            })
            .collect()
    }

    fn object(catalog: &Catalog, input: &HeldInput) -> Vec<(f32, f32)> {
        drawn(catalog, input)
            .into_iter()
            .filter(|(_, pixel)| {
                *pixel != shade('k') && GLOVE_KEYS.iter().all(|&key| *pixel != shade(key))
            })
            .map(|(point, _)| point)
            .collect()
    }

    fn weapons_of(wanted: Grip) -> impl Iterator<Item = WeaponKind> {
        WeaponKind::ALL
            .into_iter()
            .filter(move |&weapon| grip(weapon) == wanted)
    }

    #[test]
    fn a_weapon_without_gauge_shows_its_ready_frame() {
        use WeaponKind as W;
        let frame = |weapon, since_selected, animated| {
            held_pose(&HeldInput {
                since_selected,
                animated,
                ..input(weapon)
            })
            .frame
        };
        for weapon in [
            W::Rifle,
            W::XRay,
            W::Dynamite,
            W::Mine,
            W::RockWall,
            W::Clone,
            W::Teleporter,
            W::Bubble,
            W::TimePill,
            W::Grapple,
            W::Fist,
            W::Bat,
            W::MachineGun,
            W::Girder,
            W::Sheep,
        ] {
            assert_eq!(frame(weapon, 0.1, true), 0, "{weapon:?}");
            assert_eq!(frame(weapon, 0.3, true), 1, "{weapon:?}");
            assert_eq!(frame(weapon, 0.3, false), 0, "{weapon:?}");
            let spent = held_pose(&fired(weapon, 1.0));
            assert_ne!(spent.frame, 1, "{weapon:?}");
        }
        for weapon in [W::Rocket, W::Grenade, W::FragGrenade, W::AcidFlask] {
            assert_eq!(frame(weapon, 10.0, true), 0, "{weapon:?}");
        }
    }

    #[test]
    fn the_pill_reaches_the_mouth() {
        let catalog = Catalog::load();
        for facing in [Facing::Right, Facing::Left] {
            let at = |since| HeldInput {
                facing,
                ..fired(WeaponKind::TimePill, since)
            };
            let in_mouth = |since| {
                let points = object(&catalog, &at(since));
                let count = points.len() as f32;
                let ahead = points.iter().map(|&(x, _)| x).sum::<f32>() / count;
                let height = points.iter().map(|&(_, y)| y).sum::<f32>() / count;
                (1.0..3.0).contains(&(ahead * facing.sign() as f32)) && (3.0..5.0).contains(&height)
            };
            assert!(!in_mouth(0.0), "{facing:?}");
            assert!(in_mouth(0.149), "{facing:?}");
            let height = |since| held_pose(&at(since)).hand.1;
            assert!(height(0.0) > height(0.07) && height(0.07) > height(0.14));
            assert!(!held_pose(&at(0.16)).visible);
        }
    }

    #[test]
    fn placed_objects_stay_off_the_ground_until_the_shot() {
        let catalog = Catalog::load();
        let lowest = |input: &HeldInput| {
            drawn(&catalog, input)
                .into_iter()
                .map(|((_, y), _)| y + half_texel(input.weapon))
                .fold(f32::MIN, f32::max)
        };
        for weapon in weapons_of(Grip::Place) {
            for since_selected in [0.3, 10.0] {
                let held = HeldInput {
                    since_selected,
                    ..input(weapon)
                };
                assert!(lowest(&held) <= 9.0, "{weapon:?} {}", lowest(&held));
                let nearest = object(&catalog, &held)
                    .into_iter()
                    .map(|(x, _)| x - half_texel(weapon))
                    .fold(f32::MAX, f32::min);
                assert!(nearest <= 4.0, "{weapon:?} {nearest}");
            }
            let down = lowest(&fired(weapon, 0.0));
            assert!((down - 10.0).abs() <= 0.25, "{weapon:?} {down}");
        }
    }

    #[test]
    fn the_arm_reaches_the_thrown_object() {
        let catalog = Catalog::load();
        for weapon in weapons_of(Grip::Throw) {
            let pose = held_pose(&input(weapon));
            let grip_at = weapon_point(weapon, &pose, Facing::Right, grip_pixel(weapon));
            assert_eq!(
                length((grip_at.0 - pose.hand.0, grip_at.1 - pose.hand.1)),
                0.0
            );
            assert!(pose.hand.1 > 1.0, "{weapon:?}");
            assert!((2.5..=3.5).contains(&pose.hand.0), "{weapon:?}");
            let (grip_x, grip_y) = grip_pixel(weapon);
            for frame in 0..3 {
                let opaque: std::collections::HashSet<(i32, i32)> =
                    cells(&catalog, held_sprite(weapon), frame)
                        .into_iter()
                        .map(|(x, y, _)| (x, y))
                        .collect();
                let start = (grip_x as i32, grip_y as i32);
                assert!(opaque.contains(&start), "{weapon:?} {frame}");
                let mut joined = std::collections::HashSet::from([start]);
                let mut open = vec![start];
                while let Some((x, y)) = open.pop() {
                    for next in (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (x + dx, y + dy))) {
                        if opaque.contains(&next) && joined.insert(next) {
                            open.push(next);
                        }
                    }
                }
                assert!(joined.len() * 4 >= opaque.len() * 3, "{weapon:?} {frame}");
            }
        }
    }

    #[test]
    fn the_arm_stays_close_to_the_body() {
        for weapon in WeaponKind::ALL {
            let pose = held_pose(&input(weapon));
            let joint = shoulder(grip(weapon), Facing::Right);
            let reach = length((pose.hand.0 - joint.0, pose.hand.1 - joint.1));
            assert!(reach <= 3.75, "{weapon:?} {reach}");
            let away = length((pose.hand.0, pose.hand.1 - BODY_CENTRE_ROW));
            assert!(away <= 6.0, "{weapon:?} {away}");
        }
    }

    #[test]
    fn a_held_weapon_is_no_bigger_than_its_owner() {
        let catalog = Catalog::load();
        for weapon in WeaponKind::ALL {
            let columns: Vec<f32> = drawn(&catalog, &input(weapon))
                .into_iter()
                .map(|((x, _), _)| x)
                .collect();
            let left = columns.iter().copied().fold(f32::MAX, f32::min);
            let right = columns.iter().copied().fold(f32::MIN, f32::max);
            let width = right - left + 2.0 * half_texel(weapon);
            assert!(width <= 10.0, "{weapon:?} {width}");
        }
    }

    #[test]
    fn the_eye_stays_visible() {
        let catalog = Catalog::load();
        for weapon in WeaponKind::ALL {
            for facing in [Facing::Right, Facing::Left] {
                for (aim_degrees, seconds) in [(0, 0.0), (0, 0.14), (45, 0.0), (45, 0.14)] {
                    let held = HeldInput {
                        facing,
                        aim_degrees,
                        seconds,
                        ..input(weapon)
                    };
                    let pose = held_pose(&held);
                    let eye: Vec<(f32, f32)> = cells(&catalog, pose.body, pose.body_frame)
                        .into_iter()
                        .filter(|(_, _, pixel)| *pixel == shade('w') || *pixel == shade('u'))
                        .map(|(x, y, _)| {
                            let left = match facing {
                                Facing::Right => x - 4,
                                Facing::Left => 3 - x,
                            };
                            (left as f32, y as f32)
                        })
                        .collect();
                    assert_eq!(eye.len(), 2);
                    for ((x, y), _) in drawn(&catalog, &held) {
                        let hides = eye.iter().any(|&(left, top)| {
                            x > left - 0.25 && x < left + 1.25 && y > top - 0.25 && y < top + 1.25
                        });
                        assert!(!hides, "{weapon:?} {facing:?} {aim_degrees} at {x} {y}");
                    }
                }
            }
        }
    }
}
