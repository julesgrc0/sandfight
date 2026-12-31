use crate::building::{Building, BuildingKind, Kit, Prey};
use crate::flyover::{Cargo, Flyover, FlyoverKind};
use crate::game::{Game, Phase};
use crate::mapgen;
use crate::objects::CrateKind;
use crate::projectile::{Load, Projectile};
use crate::scene::MapScene;
use crate::time_split::TimeStage;
use crate::tuning::{
    CALM_TICKS, DRILL_IDLE_TICKS, GIRDER_MAX_FLIGHT_TICKS, GIRDER_UNFOLD_TICKS, MAX_WALKERS,
    PLANE_MARGIN, ROPE_MAX, ROPE_MAX_ANCHORS, SHOCK_TICKS, STAIRS_UNFOLD_TICKS,
};
use crate::unit::{Facing, Motion, Unit};
use crate::vehicle::Vehicle;
use crate::weapon::{Behavior, WeaponKind};
use sf_core::{Fx, FxVec2, IVec2, StateHasher};
use sf_profile::Name;

const SAVE_VERSION: u8 = 16;
const HEALTH_CRATE_CODE: u8 = 255;
const GIRDER_LAST_FUSE: u32 = GIRDER_MAX_FLIGHT_TICKS + GIRDER_UNFOLD_TICKS;
const STAIRS_LAST_FUSE: u32 = GIRDER_MAX_FLIGHT_TICKS + STAIRS_UNFOLD_TICKS;
pub(crate) const MAX_FROZEN: usize = 16 * 1024 * 1024;
const MAX_TICK: u64 = 1 << 48;
const MAX_COUNTER: u32 = 1 << 20;

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LoadError {
    #[error("sauvegarde illisible")]
    Corrupt,
    #[error("version de sauvegarde inconnue : {0}")]
    BadVersion(u8),
}

pub(crate) mod raw_bytes {
    use serde::de::{Error, Visitor};
    use serde::{Deserializer, Serializer};
    use std::fmt;

    struct BlockVisitor;

    impl Visitor<'_> for BlockVisitor {
        type Value = Vec<u8>;

        fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
            formatter.write_str("a block of bytes")
        }

        fn visit_bytes<E: Error>(self, bytes: &[u8]) -> Result<Vec<u8>, E> {
            Ok(bytes.to_vec())
        }

        fn visit_byte_buf<E: Error>(self, bytes: Vec<u8>) -> Result<Vec<u8>, E> {
            Ok(bytes)
        }
    }

    pub fn serialize<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bytes(bytes)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u8>, D::Error> {
        deserializer.deserialize_bytes(BlockVisitor)
    }
}

pub(crate) mod world_bytes {
    use serde::de::{Error, Visitor};
    use serde::{Deserializer, Serializer};
    use sf_sim::World;
    use std::fmt;

    struct WorldVisitor;

    impl Visitor<'_> for WorldVisitor {
        type Value = World;

        fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
            formatter.write_str("a world snapshot")
        }

        fn visit_bytes<E: Error>(self, bytes: &[u8]) -> Result<World, E> {
            World::from_snapshot(bytes).map_err(E::custom)
        }
    }

    pub fn serialize<S: Serializer>(world: &World, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bytes(&world.snapshot())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<World, D::Error> {
        deserializer.deserialize_bytes(WorldVisitor)
    }
}

impl Game {
    pub fn checksum(&self) -> u64 {
        let mut hasher = StateHasher::new();
        hasher.write_u64(self.tick);
        hasher.write_u8(self.phase as u8);
        hasher.write_u32(self.phase_elapsed);
        hasher.write_u32(self.phase_limit);
        hasher.write_u32(self.calm);
        hasher.write_u64(self.rng.state());
        hasher.write_i32(self.wind);
        write_option_u8(&mut hasher, self.active_player);
        write_option_u8(&mut hasher, self.active_unit);
        write_option_u8(&mut hasher, self.last_player);
        for slot in &self.last_slots {
            write_option_u8(&mut hasher, *slot);
        }
        hasher.write_u8(self.selected_weapon.index() as u8);
        for weapon in &self.player_weapons {
            hasher.write_u8(weapon.index() as u8);
        }
        hasher.write_u32(self.power);
        hasher.write_u8(u8::from(self.charging));
        hasher.write_u8(self.fuse_seconds);
        match self.target {
            Some(target) => {
                hasher.write_u8(1);
                hasher.write_i32(target.x);
                hasher.write_i32(target.y);
            }
            None => hasher.write_u8(0),
        }
        hasher.write_u8(self.shots_left);
        hasher.write_u8(u8::from(self.shot_fired));
        hasher.write_u16(self.previous_buttons.bits());
        hasher.write_u32(self.units.len() as u32);
        for unit in &self.units {
            write_unit(&mut hasher, unit);
        }
        hasher.write_u32(self.projectiles.len() as u32);
        for projectile in &self.projectiles {
            write_projectile(&mut hasher, projectile);
        }
        for table in &self.ammo {
            for &count in table {
                hasher.write_u8(count as u8);
            }
        }
        for &score in &self.scores {
            hasher.write_u8(score);
        }
        hasher.write_u32(self.round);
        hasher.write_u32(self.drawn_rounds);
        self.write_arsenal(&mut hasher);
        self.write_time_split(&mut hasher);
        self.write_vehicles(&mut hasher);
        self.write_buildings(&mut hasher);
        hasher.write_u64(self.world.checksum());
        hasher.finish()
    }

