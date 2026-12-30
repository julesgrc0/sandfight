use crate::bot::{BotLevel, SWEEPS, Sweep};
use crate::bot_persona::{Personality, Traits};
use crate::bot_terrain::{FLOOD_WALK_LENGTHS, SHORT_WALK_LENGTHS, WALK_LENGTHS};
use crate::brain_graph::Graph;
use crate::weapon::WeaponKind;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::sync::{Arc, OnceLock};

const BRAINS_VERSION: u32 = 1;
const SHIPPED_JSON: &str = include_str!("../data/bots.json");
const SHIPPED_PACKED: &[u8] = include_bytes!("../data/bots.bin");
const USUAL_TASTE: i32 = 100;
const TICK_BUDGETS: RangeInclusive<i64> = 1..=1_000_000;
const CHOICES: RangeInclusive<i64> = 1..=64;
const DEGREES: RangeInclusive<i64> = 0..=90;
const PERCENT: RangeInclusive<i64> = 0..=100;
const WEIGHT: RangeInclusive<i64> = 0..=100;
const POINTS: RangeInclusive<i64> = 0..=1_000;
const CELLS: RangeInclusive<i64> = 0..=10_000;
const ODDS: RangeInclusive<i64> = 1..=1_000;

#[derive(Debug, thiserror::Error)]
pub enum BrainError {
    #[error("bots.json illisible : {0}")]
    Syntax(serde_json::Error),
    #[error("champ {field} invalide : {reason}")]
    Field { field: String, reason: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Brains {
    pub version: u32,
    pub faible: LevelBrain,
    pub moyen: LevelBrain,
    pub fort: LevelBrain,
    pub personalities: PersonalityTable,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LevelBrain {
    pub tuning: Tuning,
    pub graph: Graph,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tuning {
    pub tick_budget: u32,
    pub destinations: usize,
    pub flood_destinations: usize,
    pub long_walks: bool,
    pub sweeps: usize,
    pub top: usize,
    pub aim_noise: i32,
    pub power_noise_percent: i32,
    pub drives: bool,
    pub wind_known: (u32, u32),
    pub height_sense: bool,
    pub weariness_percent: i32,
    pub simple_retreat: bool,
    pub forbidden: Vec<WeaponKind>,
    pub weighs_knockback: bool,
    pub reranks_shots: bool,
    pub spreads_bouncing_aims: bool,
    pub self_damage_weight: i32,
    pub kill_bonus: i32,
    pub crate_plan_bonus: i32,
    pub crate_rank_bonus: i32,
    pub approach_danger_weight: i32,
    pub solid_shot_score: i32,
    pub unsafe_stay_penalty: i32,
    pub spotted_stay_penalty: i32,
    pub lava_push_bonus: i32,
    pub expects_noise: bool,
    pub digs_in_when_spotted: bool,
    pub burning_skip_health: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PersonalityTable {
    pub fonceur: PersonaBrain,
    pub prudent: PersonaBrain,
    pub artilleur: PersonaBrain,
    pub farceur: PersonaBrain,
    pub rancunier: PersonaBrain,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PersonaBrain {
    pub traits: Traits,
    pub tastes: BTreeMap<WeaponKind, i32>,
}

impl PersonaBrain {
    pub const USUAL_TASTE: i32 = USUAL_TASTE;
    pub const TASTES: RangeInclusive<i64> = POINTS;

    pub fn taste(&self, weapon: WeaponKind) -> i32 {
        self.tastes.get(&weapon).copied().unwrap_or(USUAL_TASTE)
    }
}

impl PersonalityTable {
    pub fn of(&self, personality: Personality) -> &PersonaBrain {
        match personality {
            Personality::Fonceur => &self.fonceur,
            Personality::Prudent => &self.prudent,
            Personality::Artilleur => &self.artilleur,
            Personality::Farceur => &self.farceur,
            Personality::Rancunier => &self.rancunier,
        }
    }
}

impl Tuning {
    pub fn max_destinations(&self, flood: i32) -> usize {
        if flood > 0 {
            self.destinations.max(self.flood_destinations)
        } else {
            self.destinations
        }
    }

    pub fn walk_lengths(&self, flood: i32) -> &'static [u32] {
        if flood > 0 {
            &FLOOD_WALK_LENGTHS
        } else if self.long_walks {
            &WALK_LENGTHS
        } else {
            &SHORT_WALK_LENGTHS
        }
    }

    pub fn sweeps(&self) -> &'static [Sweep] {
        &SWEEPS[..self.sweeps.min(SWEEPS.len())]
    }

    pub fn allows(&self, weapon: WeaponKind) -> bool {
        !self.forbidden.contains(&weapon)
    }

    pub fn ranged(&self) -> [(&'static str, i64, RangeInclusive<i64>); 20] {
        let (won, drawn) = self.wind_known;
        let sweeps = 1..=SWEEPS.len() as i64;
        [
            ("tick_budget", i64::from(self.tick_budget), TICK_BUDGETS),
            ("destinations", self.destinations as i64, CHOICES),
            (
                "flood_destinations",
                self.flood_destinations as i64,
                CHOICES,
            ),
            ("sweeps", self.sweeps as i64, sweeps),
            ("top", self.top as i64, CHOICES),
            ("aim_noise", i64::from(self.aim_noise), DEGREES),
            (
                "power_noise_percent",
                i64::from(self.power_noise_percent),
                PERCENT,
            ),
            ("wind_known.1", i64::from(drawn), ODDS),
            ("wind_known.0", i64::from(won), 0..=i64::from(drawn)),
            (
                "weariness_percent",
                i64::from(self.weariness_percent),
                PERCENT,
            ),
            (
                "self_damage_weight",
                i64::from(self.self_damage_weight),
                WEIGHT,
            ),
            ("kill_bonus", i64::from(self.kill_bonus), POINTS),
            ("crate_plan_bonus", i64::from(self.crate_plan_bonus), POINTS),
            ("crate_rank_bonus", i64::from(self.crate_rank_bonus), POINTS),
            (
                "approach_danger_weight",
                i64::from(self.approach_danger_weight),
                WEIGHT,
            ),
            ("solid_shot_score", i64::from(self.solid_shot_score), POINTS),
            (
                "unsafe_stay_penalty",
                i64::from(self.unsafe_stay_penalty),
                POINTS,
            ),
            (
                "spotted_stay_penalty",
                i64::from(self.spotted_stay_penalty),
                POINTS,
            ),
            ("lava_push_bonus", i64::from(self.lava_push_bonus), POINTS),
            (
                "burning_skip_health",
                i64::from(self.burning_skip_health),
                POINTS,
            ),
        ]
    }

    fn check(&self, level: &str) -> Result<(), BrainError> {
        let fields = self.ranged().map(|(name, value, range)| {
            let field = name.split_once('.').map_or(name, |(field, _)| field);
            (field, value, range)
        });
        bounded(&format!("{level}.tuning"), fields)
    }
}

impl Traits {
    pub fn ranged(&self) -> [(&'static str, i64, RangeInclusive<i64>); 7] {
        [
            (
                "low_health_percent",
                i64::from(self.low_health_percent),
                PERCENT,
            ),
            ("engage_gap", i64::from(self.engage_gap), CELLS),
            ("danger_percent", i64::from(self.danger_percent), POINTS),
            ("whim_percent", i64::from(self.whim_percent), PERCENT),
            ("patience", i64::from(self.patience), POINTS),
            ("grudge_percent", i64::from(self.grudge_percent), POINTS),
            ("cover", i64::from(self.cover), POINTS),
        ]
    }
}

fn bounded<Name: std::fmt::Display>(
    owner: &str,
    fields: impl IntoIterator<Item = (Name, i64, RangeInclusive<i64>)>,
) -> Result<(), BrainError> {
    match fields
        .into_iter()
        .find(|(_, value, range)| !range.contains(value))
    {
        None => Ok(()),
        Some((name, value, range)) => Err(BrainError::Field {
            field: format!("{owner}.{name}"),
            reason: format!(
                "{value} hors des bornes {} à {}",
                range.start(),
                range.end()
            ),
        }),
    }
}

impl Brains {
    pub fn shipped() -> &'static Arc<Brains> {
        static SHIPPED: OnceLock<Arc<Brains>> = OnceLock::new();
        SHIPPED.get_or_init(|| {
            Arc::new(postcard::from_bytes(SHIPPED_PACKED).expect("the shipped bots.bin is valid"))
        })
    }

    pub fn parse(text: &str) -> Result<Brains, BrainError> {
        let document: Value = serde_json::from_str(text).map_err(BrainError::Syntax)?;
        let brains =
            Brains::deserialize(&document).map_err(|error| faulty_field(&document, error))?;
        brains.check()?;
        Ok(brains)
    }

    pub fn packed(&self) -> Vec<u8> {
        postcard::to_allocvec(self).expect("brains serialize to postcard")
    }

    pub fn to_json(&self) -> String {
        let mut text = serde_json::to_string_pretty(self).expect("brains serialize to JSON");
        text.push('\n');
        text
    }

    pub fn level(&self, level: BotLevel) -> &LevelBrain {
        match level {
            BotLevel::Faible => &self.faible,
            BotLevel::Moyen => &self.moyen,
            BotLevel::Fort => &self.fort,
        }
    }

    fn check(&self) -> Result<(), BrainError> {
        if self.version != BRAINS_VERSION {
            return Err(BrainError::Field {
                field: "version".to_owned(),
                reason: format!("{} au lieu de {BRAINS_VERSION}", self.version),
            });
        }
        for (name, level) in [
            ("faible", &self.faible),
            ("moyen", &self.moyen),
            ("fort", &self.fort),
        ] {
            level.tuning.check(name)?;
            level.graph.validate().map_err(|error| BrainError::Field {
                field: format!("{name}.graph"),
                reason: error.to_string(),
            })?;
        }
        for (name, persona) in [
            ("fonceur", &self.personalities.fonceur),
            ("prudent", &self.personalities.prudent),
            ("artilleur", &self.personalities.artilleur),
            ("farceur", &self.personalities.farceur),
            ("rancunier", &self.personalities.rancunier),
        ] {
            bounded(
                &format!("personalities.{name}.traits"),
                persona.traits.ranged(),
            )?;
            let tastes = persona.tastes.iter().map(|(weapon, &taste)| {
                (
                    format!("{weapon:?}"),
                    i64::from(taste),
                    PersonaBrain::TASTES,
                )
            });
            bounded(&format!("personalities.{name}.tastes"), tastes)?;
        }
        Ok(())
    }
}

fn faulty_field(document: &Value, error: serde_json::Error) -> BrainError {
    let Ok(valid) = serde_json::from_str::<Value>(SHIPPED_JSON) else {
        return BrainError::Syntax(error);
    };
    let mut path = Vec::new();
    locate(&valid, document, &mut path);
    if path.is_empty() {
        return BrainError::Syntax(error);
    }
    BrainError::Field {
        field: path.join("."),
        reason: error.to_string(),
    }
}

fn locate<'a>(valid: &Value, candidate: &'a Value, path: &mut Vec<&'a str>) {
    let Value::Object(fields) = candidate else {
        return;
    };
    for (name, value) in fields {
        path.push(name);
        if Brains::deserialize(&grafted(valid, path, value)).is_err() {
            locate(valid, value, path);
            return;
        }
        path.pop();
    }
}

fn grafted(valid: &Value, path: &[&str], value: &Value) -> Value {
    let mut document = valid.clone();
    let mut target = &mut document;
    for &name in path {
        if !target.is_object() {
            *target = Value::Object(Map::new());
        }
        target = &mut target[name];
    }
    *target = value.clone();
    document
}
