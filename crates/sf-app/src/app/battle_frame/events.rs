use super::*;
use crate::cloud::{BULLET_WAKE_RADIUS, Wake, bullet_wake};
use sf_game::Behavior;

pub(in crate::app) struct EventSinks<'a> {
    pub(in crate::app) particles: &'a mut Particles,
    pub(in crate::app) effects: &'a mut Effects,
    pub(in crate::app) ripples: &'a mut Ripples,
    pub(in crate::app) tracker: &'a mut UnitTracker,
    pub(in crate::app) power_marks: &'a mut PowerMarks,
    pub(in crate::app) season_banner: &'a mut Option<(Season, f32)>,
    pub(in crate::app) round_summary: &'a mut Option<(u32, Option<u8>)>,
    pub(in crate::app) match_winner: &'a mut Option<u8>,
    pub(in crate::app) blasts: &'a mut Vec<(f32, f32)>,
    pub(in crate::app) wakes: &'a mut Vec<Wake>,
    pub(in crate::app) audio: Option<&'a SoundBank>,
    pub(in crate::app) seats: &'a [Seat],
    pub(in crate::app) graphics: GraphicsSettings,
}

pub(in crate::app) struct EventMoment<'a> {
    pub(in crate::app) game: &'a Game,
    pub(in crate::app) events: &'a [GameEvent],
    pub(in crate::app) tick: u64,
    pub(in crate::app) round: u32,
    pub(in crate::app) shelled: bool,
    pub(in crate::app) round_ends_screen: bool,
}

pub(in crate::app) fn apply_event(
    sinks: &mut EventSinks<'_>,
    moment: &EventMoment<'_>,
    event: GameEvent,
) -> Option<ScreenEvent> {
    let graphics = sinks.graphics;
    let game = moment.game;
    let tick = moment.tick;
    let mut outcome = None;
    if let Some(at) = shell_blast(&event, moment.shelled) {
        sinks
            .particles
            .burst(at, SHELL_FIRE_RADIUS, &FLAME_COLORS, graphics.particles);
    }
    match event {
        GameEvent::Toppled { x, y, cells } => {
            let radius = cells.isqrt().clamp(4, 14) as i32;
            sinks
                .particles
                .burst((x, y), radius, &DUST_COLORS, graphics.particles);
        }
        GameEvent::VehicleDestroyed { .. } => sinks.effects.jolt(WRECK_SHAKE),
        GameEvent::VehicleDamaged { vehicle, amount } => {
            if let Some((x, y)) = damage_anchor(game, moment.events, vehicle) {
                sinks.effects.hurt_vehicle(vehicle, x, y, amount);
            }
        }
        GameEvent::VehicleFired { vehicle, .. } => {
            let fired = game.vehicles().iter().find(|v| v.id == vehicle);
            if fired.is_some_and(|v| v.kind == VehicleKind::Tank) {
                sinks.effects.recoil(vehicle);
            }
        }
        GameEvent::Beam { from, to, .. } => {
            sinks.wakes.push(Wake {
                from: (from.x as f32 + 0.5, from.y as f32 + 0.5),
                to: (to.x as f32 + 0.5, to.y as f32 + 0.5),
                radius: BULLET_WAKE_RADIUS,
            });
            sinks.effects.beam((from.x, from.y), (to.x, to.y));
        }
        GameEvent::AtomicImpact { .. } => sinks.effects.flash(),
        GameEvent::ShieldRaised { unit } => sinks.effects.raise_bubble(unit),
        GameEvent::ShieldHit { unit } => sinks.effects.strike_bubble(unit),
        GameEvent::ShieldFaded { unit } => {
            if let Some(faded) = game.units().get(usize::from(unit)) {
                let center = faded.center();
                sinks.effects.pop_bubble(unit, center.x, center.y);
            }
        }
        GameEvent::Teleported { unit } | GameEvent::Arrived { unit } => {
            if let Some(arrived) = game.units().get(usize::from(unit)) {
                let rect = arrived.rect();
                let x = (rect.min_x + rect.max_x) / 2;
                sinks
                    .effects
                    .teleport(Some(unit), x, rect.max_y, graphics.animations);
            }
        }
        GameEvent::CrateArrived { x, y, .. } => {
            sinks
                .effects
                .teleport(None, x, y + sf_game::CRATE_SIZE / 2, graphics.animations);
        }
        GameEvent::RopeHooked { .. } if graphics.animations => {
            sinks.effects.throw_rope();
        }
        GameEvent::Explosion { x, y, radius } => {
            sinks.blasts.push((x as f32, y as f32));
            sinks.effects.explode(x, y, radius);
            if let Some(row) = blast_surface(game.world(), x, y, radius) {
                sinks.ripples.splash(
                    x as f32,
                    row as f32,
                    RippleMode {
                        animated: graphics.animations,
                        level: graphics.particles,
                    },
                );
            }
            if graphics.particles != ParticleLevel::None {
                let palette = terrain_palette(game.world(), (x, y), radius);
                sinks
                    .particles
                    .burst((x, y), radius, &palette, graphics.particles);
            }
        }
        GameEvent::UnitDamaged { unit, amount, .. } => {
            sinks.tracker.mark_hurt(unit, tick);
            if let Some(hurt) = game.units().get(usize::from(unit)) {
                let (x, y) = announce_anchor(hurt.rect());
                sinks.effects.hurt(unit, x, y, amount);
            }
        }
        GameEvent::SeasonChanged { season } => {
            *sinks.season_banner = Some((season, BANNER_SECONDS));
        }
        GameEvent::WeaponSelected { .. } | GameEvent::TurnStarted { .. } => {
            sinks.tracker.mark_drawn(tick);
        }
        GameEvent::WeaponFired { unit, weapon } => {
            sinks.tracker.mark_fired(unit, tick);
            if weapon.behavior() == Behavior::Hitscan
                && let Some(shooter) = game.units().get(usize::from(unit))
            {
                sinks.wakes.push(bullet_wake(
                    game.world(),
                    shooter.center(),
                    shooter.facing,
                    shooter.aim_degrees,
                ));
            }
            if weapon.spec().aiming.charges()
                && let Some(shooter) = game.units().get(usize::from(unit))
            {
                sinks.power_marks.fired(shooter.player);
            }
        }
        GameEvent::CratePicked { unit, kind } => {
            if let Some(picker) = game.units().get(usize::from(unit)) {
                let (x, y) = announce_anchor(picker.rect());
                sinks.effects.announce(x, y, crate_message(kind));
            }
        }
        GameEvent::RoundOver { winner } => {
            *sinks.round_summary = Some((moment.round, winner));
            if moment.round_ends_screen {
                outcome = Some(ScreenEvent::RoundOver);
            }
        }
        GameEvent::MatchOver { winner } => {
            *sinks.match_winner = winner;
            if let Some(audio) = sinks.audio {
                audio.play(match_end_cue(winner, sinks.seats));
            }
            outcome = Some(ScreenEvent::MatchOver);
        }
        _ => {}
    }
    outcome
}