    fn write_arsenal(&self, hasher: &mut StateHasher) {
        match self.drill {
            Some(drill) => {
                hasher.write_u8(1);
                hasher.write_u8(drill.unit);
                hasher.write_u8(drill.dx as u8);
                hasher.write_u8(drill.dy as u8);
                hasher.write_u32(drill.idle);
            }
            None => hasher.write_u8(0),
        }
        match &self.rope {
            Some(rope) => {
                hasher.write_u8(1);
                hasher.write_u8(rope.unit);
                write_fx(hasher, rope.length);
                hasher.write_u32(rope.anchors.len() as u32);
                for anchor in &rope.anchors {
                    hasher.write_i32(anchor.cell.x);
                    hasher.write_i32(anchor.cell.y);
                    hasher.write_i32(anchor.hook.x);
                    hasher.write_i32(anchor.hook.y);
                    hasher.write_u8(anchor.side as u8);
                }
            }
            None => hasher.write_u8(0),
        }
        hasher.write_u32(self.mines.len() as u32);
        for mine in &self.mines {
            hasher.write_i32(mine.pos.x);
            hasher.write_i32(mine.pos.y);
            hasher.write_u8(mine.owner);
            hasher.write_u32(mine.arm_ticks);
            match mine.fuse {
                Some(fuse) => {
                    hasher.write_u8(1);
                    hasher.write_u32(fuse);
                }
                None => hasher.write_u8(0),
            }
        }
        hasher.write_u32(self.crates.len() as u32);
        for supply in &self.crates {
            hasher.write_i32(supply.pos.x);
            hasher.write_i32(supply.pos.y);
            hasher.write_u8(match supply.kind {
                CrateKind::Health => HEALTH_CRATE_CODE,
                CrateKind::Ammo(weapon) => weapon.index() as u8,
            });
            hasher.write_u32(supply.fall_clock);
            hasher.write_u8(u8::from(supply.grounded));
        }
        hasher.write_u32(self.turns_played);
        hasher.write_i32(self.lava_level);
        hasher.write_u8(self.season.map_or(u8::MAX, |season| season.index() as u8));
        hasher.write_u32(self.flyovers.len() as u32);
        for flyover in &self.flyovers {
            write_flyover(hasher, flyover);
        }
        hasher.write_u32(self.walkers.len() as u32);
        for walker in &self.walkers {
            hasher.write_u8(walker.owner);
            write_unit(hasher, &walker.body);
            hasher.write_u32(walker.ticks_left);
            hasher.write_u32(walker.stuck);
            hasher.write_u8(walker.kind as u8);
        }
    }

    fn write_vehicles(&self, hasher: &mut StateHasher) {
        if self.vehicles.is_empty() && !self.boarded && !self.left {
            return;
        }
        hasher.write_u32(self.vehicles.len() as u32);
        for vehicle in &self.vehicles {
            write_vehicle(hasher, vehicle);
        }
        hasher.write_u8(u8::from(self.boarded));
        hasher.write_u8(u8::from(self.left));
    }

    fn write_buildings(&self, hasher: &mut StateHasher) {
        if self.buildings.is_empty() {
            return;
        }
        hasher.write_u32(self.buildings.len() as u32);
        for building in &self.buildings {
            write_building(hasher, building);
        }
    }

    fn write_time_split(&self, hasher: &mut StateHasher) {
        match &self.time_split {
            Some(split) => {
                hasher.write_u8(1);
                hasher.write_u8(split.owner);
                hasher.write_u8(split.stage as u8);
                hasher.write_u8(split.shown);
                hasher.write_u8(split.forfeited);
                hasher.write_u64(split.sum);
            }
            None => hasher.write_u8(0),
        }
    }

    pub fn save(&self) -> Vec<u8> {
        let _save = sf_profile::span(Name::Save);
        let bytes =
            postcard::to_extend(self, vec![SAVE_VERSION]).unwrap_or_else(|_| vec![SAVE_VERSION]);
        sf_profile::counter(Name::SavedBytes, bytes.len() as u32);
        bytes
    }

    fn parse(data: &[u8]) -> Result<(Game, &[u8]), LoadError> {
        let (&version, body) = data.split_first().ok_or(LoadError::Corrupt)?;
        if version != SAVE_VERSION {
            return Err(LoadError::BadVersion(version));
        }
        postcard::take_from_bytes::<Game>(body).map_err(|_| LoadError::Corrupt)
    }

    pub fn load(data: &[u8]) -> Result<Game, LoadError> {
        let _load = sf_profile::span(Name::Load);
        sf_profile::counter(Name::SavedBytes, data.len() as u32);
        let (mut game, rest) = Game::parse(data)?;
        let seed = game.world.seed();
        game.scene = MapScene::scan(&game.world, seed).with_bridge(mapgen::bridge_parts(
            &game.settings,
            &game.world,
            seed,
        ));
        if !rest.is_empty() || !game.is_consistent() {
            return Err(LoadError::Corrupt);
        }
        Ok(game)
    }

    pub fn winner(&self) -> Option<u8> {
        if self.phase == Phase::MatchOver {
            self.leader()
        } else {
            None
        }
    }

    fn flyovers_consistent(&self) -> bool {
        let columns = -PLANE_MARGIN..=self.world.width() + PLANE_MARGIN;
        let span = self.world.width() + 2 * PLANE_MARGIN;
        let travelled = -span..=2 * span;
        self.flyovers.iter().all(|flyover| {
            flyover.started <= self.tick
                && travelled.contains(&flyover.slow_from)
                && travelled.contains(&flyover.slow_to)
                && flyover.slow_from <= flyover.slow_to
                && flyover
                    .released_at
                    .is_none_or(|at| (flyover.started..=self.tick).contains(&at))
                && flyover.cargo.iter().all(|item| match *item {
                    Cargo::Unit(id) => usize::from(id) < self.units.len(),
                    Cargo::Crate { x, .. }
                    | Cargo::Missile { x }
                    | Cargo::Atomic { x }
                    | Cargo::Napalm { x } => columns.contains(&x),
                    Cargo::Vehicle { kind, x } => {
                        (0..=self.world.width() - kind.size().0).contains(&x)
                    }
                })
        })
    }

    fn owners_consistent(&self) -> bool {
        let known = |id: u8| usize::from(id) < self.units.len();
        self.mines.iter().all(|mine| known(mine.owner))
            && self
                .projectiles
                .iter()
                .all(|projectile| known(projectile.owner))
            && self.flyovers.iter().all(|flyover| match flyover.kind {
                FlyoverKind::Strike { owner } | FlyoverKind::Bomber { owner } => known(owner),
                FlyoverKind::Transport | FlyoverKind::Supply | FlyoverKind::Hauler => true,
            })
    }

    fn shards_consistent(&self) -> bool {
        self.projectiles
            .iter()
            .all(|projectile| match projectile.load {
                Load::Weapon => true,
                Load::Shard => {
                    projectile.weapon == WeaponKind::FragGrenade && projectile.fuse.is_none()
                }
                Load::Banana => {
                    projectile.weapon == WeaponKind::Banana && projectile.fuse.is_none()
                }
                Load::Shell | Load::Bullet => projectile.fuse.is_none(),
                Load::Cruise(_) => {
                    projectile.weapon == WeaponKind::HomingMissile
                        && projectile.homing.is_some()
                        && projectile.fuse.is_none()
                }
                Load::Girder(_) => {
                    projectile.weapon == WeaponKind::Girder
                        && projectile.homing.is_some()
                        && projectile
                            .fuse
                            .is_some_and(|fuse| (1..=GIRDER_LAST_FUSE).contains(&fuse))
                }
                Load::Kit(Kit::Building(kind, _)) => {
                    projectile.weapon.behavior() == Behavior::Build(kind)
                        && projectile.homing.is_some()
                        && projectile
                            .fuse
                            .is_some_and(|fuse| (1..=GIRDER_MAX_FLIGHT_TICKS).contains(&fuse))
                }
                Load::Kit(Kit::Stairs(_)) => {
                    projectile.weapon == WeaponKind::Stairs
                        && projectile.homing.is_some()
                        && projectile
                            .fuse
                            .is_some_and(|fuse| (1..=STAIRS_LAST_FUSE).contains(&fuse))
                }
            })
    }

