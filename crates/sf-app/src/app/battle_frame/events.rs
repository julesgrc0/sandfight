use super::*;
use crate::building_fx::{
    launch_puff, muzzle_point, surface_strike, tesla_ball, tesla_zone, water_striker,
};
use crate::cloud::{BULLET_WAKE_RADIUS, Wake};
use crate::effects::DischargeEnd;
use crate::interp::Motion;
use crate::shot_fx::{Muzzle, ShotFx, muzzle_toward, unit_muzzle, vehicle_muzzle};
use crate::vehicle_view::{resting_target, shown_muzzle};
use sf_assets::Team;
use sf_core::IVec2;
use sf_game::tuning::SUBMARINE_WATERLINE;
use sf_game::tuning::{FORT_LIFT, FORT_WIDTH, GIRDER_LENGTH};
use sf_game::{Building, Load, WeaponKind};
use sf_lang::tr;

const GIRDER_SPARKS_PER_END: u32 = 5;
const DRILL_PALETTE_RADIUS: i32 = 4;
const BORE_SPARKS: u32 = 12;
const BORE_HEAD_SPREAD: f32 = 4.0;
const BORE_DUST_BACK: i32 = 24;
const BORE_DUST_RADIUS: i32 = 2;
const BUILDING_DUST_RADIUS: i32 = 4;
const INTERCEPT_BURST_RADIUS: i32 = 6;
const INTERCEPT_LABEL_LIFT: i32 = 6;
const LOCK_SPARKS: u32 = 3;
const HIT_SPARKS: u32 = 10;
const HIT_RING_RADIUS: i32 = 3;
const DISCHARGE_SPARKS: u32 = 12;
const WATER_SPARK_POINTS: usize = 6;
const WATER_SPARKS: u32 = 3;
const WATER_DEPTH_SEEN: i32 = 6;
const FORT_DUST_REACH: i32 = FORT_WIDTH / 2;
const HEAVY_BULLET_STRENGTH: f32 = 1.0;
const LIGHT_BULLET_STRENGTH: f32 = 0.4;
const GIRDER_STRAIGHT_REACH: i32 = GIRDER_LENGTH / 2;
const GIRDER_SLANTED_REACH: i32 = GIRDER_LENGTH * 5 / 14;

fn building_of(game: &Game, id: u8) -> Option<&Building> {
    game.buildings().iter().find(|building| building.id == id)
}

fn building_anchor(game: &Game, events: &[GameEvent], id: u8) -> Option<(i32, i32)> {
    building_of(game, id)
        .map(|building| announce_anchor(building.rect()))
        .or_else(|| {
            events.iter().find_map(|event| match *event {
                GameEvent::BuildingDestroyed { x, y, .. } => Some((x, y)),
                _ => None,
            })
        })
}

fn cell_center(cell: IVec2) -> (f32, f32) {
    (cell.x as f32 + 0.5, cell.y as f32 + 0.5)
}

fn water_depth(world: &World, top: IVec2) -> i32 {
    (0..WATER_DEPTH_SEEN)
        .take_while(|&down| {
            world.in_bounds(top.x, top.y + down)
                && world.material(top.x, top.y + down) == Material::Water
        })
        .count() as i32
}

fn mostly_rock(world: &World, (x, y): (i32, i32), radius: i32) -> bool {
    let around = IRect::new(x - radius, y - radius, x + radius, y + radius);
    let solid = world.count_in_rect(around, |material| {
        !matches!(material, Material::Empty | Material::Body)
    });
    let hard = world.count_in_rect(around, |material| {
        matches!(material, Material::Rock | Material::Obsidian)
    });
    hard * 2 > solid
}

fn muzzle_aim(from: IVec2, to: IVec2) -> (f32, f32) {
    let (x, y) = ((to.x - from.x) as f32, (to.y - from.y) as f32);
    let length = x.hypot(y).max(1.0);
    (x / length, y / length)
}

fn bullet_wake(from: IVec2, to: IVec2) -> Wake {
    Wake {
        from: cell_center(from),
        to: cell_center(to),
        radius: BULLET_WAKE_RADIUS,
    }
}

