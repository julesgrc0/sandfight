use crate::bot_terrain::{Posture, distance};
use crate::event::GameEvent;
use crate::game::Game;
use crate::time_split::TimeStage;
use crate::weapon::{Behavior, WeaponKind};
use sf_core::IVec2;

pub const TRACKED_PLAYERS: usize = 8;
pub const BASE_PRIORITY: i32 = 100;
pub const MIN_PRIORITY: i32 = 60;
pub const MAX_PRIORITY: i32 = 200;
pub const TOP_DEALER_BONUS: i32 = 20;
pub const POSTURE_MIN_SHOTS: u32 = 3;
pub const DIRECT_PERCENT: u32 = 50;
pub const LOBBED_PERCENT: u32 = 50;
pub const CLOSE_PERCENT: u32 = 40;
pub const SIGHT_COVER_BONUS: i32 = 40;
pub const ROOF_COVER_BONUS: i32 = 30;
pub const CLOSE_GAP_WEIGHT: i32 = 1;
pub const SPOT_RADIUS: i32 = 20;

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Rival {
    pub hurt_me: i32,
    pub dealt: i32,
    pub direct: u32,
    pub lobbed: u32,
    pub close: u32,
}

impl Rival {
    fn add(&mut self, other: Rival) {
        self.hurt_me += other.hurt_me;
        self.dealt += other.dealt;
        self.direct += other.direct;
        self.lobbed += other.lobbed;
        self.close += other.close;
    }

