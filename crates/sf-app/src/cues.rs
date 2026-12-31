use crate::setup::Seat;
use sf_assets::Sfx;
use sf_core::IVec2;
use sf_game::tuning::BURST_INTERVAL_TICKS;
use sf_game::{
    Building, BuildingKind, FlyoverKind, Game, GameEvent, Phase, Vehicle, VehicleKind,
    VehicleMotion, WeaponKind,
};

pub const LARGE_EXPLOSION_RADIUS: i32 = 14;
pub const WARNING_SECONDS: u32 = 5;
const TICKS_PER_SECOND: u32 = 60;
const ENGINE_TICKS: u64 = 12;
const ROLLING_TICKS: u64 = 6;
const ROTOR_TICKS: u64 = 15;
const SUBMARINE_ENGINE_TICKS: u64 = 20;
const BEEP_FROM_TICKS: u32 = 5 * TICKS_PER_SECOND;
const GUST_TICKS: u64 = 45;
const DIG_TICKS: u64 = 8;

pub fn cue_for(event: &GameEvent) -> Option<Sfx> {
    match event {
        GameEvent::TurnStarted { .. } => Some(Sfx::TurnStart),
        GameEvent::WeaponFired { weapon, .. } => match weapon {
            WeaponKind::Airstrike
            | WeaponKind::AtomicBomb
            | WeaponKind::XRay
            | WeaponKind::Clone
            | WeaponKind::Sheep
            | WeaponKind::Bubble => None,
            WeaponKind::Rocket | WeaponKind::HomingMissile => Some(Sfx::RocketLaunch),
            WeaponKind::Bat => Some(Sfx::BatSwing),
            WeaponKind::MachineGun => Some(Sfx::MachineGun),
            WeaponKind::GrenadeLauncher => Some(Sfx::GrenadeLauncher),
            WeaponKind::Napalm => Some(Sfx::Napalm),
            _ => Some(Sfx::Shoot),
        },
        GameEvent::FlyoverStarted { kind } => Some(match kind {
            FlyoverKind::Transport
            | FlyoverKind::Supply
            | FlyoverKind::Bomber { .. }
            | FlyoverKind::Hauler => Sfx::PlaneDrone,
            FlyoverKind::Strike { .. } => Sfx::JetPass,
        }),
        GameEvent::Explosion { radius, .. } => (*radius != WeaponKind::AtomicBomb.spec().radius)
            .then_some(if *radius < LARGE_EXPLOSION_RADIUS {
                Sfx::ExplosionSmall
            } else {
                Sfx::ExplosionLarge
            }),
        GameEvent::Drilled { .. } => Some(Sfx::Dig),
        GameEvent::BoreBit { .. } => Some(Sfx::Electric),
        GameEvent::BoringStarted { .. } => Some(Sfx::TankEngine),
        GameEvent::RopeHooked { .. } => Some(Sfx::GrappleHook),
        GameEvent::RopeMissed { .. } => Some(Sfx::Shoot),
        GameEvent::Beam { .. } => Some(Sfx::XrayBeam),
        GameEvent::CloneSpawned { .. } => Some(Sfx::CloneStep),
        GameEvent::SheepReleased { .. } => Some(Sfx::Sheep),
        GameEvent::AtomicImpact { .. } => Some(Sfx::AtomicBlast),
        GameEvent::Fragmented { .. } => Some(Sfx::FragBurst),
        GameEvent::Blessing { .. } => Some(Sfx::Blessing),
        GameEvent::GirderUnfolded { .. }
        | GameEvent::StairsUnfolded { .. }
        | GameEvent::BuildingPlaced { .. }
        | GameEvent::FortRaised { .. } => Some(Sfx::Girder),
        GameEvent::BuildingFired { .. } => Some(Sfx::TurretShot),
        GameEvent::HuntStarted { .. } => Some(Sfx::RocketLaunch),
        GameEvent::BuildingHit { .. } => Some(Sfx::GrenadeBounce),
        GameEvent::Intercepted { .. } => Some(Sfx::ExplosionSmall),
        GameEvent::Electrified { .. } => Some(Sfx::Electric),
        GameEvent::BuildingDamaged { .. } => Some(Sfx::GrenadeBounce),
        GameEvent::BuildingDestroyed { .. } => Some(Sfx::Wreck),
        GameEvent::BuildingExpired { .. } => Some(Sfx::Land),
        GameEvent::UnitDamaged { .. } => Some(Sfx::Hurt),
        GameEvent::UnitDied { .. } => Some(Sfx::Death),
        GameEvent::UnitJumped { .. } => Some(Sfx::Jump),
        GameEvent::UnitLanded { .. } => Some(Sfx::Land),
        GameEvent::Payload { weapon, .. } => {
            (*weapon == WeaponKind::WaterBomb).then_some(Sfx::Splash)
        }
        GameEvent::Teleported { .. }
        | GameEvent::Arrived { .. }
        | GameEvent::CrateArrived { .. } => Some(Sfx::Teleport),
        GameEvent::MinePlaced { .. } => Some(Sfx::MinePlace),
        GameEvent::MineTriggered { .. } => Some(Sfx::MineBeep),
        GameEvent::CrateDropped { .. } => Some(Sfx::CrateDrop),
        GameEvent::CratePicked { .. } => Some(Sfx::Pickup),
        GameEvent::ShieldRaised { .. } => Some(Sfx::Bubble),
        GameEvent::ShieldHit { .. } => Some(Sfx::BubbleHit),
        GameEvent::TimePillTaken { .. }
        | GameEvent::TimeRewound { .. }
        | GameEvent::FutureShown { .. } => Some(Sfx::TimeShift),
        GameEvent::FutureChosen { .. } => Some(Sfx::UiConfirm),
        GameEvent::VehicleDropped { .. } => Some(Sfx::CrateDrop),
        GameEvent::VehicleEntered { .. } => Some(Sfx::Pickup),
        GameEvent::VehicleLeft { .. } | GameEvent::UnitCrushed { .. } => Some(Sfx::Land),
        GameEvent::UnitEjected { .. } => Some(Sfx::Jump),
        GameEvent::HatchBlocked { .. } => Some(Sfx::UiBack),
        GameEvent::VehicleDamaged { .. } => Some(Sfx::GrenadeBounce),
        GameEvent::VehicleDestroyed { .. } => Some(Sfx::Wreck),
        GameEvent::SelfDestructArmed { .. } => Some(Sfx::Beep),
        GameEvent::Toppled { .. } => Some(Sfx::TreeFall),
        _ => None,
    }
}

