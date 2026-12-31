use crate::reactions::Mood;
use raylib::prelude::{Rectangle, Vector2};
use sf_assets::SpriteId;
use sf_core::{Angle, Fx, IVec2};
use sf_game::tuning::TICKS_PER_SECOND;
use sf_game::{
    Aiming, BuildingKind, CrateKind, Facing, Game, Load, Motion, Phase, Projectile, Unit,
    WeaponKind,
};

pub const ANIMATION_TICKS: u64 = 8;
pub const GIRDER_SPIN_TICKS: u64 = 4;
pub const HURT_TICKS: u64 = 6;
pub const MOVING_TICKS: u64 = 6;
pub const CROSSHAIR_DISTANCE: i32 = 16;
pub const PLANE_TICKS: u64 = 6;
const PLANE_PREFIX: &str = "plane_";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnitPose {
    pub alive: bool,
    pub motion: Motion,
    pub rising: bool,
    pub moving: bool,
    pub aiming: bool,
    pub hurt: bool,
    pub in_water: bool,
    pub floating: bool,
    pub mood: Option<Mood>,
}

#[derive(Default)]
pub struct UnitTracker {
    hurt_until: Vec<u64>,
    moving_until: Vec<u64>,
    last_x: Vec<Option<i32>>,
    drawn_at: Option<u64>,
    fired: Option<(u8, u64)>,
}

fn seconds_since(at: u64, tick: u64, alpha: f32) -> f32 {
    (tick.saturating_sub(at) as f32 + alpha) / TICKS_PER_SECOND as f32
}

pub fn usual_ticks(name: &str) -> u64 {
    if name == SpriteId::ProjGirder.name() {
        GIRDER_SPIN_TICKS
    } else if name.starts_with(PLANE_PREFIX) {
        PLANE_TICKS
    } else {
        ANIMATION_TICKS
    }
}

pub fn timed_frame(tick: u64, timing: &[u8], frames: usize, usual: u64) -> usize {
    let total: u64 = timing.iter().map(|&ticks| u64::from(ticks)).sum();
    if timing.len() != frames || total == 0 {
        return ((tick / usual.max(1)) % frames.max(1) as u64) as usize;
    }
    let mut left = tick % total;
    for (frame, &ticks) in timing.iter().enumerate() {
        match left.checked_sub(u64::from(ticks)) {
            Some(after) => left = after,
            None => return frame,
        }
    }
    0
}

pub fn animation_frame(tick: u64, timing: &[u8], frames: usize) -> usize {
    timed_frame(tick, timing, frames, ANIMATION_TICKS)
}

pub fn projectile_frame(id: SpriteId, tick: u64, timing: &[u8], frames: usize) -> usize {
    timed_frame(tick, timing, frames, usual_ticks(id.name()))
}

pub fn unit_sprite(pose: &UnitPose) -> SpriteId {
    if !pose.alive {
        return SpriteId::UnitGrave;
    }
    if pose.floating {
        return if pose.moving {
            SpriteId::UnitBuoySwim
        } else {
            SpriteId::UnitBuoy
        };
    }
    if pose.hurt {
        return SpriteId::UnitHurt;
    }
    match pose.motion {
        Motion::Parachute | Motion::Aboard => SpriteId::UnitFall,
        Motion::Climbing => SpriteId::UnitWalk,
        Motion::Drilling | Motion::Roped | Motion::Driving => SpriteId::UnitAim,
        Motion::Airborne if pose.rising => SpriteId::UnitJump,
        Motion::Airborne => SpriteId::UnitFall,
        Motion::Grounded => grounded_sprite(pose),
    }
}

fn grounded_sprite(pose: &UnitPose) -> SpriteId {
    let calm = !matches!(pose.mood, Some(Mood::Drowning | Mood::Hot));
    if pose.aiming && !pose.moving && calm {
        return SpriteId::UnitAim;
    }
    match pose.mood {
        Some(Mood::Mock | Mood::Laugh) => SpriteId::UnitLaugh,
        Some(Mood::Scared) => SpriteId::UnitScared,
        Some(Mood::Cold) => SpriteId::UnitCold,
        Some(Mood::Hot) => SpriteId::UnitHot,
        Some(Mood::Sad) => SpriteId::UnitSad,
        Some(Mood::Drowning) => SpriteId::UnitSwim,
        Some(Mood::Happy) => SpriteId::UnitVictory,
        Some(Mood::Dizzy) => SpriteId::UnitHurt,
        Some(Mood::Hurt | Mood::Relieved | Mood::Sweat) | None => resting_sprite(pose),
    }
}

fn resting_sprite(pose: &UnitPose) -> SpriteId {
    if pose.in_water {
        SpriteId::UnitSwim
    } else if pose.moving {
        SpriteId::UnitWalk
    } else {
        SpriteId::UnitIdle
    }
}