    fn homing_consistent(&self) -> bool {
        self.projectiles.iter().all(|projectile| {
            projectile.homing.is_none_or(|target| {
                let missile = projectile.weapon == WeaponKind::HomingMissile
                    && projectile.load == Load::Weapon
                    && projectile.fuse.is_none();
                let lobbed = matches!(projectile.load, Load::Girder(_) | Load::Kit(_));
                let cruise = matches!(projectile.load, Load::Cruise(_));
                (missile || lobbed || cruise) && self.world.in_bounds(target.x, target.y)
            })
        })
    }

    fn drill_consistent(&self) -> bool {
        let mut drilling = self
            .units
            .iter()
            .filter(|unit| unit.motion == Motion::Drilling)
            .map(|unit| unit.id);
        match self.drill {
            Some(drill) if drill.idle > 0 => {
                self.phase == Phase::Retreat
                    && self.active_unit == Some(drill.unit)
                    && usize::from(drill.unit) < self.units.len()
                    && (-1..=1).contains(&drill.dx)
                    && (-1..=1).contains(&drill.dy)
                    && drill.idle <= DRILL_IDLE_TICKS
                    && drilling.next().is_none()
            }
            Some(drill) => {
                self.phase == Phase::Retreat
                    && self.active_unit == Some(drill.unit)
                    && (-1..=1).contains(&drill.dx)
                    && (-1..=1).contains(&drill.dy)
                    && drilling.eq([drill.unit])
            }
            None => drilling.next().is_none(),
        }
    }

    fn rope_consistent(&self) -> bool {
        let mut roped = self
            .units
            .iter()
            .filter(|unit| unit.motion == Motion::Roped)
            .map(|unit| unit.id);
        let inside = |cell: IVec2| self.world.in_bounds(cell.x, cell.y);
        match &self.rope {
            Some(rope) => {
                matches!(self.phase, Phase::Action | Phase::Retreat)
                    && self.active_unit == Some(rope.unit)
                    && (1..=ROPE_MAX_ANCHORS).contains(&rope.anchors.len())
                    && rope.anchors.iter().all(|anchor| {
                        inside(anchor.cell)
                            && inside(anchor.hook)
                            && (-1..=1).contains(&anchor.side)
                    })
                    && (Fx::ZERO..=ROPE_MAX).contains(&rope.length)
                    && roped.eq([rope.unit])
            }
            None => roped.next().is_none(),
        }
    }

    fn walkers_consistent(&self) -> bool {
        let known = |id: u8| usize::from(id) < self.units.len();
        self.walkers.len() <= MAX_WALKERS
            && self.walkers.iter().all(|walker| {
                let body = &walker.body;
                self.units
                    .get(usize::from(walker.owner))
                    .is_some_and(|owner| body.player == owner.player)
                    && body.id == walker.owner
                    && !body.shielded
                    && walker.ticks_left <= walker.kind.max_ticks()
                    && walker.stuck <= walker.kind.max_ticks()
                    && !matches!(
                        body.motion,
                        Motion::Aboard | Motion::Drilling | Motion::Roped | Motion::Driving
                    )
                    && body.last_attacker.is_none_or(known)
            })
    }

    fn counters_consistent(&self) -> bool {
        self.tick <= MAX_TICK
            && self.world.tick() <= MAX_TICK
            && [
                self.phase_elapsed,
                self.phase_limit,
                self.round,
                self.drawn_rounds,
                self.turns_played,
            ]
            .into_iter()
            .all(|counter| counter <= MAX_COUNTER)
            && self.calm <= CALM_TICKS
            && (0..=self.world.height()).contains(&self.lava_level)
            && self
                .units
                .iter()
                .all(|unit| unit.shocked_ticks <= SHOCK_TICKS)
    }

    fn time_split_consistent(&self) -> bool {
        let choosing = self
            .time_split
            .as_ref()
            .is_some_and(|split| split.stage == TimeStage::Choice);
        if (self.phase == Phase::TimeChoice) != choosing {
            return false;
        }
        let Some(split) = &self.time_split else {
            return true;
        };
        usize::from(split.owner) < self.units.len()
            && self.active_unit == Some(split.owner)
            && split.shown <= 1
            && (split.stage == TimeStage::Choice || split.shown == 0)
            && u32::from(split.forfeited) >> self.player_count == 0
            && (choosing || matches!(self.phase, Phase::Action | Phase::Retreat | Phase::Resolve))
            && split.forfeited & (1 << self.units[usize::from(split.owner)].player) == 0
            && self
                .units
                .iter()
                .all(|unit| !unit.alive || split.forfeited & (1 << unit.player) == 0)
            && load_frozen(&split.stored).is_some_and(|past| {
                past.phase
                    == match split.stage {
                        TimeStage::First => Phase::Action,
                        TimeStage::Second | TimeStage::Choice => Phase::Resolve,
                    }
                    && past.tick <= self.tick
                    && past.round == self.round
                    && past.settings == self.settings
                    && past.player_count == self.player_count
                    && past.units.len() == self.units.len()
                    && past.world.width() == self.world.width()
                    && past.world.height() == self.world.height()
                    && past.active_unit == self.active_unit
                    && past.checksum() == split.sum
            })
    }

    fn is_consistent(&self) -> bool {
        let per_player = usize::from(self.settings.units_per_player);
        let total = self.player_count * per_player;
        let players = self.player_count;
        let units_valid = self.units.is_empty()
            || (self.units.len() == total
                && self.units.iter().enumerate().all(|(index, unit)| {
                    usize::from(unit.id) == index && usize::from(unit.player) == index / per_player
                }));
        self.settings == self.settings.sanitized()
            && (2..=usize::from(self.settings.max_players)).contains(&players)
            && self.ammo.len() == total
            && self.scores.len() == players
            && self.last_slots.len() == players
            && self.player_weapons.len() == players
            && units_valid
            && self.units.iter().all(|unit| {
                unit.last_attacker
                    .is_none_or(|id| usize::from(id) < self.units.len())
                    && (unit.alive || !unit.shielded)
            })
            && self.active_player.is_none_or(|p| usize::from(p) < players)
            && self.last_player.is_none_or(|p| usize::from(p) < players)
            && self.counters_consistent()
            && self.flyovers_consistent()
            && self.owners_consistent()
            && self.shards_consistent()
            && self.homing_consistent()
            && self.drill_consistent()
            && self.rope_consistent()
            && self.walkers_consistent()
            && self.vehicles_consistent()
            && self.buildings_consistent()
            && self.hunts_consistent()
            && self
                .active_unit
                .is_none_or(|id| usize::from(id) < self.units.len())
            && self
                .last_slots
                .iter()
                .all(|slot| slot.is_none_or(|s| usize::from(s) < per_player))
            && self.time_split_consistent()
    }
}

