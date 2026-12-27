use crate::setup::Seat;
use sf_assets::Sfx;
use sf_game::{FlyoverKind, GameEvent, Phase, WeaponKind};

pub const LARGE_EXPLOSION_RADIUS: i32 = 14;
pub const WARNING_SECONDS: u32 = 5;
const TICKS_PER_SECOND: u32 = 60;

pub fn cue_for(event: &GameEvent) -> Option<Sfx> {
    match event {
        GameEvent::TurnStarted { .. } => Some(Sfx::TurnStart),
        GameEvent::WeaponFired { weapon, .. } => match weapon {
            WeaponKind::Airstrike
            | WeaponKind::AtomicBomb
            | WeaponKind::XRay
            | WeaponKind::Clone
            | WeaponKind::Bubble => None,
            WeaponKind::Rocket => Some(Sfx::RocketLaunch),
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
        GameEvent::RopeHooked { .. } => Some(Sfx::GrappleHook),
        GameEvent::RopeMissed { .. } => Some(Sfx::Shoot),
        GameEvent::Beam { .. } => Some(Sfx::XrayBeam),
        GameEvent::CloneSpawned { .. } => Some(Sfx::CloneStep),
        GameEvent::AtomicImpact { .. } => Some(Sfx::AtomicBlast),
        GameEvent::Fragmented { .. } => Some(Sfx::FragBurst),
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
        _ => None,
    }
}

pub fn cues_for_tick(events: &[GameEvent]) -> Vec<Sfx> {
    let mut cues: Vec<Sfx> = Vec::new();
    for cue in events.iter().filter_map(cue_for) {
        if cue != Sfx::TimeShift || !cues.contains(&cue) {
            cues.push(cue);
        }
    }
    cues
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
    use sf_game::{BotLevel, CrateKind, TimeStage};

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
    fn time_events_share_one_shift_per_tick() {
        let events = [
            GameEvent::TimeRewound {
                stage: TimeStage::Choice,
            },
            GameEvent::FutureShown { index: 1 },
        ];
        assert_eq!(cues_for_tick(&events), [Sfx::TimeShift]);
        assert_eq!(
            cue_for(&GameEvent::TimePillTaken { unit: 0 }),
            Some(Sfx::TimeShift)
        );
        assert_eq!(
            cue_for(&GameEvent::FutureChosen { index: 0 }),
            Some(Sfx::UiConfirm)
        );
        let hurt = GameEvent::UnitJumped { unit: 0 };
        assert_eq!(cues_for_tick(&[hurt.clone(), hurt]), [Sfx::Jump, Sfx::Jump]);
    }
}