fn air_strength(weapon: WeaponKind) -> f32 {
    if weapon == WeaponKind::MachineGun {
        LIGHT_BULLET_STRENGTH
    } else {
        HEAVY_BULLET_STRENGTH
    }
}

fn girder_ends(game: &Game, center: IVec2) -> Option<[(i32, i32); 2]> {
    let lean = game.projectiles().iter().find_map(|shot| match shot.load {
        Load::Girder(lean) if shot.homing == Some(center) => Some(lean),
        _ => None,
    })?;
    let (along_x, along_y) = lean.axis();
    let reach = if along_x != 0 && along_y != 0 {
        GIRDER_SLANTED_REACH
    } else {
        GIRDER_STRAIGHT_REACH
    };
    let (dx, dy) = (along_x * reach, along_y * reach);
    Some([
        (center.x - dx, center.y - dy),
        (center.x + dx, center.y + dy),
    ])
}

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
    pub(in crate::app) motion: &'a Motion,
    pub(in crate::app) teams: &'a [Team],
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
    let stage = event_fx::Stage {
        game,
        motion: moment.motion,
        teams: moment.teams,
        graphics,
    };
    event_fx::show(sinks.particles, sinks.effects, &stage, &event);
    match event {
        GameEvent::BoreBit { x, y, .. } => {
            sinks
                .particles
                .sparks((x, y), BORE_SPARKS, graphics.particles);
        }
        GameEvent::Drilled { unit, x, y, dx, dy } if graphics.particles != ParticleLevel::None => {
            let away = (-f32::from(dx), -f32::from(dy));
            let length = away.0.hypot(away.1).max(1.0);
            let face = Muzzle {
                at: cell_center(IVec2 { x, y }),
                aim: (away.0 / length, away.1 / length),
            };
            let palette = terrain_palette(game.world(), (x, y), DRILL_PALETTE_RADIUS);
            let rocky = mostly_rock(game.world(), (x, y), DRILL_PALETTE_RADIUS);
            sinks
                .particles
                .drill(&face, &palette, rocky, graphics.particles);
            if game
                .vehicle_of(unit)
                .is_some_and(|vehicle| vehicle.kind == VehicleKind::Borer)
            {
                let wide = Muzzle {
                    at: (
                        face.at.0 - f32::from(dy) * BORE_HEAD_SPREAD,
                        face.at.1 + f32::from(dx) * BORE_HEAD_SPREAD,
                    ),
                    aim: face.aim,
                };
                sinks
                    .particles
                    .drill(&wide, &palette, rocky, graphics.particles);
                let behind = (
                    x - i32::from(dx) * BORE_DUST_BACK,
                    y - i32::from(dy) * BORE_DUST_BACK,
                );
                sinks
                    .particles
                    .burst(behind, BORE_DUST_RADIUS, &DUST_COLORS, graphics.particles);
            }
        }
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
            if let Some(fired) = fired {
                let (muzzle, fx) = match fired.kind {
                    VehicleKind::Tank => {
                        sinks.effects.recoil(vehicle);
                        let rest = sinks
                            .effects
                            .rest_of(vehicle)
                            .unwrap_or_else(|| resting_target(game.world(), fired));
                        let recoil = sinks.effects.recoil_of(vehicle);
                        (shown_muzzle(fired, rest, recoil), ShotFx::Launcher)
                    }
                    VehicleKind::Helicopter | VehicleKind::Borer => {
                        (vehicle_muzzle(fired), ShotFx::Gunshot)
                    }
                    VehicleKind::Submarine => {
                        let hull = fired.rect();
                        let kiosk = (fired.center().x as f32, hull.min_y as f32);
                        sinks.ripples.splash(
                            kiosk.0,
                            (hull.max_y + 1 - SUBMARINE_WATERLINE) as f32,
                            RippleMode {
                                animated: graphics.animations,
                                level: graphics.particles,
                            },
                        );
                        let muzzle = Muzzle {
                            at: kiosk,
                            aim: (0.0, -1.0),
                        };
                        (muzzle, ShotFx::Spray)
                    }
                };
                sinks.particles.shoot(&muzzle, fx, graphics.particles);
            }
        }
        GameEvent::Beam { from, to, .. } => {
            sinks.wakes.push(bullet_wake(from, to));
            sinks.effects.beam((from.x, from.y), (to.x, to.y));
        }
        GameEvent::ShotTraced { from, to, weapon } => {
            sinks.wakes.push(bullet_wake(from, to));
            if graphics.animations {
                let end = cell_center(to);
                let muzzle = muzzle_toward(cell_center(from), end);
                sinks.effects.air_trail(muzzle, end, air_strength(weapon));
            }
        }
        GameEvent::BuildingAimed { id, .. } => {
            if let Some(building) = building_of(game, id) {
                let top = building.center().x;
                sinks
                    .particles
                    .sparks((top, building.pos.y), LOCK_SPARKS, graphics.particles);
            }
        }
        GameEvent::BuildingFired { id, from, to } => {
            let end = cell_center(to);
            let at = building_of(game, id)
                .map_or_else(|| cell_center(from), |turret| muzzle_point(turret, end));
            let muzzle = Muzzle {
                at,
                aim: muzzle_aim(from, to),
            };
            sinks
                .particles
                .shoot(&muzzle, ShotFx::Gunshot, graphics.particles);
        }
        GameEvent::BuildingHit { at, .. } => {
            sinks.effects.explode(at.x, at.y, HIT_RING_RADIUS);
            sinks
                .particles
                .sparks((at.x, at.y), HIT_SPARKS, graphics.particles);
        }
        GameEvent::HuntStarted { building, .. } => {
            if let Some(tower) = building_of(game, building) {
                launch_puff(sinks.particles, tower, graphics.particles);
            }
        }
        GameEvent::Electrified {
            building,
            unit,
            through_water,
        } => {
            let tower = building_of(game, building).filter(|_| !through_water);
            let victim = game.units().iter().find(|victim| victim.id == unit);
            if let Some((tower, victim)) = tower.zip(victim) {
                let center = victim.center();
                sinks.effects.discharge(
                    tesla_ball(tower),
                    tesla_zone(tower),
                    DischargeEnd::Unit(unit),
                );
                sinks
                    .particles
                    .sparks((center.x, center.y), DISCHARGE_SPARKS, graphics.particles);
            }
        }
        GameEvent::BuildingDamaged { id, amount } => {
            if let Some((x, y)) = building_anchor(game, moment.events, id) {
                sinks.effects.hurt_building(id, x, y, amount);
            }
        }
        GameEvent::BuildingPlaced { x, y, .. } | GameEvent::BuildingExpired { x, y, .. } => {
            sinks.particles.burst(
                (x, y),
                BUILDING_DUST_RADIUS,
                &DUST_COLORS,
                graphics.particles,
            );
        }
        GameEvent::StairsUnfolded { x, y } => {
            sinks.particles.burst(
                (x, y),
                BUILDING_DUST_RADIUS,
                &DUST_COLORS,
                graphics.particles,
            );
        }
        GameEvent::FortRaised { unit } => {
            if let Some(builder) = game.units().get(usize::from(unit)) {
                let rect = builder.rect();
                let x = builder.center().x;
                for side in [-FORT_DUST_REACH, FORT_DUST_REACH] {
                    sinks.particles.burst(
                        (x + side, rect.max_y + FORT_LIFT),
                        BUILDING_DUST_RADIUS,
                        &DUST_COLORS,
                        graphics.particles,
                    );
                }
            }
        }
        GameEvent::Intercepted { x, y, .. } => {
            sinks.effects.explode(x, y, INTERCEPT_BURST_RADIUS);
            sinks.particles.burst(
                (x, y),
                INTERCEPT_BURST_RADIUS,
                &FLAME_COLORS,
                graphics.particles,
            );
            sinks
                .effects
                .announce(x, y - INTERCEPT_LABEL_LIFT, tr("Intercepté").to_string());
        }
        GameEvent::WaterCharged { cells } => {
            let tower = water_striker(moment.events, &cells).and_then(|id| building_of(game, id));
            if let Some(tower) = tower {
                let (ball, zone) = (tesla_ball(tower), tesla_zone(tower));
                if let Some(at) = surface_strike(&cells, ball, zone) {
                    sinks.effects.discharge(ball, zone, DischargeEnd::Water(at));
                }
            }
            sinks
                .effects
                .charge_water(&cells, tower.map(tesla_ball), |cell| {
                    water_depth(game.world(), cell)
                });
            if graphics.animations {
                let every = cells.len().div_ceil(WATER_SPARK_POINTS).max(1);
                for cell in cells.iter().step_by(every) {
                    sinks
                        .particles
                        .sparks((cell.x, cell.y), WATER_SPARKS, graphics.particles);
                }
            }
        }
        GameEvent::BuildingDestroyed { x, y, .. } => {
            sinks.particles.burst(
                (x, y),
                BUILDING_DUST_RADIUS,
                &FLAME_COLORS,
                graphics.particles,
            );
            sinks.effects.jolt(WRECK_SHAKE);
        }
        GameEvent::BuildRefused { unit } => {
            if let Some(builder) = game.units().get(usize::from(unit)) {
                let (x, y) = announce_anchor(builder.rect());
                sinks.effects.announce(x, y, tr("Pas la place").to_string());
            }
        }
        GameEvent::HatchBlocked { unit, .. } => {
            if let Some(driver) = game.units().get(usize::from(unit)) {
                let (x, y) = announce_anchor(driver.rect());
                sinks
                    .effects
                    .announce(x, y, tr("Pas la place de sortir").to_string());
            }
        }
        GameEvent::AtomicImpact { .. } => sinks.effects.flash(),
        GameEvent::GirderUnfolded { x, y } => {
            for end in girder_ends(game, IVec2 { x, y }).into_iter().flatten() {
                sinks
                    .particles
                    .sparks(end, GIRDER_SPARKS_PER_END, graphics.particles);
            }
        }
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
            if let Some(shooter) = game.units().get(usize::from(unit)) {
                sinks
                    .particles
                    .shoot_weapon(&unit_muzzle(shooter), weapon, graphics.particles);
                if weapon.spec().aiming.charges() {
                    sinks.power_marks.fired(shooter.player);
                }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::AirTrail;
    use crate::test_game::game_in_action;

    struct Applied {
        particles: Particles,
        effects: Effects,
        wakes: Vec<Wake>,
    }

    fn apply(event: GameEvent, game: &Game, graphics: GraphicsSettings) -> Applied {
        let mut applied = Applied {
            particles: Particles::default(),
            effects: Effects::new(),
            wakes: Vec::new(),
        };
        let mut ripples = Ripples::new();
        let mut tracker = UnitTracker::new();
        let mut marks = PowerMarks::default();
        let mut banner = None;
        let mut summary = None;
        let mut winner = None;
        let mut blasts = Vec::new();
        let events = [event];
        let moment = EventMoment {
            game,
            events: &events,
            motion: &Motion::new(),
            teams: &[],
            tick: game.tick(),
            round: game.round(),
            shelled: false,
            round_ends_screen: false,
        };
        let mut sinks = EventSinks {
            particles: &mut applied.particles,
            effects: &mut applied.effects,
            ripples: &mut ripples,
            tracker: &mut tracker,
            power_marks: &mut marks,
            season_banner: &mut banner,
            round_summary: &mut summary,
            match_winner: &mut winner,
            blasts: &mut blasts,
            wakes: &mut applied.wakes,
            audio: None,
            seats: &[],
            graphics,
        };
        for event in events.iter().cloned() {
            apply_event(&mut sinks, &moment, event);
        }
        applied
    }

    fn grains_after(event: GameEvent, game: &Game, level: ParticleLevel) -> usize {
        let graphics = GraphicsSettings {
            particles: level,
            ..GraphicsSettings::default()
        };
        apply(event, game, graphics).particles.len()
    }

    fn traced(weapon: WeaponKind, animations: bool) -> (Vec<AirTrail>, Vec<Wake>) {
        let game = game_in_action();
        let shot = GameEvent::ShotTraced {
            from: IVec2 { x: 20, y: 30 },
            to: IVec2 { x: 120, y: 30 },
            weapon,
        };
        let graphics = GraphicsSettings {
            animations,
            ..GraphicsSettings::default()
        };
        let outcome = apply(shot, &game, graphics);
        (outcome.effects.air_trails().collect(), outcome.wakes)
    }

    #[test]
    fn electrified_water_is_kept_without_animations_but_throws_no_spark() {
        let game = game_in_action();
        let charged = || GameEvent::WaterCharged {
            cells: (0..64).map(|x| IVec2 { x, y: 30 }).collect(),
        };
        for animations in [true, false] {
            let graphics = GraphicsSettings {
                animations,
                ..GraphicsSettings::default()
            };
            let outcome = apply(charged(), &game, graphics);
            assert_eq!(outcome.effects.live_water().count(), 1);
            let grains = outcome.particles.len();
            assert!(grains <= WATER_SPARK_POINTS * WATER_SPARKS as usize);
            assert_eq!(grains > 0, animations);
        }
    }

    #[test]
    fn a_traced_bullet_leaves_air_from_the_muzzle_and_parts_the_clouds() {
        for (weapon, alpha) in [(WeaponKind::Rifle, 0.35), (WeaponKind::MachineGun, 0.14)] {
            let (trails, wakes) = traced(weapon, true);
            assert_eq!(trails.len(), 1);
            assert_eq!(trails[0].from, (28.5, 30.5));
            assert_eq!(trails[0].to, (120.5, 30.5));
            assert!((trails[0].alpha - alpha).abs() < 0.001, "{weapon:?}");
            assert_eq!(
                wakes,
                [Wake {
                    from: (20.5, 30.5),
                    to: (120.5, 30.5),
                    radius: BULLET_WAKE_RADIUS,
                }]
            );
        }
    }

    #[test]
    fn no_air_trail_without_animations() {
        let (trails, _) = traced(WeaponKind::Rifle, false);
        assert!(trails.is_empty());
    }

    #[test]
    fn drilling_throws_grains_and_sparks_off_rock() {
        let game = game_in_action();
        let bit = |y| GameEvent::Drilled {
            unit: 0,
            x: 80,
            y,
            dx: 0,
            dy: 1,
        };
        let level = ParticleLevel::Normal;
        let soft = grains_after(bit(30), &game, level);
        assert!((5..=6).contains(&soft), "{soft}");
        let hard = grains_after(bit(80), &game, level);
        assert!((8..=9).contains(&hard), "{hard}");
        assert_eq!(grains_after(bit(80), &game, ParticleLevel::None), 0);
    }

    #[test]
    fn a_hit_a_lock_and_an_interception_are_shown() {
        let game = game_in_action();
        let at = IVec2 { x: 40, y: 40 };
        let hit = GameEvent::BuildingHit { id: 0, at };
        let shown = apply(hit.clone(), &game, GraphicsSettings::default());
        assert_eq!(shown.effects.rings().len(), 1);
        assert_eq!(grains_after(hit, &game, ParticleLevel::Normal), 10);
        let caught = GameEvent::Intercepted {
            x: 40,
            y: 40,
            building: 0,
        };
        let shown = apply(caught, &game, GraphicsSettings::default());
        let labels: Vec<&str> = shown
            .effects
            .floaters()
            .map(|floater| floater.text)
            .collect();
        assert_eq!(labels, ["Intercepté"]);
    }

    #[test]
    fn a_fired_rocket_spits_grains() {
        let game = game_in_action();
        let fired = GameEvent::WeaponFired {
            unit: game.active_unit().expect("active unit"),
            weapon: WeaponKind::Rocket,
        };
        let count = |level| grains_after(fired.clone(), &game, level);
        assert_eq!(count(ParticleLevel::Normal), 18);
        assert_eq!(count(ParticleLevel::None), 0);
    }
}