pub(crate) fn load_frozen(stored: &[u8]) -> Option<Game> {
    let prefix = stored.first_chunk::<4>()?;
    if u32::from_le_bytes(*prefix) as usize > MAX_FROZEN {
        return None;
    }
    let bytes = lz4_flex::decompress_size_prepended(stored).ok()?;
    let (past, rest) = Game::parse(&bytes).ok()?;
    if past.time_split.is_some() || !rest.is_empty() || !past.is_consistent() {
        return None;
    }
    Some(past)
}

fn write_option_u8(hasher: &mut StateHasher, value: Option<u8>) {
    match value {
        Some(value) => {
            hasher.write_u8(1);
            hasher.write_u8(value);
        }
        None => hasher.write_u8(0),
    }
}

fn write_fx(hasher: &mut StateHasher, value: Fx) {
    hasher.write_i32(value.raw());
}

fn write_vec(hasher: &mut StateHasher, value: FxVec2) {
    write_fx(hasher, value.x);
    write_fx(hasher, value.y);
}

fn write_unit(hasher: &mut StateHasher, unit: &Unit) {
    hasher.write_u8(unit.id);
    hasher.write_u8(unit.player);
    write_vec(hasher, unit.pos);
    write_vec(hasher, unit.vel);
    hasher.write_i32(unit.hp);
    hasher.write_u8(u8::from(unit.alive));
    hasher.write_u8(match unit.facing {
        Facing::Left => 0,
        Facing::Right => 1,
    });
    hasher.write_u8(match unit.motion {
        Motion::Grounded => 0,
        Motion::Airborne => 1,
        Motion::Parachute => 2,
        Motion::Climbing => 3,
        Motion::Aboard => 4,
        Motion::Drilling => 5,
        Motion::Roped => 6,
        Motion::Driving => 7,
    });
    hasher.write_i32(unit.aim_degrees);
    hasher.write_u32(unit.walk_clock);
    hasher.write_u32(unit.hazard_clock);
    hasher.write_u32(unit.sink_ticks);
    hasher.write_u32(unit.burning_ticks);
    hasher.write_u32(unit.escape_clock);
    hasher.write_i32(unit.watched_hp);
    hasher.write_u8(u8::from(unit.at_surface));
    hasher.write_u32(unit.outside_clock);
    hasher.write_u8(unit.air_jumps);
    write_option_u8(hasher, unit.last_attacker);
    hasher.write_u32(unit.buried_ticks);
    hasher.write_u8(u8::from(unit.shielded));
    hasher.write_u32(unit.shocked_ticks);
}

fn write_vehicle(hasher: &mut StateHasher, vehicle: &Vehicle) {
    hasher.write_u8(vehicle.id);
    hasher.write_u8(vehicle.kind as u8);
    write_vec(hasher, vehicle.pos);
    write_vec(hasher, vehicle.vel);
    hasher.write_u8(match vehicle.facing {
        Facing::Left => 0,
        Facing::Right => 1,
    });
    hasher.write_u8(vehicle.motion as u8);
    hasher.write_i32(vehicle.hp);
    write_option_u8(hasher, vehicle.driver);
    hasher.write_i32(vehicle.aim_tenths);
    hasher.write_u8(vehicle.aim_held);
    hasher.write_u32(vehicle.clock);
    hasher.write_u8(vehicle.rounds);
    hasher.write_u32(vehicle.under.len() as u32);
    for &unit in &vehicle.under {
        hasher.write_u8(unit);
    }
}

fn write_building(hasher: &mut StateHasher, building: &Building) {
    hasher.write_u8(building.id);
    hasher.write_u8(building_code(building.kind));
    hasher.write_u8(building.owner);
    hasher.write_i32(building.pos.x);
    hasher.write_i32(building.pos.y);
    hasher.write_u8(facing_code(building.facing));
    hasher.write_i32(building.hp);
    hasher.write_u16(building.charges);
    hasher.write_u8(building.turns_left);
    hasher.write_u32(building.clock);
    hasher.write_u32(building.alert);
    hasher.write_u8(u8::from(building.grounded));
    hasher.write_u32(building.struck.len() as u32);
    for &unit in &building.struck {
        hasher.write_u8(unit);
    }
    match building.aim {
        Some(at) => {
            hasher.write_u8(1);
            hasher.write_i32(at.x);
            hasher.write_i32(at.y);
        }
        None => hasher.write_u8(0),
    }
    hasher.write_u32(building.charge);
    hasher.write_u32(building.shots.len() as u32);
    for shot in &building.shots {
        let (code, prey) = match shot.prey {
            Prey::Unit(id) => (0, id),
            Prey::Vehicle(id) => (1, id),
        };
        hasher.write_u8(code);
        hasher.write_u8(prey);
        hasher.write_u32(shot.ticks);
        hasher.write_u32(shot.flight);
    }
}

fn building_code(kind: BuildingKind) -> u8 {
    kind as u8
}

fn facing_code(facing: Facing) -> u8 {
    match facing {
        Facing::Left => 0,
        Facing::Right => 1,
    }
}

fn write_flyover(hasher: &mut StateHasher, flyover: &Flyover) {
    match flyover.kind {
        FlyoverKind::Transport => hasher.write_u8(0),
        FlyoverKind::Supply => hasher.write_u8(1),
        FlyoverKind::Strike { owner } => {
            hasher.write_u8(2);
            hasher.write_u8(owner);
        }
        FlyoverKind::Bomber { owner } => {
            hasher.write_u8(3);
            hasher.write_u8(owner);
        }
        FlyoverKind::Hauler => hasher.write_u8(4),
    }
    hasher.write_u64(flyover.started);
    hasher.write_u8(u8::from(flyover.from_left));
    hasher.write_i32(flyover.slow_from);
    hasher.write_i32(flyover.slow_to);
    hasher.write_u32(flyover.cargo.len() as u32);
    for item in &flyover.cargo {
        match *item {
            Cargo::Unit(id) => {
                hasher.write_u8(0);
                hasher.write_u8(id);
            }
            Cargo::Crate { kind, x } => {
                hasher.write_u8(1);
                hasher.write_u8(match kind {
                    CrateKind::Health => HEALTH_CRATE_CODE,
                    CrateKind::Ammo(weapon) => weapon.index() as u8,
                });
                hasher.write_i32(x);
            }
            Cargo::Missile { x } => {
                hasher.write_u8(2);
                hasher.write_i32(x);
            }
            Cargo::Napalm { x } => {
                hasher.write_u8(5);
                hasher.write_i32(x);
            }
            Cargo::Atomic { x } => {
                hasher.write_u8(3);
                hasher.write_i32(x);
            }
            Cargo::Vehicle { kind, x } => {
                hasher.write_u8(4);
                hasher.write_u8(kind as u8);
                hasher.write_i32(x);
            }
        }
    }
    match flyover.released_at {
        Some(at) => {
            hasher.write_u8(1);
            hasher.write_u64(at);
        }
        None => hasher.write_u8(0),
    }
}

