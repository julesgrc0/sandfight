use crate::chat_table::{ChatPool, table};
use crate::gfx::inside_grid;
use crate::particles::XorShift;
use sf_core::IRect;
use sf_game::{Game, GameEvent, Motion, Phase, Unit, WeaponKind};
use sf_sim::{Material, World};

const MAX_LINES: usize = 3;
const RECENT_LINES: usize = 6;
const LINE_COOLDOWN_SECONDS: f32 = 4.0;
const SCARE_MARGIN: i32 = 12;
const MINE_SCARE_RADIUS: i32 = 16;
const SUSTAIN_SECONDS: f32 = 0.6;
const LOW_HEALTH: i32 = 25;
const SWEAT_PERIOD_SECONDS: f32 = 9.0;
const SNOW_STILL_SECONDS: f32 = 3.0;
const SNOW_COLD_PERIOD_SECONDS: f32 = 10.0;
const HEAD_ROWS: i32 = 2;
const HEAD_WATER_CELLS: usize = 3;
const BODY_WATER_CELLS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Hurt,
    Drowning,
    Hot,
    Scared,
    Cold,
    Mock,
    Laugh,
    Happy,
    Sad,
    Relieved,
    Dizzy,
    Sweat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emote {
    Alert,
    Laugh,
    Cold,
    Hot,
    Sad,
    Heart,
    Dizzy,
    Sweat,
    Bubbles,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reaction {
    pub unit: u8,
    pub mood: Mood,
    pub line: Option<&'static str>,
    pub age: f32,
    pub duration: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Surroundings {
    pub head_under_water: bool,
    pub in_water: bool,
    pub burning: bool,
    pub on_snow: bool,
}

#[derive(Clone, Copy, Debug)]
struct Watch {
    shooter: u8,
    player: u8,
    hit: bool,
    friendly: bool,
}

#[derive(Clone, Debug, Default)]
struct UnitState {
    reaction: Option<Reaction>,
    last_line: Option<f32>,
    was_in_water: bool,
    dive_line_given: bool,
    still_seconds: f32,
    last_cell: Option<(i32, i32)>,
    snow_cold_at: Option<f32>,
    next_sweat: f32,
}

#[derive(Clone, Debug)]
pub struct Reactions {
    states: Vec<UnitState>,
    watch: Option<Watch>,
    rng: XorShift,
    clock: f32,
    recent: Vec<&'static str>,
    used: Vec<(&'static str, f32)>,
    bots: Vec<u8>,
    player_bubbles: bool,
}

pub fn emote_of(mood: Mood) -> Emote {
    match mood {
        Mood::Hurt | Mood::Scared => Emote::Alert,
        Mood::Drowning => Emote::Bubbles,
        Mood::Hot => Emote::Hot,
        Mood::Cold => Emote::Cold,
        Mood::Mock | Mood::Laugh => Emote::Laugh,
        Mood::Happy => Emote::Heart,
        Mood::Sad => Emote::Sad,
        Mood::Relieved | Mood::Sweat => Emote::Sweat,
        Mood::Dizzy => Emote::Dizzy,
    }
}

pub fn pool_of(mood: Mood) -> Option<ChatPool> {
    match mood {
        Mood::Hurt => Some(ChatPool::Hurt),
        Mood::Drowning => Some(ChatPool::Drown),
        Mood::Hot => Some(ChatPool::Hot),
        Mood::Scared => Some(ChatPool::Panic),
        Mood::Cold => Some(ChatPool::Cold),
        Mood::Mock => Some(ChatPool::Mock),
        Mood::Happy => Some(ChatPool::Hit),
        Mood::Sad => Some(ChatPool::Miss),
        Mood::Relieved => Some(ChatPool::Relief),
        Mood::Laugh | Mood::Dizzy | Mood::Sweat => None,
    }
}

pub fn priority(mood: Mood) -> u8 {
    match mood {
        Mood::Hurt => 11,
        Mood::Drowning => 10,
        Mood::Hot => 9,
        Mood::Scared => 8,
        Mood::Cold => 7,
        Mood::Mock => 6,
        Mood::Laugh => 5,
        Mood::Happy => 4,
        Mood::Sad => 3,
        Mood::Relieved => 2,
        Mood::Dizzy => 1,
        Mood::Sweat => 0,
    }
}

fn duration_of(mood: Mood) -> f32 {
    match mood {
        Mood::Hurt => 0.8,
        Mood::Scared => 1.2,
        Mood::Relieved => 1.0,
        Mood::Mock | Mood::Laugh => 1.6,
        Mood::Happy => 1.4,
        Mood::Sad => 2.0,
        Mood::Dizzy => 1.5,
        Mood::Sweat => 1.2,
        Mood::Cold => 2.5,
        Mood::Hot | Mood::Drowning => SUSTAIN_SECONDS,
    }
}

pub fn judged(weapon: WeaponKind) -> bool {
    match weapon {
        WeaponKind::Rocket
        | WeaponKind::Grenade
        | WeaponKind::Rifle
        | WeaponKind::Dynamite
        | WeaponKind::Airstrike
        | WeaponKind::LavaCocktail
        | WeaponKind::AcidFlask
        | WeaponKind::Fist
        | WeaponKind::AtomicBomb
        | WeaponKind::XRay
        | WeaponKind::Clone
        | WeaponKind::FragGrenade => true,
        WeaponKind::Drill
        | WeaponKind::SandBomb
        | WeaponKind::WaterBomb
        | WeaponKind::Teleporter
        | WeaponKind::Mine
        | WeaponKind::RockWall
        | WeaponKind::Grapple
        | WeaponKind::TimePill => false,
    }
}

fn count_in(world: &World, rect: IRect, rows: Option<i32>, wanted: &[Material]) -> usize {
    let last_row = rows.map_or(rect.max_y, |rows| (rect.min_y + rows - 1).min(rect.max_y));
    let mut count = 0;
    for y in rect.min_y..=last_row {
        for x in rect.min_x..=rect.max_x {
            if wanted.contains(&world.material(x, y)) {
                count += 1;
            }
        }
    }
    count
}

pub fn surroundings(world: &World, rect: IRect) -> Surroundings {
    let rect = inside_grid(rect, world.width());
    let below = IRect::new(rect.min_x, rect.max_y + 1, rect.max_x, rect.max_y + 1);
    Surroundings {
        head_under_water: count_in(world, rect, Some(HEAD_ROWS), &[Material::Water])
            >= HEAD_WATER_CELLS,
        in_water: count_in(world, rect, None, &[Material::Water]) >= BODY_WATER_CELLS,
        burning: count_in(
            world,
            rect.expand(1),
            None,
            &[Material::Fire, Material::Lava, Material::Acid],
        ) > 0,
        on_snow: count_in(world, below, None, &[Material::Snow]) > 0,
    }
}

fn within(unit: &Unit, x: i32, y: i32, radius: i64) -> bool {
    let center = unit.center();
    let dx = i64::from(center.x - x);
    let dy = i64::from(center.y - y);
    dx * dx + dy * dy <= radius * radius
}

impl Emote {
    pub const ALL: [Emote; 9] = [
        Emote::Alert,
        Emote::Laugh,
        Emote::Cold,
        Emote::Hot,
        Emote::Sad,
        Emote::Heart,
        Emote::Dizzy,
        Emote::Sweat,
        Emote::Bubbles,
    ];

    pub fn name(self) -> &'static str {
        sf_assets::EMOTE_NAMES[self as usize]
    }

    pub fn from_name(name: &str) -> Option<Emote> {
        Emote::ALL.into_iter().find(|emote| emote.name() == name)
    }
}

impl Reactions {
    pub fn new(seed: u32) -> Reactions {
        Reactions {
            states: Vec::new(),
            watch: None,
            rng: XorShift::new(seed),
            clock: 0.0,
            recent: Vec::new(),
            used: Vec::new(),
            bots: Vec::new(),
            player_bubbles: false,
        }
    }

    pub fn set_player_bubbles(&mut self, enabled: bool) {
        self.player_bubbles = enabled;
    }

    pub fn set_bots(&mut self, bots: &[u8]) {
        self.bots.clear();
        self.bots.extend_from_slice(bots);
    }

    pub fn bubbles_for(&self, player: u8) -> bool {
        self.player_bubbles || self.bots.contains(&player)
    }

    pub fn clear(&mut self) {
        self.states.clear();
        self.watch = None;
        self.clock = 0.0;
    }

    pub fn of(&self, unit: u8) -> Option<&Reaction> {
        self.states
            .get(usize::from(unit))
            .and_then(|state| state.reaction.as_ref())
    }

    pub fn lines(&self) -> impl Iterator<Item = &Reaction> {
        self.states
            .iter()
            .filter_map(|state| state.reaction.as_ref())
            .filter(|reaction| reaction.line.is_some())
    }

    pub fn observe(&mut self, events: &[GameEvent], game: &Game) {
        self.observe_units(events, game.units());
    }

    pub fn sense(&mut self, game: &Game, seconds: f32) {
        self.sense_units(game.units(), game.world(), seconds);
    }

    fn fit(&mut self, len: usize) {
        if self.states.len() < len {
            self.states.resize(len, UnitState::default());
        }
    }

    fn ready(&self, line: &'static str) -> bool {
        if self.recent.contains(&line) {
            return false;
        }
        let cooldown = table().line(line).map_or(0, |found| found.cooldown);
        cooldown == 0
            || self
                .used
                .iter()
                .find(|(text, _)| *text == line)
                .is_none_or(|(_, at)| self.clock - at >= f32::from(cooldown))
    }

    fn pick(&mut self, options: &[&'static str]) -> &'static str {
        let fresh: Vec<&'static str> = options
            .iter()
            .copied()
            .filter(|line| self.ready(line))
            .collect();
        let line = if fresh.is_empty() {
            self.recent
                .iter()
                .copied()
                .find(|line| options.contains(line))
                .unwrap_or(options[0])
        } else {
            let weight = |line: &&'static str| {
                table()
                    .line(line)
                    .map_or(1, |found| u32::from(found.weight))
            };
            let total: u32 = fresh.iter().map(weight).sum();
            let mut roll = self.rng.next_u32() % total.max(1);
            let mut chosen = fresh[0];
            for candidate in &fresh {
                let share = weight(candidate);
                if roll < share {
                    chosen = *candidate;
                    break;
                }
                roll -= share;
            }
            chosen
        };
        self.recent.retain(|recent| *recent != line);
        self.recent.push(line);
        if self.recent.len() > RECENT_LINES {
            self.recent.remove(0);
        }
        self.used.retain(|(text, _)| *text != line);
        self.used.push((line, self.clock));
        line
    }

    pub fn trigger(&mut self, unit: &Unit, mood: Mood) {
        let index = usize::from(unit.id);
        self.fit(index + 1);
        self.states[index].reaction = None;
        self.states[index].last_line = None;
        self.offer(unit, mood, pool_of(mood));
    }

    fn lines_showing(&self, except: usize) -> usize {
        self.states
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != except)
            .filter_map(|(_, state)| state.reaction.as_ref())
            .filter(|reaction| reaction.line.is_some() && reaction.age < reaction.duration)
            .count()
    }

    fn may_speak(&self, index: usize) -> bool {
        self.lines_showing(index) < MAX_LINES
            && self.states[index]
                .last_line
                .is_none_or(|spoke| self.clock - spoke >= LINE_COOLDOWN_SECONDS)
    }

    fn offer(&mut self, unit: &Unit, mood: Mood, lines: Option<ChatPool>) {
        if !unit.alive || unit.motion == Motion::Parachute {
            return;
        }
        let index = usize::from(unit.id);
        self.fit(index + 1);
        let blocked = self.states[index].reaction.is_some_and(|current| {
            current.age < current.duration && priority(current.mood) > priority(mood)
        });
        if blocked {
            return;
        }
        let pool = lines.filter(|_| self.bubbles_for(unit.player) && self.may_speak(index));
        let line = pool.map(|pool| {
            self.states[index].last_line = Some(self.clock);
            self.pick(table().texts(pool))
        });
        self.states[index].reaction = Some(Reaction {
            unit: unit.id,
            mood,
            line,
            age: 0.0,
            duration: duration_of(mood),
        });
    }

    fn sustain(&mut self, unit: &Unit, mood: Mood, lines: Option<ChatPool>) {
        let index = usize::from(unit.id);
        self.fit(index + 1);
        if let Some(current) = self.states[index].reaction.as_mut()
            && current.mood == mood
            && current.age < current.duration
        {
            current.age = 0.0;
            return;
        }
        self.offer(unit, mood, lines);
    }

    fn observe_units(&mut self, events: &[GameEvent], units: &[Unit]) {
        self.fit(units.len());
        let damaged: Vec<u8> = events
            .iter()
            .filter_map(|event| match event {
                GameEvent::UnitDamaged { unit, .. } => Some(*unit),
                _ => None,
            })
            .collect();
        let landed: Vec<u8> = events
            .iter()
            .filter_map(|event| match event {
                GameEvent::UnitLanded { unit } => Some(*unit),
                _ => None,
            })
            .collect();
        for event in events {
            match *event {
                GameEvent::Explosion { x, y, radius } => {
                    let reach = i64::from(radius + SCARE_MARGIN);
                    for unit in units {
                        if within(unit, x, y, reach) && !damaged.contains(&unit.id) {
                            self.offer(unit, Mood::Scared, None);
                        }
                    }
                }
                GameEvent::UnitDamaged { unit, .. } => {
                    if let Some(victim) = units.get(usize::from(unit)) {
                        if landed.contains(&unit) {
                            self.offer(victim, Mood::Dizzy, None);
                        } else {
                            self.offer(victim, Mood::Hurt, Some(ChatPool::Hurt));
                        }
                        self.record_damage(victim);
                    }
                }
                GameEvent::WeaponFired { unit, weapon } => {
                    if judged(weapon)
                        && self.watch.is_none()
                        && let Some(shooter) = units.get(usize::from(unit))
                    {
                        self.watch = Some(Watch {
                            shooter: unit,
                            player: shooter.player,
                            hit: false,
                            friendly: false,
                        });
                    }
                }
                GameEvent::PhaseChanged(Phase::TurnIntro)
                | GameEvent::TurnStarted { .. }
                | GameEvent::RoundOver { .. } => self.close_watch(units),
                GameEvent::UnitDied { unit, .. } => self.mourn(units, unit),
                GameEvent::CratePicked { unit, .. } => {
                    if let Some(picker) = units.get(usize::from(unit)) {
                        self.offer(picker, Mood::Happy, None);
                    }
                }
                GameEvent::Teleported { unit } => {
                    if let Some(traveller) = units.get(usize::from(unit)) {
                        self.offer(traveller, Mood::Dizzy, None);
                    }
                }
                GameEvent::SuddenDeath { .. } => self.panic(units),
                GameEvent::MineTriggered { x, y } => {
                    for unit in units {
                        if within(unit, x, y, i64::from(MINE_SCARE_RADIUS)) {
                            self.offer(unit, Mood::Scared, None);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn record_damage(&mut self, victim: &Unit) {
        if let Some(watch) = self.watch.as_mut() {
            if victim.player != watch.player {
                watch.hit = true;
            } else if victim.id != watch.shooter {
                watch.friendly = true;
            }
        }
    }

    fn close_watch(&mut self, units: &[Unit]) {
        let Some(watch) = self.watch.take() else {
            return;
        };
        let Some(shooter) = units.get(usize::from(watch.shooter)) else {
            return;
        };
        if watch.hit {
            self.offer(shooter, Mood::Happy, Some(ChatPool::Hit));
        } else if watch.friendly {
            self.offer(shooter, Mood::Sad, Some(ChatPool::Friendly));
        } else {
            self.offer(shooter, Mood::Sad, Some(ChatPool::Miss));
            self.amuse_enemies(units, watch.player);
        }
    }

    fn amuse_enemies(&mut self, units: &[Unit], player: u8) {
        let mut enemies: Vec<usize> = units
            .iter()
            .enumerate()
            .filter(|(_, unit)| unit.alive && unit.player != player)
            .map(|(index, _)| index)
            .collect();
        let wanted = 1 + self.rng.next_u32() as usize % 2;
        for rank in 0..wanted.min(enemies.len()) {
            let chosen = enemies.remove(self.rng.next_u32() as usize % enemies.len());
            if rank == 0 || self.rng.next_u32().is_multiple_of(2) {
                self.offer(&units[chosen], Mood::Mock, Some(ChatPool::Mock));
            } else {
                self.offer(&units[chosen], Mood::Laugh, None);
            }
        }
    }

    fn mourn(&mut self, units: &[Unit], dead: u8) {
        let Some(fallen) = units.get(usize::from(dead)) else {
            return;
        };
        let mates: Vec<usize> = units
            .iter()
            .enumerate()
            .filter(|(_, unit)| unit.alive && unit.player == fallen.player && unit.id != dead)
            .map(|(index, _)| index)
            .collect();
        if mates.is_empty() {
            return;
        }
        let speaker = mates[self.rng.next_u32() as usize % mates.len()];
        for index in mates {
            let lines: Option<ChatPool> = if index == speaker {
                Some(ChatPool::Mourn)
            } else {
                None
            };
            self.offer(&units[index], Mood::Sad, lines);
        }
    }

    fn panic(&mut self, units: &[Unit]) {
        let alive: Vec<usize> = units
            .iter()
            .enumerate()
            .filter(|(_, unit)| unit.alive)
            .map(|(index, _)| index)
            .collect();
        if alive.is_empty() {
            return;
        }
        let speaker = alive[self.rng.next_u32() as usize % alive.len()];
        for index in alive {
            let lines: Option<ChatPool> = if index == speaker {
                Some(ChatPool::Panic)
            } else {
                None
            };
            self.offer(&units[index], Mood::Scared, lines);
        }
    }

    fn sense_units(&mut self, units: &[Unit], world: &World, seconds: f32) {
        self.clock += seconds;
        self.fit(units.len());
        for unit in units {
            let index = usize::from(unit.id);
            let finished = self.advance(index, seconds);
            if !unit.alive || unit.motion == Motion::Parachute {
                self.states[index].reaction = None;
                continue;
            }
            if finished == Some(Mood::Scared) && self.rng.next_u32().is_multiple_of(2) {
                self.offer(unit, Mood::Relieved, Some(ChatPool::Relief));
            }
            self.sense_unit(unit, world, seconds);
        }
    }

    fn advance(&mut self, index: usize, seconds: f32) -> Option<Mood> {
        let state = &mut self.states[index];
        let reaction = state.reaction.as_mut()?;
        reaction.age += seconds;
        if reaction.age < reaction.duration {
            return None;
        }
        let mood = reaction.mood;
        state.reaction = None;
        Some(mood)
    }

    fn sense_unit(&mut self, unit: &Unit, world: &World, seconds: f32) {
        let index = usize::from(unit.id);
        let around = surroundings(world, unit.rect());
        let cell = (unit.rect().min_x, unit.rect().min_y);
        let state = &mut self.states[index];
        if state.last_cell == Some(cell) {
            state.still_seconds += seconds;
        } else {
            state.still_seconds = 0.0;
        }
        state.last_cell = Some(cell);
        let was_in_water = state.was_in_water;
        state.was_in_water = around.in_water;
        if around.head_under_water {
            let lines: Option<ChatPool> = if self.states[index].dive_line_given {
                None
            } else {
                Some(ChatPool::Drown)
            };
            self.sustain(unit, Mood::Drowning, lines);
            let spoke = self
                .of(unit.id)
                .is_some_and(|reaction| reaction.mood == Mood::Drowning && reaction.line.is_some());
            if spoke {
                self.states[index].dive_line_given = true;
            }
        } else {
            self.states[index].dive_line_given = false;
        }
        if around.burning {
            self.sustain(unit, Mood::Hot, Some(ChatPool::Hot));
        }
        if was_in_water && !around.in_water {
            self.offer(unit, Mood::Cold, Some(ChatPool::Cold));
        }
        let state = &self.states[index];
        let chilled = around.on_snow
            && state.still_seconds >= SNOW_STILL_SECONDS
            && state
                .snow_cold_at
                .is_none_or(|at| self.clock - at >= SNOW_COLD_PERIOD_SECONDS);
        if chilled {
            self.states[index].snow_cold_at = Some(self.clock);
            self.offer(unit, Mood::Cold, None);
        }
        if unit.hp <= LOW_HEALTH && self.clock >= self.states[index].next_sweat {
            self.states[index].next_sweat = self.clock + SWEAT_PERIOD_SECONDS;
            self.offer(unit, Mood::Sweat, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_game::arena;
    use sf_core::IVec2;
    use sf_game::Phase;
    use sf_sim::Cell;

    fn squad() -> Vec<Unit> {
        [(0, 0, 20), (1, 0, 40), (2, 1, 100), (3, 1, 130)]
            .into_iter()
            .map(|(id, player, x)| {
                let mut unit = Unit::new(id, player, IVec2 { x, y: 60 }, 100);
                unit.motion = Motion::Grounded;
                unit
            })
            .collect()
    }

    fn reactions() -> Reactions {
        let mut reactions = Reactions::new(7);
        reactions.set_player_bubbles(true);
        reactions
    }

    fn pools() -> [&'static [&'static str]; 11] {
        ChatPool::ALL.map(|pool| table().texts(pool))
    }

    #[test]
    fn reactions_use_the_compiled_lines() {
        let compiled = sf_assets::chat_data();
        for pool in ChatPool::ALL {
            let expected: Vec<&str> = compiled
                .pool(pool.name())
                .unwrap()
                .lines
                .iter()
                .map(|line| line.text.as_str())
                .collect();
            assert_eq!(table().texts(pool), expected.as_slice());
        }
        let mut reactions = reactions();
        let mut unit = Unit::new(0, 0, IVec2 { x: 5, y: 5 }, 100);
        unit.motion = Motion::Grounded;
        reactions.trigger(&unit, Mood::Hurt);
        let line = reactions.of(0).unwrap().line.unwrap();
        assert!(table().texts(ChatPool::Hurt).contains(&line));
    }

    #[test]
    fn every_pool_has_at_least_six_lines() {
        for pool in pools() {
            assert!(pool.len() >= 6, "{pool:?}");
            let mut sorted = pool.to_vec();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(sorted.len(), pool.len(), "{pool:?}");
        }
    }

    #[test]
    fn recent_lines_are_not_repeated() {
        for pool in pools() {
            let mut reactions = Reactions::new(3);
            let picks: Vec<&str> = (0..40).map(|_| reactions.pick(pool)).collect();
            for window in picks.windows(RECENT_LINES) {
                let mut sorted = window.to_vec();
                sorted.sort_unstable();
                sorted.dedup();
                assert_eq!(sorted.len(), RECENT_LINES, "{window:?}");
            }
        }
    }

    #[test]
    fn every_line_uses_font_glyphs() {
        for pool in pools() {
            for line in pool {
                assert!(
                    line.chars().all(|ch| sf_assets::FONT_CHARS.contains(ch)),
                    "{line}"
                );
            }
        }
    }

    #[test]
    fn human_bubbles_are_hidden_by_default() {
        let units = squad();
        let mut reactions = Reactions::new(7);
        assert!(!reactions.bubbles_for(1));
        reactions.observe_units(
            &[GameEvent::UnitDamaged {
                unit: 2,
                amount: 5,
                by: None,
            }],
            &units,
        );
        assert_eq!(mood_of(&reactions, 2), Some(Mood::Hurt));
        assert_eq!(reactions.of(2).unwrap().line, None);
    }

    #[test]
    fn bot_bubbles_stay_when_player_bubbles_are_off() {
        let units = squad();
        let mut reactions = Reactions::new(7);
        reactions.set_bots(&[1]);
        assert!(reactions.bubbles_for(1));
        assert!(!reactions.bubbles_for(0));
        reactions.observe_units(
            &[
                GameEvent::UnitDamaged {
                    unit: 2,
                    amount: 5,
                    by: None,
                },
                GameEvent::UnitDamaged {
                    unit: 0,
                    amount: 5,
                    by: None,
                },
            ],
            &units,
        );
        assert!(reactions.of(2).unwrap().line.is_some());
        assert_eq!(reactions.of(0).unwrap().line, None);
    }

    #[test]
    fn player_bubbles_can_be_turned_on() {
        let units = squad();
        let mut reactions = Reactions::new(7);
        reactions.set_player_bubbles(true);
        assert!(reactions.bubbles_for(0) && reactions.bubbles_for(1));
        reactions.observe_units(
            &[GameEvent::UnitDamaged {
                unit: 0,
                amount: 5,
                by: None,
            }],
            &units,
        );
        assert!(reactions.of(0).unwrap().line.is_some());
        reactions.set_player_bubbles(false);
        assert!(!reactions.bubbles_for(0));
    }

    fn mood_of(reactions: &Reactions, unit: u8) -> Option<Mood> {
        reactions.of(unit).map(|reaction| reaction.mood)
    }

    fn fired(unit: u8, weapon: WeaponKind) -> GameEvent {
        GameEvent::WeaponFired { unit, weapon }
    }

    fn turn_intro() -> GameEvent {
        GameEvent::PhaseChanged(Phase::TurnIntro)
    }

    #[test]
    fn near_miss_scares_without_damage() {
        let units = squad();
        let mut reactions = reactions();
        let center = units[2].center();
        reactions.observe_units(
            &[GameEvent::Explosion {
                x: center.x + 20,
                y: center.y,
                radius: 10,
            }],
            &units,
        );
        assert_eq!(mood_of(&reactions, 2), Some(Mood::Scared));
        assert_eq!(reactions.of(2).unwrap().line, None);
        assert_eq!(mood_of(&reactions, 0), None);
    }

    #[test]
    fn damaged_units_are_hurt_not_scared() {
        let units = squad();
        let mut reactions = reactions();
        let center = units[2].center();
        reactions.observe_units(
            &[
                GameEvent::Explosion {
                    x: center.x,
                    y: center.y,
                    radius: 10,
                },
                GameEvent::UnitDamaged {
                    unit: 2,
                    amount: 10,
                    by: None,
                },
            ],
            &units,
        );
        assert_eq!(mood_of(&reactions, 2), Some(Mood::Hurt));
        assert!(
            table()
                .texts(ChatPool::Hurt)
                .contains(&reactions.of(2).unwrap().line.unwrap())
        );
    }

    #[test]
    fn far_explosions_are_ignored() {
        let units = squad();
        let mut reactions = reactions();
        let center = units[2].center();
        reactions.observe_units(
            &[GameEvent::Explosion {
                x: center.x + 23,
                y: center.y,
                radius: 10,
            }],
            &units,
        );
        assert_eq!(mood_of(&reactions, 2), None);
    }

    #[test]
    fn missed_shot_saddens_the_shooter_and_amuses_an_enemy() {
        let units = squad();
        let mut reactions = reactions();
        reactions.observe_units(&[fired(0, WeaponKind::Rocket), turn_intro()], &units);
        assert_eq!(mood_of(&reactions, 0), Some(Mood::Sad));
        assert!(
            table()
                .texts(ChatPool::Miss)
                .contains(&reactions.of(0).unwrap().line.unwrap())
        );
        let amused: Vec<&Reaction> = [2, 3]
            .into_iter()
            .filter_map(|unit| reactions.of(unit))
            .collect();
        assert!((1..=2).contains(&amused.len()));
        assert!(
            amused
                .iter()
                .all(|reaction| matches!(reaction.mood, Mood::Mock | Mood::Laugh))
        );
        assert!(amused.iter().any(|reaction| reaction.line.is_some()));
        assert_eq!(mood_of(&reactions, 1), None);
    }

    #[test]
    fn hit_shot_makes_the_shooter_happy() {
        let units = squad();
        let mut reactions = reactions();
        reactions.observe_units(
            &[
                fired(0, WeaponKind::Grenade),
                GameEvent::UnitDamaged {
                    unit: 3,
                    amount: 20,
                    by: None,
                },
                GameEvent::TurnStarted {
                    player: 1,
                    unit: 2,
                    wind: 0,
                },
            ],
            &units,
        );
        assert_eq!(mood_of(&reactions, 0), Some(Mood::Happy));
        assert!(
            table()
                .texts(ChatPool::Hit)
                .contains(&reactions.of(0).unwrap().line.unwrap())
        );
        assert_eq!(mood_of(&reactions, 2), None);
    }

    #[test]
    fn friendly_fire_says_oops() {
        let units = squad();
        let mut reactions = reactions();
        reactions.observe_units(
            &[
                fired(0, WeaponKind::Rocket),
                GameEvent::UnitDamaged {
                    unit: 1,
                    amount: 20,
                    by: None,
                },
                GameEvent::RoundOver { winner: None },
            ],
            &units,
        );
        assert_eq!(mood_of(&reactions, 0), Some(Mood::Sad));
        assert!(
            table()
                .texts(ChatPool::Friendly)
                .contains(&reactions.of(0).unwrap().line.unwrap())
        );
        assert_eq!(mood_of(&reactions, 2), None);
    }

    #[test]
    fn utility_weapons_are_not_judged() {
        for weapon in [
            WeaponKind::Drill,
            WeaponKind::SandBomb,
            WeaponKind::WaterBomb,
            WeaponKind::Teleporter,
            WeaponKind::Mine,
            WeaponKind::RockWall,
        ] {
            assert!(!judged(weapon));
            let units = squad();
            let mut reactions = reactions();
            reactions.observe_units(&[fired(0, weapon), turn_intro()], &units);
            assert_eq!(mood_of(&reactions, 0), None);
        }
        assert!(judged(WeaponKind::Rifle));
    }

    #[test]
    fn dead_units_never_react() {
        let mut units = squad();
        units[2].alive = false;
        let mut reactions = reactions();
        let center = units[2].center();
        reactions.observe_units(
            &[
                GameEvent::Explosion {
                    x: center.x,
                    y: center.y,
                    radius: 10,
                },
                GameEvent::UnitDamaged {
                    unit: 2,
                    amount: 5,
                    by: None,
                },
            ],
            &units,
        );
        assert_eq!(mood_of(&reactions, 2), None);
        units[3].alive = true;
        reactions.observe_units(
            &[GameEvent::UnitDamaged {
                unit: 3,
                amount: 5,
                by: None,
            }],
            &units,
        );
        assert_eq!(mood_of(&reactions, 3), Some(Mood::Hurt));
        units[3].alive = false;
        reactions.sense_units(&units, &arena(), 0.01);
        assert_eq!(mood_of(&reactions, 3), None);
    }

    #[test]
    fn parachuting_units_never_react() {
        let mut units = squad();
        units[2].motion = Motion::Parachute;
        let mut reactions = reactions();
        reactions.observe_units(
            &[
                GameEvent::UnitDamaged {
                    unit: 2,
                    amount: 5,
                    by: None,
                },
                GameEvent::SuddenDeath { level: 1 },
            ],
            &units,
        );
        assert_eq!(mood_of(&reactions, 2), None);
        assert_eq!(mood_of(&reactions, 0), Some(Mood::Scared));
    }

    #[test]
    fn lines_are_rate_limited() {
        let units = squad();
        let mut reactions = reactions();
        let all_hurt: Vec<GameEvent> = (0..4)
            .map(|unit| GameEvent::UnitDamaged {
                unit,
                amount: 1,
                by: None,
            })
            .collect();
        reactions.observe_units(&all_hurt, &units);
        assert_eq!(reactions.lines().count(), MAX_LINES);
        assert_eq!(reactions.of(3).unwrap().line, None);
        let mut reactions = self::reactions();
        reactions.observe_units(
            &[GameEvent::UnitDamaged {
                unit: 0,
                amount: 1,
                by: None,
            }],
            &units,
        );
        assert!(reactions.of(0).unwrap().line.is_some());
        reactions.sense_units(&units, &arena(), 1.0);
        reactions.observe_units(
            &[GameEvent::UnitDamaged {
                unit: 0,
                amount: 1,
                by: None,
            }],
            &units,
        );
        assert_eq!(reactions.of(0).unwrap().line, None);
        reactions.sense_units(&units, &arena(), 3.5);
        reactions.observe_units(
            &[GameEvent::UnitDamaged {
                unit: 0,
                amount: 1,
                by: None,
            }],
            &units,
        );
        assert!(reactions.of(0).unwrap().line.is_some());
    }

    #[test]
    fn priority_keeps_the_strongest_mood() {
        let units = squad();
        let mut reactions = reactions();
        reactions.observe_units(
            &[GameEvent::UnitDamaged {
                unit: 2,
                amount: 1,
                by: None,
            }],
            &units,
        );
        reactions.observe_units(
            &[GameEvent::CratePicked {
                unit: 2,
                kind: sf_game::CrateKind::Health,
            }],
            &units,
        );
        assert_eq!(mood_of(&reactions, 2), Some(Mood::Hurt));
        reactions.sense_units(&units, &arena(), 0.9);
        reactions.observe_units(
            &[GameEvent::CratePicked {
                unit: 2,
                kind: sf_game::CrateKind::Health,
            }],
            &units,
        );
        assert_eq!(mood_of(&reactions, 2), Some(Mood::Happy));
        assert!(priority(Mood::Hurt) > priority(Mood::Drowning));
        assert!(priority(Mood::Mock) > priority(Mood::Laugh));
        assert!(priority(Mood::Dizzy) > priority(Mood::Sweat));
    }

    #[test]
    fn surroundings_detect_water_fire_and_snow() {
        let mut world = World::new(60, 60, 1);
        let rect = IRect::from_pos_size(10, 10, 6, 9);
        assert_eq!(surroundings(&world, rect), Surroundings::default());
        for x in 10..13 {
            world.set(x, 10, Cell::spawn(Material::Water, x, 10, 0));
        }
        let wet = surroundings(&world, rect);
        assert!(wet.head_under_water && !wet.in_water);
        let mut world = World::new(60, 60, 1);
        for x in 10..14 {
            world.set(x, 15, Cell::spawn(Material::Water, x, 15, 0));
        }
        let waist = surroundings(&world, rect);
        assert!(waist.in_water && !waist.head_under_water);
        let mut world = World::new(60, 60, 1);
        world.set(9, 19, Cell::spawn(Material::Fire, 9, 19, 0));
        assert!(surroundings(&world, rect).burning);
        world.set(9, 19, Cell::EMPTY);
        world.set(20, 20, Cell::spawn(Material::Lava, 20, 20, 0));
        assert!(!surroundings(&world, rect).burning);
        world.set(12, 19, Cell::spawn(Material::Snow, 12, 19, 0));
        assert!(surroundings(&world, rect).on_snow);
        world.set(12, 19, Cell::EMPTY);
        world.set(12, 18, Cell::spawn(Material::Snow, 12, 18, 0));
        assert!(!surroundings(&world, rect).on_snow);
    }

    #[test]
    fn leaving_water_makes_units_cold() {
        let units = squad();
        let rect = units[2].rect();
        let mut world = World::new(160, 90, 1);
        for y in rect.min_y..=rect.max_y {
            for x in rect.min_x..=rect.max_x {
                world.set(x, y, Cell::spawn(Material::Water, x, y, 0));
            }
        }
        let mut reactions = reactions();
        reactions.sense_units(&units, &world, 0.1);
        assert_eq!(mood_of(&reactions, 2), Some(Mood::Drowning));
        let line = reactions.of(2).unwrap().line.unwrap();
        assert!(table().texts(ChatPool::Drown).contains(&line));
        reactions.sense_units(&units, &world, 0.1);
        assert_eq!(reactions.of(2).unwrap().line, Some(line));
        reactions.sense_units(&units, &arena(), 1.0);
        reactions.sense_units(&units, &arena(), 0.1);
        assert_eq!(mood_of(&reactions, 2), Some(Mood::Cold));
    }

    #[test]
    fn low_health_sweats_periodically() {
        let mut units = squad();
        units[2].hp = 20;
        let mut reactions = reactions();
        reactions.sense_units(&units, &arena(), 0.1);
        assert_eq!(mood_of(&reactions, 2), Some(Mood::Sweat));
        assert_eq!(mood_of(&reactions, 3), None);
        reactions.sense_units(&units, &arena(), 2.0);
        assert_eq!(mood_of(&reactions, 2), None);
        reactions.sense_units(&units, &arena(), 7.0);
        assert_eq!(mood_of(&reactions, 2), Some(Mood::Sweat));
    }

    #[test]
    fn scared_units_sometimes_feel_relieved() {
        let units = squad();
        let center = units[2].center();
        let mut relieved = 0;
        for seed in 1..40 {
            let mut reactions = Reactions::new(seed);
            reactions.observe_units(
                &[GameEvent::Explosion {
                    x: center.x,
                    y: center.y,
                    radius: 10,
                }],
                &units,
            );
            reactions.sense_units(&units, &arena(), 1.3);
            if mood_of(&reactions, 2) == Some(Mood::Relieved) {
                relieved += 1;
            }
        }
        assert!(relieved > 0 && relieved < 39);
    }

    #[test]
    fn emotes_follow_the_moods() {
        assert_eq!(emote_of(Mood::Hurt), Emote::Alert);
        assert_eq!(emote_of(Mood::Drowning), Emote::Bubbles);
        assert_eq!(emote_of(Mood::Happy), Emote::Heart);
        assert_eq!(emote_of(Mood::Relieved), Emote::Sweat);
    }
}
