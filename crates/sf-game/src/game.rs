use crate::arsenal::{
    UnfoldingGirder, fist_reach, fist_targets, girder_lean, girder_of, girder_rock_cells,
    range_end, rifle_ray_among, teleport_rect, unfolding_cells, wall_built, wall_of, xray_end,
    xray_targets,
};
use crate::building::Building;
use crate::building::Kit;
use crate::building::gust_at;
use crate::drill::Drill;
use crate::event::GameEvent;
use crate::explosion::{ExplosionOutcome, apply_explosion, damage_units};
use crate::flyover::{Cargo, Flyover, FlyoverKind};
use crate::input::{Buttons, Command, TickInput};
use crate::map_options::Landform;
use crate::mapgen;
use crate::objects::{Mine, SupplyCrate};
use crate::path::line_walk;
use crate::projectile::{
    Load, Projectile, ProjectileStep, Surroundings, girder_ball, step_projectile_among,
};
use crate::rope::Rope;
use crate::scene::MapScene;
use crate::season::Season;
use crate::settings::{GameSettings, TerrainMode};
use crate::spawn::{drop_positions, drop_positions_by_island, drop_positions_on_drawn};
use crate::time_split::TimeSplit;
use crate::tuning::{
    AIM_MAX_DEGREES, AIM_MIN_DEGREES, AIRSTRIKE_MISSILES, AIRSTRIKE_SPACING, ATOMIC_ACID_RADIUS,
    ATOMIC_FALLOUT, ATOMIC_FALLOUT_RADIUS, ATOMIC_FALLOUT_RISE, BANANA_PIECE_DAMAGE,
    BANANA_PIECE_KNOCKBACK, BANANA_PIECE_RADIUS, BANANA_PIECES, BLESSING_TICKS,
    BURST_INTERVAL_TICKS, BURST_SPREAD_TENTHS, CALM_TICKS, CRUISE_DAMAGE, CRUISE_RADIUS,
    DROP_MAX_TICKS, DYNAMITE_FUSE_TICKS, FIST_LIFT, FRAGMENTS, GIRDER_UNFOLD_TICKS,
    GRAPPLE_RETREAT_TICKS, LAUNCH_OFFSET, LAUNCHER_SALVO, MAX_DRAWN_ROUNDS, MAX_LAUNCH_SPEED,
    NAPALM_FIRE_RADIUS, NAPALM_OIL_RADIUS, PLACE_OFFSET, POWER_TICKS, PRECISE_AIM_TICKS,
    RESOLVE_MAX_TICKS, RESOLVE_MIN_TICKS, ROUND_OVER_TICKS, SETTLE_MAX_TICKS, SHARD_DAMAGE,
    SHARD_KNOCKBACK, SHARD_RADIUS, SHEEP_TICKS, SIM_EXPLOSION_DAMAGE_PER_RADIUS, SUDDEN_DEATH_RISE,
    SUPPLY_INTRO_TICKS, TICKS_PER_SECOND, TURN_INTRO_TICKS, UNIT_HEIGHT, UNIT_WIDTH, WIND_MAX,
};
use crate::unit::{Air, Facing, Motion, Unit, UnitControl, step_unit_in};
use crate::vehicle::Vehicle;
use crate::walker::{Walker, WalkerKind};
use crate::weapon::{Behavior, WeaponKind};
use serde::{Deserialize, Serialize};
use sf_core::{Angle, Fx, FxVec2, IRect, IVec2, Rng};
use sf_profile::Name;
use sf_sim::{Material, SimEvent, World};
use std::borrow::Cow;