pub fn card_sprite(weapon: WeaponKind) -> SpriteId {
    match weapon {
        WeaponKind::Rocket => SpriteId::CardRocket,
        WeaponKind::Grenade => SpriteId::CardGrenade,
        WeaponKind::Rifle => SpriteId::CardRifle,
        WeaponKind::Dynamite => SpriteId::CardDynamite,
        WeaponKind::Drill => SpriteId::CardDrill,
        WeaponKind::Airstrike => SpriteId::CardAirstrike,
        WeaponKind::SandBomb => SpriteId::CardSandBomb,
        WeaponKind::WaterBomb => SpriteId::CardWaterBomb,
        WeaponKind::LavaCocktail => SpriteId::CardLavaCocktail,
        WeaponKind::AcidFlask => SpriteId::CardAcidFlask,
        WeaponKind::Teleporter => SpriteId::CardTeleporter,
        WeaponKind::Mine => SpriteId::CardMine,
        WeaponKind::RockWall => SpriteId::CardRockWall,
        WeaponKind::Fist => SpriteId::CardFist,
        WeaponKind::Bubble => SpriteId::CardBubble,
        WeaponKind::Grapple => SpriteId::CardGrapple,
        WeaponKind::TimePill => SpriteId::CardTimePill,
        WeaponKind::AtomicBomb => SpriteId::CardAtomicBomb,
        WeaponKind::XRay => SpriteId::CardXray,
        WeaponKind::Clone => SpriteId::CardClone,
        WeaponKind::FragGrenade => SpriteId::CardFragGrenade,
        WeaponKind::Bat => SpriteId::CardBat,
        WeaponKind::MachineGun => SpriteId::CardMachineGun,
        WeaponKind::Girder => SpriteId::CardGirder,
        WeaponKind::BlessedGrenade => SpriteId::CardBlessedGrenade,
        WeaponKind::Banana => SpriteId::CardBanana,
        WeaponKind::Napalm => SpriteId::CardNapalm,
        WeaponKind::Sheep => SpriteId::CardSheep,
        WeaponKind::HomingMissile => SpriteId::CardHomingMissile,
        WeaponKind::GrenadeLauncher => SpriteId::CardGrenadeLauncher,
        WeaponKind::Turret => SpriteId::CardTurret,
        WeaponKind::Stairs => SpriteId::CardStairs,
        WeaponKind::Fort => SpriteId::CardFort,
        WeaponKind::Interceptor => SpriteId::CardInterceptor,
        WeaponKind::Tesla => SpriteId::CardTesla,
        WeaponKind::Fan => SpriteId::CardFan,
    }
}

pub fn building_sprite(kind: BuildingKind) -> Option<SpriteId> {
    match kind {
        BuildingKind::Turret => Some(SpriteId::BuildingTurret),
        BuildingKind::Interceptor => Some(SpriteId::BuildingInterceptor),
        BuildingKind::Tesla => Some(SpriteId::BuildingTesla),
        BuildingKind::Fan => Some(SpriteId::BuildingFan),
    }
}

pub fn held_sprite(weapon: WeaponKind) -> SpriteId {
    match weapon {
        WeaponKind::Rocket => SpriteId::HeldRocket,
        WeaponKind::Grenade => SpriteId::HeldGrenade,
        WeaponKind::Rifle => SpriteId::HeldRifle,
        WeaponKind::Dynamite => SpriteId::HeldDynamite,
        WeaponKind::Drill => SpriteId::HeldDrill,
        WeaponKind::Airstrike => SpriteId::HeldAirstrike,
        WeaponKind::SandBomb => SpriteId::HeldSandBomb,
        WeaponKind::WaterBomb => SpriteId::HeldWaterBomb,
        WeaponKind::LavaCocktail => SpriteId::HeldLavaCocktail,
        WeaponKind::AcidFlask => SpriteId::HeldAcidFlask,
        WeaponKind::Teleporter => SpriteId::HeldTeleporter,
        WeaponKind::Mine => SpriteId::HeldMine,
        WeaponKind::RockWall => SpriteId::HeldRockWall,
        WeaponKind::Fist => SpriteId::HeldFist,
        WeaponKind::Grapple => SpriteId::HeldGrapple,
        WeaponKind::TimePill => SpriteId::HeldTimePill,
        WeaponKind::AtomicBomb => SpriteId::HeldAtomicBomb,
        WeaponKind::XRay => SpriteId::HeldXray,
        WeaponKind::Clone => SpriteId::HeldClone,
        WeaponKind::FragGrenade => SpriteId::HeldFragGrenade,
        WeaponKind::Bubble => SpriteId::HeldBubble,
        WeaponKind::Bat => SpriteId::HeldBat,
        WeaponKind::MachineGun => SpriteId::HeldMachineGun,
        WeaponKind::Girder => SpriteId::HeldGirder,
        WeaponKind::BlessedGrenade => SpriteId::HeldBlessedGrenade,
        WeaponKind::Banana => SpriteId::HeldBanana,
        WeaponKind::Napalm => SpriteId::HeldNapalm,
        WeaponKind::Sheep => SpriteId::HeldSheep,
        WeaponKind::HomingMissile => SpriteId::HeldHomingMissile,
        WeaponKind::GrenadeLauncher => SpriteId::HeldGrenadeLauncher,
        WeaponKind::Turret => SpriteId::HeldTurret,
        WeaponKind::Stairs => SpriteId::HeldStairs,
        WeaponKind::Fort => SpriteId::HeldFort,
        WeaponKind::Interceptor => SpriteId::HeldInterceptor,
        WeaponKind::Tesla => SpriteId::HeldTesla,
        WeaponKind::Fan => SpriteId::HeldFan,
    }
}