fn write_projectile(hasher: &mut StateHasher, projectile: &Projectile) {
    hasher.write_u8(projectile.weapon.index() as u8);
    hasher.write_u8(projectile.owner);
    write_vec(hasher, projectile.pos);
    write_vec(hasher, projectile.vel);
    hasher.write_u32(projectile.age);
    match projectile.fuse {
        Some(fuse) => {
            hasher.write_u8(1);
            hasher.write_u32(fuse);
        }
        None => hasher.write_u8(0),
    }
    write_load(hasher, projectile.load);
    if let Some(target) = projectile.homing {
        hasher.write_i32(target.x);
        hasher.write_i32(target.y);
    }
    if let Some(hunt) = projectile.hunted {
        hasher.write_u8(hunt.building);
        hasher.write_u32(hunt.ticks);
    }
}

fn write_load(hasher: &mut StateHasher, load: Load) {
    match load {
        Load::Weapon => hasher.write_u8(0),
        Load::Shard => hasher.write_u8(1),
        Load::Shell => hasher.write_u8(2),
        Load::Bullet => hasher.write_u8(3),
        Load::Banana => hasher.write_u8(4),
        Load::Cruise(vehicle) => {
            hasher.write_u8(8);
            hasher.write_u8(vehicle);
        }
        Load::Girder(lean) => {
            hasher.write_u8(5);
            hasher.write_u8(lean as u8);
        }
        Load::Kit(Kit::Stairs(facing)) => {
            hasher.write_u8(6);
            hasher.write_u8(facing_code(facing));
        }
        Load::Kit(Kit::Building(kind, facing)) => {
            hasher.write_u8(7);
            hasher.write_u8(building_code(kind));
            hasher.write_u8(facing_code(facing));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::GIRDER_LAST_FUSE;
    use crate::flyover::{Cargo, FlyoverKind};
    use crate::objects::CrateKind;
    use crate::projectile::{GirderLean, Load, Projectile};
    use crate::tuning::{BORE_BITES, BORE_CLOCK, CALM_TICKS, VERTICAL_DEGREES};
    use crate::tuning::{
        BULLET_TICKS, CLONE_MAX_TICKS, DRILL_IDLE_TICKS, HELICOPTER_ROUNDS, MAX_WALKERS,
        PLANE_MARGIN, ROPE_MAX, ROPE_MAX_ANCHORS, TANK_AIM_MAX, TANK_FINE_TICKS,
        TANK_TICKS_PER_CELL, VEHICLE_HP,
    };
    use crate::{
        Anchor, Drill, Game, GameSettings, LoadError, Motion, Phase, Rope, TimeSplit, TimeStage,
        Unit, Vehicle, VehicleKind, VehicleMotion, Walker, WalkerKind, WeaponKind,
    };
    use sf_core::{Fx, IVec2};
    use sf_sim::World;

    fn manned_game() -> Game {
        let mut game = Game::new(GameSettings::default(), 2, &World::new(480, 270, 11), 3);
        for id in 0..4 {
            game.units
                .push(Unit::new(id, id / 2, Default::default(), 100));
        }
        game
    }

    fn unknown_unit(game: &Game) -> u8 {
        game.units.len() as u8
    }

    fn assert_corrupt(game: &Game) {
        assert_eq!(Game::load(&game.save()).err(), Some(LoadError::Corrupt));
    }

    fn parked_game() -> Game {
        let mut game = manned_game();
        for x in [100, 200] {
            game.spawn_vehicle(VehicleKind::Tank, IVec2 { x, y: 100 });
        }
        game.units[0].motion = Motion::Driving;
        game.vehicles[0].driver = Some(0);
        game
    }

    #[test]
    fn load_rejects_broken_vehicles() {
        let changes: [fn(&mut Game); 25] = [
            |game| game.vehicles[0].driver = Some(unknown_unit(game)),
            |game| game.units[0].alive = false,
            |game| game.vehicles[1].driver = Some(0),
            |game| game.units[1].motion = Motion::Driving,
            |game| game.vehicles[0].driver = None,
            |game| game.vehicles[1].pos.x = Fx::from_int(-1),
            |game| game.vehicles[1].pos.x = Fx::from_raw(i32::MAX),
            |game| game.vehicles[1].pos.y = Fx::from_int(game.world.height()),
            |game| game.vehicles[1].aim_tenths = i32::MAX,
            |game| game.vehicles[1].aim_tenths = TANK_AIM_MAX * 10 + 1,
            |game| game.vehicles[1].aim_held = TANK_FINE_TICKS + 1,
            |game| game.vehicles[1].under = vec![unknown_unit(game)],
            |game| game.vehicles[1].under = vec![1, 1],
            |game| game.vehicles[1].hp = VEHICLE_HP + 1,
            |game| game.vehicles[1].hp = -1,
            |game| game.vehicles[1].vel.y = Fx::from_raw(i32::MAX),
            |game| game.vehicles[1].id = game.vehicles[0].id,
            |game| game.vehicles[0].motion = VehicleMotion::Flying,
            |game| game.vehicles[0].motion = VehicleMotion::Landing,
            |game| game.vehicles[1].clock = TANK_TICKS_PER_CELL,
            |game| game.vehicles[1].rounds = 1,
            |game| {
                game.vehicles[1].kind = VehicleKind::Helicopter;
                game.vehicles[1].motion = VehicleMotion::Flying;
            },
            |game| {
                game.vehicles[1].kind = VehicleKind::Helicopter;
                game.vehicles[1].clock = BULLET_TICKS + 1;
            },
            |game| {
                game.vehicles[1].kind = VehicleKind::Helicopter;
                game.vehicles[1].rounds = HELICOPTER_ROUNDS + 1;
            },
            |game| {
                let extra = game.vehicles[1].clone();
                for id in [7, 8] {
                    game.vehicles.push(Vehicle {
                        id,
                        ..extra.clone()
                    });
                }
            },
        ];
        let game = parked_game();
        assert!(Game::load(&game.save()).is_ok());
        for change in changes {
            let mut changed = game.clone();
            change(&mut changed);
            assert_corrupt(&changed);
        }
    }

    #[test]
    fn load_rejects_broken_borers() {
        let changes: [fn(&mut Game); 6] = [
            |game| game.vehicles[1].clock = BORE_CLOCK,
            |game| game.vehicles[1].rounds = BORE_BITES + 1,
            |game| game.vehicles[1].aim_held = 2,
            |game| game.vehicles[1].aim_tenths = 10,
            |game| game.vehicles[1].aim_tenths = VERTICAL_DEGREES * 15,
            |game| game.vehicles[1].motion = VehicleMotion::Flying,
        ];
        let mut game = parked_game();
        game.vehicles[1].kind = VehicleKind::Borer;
        assert!(Game::load(&game.save()).is_ok());
        for change in changes {
            let mut changed = game.clone();
            change(&mut changed);
            assert_corrupt(&changed);
        }
    }

    #[test]
    fn load_rejects_a_hauler_heading_off_the_map() {
        let mut game = manned_game();
        let kind = VehicleKind::Tank;
        game.launch_flyover(
            FlyoverKind::Hauler,
            true,
            vec![Cargo::Vehicle { kind, x: 50 }],
        );
        assert!(Game::load(&game.save()).is_ok());
        for x in [-1, game.world.width() - 10, i32::MAX] {
            game.flyovers[0].cargo = vec![Cargo::Vehicle { kind, x }];
            assert_corrupt(&game);
        }
    }

    #[test]
    fn load_rejects_extreme_counters() {
        let changes: [fn(&mut Game); 9] = [
            |game| game.tick = u64::MAX,
            |game| game.phase_elapsed = u32::MAX,
            |game| game.phase_limit = u32::MAX,
            |game| game.round = u32::MAX,
            |game| game.drawn_rounds = u32::MAX,
            |game| game.turns_played = u32::MAX,
            |game| game.lava_level = i32::MIN,
            |game| game.lava_level = -1,
            |game| game.lava_level = game.world.height() + 1,
        ];
        for change in changes {
            let mut game = manned_game();
            assert!(Game::load(&game.save()).is_ok());
            change(&mut game);
            assert_corrupt(&game);
        }
    }

    #[test]
    fn load_rejects_a_pause_longer_than_the_turn_waits() {
        let mut game = manned_game();
        game.calm = CALM_TICKS;
        assert!(Game::load(&game.save()).is_ok());
        game.calm = CALM_TICKS + 1;
        assert_corrupt(&game);
    }

    #[test]
    fn load_accepts_the_lava_from_empty_to_full() {
        let mut game = manned_game();
        for level in [0, 4, game.world.height()] {
            game.lava_level = level;
            assert!(Game::load(&game.save()).is_ok(), "level {level}");
        }
    }

    #[test]
    fn load_rejects_an_unknown_attacker() {
        let mut game = manned_game();
        assert!(Game::load(&game.save()).is_ok());
        game.units[0].last_attacker = Some(unknown_unit(&game));
        assert_corrupt(&game);
    }

    #[test]
    fn load_rejects_an_unknown_mine_owner() {
        let mut game = manned_game();
        game.place_mine(IVec2::default(), unknown_unit(&game) - 1);
        assert!(Game::load(&game.save()).is_ok());
        game.mines[0].owner = unknown_unit(&game);
        assert_corrupt(&game);
    }

    #[test]
    fn load_rejects_an_unknown_projectile_owner() {
        let mut game = manned_game();
        game.projectiles.push(Projectile {
            weapon: WeaponKind::Rocket,
            owner: unknown_unit(&game) - 1,
            pos: Default::default(),
            vel: Default::default(),
            age: 0,
            fuse: None,
            load: Load::Weapon,
            homing: None,
            hunted: None,
        });
        assert!(Game::load(&game.save()).is_ok());
        game.projectiles[0].owner = unknown_unit(&game);
        assert_corrupt(&game);
    }

    #[test]
    fn load_rejects_an_impossible_shard() {
        let mut game = manned_game();
        game.projectiles.push(Projectile {
            weapon: WeaponKind::FragGrenade,
            owner: 0,
            pos: Default::default(),
            vel: Default::default(),
            age: 0,
            fuse: None,
            load: Load::Shard,
            homing: None,
            hunted: None,
        });
        assert!(Game::load(&game.save()).is_ok());
        let mut armed = game.clone();
        armed.projectiles[0].fuse = Some(10);
        assert_corrupt(&armed);
        game.projectiles[0].weapon = WeaponKind::Rocket;
        assert_corrupt(&game);
    }

    #[test]
    fn load_rejects_an_unknown_strike_owner() {
        let mut game = manned_game();
        let owner = unknown_unit(&game) - 1;
        game.launch_flyover(
            FlyoverKind::Strike { owner },
            true,
            vec![Cargo::Missile { x: 0 }],
        );
        assert!(Game::load(&game.save()).is_ok());
        game.flyovers[0].kind = FlyoverKind::Strike {
            owner: unknown_unit(&game),
        };
        assert_corrupt(&game);
    }

    fn bombing_game() -> Game {
        let mut game = manned_game();
        game.tick = 10;
        game.launch_flyover(
            FlyoverKind::Bomber { owner: 0 },
            true,
            vec![Cargo::Atomic { x: 0 }],
        );
        assert!(Game::load(&game.save()).is_ok());
        game
    }

    #[test]
    fn load_rejects_a_plane_from_the_future() {
        let mut game = bombing_game();
        game.flyovers[0].started = game.tick + 1;
        assert_corrupt(&game);
    }

    #[test]
    fn load_rejects_an_impossible_release() {
        let mut game = bombing_game();
        for at in [game.flyovers[0].started, game.tick] {
            game.flyovers[0].released_at = Some(at);
            assert!(Game::load(&game.save()).is_ok());
        }
        game.tick = 20;
        for at in [9, 21] {
            game.flyovers[0].released_at = Some(at);
            assert_corrupt(&game);
        }
    }

    #[test]
    fn load_rejects_cargo_far_outside() {
        let mut game = bombing_game();
        let width = game.world.width();
        let kind = CrateKind::Health;
        let cargoes: [fn(CrateKind, i32) -> Cargo; 3] = [
            |_, x| Cargo::Atomic { x },
            |_, x| Cargo::Missile { x },
            |kind, x| Cargo::Crate { kind, x },
        ];
        for cargo in cargoes {
            for x in [-PLANE_MARGIN, width + PLANE_MARGIN] {
                game.flyovers[0].cargo = vec![cargo(kind, x)];
                assert!(Game::load(&game.save()).is_ok(), "{x}");
            }
            for x in [-PLANE_MARGIN - 1, width + PLANE_MARGIN + 1] {
                game.flyovers[0].cargo = vec![cargo(kind, x)];
                assert_corrupt(&game);
            }
        }
    }

    #[test]
    fn load_rejects_an_unknown_bomber_owner() {
        let mut game = bombing_game();
        game.flyovers[0].kind = FlyoverKind::Bomber {
            owner: unknown_unit(&game),
        };
        assert_corrupt(&game);
    }

    #[test]
    fn load_rejects_an_inventory_table_of_the_wrong_length() {
        let game = manned_game();
        for length in [2, 3, 5] {
            let mut changed = game.clone();
            changed.ammo.resize(length, changed.ammo[0]);
            assert_corrupt(&changed);
        }
    }

    #[test]
    fn load_rejects_remembered_weapons_of_the_wrong_length() {
        let game = manned_game();
        for length in [0, 1, 3] {
            let mut changed = game.clone();
            changed.player_weapons.resize(length, WeaponKind::Rocket);
            assert_corrupt(&changed);
        }
    }

    #[test]
    fn the_checksum_covers_the_remembered_weapons() {
        let game = manned_game();
        for player in 0..2 {
            let mut changed = game.clone();
            changed.player_weapons[player] = WeaponKind::Grenade;
            assert_ne!(changed.checksum(), game.checksum());
        }
    }

    fn drilling_game() -> Game {
        let mut game = manned_game();
        game.phase = Phase::Retreat;
        game.active_unit = Some(0);
        game.drill = Some(Drill {
            unit: 0,
            dx: 1,
            dy: -1,
            idle: 0,
        });
        game.units[0].motion = Motion::Drilling;
        assert!(Game::load(&game.save()).is_ok());
        game
    }

    #[test]
    fn load_rejects_a_drill_without_a_drilling_unit() {
        let game = drilling_game();
        let changes: [fn(&mut Game); 7] = [
            |game| game.units[0].motion = Motion::Airborne,
            |game| game.units[1].motion = Motion::Drilling,
            |game| {
                game.units[0].motion = Motion::Airborne;
                game.drill = Some(Drill {
                    unit: 0,
                    dx: 0,
                    dy: 0,
                    idle: DRILL_IDLE_TICKS + 1,
                })
            },
            |game| game.phase = Phase::Action,
            |game| game.active_unit = Some(1),
            |game| {
                game.drill = Some(Drill {
                    unit: 0,
                    dx: 2,
                    dy: 0,
                    idle: 0,
                })
            },
            |game| {
                game.drill = Some(Drill {
                    unit: 0,
                    dx: 0,
                    dy: -2,
                    idle: 0,
                })
            },
        ];
        for change in changes {
            let mut changed = game.clone();
            change(&mut changed);
            assert_corrupt(&changed);
        }
    }

    #[test]
    fn load_rejects_a_drilling_unit_without_a_drill() {
        let mut game = drilling_game();
        game.drill = None;
        assert_corrupt(&game);
    }

    fn roped_game() -> Game {
        let mut game = manned_game();
        game.phase = Phase::Action;
        game.active_unit = Some(0);
        game.rope = Some(Rope {
            unit: 0,
            anchors: vec![Anchor {
                cell: IVec2 { x: 10, y: 11 },
                hook: IVec2 { x: 10, y: 10 },
                side: 0,
            }],
            length: ROPE_MAX,
        });
        game.units[0].motion = Motion::Roped;
        assert!(Game::load(&game.save()).is_ok());
        game
    }

    fn roped(game: &mut Game) -> &mut Rope {
        game.rope.as_mut().expect("rope")
    }

    #[test]
    fn load_rejects_an_impossible_rope() {
        let game = roped_game();
        let changes: [fn(&mut Game); 12] = [
            |game| game.units[0].motion = Motion::Airborne,
            |game| game.units[1].motion = Motion::Roped,
            |game| game.phase = Phase::Resolve,
            |game| game.active_unit = Some(1),
            |game| roped(game).unit = 1,
            |game| roped(game).anchors.clear(),
            |game| {
                let anchor = roped(game).anchors[0];
                roped(game).anchors = vec![anchor; ROPE_MAX_ANCHORS + 1];
            },
            |game| roped(game).anchors[0].cell.x = -1,
            |game| roped(game).anchors[0].hook.y = 270,
            |game| roped(game).anchors[0].side = 2,
            |game| roped(game).length = ROPE_MAX + Fx::ONE,
            |game| roped(game).length = -Fx::ONE,
        ];
        for (number, change) in changes.into_iter().enumerate() {
            let mut changed = game.clone();
            change(&mut changed);
            assert_eq!(
                Game::load(&changed.save()).err(),
                Some(LoadError::Corrupt),
                "{number}"
            );
        }
    }

    #[test]
    fn load_rejects_a_roped_unit_without_a_rope() {
        let mut game = roped_game();
        game.rope = None;
        assert_corrupt(&game);
    }

    #[test]
    fn the_checksum_covers_the_rope() {
        let game = roped_game();
        let changes: [fn(&mut Game); 8] = [
            |game| game.rope = None,
            |game| roped(game).unit = 1,
            |game| roped(game).length = Fx::ONE,
            |game| {
                let anchor = roped(game).anchors[0];
                roped(game).anchors.push(anchor);
            },
            |game| roped(game).anchors[0].cell.x += 1,
            |game| roped(game).anchors[0].cell.y += 1,
            |game| roped(game).anchors[0].hook.x += 1,
            |game| roped(game).anchors[0].side = 1,
        ];
        for change in changes {
            let mut changed = game.clone();
            change(&mut changed);
            assert_ne!(changed.checksum(), game.checksum());
        }
    }

    fn walker() -> Walker {
        let mut body = Unit::new(0, 0, Default::default(), 100);
        body.motion = Motion::Grounded;
        Walker {
            owner: 0,
            body,
            ticks_left: CLONE_MAX_TICKS,
            stuck: 3,
            kind: WalkerKind::Clone,
        }
    }

    fn walking_game() -> Game {
        let mut game = manned_game();
        game.walkers.push(walker());
        game
    }

    #[test]
    fn a_walker_survives_a_save() {
        let game = walking_game();
        let loaded = Game::load(&game.save()).expect("load");
        assert_eq!(loaded.walkers, game.walkers);
        assert_eq!(loaded.checksum(), game.checksum());
    }

    #[test]
    fn a_walker_keeps_its_kind_and_refuses_an_unknown_one() {
        let clone = walking_game();
        let mut sheep = clone.clone();
        sheep.walkers[0].kind = WalkerKind::Sheep;
        let mut bytes = sheep.save();
        let loaded = Game::load(&bytes).expect("sheep");
        assert_eq!(loaded.walkers[0].kind, WalkerKind::Sheep);
        let original = clone.save();
        let at = original
            .iter()
            .zip(&bytes)
            .position(|(a, b)| a != b)
            .expect("the kind byte");
        bytes[at] = 9;
        assert!(matches!(Game::load(&bytes), Err(LoadError::Corrupt)));
    }

    #[test]
    fn load_rejects_a_missile_aimed_off_the_map() {
        let mut game = manned_game();
        game.projectiles.push(Projectile {
            weapon: WeaponKind::HomingMissile,
            owner: 0,
            pos: Default::default(),
            vel: Default::default(),
            age: 0,
            fuse: None,
            load: Load::Weapon,
            homing: Some(IVec2 { x: 3, y: 4 }),
            hunted: None,
        });
        let loaded = Game::load(&game.save()).expect("missile");
        assert_eq!(loaded.projectiles, game.projectiles);
        for target in [
            IVec2 { x: -1, y: 4 },
            IVec2 {
                x: 3,
                y: game.world.height(),
            },
        ] {
            game.projectiles[0].homing = Some(target);
            assert_corrupt(&game);
        }
        game.projectiles[0].homing = Some(IVec2 { x: 3, y: 4 });
        game.projectiles[0].weapon = WeaponKind::Rocket;
        assert_corrupt(&game);
    }

    #[test]
    fn load_rejects_an_impossible_girder_ball() {
        let mut game = manned_game();
        game.projectiles.push(Projectile {
            weapon: WeaponKind::Girder,
            owner: 0,
            pos: Default::default(),
            vel: Default::default(),
            age: 0,
            fuse: Some(GIRDER_LAST_FUSE),
            load: Load::Girder(GirderLean::Flat),
            homing: Some(IVec2 { x: 3, y: 4 }),
            hunted: None,
        });
        Game::load(&game.save()).expect("girder ball");
        let changes: [fn(&mut Projectile); 7] = [
            |ball| ball.weapon = WeaponKind::Rocket,
            |ball| ball.homing = None,
            |ball| ball.homing = Some(IVec2 { x: -1, y: 4 }),
            |ball| ball.fuse = None,
            |ball| ball.fuse = Some(0),
            |ball| ball.fuse = Some(GIRDER_LAST_FUSE + 1),
            |ball| ball.load = Load::Weapon,
        ];
        for (number, change) in changes.into_iter().enumerate() {
            let mut changed = game.clone();
            change(&mut changed.projectiles[0]);
            assert_eq!(
                Game::load(&changed.save()).err(),
                Some(LoadError::Corrupt),
                "{number}"
            );
        }
        let mut leaning = game.clone();
        leaning.projectiles[0].load = Load::Girder(GirderLean::Upright);
        assert_ne!(leaning.checksum(), game.checksum());
    }

    #[test]
    fn load_rejects_an_impossible_walker() {
        let game = walking_game();
        let changes: [fn(&mut Game); 10] = [
            |game| {
                game.walkers[0].owner = 4;
                game.walkers[0].body.id = 4;
            },
            |game| game.walkers[0].ticks_left = CLONE_MAX_TICKS + 1,
            |game| game.walkers[0].body.id = 1,
            |game| game.walkers[0].body.player = 1,
            |game| game.walkers[0].body.motion = Motion::Aboard,
            |game| game.walkers[0].body.motion = Motion::Drilling,
            |game| game.walkers[0].body.motion = Motion::Roped,
            |game| game.walkers[0].body.last_attacker = Some(4),
            |game| game.walkers = vec![walker(); MAX_WALKERS + 1],
            |game| game.walkers[0].stuck = CLONE_MAX_TICKS + 1,
        ];
        for (number, change) in changes.into_iter().enumerate() {
            let mut changed = game.clone();
            change(&mut changed);
            assert_eq!(
                Game::load(&changed.save()).err(),
                Some(LoadError::Corrupt),
                "{number}"
            );
        }
    }

    #[test]
    fn checksum_covers_every_new_field() {
        let mut game = Game::new(GameSettings::default(), 2, &World::new(480, 270, 11), 3);
        game.units.push(Unit::new(0, 0, Default::default(), 100));
        game.projectiles.push(Projectile {
            weapon: WeaponKind::FragGrenade,
            owner: 0,
            pos: Default::default(),
            vel: Default::default(),
            age: 0,
            fuse: None,
            load: Load::Weapon,
            homing: None,
            hunted: None,
        });
        game.launch_flyover(FlyoverKind::Supply, true, Vec::new());
        game.walkers.push(walker());
        game.time_split = Some(TimeSplit {
            owner: 0,
            stage: TimeStage::First,
            shown: 0,
            forfeited: 0,
            stored: vec![1],
            sum: 2,
        });
        let changes: [fn(&mut Game); 19] = [
            |game| game.time_split = None,
            |game| split(game).owner = 1,
            |game| split(game).stage = TimeStage::Second,
            |game| split(game).shown = 1,
            |game| split(game).forfeited = 1,
            |game| split(game).sum = 3,
            |game| game.walkers.clear(),
            |game| game.walkers[0].owner = 1,
            |game| game.walkers[0].body.pos.x += Fx::ONE,
            |game| game.walkers[0].body.hp -= 1,
            |game| game.walkers[0].ticks_left -= 1,
            |game| game.walkers[0].stuck += 1,
            |game| {
                game.rope = Some(Rope {
                    unit: 0,
                    anchors: Vec::new(),
                    length: Fx::ZERO,
                })
            },
            |game| game.units[0].last_attacker = Some(0),
            |game| game.units[0].buried_ticks = 1,
            |game| game.units[0].shielded = true,
            |game| game.walkers[0].body.shielded = true,
            |game| game.projectiles[0].load = Load::Shard,
            |game| game.flyovers[0].released_at = Some(0),
        ];
        for change in changes {
            let mut changed = game.clone();
            change(&mut changed);
            assert_ne!(changed.checksum(), game.checksum());
        }
        let mut other_bytes = game.clone();
        split(&mut other_bytes).stored = vec![9, 9];
        assert_eq!(other_bytes.checksum(), game.checksum());
    }

    fn split(game: &mut Game) -> &mut TimeSplit {
        game.time_split.as_mut().expect("split")
    }
}