fn shot_cue(vehicles: &[Vehicle], id: u8) -> Option<Sfx> {
    let vehicle = vehicles.iter().find(|vehicle| vehicle.id == id)?;
    match vehicle.kind {
        VehicleKind::Tank => Some(Sfx::Cannon),
        VehicleKind::Helicopter => Some(Sfx::MachineGun),
        VehicleKind::Borer => None,
        VehicleKind::Submarine => Some(Sfx::RocketLaunch),
    }
}

fn flight_cue(vehicles: &[Vehicle], id: u8) -> Sfx {
    let submerged = vehicles
        .iter()
        .any(|vehicle| vehicle.id == id && vehicle.kind == VehicleKind::Submarine);
    if submerged {
        Sfx::SubmarineEngine
    } else {
        Sfx::Rotor
    }
}

fn lock_cue(buildings: &[Building], id: u8) -> Option<Sfx> {
    let building = buildings.iter().find(|building| building.id == id)?;
    match building.kind {
        BuildingKind::Turret => Some(Sfx::TurretLock),
        BuildingKind::Tesla => Some(Sfx::TeslaCharge),
        BuildingKind::Interceptor | BuildingKind::Fan => None,
    }
}

pub fn cues_for_tick(
    events: &[GameEvent],
    vehicles: &[Vehicle],
    buildings: &[Building],
) -> Vec<Sfx> {
    let mut cues: Vec<Sfx> = Vec::new();
    let voiced = events.iter().filter_map(|event| match *event {
        GameEvent::VehicleFired { vehicle, .. } => shot_cue(vehicles, vehicle),
        GameEvent::FlightStarted { vehicle, .. } | GameEvent::FlightEnded { vehicle } => {
            Some(flight_cue(vehicles, vehicle))
        }
        GameEvent::BuildingAimed { id, .. } => lock_cue(buildings, id),
        _ => cue_for(event),
    });
    for cue in voiced {
        if cue != Sfx::TimeShift || !cues.contains(&cue) {
            cues.push(cue);
        }
    }
    cues
}