fn weapon_sprite(weapon: WeaponKind) -> SpriteId {
    match weapon {
        WeaponKind::Rocket => SpriteId::WeaponRocket,
        WeaponKind::Grenade => SpriteId::WeaponGrenade,
        WeaponKind::Rifle => SpriteId::WeaponRifle,
        WeaponKind::Dynamite => SpriteId::WeaponDynamite,
        WeaponKind::Drill => SpriteId::WeaponDrill,
        WeaponKind::Airstrike => SpriteId::WeaponRadio,
        WeaponKind::SandBomb => SpriteId::WeaponSandBomb,
        WeaponKind::WaterBomb => SpriteId::WeaponWaterBomb,
        WeaponKind::LavaCocktail => SpriteId::WeaponLavaCocktail,
        WeaponKind::AcidFlask => SpriteId::WeaponAcidFlask,
        WeaponKind::Teleporter => SpriteId::WeaponTeleporter,
        WeaponKind::Mine => SpriteId::WeaponMine,
        WeaponKind::RockWall => SpriteId::WeaponRockWall,
        WeaponKind::Fist => SpriteId::WeaponFist,
        WeaponKind::Bubble => SpriteId::WeaponBubble,
        WeaponKind::Grapple => SpriteId::WeaponGrapple,
        WeaponKind::TimePill => SpriteId::WeaponTimePill,
        WeaponKind::AtomicBomb => SpriteId::WeaponAtomicBomb,
        WeaponKind::XRay => SpriteId::WeaponXray,
        WeaponKind::Clone => SpriteId::WeaponClone,
        WeaponKind::FragGrenade => SpriteId::WeaponFragGrenade,
        WeaponKind::Bat => SpriteId::WeaponBat,
        WeaponKind::MachineGun => SpriteId::WeaponMachineGun,
        WeaponKind::Girder => SpriteId::WeaponGirder,
        WeaponKind::BlessedGrenade => SpriteId::WeaponBlessedGrenade,
        WeaponKind::Banana => SpriteId::WeaponBanana,
        WeaponKind::Napalm => SpriteId::WeaponNapalm,
        WeaponKind::Sheep => SpriteId::WeaponSheep,
        WeaponKind::HomingMissile => SpriteId::WeaponHomingMissile,
        WeaponKind::GrenadeLauncher => SpriteId::WeaponGrenadeLauncher,
        WeaponKind::Turret => SpriteId::WeaponTurret,
        WeaponKind::Stairs => SpriteId::WeaponStairs,
        WeaponKind::Fort => SpriteId::WeaponFort,
        WeaponKind::Interceptor => SpriteId::WeaponInterceptor,
        WeaponKind::Tesla => SpriteId::WeaponTesla,
        WeaponKind::Fan => SpriteId::WeaponFan,
    }
}

