use crate::mapgen::{generate_scene, generate_shaped};
use crate::settings::{GameSettings, MapSize, TerrainMode};
use crate::skyline::Skyline;
use crate::zones::{ZoneData, assemble_world, bot_zone_data};
use crate::{Bot, BotLevel, Brains, Game, GameEvent, Phase, TickInput};
use serde::Serialize;
use std::sync::Arc;

pub const DUEL_TICK_LIMIT: u64 = 20_000;
const PLAYERS: usize = 2;
const UNITS_PER_PLAYER: u8 = 2;
const ROUNDS_TO_WIN: u8 = 1;
const CONFIDENCE_DEVIATIONS: f64 = 1.96;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DuelConfig {
    pub level: BotLevel,
    pub rival: BotLevel,
    pub matches: u32,
    pub seed: u64,
    pub size: MapSize,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Win,
    Loss,
    Draw,
}

impl Outcome {
    pub fn seen_by_the_rival(self) -> Outcome {
        match self {
            Outcome::Win => Outcome::Loss,
            Outcome::Loss => Outcome::Win,
            Outcome::Draw => Outcome::Draw,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct MatchResult {
    pub outcome: Outcome,
    pub damage_dealt: u64,
    pub damage_to_self: u64,
    pub turns: u64,
    pub shots: u64,
    pub hits: u64,
    pub ticks: u64,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Tally {
    pub wins: u32,
    pub losses: u32,
    pub draws: u32,
    pub damage_dealt: u64,
    pub damage_to_self: u64,
    pub turns: u64,
    pub shots: u64,
    pub hits: u64,
}

impl Tally {
    pub fn add(&mut self, result: &MatchResult) {
        match result.outcome {
            Outcome::Win => self.wins += 1,
            Outcome::Loss => self.losses += 1,
            Outcome::Draw => self.draws += 1,
        }
        self.damage_dealt += result.damage_dealt;
        self.damage_to_self += result.damage_to_self;
        self.turns += result.turns;
        self.shots += result.shots;
        self.hits += result.hits;
    }

    fn win_share(&self) -> Option<(f64, f64)> {
        let decided = f64::from(self.wins + self.losses);
        (decided > 0.0).then(|| (f64::from(self.wins) / decided, decided))
    }

    pub fn win_percent(&self) -> f64 {
        self.win_share().map_or(0.0, |(share, _)| 100.0 * share)
    }

    pub fn margin_percent(&self) -> f64 {
        self.win_share().map_or(100.0, |(share, decided)| {
            100.0 * CONFIDENCE_DEVIATIONS * (share * (1.0 - share) / decided).sqrt()
        })
    }
}

#[derive(Default)]
struct Watch {
    subject: u8,
    active: Option<u8>,
    fired: bool,
    landed: bool,
    winner: Option<u8>,
    turns: u64,
    shots: u64,
    hits: u64,
    damage_dealt: u64,
    damage_to_self: u64,
}

impl Watch {
    fn see(&mut self, game: &Game, event: &GameEvent) {
        let owner = |id: u8| {
            game.units()
                .iter()
                .find(|unit| unit.id == id)
                .map(|unit| unit.player)
        };
        match *event {
            GameEvent::TurnStarted { player, .. } => {
                self.active = Some(player);
                self.fired = false;
                self.landed = false;
                self.turns += 1;
            }
            GameEvent::WeaponFired { unit, .. } => {
                if !self.fired && owner(unit) == Some(self.subject) {
                    self.fired = true;
                    self.shots += 1;
                }
            }
            GameEvent::UnitDamaged { unit, amount, by } => {
                if by.map_or(self.active, owner) != Some(self.subject) {
                    return;
                }
                let amount = u64::from(amount.unsigned_abs());
                if owner(unit) == Some(self.subject) {
                    self.damage_to_self += amount;
                    return;
                }
                self.damage_dealt += amount;
                if self.fired && !self.landed {
                    self.landed = true;
                    self.hits += 1;
                }
            }
            GameEvent::MatchOver { winner } => self.winner = winner,
            _ => {}
        }
    }
}

fn bot_zones(settings: &GameSettings, seed: u64) -> Vec<ZoneData> {
    (0..PLAYERS)
        .map(|index| bot_zone_data(settings, PLAYERS, index, seed ^ index as u64))
        .collect()
}

fn opening(config: DuelConfig, seed: u64, terrain: TerrainMode) -> Game {
    let settings = GameSettings {
        map_size: config.size,
        terrain,
        units_per_player: UNITS_PER_PLAYER,
        rounds_to_win: ROUNDS_TO_WIN,
        ..GameSettings::default()
    };
    let (world, buried) = match terrain {
        TerrainMode::Generated => generate_scene(&settings, PLAYERS, seed),
        TerrainMode::Drawn => {
            let zones = bot_zones(&settings, seed);
            (assemble_world(&settings, PLAYERS, &zones, seed), Vec::new())
        }
        TerrainMode::Shaped => {
            let skyline = Skyline::of_zones(&settings, PLAYERS, &bot_zones(&settings, seed));
            generate_shaped(&settings, PLAYERS, &skyline, seed)
        }
    };
    Game::new(settings, PLAYERS, &world, seed).with_buried_crates(buried)
}

pub fn duel(
    config: DuelConfig,
    brains: &Arc<Brains>,
    rivals: &Arc<Brains>,
    index: u32,
) -> MatchResult {
    duel_within(config, brains, rivals, index, DUEL_TICK_LIMIT)
}

pub fn duel_unless(
    config: DuelConfig,
    brains: &Arc<Brains>,
    rivals: &Arc<Brains>,
    index: u32,
    cancelled: &dyn Fn() -> bool,
) -> Option<MatchResult> {
    let result = play(config, brains, rivals, index, DUEL_TICK_LIMIT, cancelled);
    (!cancelled()).then_some(result)
}

pub fn duel_within(
    config: DuelConfig,
    brains: &Arc<Brains>,
    rivals: &Arc<Brains>,
    index: u32,
    tick_limit: u64,
) -> MatchResult {
    play(config, brains, rivals, index, tick_limit, &|| false)
}

fn play(
    config: DuelConfig,
    brains: &Arc<Brains>,
    rivals: &Arc<Brains>,
    index: u32,
    tick_limit: u64,
    cancelled: &dyn Fn() -> bool,
) -> MatchResult {
    let pair = index / 2;
    let subject = u8::from(index % 2 == 1);
    let seed = config.seed.wrapping_add(u64::from(pair));
    let terrain = if pair.is_multiple_of(2) {
        TerrainMode::Drawn
    } else {
        TerrainMode::Generated
    };
    let mut game = opening(config, seed, terrain);
    let mut bots: [Bot; PLAYERS] = std::array::from_fn(|seat| {
        let seat = seat as u8;
        let (level, brains) = if seat == subject {
            (config.level, brains)
        } else {
            (config.rival, rivals)
        };
        Bot::new(seat, level, seed ^ u64::from(seat)).with_brains(brains.clone())
    });
    let mut watch = Watch {
        subject,
        ..Watch::default()
    };
    while game.phase() != Phase::MatchOver && game.tick() < tick_limit && !cancelled() {
        let controlled = matches!(
            game.phase(),
            Phase::TurnIntro | Phase::Action | Phase::Retreat | Phase::TimeChoice
        );
        let input = match game.active_player() {
            Some(player) if controlled => bots[usize::from(player)].input(&game),
            _ => TickInput::default(),
        };
        game.step(&input);
        let events = game.drain_events();
        for event in &events {
            watch.see(&game, event);
        }
        for bot in &mut bots {
            bot.observe(&events, &game);
        }
    }
    let outcome = match watch.winner {
        Some(winner) if winner == subject => Outcome::Win,
        Some(_) => Outcome::Loss,
        None => Outcome::Draw,
    };
    MatchResult {
        outcome,
        damage_dealt: watch.damage_dealt,
        damage_to_self: watch.damage_to_self,
        turns: watch.turns,
        shots: watch.shots,
        hits: watch.hits,
        ticks: game.tick(),
    }
}