#[derive(Default)]
pub struct VehicleHum {
    spots: Vec<(u8, IVec2)>,
    rolling_until: u64,
    engine_at: u64,
    rotor_at: u64,
    sonar_at: u64,
    gust_at: u64,
}

fn beat(next: &mut u64, tick: u64, period: u64) -> bool {
    let due = tick >= *next || *next > tick + period;
    if due {
        *next = tick + period;
    }
    due
}

impl VehicleHum {
    pub fn observe(&mut self, game: &Game) -> Vec<Sfx> {
        let tick = game.tick();
        let mut airborne = false;
        let mut diving = false;
        let mut counting = false;
        let mut spots = Vec::new();
        for vehicle in game.vehicles() {
            let at = vehicle.pos.floor();
            let moved = self
                .spots
                .iter()
                .any(|&(id, before)| id == vehicle.id && before.x != at.x);
            if moved
                && matches!(vehicle.kind, VehicleKind::Tank | VehicleKind::Borer)
                && !vehicle.boring()
            {
                self.rolling_until = tick + ROLLING_TICKS;
            }
            let aloft = matches!(
                vehicle.motion,
                VehicleMotion::Flying | VehicleMotion::Landing
            );
            let diver = vehicle.kind == VehicleKind::Submarine;
            airborne |= aloft && !diver;
            diving |= aloft && diver;
            let fuse = vehicle.clock;
            counting |= diver
                && (1..=BEEP_FROM_TICKS).contains(&fuse)
                && fuse.is_multiple_of(TICKS_PER_SECOND);
            spots.push((vehicle.id, at));
        }
        self.spots = spots;
        let rolling = tick < self.rolling_until && self.rolling_until <= tick + ROLLING_TICKS;
        let mut cues = Vec::new();
        if rolling && beat(&mut self.engine_at, tick, ENGINE_TICKS) {
            cues.push(Sfx::TankEngine);
        }
        if airborne && beat(&mut self.rotor_at, tick, ROTOR_TICKS) {
            cues.push(Sfx::Rotor);
        }
        if diving && beat(&mut self.sonar_at, tick, SUBMARINE_ENGINE_TICKS) {
            cues.push(Sfx::SubmarineEngine);
        }
        if counting {
            cues.push(Sfx::Beep);
        }
        let blowing = game
            .buildings()
            .iter()
            .any(|building| building.kind == BuildingKind::Fan);
        if blowing && beat(&mut self.gust_at, tick, GUST_TICKS) {
            cues.push(Sfx::Gust);
        }
        cues
    }
}

#[derive(Default)]
pub struct GunRattle {
    next: u64,
    dig_at: u64,
}

impl GunRattle {
    pub fn spaced(&mut self, mut cues: Vec<Sfx>, tick: u64) -> Vec<Sfx> {
        let period = u64::from(BURST_INTERVAL_TICKS);
        cues.retain(|&cue| match cue {
            Sfx::MachineGun => beat(&mut self.next, tick, period),
            Sfx::Dig => beat(&mut self.dig_at, tick, DIG_TICKS),
            _ => true,
        });
        cues
    }
}

pub fn timer_cue(phase: Phase, ticks_left: u32) -> Option<Sfx> {
    let on_second = ticks_left > 0 && ticks_left.is_multiple_of(TICKS_PER_SECOND);
    let warning = ticks_left / TICKS_PER_SECOND < WARNING_SECONDS;
    (phase == Phase::Action && on_second && warning).then_some(Sfx::TimerTick)
}