pub fn projectile_sprite(weapon: WeaponKind, load: Load) -> SpriteId {
    match load {
        Load::Shard => return SpriteId::ProjShard,
        Load::Shell => return SpriteId::ProjShell,
        Load::Bullet => return SpriteId::ProjBullet,
        Load::Banana => return SpriteId::ProjBanana,
        Load::Girder(_) | Load::Kit(_) => return SpriteId::ProjGirder,
        Load::Cruise(_) => return SpriteId::ProjHomingMissile,
        Load::Weapon => {}
    }
    match weapon {
        WeaponKind::Rocket => SpriteId::ProjRocket,
        WeaponKind::Airstrike => SpriteId::ProjMissile,
        WeaponKind::Dynamite => SpriteId::ProjDynamiteLit,
        WeaponKind::AtomicBomb => SpriteId::ProjAtomic,
        WeaponKind::BlessedGrenade => SpriteId::ProjBlessedGrenade,
        WeaponKind::Banana => SpriteId::ProjBanana,
        WeaponKind::Napalm => SpriteId::ProjNapalm,
        WeaponKind::Sheep => SpriteId::ProjSheep,
        WeaponKind::HomingMissile => SpriteId::ProjHomingMissile,
        WeaponKind::GrenadeLauncher => SpriteId::ProjGrenadeLauncher,
        other => weapon_sprite(other),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Nose {
    Right,
    Down,
}

fn nose(projectile: &Projectile) -> Option<Nose> {
    match (projectile.load, projectile.weapon) {
        (Load::Shell | Load::Cruise(_), _) => Some(Nose::Right),
        (Load::Weapon, WeaponKind::Rocket | WeaponKind::HomingMissile) => Some(Nose::Right),
        (Load::Weapon, WeaponKind::Airstrike) => Some(Nose::Down),
        _ => None,
    }
}

fn velocity(projectile: &Projectile) -> (f32, f32) {
    (projectile.vel.x.to_f32(), projectile.vel.y.to_f32())
}

pub fn projectile_degrees(projectile: &Projectile) -> f32 {
    let (x, y) = velocity(projectile);
    let Some(nose) = nose(projectile).filter(|_| x != 0.0 || y != 0.0) else {
        return 0.0;
    };
    let heading = y.atan2(x).to_degrees();
    match nose {
        Nose::Right => heading,
        Nose::Down => heading - 90.0,
    }
}

pub fn projectile_turn(projectile: &Projectile) -> (f32, bool) {
    let flipped = nose(projectile) == Some(Nose::Right) && velocity(projectile).0 < 0.0;
    (projectile_degrees(projectile), flipped)
}

pub struct Turned {
    pub dest: Rectangle,
    pub pivot: Vector2,
    pub degrees: f32,
    pub mirrored: bool,
}

pub fn turned_about(
    origin: (i32, i32),
    size: (f32, f32),
    (degrees, flipped): (f32, bool),
) -> Turned {
    let half = Vector2::new(size.0 / 2.0, size.1 / 2.0);
    Turned {
        dest: Rectangle::new(
            origin.0 as f32 + half.x,
            origin.1 as f32 + half.y,
            size.0,
            size.1,
        ),
        pivot: half,
        degrees: if flipped { degrees + 180.0 } else { degrees },
        mirrored: flipped,
    }
}

pub fn projectile_tail(projectile: &Projectile, cells: (i32, i32)) -> (f32, f32) {
    let at = (projectile.pos.x.to_f32(), projectile.pos.y.to_f32());
    let (x, y) = velocity(projectile);
    let speed = x.hypot(y);
    let Some(nose) = nose(projectile).filter(|_| speed > 0.0) else {
        return at;
    };
    let length = match nose {
        Nose::Right => cells.0,
        Nose::Down => cells.1,
    } as f32;
    let reach = length / 2.0 / speed;
    (at.0 - x * reach, at.1 - y * reach)
}

pub fn crate_sprite(kind: CrateKind) -> SpriteId {
    match kind {
        CrateKind::Health => SpriteId::CrateHealth,
        CrateKind::Ammo(_) => SpriteId::CrateWeapon,
    }
}

pub fn crosshair_cell(unit: &Unit) -> IVec2 {
    let aim = Angle::from_degrees(unit.aim_degrees);
    let angle = match unit.facing {
        Facing::Right => aim,
        Facing::Left => aim.mirrored(),
    };
    let center = unit.center();
    let offset = angle.dir().scale(Fx::from_int(CROSSHAIR_DISTANCE));
    IVec2 {
        x: center.x + offset.x.floor(),
        y: center.y + offset.y.floor(),
    }
}

pub fn crosshair_cells(game: &Game, reticle: Option<IVec2>) -> [Option<IVec2>; 2] {
    let flying = game.projectiles().iter().find_map(|shot| shot.homing);
    if flying.is_none() && game.dive_in_hand().is_some() {
        return [reticle.or(game.target()), None];
    }
    let Some(unit) = game
        .active_unit()
        .filter(|&id| game.phase() == Phase::Action && game.vehicle_of(id).is_none())
        .and_then(|id| game.units().get(usize::from(id)))
    else {
        return [flying, None];
    };
    match game.selected_weapon().spec().aiming {
        Aiming::None | Aiming::Power => [flying, None],
        Aiming::Target => [reticle.or(game.target()), None],
        Aiming::TargetAndPower => [reticle.or(game.target()), Some(crosshair_cell(unit))],
        Aiming::Angle | Aiming::AngleAndPower => [Some(crosshair_cell(unit)), None],
    }
}

impl UnitTracker {
    pub fn new() -> UnitTracker {
        UnitTracker::default()
    }

    pub fn clear(&mut self) {
        *self = UnitTracker::default();
    }

    fn fit(&mut self, len: usize) {
        if self.hurt_until.len() < len {
            self.hurt_until.resize(len, 0);
            self.moving_until.resize(len, 0);
            self.last_x.resize(len, None);
        }
    }

    pub fn mark_drawn(&mut self, tick: u64) {
        self.drawn_at = Some(tick);
        self.fired = None;
    }

    pub fn mark_fired(&mut self, unit: u8, tick: u64) {
        self.fired = Some((unit, tick));
    }

    pub fn since_drawn(&self, tick: u64, alpha: f32) -> f32 {
        self.drawn_at
            .map_or(f32::MAX, |at| seconds_since(at, tick, alpha))
    }

    pub fn since_fired(&self, unit: u8, tick: u64, alpha: f32) -> Option<f32> {
        self.fired
            .filter(|&(shooter, _)| shooter == unit)
            .map(|(_, at)| seconds_since(at, tick, alpha))
    }

    pub fn mark_hurt(&mut self, unit: u8, tick: u64) {
        self.fit(usize::from(unit) + 1);
        self.hurt_until[usize::from(unit)] = tick + HURT_TICKS;
    }

    pub fn observe(&mut self, units: &[Unit], tick: u64) {
        self.fit(units.len());
        for (index, unit) in units.iter().enumerate() {
            let x = unit.pos.x.floor();
            if self.last_x[index].is_some_and(|previous| previous != x) {
                self.moving_until[index] = tick + MOVING_TICKS;
            }
            self.last_x[index] = Some(x);
        }
    }

    pub fn is_hurt(&self, unit: u8, tick: u64) -> bool {
        self.hurt_until
            .get(usize::from(unit))
            .is_some_and(|until| tick < *until)
    }

    pub fn still_seconds(&self, unit: u8, tick: u64) -> f32 {
        let moved = self
            .moving_until
            .get(usize::from(unit))
            .map_or(0, |until| until.saturating_sub(MOVING_TICKS));
        tick.saturating_sub(moved) as f32 / TICKS_PER_SECOND as f32
    }

    pub fn is_moving(&self, unit: u8, tick: u64) -> bool {
        self.moving_until
            .get(usize::from(unit))
            .is_some_and(|until| tick < *until)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_core::FxVec2;

    fn pose() -> UnitPose {
        UnitPose {
            alive: true,
            motion: Motion::Grounded,
            rising: false,
            moving: false,
            aiming: false,
            hurt: false,
            in_water: false,
            floating: false,
            mood: None,
        }
    }

    #[test]
    fn animation_advances_every_eight_ticks() {
        assert_eq!(animation_frame(0, &[], 4), 0);
        assert_eq!(animation_frame(7, &[], 4), 0);
        assert_eq!(animation_frame(8, &[], 4), 1);
        assert_eq!(animation_frame(32, &[], 4), 0);
        assert_eq!(animation_frame(100, &[], 0), 0);
    }

    #[test]
    fn timed_frames_follow_their_durations_and_loop() {
        let durations = [8, 4, 8];
        let shown: Vec<usize> = [0, 7, 8, 11, 12, 19, 20, 28]
            .into_iter()
            .map(|tick| timed_frame(tick, &durations, 3, ANIMATION_TICKS))
            .collect();
        assert_eq!(shown, [0, 0, 1, 1, 2, 2, 0, 1]);
        assert_eq!(timed_frame(12, &[], 3, ANIMATION_TICKS), 1);
        assert_eq!(timed_frame(12, &[], 3, PLANE_TICKS), 2);
        assert_eq!(timed_frame(12, &durations, 2, ANIMATION_TICKS), 1);
        assert_eq!(timed_frame(12, &[], 0, ANIMATION_TICKS), 0);
    }

    #[test]
    fn timing_drives_animations_and_projectiles() {
        assert_eq!(animation_frame(8, &[20, 4], 2), 0);
        assert_eq!(animation_frame(21, &[20, 4], 2), 1);
        assert_eq!(projectile_frame(SpriteId::ProjGirder, 5, &[], 2), 1);
        assert_eq!(projectile_frame(SpriteId::ProjGirder, 5, &[9, 9], 2), 0);
    }

    #[test]
    fn usual_cadences_depend_on_the_sprite() {
        assert_eq!(usual_ticks("unit_walk"), 8);
        assert_eq!(usual_ticks("proj_girder"), 4);
        assert_eq!(usual_ticks("plane_jet"), 6);
        assert_eq!(usual_ticks("plane_bomber_open"), 6);
    }

    #[test]
    fn unit_sprite_follows_the_pose() {
        assert_eq!(unit_sprite(&pose()), SpriteId::UnitIdle);
        assert_eq!(
            unit_sprite(&UnitPose {
                moving: true,
                ..pose()
            }),
            SpriteId::UnitWalk
        );
        assert_eq!(
            unit_sprite(&UnitPose {
                aiming: true,
                ..pose()
            }),
            SpriteId::UnitAim
        );
        assert_eq!(
            unit_sprite(&UnitPose {
                motion: Motion::Airborne,
                rising: true,
                ..pose()
            }),
            SpriteId::UnitJump
        );
        assert_eq!(
            unit_sprite(&UnitPose {
                motion: Motion::Airborne,
                ..pose()
            }),
            SpriteId::UnitFall
        );
        assert_eq!(
            unit_sprite(&UnitPose {
                motion: Motion::Climbing,
                ..pose()
            }),
            SpriteId::UnitWalk
        );
        assert_eq!(
            unit_sprite(&UnitPose {
                motion: Motion::Parachute,
                ..pose()
            }),
            SpriteId::UnitFall
        );
    }

    #[test]
    fn moods_pick_their_pose() {
        for (mood, expected) in [
            (Mood::Mock, SpriteId::UnitLaugh),
            (Mood::Laugh, SpriteId::UnitLaugh),
            (Mood::Scared, SpriteId::UnitScared),
            (Mood::Cold, SpriteId::UnitCold),
            (Mood::Hot, SpriteId::UnitHot),
            (Mood::Sad, SpriteId::UnitSad),
            (Mood::Drowning, SpriteId::UnitSwim),
            (Mood::Happy, SpriteId::UnitVictory),
            (Mood::Dizzy, SpriteId::UnitHurt),
            (Mood::Relieved, SpriteId::UnitIdle),
            (Mood::Sweat, SpriteId::UnitIdle),
        ] {
            let pose = UnitPose {
                mood: Some(mood),
                ..pose()
            };
            assert_eq!(unit_sprite(&pose), expected, "{mood:?}");
        }
    }

    #[test]
    fn aiming_keeps_the_aim_pose_except_drowning_and_hot() {
        let aiming = UnitPose {
            aiming: true,
            ..pose()
        };
        for mood in [Mood::Scared, Mood::Happy, Mood::Sad, Mood::Mock] {
            let pose = UnitPose {
                mood: Some(mood),
                ..aiming
            };
            assert_eq!(unit_sprite(&pose), SpriteId::UnitAim, "{mood:?}");
        }
        let drowning = UnitPose {
            mood: Some(Mood::Drowning),
            ..aiming
        };
        assert_eq!(unit_sprite(&drowning), SpriteId::UnitSwim);
        let hot = UnitPose {
            mood: Some(Mood::Hot),
            ..aiming
        };
        assert_eq!(unit_sprite(&hot), SpriteId::UnitHot);
    }

    #[test]
    fn airborne_ignores_moods() {
        for motion in [Motion::Airborne, Motion::Parachute, Motion::Climbing] {
            let plain = UnitPose { motion, ..pose() };
            let moody = UnitPose {
                mood: Some(Mood::Scared),
                ..plain
            };
            assert_eq!(unit_sprite(&moody), unit_sprite(&plain));
        }
    }

    #[test]
    fn water_without_mood_swims() {
        let wet = UnitPose {
            in_water: true,
            ..pose()
        };
        assert_eq!(unit_sprite(&wet), SpriteId::UnitSwim);
        let happy = UnitPose {
            mood: Some(Mood::Happy),
            ..wet
        };
        assert_eq!(unit_sprite(&happy), SpriteId::UnitVictory);
    }

    #[test]
    fn floating_units_use_the_buoy_sprite() {
        let floating = UnitPose {
            floating: true,
            in_water: true,
            ..pose()
        };
        assert_eq!(unit_sprite(&floating), SpriteId::UnitBuoy);
        for override_pose in [
            UnitPose {
                hurt: true,
                ..floating
            },
            UnitPose {
                mood: Some(Mood::Drowning),
                ..floating
            },
            UnitPose {
                mood: Some(Mood::Scared),
                aiming: true,
                ..floating
            },
        ] {
            assert_eq!(unit_sprite(&override_pose), SpriteId::UnitBuoy);
        }
    }

    #[test]
    fn swimming_floating_units_use_the_buoy_swim_sprite() {
        let swimming = UnitPose {
            floating: true,
            moving: true,
            ..pose()
        };
        assert_eq!(unit_sprite(&swimming), SpriteId::UnitBuoySwim);
    }

    #[test]
    fn dead_units_still_use_the_grave() {
        let dead = UnitPose {
            alive: false,
            floating: true,
            hurt: true,
            ..pose()
        };
        assert_eq!(unit_sprite(&dead), SpriteId::UnitGrave);
    }

    #[test]
    fn hurt_and_dead_override_the_pose() {
        assert_eq!(
            unit_sprite(&UnitPose {
                hurt: true,
                moving: true,
                ..pose()
            }),
            SpriteId::UnitHurt
        );
        assert_eq!(
            unit_sprite(&UnitPose {
                alive: false,
                hurt: true,
                ..pose()
            }),
            SpriteId::UnitGrave
        );
    }

    #[test]
    fn the_target_stays_marked_through_the_charge_and_the_flight() {
        let mut game = crate::test_game::game_in_action();
        let act = |game: &mut Game, buttons, commands: Vec<sf_game::Command>| {
            game.step(&sf_game::TickInput { buttons, commands });
        };
        let none = sf_game::Buttons::empty();
        let select = sf_game::Command::SelectWeapon(WeaponKind::HomingMissile);
        act(&mut game, none, vec![select]);
        assert!(crosshair_cells(&game, None)[0].is_none());
        let target = IVec2 { x: 40, y: 30 };
        let reticle = IVec2 { x: 90, y: 30 };
        act(&mut game, none, vec![sf_game::Command::SetTarget(target)]);
        assert_eq!(crosshair_cells(&game, None)[0], Some(target));
        assert_eq!(crosshair_cells(&game, Some(reticle))[0], Some(reticle));
        for _ in 0..10 {
            act(&mut game, sf_game::Buttons::FIRE, Vec::new());
        }
        assert!(game.charging());
        assert_eq!(crosshair_cells(&game, None)[0], Some(target));
        act(&mut game, none, Vec::new());
        assert_eq!(game.phase(), Phase::Retreat);
        assert_eq!(crosshair_cells(&game, None), [Some(target), None]);
    }

    #[test]
    fn every_weapon_has_its_sprites() {
        assert_eq!(card_sprite(WeaponKind::Airstrike), SpriteId::CardAirstrike);
        assert_eq!(card_sprite(WeaponKind::Fist), SpriteId::CardFist);
        assert_eq!(
            projectile_sprite(WeaponKind::Rocket, Load::Weapon),
            SpriteId::ProjRocket
        );
        assert_eq!(
            projectile_sprite(WeaponKind::Airstrike, Load::Weapon),
            SpriteId::ProjMissile
        );
        assert_eq!(
            projectile_sprite(WeaponKind::Dynamite, Load::Weapon),
            SpriteId::ProjDynamiteLit
        );
        assert_eq!(
            projectile_sprite(WeaponKind::Grenade, Load::Weapon),
            SpriteId::WeaponGrenade
        );
        assert_eq!(
            projectile_sprite(WeaponKind::WaterBomb, Load::Weapon),
            SpriteId::WeaponWaterBomb
        );
        let distinct: std::collections::HashSet<SpriteId> = WeaponKind::ALL
            .iter()
            .map(|kind| card_sprite(*kind))
            .collect();
        assert_eq!(distinct.len(), WeaponKind::COUNT);
        assert_eq!(
            projectile_sprite(WeaponKind::HomingMissile, Load::Weapon),
            SpriteId::ProjHomingMissile
        );
        assert_eq!(card_sprite(WeaponKind::Sheep), SpriteId::CardSheep);
        assert_eq!(
            projectile_sprite(WeaponKind::AtomicBomb, Load::Weapon),
            SpriteId::ProjAtomic
        );
        assert_eq!(
            projectile_sprite(WeaponKind::FragGrenade, Load::Weapon),
            SpriteId::WeaponFragGrenade
        );
        assert_eq!(
            projectile_sprite(WeaponKind::FragGrenade, Load::Shard),
            SpriteId::ProjShard
        );
        assert_eq!(
            projectile_sprite(WeaponKind::Rocket, Load::Shell),
            SpriteId::ProjShell
        );
        assert_eq!(
            projectile_sprite(WeaponKind::Rifle, Load::Bullet),
            SpriteId::ProjBullet
        );
    }

    fn flying(weapon: WeaponKind, load: Load, vel: (i32, i32)) -> Projectile {
        Projectile {
            weapon,
            owner: 0,
            pos: sf_core::FxVec2::from_ints(100, 50),
            vel: sf_core::FxVec2::from_ints(vel.0, vel.1),
            age: 1,
            fuse: None,
            load,
            homing: None,
            hunted: None,
        }
    }

    fn close(value: f32, expected: f32) {
        assert!((value - expected).abs() < 0.01, "{value} != {expected}");
    }

    #[test]
    fn pointed_shots_follow_their_path() {
        let shots = [
            (WeaponKind::Rocket, Load::Weapon),
            (WeaponKind::Rocket, Load::Shell),
            (WeaponKind::HomingMissile, Load::Weapon),
        ];
        let headings = [
            ((1, 0), 0.0),
            ((0, 1), 90.0),
            ((-1, 0), 180.0),
            ((1, -1), -45.0),
            ((0, 0), 0.0),
        ];
        for (weapon, load) in shots {
            for (vel, expected) in headings {
                close(projectile_degrees(&flying(weapon, load, vel)), expected);
            }
        }
    }

    #[test]
    fn the_strike_missile_is_drawn_nose_down() {
        let missile = |vel| flying(WeaponKind::Airstrike, Load::Weapon, vel);
        close(projectile_degrees(&missile((0, 1))), 0.0);
        close(projectile_degrees(&missile((1, 0))), -90.0);
        close(projectile_degrees(&missile((0, 0))), 0.0);
        assert!(!projectile_turn(&missile((-1, 1))).1);
    }

    #[test]
    fn round_shots_never_turn() {
        let shots = [
            (WeaponKind::Grenade, Load::Weapon),
            (WeaponKind::AtomicBomb, Load::Weapon),
            (WeaponKind::FragGrenade, Load::Shard),
            (WeaponKind::Rifle, Load::Bullet),
            (WeaponKind::Girder, Load::Girder(sf_game::GirderLean::Flat)),
        ];
        for (weapon, load) in shots {
            let turn = projectile_turn(&flying(weapon, load, (-3, 2)));
            assert_eq!(turn, (0.0, false), "{weapon:?} {load:?}");
        }
    }

    #[test]
    fn a_shot_heading_left_keeps_its_belly_down() {
        let turn = |vel| projectile_turn(&flying(WeaponKind::Rocket, Load::Weapon, vel));
        assert!(!turn((1, 1)).1);
        assert!(!turn((0, 1)).1);
        assert!(turn((-1, 1)).1);
        close(turn((-1, 0)).0, 180.0);
    }

    #[test]
    fn a_turned_shot_stays_on_its_center() {
        for turn in [(0.0, false), (37.0, false), (180.0, true)] {
            let turned = turned_about((10, 20), (24.0, 12.0), turn);
            close(
                turned.dest.x - turned.pivot.x + turned.dest.width / 2.0,
                22.0,
            );
            close(
                turned.dest.y - turned.pivot.y + turned.dest.height / 2.0,
                26.0,
            );
            close(turned.dest.x, 22.0);
            close(turned.dest.y, 26.0);
        }
        let upright = turned_about((0, 0), (24.0, 12.0), (30.0, false));
        assert!(!upright.mirrored);
        close(upright.degrees, 30.0);
        let flipped = turned_about((0, 0), (24.0, 12.0), (180.0, true));
        assert!(flipped.mirrored);
        close(flipped.degrees, 360.0);
    }

    #[test]
    fn smoke_leaves_from_the_tail() {
        let tail = |weapon, load, vel| projectile_tail(&flying(weapon, load, vel), (6, 3));
        let rocket = tail(WeaponKind::Rocket, Load::Weapon, (5, 0));
        close(rocket.0, 97.0);
        close(rocket.1, 50.0);
        let falling = projectile_tail(&flying(WeaponKind::Airstrike, Load::Weapon, (0, 2)), (3, 6));
        close(falling.0, 100.0);
        close(falling.1, 47.0);
        let grenade = tail(WeaponKind::Grenade, Load::Weapon, (5, 0));
        close(grenade.0, 100.0);
        let still = tail(WeaponKind::Rocket, Load::Weapon, (0, 0));
        close(still.0, 100.0);
    }

    #[test]
    fn every_weapon_has_a_held_sprite() {
        for kind in WeaponKind::ALL {
            let card = card_sprite(kind).name();
            let held = held_sprite(kind).name();
            assert_eq!(held.strip_prefix("held_"), card.strip_prefix("card_"));
        }
    }

    #[test]
    fn crates_use_their_sprite() {
        assert_eq!(crate_sprite(CrateKind::Health), SpriteId::CrateHealth);
        assert_eq!(
            crate_sprite(CrateKind::Ammo(WeaponKind::Rocket)),
            SpriteId::CrateWeapon
        );
    }

    fn unit_aiming(facing: Facing, degrees: i32) -> Unit {
        let mut unit = Unit::new(0, 0, IVec2 { x: 100, y: 100 }, 100);
        unit.facing = facing;
        unit.aim_degrees = degrees;
        unit
    }

    #[test]
    fn crosshair_is_sixteen_cells_along_the_aim() {
        let right = unit_aiming(Facing::Right, 0);
        let center = right.center();
        let cell = crosshair_cell(&right);
        assert_eq!((cell.x - center.x, cell.y - center.y), (16, 0));
        let left = unit_aiming(Facing::Left, 0);
        let cell = crosshair_cell(&left);
        assert!((cell.x - (left.center().x - 16)).abs() <= 1);
        assert!((cell.y - left.center().y).abs() <= 1);
        let up = unit_aiming(Facing::Right, 90);
        let cell = crosshair_cell(&up);
        assert!((cell.x - up.center().x).abs() <= 1);
        assert!((cell.y - (up.center().y - 16)).abs() <= 1);
    }

    #[test]
    fn tracker_times_the_drawn_and_fired_weapon() {
        let mut tracker = UnitTracker::new();
        assert_eq!(tracker.since_drawn(100, 0.0), f32::MAX);
        assert_eq!(tracker.since_fired(1, 100, 0.0), None);
        tracker.mark_drawn(100);
        tracker.mark_fired(1, 130);
        assert_eq!(tracker.since_drawn(160, 0.0), 1.0);
        assert_eq!(tracker.since_fired(1, 160, 0.0), Some(0.5));
        assert_eq!(tracker.since_fired(0, 160, 0.0), None);
        assert_eq!(tracker.since_drawn(90, 0.0), 0.0);
        tracker.mark_drawn(200);
        assert_eq!(tracker.since_fired(1, 200, 0.0), None);
    }

    #[test]
    fn tracker_marks_hurt_for_six_ticks() {
        let mut tracker = UnitTracker::new();
        tracker.mark_hurt(1, 100);
        assert!(tracker.is_hurt(1, 100));
        assert!(tracker.is_hurt(1, 105));
        assert!(!tracker.is_hurt(1, 106));
        assert!(!tracker.is_hurt(0, 100));
        assert!(!tracker.is_hurt(7, 100));
    }

    #[test]
    fn tracker_detects_horizontal_movement() {
        let mut tracker = UnitTracker::new();
        let mut unit = Unit::new(0, 0, IVec2 { x: 10, y: 10 }, 100);
        tracker.observe(std::slice::from_ref(&unit), 0);
        assert!(!tracker.is_moving(0, 0));
        unit.pos = FxVec2::from_ints(11, 10);
        tracker.observe(std::slice::from_ref(&unit), 1);
        assert!(tracker.is_moving(0, 1));
        assert!(tracker.is_moving(0, 6));
        assert!(!tracker.is_moving(0, 7));
    }
}
