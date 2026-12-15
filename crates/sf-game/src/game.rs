use crate::event::GameEvent;
use crate::explosion::{ExplosionOutcome, apply_explosion, damage_units};
use crate::input::{Buttons, Command, TickInput};
use crate::projectile::{Projectile, ProjectileStep, step_projectile};
use crate::settings::GameSettings;
use crate::spawn::drop_positions;
use crate::tuning::{
    AIM_MAX_DEGREES, AIM_MIN_DEGREES, DROP_MAX_TICKS, DYNAMITE_FUSE_TICKS, LAUNCH_OFFSET,
    MAX_DRAWN_ROUNDS, MAX_LAUNCH_SPEED, PLACE_OFFSET, POWER_TICKS, PRECISE_AIM_TICKS,
    RESOLVE_MAX_TICKS, RESOLVE_MIN_TICKS, ROUND_OVER_TICKS, SETTLE_MAX_TICKS,
    SIM_EXPLOSION_DAMAGE_PER_RADIUS, TICKS_PER_SECOND, TURN_INTRO_TICKS, WIND_MAX,
};
use crate::unit::{Facing, Motion, Unit, UnitControl, step_unit};
use crate::weapon::{Aiming, Behavior, WeaponKind};
use serde::{Deserialize, Serialize};
use sf_core::{Angle, Fx, FxVec2, IRect, IVec2, Rng};
use sf_sim::{SimEvent, World};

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
        let ammo = vec![settings.ammo; player_count];
        Game {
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
            settings,
        }
    }

    pub fn step(&mut self, input: &TickInput) {
        if self.phase == Phase::MatchOver {
            self.tick += 1;
            return;
        }
        self.world.clear_bodies();
        self.run_phase_input(input);
        self.step_units(input.buttons);
        self.step_projectiles();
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

    pub fn world(&self) -> &World {
        &self.world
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

    pub fn ammo(&self, player: u8, weapon: WeaponKind) -> i8 {
        self.ammo
            .get(usize::from(player))
            .map_or(0, |table| table[weapon.index()])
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

    pub fn drain_events(&mut self) -> Vec<GameEvent> {
        std::mem::take(&mut self.events)
    }

    fn enter(&mut self, phase: Phase, limit: u32) {
        self.phase = phase;
        self.phase_elapsed = 0;
        self.phase_limit = limit;
        self.events.push(GameEvent::PhaseChanged(phase));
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
            self.run_action_input(input.buttons);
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
                self.enter(Phase::Resolve, RESOLVE_MAX_TICKS);
                return false;
            }
        }
        true
    }

    fn select_weapon(&mut self, weapon: WeaponKind, buttons: Buttons) {
        let player = self.active_player.unwrap_or(0);
        if self.ammo(player, weapon) == 0 || buttons.contains(Buttons::FIRE) || self.shot_fired {
            return;
        }
        self.selected_weapon = weapon;
        self.shots_left = weapon.spec().shots;
        self.power = 0;
        self.charging = false;
        self.events.push(GameEvent::WeaponSelected { weapon });
    }

    fn run_action_input(&mut self, buttons: Buttons) {
        let Some(index) = self.active_unit.map(usize::from) else {
            return;
        };
        self.aim(index, buttons);
        if self.selected_weapon.spec().aiming == Aiming::AngleAndPower {
            self.charge_and_fire(index, buttons);
        } else {
            self.fire_on_press(index, buttons);
        }
    }

    fn fire_on_press(&mut self, index: usize, buttons: Buttons) {
        let player = self.units[index].player;
        if !self.pressed(buttons, Buttons::FIRE) || self.ammo(player, self.selected_weapon) == 0 {
            return;
        }
        if self.selected_weapon.behavior() == Behavior::Placed {
            self.place_dynamite(index);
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
        let player = self.units[index].player;
        let held = buttons.contains(Buttons::FIRE);
        if !self.charging
            && self.pressed(buttons, Buttons::FIRE)
            && self.ammo(player, self.selected_weapon) != 0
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

    fn fire(&mut self, index: usize) {
        let weapon = self.selected_weapon;
        let unit = &self.units[index];
        let aim = Angle::from_degrees(unit.aim_degrees);
        let angle = match unit.facing {
            Facing::Right => aim,
            Facing::Left => aim.mirrored(),
        };
        let direction = angle.dir();
        let center = unit.center();
        let origin =
            FxVec2::from_ints(center.x, center.y) + direction.scale(Fx::from_int(LAUNCH_OFFSET));
        let speed = MAX_LAUNCH_SPEED * self.power.max(1) as i32 / POWER_TICKS as i32;
        let owner = unit.id;
        let fuse = (weapon.behavior() == Behavior::Bouncing)
            .then(|| u32::from(self.fuse_seconds) * TICKS_PER_SECOND);
        self.projectiles.push(Projectile {
            weapon,
            owner,
            pos: origin,
            vel: direction.scale(speed),
            age: 0,
            fuse,
        });
        self.finish_shot(index, weapon);
    }

    fn finish_shot(&mut self, unit_index: usize, weapon: WeaponKind) {
        let unit = &self.units[unit_index];
        let owner = unit.id;
        let player = unit.player;
        if self.shots_left == weapon.spec().shots {
            let remaining = &mut self.ammo[usize::from(player)][weapon.index()];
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
            && self.selected_weapon.spec().aiming == Aiming::AngleAndPower;
        UnitControl {
            left: buttons.contains(Buttons::LEFT) && !charging_power_weapon,
            right: buttons.contains(Buttons::RIGHT) && !charging_power_weapon,
            jump: self.pressed(buttons, Buttons::JUMP),
            backflip: self.pressed(buttons, Buttons::BACKFLIP),
        }
    }

    fn step_units(&mut self, buttons: Buttons) {
        for index in 0..self.units.len() {
            let id = self.units[index].id;
            let control = self.unit_control(id, buttons);
            let step = step_unit(
                &mut self.units[index],
                &self.world,
                control,
                self.wind,
                self.settings.fall_damage,
            );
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
                });
            }
            if step.died {
                self.events.push(GameEvent::UnitDied { unit: id });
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
                ProjectileStep::Impact(at) => self.detonate(projectile.weapon, at),
            }
        }
    }

    fn detonate(&mut self, weapon: WeaponKind, at: IVec2) {
        let spec = weapon.spec();
        if let Behavior::Payload(material) = weapon.behavior() {
            self.world.spawn_blob(at.x, at.y, spec.radius, material);
            self.events.push(GameEvent::Payload {
                x: at.x,
                y: at.y,
                weapon,
            });
            return;
        }
        let outcome = apply_explosion(
            &mut self.world,
            &mut self.units,
            at,
            spec.radius,
            spec.damage,
            spec.knockback,
        );
        self.world.drain_events();
        self.report_explosion(at, spec.radius, &outcome);
    }

    fn report_explosion(&mut self, at: IVec2, radius: i32, outcome: &ExplosionOutcome) {
        self.events.push(GameEvent::Explosion {
            x: at.x,
            y: at.y,
            radius,
        });
        for &(unit, amount) in &outcome.hits {
            self.events.push(GameEvent::UnitDamaged { unit, amount });
        }
        for &unit in &outcome.kills {
            self.events.push(GameEvent::UnitDied { unit });
        }
    }

    fn stamp_units(&mut self) {
        for unit in self.units.iter().filter(|unit| unit.alive) {
            self.world.stamp_body(unit.rect());
        }
    }

    fn step_world(&mut self) {
        self.world.step();
        for event in self.world.drain_events() {
            let SimEvent::Explosion { x, y, radius } = event;
            let at = IVec2 { x, y };
            let outcome = damage_units(
                &mut self.units,
                at,
                radius,
                radius * SIM_EXPLOSION_DAMAGE_PER_RADIUS,
                Fx::from_ratio(radius, 4),
            );
            self.report_explosion(at, radius, &outcome);
        }
    }

    fn advance_phase(&mut self) {
        self.phase_elapsed += 1;
        let expired = self.phase_elapsed >= self.phase_limit;
        match self.phase {
            Phase::Settle if expired || self.world.is_settled() => {
                self.enter(Phase::Drop, DROP_MAX_TICKS);
            }
            Phase::Drop if expired || self.all_grounded() => self.start_turn(),
            Phase::TurnIntro if expired => {
                let limit = GameSettings::ticks(self.settings.turn_seconds);
                self.enter(Phase::Action, limit);
            }
            Phase::Action if expired || self.active_unit_dead() => {
                self.enter(Phase::Resolve, RESOLVE_MAX_TICKS);
            }
            Phase::Retreat if expired => self.enter(Phase::Resolve, RESOLVE_MAX_TICKS),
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
            self.units.push(Unit::new(
                id as u8,
                player as u8,
                position,
                self.settings.unit_hp,
            ));
        }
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
        self.wind = if self.settings.wind {
            self.rng.range_i32(-WIND_MAX, WIND_MAX)
        } else {
            0
        };
        self.power = 0;
        self.charging = false;
        self.target = None;
        self.shot_fired = false;
        self.shots_left = self.selected_weapon.spec().shots;
        self.fuse_seconds = DEFAULT_FUSE_SECONDS;
        self.enter(Phase::TurnIntro, TURN_INTRO_TICKS);
        self.events.push(GameEvent::TurnStarted {
            player: player as u8,
            unit,
            wind: self.wind,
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

    fn restart_round(&mut self) {
        self.world =
            World::from_snapshot(&self.map_snapshot).unwrap_or_else(|_| self.world.clone());
        self.units.clear();
        self.projectiles.clear();
        self.ammo = vec![self.settings.ammo; self.player_count];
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