    fn count(&mut self, weapon: WeaponKind) {
        match weapon {
            WeaponKind::Rifle | WeaponKind::XRay | WeaponKind::Rocket => self.direct += 1,
            WeaponKind::Grenade
            | WeaponKind::FragGrenade
            | WeaponKind::Airstrike
            | WeaponKind::AtomicBomb => self.lobbed += 1,
            WeaponKind::Fist | WeaponKind::Dynamite | WeaponKind::Clone | WeaponKind::Mine => {
                self.close += 1
            }
            _ if matches!(weapon.behavior(), Behavior::Payload(_)) => self.lobbed += 1,
            _ => {}
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Memory {
    rivals: [Rival; TRACKED_PLAYERS],
    round: u32,
    playing: bool,
    spotted: bool,
    branch: Option<Box<Memory>>,
    futures: [Option<Box<Memory>>; 2],
}

fn owner_of(game: &Game, unit: u8) -> Option<u8> {
    game.units()
        .iter()
        .find(|other| other.id == unit)
        .map(|other| other.player)
}

fn close_to_me(game: &Game, me: u8, at: IVec2) -> bool {
    game.units()
        .iter()
        .filter(|unit| unit.alive && unit.player == me)
        .any(|unit| distance(unit.center(), at) < SPOT_RADIUS)
}

impl Memory {
    pub fn observe(&mut self, me: u8, events: &[GameEvent], game: &Game) {
        if self.round != game.round() {
            self.round = game.round();
            self.playing = false;
            self.spotted = false;
            self.branch = None;
            self.futures = Default::default();
        }
        if game.time_split().is_some() && self.branch.is_none() {
            self.branch = Some(self.blank_branch());
        }
        for event in events {
            match *event {
                GameEvent::TimePillTaken { .. } => self.branch = Some(self.blank_branch()),
                GameEvent::TimeRewound { stage } => {
                    let ended = usize::from(stage == TimeStage::Choice);
                    self.futures[ended] = self.branch.take();
                    self.branch = Some(self.blank_branch());
                }
                GameEvent::FutureChosen { index } => {
                    let chosen = self.futures[usize::from(index.min(1))].take();
                    self.branch = None;
                    self.futures = Default::default();
                    if let Some(chosen) = chosen {
                        self.adopt(&chosen);
                    }
                }
                _ => match self.branch.as_mut() {
                    Some(branch) => branch.record(me, event, game),
                    None => self.record(me, event, game),
                },
            }
        }
        if game.time_split().is_none()
            && let Some(branch) = self.branch.take()
        {
            self.adopt(&branch);
        }
    }

    fn blank_branch(&self) -> Box<Memory> {
        Box::new(Memory {
            round: self.round,
            playing: self.playing,
            ..Memory::default()
        })
    }

    fn adopt(&mut self, future: &Memory) {
        for (rival, seen) in self.rivals.iter_mut().zip(future.rivals) {
            rival.add(seen);
        }
        self.spotted |= future.spotted;
    }

    fn record(&mut self, me: u8, event: &GameEvent, game: &Game) {
        match *event {
            GameEvent::TurnStarted { player, .. } => {
                if self.playing {
                    self.spotted = false;
                }
                self.playing = player == me;
            }
            GameEvent::UnitDamaged {
                unit,
                amount,
                by: Some(by),
            } => self.record_damage(me, owner_of(game, unit), owner_of(game, by), amount),
            GameEvent::WeaponFired { unit, weapon } => {
                if let Some(author) = owner_of(game, unit).filter(|&author| author != me)
                    && let Some(rival) = self.rivals.get_mut(usize::from(author))
                {
                    rival.count(weapon);
                }
            }
            GameEvent::Explosion { x, y, .. } => {
                let theirs = game.active_player().is_some_and(|player| player != me);
                self.spotted |= theirs && close_to_me(game, me, IVec2 { x, y });
            }
            _ => {}
        }
    }

    fn record_damage(&mut self, me: u8, victim: Option<u8>, author: Option<u8>, amount: i32) {
        let (Some(victim), Some(author)) = (victim, author) else {
            return;
        };
        if victim == author || author == me {
            return;
        }
        let Some(rival) = self.rivals.get_mut(usize::from(author)) else {
            return;
        };
        rival.dealt += amount;
        if victim == me {
            rival.hurt_me += amount;
            self.spotted = true;
        }
    }

    pub fn rival(&self, player: u8) -> Rival {
        self.rivals
            .get(usize::from(player))
            .copied()
            .unwrap_or_default()
    }

    pub fn spotted(&self) -> bool {
        self.spotted
    }

    pub fn priority(&self, player: u8, grudge_percent: i32) -> i32 {
        let rival = self.rival(player);
        let hurt: i32 = self.rivals.iter().map(|other| other.hurt_me).sum();
        let grudge = if hurt > 0 {
            grudge_percent * rival.hurt_me / hurt
        } else {
            0
        };
        let worst = rival.dealt > 0
            && self
                .rivals
                .iter()
                .enumerate()
                .filter(|&(index, _)| index != usize::from(player))
                .all(|(_, other)| other.dealt < rival.dealt);
        let bonus = if worst { TOP_DEALER_BONUS } else { 0 };
        (BASE_PRIORITY + grudge + bonus).clamp(MIN_PRIORITY, MAX_PRIORITY)
    }

    pub fn posture(&self, base_cover: i32, game: &Game) -> Posture {
        let standing: Vec<&Rival> = self
            .rivals
            .iter()
            .enumerate()
            .filter(|&(player, _)| {
                game.units()
                    .iter()
                    .any(|unit| unit.alive && usize::from(unit.player) == player)
            })
            .map(|(_, rival)| rival)
            .collect();
        let direct: u32 = standing.iter().map(|rival| rival.direct).sum();
        let lobbed: u32 = standing.iter().map(|rival| rival.lobbed).sum();
        let close: u32 = standing.iter().map(|rival| rival.close).sum();
        let shots = direct + lobbed + close;
        let mut posture = Posture {
            sight_cover: base_cover,
            ..Posture::default()
        };
        if shots < POSTURE_MIN_SHOTS {
            return posture;
        }
        if direct * 100 >= shots * DIRECT_PERCENT {
            posture.sight_cover += SIGHT_COVER_BONUS;
        }
        if lobbed * 100 >= shots * LOBBED_PERCENT {
            posture.roof_cover = ROOF_COVER_BONUS;
        }
        if close * 100 >= shots * CLOSE_PERCENT {
            posture.gap_weight = CLOSE_GAP_WEIGHT;
        }
        posture
    }

    pub(crate) fn priorities(
        &self,
        me: u8,
        game: &Game,
        grudge_percent: i32,
    ) -> [i32; TRACKED_PLAYERS] {
        let mut living: Vec<u8> = game
            .units()
            .iter()
            .filter(|unit| unit.alive && unit.player != me)
            .map(|unit| unit.player)
            .collect();
        living.sort_unstable();
        living.dedup();
        let mut priorities = [BASE_PRIORITY; TRACKED_PLAYERS];
        if living.len() > 1 {
            for player in living {
                if let Some(priority) = priorities.get_mut(usize::from(player)) {
                    *priority = self.priority(player, grudge_percent);
                }
            }
        }
        priorities
    }
}
