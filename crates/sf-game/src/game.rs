use crate::arsenal::{fist_targets, rifle_ray, teleport_rect, wall_cells, xray_end, xray_targets};
use crate::event::GameEvent;
use crate::explosion::{ExplosionOutcome, apply_explosion, damage_units};
use crate::flyover::{Cargo, Flyover, FlyoverKind};
use crate::input::{Buttons, Command, TickInput};
use crate::mapgen;
use crate::objects::{Mine, SupplyCrate};
use crate::projectile::{Projectile, ProjectileStep, step_projectile};
use crate::scene::{BuildingInterior, MapScene};
use crate::season::Season;
use crate::settings::{GameSettings, TerrainMode};
use crate::spawn::drop_positions;
use crate::tuning::{
    AIM_MAX_DEGREES, AIM_MIN_DEGREES, AIRSTRIKE_MISSILES, AIRSTRIKE_SPACING, ATOMIC_ACID_RADIUS,
    ATOMIC_FALLOUT, ATOMIC_FALLOUT_RADIUS, ATOMIC_FALLOUT_RISE, DRILL_TICKS, DRILL_TICKS_PER_ROW,
    DROP_MAX_TICKS, DYNAMITE_FUSE_TICKS, FIST_LIFT, FRAGMENTS, LAUNCH_OFFSET, MAX_DRAWN_ROUNDS,
    MAX_LAUNCH_SPEED, PLACE_OFFSET, POWER_TICKS, PRECISE_AIM_TICKS, RESOLVE_MAX_TICKS,
    RESOLVE_MIN_TICKS, ROUND_OVER_TICKS, SETTLE_MAX_TICKS, SHARD_DAMAGE, SHARD_KNOCKBACK,
    SHARD_RADIUS, SIM_EXPLOSION_DAMAGE_PER_RADIUS, SUDDEN_DEATH_RISE, SUPPLY_INTRO_TICKS,
    TICKS_PER_SECOND, TURN_INTRO_TICKS, WIND_MAX,
};
use crate::unit::{Facing, Motion, Unit, UnitControl, step_unit_within};
use crate::weapon::{Behavior, WeaponKind};
use serde::{Deserialize, Serialize};
use sf_core::{Angle, Fx, FxVec2, IRect, IVec2, Rng};
use sf_sim::{Material, SimEvent, World};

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
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Drill {
    pub unit: u8,
    pub ticks_left: u32,
    pub dx: i8,
    pub dy: i8,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Game {
    pub(crate) settings: GameSettings,
    pub(crate) player_count: usize,
    pub(crate) map_snapshot: Vec<u8>,
    pub(crate) spawns: Vec<IVec2>,
    #[serde(with = "crate::save::world_bytes")]
    pub(crate) world: World,
    pub(crate) rng: Rng,
    pub(crate) tick: u64,
    pub(crate) phase: Phase,
    pub(crate) phase_elapsed: u32,
    pub(crate) phase_limit: u32,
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
    pub(crate) power: u32,
    pub(crate) charging: bool,
    pub(crate) fuse_seconds: u8,
    pub(crate) target: Option<IVec2>,
    pub(crate) shots_left: u8,
    pub(crate) shot_fired: bool,
    pub(crate) previous_buttons: Buttons,
    pub(crate) ammo: Vec<[i8; WeaponKind::COUNT]>,
    pub(crate) round: u32,
    pub(crate) scores: Vec<u8>,
    pub(crate) drawn_rounds: u32,
    pub(crate) drill: Option<Drill>,
    pub(crate) mines: Vec<Mine>,
    pub(crate) crates: Vec<SupplyCrate>,
    pub(crate) turns_played: u32,
    pub(crate) lava_level: i32,
    pub(crate) season: Option<Season>,
    pub(crate) flyovers: Vec<Flyover>,
    #[serde(skip)]
    pub(crate) scene: MapScene,
}

pub(crate) fn aim_direction(unit: &Unit) -> FxVec2 {
    let aim = Angle::from_degrees(unit.aim_degrees);
    let angle = match unit.facing {
        Facing::Right => aim,
        Facing::Left => aim.mirrored(),
    };
    angle.dir()
}

pub(crate) fn launch_projectile(
    unit: &Unit,
    weapon: WeaponKind,
    power: u32,
    fuse_seconds: u8,
) -> Projectile {
    let direction = aim_direction(unit);
    let center = unit.center();
    let origin =
        FxVec2::from_ints(center.x, center.y) + direction.scale(Fx::from_int(LAUNCH_OFFSET));
    let speed = MAX_LAUNCH_SPEED * power.max(1) as i32 / POWER_TICKS as i32;
    let fuse = (weapon.behavior() == Behavior::Bouncing)
        .then(|| u32::from(fuse_seconds) * TICKS_PER_SECOND);
    Projectile {
        weapon,
        owner: unit.id,
        pos: origin,
        vel: direction.scale(speed),
        age: 0,
        fuse,
        shard: false,
    }
}

impl Game {
    pub fn new(settings: GameSettings, player_count: usize, map: &World, seed: u64) -> Game {
        Game::with_spawns(settings, player_count, map, seed, &[])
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
        let ammo = vec![settings.ammo; player_count * usize::from(settings.units_per_player)];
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
            units: Vec::new(),
            projectiles: Vec::new(),
            events: Vec::new(),
            wind: 0,
            active_player: None,
            active_unit: None,
            last_player: None,
            last_slots: vec![None; player_count],
            selected_weapon: WeaponKind::Rocket,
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
            mines: Vec::new(),
            crates: Vec::new(),
            turns_played: 0,
            lava_level: 0,
            season: None,
            flyovers: Vec::new(),
            scene: MapScene::scan(map, map.seed()),
            settings,
        };
        game.begin_season();
        game
    }

    pub fn step(&mut self, input: &TickInput) {
        if self.phase == Phase::MatchOver {
            self.tick += 1;
            return;
        }
        self.world.clear_bodies();
        self.run_phase_input(input);
        self.step_flyovers();
        self.step_units(input.buttons);
        self.step_drill(input.buttons);
        self.step_projectiles();
        self.step_mines();
        self.step_crates();
        self.step_seasons_in_turn();
        self.stamp_units();
        self.step_world();
        self.advance_phase();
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

    pub fn lava_level(&self) -> i32 {
        self.lava_level
    }

    pub fn turns_played(&self) -> u32 {
        self.turns_played
    }

    pub fn drain_events(&mut self) -> Vec<GameEvent> {
        std::mem::take(&mut self.events)
    }

    fn enter(&mut self, phase: Phase, limit: u32) {
        self.phase = phase;
        self.phase_elapsed = 0;
        self.phase_limit = limit;
        self.events.push(GameEvent::PhaseChanged(phase));
    }

    fn enter_resolve(&mut self) {
        let limit = RESOLVE_MAX_TICKS + self.strike_ticks_left();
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

    fn pressed(&self, buttons: Buttons, button: Buttons) -> bool {
        buttons.contains(button) && !self.previous_buttons.contains(button)
    }

    fn accepts_commands(&self) -> bool {
        matches!(self.phase, Phase::TurnIntro | Phase::Action)
    }

    fn run_phase_input(&mut self, input: &TickInput) {
        if self.phase == Phase::Drop && self.units.is_empty() {
            self.create_units();
        }
        if self.accepts_commands() {
            for command in &input.commands {
                if !self.apply_command(command, input.buttons) {
                    return;
                }
            }
        }
        if self.phase == Phase::Action {
            let selecting = input
                .commands
                .iter()
                .any(|command| matches!(command, Command::SelectWeapon(_)));
            self.run_action_input(input.buttons, !selecting);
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

    fn select_weapon(&mut self, weapon: WeaponKind, buttons: Buttons) {
        let unit = self.active_unit.unwrap_or(0);
        if self.ammo(unit, weapon) == 0 || buttons.contains(Buttons::FIRE) || self.shot_fired {
            return;
        }
        self.selected_weapon = weapon;
        self.shots_left = weapon.spec().shots;
        self.power = 0;
        self.charging = false;
        self.events.push(GameEvent::WeaponSelected { weapon });
    }

    fn may_shoot(&self, unit: u8) -> bool {
        let shots = self.selected_weapon.spec().shots;
        let salvo_started = self.shots_left > 0 && self.shots_left < shots;
        salvo_started || self.ammo(unit, self.selected_weapon) != 0
    }

    fn run_action_input(&mut self, buttons: Buttons, may_fire_on_press: bool) {
        let Some(index) = self.active_unit.map(usize::from) else {
            return;
        };
        self.aim(index, buttons);
        if self.selected_weapon.spec().aiming.charges() {
            self.charge_and_fire(index, buttons);
        } else if may_fire_on_press {
            self.fire_on_press(index, buttons);
        }
    }

    fn fire_on_press(&mut self, index: usize, buttons: Buttons) {
        let unit = self.units[index].id;
        if !self.pressed(buttons, Buttons::FIRE) || !self.may_shoot(unit) {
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
            Behavior::Mine => self.lay_mine(index),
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
            _ => {}
        }
    }

    fn fire_rifle(&mut self, index: usize) {
        let unit = &self.units[index];
        let spec = self.selected_weapon.spec();
        let hit = rifle_ray(
            &self.world,
            &self.units,
            unit.id,
            unit.center(),
            aim_direction(unit),
        );
        if let Some(at) = hit {
            let by = Some(self.units[index].id);
            self.explode_at(at, spec.radius, spec.damage, spec.knockback, by);
        }
        self.finish_shot(index, self.selected_weapon);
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
            let unit = &mut self.units[target];
            let id = unit.id;
            unit.last_attacker = by;
            let died = unit.apply_damage(spec.damage);
            self.events.push(GameEvent::UnitDamaged {
                unit: id,
                amount: spec.damage,
                by,
            });
            if died {
                self.events.push(GameEvent::UnitDied { unit: id, by });
            }
        }
        self.finish_shot(index, self.selected_weapon);
    }

    fn punch(&mut self, index: usize) {
        let spec = self.selected_weapon.spec();
        let sign = self.units[index].facing.sign();
        let by = Some(self.units[index].id);
        for target in fist_targets(&self.units, &self.units[index]) {
            let unit = &mut self.units[target];
            let id = unit.id;
            unit.last_attacker = by;
            let died = unit.apply_damage(spec.damage);
            unit.knock(FxVec2::new(spec.knockback * sign, -FIST_LIFT));
            self.events.push(GameEvent::UnitDamaged {
                unit: id,
                amount: spec.damage,
                by,
            });
            if died {
                self.events.push(GameEvent::UnitDied { unit: id, by });
            }
        }
        self.finish_shot(index, self.selected_weapon);
    }

    fn build_wall(&mut self, index: usize) {
        let unit = &self.units[index];
        let center = FxVec2::from_ints(unit.center().x, unit.center().y);
        let direction = aim_direction(unit);
        let radius = self.selected_weapon.spec().radius;
        let from = (center + direction.scale(Fx::from_int(LAUNCH_OFFSET))).floor();
        let to = (center + direction.scale(Fx::from_int(LAUNCH_OFFSET + radius))).floor();
        let cells = wall_cells(&self.world, &self.units, from, to);
        for cell in &cells {
            self.world.place(cell.x, cell.y, Material::Rock);
        }
        self.events.push(GameEvent::WallBuilt {
            cells: cells.len() as u32,
        });
        self.finish_shot(index, self.selected_weapon);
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

    fn start_drill(&mut self, index: usize) {
        let unit = self.units[index].id;
        self.drill = Some(Drill {
            unit,
            ticks_left: DRILL_TICKS,
            dx: 0,
            dy: 1,
        });
        self.events.push(GameEvent::DrillStarted { unit });
        self.finish_shot(index, self.selected_weapon);
        if self.phase == Phase::Retreat {
            self.phase_limit = self.phase_limit.max(DRILL_TICKS);
        }
    }

    fn teleport(&mut self, index: usize, target: IVec2) {
        let id = self.units[index].id;
        let Some(top_left) = teleport_rect(&self.world, &self.units, id, target) else {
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
        let owner = self.units[index].id;
        let cargo = (0..AIRSTRIKE_MISSILES)
            .map(|missile| Cargo::Missile {
                x: target.x + (missile - AIRSTRIKE_MISSILES / 2) * AIRSTRIKE_SPACING,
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

    fn step_drill(&mut self, buttons: Buttons) {
        let Some(mut drill) = self.drill else {
            return;
        };
        let unit = &self.units[usize::from(drill.unit)];
        if !unit.alive {
            self.drill = None;
            return;
        }
        if drill.ticks_left.is_multiple_of(DRILL_TICKS_PER_ROW) {
            let rect = unit.rect();
            let controlled = matches!(self.phase, Phase::Action | Phase::Retreat)
                && self.active_unit == Some(drill.unit);
            let held = |button| controlled && buttons.contains(button);
            let dx = i8::from(held(Buttons::RIGHT)) - i8::from(held(Buttons::LEFT));
            let up = held(Buttons::UP);
            let down = held(Buttons::DOWN);
            let dy = i8::from(down) - i8::from(up);
            drill.dx = dx;
            drill.dy = if dx == 0 && dy == 0 { 1 } else { dy };
            if dx != 0 {
                let x = if dx > 0 {
                    rect.max_x + 1
                } else {
                    rect.min_x - 1
                };
                self.clear_column(x, rect.min_y - 1, rect.max_y);
            }
            if drill.dy > 0 {
                self.clear_row(rect.min_x - 1, rect.max_x + 1, rect.max_y + 1);
            }
            if drill.dy < 0 {
                self.clear_row(rect.min_x - 1, rect.max_x + 1, rect.min_y - 1);
            }
        }
        drill.ticks_left -= 1;
        self.drill = (drill.ticks_left > 0).then_some(drill);
    }

    fn clear_column(&mut self, x: i32, min_y: i32, max_y: i32) {
        for y in min_y..=max_y {
            self.clear_cell(x, y);
        }
    }

    fn clear_cell(&mut self, x: i32, y: i32) {
        if self.world.in_bounds(x, y) && self.world.material(x, y) != Material::Bedrock {
            self.world.place(x, y, Material::Empty);
        }
    }

    fn clear_row(&mut self, min_x: i32, max_x: i32, y: i32) {
        for x in min_x..=max_x {
            self.clear_cell(x, y);
        }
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
            shard: false,
        });
        self.finish_shot(index, self.selected_weapon);
    }

    fn aim(&mut self, index: usize, buttons: Buttons) {
        let slow = buttons.contains(Buttons::PRECISE);
        if slow && !self.phase_elapsed.is_multiple_of(PRECISE_AIM_TICKS) {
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
        if !self.charging && self.pressed(buttons, Buttons::FIRE) && self.may_shoot(unit) {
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

    fn fire(&mut self, index: usize) {
        let weapon = self.selected_weapon;
        let projectile =
            launch_projectile(&self.units[index], weapon, self.power, self.fuse_seconds);
        self.projectiles.push(projectile);
        self.finish_shot(index, weapon);
    }

    fn finish_shot(&mut self, unit_index: usize, weapon: WeaponKind) {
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
            let limit = GameSettings::ticks(self.settings.retreat_seconds);
            self.enter(Phase::Retreat, limit);
        }
    }

    fn unit_control(&self, id: u8, buttons: Buttons) -> UnitControl {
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
        }
    }

    fn step_units(&mut self, buttons: Buttons) {
        let bounds = self.play_bounds();
        for index in 0..self.units.len() {
            let id = self.units[index].id;
            let control = self.unit_control(id, buttons);
            let step = step_unit_within(
                &mut self.units[index],
                &self.world,
                control,
                self.wind,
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
            let outcome = step_projectile(&mut projectile, &self.world, &self.units, self.wind);
            match outcome {
                ProjectileStep::Flying => self.projectiles.push(projectile),
                ProjectileStep::Lost => self.events.push(GameEvent::ProjectileLost),
                ProjectileStep::Impact(at) => self.detonate(&projectile, at),
            }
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
        self.world.drain_events();
        self.report_explosion(at, radius, &outcome, by);
    }

    fn detonate(&mut self, projectile: &Projectile, at: IVec2) {
        let weapon = projectile.weapon;
        let spec = weapon.spec();
        let by = Some(projectile.owner);
        if projectile.shard {
            self.explode_at(at, SHARD_RADIUS, SHARD_DAMAGE, SHARD_KNOCKBACK, by);
            return;
        }
        if let Behavior::Payload(material) = weapon.behavior() {
            self.world.spawn_blob(at.x, at.y, spec.radius, material);
            for unit in self
                .units
                .iter_mut()
                .filter(|unit| unit.alive && unit.motion != Motion::Aboard)
            {
                if unit.rect().expand(spec.radius).contains(at.x, at.y) {
                    unit.last_attacker = Some(projectile.owner);
                }
            }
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
        if weapon == WeaponKind::FragGrenade {
            self.scatter_shards(projectile.owner, at);
        }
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
                && unit.motion != Motion::Aboard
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
        self.projectiles
            .extend(FRAGMENTS.iter().map(|&(x, y)| Projectile {
                weapon: WeaponKind::FragGrenade,
                owner,
                pos: FxVec2::from_ints(at.x, at.y),
                vel: FxVec2::new(Fx::from_ratio(x, 100), Fx::from_ratio(y, 100)),
                age: 0,
                fuse: None,
                shard: true,
            }));
    }

    fn report_explosion(
        &mut self,
        at: IVec2,
        radius: i32,
        outcome: &ExplosionOutcome,
        by: Option<u8>,
    ) {
        self.disturb_objects(at, radius);
        self.events.push(GameEvent::Explosion {
            x: at.x,
            y: at.y,
            radius,
        });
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
            .filter(|unit| unit.alive && unit.motion != Motion::Aboard)
        {
            self.world.stamp_body(unit.rect());
        }
    }

    fn step_world(&mut self) {
        self.world.step();
        for event in self.world.drain_events() {
            let SimEvent::Explosion { x, y, radius } = event;
            let at = IVec2 { x, y };
            let by = self.active_unit;
            let outcome = damage_units(
                &mut self.units,
                at,
                radius,
                radius * SIM_EXPLOSION_DAMAGE_PER_RADIUS,
                Fx::from_ratio(radius, 4),
                by,
            );
            self.report_explosion(at, radius, &outcome, by);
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
                self.release_aboard_units();
                self.start_turn();
            }
            Phase::Drop if self.all_grounded() => self.start_turn(),
            Phase::TurnIntro if expired => {
                let limit = GameSettings::ticks(self.settings.turn_seconds);
                self.enter(Phase::Action, limit);
            }
            Phase::Action if expired || self.active_unit_dead() => {
                self.enter_resolve();
            }
            Phase::Retreat if expired => self.enter_resolve(),
            Phase::Resolve if expired || self.resolved() => self.finish_turn(),
            Phase::RoundOver if expired => self.finish_round(),
            _ => {}
        }
    }

    fn all_grounded(&self) -> bool {
        self.units
            .iter()
            .filter(|unit| unit.alive)
            .all(|unit| unit.motion == Motion::Grounded)
    }

    fn active_unit_dead(&self) -> bool {
        self.active_unit
            .is_some_and(|id| !self.units[usize::from(id)].alive)
    }

    fn resolved(&self) -> bool {
        self.phase_elapsed >= RESOLVE_MIN_TICKS
            && self.projectiles.is_empty()
            && self.drill.is_none()
            && self.flyovers.iter().all(|flyover| flyover.cargo.is_empty())
            && self.mines.iter().all(|mine| mine.fuse.is_none())
            && self.crates.iter().all(|supply| supply.grounded)
            && self.all_grounded()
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
        let random = if self.spawns.len() < total {
            drop_positions(&self.world, total, &mut self.rng)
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
        let cargo = (0..total).map(|id| Cargo::Unit(id as u8)).collect();
        self.launch_flyover(FlyoverKind::Transport, self.round % 2 == 1, cargo);
    }

    fn start_turn(&mut self) {
        let Some(player) = self.next_player() else {
            self.finish_turn();
            return;
        };
        let unit = self.next_unit(player);
        self.last_player = Some(player as u8);
        self.last_slots[player] = Some(unit % self.settings.units_per_player);
        self.active_player = Some(player as u8);
        self.active_unit = Some(unit);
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
        let intro = self.drop_crate().map_or(TURN_INTRO_TICKS, |delay| {
            delay.min(u64::from(SUPPLY_INTRO_TICKS)) as u32
        });
        self.update_season(self.turns_played);
        self.turns_played += 1;
        self.rise_lava();
        self.power = 0;
        self.charging = false;
        self.target = None;
        self.shot_fired = false;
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

    fn finish_turn(&mut self) {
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

    fn fresh_world(&self) -> (World, Vec<BuildingInterior>) {
        if self.settings.terrain == TerrainMode::Generated {
            let round_seed = Rng::new(self.world.seed() ^ u64::from(self.round)).next_u64();
            return mapgen::generate_scene(&self.settings, self.player_count, round_seed);
        }
        let world = World::from_snapshot(&self.map_snapshot).unwrap_or_else(|_| self.world.clone());
        (world, Vec::new())
    }

    pub fn scene(&self) -> &MapScene {
        &self.scene
    }

    pub fn with_interiors(mut self, interiors: Vec<BuildingInterior>) -> Game {
        self.scene = self.scene.with_interiors(interiors);
        self
    }

    pub(crate) fn restart_round(&mut self) {
        let (world, interiors) = self.fresh_world();
        self.scene = MapScene::scan(&world, world.seed()).with_interiors(interiors);
        self.world = world;
        self.units.clear();
        self.projectiles.clear();
        self.drill = None;
        self.mines.clear();
        self.crates.clear();
        self.flyovers.clear();
        self.turns_played = 0;
        self.lava_level = 0;
        self.begin_season();
        let units = self.player_count * usize::from(self.settings.units_per_player);
        self.ammo = vec![self.settings.ammo; units];
        self.round += 1;
        self.wind = 0;
        self.last_player = None;
        self.last_slots = vec![None; self.player_count];
        self.selected_weapon = WeaponKind::Rocket;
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
        let turn_running = matches!(
            self.phase,
            Phase::TurnIntro | Phase::Action | Phase::Retreat
        );
        if turn_running && self.active_player == Some(player) {
            self.enter_resolve();
        }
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
            shard: false,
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