const DEFAULT_FUSE_SECONDS: u8 = 3;
const MIN_FUSE_SECONDS: u8 = 1;
const MAX_FUSE_SECONDS: u8 = 5;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Phase {
    Settle,
    Drop,
    TurnIntro,
    Action,
    Retreat,
    Resolve,
    RoundOver,
    MatchOver,
    TimeChoice,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Game {
    pub(crate) settings: GameSettings,
    pub(crate) player_count: usize,
    #[serde(with = "crate::save::raw_bytes")]
    pub(crate) map_snapshot: Vec<u8>,
    pub(crate) spawns: Vec<IVec2>,
    #[serde(with = "crate::save::world_bytes")]
    pub(crate) world: World,
    pub(crate) rng: Rng,
    pub(crate) tick: u64,
    pub(crate) phase: Phase,
    pub(crate) phase_elapsed: u32,
    pub(crate) phase_limit: u32,
    pub(crate) calm: u32,
    pub(crate) units: Vec<Unit>,
    pub(crate) projectiles: Vec<Projectile>,
    #[serde(skip)]
    pub(crate) events: Vec<GameEvent>,
    pub(crate) wind: i32,
    pub(crate) active_player: Option<u8>,
    pub(crate) active_unit: Option<u8>,
    pub(crate) last_player: Option<u8>,
    pub(crate) last_slots: Vec<Option<u8>>,
    pub(crate) selected_weapon: WeaponKind,
    pub(crate) player_weapons: Vec<WeaponKind>,
    pub(crate) power: u32,
    pub(crate) charging: bool,
    pub(crate) fuse_seconds: u8,
    pub(crate) target: Option<IVec2>,
    pub(crate) shots_left: u8,
    pub(crate) shot_fired: bool,
    pub(crate) previous_buttons: Buttons,
    #[serde(with = "crate::per_weapon::rows")]
    pub(crate) ammo: Vec<[i8; WeaponKind::COUNT]>,
    pub(crate) round: u32,
    pub(crate) scores: Vec<u8>,
    pub(crate) drawn_rounds: u32,
    pub(crate) drill: Option<Drill>,
    pub(crate) rope: Option<Rope>,
    pub(crate) mines: Vec<Mine>,
    pub(crate) crates: Vec<SupplyCrate>,
    pub(crate) turns_played: u32,
    pub(crate) lava_level: i32,
    pub(crate) season: Option<Season>,
    pub(crate) flyovers: Vec<Flyover>,
    pub(crate) walkers: Vec<Walker>,
    pub(crate) vehicles: Vec<Vehicle>,
    pub(crate) buildings: Vec<Building>,
    pub(crate) boarded: bool,
    pub(crate) left: bool,
    pub(crate) time_split: Option<TimeSplit>,
    #[serde(skip)]
    pub(crate) scene: MapScene,
}

pub(crate) fn homing_of(weapon: WeaponKind, target: Option<IVec2>) -> Option<IVec2> {
    target.filter(|_| weapon.behavior() == Behavior::Homing)
}

pub(crate) fn aim_direction(unit: &Unit) -> FxVec2 {
    aim_direction_off(unit, 0)
}

fn aim_direction_off(unit: &Unit, offset_tenths: i32) -> FxVec2 {
    let aim = Angle::from_tenths(unit.aim_degrees * 10 + offset_tenths);
    let angle = match unit.facing {
        Facing::Right => aim,
        Facing::Left => aim.mirrored(),
    };
    angle.dir()
}

fn burst_direction(unit: &Unit, fired: u8) -> FxVec2 {
    let spread = BURST_SPREAD_TENTHS[usize::from(fired) % BURST_SPREAD_TENTHS.len()];
    aim_direction_off(unit, spread)
}

pub(crate) fn burst_directions(unit: &Unit) -> impl Iterator<Item = FxVec2> {
    (0..WeaponKind::MachineGun.spec().shots).map(|fired| burst_direction(unit, fired))
}

pub(crate) fn launch_projectile(
    unit: &Unit,
    weapon: WeaponKind,
    power: u32,
    fuse_seconds: u8,
) -> Projectile {
    let fuse = (weapon.behavior() == Behavior::Bouncing)
        .then(|| u32::from(fuse_seconds) * TICKS_PER_SECOND);
    Projectile {
        fuse,
        ..thrown(unit, weapon, aim_direction(unit), launch_speed(power))
    }
}

pub(crate) fn launcher_salvo(unit: &Unit, power: u32) -> impl Iterator<Item = Projectile> {
    let grenades = LAUNCHER_SALVO.map(|(offset_tenths, percent)| {
        thrown(
            unit,
            WeaponKind::GrenadeLauncher,
            aim_direction_off(unit, offset_tenths),
            launch_speed(power) * percent / 100,
        )
    });
    grenades.into_iter()
}

fn launch_speed(power: u32) -> Fx {
    MAX_LAUNCH_SPEED * power.max(1) as i32 / POWER_TICKS as i32
}

fn thrown(unit: &Unit, weapon: WeaponKind, direction: FxVec2, speed: Fx) -> Projectile {
    let center = unit.center();
    Projectile {
        weapon,
        owner: unit.id,
        pos: FxVec2::from_ints(center.x, center.y) + direction.scale(Fx::from_int(LAUNCH_OFFSET)),
        vel: direction.scale(speed),
        age: 0,
        fuse: None,
        load: Load::Weapon,
        homing: None,
        hunted: None,
    }
}

pub(crate) fn banana_pieces(owner: u8, at: IVec2) -> impl Iterator<Item = Projectile> {
    BANANA_PIECES.iter().map(move |&(x, y)| Projectile {
        weapon: WeaponKind::Banana,
        owner,
        pos: FxVec2::from_ints(at.x, at.y),
        vel: FxVec2::new(Fx::from_ratio(x, 100), Fx::from_ratio(y, 100)),
        age: 0,
        fuse: None,
        load: Load::Banana,
        homing: None,
        hunted: None,
    })
}

pub(crate) fn shards(owner: u8, at: IVec2) -> impl Iterator<Item = Projectile> {
    FRAGMENTS.iter().map(move |&(x, y)| Projectile {
        weapon: WeaponKind::FragGrenade,
        owner,
        pos: FxVec2::from_ints(at.x, at.y),
        vel: FxVec2::new(Fx::from_ratio(x, 100), Fx::from_ratio(y, 100)),
        age: 0,
        fuse: None,
        load: Load::Shard,
        homing: None,
        hunted: None,
    })
}

impl Game {
    pub fn new(settings: GameSettings, player_count: usize, map: &World, seed: u64) -> Game {
        Game::with_spawns(settings, player_count, map, seed, &[])
    }

    pub fn with_buried_crates(mut self, spots: Vec<(i32, i32)>) -> Game {
        self.bury_crates(&spots);
        self
    }

    pub fn with_spawns(
        settings: GameSettings,
        player_count: usize,
        map: &World,
        seed: u64,
        spawns: &[IVec2],
    ) -> Game {
        let settings = settings.sanitized();
        let player_count = player_count.clamp(2, usize::from(settings.max_players));
        let map_snapshot = map.snapshot();
        let ammo = vec![settings.stock(); player_count * usize::from(settings.units_per_player)];
        let mut game = Game {
            player_count,
            world: map.clone(),
            map_snapshot,
            spawns: spawns.to_vec(),
            rng: Rng::new(seed),
            tick: 0,
            phase: Phase::Settle,
            phase_elapsed: 0,
            phase_limit: SETTLE_MAX_TICKS,
            calm: 0,
            units: Vec::new(),
            projectiles: Vec::new(),
            events: Vec::new(),
            wind: 0,
            active_player: None,
            active_unit: None,
            last_player: None,
            last_slots: vec![None; player_count],
            selected_weapon: WeaponKind::Rocket,
            player_weapons: vec![WeaponKind::Rocket; player_count],
            power: 0,
            charging: false,
            fuse_seconds: DEFAULT_FUSE_SECONDS,
            target: None,
            shots_left: 0,
            shot_fired: false,
            previous_buttons: Buttons::empty(),
            ammo,
            round: 1,
            scores: vec![0; player_count],
            drawn_rounds: 0,
            drill: None,
            rope: None,
            mines: Vec::new(),
            crates: Vec::new(),
            turns_played: 0,
            lava_level: 0,
            season: None,
            flyovers: Vec::new(),
            walkers: Vec::new(),
            vehicles: Vec::new(),
            buildings: Vec::new(),
            boarded: false,
            left: false,
            time_split: None,
            scene: MapScene::scan(map, map.seed()).with_bridge(mapgen::bridge_parts(
                &settings,
                map,
                map.seed(),
            )),
            settings,
        };
        game.begin_season();
        game
    }

    pub fn step(&mut self, input: &TickInput) {
        let _tick = sf_profile::span(Name::Tick);
        sf_profile::mark(Name::TickNumber, self.tick as u32);
        if self.phase == Phase::MatchOver {
            self.tick += 1;
            return;
        }
        if self.phase == Phase::TimeChoice {
            self.step_time_choice(input.buttons);
            self.previous_buttons = input.buttons;
            self.tick += 1;
            return;
        }
        self.calm = (self.calm + 1).min(CALM_TICKS);
        self.world.clear_bodies();
        {
            let mut part = sf_profile::phase(Name::Units);
            let buttons = self.obeyed(input.buttons);
            self.run_phase_input(&input.commands, buttons);
            self.step_flyovers();
            self.step_arrivals();
            let walking = if self.use_hatch(buttons) {
                buttons.difference(Buttons::BACKFLIP)
            } else {
                buttons
            };
            let sightings = self.sightings();
            self.step_units(walking);
            self.step_vehicles(walking);
            self.step_drill(buttons);
            self.step_ropes(buttons);
            self.step_walkers();
            part.next(Name::Projectiles);
            self.step_projectiles();
            self.step_buildings(sightings);
            self.step_mines();
            self.step_crates();
        }
        self.step_seasons_in_turn();
        self.stamp_units();
        self.step_world();
        self.burn_fuses();
        self.wreck_vehicles();
        self.wreck_buildings();
        self.drop_broken_holds();
        self.watch_motion();
        self.advance_phase();
        self.open_time_split();
        self.previous_buttons = input.buttons;
        self.tick += 1;
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn phase_ticks_left(&self) -> u32 {
        self.phase_limit.saturating_sub(self.phase_elapsed)
    }

    pub fn player_count(&self) -> usize {
        self.player_count
    }

    pub fn settings(&self) -> &GameSettings {
        &self.settings
    }

    pub fn play_bounds(&self) -> (i32, i32) {
        let width = self.world.width();
        let island_width = self.settings.map_size.dimensions().0;
        let margin = ((width - island_width) / 2).clamp(0, self.settings.sea_margin());
        (margin, width - 1 - margin)
    }

    pub fn world(&self) -> &World {
        &self.world
    }

    pub(crate) fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }

    pub fn take_render_dirty(&mut self) -> Vec<IRect> {
        self.world.take_render_dirty()
    }

    pub fn units(&self) -> &[Unit] {
        &self.units
    }

    pub fn projectiles(&self) -> &[Projectile] {
        &self.projectiles
    }

    pub fn active_player(&self) -> Option<u8> {
        self.active_player
    }

    pub fn active_unit(&self) -> Option<u8> {
        self.active_unit
    }

    pub fn wind(&self) -> i32 {
        self.wind
    }

    pub fn selected_weapon(&self) -> WeaponKind {
        self.selected_weapon
    }

    pub fn ammo(&self, unit: u8, weapon: WeaponKind) -> i8 {
        self.ammo
            .get(usize::from(unit))
            .map_or(0, |table| table[weapon.index()])
    }

    pub fn shot_fired(&self) -> bool {
        self.shot_fired
    }

    pub fn charging(&self) -> bool {
        self.charging
    }

    pub fn power(&self) -> u32 {
        self.power
    }

    pub fn fuse_seconds(&self) -> u8 {
        self.fuse_seconds
    }

    pub fn target(&self) -> Option<IVec2> {
        self.target
    }

    pub fn shots_left(&self) -> u8 {
        self.shots_left
    }

    pub fn round(&self) -> u32 {
        self.round
    }

    pub fn scores(&self) -> &[u8] {
        &self.scores
    }

    pub fn drill(&self) -> Option<Drill> {
        self.drill
    }

    pub fn rope(&self) -> Option<&Rope> {
        self.rope.as_ref()
    }

    pub fn lava_level(&self) -> i32 {
        self.lava_level
    }

    pub fn turns_played(&self) -> u32 {
        self.turns_played
    }

    pub fn events(&self) -> &[GameEvent] {
        &self.events
    }

    pub fn drain_events(&mut self) -> Vec<GameEvent> {
        std::mem::take(&mut self.events)
    }

    pub(crate) fn enter(&mut self, phase: Phase, limit: u32) {
        self.phase = phase;
        self.phase_elapsed = 0;
        self.phase_limit = limit;
        self.events.push(GameEvent::PhaseChanged(phase));
    }

    pub(crate) fn enter_action(&mut self) {
        let limit = GameSettings::ticks(self.settings.turn_seconds);
        self.enter(Phase::Action, limit);
    }

    pub(crate) fn enter_resolve(&mut self) {
        self.release_rope();
        self.stop_drill();
        self.end_flights();
        let extra = self
            .strike_ticks_left()
            .max(self.walker_ticks_left())
            .max(self.landing_ticks_left());
        let limit = RESOLVE_MAX_TICKS + extra;
        self.enter(Phase::Resolve, limit);
    }

    fn step_seasons_in_turn(&mut self) {
        if matches!(
            self.phase,
            Phase::TurnIntro | Phase::Action | Phase::Retreat | Phase::Resolve
        ) {
            self.step_season();
        }
    }

    pub(crate) fn pressed(&self, buttons: Buttons, button: Buttons) -> bool {
        buttons.contains(button) && !self.previous_buttons.contains(button)
    }

    fn accepts_commands(&self) -> bool {
        matches!(self.phase, Phase::TurnIntro | Phase::Action)
    }

    fn obeyed(&self, buttons: Buttons) -> Buttons {
        let shocked = self
            .active_unit
            .is_some_and(|id| self.units[usize::from(id)].shocked());
        if shocked { Buttons::empty() } else { buttons }
    }

    fn run_phase_input(&mut self, commands: &[Command], buttons: Buttons) {
        if self.phase == Phase::Drop && self.units.is_empty() {
            self.create_units();
        }
        if self.accepts_commands() {
            for command in commands {
                if !self.apply_command(command, buttons) {
                    return;
                }
            }
        }
        if self.phase == Phase::Retreat && self.pressed(buttons, Buttons::FIRE) {
            self.detonate_sheep();
        }
        if self.phase == Phase::Action {
            let selecting = commands
                .iter()
                .any(|command| matches!(command, Command::SelectWeapon(_)));
            self.run_action_input(buttons, !selecting);
        }
    }

    fn apply_command(&mut self, command: &Command, buttons: Buttons) -> bool {
        match command {
            Command::SelectWeapon(weapon) => self.select_weapon(*weapon, buttons),
            Command::SetFuse(seconds) => {
                self.fuse_seconds = (*seconds).clamp(MIN_FUSE_SECONDS, MAX_FUSE_SECONDS);
            }
            Command::SetTarget(point) => {
                self.target = Some(IVec2 {
                    x: point.x.clamp(0, self.world.width() - 1),
                    y: point.y.clamp(0, self.world.height() - 1),
                });
            }
            Command::SkipTurn => {
                self.enter_resolve();
                return false;
            }
        }
        true
    }

    pub(crate) fn select_weapon(&mut self, weapon: WeaponKind, buttons: Buttons) {
        let unit = self.active_unit.unwrap_or(0);
        if self.vehicle_of(unit).is_some()
            || !self.settings.allows(weapon)
            || self.ammo(unit, weapon) == 0
            || buttons.contains(Buttons::FIRE)
            || self.shot_fired
        {
            return;
        }
        if weapon != self.selected_weapon {
            self.target = None;
        }
        self.selected_weapon = weapon;
        self.shots_left = weapon.spec().shots;
        self.power = 0;
        self.charging = false;
        self.events.push(GameEvent::WeaponSelected { weapon });
    }

    fn salvo_started(&self) -> bool {
        self.shots_left > 0 && self.shots_left < self.selected_weapon.spec().shots
    }

    pub(crate) fn may_shoot(&self, unit: u8) -> bool {
        self.salvo_started() || self.ammo(unit, self.selected_weapon) != 0
    }

    pub(crate) fn salvo_under_way(&self) -> bool {
        self.phase == Phase::Action && self.salvo_started()
    }

    fn run_action_input(&mut self, buttons: Buttons, may_fire_on_press: bool) {
        let Some(index) = self.active_unit.map(usize::from) else {
            return;
        };
        if self.units[index].motion == Motion::Driving {
            self.run_vehicle_input(index, buttons);
            return;
        }
        self.aim(index, buttons);
        if self.selected_weapon.spec().aiming.charges() {
            self.charge_and_fire(index, buttons);
        } else if may_fire_on_press {
            self.fire_on_press(index, buttons);
        }
    }

    fn fire_on_press(&mut self, index: usize, buttons: Buttons) {
        let unit = self.units[index].id;
        if !self.pulls_trigger(buttons) || !self.may_shoot(unit) {
            return;
        }
        let target = self.target;
        match self.selected_weapon.behavior() {
            Behavior::Placed => self.place_dynamite(index),
            Behavior::Hitscan => self.fire_rifle(index),
            Behavior::Melee => self.punch(index),
            Behavior::Beam => self.fire_beam(index),
            Behavior::Wall => self.build_wall(index),
            Behavior::Drill => self.start_drill(index),
            Behavior::Grapple => self.throw_hook(index),
            Behavior::Mine => self.lay_mine(index),
            Behavior::TimePill => self.swallow_time_pill(index),
            Behavior::Shield => self.raise_bubble(index),
            Behavior::Bat => self.swing_bat(index),
            Behavior::Burst => self.fire_burst(index),
            Behavior::Sheep => {
                self.spawn_walker(index, WalkerKind::Sheep);
                self.finish_shot(index, self.selected_weapon);
            }
            Behavior::Girder => {
                if let Some(target) = target {
                    self.throw_girder(index, target);
                }
            }
            Behavior::Stairs => {
                if let Some(target) = target {
                    self.throw_stairs(index, target);
                }
            }
            Behavior::Fort => self.raise_fort(index),
            Behavior::Build(kind) => {
                if let Some(target) = target {
                    self.throw_building(index, target, kind);
                }
            }
            Behavior::Teleport => {
                if let Some(target) = target {
                    self.teleport(index, target);
                }
            }
            Behavior::Airstrike => {
                if let Some(target) = target {
                    self.call_airstrike(index, target);
                }
            }
            Behavior::Atomic => {
                if let Some(target) = target {
                    self.call_bomber(index, target);
                }
            }
            Behavior::Napalm => {
                if let Some(target) = target {
                    self.call_napalm(index, target);
                }
            }
            _ => {}
        }
    }

    fn pulls_trigger(&self, buttons: Buttons) -> bool {
        let automatic = self.selected_weapon.behavior() == Behavior::Burst
            && buttons.contains(Buttons::FIRE)
            && self.salvo_started()
            && self.phase_elapsed.is_multiple_of(BURST_INTERVAL_TICKS);
        automatic || self.pressed(buttons, Buttons::FIRE)
    }

    fn fire_rifle(&mut self, index: usize) {
        self.shoot_ray(index, aim_direction(&self.units[index]));
        self.finish_shot(index, self.selected_weapon);
    }

    fn fire_burst(&mut self, index: usize) {
        let fired = self.selected_weapon.spec().shots - self.shots_left;
        let direction = burst_direction(&self.units[index], fired);
        self.shoot_ray(index, direction);
        self.finish_shot(index, self.selected_weapon);
    }

    fn shoot_ray(&mut self, index: usize, direction: FxVec2) {
        let unit = &self.units[index];
        let spec = self.selected_weapon.spec();
        let from = unit.center();
        let around = Surroundings {
            vehicles: &self.vehicles,
            buildings: &self.buildings,
            ..Surroundings::open(&self.world, &self.units, self.wind)
        };
        let hit = rifle_ray_among(&around, unit.id, from, direction);
        self.events.push(GameEvent::ShotTraced {
            from,
            to: hit.unwrap_or_else(|| range_end(from, direction)),
            weapon: self.selected_weapon,
        });
        if let Some(at) = hit {
            let by = Some(self.units[index].id);
            self.explode_at(at, spec.radius, spec.damage, spec.knockback, by);
        }
    }

    fn fire_beam(&mut self, index: usize) {
        let unit = &self.units[index];
        let spec = self.selected_weapon.spec();
        let shooter = unit.id;
        let from = unit.center();
        let to = xray_end(&self.world, from, aim_direction(unit));
        let by = Some(shooter);
        self.events.push(GameEvent::Beam {
            unit: shooter,
            from,
            to,
        });
        for target in xray_targets(&self.units, shooter, from, to) {
            self.strike(target, spec.damage, by);
        }
        let ray: Vec<IVec2> = line_walk(from, to).collect();
        let crossed = |rect: IRect| ray.iter().any(|cell| rect.contains(cell.x, cell.y));
        self.strike_vehicles(spec.damage, crossed);
        self.strike_buildings(spec.damage, crossed);
        self.finish_shot(index, self.selected_weapon);
    }

    fn punch(&mut self, index: usize) {
        let spec = self.selected_weapon.spec();
        let sign = self.units[index].facing.sign();
        self.strike_in_reach(index, FxVec2::new(spec.knockback * sign, -FIST_LIFT));
    }

    fn swing_bat(&mut self, index: usize) {
        let speed = self.selected_weapon.spec().knockback;
        self.strike_in_reach(index, aim_direction(&self.units[index]).scale(speed));
    }

    fn strike_in_reach(&mut self, index: usize, launch: FxVec2) {
        let spec = self.selected_weapon.spec();
        let by = Some(self.units[index].id);
        let reach = fist_reach(&self.units[index]);
        self.strike_vehicles(spec.damage, |rect| !rect.intersect(&reach).is_empty());
        self.strike_buildings(spec.damage, |rect| !rect.intersect(&reach).is_empty());
        for target in fist_targets(&self.units, &self.units[index]) {
            if self.strike(target, spec.damage, by) {
                self.units[target].knock(launch);
            }
        }
        self.finish_shot(index, self.selected_weapon);
    }

    pub(crate) fn strike(&mut self, target: usize, amount: i32, by: Option<u8>) -> bool {
        let unit = &mut self.units[target];
        let id = unit.id;
        if unit.shielded {
            self.events.push(GameEvent::ShieldHit { unit: id });
            return false;
        }
        unit.last_attacker = by;
        let died = unit.apply_damage(amount);
        self.events.push(GameEvent::UnitDamaged {
            unit: id,
            amount,
            by,
        });
        if died {
            self.events.push(GameEvent::UnitDied { unit: id, by });
        }
        true
    }

    fn build_wall(&mut self, index: usize) {
        let cells = wall_of(self, &self.units[index]);
        self.raise_rock(index, &cells);
    }

    fn raise_rock(&mut self, index: usize, cells: &[IVec2]) {
        for cell in cells {
            self.world.place(cell.x, cell.y, Material::Rock);
        }
        self.events.push(wall_built(cells));
        self.finish_shot(index, self.selected_weapon);
    }

    fn throw_girder(&mut self, index: usize, target: IVec2) {
        let builder = &self.units[index];
        if girder_of(self, builder, target).is_none() {
            return;
        }
        let ball = girder_ball(builder.id, builder.center(), target, girder_lean(builder));
        self.projectiles.push(ball);
        self.finish_shot(index, self.selected_weapon);
    }

    fn unfold_girder(&mut self, projectile: &Projectile) {
        let Load::Girder(lean) = projectile.load else {
            return;
        };
        let (Some(center), Some(remaining)) = (projectile.homing, projectile.fuse) else {
            return;
        };
        if remaining >= GIRDER_UNFOLD_TICKS {
            return;
        }
        let girder = UnfoldingGirder {
            lean,
            center,
            step: GIRDER_UNFOLD_TICKS - remaining,
        };
        if girder.step == 1 {
            self.events.push(GameEvent::GirderUnfolded {
                x: center.x,
                y: center.y,
            });
        }
        for cell in unfolding_cells(self, &girder) {
            self.world.place(cell.x, cell.y, Material::Rock);
        }
        if remaining == 0 {
            let cells = girder_rock_cells(&self.world, lean, center);
            self.events.push(wall_built(&cells));
        }
    }

    fn lay_mine(&mut self, index: usize) {
        let unit = &self.units[index];
        let at = IVec2 {
            x: unit.center().x + unit.facing.sign() * PLACE_OFFSET,
            y: unit.rect().max_y,
        };
        let owner = unit.id;
        self.place_mine(at, owner);
        self.events.push(GameEvent::MinePlaced { x: at.x, y: at.y });
        self.finish_shot(index, self.selected_weapon);
    }

    fn teleport(&mut self, index: usize, target: IVec2) {
        let id = self.units[index].id;
        let open = teleport_rect(&self.world, &self.units, id, target).filter(|top_left| {
            let rect = IRect::from_pos_size(top_left.x, top_left.y, UNIT_WIDTH, UNIT_HEIGHT);
            self.buildings
                .iter()
                .all(|building| building.rect().intersect(&rect).is_empty())
        });
        let Some(top_left) = open else {
            self.events.push(GameEvent::TeleportFailed);
            return;
        };
        let unit = &mut self.units[index];
        unit.pos = FxVec2::from_ints(top_left.x, top_left.y);
        unit.vel = FxVec2::ZERO;
        unit.motion = Motion::Airborne;
        self.events.push(GameEvent::Teleported { unit: id });
        self.finish_shot(index, self.selected_weapon);
    }

    fn call_airstrike(&mut self, index: usize, target: IVec2) {
        self.call_strike(index, target, |x| Cargo::Missile { x });
    }

    fn call_napalm(&mut self, index: usize, target: IVec2) {
        self.call_strike(index, target, |x| Cargo::Napalm { x });
    }

    fn call_strike(&mut self, index: usize, target: IVec2, charge: fn(i32) -> Cargo) {
        let owner = self.units[index].id;
        let cargo = (0..AIRSTRIKE_MISSILES)
            .map(|missile| {
                charge(target.x + (missile - AIRSTRIKE_MISSILES / 2) * AIRSTRIKE_SPACING)
            })
            .collect();
        self.launch_from_nearest_edge(FlyoverKind::Strike { owner }, cargo);
        self.finish_shot(index, self.selected_weapon);
    }

    fn call_bomber(&mut self, index: usize, target: IVec2) {
        let owner = self.units[index].id;
        let cargo = vec![Cargo::Atomic { x: target.x }];
        self.launch_from_nearest_edge(FlyoverKind::Bomber { owner }, cargo);
        self.finish_shot(index, self.selected_weapon);
    }

    fn place_dynamite(&mut self, index: usize) {
        let unit = &self.units[index];
        let center = unit.center();
        let pos = FxVec2::from_ints(
            center.x + unit.facing.sign() * PLACE_OFFSET,
            unit.rect().max_y,
        );
        let owner = unit.id;
        self.projectiles.push(Projectile {
            weapon: self.selected_weapon,
            owner,
            pos,
            vel: FxVec2::ZERO,
            age: 0,
            fuse: Some(DYNAMITE_FUSE_TICKS),
            load: Load::Weapon,
            homing: None,
            hunted: None,
        });
        self.finish_shot(index, self.selected_weapon);
    }

    fn aim(&mut self, index: usize, buttons: Buttons) {
        let precise = buttons.contains(Buttons::PRECISE);
        let roped = self.units[index].motion == Motion::Roped;
        if roped && !precise {
            return;
        }
        if precise && !roped && !self.phase_elapsed.is_multiple_of(PRECISE_AIM_TICKS) {
            return;
        }
        let delta =
            i32::from(buttons.contains(Buttons::UP)) - i32::from(buttons.contains(Buttons::DOWN));
        let unit = &mut self.units[index];
        unit.aim_degrees = (unit.aim_degrees + delta).clamp(AIM_MIN_DEGREES, AIM_MAX_DEGREES);
    }

    fn charge_and_fire(&mut self, index: usize, buttons: Buttons) {
        let unit = self.units[index].id;
        let held = buttons.contains(Buttons::FIRE);
        if !self.charging
            && self.pressed(buttons, Buttons::FIRE)
            && self.may_shoot(unit)
            && self.aimed()
        {
            self.charging = true;
            self.power = 0;
        }
        if !self.charging {
            return;
        }
        if held {
            self.power += 1;
            if self.power >= POWER_TICKS {
                self.fire(index);
            }
        } else {
            self.fire(index);
        }
    }

    fn aimed(&self) -> bool {
        !self.selected_weapon.spec().aiming.needs_target() || self.target.is_some()
    }

    fn fire(&mut self, index: usize) {
        let weapon = self.selected_weapon;
        match weapon.behavior() {
            Behavior::Clone => self.spawn_walker(index, WalkerKind::Clone),
            Behavior::Launcher => {
                let salvo = launcher_salvo(&self.units[index], self.power);
                self.projectiles.extend(salvo);
            }
            _ => {
                let mut projectile =
                    launch_projectile(&self.units[index], weapon, self.power, self.fuse_seconds);
                projectile.homing = homing_of(weapon, self.target);
                self.projectiles.push(projectile);
            }
        }
        self.finish_shot(index, weapon);
    }

    pub(crate) fn finish_shot(&mut self, unit_index: usize, weapon: WeaponKind) {
        let owner = self.units[unit_index].id;
        if self.shots_left == weapon.spec().shots {
            let remaining = &mut self.ammo[usize::from(owner)][weapon.index()];
            if *remaining > 0 {
                *remaining -= 1;
            }
        }
        self.events.push(GameEvent::WeaponFired {
            unit: owner,
            weapon,
        });
        self.power = 0;
        self.charging = false;
        self.shot_fired = true;
        self.shots_left = self.shots_left.saturating_sub(1);
        if self.shots_left == 0 {
            let mut limit = GameSettings::ticks(self.settings.retreat_seconds);
            if self.rope.is_some() {
                limit = limit.max(GRAPPLE_RETREAT_TICKS);
            }
            if self.sheep_of_active_unit().is_some() {
                limit = limit.max(SHEEP_TICKS);
            }
            self.enter(Phase::Retreat, limit);
        }
    }

    fn unit_control(&self, id: u8, buttons: Buttons) -> UnitControl {
        if self.units[usize::from(id)].shocked() {
            return UnitControl {
                steered: true,
                ..UnitControl::default()
            };
        }
        let controlled =
            matches!(self.phase, Phase::Action | Phase::Retreat) && self.active_unit == Some(id);
        if !controlled {
            return UnitControl::default();
        }
        let charging_power_weapon = self.phase == Phase::Action
            && buttons.contains(Buttons::FIRE)
            && self.selected_weapon.spec().aiming.charges();
        UnitControl {
            left: buttons.contains(Buttons::LEFT) && !charging_power_weapon,
            right: buttons.contains(Buttons::RIGHT) && !charging_power_weapon,
            jump: self.pressed(buttons, Buttons::JUMP),
            backflip: self.pressed(buttons, Buttons::BACKFLIP),
            steered: true,
        }
    }

    fn step_units(&mut self, buttons: Buttons) {
        let bounds = self.play_bounds();
        for index in 0..self.units.len() {
            let id = self.units[index].id;
            let control = self.unit_control(id, buttons);
            let unit = &mut self.units[index];
            unit.shocked_ticks = unit.shocked_ticks.saturating_sub(1);
            let at = self.units[index].center();
            let air = Air {
                wind: self.wind,
                gust: gust_at(&self.buildings, &self.world, at),
            };
            let step = step_unit_in(
                &mut self.units[index],
                &self.world,
                control,
                air,
                self.settings.fall_damage,
                bounds,
            );
            let by = self.units[index].last_attacker;
            if step.jumped {
                self.events.push(GameEvent::UnitJumped { unit: id });
            }
            if step.landed {
                self.events.push(GameEvent::UnitLanded { unit: id });
            }
            if step.damage > 0 {
                self.events.push(GameEvent::UnitDamaged {
                    unit: id,
                    amount: step.damage,
                    by,
                });
            }
            if step.died {
                self.events.push(GameEvent::UnitDied { unit: id, by });
            }
        }
    }

    fn step_projectiles(&mut self) {
        let flying = std::mem::take(&mut self.projectiles);
        for mut projectile in flying {
            self.announce_blessing(&projectile);
            let around = Surroundings {
                vehicles: &self.vehicles,
                walkers: &self.walkers,
                buildings: &self.buildings,
                ..Surroundings::open(&self.world, &self.units, self.wind)
            };
            let outcome = step_projectile_among(&mut projectile, &around);
            match outcome {
                ProjectileStep::Flying => {
                    self.unfold_girder(&projectile);
                    self.unfold_stairs(&projectile);
                    self.projectiles.push(projectile);
                }
                ProjectileStep::Lost => self.events.push(GameEvent::ProjectileLost),
                ProjectileStep::Impact(at) => self.detonate(&projectile, at),
            }
        }
    }

    fn announce_blessing(&mut self, projectile: &Projectile) {
        if projectile.weapon == WeaponKind::BlessedGrenade
            && projectile.fuse == Some(BLESSING_TICKS)
        {
            let at = projectile.pos.floor();
            self.events.push(GameEvent::Blessing { x: at.x, y: at.y });
        }
    }

    pub(crate) fn explode_at(
        &mut self,
        at: IVec2,
        radius: i32,
        damage: i32,
        knockback: Fx,
        by: Option<u8>,
    ) {
        let outcome = apply_explosion(
            &mut self.world,
            &mut self.units,
            at,
            radius,
            damage,
            knockback,
            by,
        );
        self.hurt_walkers(at, radius, damage, knockback, by);
        self.world.drain_events();
        self.report_explosion(at, radius, &outcome, by);
        self.hurt_vehicles(at, radius, damage);
        self.hurt_buildings(at, radius, damage);
    }

    fn detonate(&mut self, projectile: &Projectile, at: IVec2) {
        let weapon = projectile.weapon;
        let spec = weapon.spec();
        let by = Some(projectile.owner);
        match projectile.load {
            Load::Weapon => {}
            Load::Shard => {
                self.explode_at(at, SHARD_RADIUS, SHARD_DAMAGE, SHARD_KNOCKBACK, by);
                return;
            }
            Load::Banana => {
                self.explode_at(
                    at,
                    BANANA_PIECE_RADIUS,
                    BANANA_PIECE_DAMAGE,
                    BANANA_PIECE_KNOCKBACK,
                    by,
                );
                return;
            }
            Load::Shell => {
                self.detonate_shell(at, by);
                return;
            }
            Load::Bullet => {
                self.detonate_bullet(at, projectile.owner);
                return;
            }
            Load::Cruise(_) => {
                let knockback = spec.knockback;
                self.explode_at(at, CRUISE_RADIUS, CRUISE_DAMAGE, knockback, by);
                return;
            }
            Load::Girder(_) => {
                self.unfold_girder(projectile);
                return;
            }
            Load::Kit(Kit::Stairs(_)) => {
                self.unfold_stairs(projectile);
                return;
            }
            Load::Kit(kit) => {
                self.raise_kit(projectile.owner, at, kit);
                return;
            }
        }
        if let Behavior::Payload(material) = weapon.behavior() {
            self.world.spawn_blob(at.x, at.y, spec.radius, material);
            self.mark_attacked(at, spec.radius, projectile.owner);
            self.events.push(GameEvent::Payload {
                x: at.x,
                y: at.y,
                weapon,
            });
            return;
        }
        if weapon.behavior() == Behavior::Atomic {
            self.detonate_atomic(projectile.owner, at);
            return;
        }
        self.explode_at(at, spec.radius, spec.damage, spec.knockback, by);
        match weapon {
            WeaponKind::FragGrenade => self.scatter_shards(projectile.owner, at),
            WeaponKind::Banana => self.split_banana(projectile.owner, at),
            WeaponKind::Napalm => self.spill_napalm(projectile.owner, at),
            _ => {}
        }
    }

    fn mark_attacked(&mut self, at: IVec2, reach: i32, attacker: u8) {
        for unit in self
            .units
            .iter_mut()
            .filter(|unit| unit.alive && unit.exposed())
        {
            if unit.rect().expand(reach).contains(at.x, at.y) {
                unit.last_attacker = Some(attacker);
            }
        }
    }

    fn split_banana(&mut self, owner: u8, at: IVec2) {
        self.events.push(GameEvent::Fragmented { x: at.x, y: at.y });
        self.projectiles.extend(banana_pieces(owner, at));
    }

    fn spill_napalm(&mut self, owner: u8, at: IVec2) {
        self.world
            .spawn_blob(at.x, at.y, NAPALM_FIRE_RADIUS, Material::Fire);
        self.world
            .spawn_blob(at.x, at.y, NAPALM_OIL_RADIUS, Material::Oil);
        self.mark_attacked(at, NAPALM_OIL_RADIUS, owner);
    }

    fn detonate_atomic(&mut self, owner: u8, at: IVec2) {
        let spec = WeaponKind::AtomicBomb.spec();
        let by = Some(owner);
        self.events
            .push(GameEvent::AtomicImpact { x: at.x, y: at.y });
        self.kill_direct_hits(at, by);
        self.explode_at(at, spec.radius, spec.damage, spec.knockback, by);
        self.world
            .spawn_blob(at.x, at.y, ATOMIC_ACID_RADIUS, Material::Acid);
        for dx in ATOMIC_FALLOUT {
            let (x, y) = (at.x + dx, at.y - ATOMIC_FALLOUT_RISE);
            if self.world.in_bounds(x, y) {
                self.world
                    .spawn_blob(x, y, ATOMIC_FALLOUT_RADIUS, Material::Acid);
            }
        }
    }

    fn kill_direct_hits(&mut self, at: IVec2, by: Option<u8>) {
        for unit in self.units.iter_mut().filter(|unit| {
            unit.alive
                && !unit.shielded
                && unit.exposed()
                && unit.rect().expand(1).contains(at.x, at.y)
        }) {
            let amount = unit.hp;
            unit.last_attacker = by;
            unit.apply_damage(amount);
            self.events.push(GameEvent::UnitDamaged {
                unit: unit.id,
                amount,
                by,
            });
            self.events.push(GameEvent::UnitDied { unit: unit.id, by });
        }
    }

    fn scatter_shards(&mut self, owner: u8, at: IVec2) {
        self.events.push(GameEvent::Fragmented { x: at.x, y: at.y });
        self.projectiles.extend(shards(owner, at));
    }

    pub(crate) fn report_explosion(
        &mut self,
        at: IVec2,
        radius: i32,
        outcome: &ExplosionOutcome,
        by: Option<u8>,
    ) {
        self.disturb_objects(at, radius);
        self.calm = 0;
        self.events.push(GameEvent::Explosion {
            x: at.x,
            y: at.y,
            radius,
        });
        for &unit in &outcome.blocked {
            self.events.push(GameEvent::ShieldHit { unit });
        }
        for &(unit, amount) in &outcome.hits {
            self.events
                .push(GameEvent::UnitDamaged { unit, amount, by });
        }
        for &unit in &outcome.kills {
            self.events.push(GameEvent::UnitDied { unit, by });
        }
    }

    fn stamp_units(&mut self) {
        for unit in self
            .units
            .iter()
            .chain(self.walkers.iter().map(|walker| &walker.body))
            .filter(|unit| unit.alive && unit.exposed())
        {
            self.world.stamp_body(unit.rect());
        }
        for vehicle in &self.vehicles {
            self.world.stamp_body(vehicle.rect());
        }
        for building in &self.buildings {
            self.world.stamp_body(building.rect());
        }
    }

    fn lost_hold(&self, id: u8, motion: Motion) -> bool {
        let unit = &self.units[usize::from(id)];
        !unit.alive || unit.motion != motion
    }

    pub(crate) fn drop_broken_holds(&mut self) {
        if self.drill.is_some_and(|drill| {
            !self.units[usize::from(drill.unit)].alive
                || drill.idle == 0 && self.lost_hold(drill.unit, Motion::Drilling)
        }) {
            self.stop_drill();
        }
        if self
            .rope
            .as_ref()
            .is_some_and(|rope| self.lost_hold(rope.unit, Motion::Roped))
        {
            self.release_rope();
        }
    }

    fn step_world(&mut self) {
        self.world.step();
        for event in self.world.drain_events() {
            let SimEvent::Explosion { x, y, radius } = event;
            let at = IVec2 { x, y };
            let by = self.active_unit;
            let damage = radius * SIM_EXPLOSION_DAMAGE_PER_RADIUS;
            let knockback = Fx::from_ratio(radius, 4);
            let outcome = damage_units(&mut self.units, at, radius, damage, knockback, by);
            self.hurt_walkers(at, radius, damage, knockback, by);
            self.report_explosion(at, radius, &outcome, by);
            self.hurt_vehicles(at, radius, damage);
            self.hurt_buildings(at, radius, damage);
        }
    }

    fn advance_phase(&mut self) {
        self.phase_elapsed += 1;
        let expired = self.phase_elapsed >= self.phase_limit;
        match self.phase {
            Phase::Settle if expired || self.world.is_settled() => {
                self.enter(Phase::Drop, DROP_MAX_TICKS);
            }
            Phase::Drop if expired => {
                self.land_everyone();
                self.start_turn();
            }
            Phase::Drop if self.all_grounded() => self.start_turn(),
            Phase::TurnIntro if expired => self.enter_action(),
            Phase::Action if self.active_unit_dead() || (expired && !self.opening_time_split()) => {
                self.enter_resolve();
            }
            Phase::Retreat if expired => self.enter_resolve(),
            Phase::Resolve if expired || self.resolved() => self.finish_resolve(),
            Phase::RoundOver if expired => self.finish_round(),
            _ => {}
        }
    }

    fn all_grounded(&self) -> bool {
        self.units
            .iter()
            .filter(|unit| unit.alive)
            .all(|unit| matches!(unit.motion, Motion::Grounded | Motion::Driving))
    }

    fn active_unit_dead(&self) -> bool {
        self.active_unit
            .is_some_and(|id| !self.units[usize::from(id)].alive)
    }

    pub(crate) fn hasten_calm(&mut self) {
        if self.calm > 0 {
            self.calm = CALM_TICKS;
        }
    }

    fn watch_motion(&mut self) {
        if self.in_motion() || self.crates.iter().any(|supply| !supply.grounded) {
            self.calm = 0;
        }
    }

    pub(crate) fn in_closing_pause(&self) -> bool {
        self.phase == Phase::Resolve && self.phase_elapsed >= RESOLVE_MIN_TICKS && self.calm > 1
    }

    fn resolved(&self) -> bool {
        self.phase_elapsed >= RESOLVE_MIN_TICKS && self.calm >= CALM_TICKS
    }

    pub(crate) fn at_rest_for(&self, ticks: u32) -> bool {
        self.calm >= ticks
            && self.strike_ticks_left() == 0
            && self.walker_ticks_left() == 0
            && self.landing_ticks_left() == 0
    }

    pub(crate) fn in_motion(&self) -> bool {
        self.holds_a_sheep_or_a_rope() || self.moving_besides_sheep_and_rope()
    }

    pub(crate) fn holds_a_sheep_or_a_rope(&self) -> bool {
        self.rope.is_some()
            || self
                .walkers
                .iter()
                .any(|walker| walker.kind == WalkerKind::Sheep)
    }

    pub(crate) fn moving_besides_sheep_and_rope(&self) -> bool {
        !self.projectiles.is_empty()
            || self.drill.is_some()
            || self
                .walkers
                .iter()
                .any(|walker| walker.kind != WalkerKind::Sheep)
            || self
                .flyovers
                .iter()
                .any(|flyover| !flyover.cargo.is_empty())
            || self.mines.iter().any(|mine| mine.fuse.is_some())
            || !self.all_grounded()
            || !self.vehicles_at_rest()
            || !self.buildings_at_rest()
    }

    fn has_living_unit(&self, player: usize) -> bool {
        self.units
            .iter()
            .any(|unit| unit.alive && usize::from(unit.player) == player)
    }

    fn living_players(&self) -> Vec<usize> {
        (0..self.player_count)
            .filter(|&player| self.has_living_unit(player))
            .collect()
    }

    fn create_units(&mut self) {
        let per_player = usize::from(self.settings.units_per_player);
        let total = self.player_count * per_player;
        let underground = self.settings.is_underground();
        let random = if !underground && self.spawns.len() < total {
            self.random_drops(total, per_player)
        } else {
            Vec::new()
        };
        for id in 0..total {
            let position = self
                .spawns
                .get(id)
                .or_else(|| random.get(id))
                .copied()
                .unwrap_or_default();
            let player = id / per_player;
            let mut unit = Unit::new(id as u8, player as u8, position, self.settings.unit_hp);
            unit.motion = Motion::Aboard;
            self.units.push(unit);
        }
        if underground {
            return;
        }
        let cargo = (0..total).map(|id| Cargo::Unit(id as u8)).collect();
        self.launch_flyover(FlyoverKind::Transport, self.round % 2 == 1, cargo);
    }

    fn random_drops(&mut self, total: usize, per_player: usize) -> Vec<IVec2> {
        if self.settings.terrain == TerrainMode::Drawn {
            drop_positions_on_drawn(&self.world, total, &mut self.rng)
        } else if self.settings.map.landform == Landform::Twins {
            let sides = (0..total).map(|id| (id / per_player + id % per_player).is_multiple_of(2));
            drop_positions_by_island(&self.world, sides, &mut self.rng)
        } else {
            drop_positions(&self.world, total, &mut self.rng)
        }
    }

    pub(crate) fn start_turn(&mut self) {
        let Some(player) = self.next_player() else {
            self.finish_turn();
            return;
        };
        let unit = self.next_unit(player);
        if let Some(last) = self.last_player {
            self.player_weapons[usize::from(last)] = self.selected_weapon;
        }
        self.selected_weapon = self.player_weapons[player];
        self.last_player = Some(player as u8);
        self.last_slots[player] = Some(unit % self.settings.units_per_player);
        self.active_player = Some(player as u8);
        self.active_unit = Some(unit);
        self.units[usize::from(unit)].aim_degrees = 0;
        self.fade_bubbles(player as u8);
        self.age_buildings();
        for unit in &mut self.units {
            unit.last_attacker = None;
        }
        if self.ammo(unit, self.selected_weapon) == 0 {
            self.selected_weapon = WeaponKind::Rocket;
        }
        self.wind = if self.settings.wind {
            self.rng.range_i32(-WIND_MAX, WIND_MAX)
        } else {
            0
        };
        let intro = self
            .drop_vehicle()
            .or_else(|| self.drop_crate())
            .map_or(TURN_INTRO_TICKS, |delay| {
                delay.min(u64::from(SUPPLY_INTRO_TICKS)) as u32
            });
        self.update_season(self.turns_played);
        self.turns_played += 1;
        self.rise_lava();
        self.power = 0;
        self.charging = false;
        self.target = None;
        self.shot_fired = false;
        self.boarded = false;
        self.left = false;
        self.release_barrels();
        self.shots_left = self.selected_weapon.spec().shots;
        self.fuse_seconds = DEFAULT_FUSE_SECONDS;
        self.enter(Phase::TurnIntro, intro.max(TURN_INTRO_TICKS));
        self.events.push(GameEvent::TurnStarted {
            player: player as u8,
            unit,
            wind: self.wind,
        });
    }

    fn rise_lava(&mut self) {
        let Some(limit) = self.settings.sudden_death_turn else {
            return;
        };
        if self.turns_played <= limit {
            return;
        }
        let height = self.world.height();
        self.lava_level = (self.lava_level + SUDDEN_DEATH_RISE).min(height);
        for y in height - self.lava_level..height {
            for x in 0..self.world.width() {
                if !self.world.is_blocking(x, y) && self.world.material(x, y) != Material::Lava {
                    self.world.place(x, y, Material::Lava);
                }
            }
        }
        self.events.push(GameEvent::SuddenDeath {
            level: self.lava_level,
        });
    }

    fn next_player(&mut self) -> Option<usize> {
        let count = self.player_count;
        let start = match self.last_player {
            None => self.rng.range_i32(0, count as i32 - 1) as usize,
            Some(last) => (usize::from(last) + 1) % count,
        };
        (0..count)
            .map(|offset| (start + offset) % count)
            .find(|&player| self.has_living_unit(player))
    }

    fn next_unit(&self, player: usize) -> u8 {
        let per_player = usize::from(self.settings.units_per_player);
        let start = self.last_slots[player].map_or(0, |slot| (usize::from(slot) + 1) % per_player);
        let slot = (0..per_player)
            .map(|offset| (start + offset) % per_player)
            .find(|&slot| self.units[player * per_player + slot].alive)
            .unwrap_or(0);
        (player * per_player + slot) as u8
    }

    pub(crate) fn finish_turn(&mut self) {
        let living = self.living_players();
        if living.len() > 1 {
            self.start_turn();
            return;
        }
        let winner = living.first().map(|&player| player as u8);
        match winner {
            Some(player) => {
                let score = &mut self.scores[usize::from(player)];
                *score = score.saturating_add(1);
            }
            None => self.drawn_rounds += 1,
        }
        self.active_player = None;
        self.active_unit = None;
        self.enter(Phase::RoundOver, ROUND_OVER_TICKS);
        self.events.push(GameEvent::RoundOver { winner });
    }

    fn finish_round(&mut self) {
        let decided = self
            .scores
            .iter()
            .any(|&score| score >= self.settings.rounds_to_win);
        if decided || self.drawn_rounds > MAX_DRAWN_ROUNDS {
            self.flyovers.clear();
            self.enter(Phase::MatchOver, 0);
            self.events.push(GameEvent::MatchOver {
                winner: self.leader(),
            });
            return;
        }
        self.restart_round();
    }

    pub(crate) fn leader(&self) -> Option<u8> {
        let best = self.scores.iter().copied().max()?;
        let mut leaders = self
            .scores
            .iter()
            .enumerate()
            .filter(|&(_, &score)| score == best);
        let (first, _) = leaders.next()?;
        if leaders.next().is_some() {
            return None;
        }
        Some(first as u8)
    }

    fn fresh_world(&self) -> (World, Vec<(i32, i32)>) {
        if !self.settings.terrain.is_handmade() {
            let round_seed = Rng::new(self.world.seed() ^ u64::from(self.round)).next_u64();
            return mapgen::generate_scene(&self.settings, self.player_count, round_seed);
        }
        let world = World::from_snapshot(&self.map_snapshot).unwrap_or_else(|_| self.world.clone());
        (world, Vec::new())
    }

    pub fn map_from(&self, seed: u64) -> Cow<'_, [u8]> {
        if seed == self.world.seed() || self.settings.terrain.is_handmade() {
            return Cow::Borrowed(&self.map_snapshot);
        }
        let (map, _) = mapgen::generate_scene(&self.settings, self.player_count, seed);
        Cow::Owned(map.snapshot())
    }

    pub fn scene(&self) -> &MapScene {
        &self.scene
    }

    pub(crate) fn restart_round(&mut self) {
        let (world, buried) = self.fresh_world();
        self.map_snapshot = world.snapshot();
        self.scene = MapScene::scan(&world, world.seed()).with_bridge(mapgen::bridge_parts(
            &self.settings,
            &world,
            world.seed(),
        ));
        self.world = world;
        self.units.clear();
        self.projectiles.clear();
        self.drill = None;
        self.rope = None;
        self.mines.clear();
        self.crates.clear();
        self.bury_crates(&buried);
        self.flyovers.clear();
        self.walkers.clear();
        self.vehicles.clear();
        self.buildings.clear();
        self.boarded = false;
        self.left = false;
        self.time_split = None;
        self.turns_played = 0;
        self.lava_level = 0;
        self.begin_season();
        let units = self.player_count * usize::from(self.settings.units_per_player);
        self.ammo = vec![self.settings.stock(); units];
        self.round += 1;
        self.wind = 0;
        self.last_player = None;
        self.last_slots = vec![None; self.player_count];
        self.selected_weapon = WeaponKind::Rocket;
        self.player_weapons = vec![WeaponKind::Rocket; self.player_count];
        self.power = 0;
        self.charging = false;
        self.target = None;
        self.shots_left = 0;
        self.shot_fired = false;
        self.enter(Phase::Settle, SETTLE_MAX_TICKS);
    }
}

