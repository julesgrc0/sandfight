use crate::bot::BotState;
use crate::weapon::WeaponKind;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const MAX_BLOCKS: usize = 64;
pub const MAX_PERCENT: i32 = 400;
const NEUTRAL: i32 = 100;
const PLAIN_DIALS: usize = 9;
const DIALS: usize = PLAIN_DIALS + WeaponKind::COUNT;
pub const OPEN_SECTIONS: [CodeStep; 3] = [CodeStep::Assess, CodeStep::Vehicles, CodeStep::Plan];

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CodeStep {
    Assess,
    Vehicles,
    Plan,
    Choose,
    Move,
    Aim,
    Check,
    Forecast,
    Fire,
    Retreat,
    EndTurn,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SourceRef {
    pub file: &'static str,
    pub item: &'static str,
}

impl CodeStep {
    pub const ALL: [CodeStep; 11] = [
        CodeStep::Assess,
        CodeStep::Vehicles,
        CodeStep::Plan,
        CodeStep::Choose,
        CodeStep::Move,
        CodeStep::Aim,
        CodeStep::Check,
        CodeStep::Forecast,
        CodeStep::Fire,
        CodeStep::Retreat,
        CodeStep::EndTurn,
    ];

    pub fn outlets(self) -> &'static [CodeStep] {
        use CodeStep::*;
        match self {
            Assess => &[Vehicles],
            Vehicles => &[Plan],
            Plan => &[Choose],
            Choose => &[Move, Aim, Fire, Assess, EndTurn],
            Move => &[Aim, Fire, Assess, EndTurn],
            Aim => &[Check, Fire, Move, Assess, EndTurn],
            Check => &[Forecast, Fire, Aim, Assess, EndTurn],
            Forecast => &[Fire, Assess, EndTurn],
            Fire => &[Check, Move, Aim, Retreat, Assess, EndTurn],
            Retreat => &[Assess],
            EndTurn => &[Assess],
        }
    }

    pub fn source(self) -> SourceRef {
        let (file, item) = match self {
            CodeStep::Assess => ("bot.rs", "fn scout"),
            CodeStep::Vehicles => ("bot.rs", "fn consider_vehicles"),
            CodeStep::Plan => ("bot_planner.rs", "fn explore"),
            CodeStep::Choose => ("bot.rs", "fn choose"),
            CodeStep::Move => ("bot.rs", "fn act"),
            CodeStep::Aim => ("bot.rs", "fn aim_input"),
            CodeStep::Check => ("bot_planner.rs", "fn shot_is_safe_for"),
            CodeStep::Forecast => ("bot.rs", "fn weigh"),
            CodeStep::Fire => ("bot.rs", "fn fire"),
            CodeStep::Retreat => ("bot.rs", "fn retreat"),
            CodeStep::EndTurn => ("bot.rs", "fn end_turn"),
        };
        SourceRef { file, item }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fact {
    OwnHealthPercent,
    UnitsLeft,
    EnemyCount,
    NearestEnemy,
    NearestCrate,
    Danger,
    Flood,
    FruitlessTurns,
    HealthLead,
    Ammo(WeaponKind),
    BestScore,
    KillAvailable,
}

impl Fact {
    pub fn needs_plans(self) -> bool {
        matches!(self, Fact::BestScore | Fact::KillAvailable)
    }
}

impl Fact {
    pub fn all() -> Vec<Fact> {
        [
            Fact::OwnHealthPercent,
            Fact::UnitsLeft,
            Fact::EnemyCount,
            Fact::NearestEnemy,
            Fact::NearestCrate,
            Fact::Danger,
            Fact::Flood,
            Fact::FruitlessTurns,
            Fact::HealthLead,
            Fact::BestScore,
            Fact::KillAvailable,
        ]
        .into_iter()
        .chain(WeaponKind::ALL.into_iter().map(Fact::Ammo))
        .collect()
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Compare {
    Below,
    AtLeast,
}

impl Compare {
    pub fn holds(self, read: i32, value: i32) -> bool {
        match self {
            Compare::Below => read < value,
            Compare::AtLeast => read >= value,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dial {
    Danger,
    Engage,
    Crates,
    Cover,
    Whim,
    Weapon(WeaponKind),
    Attack,
    Collect,
    Reposition,
    Retreat,
}

impl Dial {
    pub(crate) fn of_state(state: BotState) -> Option<Dial> {
        match state {
            BotState::Aim => Some(Dial::Attack),
            BotState::Collect => Some(Dial::Collect),
            BotState::Reposition => Some(Dial::Reposition),
            BotState::Retreat => Some(Dial::Retreat),
            BotState::Assess | BotState::Fire | BotState::EndTurn => None,
        }
    }

    pub fn all() -> Vec<Dial> {
        [
            Dial::Danger,
            Dial::Engage,
            Dial::Crates,
            Dial::Cover,
            Dial::Whim,
            Dial::Attack,
            Dial::Collect,
            Dial::Reposition,
            Dial::Retreat,
        ]
        .into_iter()
        .chain(WeaponKind::ALL.into_iter().map(Dial::Weapon))
        .collect()
    }

    pub fn spent_by_planning(self) -> bool {
        matches!(
            self,
            Dial::Danger | Dial::Engage | Dial::Crates | Dial::Weapon(_)
        )
    }

    fn index(self) -> usize {
        match self {
            Dial::Danger => 0,
            Dial::Engage => 1,
            Dial::Crates => 2,
            Dial::Cover => 3,
            Dial::Whim => 4,
            Dial::Attack => 5,
            Dial::Collect => 6,
            Dial::Reposition => 7,
            Dial::Retreat => 8,
            Dial::Weapon(weapon) => PLAIN_DIALS + weapon.index(),
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Policy {
    percents: [i32; DIALS],
}

impl Default for Policy {
    fn default() -> Policy {
        Policy {
            percents: [NEUTRAL; DIALS],
        }
    }
}

impl Policy {
    pub fn percent(&self, dial: Dial) -> i32 {
        self.percents[dial.index()]
    }

    pub(crate) fn scale(&self, dial: Dial, value: i32) -> i32 {
        scaled(value, self.percent(dial))
    }

    pub fn weigh_plan(&self, dial: Dial, score: i32) -> i32 {
        let percent = self.percent(dial);
        if score < 0 {
            scaled(score, (2 * NEUTRAL - percent).max(0))
        } else {
            scaled(score, percent)
        }
    }

    fn turn(&mut self, dial: Dial, percent: i32) {
        let held = &mut self.percents[dial.index()];
        *held = scaled(*held, percent).clamp(0, MAX_PERCENT);
    }

    pub(crate) fn then(mut self, later: &Policy) -> Policy {
        for (held, &percent) in self.percents.iter_mut().zip(&later.percents) {
            *held = scaled(*held, percent).clamp(0, MAX_PERCENT);
        }
        self
    }
}

fn scaled(value: i32, percent: i32) -> i32 {
    let product = i64::from(value) * i64::from(percent) / i64::from(NEUTRAL);
    product.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
pub enum Block {
    Code(CodeStep),
    Test {
        fact: Fact,
        compare: Compare,
        value: i32,
    },
    Adjust {
        dial: Dial,
        percent: i32,
    },
}

impl Block {
    fn outlet_count(&self) -> usize {
        match self {
            Block::Code(step) => step.outlets().len(),
            Block::Test { .. } => 2,
            Block::Adjust { .. } => 1,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub id: u16,
    pub at: (i32, i32),
    pub block: Block,
    pub next: Vec<u16>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Graph {
    pub nodes: Vec<Node>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Walked {
    pub policy: Policy,
    pub path: Vec<u16>,
    pub reached: CodeStep,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum GraphError {
    #[error("{0} blocs, {MAX_BLOCKS} au plus")]
    TooManyBlocks(usize),
    #[error("deux blocs portent le numéro {0}")]
    DuplicateId(u16),
    #[error("le bloc de code {step:?} doit figurer une fois, pas {count}")]
    CodeCount { step: CodeStep, count: usize },
    #[error("bloc {node} : sortie non reliée, {found} au lieu de {expected}")]
    Outlets {
        node: u16,
        expected: usize,
        found: usize,
    },
    #[error("bloc {node} : sortie non reliée, le bloc {target} n'existe pas")]
    Unknown { node: u16, target: u16 },
    #[error("bloc {node} : {percent} hors des bornes 0 à {MAX_PERCENT}")]
    Percent { node: u16, percent: i32 },
    #[error("boucle sans bloc de code au bloc {0}")]
    Loop(u16),
    #[error(
        "bloc {0} : un bloc modifiable n'est permis qu'entre Assess et Plan ou entre Plan et Choose"
    )]
    Misplaced(u16),
    #[error("bloc {0} : ce fait n'est connu qu'entre Plan et Choose")]
    LateFact(u16),
    #[error("bloc {0} : ce cadran n'agit plus entre Plan et Choose")]
    LateDial(u16),
    #[error("bloc {node} : la sortie doit mener au bloc de code {expected:?}")]
    Target { node: u16, expected: CodeStep },
    #[error("bloc {0} relié à aucun bloc de code")]
    Orphan(u16),
}

impl Graph {
    pub fn node(&self, id: u16) -> Option<&Node> {
        self.nodes.iter().find(|node| node.id == id)
    }

    fn code(&self, step: CodeStep) -> Option<&Node> {
        self.nodes
            .iter()
            .find(|node| node.block == Block::Code(step))
    }

    pub fn walk(&self, from: CodeStep, facts: &dyn Fn(Fact) -> i32) -> Walked {
        let mut walked = Walked {
            policy: Policy::default(),
            path: Vec::new(),
            reached: from,
        };
        let Some(start) = self.code(from) else {
            return walked;
        };
        walked.path.push(start.id);
        let mut outlet = start.next.first();
        for _ in 0..self.nodes.len() {
            let Some(node) = outlet.and_then(|&id| self.node(id)) else {
                break;
            };
            walked.path.push(node.id);
            outlet = match node.block {
                Block::Code(step) => {
                    walked.reached = step;
                    break;
                }
                Block::Test {
                    fact,
                    compare,
                    value,
                } => node
                    .next
                    .get(usize::from(!compare.holds(facts(fact), value))),
                Block::Adjust { dial, percent } => {
                    walked.policy.turn(dial, percent);
                    node.next.first()
                }
            };
        }
        walked
    }

    pub fn validate(&self) -> Result<(), GraphError> {
        self.check_blocks()?;
        self.check_loops()?;
        self.check_links()
    }

    fn check_blocks(&self) -> Result<(), GraphError> {
        if self.nodes.len() > MAX_BLOCKS {
            return Err(GraphError::TooManyBlocks(self.nodes.len()));
        }
        let mut ids = BTreeSet::new();
        if let Some(node) = self.nodes.iter().find(|node| !ids.insert(node.id)) {
            return Err(GraphError::DuplicateId(node.id));
        }
        for step in CodeStep::ALL {
            let count = self
                .nodes
                .iter()
                .filter(|node| node.block == Block::Code(step))
                .count();
            if count != 1 {
                return Err(GraphError::CodeCount { step, count });
            }
        }
        for node in &self.nodes {
            let expected = node.block.outlet_count();
            if node.next.len() != expected {
                return Err(GraphError::Outlets {
                    node: node.id,
                    expected,
                    found: node.next.len(),
                });
            }
            if let Some(&target) = node.next.iter().find(|target| !ids.contains(target)) {
                return Err(GraphError::Unknown {
                    node: node.id,
                    target,
                });
            }
            if let Block::Adjust { percent, .. } = node.block
                && !(0..=MAX_PERCENT).contains(&percent)
            {
                return Err(GraphError::Percent {
                    node: node.id,
                    percent,
                });
            }
        }
        Ok(())
    }

    fn check_loops(&self) -> Result<(), GraphError> {
        let mut cleared = BTreeSet::new();
        let mut entered = BTreeSet::new();
        self.nodes
            .iter()
            .try_for_each(|node| self.descend(node, &mut entered, &mut cleared))
    }

    fn descend(
        &self,
        node: &Node,
        entered: &mut BTreeSet<u16>,
        cleared: &mut BTreeSet<u16>,
    ) -> Result<(), GraphError> {
        if matches!(node.block, Block::Code(_)) || cleared.contains(&node.id) {
            return Ok(());
        }
        if !entered.insert(node.id) {
            return Err(GraphError::Loop(node.id));
        }
        for &id in &node.next {
            if let Some(target) = self.node(id) {
                self.descend(target, entered, cleared)?;
            }
        }
        cleared.insert(node.id);
        Ok(())
    }

    fn check_links(&self) -> Result<(), GraphError> {
        let mut linked = BTreeSet::new();
        for node in &self.nodes {
            let Block::Code(step) = node.block else {
                continue;
            };
            for (&first, &expected) in node.next.iter().zip(step.outlets()) {
                self.check_outlet(step, expected, first, &mut linked)?;
            }
        }
        match self
            .nodes
            .iter()
            .find(|node| !matches!(node.block, Block::Code(_)) && !linked.contains(&node.id))
        {
            Some(node) => Err(GraphError::Orphan(node.id)),
            None => Ok(()),
        }
    }

    fn check_outlet(
        &self,
        source: CodeStep,
        expected: CodeStep,
        first: u16,
        linked: &mut BTreeSet<u16>,
    ) -> Result<(), GraphError> {
        let mut pending = vec![first];
        let mut seen = BTreeSet::new();
        while let Some(id) = pending.pop() {
            let Some(node) = self.node(id) else {
                continue;
            };
            if let Block::Code(step) = node.block {
                if step != expected {
                    return Err(GraphError::Target { node: id, expected });
                }
                continue;
            }
            if !OPEN_SECTIONS.contains(&source) {
                return Err(GraphError::Misplaced(id));
            }
            if let Block::Test { fact, .. } = node.block
                && fact.needs_plans()
                && source != CodeStep::Plan
            {
                return Err(GraphError::LateFact(id));
            }
            if let Block::Adjust { dial, .. } = node.block
                && dial.spent_by_planning()
                && source == CodeStep::Plan
            {
                return Err(GraphError::LateDial(id));
            }
            if seen.insert(id) {
                linked.insert(id);
                pending.extend(&node.next);
            }
        }
        Ok(())
    }
}