pub fn match_end_cue(winner: Option<u8>, seats: &[Seat]) -> Sfx {
    let human_won = winner
        .and_then(|player| seats.get(usize::from(player)))
        .is_some_and(|seat| matches!(seat, Seat::Human));
    if human_won { Sfx::Victory } else { Sfx::Defeat }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_game::{game_in_action, park_beside_active, press};
    use sf_game::{BotLevel, CrateKind, TimeStage};
    use sf_game::{Buttons, TickInput};

    #[test]
    fn the_drill_grinds_at_a_steady_pace() {
        let bit = GameEvent::Drilled {
            unit: 0,
            x: 0,
            y: 0,
            dx: 0,
            dy: 1,
        };
        let mut rattle = GunRattle::default();
        let heard = (0..24)
            .step_by(4)
            .filter(|&tick| {
                !rattle
                    .spaced(cues_for_tick(std::slice::from_ref(&bit), &[], &[]), tick)
                    .is_empty()
            })
            .collect::<Vec<_>>();
        assert_eq!(heard, [0, 8, 16]);
        assert_eq!(cues_for_tick(&[], &[], &[]), []);
    }

    #[test]
    fn turn_start_plays_the_jingle() {
        let event = GameEvent::TurnStarted {
            player: 0,
            unit: 0,
            wind: 0,
        };
        assert_eq!(cue_for(&event), Some(Sfx::TurnStart));
    }

    #[test]
    fn firing_picks_launch_or_shot() {
        let fired = |weapon| GameEvent::WeaponFired { unit: 0, weapon };
        assert_eq!(cue_for(&fired(WeaponKind::Rocket)), Some(Sfx::RocketLaunch));
        assert_eq!(cue_for(&fired(WeaponKind::Rifle)), Some(Sfx::Shoot));
        assert_eq!(cue_for(&fired(WeaponKind::Grenade)), Some(Sfx::Shoot));
        assert_eq!(cue_for(&fired(WeaponKind::Bat)), Some(Sfx::BatSwing));
        assert_eq!(
            cue_for(&fired(WeaponKind::MachineGun)),
            Some(Sfx::MachineGun)
        );
        assert_eq!(cue_for(&fired(WeaponKind::Girder)), Some(Sfx::Shoot));
        assert_eq!(
            cue_for(&GameEvent::GirderUnfolded { x: 0, y: 0 }),
            Some(Sfx::Girder)
        );
        assert_eq!(cue_for(&fired(WeaponKind::Napalm)), Some(Sfx::Napalm));
        assert_eq!(
            cue_for(&GameEvent::Blessing { x: 0, y: 0 }),
            Some(Sfx::Blessing)
        );
    }

    #[test]
    fn the_bubble_rings_when_it_forms_and_when_it_holds() {
        let fired = GameEvent::WeaponFired {
            unit: 0,
            weapon: WeaponKind::Bubble,
        };
        assert_eq!(cue_for(&fired), None);
        assert_eq!(
            cue_for(&GameEvent::ShieldRaised { unit: 0 }),
            Some(Sfx::Bubble)
        );
        assert_eq!(
            cue_for(&GameEvent::ShieldHit { unit: 0 }),
            Some(Sfx::BubbleHit)
        );
    }

    #[test]
    fn explosion_size_picks_the_sample() {
        let explosion = |radius| GameEvent::Explosion { x: 0, y: 0, radius };
        assert_eq!(cue_for(&explosion(13)), Some(Sfx::ExplosionSmall));
        assert_eq!(cue_for(&explosion(14)), Some(Sfx::ExplosionLarge));
    }

    #[test]
    fn unit_events_have_their_sounds() {
        assert_eq!(
            cue_for(&GameEvent::UnitDamaged {
                unit: 0,
                amount: 5,
                by: None
            }),
            Some(Sfx::Hurt)
        );
        assert_eq!(
            cue_for(&GameEvent::UnitDied { unit: 0, by: None }),
            Some(Sfx::Death)
        );
        assert_eq!(cue_for(&GameEvent::UnitJumped { unit: 0 }), Some(Sfx::Jump));
        assert_eq!(cue_for(&GameEvent::UnitLanded { unit: 0 }), Some(Sfx::Land));
        assert_eq!(
            cue_for(&GameEvent::Teleported { unit: 0 }),
            Some(Sfx::Teleport)
        );
        assert_eq!(
            cue_for(&GameEvent::Arrived { unit: 0 }),
            Some(Sfx::Teleport)
        );
        assert_eq!(
            cue_for(&GameEvent::CrateArrived {
                x: 0,
                y: 0,
                kind: CrateKind::Health
            }),
            Some(Sfx::Teleport)
        );
    }

    #[test]
    fn only_water_payloads_splash() {
        let payload = |weapon| GameEvent::Payload { x: 0, y: 0, weapon };
        assert_eq!(cue_for(&payload(WeaponKind::WaterBomb)), Some(Sfx::Splash));
        assert_eq!(cue_for(&payload(WeaponKind::SandBomb)), None);
    }

    #[test]
    fn mines_and_crates_have_their_sounds() {
        assert_eq!(
            cue_for(&GameEvent::MinePlaced { x: 0, y: 0 }),
            Some(Sfx::MinePlace)
        );
        assert_eq!(
            cue_for(&GameEvent::MineTriggered { x: 0, y: 0 }),
            Some(Sfx::MineBeep)
        );
        assert_eq!(
            cue_for(&GameEvent::CrateDropped {
                x: 0,
                kind: CrateKind::Health
            }),
            Some(Sfx::CrateDrop)
        );
        assert_eq!(
            cue_for(&GameEvent::CratePicked {
                unit: 0,
                kind: CrateKind::Health
            }),
            Some(Sfx::Pickup)
        );
    }

    #[test]
    fn planes_have_their_own_sounds() {
        let started = |kind| GameEvent::FlyoverStarted { kind };
        assert_eq!(
            cue_for(&started(FlyoverKind::Transport)),
            Some(Sfx::PlaneDrone)
        );
        assert_eq!(
            cue_for(&started(FlyoverKind::Supply)),
            Some(Sfx::PlaneDrone)
        );
        assert_eq!(
            cue_for(&started(FlyoverKind::Strike { owner: 0 })),
            Some(Sfx::JetPass)
        );
        assert_eq!(
            cue_for(&started(FlyoverKind::Bomber { owner: 0 })),
            Some(Sfx::PlaneDrone)
        );
        assert_eq!(
            cue_for(&GameEvent::WeaponFired {
                unit: 0,
                weapon: WeaponKind::AtomicBomb
            }),
            None
        );
        assert_eq!(
            cue_for(&GameEvent::WeaponFired {
                unit: 0,
                weapon: WeaponKind::Airstrike
            }),
            None
        );
    }

    #[test]
    fn other_events_are_silent() {
        assert_eq!(cue_for(&GameEvent::PhaseChanged(Phase::Action)), None);
        assert_eq!(cue_for(&GameEvent::ProjectileLost), None);
    }

    #[test]
    fn a_gun_is_heard_at_most_once_every_four_ticks() {
        let mut rattle = GunRattle::default();
        let shot = || vec![Sfx::MachineGun, Sfx::ExplosionSmall];
        let heard: Vec<u64> = (100..112)
            .filter(|&tick| rattle.spaced(shot(), tick).contains(&Sfx::MachineGun))
            .collect();
        assert_eq!(heard, [100, 104, 108]);
        assert_eq!(rattle.spaced(shot(), 109), [Sfx::ExplosionSmall]);
        assert_eq!(rattle.spaced(shot(), 20), shot());
    }

    #[test]
    fn timer_ticks_each_second_under_five() {
        assert_eq!(timer_cue(Phase::Action, 240), Some(Sfx::TimerTick));
        assert_eq!(timer_cue(Phase::Action, 60), Some(Sfx::TimerTick));
        assert_eq!(timer_cue(Phase::Action, 300), None);
        assert_eq!(timer_cue(Phase::Action, 241), None);
        assert_eq!(timer_cue(Phase::Action, 0), None);
        assert_eq!(timer_cue(Phase::Resolve, 120), None);
    }

    #[test]
    fn match_end_depends_on_a_human_winner() {
        let seats = [Seat::Human, Seat::Bot(BotLevel::Moyen)];
        assert_eq!(match_end_cue(Some(0), &seats), Sfx::Victory);
        assert_eq!(match_end_cue(Some(1), &seats), Sfx::Defeat);
        assert_eq!(match_end_cue(None, &seats), Sfx::Defeat);
    }

    #[test]
    fn every_new_weapon_has_its_sound() {
        let at = sf_core::IVec2 { x: 0, y: 0 };
        let fired = |weapon| GameEvent::WeaponFired { unit: 0, weapon };
        let cases = [
            (
                GameEvent::RopeHooked { unit: 0, at },
                Some(Sfx::GrappleHook),
            ),
            (
                GameEvent::Beam {
                    unit: 0,
                    from: at,
                    to: at,
                },
                Some(Sfx::XrayBeam),
            ),
            (GameEvent::RopeMissed { unit: 0 }, Some(Sfx::Shoot)),
            (fired(WeaponKind::XRay), None),
            (GameEvent::CloneSpawned { unit: 0 }, Some(Sfx::CloneStep)),
            (fired(WeaponKind::Clone), None),
            (GameEvent::SheepReleased { unit: 0 }, Some(Sfx::Sheep)),
            (fired(WeaponKind::Sheep), None),
            (fired(WeaponKind::HomingMissile), Some(Sfx::RocketLaunch)),
            (
                GameEvent::AtomicImpact { x: 0, y: 0 },
                Some(Sfx::AtomicBlast),
            ),
            (
                GameEvent::Explosion {
                    x: 0,
                    y: 0,
                    radius: 48,
                },
                None,
            ),
            (GameEvent::Fragmented { x: 0, y: 0 }, Some(Sfx::FragBurst)),
        ];
        for (event, expected) in cases {
            assert_eq!(cue_for(&event), expected, "{event:?}");
        }
    }

    #[test]
    fn every_building_attack_has_its_sound() {
        let at = sf_core::IVec2 { x: 0, y: 0 };
        let building = |id, kind| Building {
            id,
            kind,
            owner: 0,
            pos: at,
            facing: sf_game::Facing::Right,
            hp: 50,
            charges: 0,
            turns_left: 0,
            clock: 0,
            alert: 0,
            grounded: true,
            struck: Vec::new(),
            aim: None,
            charge: 0,
            shots: Vec::new(),
        };
        let buildings = [
            building(0, BuildingKind::Turret),
            building(1, BuildingKind::Tesla),
        ];
        let cue = |event: GameEvent| cues_for_tick(&[event], &[], &buildings);
        assert_eq!(
            cue(GameEvent::BuildingAimed { id: 0, at }),
            [Sfx::TurretLock]
        );
        assert_eq!(
            cue(GameEvent::BuildingAimed { id: 1, at }),
            [Sfx::TeslaCharge]
        );
        assert_eq!(
            cue(GameEvent::BuildingFired {
                id: 0,
                from: at,
                to: at
            }),
            [Sfx::TurretShot]
        );
        assert_eq!(
            cue(GameEvent::BuildingHit { id: 0, at }),
            [Sfx::GrenadeBounce]
        );
        assert_eq!(
            cue(GameEvent::HuntStarted { building: 0, at }),
            [Sfx::RocketLaunch]
        );
    }

    #[test]
    fn time_events_share_one_shift_per_tick() {
        let events = [
            GameEvent::TimeRewound {
                stage: TimeStage::Choice,
            },
            GameEvent::FutureShown { index: 1 },
        ];
        assert_eq!(cues_for_tick(&events, &[], &[]), [Sfx::TimeShift]);
        assert_eq!(
            cue_for(&GameEvent::TimePillTaken { unit: 0 }),
            Some(Sfx::TimeShift)
        );
        assert_eq!(
            cue_for(&GameEvent::FutureChosen { index: 0 }),
            Some(Sfx::UiConfirm)
        );
        let hurt = GameEvent::UnitJumped { unit: 0 };
        assert_eq!(
            cues_for_tick(&[hurt.clone(), hurt], &[], &[]),
            [Sfx::Jump, Sfx::Jump]
        );
    }

    #[test]
    fn every_vehicle_event_has_its_cue() {
        let mut game = game_in_action();
        game.spawn_vehicle(VehicleKind::Tank, sf_core::IVec2 { x: 10, y: 10 });
        game.spawn_vehicle(VehicleKind::Helicopter, sf_core::IVec2 { x: 60, y: 10 });
        let cue = |event: GameEvent| cues_for_tick(&[event], game.vehicles(), &[]);
        let (vehicle, unit) = (0, 0);
        let cases = [
            (
                GameEvent::VehicleDropped {
                    x: 0,
                    kind: VehicleKind::Tank,
                },
                Sfx::CrateDrop,
            ),
            (GameEvent::VehicleEntered { vehicle, unit }, Sfx::Pickup),
            (GameEvent::VehicleLeft { vehicle, unit }, Sfx::Land),
            (GameEvent::UnitEjected { vehicle, unit }, Sfx::Jump),
            (GameEvent::VehicleFired { vehicle: 0, unit }, Sfx::Cannon),
            (
                GameEvent::VehicleFired { vehicle: 1, unit },
                Sfx::MachineGun,
            ),
            (
                GameEvent::VehicleDamaged { vehicle, amount: 5 },
                Sfx::GrenadeBounce,
            ),
            (
                GameEvent::VehicleDestroyed {
                    vehicle,
                    x: 0,
                    y: 0,
                },
                Sfx::Wreck,
            ),
            (GameEvent::FlightStarted { vehicle, unit }, Sfx::Rotor),
            (GameEvent::FlightEnded { vehicle }, Sfx::Rotor),
            (GameEvent::UnitCrushed { vehicle, unit }, Sfx::Land),
            (
                GameEvent::Toppled {
                    x: 0,
                    y: 0,
                    cells: 12,
                },
                Sfx::TreeFall,
            ),
        ];
        for (event, expected) in cases {
            assert_eq!(cue(event.clone()), [expected], "{event:?}");
        }
    }

    #[test]
    fn the_engine_hums_only_while_the_tank_rolls() {
        let mut game = game_in_action();
        park_beside_active(&mut game, VehicleKind::Tank);
        press(&mut game, Buttons::BACKFLIP);
        let mut hum = VehicleHum::default();
        let mut heard = |game: &mut Game, buttons| {
            (0..90)
                .flat_map(|_| {
                    game.step(&TickInput {
                        buttons,
                        commands: Vec::new(),
                    });
                    hum.observe(game)
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(heard(&mut game, Buttons::empty()), []);
        let away = if game.vehicles()[0].center().x > game.world().width() / 2 {
            Buttons::LEFT
        } else {
            Buttons::RIGHT
        };
        let rolling = heard(&mut game, away);
        assert!((3..=10).contains(&rolling.len()), "{rolling:?}");
        assert!(rolling.iter().all(|&sfx| sfx == Sfx::TankEngine));
        heard(&mut game, Buttons::empty());
        assert_eq!(heard(&mut game, Buttons::empty()), []);
    }

    #[test]
    fn the_rotor_loops_while_the_helicopter_flies() {
        let mut game = game_in_action();
        park_beside_active(&mut game, VehicleKind::Helicopter);
        press(&mut game, Buttons::BACKFLIP);
        let mut hum = VehicleHum::default();
        let heard: Vec<Sfx> = (0..90)
            .flat_map(|_| {
                game.step(&TickInput::default());
                hum.observe(&game)
            })
            .collect();
        assert_eq!(heard.len(), 6);
        assert!(heard.iter().all(|&sfx| sfx == Sfx::Rotor));
    }
}