impl Game {
    pub fn forfeit(&mut self, player: u8) {
        if usize::from(player) >= self.player_count {
            return;
        }
        self.fade_bubbles(player);
        for unit in self
            .units
            .iter_mut()
            .filter(|unit| unit.alive && unit.player == player)
        {
            unit.alive = false;
            unit.hp = 0;
            self.events.push(GameEvent::UnitDied {
                unit: unit.id,
                by: None,
            });
        }
        self.release_dead_drivers();
        let turn_running = matches!(
            self.phase,
            Phase::TurnIntro | Phase::Action | Phase::Retreat
        );
        if turn_running && self.active_player == Some(player) {
            self.enter_resolve();
        }
        self.forfeit_time_split(player);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning::SUFFOCATION_TICKS;

    fn standing_duel() -> Game {
        let mut map = World::new(480, 270, 11);
        for y in 200..270 {
            for x in 0..480 {
                map.place(x, y, Material::Rock);
            }
        }
        let settings = GameSettings {
            units_per_player: 1,
            wind: false,
            ..GameSettings::default()
        };
        let spawns = [IVec2 { x: 200, y: 0 }, IVec2 { x: 300, y: 0 }];
        let mut game = Game::with_spawns(settings, 2, &map, 1, &spawns);
        for _ in 0..5000 {
            if game.phase == Phase::Action {
                break;
            }
            game.step(&TickInput::default());
        }
        assert_eq!(game.phase, Phase::Action);
        game.drain_events();
        game
    }

    fn entomb(game: &mut Game, id: u8) {
        let rect = game.units[usize::from(id)].rect();
        for y in rect.max_y - 40..=rect.max_y {
            for x in rect.min_x - 3..=rect.max_x + 3 {
                game.world.place(x, y, Material::Rock);
            }
        }
    }

    #[test]
    fn the_active_unit_stays_under_control_while_burning() {
        let mut calm = standing_duel();
        let active = usize::from(calm.active_unit.expect("active unit"));
        let mut burning = calm.clone();
        burning.units[active].burning_ticks = crate::tuning::BURN_TICKS;
        for _ in 0..30 {
            let input = TickInput {
                buttons: Buttons::LEFT,
                ..TickInput::default()
            };
            calm.step(&input);
            burning.step(&input);
        }
        assert_eq!(burning.units[active].pos, calm.units[active].pos);
    }

    #[test]
    fn a_unit_under_the_unfolding_girder_is_spared() {
        let mut game = standing_duel();
        let active = usize::from(game.active_unit.expect("active unit"));
        game.selected_weapon = WeaponKind::Girder;
        let center = game.units[active].center();
        let target = IVec2 {
            x: center.x + 40,
            y: center.y - 40,
        };
        game.step(&TickInput {
            buttons: Buttons::empty(),
            commands: vec![Command::SetTarget(target)],
        });
        game.step(&TickInput {
            buttons: Buttons::FIRE,
            ..TickInput::default()
        });
        assert_eq!(game.projectiles.len(), 1);
        let other = 1 - active;
        for _ in 0..100 {
            if game.projectiles.is_empty() {
                break;
            }
            game.units[other].pos = FxVec2::from_ints(target.x - 4, target.y - 4);
            game.units[other].vel = FxVec2::ZERO;
            game.step(&TickInput::default());
        }
        let rect = game.units[other].rect();
        for y in rect.min_y..=rect.max_y {
            for x in rect.min_x..=rect.max_x {
                assert_ne!(game.world.material(x, y), Material::Rock, "{x} {y}");
            }
        }
        assert_eq!(game.world.material(target.x - 12, target.y), Material::Rock);
    }

    #[test]
    fn a_map_is_rebuilt_from_its_seed() {
        let settings = GameSettings {
            map_size: crate::settings::MapSize::Small,
            terrain: TerrainMode::Generated,
            ..GameSettings::default()
        };
        let (map, buried) = mapgen::generate_scene(&settings, 2, 7);
        let first = Game::new(settings, 2, &map, 7).with_buried_crates(buried);
        let mut second = first.clone();
        second.restart_round();
        let (old, new) = (first.world.seed(), second.world.seed());
        assert_ne!(old, new);
        assert_eq!(first.map_from(new), second.map_from(new));
        assert_ne!(first.map_from(new), first.map_from(old));
    }

    #[test]
    fn a_drawn_map_ignores_the_seed() {
        let game = standing_duel();
        assert_eq!(game.map_from(u64::MAX), game.map_from(game.world.seed()));
    }

    #[test]
    fn no_plane_hangs_over_a_finished_match() {
        let mut game = standing_duel();
        game.launch_flyover(FlyoverKind::Supply, true, Vec::new());
        game.scores[0] = game.settings.rounds_to_win;
        game.finish_round();
        assert_eq!(game.phase, Phase::MatchOver);
        assert!(game.flyovers.is_empty());
    }

    #[test]
    fn an_empty_stock_blocks_a_full_salvo() {
        let ready = standing_duel();
        let unit = ready.active_unit.expect("active unit");
        for weapon in [WeaponKind::Rocket, WeaponKind::Rifle, WeaponKind::Dynamite] {
            let mut game = ready.clone();
            game.selected_weapon = weapon;
            game.shots_left = weapon.spec().shots;
            game.ammo[usize::from(unit)][weapon.index()] = 0;
            game.step(&TickInput {
                buttons: Buttons::FIRE,
                ..TickInput::default()
            });
            game.step(&TickInput::default());
            let fired = game
                .drain_events()
                .iter()
                .any(|event| matches!(event, GameEvent::WeaponFired { .. }));
            assert!(!fired, "{weapon:?}");
            assert_eq!(game.phase, Phase::Action, "{weapon:?}");
        }
    }

    #[test]
    fn a_weak_unit_suffocates() {
        let mut game = standing_duel();
        let attacker = game.active_unit.expect("active unit");
        let victim = 1 - attacker;
        game.units[usize::from(victim)].hp = 4;
        game.units[usize::from(victim)].last_attacker = Some(attacker);
        entomb(&mut game, victim);
        let mut events = Vec::new();
        for _ in 0..SUFFOCATION_TICKS {
            game.step(&TickInput::default());
            events.extend(game.drain_events());
        }
        assert!(!game.units[usize::from(victim)].alive);
        assert!(events.contains(&GameEvent::UnitDied {
            unit: victim,
            by: Some(attacker)
        }));
    }

    #[test]
    fn a_buried_unit_keeps_the_turn_resolving() {
        let mut game = standing_duel();
        let victim = 1 - game.active_unit.expect("active unit");
        entomb(&mut game, victim);
        game.enter(Phase::Resolve, RESOLVE_MAX_TICKS);
        for _ in 0..RESOLVE_MIN_TICKS * 2 {
            game.step(&TickInput::default());
        }
        assert!(game.units[usize::from(victim)].buried_ticks > 0);
        assert_eq!(game.phase, Phase::Resolve);
        for _ in 0..RESOLVE_MAX_TICKS {
            if game.phase != Phase::Resolve {
                break;
            }
            game.step(&TickInput::default());
        }
        assert_eq!(game.units[usize::from(victim)].buried_ticks, 0);
        assert_eq!(game.phase, Phase::TurnIntro);
    }

    #[test]
    fn a_sand_bomb_burial_names_the_thrower() {
        let mut game = standing_duel();
        let thrower = game.active_unit.expect("active unit");
        let victim = 1 - thrower;
        game.units[usize::from(victim)].hp = 4;
        let at = game.units[usize::from(victim)].center();
        let bomb = Projectile {
            weapon: WeaponKind::SandBomb,
            owner: thrower,
            pos: FxVec2::from_ints(at.x, at.y),
            vel: FxVec2::ZERO,
            age: 0,
            fuse: None,
            load: Load::Weapon,
            homing: None,
            hunted: None,
        };
        game.world.clear_bodies();
        game.detonate(&bomb, at);
        let mut events = Vec::new();
        for _ in 1..SUFFOCATION_TICKS * 2 {
            game.step(&TickInput::default());
            events.extend(game.drain_events());
        }
        assert!(events.contains(&GameEvent::UnitDied {
            unit: victim,
            by: Some(thrower)
        }));
    }
}
