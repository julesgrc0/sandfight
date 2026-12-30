use std::collections::{BTreeSet, VecDeque};
use std::ops::RangeInclusive;
use std::sync::Arc;

use sf_game::brain_graph::{MAX_BLOCKS, MAX_PERCENT, OPEN_SECTIONS};
use sf_game::{
    Block, BotLevel, Brains, CodeStep, Compare, Dial, Fact, Graph, Node, PersonaBrain, Personality,
    Traits, Tuning, WeaponKind,
};

pub const MAX_HISTORY: usize = 100;
const LEVELS: [BotLevel; 3] = [BotLevel::Faible, BotLevel::Moyen, BotLevel::Fort];
const NEW_PERCENT: i32 = 100;
const NEW_THRESHOLD: i32 = 50;
const FORBIDDEN_PREFIX: &str = "forbidden.";
const TASTES_PREFIX: &str = "tastes.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorNode {
    pub id: u16,
    pub at: (i32, i32),
    pub block: Block,
    pub next: Vec<Option<u16>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub label: String,
    pub value: i64,
    pub min: i64,
    pub max: i64,
    pub step: i64,
    pub toggle: bool,
}

impl Field {
    fn number(name: &str, label: &str, value: i64, range: RangeInclusive<i64>, step: i64) -> Field {
        Field {
            name: name.to_string(),
            label: label.to_string(),
            value,
            min: *range.start(),
            max: *range.end(),
            step,
            toggle: false,
        }
    }

    fn toggle(name: &str, label: &str, value: bool) -> Field {
        Field {
            toggle: true,
            ..Field::number(name, label, i64::from(value), 0..=1, 1)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Draft {
    brains: Brains,
    graphs: [Vec<EditorNode>; 3],
}

impl Draft {
    fn new(brains: Brains) -> Draft {
        let graphs = LEVELS.map(|level| editor_nodes(&brains.level(level).graph));
        Draft { brains, graphs }
    }

    fn touched(&self, other: &Draft) -> Vec<Option<BotLevel>> {
        let mut touched: Vec<Option<BotLevel>> = LEVELS
            .into_iter()
            .filter(|&level| {
                self.graphs[slot(level)] != other.graphs[slot(level)]
                    || self.brains.level(level).tuning != other.brains.level(level).tuning
            })
            .map(Some)
            .collect();
        if self.brains.personalities != other.brains.personalities {
            touched.push(None);
        }
        touched
    }

    fn assemble(&self) -> Result<Brains, String> {
        let mut brains = self.brains.clone();
        for level in LEVELS {
            let graph = graph_of(&self.graphs[slot(level)])
                .map_err(|id| format!("{level:?} : bloc {id} : sortie non reliée"))?;
            graph
                .validate()
                .map_err(|error| format!("{level:?} : {error}"))?;
            level_brain(&mut brains, level).graph = graph;
        }
        Ok(brains)
    }
}

fn slot(level: BotLevel) -> usize {
    match level {
        BotLevel::Faible => 0,
        BotLevel::Moyen => 1,
        BotLevel::Fort => 2,
    }
}

fn level_brain(brains: &mut Brains, level: BotLevel) -> &mut sf_game::LevelBrain {
    match level {
        BotLevel::Faible => &mut brains.faible,
        BotLevel::Moyen => &mut brains.moyen,
        BotLevel::Fort => &mut brains.fort,
    }
}

fn persona_brain(brains: &mut Brains, personality: Personality) -> &mut PersonaBrain {
    let table = &mut brains.personalities;
    match personality {
        Personality::Fonceur => &mut table.fonceur,
        Personality::Prudent => &mut table.prudent,
        Personality::Artilleur => &mut table.artilleur,
        Personality::Farceur => &mut table.farceur,
        Personality::Rancunier => &mut table.rancunier,
    }
}

fn editor_nodes(graph: &Graph) -> Vec<EditorNode> {
    graph
        .nodes
        .iter()
        .map(|node| {
            let mut next: Vec<Option<u16>> = node.next.iter().copied().map(Some).collect();
            next.resize(next.len().max(outlet_count(node.block)), None);
            EditorNode {
                id: node.id,
                at: node.at,
                block: node.block,
                next,
            }
        })
        .collect()
}

fn graph_of(nodes: &[EditorNode]) -> Result<Graph, u16> {
    let nodes = nodes
        .iter()
        .map(|node| {
            let next: Option<Vec<u16>> = node.next.iter().copied().collect();
            Ok(Node {
                id: node.id,
                at: node.at,
                block: node.block,
                next: next.ok_or(node.id)?,
            })
        })
        .collect::<Result<_, u16>>()?;
    Ok(Graph { nodes })
}

fn find(nodes: &[EditorNode], id: u16) -> Option<&EditorNode> {
    nodes.iter().find(|node| node.id == id)
}

fn find_mut(nodes: &mut [EditorNode], id: u16) -> Option<&mut EditorNode> {
    nodes.iter_mut().find(|node| node.id == id)
}

fn is_code(block: Block) -> bool {
    matches!(block, Block::Code(_))
}

fn outlet_count(block: Block) -> usize {
    match block {
        Block::Code(step) => step.outlets().len(),
        Block::Test { .. } => 2,
        Block::Adjust { .. } => 1,
    }
}

fn bounded_block(block: Block) -> Block {
    match block {
        Block::Adjust { dial, percent } => Block::Adjust {
            dial,
            percent: percent.clamp(0, MAX_PERCENT),
        },
        other => other,
    }
}

fn sections(nodes: &[EditorNode], id: u16) -> Vec<CodeStep> {
    let mut found = Vec::new();
    let mut seen = BTreeSet::new();
    let mut pending = vec![id];
    while let Some(target) = pending.pop() {
        if !seen.insert(target) {
            continue;
        }
        for node in nodes
            .iter()
            .filter(|node| node.next.contains(&Some(target)))
        {
            match node.block {
                Block::Code(step) => found.push(step),
                _ => pending.push(node.id),
            }
        }
    }
    found
}

pub struct BrainEditor {
    draft: Draft,
    saved: Draft,
    history: VecDeque<Draft>,
    undone: Vec<Draft>,
    valid: Option<Arc<Brains>>,
    problem: Option<String>,
    level: BotLevel,
    selected: Option<u16>,
    in_gesture: bool,
    gesture_recorded: bool,
}

impl BrainEditor {
    pub fn new(brains: Brains) -> BrainEditor {
        let draft = Draft::new(brains);
        let mut editor = BrainEditor {
            saved: draft.clone(),
            draft,
            history: VecDeque::new(),
            undone: Vec::new(),
            valid: None,
            problem: None,
            level: BotLevel::Faible,
            selected: None,
            in_gesture: false,
            gesture_recorded: false,
        };
        editor.refresh();
        editor
    }

    pub fn level(&self) -> BotLevel {
        self.level
    }

    pub fn set_level(&mut self, level: BotLevel) {
        self.end_gesture();
        self.level = level;
        self.selected = None;
    }

    pub fn nodes(&self) -> &[EditorNode] {
        &self.draft.graphs[slot(self.level)]
    }

    pub fn node(&self, id: u16) -> Option<&EditorNode> {
        find(self.nodes(), id)
    }

    pub fn selected(&self) -> Option<u16> {
        self.selected
    }

    pub fn select(&mut self, id: u16) -> bool {
        let known = self.node(id).is_some();
        self.selected = known.then_some(id);
        known
    }

    pub fn clear_selection(&mut self) {
        self.selected = None;
    }

    pub fn add_test(&mut self, at: (i32, i32)) -> Option<u16> {
        self.add(
            at,
            Block::Test {
                fact: Fact::OwnHealthPercent,
                compare: Compare::Below,
                value: NEW_THRESHOLD,
            },
        )
    }

    pub fn add_adjust(&mut self, at: (i32, i32)) -> Option<u16> {
        self.add(
            at,
            Block::Adjust {
                dial: Dial::Attack,
                percent: NEW_PERCENT,
            },
        )
    }

    pub fn delete_selected(&mut self) -> bool {
        let Some(node) = self.selected.and_then(|id| self.node(id)) else {
            return false;
        };
        if is_code(node.block) {
            return false;
        }
        let id = node.id;
        let heir = node.next.first().copied().flatten().filter(|&to| to != id);
        self.selected = None;
        self.change_graph(|nodes| {
            nodes.retain(|node| node.id != id);
            for link in nodes.iter_mut().flat_map(|node| node.next.iter_mut()) {
                if *link == Some(id) {
                    *link = heir;
                }
            }
        })
    }

    pub fn move_node(&mut self, id: u16, at: (i32, i32)) -> bool {
        self.change_graph(|nodes| {
            if let Some(node) = find_mut(nodes, id) {
                node.at = at;
            }
        })
    }

    pub fn link(&mut self, from: u16, outlet: usize, to: u16) -> bool {
        let (Some(source), Some(target)) = (self.node(from), self.node(to)) else {
            return false;
        };
        if outlet >= source.next.len() {
            return false;
        }
        if let Block::Code(step) = source.block {
            let expected = Block::Code(step.outlets()[outlet]);
            let open = OPEN_SECTIONS.contains(&step) && !is_code(target.block);
            if target.block != expected && !open {
                return false;
            }
        }
        self.change_graph(|nodes| {
            if let Some(node) = find_mut(nodes, from) {
                node.next[outlet] = Some(to);
            }
        })
    }

    pub fn insert_on_link(&mut self, from: u16, outlet: usize, block: u16) -> bool {
        let nodes = self.nodes();
        let (Some(source), Some(inserted)) = (find(nodes, from), find(nodes, block)) else {
            return false;
        };
        let Some(&Some(target)) = source.next.get(outlet) else {
            return false;
        };
        let loose = !is_code(inserted.block)
            && inserted.next.iter().all(Option::is_none)
            && nodes.iter().all(|node| !node.next.contains(&Some(block)));
        let held = match source.block {
            Block::Code(step) => vec![step],
            _ => sections(nodes, from),
        };
        let open = !held.is_empty() && held.iter().all(|step| OPEN_SECTIONS.contains(step));
        if !loose || !open {
            return false;
        }
        self.change_graph(|nodes| {
            if let Some(node) = find_mut(nodes, block) {
                node.next.fill(Some(target));
            }
            if let Some(node) = find_mut(nodes, from) {
                node.next[outlet] = Some(block);
            }
        })
    }

    pub fn set_block(&mut self, id: u16, block: Block) -> bool {
        if is_code(block) || self.node(id).is_none_or(|node| is_code(node.block)) {
            return false;
        }
        self.change_graph(|nodes| {
            if let Some(node) = find_mut(nodes, id) {
                let first = node.next.first().copied().flatten();
                node.block = bounded_block(block);
                node.next.resize(outlet_count(block), first);
            }
        })
    }

    pub fn allowed_facts(&self, id: u16) -> Vec<Fact> {
        let held = sections(self.nodes(), id);
        let planned = held.iter().all(|&step| step == CodeStep::Plan);
        Fact::all()
            .into_iter()
            .filter(|fact| planned || !fact.needs_plans())
            .collect()
    }

    pub fn allowed_dials(&self, id: u16) -> Vec<Dial> {
        let planned = sections(self.nodes(), id).contains(&CodeStep::Plan);
        Dial::all()
            .into_iter()
            .filter(|dial| !(planned && dial.spent_by_planning()))
            .collect()
    }

    pub fn tuning_fields(&self) -> Vec<Field> {
        tuning_fields(&self.draft.brains.level(self.level).tuning)
    }

    pub fn set_tuning(&mut self, field: &str, value: i64) -> bool {
        let Some(value) = clamped(&self.tuning_fields(), field, value) else {
            return false;
        };
        let level = self.level;
        self.change(|draft| {
            write_tuning(
                &mut level_brain(&mut draft.brains, level).tuning,
                field,
                value,
            )
        })
    }

    pub fn character_fields(&self, personality: Personality) -> Vec<Field> {
        character_fields(self.draft.brains.personalities.of(personality))
    }

    pub fn set_character(&mut self, personality: Personality, field: &str, value: i64) -> bool {
        let Some(value) = clamped(&self.character_fields(personality), field, value) else {
            return false;
        };
        self.change(|draft| {
            write_character(persona_brain(&mut draft.brains, personality), field, value);
        })
    }

    pub fn begin_gesture(&mut self) {
        self.in_gesture = true;
        self.gesture_recorded = false;
    }

    pub fn end_gesture(&mut self) {
        self.in_gesture = false;
        self.gesture_recorded = false;
    }

    pub fn undo(&mut self) -> bool {
        self.end_gesture();
        let Some(draft) = self.history.pop_back() else {
            return false;
        };
        self.undone.push(std::mem::replace(&mut self.draft, draft));
        self.refresh();
        true
    }

    pub fn redo(&mut self) -> bool {
        self.end_gesture();
        let Some(draft) = self.undone.pop() else {
            return false;
        };
        self.history
            .push_back(std::mem::replace(&mut self.draft, draft));
        self.refresh();
        true
    }

    pub fn undo_touching(&mut self) -> Vec<Option<BotLevel>> {
        let before = self.draft.clone();
        self.undo();
        before.touched(&self.draft)
    }

    pub fn redo_touching(&mut self) -> Vec<Option<BotLevel>> {
        let before = self.draft.clone();
        self.redo();
        before.touched(&self.draft)
    }

    pub fn problem(&self) -> Option<String> {
        self.problem.clone()
    }

    pub fn brains(&self) -> Option<Arc<Brains>> {
        self.valid.clone()
    }

    pub fn is_dirty(&self) -> bool {
        self.draft != self.saved
    }

    pub fn file_text(&self) -> String {
        self.file_brains().to_json()
    }

    pub fn file_bytes(&self) -> Vec<u8> {
        self.file_brains().packed()
    }

    fn file_brains(&self) -> &Brains {
        self.valid.as_deref().unwrap_or(&self.draft.brains)
    }

    pub fn mark_saved(&mut self) {
        self.saved = self.draft.clone();
    }

    fn add(&mut self, at: (i32, i32), block: Block) -> Option<u16> {
        if self.nodes().len() >= MAX_BLOCKS {
            return None;
        }
        let id = (1..=u16::MAX).find(|&id| self.node(id).is_none())?;
        self.change_graph(|nodes| {
            nodes.push(EditorNode {
                id,
                at,
                block,
                next: vec![None; outlet_count(block)],
            });
        });
        self.selected = Some(id);
        Some(id)
    }

    fn change_graph(&mut self, apply: impl FnOnce(&mut Vec<EditorNode>)) -> bool {
        let level = self.level;
        self.change(|draft| apply(&mut draft.graphs[slot(level)]))
    }

    fn change(&mut self, apply: impl FnOnce(&mut Draft)) -> bool {
        let mut draft = self.draft.clone();
        apply(&mut draft);
        if draft == self.draft {
            return false;
        }
        let before = std::mem::replace(&mut self.draft, draft);
        if !(self.in_gesture && self.gesture_recorded) {
            self.history.push_back(before);
            while self.history.len() > MAX_HISTORY {
                self.history.pop_front();
            }
            self.gesture_recorded = self.in_gesture;
        } else if self.history.back() == Some(&self.draft) {
            self.history.pop_back();
            self.gesture_recorded = false;
        }
        self.undone.clear();
        self.refresh();
        true
    }

    fn refresh(&mut self) {
        match self.draft.assemble() {
            Ok(brains) => {
                self.valid = Some(Arc::new(brains));
                self.problem = None;
            }
            Err(problem) => self.problem = Some(problem),
        }
        if self.selected.is_some_and(|id| self.node(id).is_none()) {
            self.selected = None;
        }
    }
}

fn clamped(fields: &[Field], name: &str, value: i64) -> Option<i64> {
    fields
        .iter()
        .find(|field| field.name == name)
        .map(|field| value.clamp(field.min, field.max))
}

fn tuning_label(name: &str) -> (&'static str, i64) {
    match name {
        "tick_budget" => ("Budget de ticks simulés", 1000),
        "destinations" => ("Destinations", 1),
        "flood_destinations" => ("Destinations en crue", 1),
        "sweeps" => ("Balayages de visée", 1),
        "top" => ("Tirs retenus", 1),
        "aim_noise" => ("Erreur d'angle (degrés)", 1),
        "power_noise_percent" => ("Erreur de puissance (%)", 1),
        "wind_known.1" => ("Vent connu : sur", 1),
        "wind_known.0" => ("Vent connu : chances", 1),
        "weariness_percent" => ("Lassitude (%)", 1),
        "self_damage_weight" => ("Poids des dégâts subis", 1),
        "kill_bonus" => ("Prime d'élimination", 5),
        "crate_plan_bonus" => ("Prime de caisse (plan)", 5),
        "crate_rank_bonus" => ("Prime de caisse (classement)", 5),
        "approach_danger_weight" => ("Poids du danger en approche", 1),
        "solid_shot_score" => ("Score d'un tir franc", 1),
        "unsafe_stay_penalty" => ("Malus : rester exposé", 5),
        "spotted_stay_penalty" => ("Malus : rester repéré", 5),
        "lava_push_bonus" => ("Prime de poussée dans la lave", 5),
        "burning_skip_health" => ("En feu : passe son tour sous (PV)", 5),
        _ => ("", 1),
    }
}

fn tuning_fields(tuning: &Tuning) -> Vec<Field> {
    let numbers = tuning.ranged().into_iter().map(|(name, value, range)| {
        let (label, step) = tuning_label(name);
        Field::number(name, label, value, range, step)
    });
    let switches = [
        ("long_walks", "Longues marches", tuning.long_walks),
        ("drives", "Conduit les engins", tuning.drives),
        ("height_sense", "Sens de la hauteur", tuning.height_sense),
        ("simple_retreat", "Retraite simple", tuning.simple_retreat),
        ("weighs_knockback", "Juge le recul", tuning.weighs_knockback),
        ("reranks_shots", "Reclasse les tirs", tuning.reranks_shots),
        ("expects_noise", "Anticipe son erreur", tuning.expects_noise),
        (
            "digs_in_when_spotted",
            "Creuse s'il est repéré",
            tuning.digs_in_when_spotted,
        ),
        (
            "spreads_bouncing_aims",
            "Disperse les tirs à rebond",
            tuning.spreads_bouncing_aims,
        ),
    ]
    .map(|(name, label, value)| Field::toggle(name, label, value));
    let forbidden = WeaponKind::ALL.into_iter().map(|weapon| {
        Field::toggle(
            &format!("{FORBIDDEN_PREFIX}{weapon:?}"),
            &format!("Interdit : {}", weapon.spec().name_fr),
            !tuning.allows(weapon),
        )
    });
    numbers.chain(switches).chain(forbidden).collect()
}

fn weapon_named(name: &str) -> Option<WeaponKind> {
    WeaponKind::ALL
        .into_iter()
        .find(|weapon| format!("{weapon:?}") == name)
}

fn write_tuning(tuning: &mut Tuning, name: &str, value: i64) {
    let on = value != 0;
    let small = value as i32;
    match name {
        "tick_budget" => tuning.tick_budget = value as u32,
        "destinations" => tuning.destinations = value as usize,
        "flood_destinations" => tuning.flood_destinations = value as usize,
        "sweeps" => tuning.sweeps = value as usize,
        "top" => tuning.top = value as usize,
        "aim_noise" => tuning.aim_noise = small,
        "power_noise_percent" => tuning.power_noise_percent = small,
        "wind_known.0" => tuning.wind_known.0 = value as u32,
        "wind_known.1" => {
            let drawn = value as u32;
            tuning.wind_known = (tuning.wind_known.0.min(drawn), drawn);
        }
        "weariness_percent" => tuning.weariness_percent = small,
        "self_damage_weight" => tuning.self_damage_weight = small,
        "kill_bonus" => tuning.kill_bonus = small,
        "crate_plan_bonus" => tuning.crate_plan_bonus = small,
        "crate_rank_bonus" => tuning.crate_rank_bonus = small,
        "approach_danger_weight" => tuning.approach_danger_weight = small,
        "solid_shot_score" => tuning.solid_shot_score = small,
        "unsafe_stay_penalty" => tuning.unsafe_stay_penalty = small,
        "spotted_stay_penalty" => tuning.spotted_stay_penalty = small,
        "lava_push_bonus" => tuning.lava_push_bonus = small,
        "burning_skip_health" => tuning.burning_skip_health = small,
        "long_walks" => tuning.long_walks = on,
        "drives" => tuning.drives = on,
        "height_sense" => tuning.height_sense = on,
        "simple_retreat" => tuning.simple_retreat = on,
        "weighs_knockback" => tuning.weighs_knockback = on,
        "reranks_shots" => tuning.reranks_shots = on,
        "expects_noise" => tuning.expects_noise = on,
        "digs_in_when_spotted" => tuning.digs_in_when_spotted = on,
        "spreads_bouncing_aims" => tuning.spreads_bouncing_aims = on,
        _ => {
            if let Some(weapon) = name.strip_prefix(FORBIDDEN_PREFIX).and_then(weapon_named) {
                if !on {
                    tuning.forbidden.retain(|&held| held != weapon);
                } else if tuning.allows(weapon) {
                    tuning.forbidden.push(weapon);
                }
            }
        }
    }
}

fn trait_label(name: &str) -> (&'static str, i64) {
    match name {
        "low_health_percent" => ("Seuil de santé basse (%)", 5),
        "engage_gap" => ("Distance d'engagement", 10),
        "danger_percent" => ("Poids du danger (%)", 5),
        "whim_percent" => ("Caprice (%)", 1),
        "patience" => ("Patience", 1),
        "grudge_percent" => ("Rancune (%)", 5),
        "cover" => ("Goût de l'abri", 1),
        _ => ("", 1),
    }
}

fn character_fields(persona: &PersonaBrain) -> Vec<Field> {
    let traits = persona
        .traits
        .ranged()
        .into_iter()
        .map(|(name, value, range)| {
            let (label, step) = trait_label(name);
            Field::number(name, label, value, range, step)
        });
    let tastes = WeaponKind::ALL.into_iter().map(|weapon| {
        Field::number(
            &format!("{TASTES_PREFIX}{weapon:?}"),
            &format!("Goût : {}", weapon.spec().name_fr),
            i64::from(persona.taste(weapon)),
            PersonaBrain::TASTES,
            5,
        )
    });
    traits.chain(tastes).collect()
}

fn write_character(persona: &mut PersonaBrain, name: &str, value: i64) {
    if let Some(weapon) = name.strip_prefix(TASTES_PREFIX).and_then(weapon_named) {
        let taste = value as i32;
        if taste != persona.taste(weapon) {
            if taste == PersonaBrain::USUAL_TASTE {
                persona.tastes.remove(&weapon);
            } else {
                persona.tastes.insert(weapon, taste);
            }
        }
        return;
    }
    write_trait(&mut persona.traits, name, value);
}

fn write_trait(traits: &mut Traits, name: &str, value: i64) {
    match name {
        "low_health_percent" => traits.low_health_percent = value as i32,
        "engage_gap" => traits.engage_gap = value as i32,
        "danger_percent" => traits.danger_percent = value as i32,
        "whim_percent" => traits.whim_percent = value as u32,
        "patience" => traits.patience = value as u32,
        "grudge_percent" => traits.grudge_percent = value as i32,
        "cover" => traits.cover = value as i32,
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ASSESS: u16 = 1;
    const VEHICLES: u16 = 2;
    const PLAN: u16 = 3;
    const CHOOSE: u16 = 4;
    const MOVE: u16 = 5;

    fn editor() -> BrainEditor {
        BrainEditor::new(Brains::shipped().as_ref().clone())
    }

    fn next(editor: &BrainEditor, id: u16) -> Vec<Option<u16>> {
        editor.node(id).unwrap().next.clone()
    }

    fn inserted_test(editor: &mut BrainEditor, from: u16) -> u16 {
        let id = editor.add_test((100, 100)).unwrap();
        assert!(editor.insert_on_link(from, 0, id));
        id
    }

    #[test]
    fn a_new_block_is_unlinked_and_never_applied() {
        let mut editor = editor();
        let before = editor.file_text();
        let id = editor.add_adjust((300, 40)).unwrap();
        assert_eq!(editor.selected(), Some(id));
        assert_eq!(next(&editor, id), vec![None]);
        assert_eq!(
            editor.problem(),
            Some(format!("Faible : bloc {id} : sortie non reliée"))
        );
        assert_eq!(editor.file_text(), before);
        assert_eq!(*editor.brains().unwrap(), **Brains::shipped());
        assert!(editor.is_dirty());
    }

    #[test]
    fn a_brain_that_was_never_valid_is_not_handed_out() {
        let mut brains = Brains::shipped().as_ref().clone();
        brains.fort.graph.nodes[0].next.clear();
        let editor = BrainEditor::new(brains);
        assert_eq!(
            editor.problem(),
            Some("Fort : bloc 1 : sortie non reliée".to_string())
        );
        assert!(editor.brains().is_none());
    }

    #[test]
    fn inserting_on_a_link_keeps_the_graph_valid() {
        let mut editor = editor();
        let test = inserted_test(&mut editor, ASSESS);
        assert_eq!(next(&editor, ASSESS), vec![Some(test)]);
        assert_eq!(next(&editor, test), vec![Some(VEHICLES), Some(VEHICLES)]);
        assert_eq!(editor.problem(), None);
        let adjust = editor.add_adjust((0, 0)).unwrap();
        assert!(editor.insert_on_link(test, 1, adjust));
        assert_eq!(next(&editor, test), vec![Some(VEHICLES), Some(adjust)]);
        assert_eq!(next(&editor, adjust), vec![Some(VEHICLES)]);
        assert_eq!(editor.problem(), None);
        assert_eq!(editor.brains().unwrap().faible.graph.nodes.len(), 13);
    }

    #[test]
    fn inserting_is_refused_after_the_choice_and_for_linked_blocks() {
        let mut editor = editor();
        let test = editor.add_test((0, 0)).unwrap();
        assert!(!editor.insert_on_link(CHOOSE, 0, test));
        assert!(!editor.insert_on_link(MOVE, 0, test));
        assert!(!editor.insert_on_link(ASSESS, 0, VEHICLES));
        assert!(!editor.insert_on_link(ASSESS, 3, test));
        assert!(editor.insert_on_link(PLAN, 0, test));
        assert!(!editor.insert_on_link(ASSESS, 0, test));
    }

    #[test]
    fn deleting_closes_the_link_on_the_first_outlet() {
        let mut editor = editor();
        let test = inserted_test(&mut editor, VEHICLES);
        editor.select(test);
        assert!(editor.delete_selected());
        assert_eq!(next(&editor, VEHICLES), vec![Some(PLAN)]);
        assert_eq!(editor.selected(), None);
        assert_eq!(editor.problem(), None);
        assert!(!editor.is_dirty());
    }

    #[test]
    fn code_blocks_move_but_are_neither_deleted_nor_rewired() {
        let mut editor = editor();
        assert!(editor.select(ASSESS));
        assert!(!editor.delete_selected());
        assert!(!editor.link(ASSESS, 0, PLAN));
        assert!(!editor.set_block(
            ASSESS,
            Block::Adjust {
                dial: Dial::Attack,
                percent: 100
            }
        ));
        let adjust = editor.add_adjust((0, 0)).unwrap();
        assert!(!editor.link(CHOOSE, 0, adjust));
        assert!(!editor.set_block(adjust, Block::Code(CodeStep::Aim)));
        assert!(editor.link(ASSESS, 0, adjust));
        assert!(editor.link(adjust, 0, VEHICLES));
        assert_eq!(editor.problem(), None);
        assert!(editor.move_node(ASSESS, (40, 60)));
        assert_eq!(editor.node(ASSESS).unwrap().at, (40, 60));
        assert!(!editor.link(adjust, 1, VEHICLES));
        assert!(!editor.link(adjust, 0, 999));
    }

    #[test]
    fn loops_orphans_and_wrong_targets_name_their_block() {
        let mut editor = editor();
        let first = inserted_test(&mut editor, ASSESS);
        assert!(editor.link(first, 1, first));
        assert_eq!(
            editor.problem(),
            Some(format!("Faible : boucle sans bloc de code au bloc {first}"))
        );
        assert!(editor.link(first, 1, PLAN));
        assert!(editor.problem().unwrap().contains(&format!("bloc {PLAN}")));
        assert!(editor.undo());
        assert!(editor.undo());
        assert_eq!(editor.problem(), None);
        assert!(editor.link(ASSESS, 0, VEHICLES));
        assert_eq!(
            editor.problem(),
            Some(format!("Faible : bloc {first} relié à aucun bloc de code"))
        );
    }

    #[test]
    fn late_facts_and_dials_are_not_offered() {
        let mut editor = editor();
        let early = inserted_test(&mut editor, ASSESS);
        assert!(!editor.allowed_facts(early).contains(&Fact::BestScore));
        assert!(!editor.allowed_facts(early).contains(&Fact::KillAvailable));
        assert!(editor.allowed_facts(early).contains(&Fact::Danger));
        assert!(editor.allowed_dials(early).contains(&Dial::Danger));
        let late = inserted_test(&mut editor, PLAN);
        assert!(editor.allowed_facts(late).contains(&Fact::BestScore));
        assert!(!editor.allowed_dials(late).contains(&Dial::Danger));
        assert!(
            !editor
                .allowed_dials(late)
                .contains(&Dial::Weapon(WeaponKind::ALL[0]))
        );
        assert!(editor.allowed_dials(late).contains(&Dial::Attack));
        let loose = editor.add_test((0, 0)).unwrap();
        assert_eq!(editor.allowed_facts(loose), Fact::all());
        assert_eq!(editor.allowed_dials(loose), Dial::all());
    }

    #[test]
    fn a_drag_is_one_undo_step() {
        let mut editor = editor();
        let start = editor.node(ASSESS).unwrap().at;
        editor.begin_gesture();
        assert!(editor.move_node(ASSESS, (10, 10)));
        assert!(editor.move_node(ASSESS, (20, 20)));
        editor.end_gesture();
        editor.begin_gesture();
        assert!(editor.set_tuning("kill_bonus", 60));
        assert!(editor.set_tuning("kill_bonus", 70));
        editor.end_gesture();
        assert!(editor.undo());
        assert_eq!(editor.node(ASSESS).unwrap().at, (20, 20));
        assert!(editor.undo());
        assert_eq!(editor.node(ASSESS).unwrap().at, start);
        assert!(!editor.undo());
        assert!(!editor.is_dirty());
        editor.begin_gesture();
        assert!(editor.move_node(ASSESS, (10, 10)));
        assert!(editor.move_node(ASSESS, start));
        editor.end_gesture();
        assert!(!editor.undo());
    }

    #[test]
    fn the_history_is_bounded() {
        let mut editor = editor();
        for step in 0..MAX_HISTORY as i32 + 20 {
            assert!(editor.move_node(ASSESS, (step + 1, 0)));
        }
        let mut undone = 0;
        while editor.undo() {
            undone += 1;
        }
        assert_eq!(undone, MAX_HISTORY);
    }

    #[test]
    fn undoing_to_the_saved_state_makes_the_page_clean() {
        let mut editor = editor();
        assert!(!editor.is_dirty());
        assert!(editor.move_node(ASSESS, (10, 10)));
        editor.mark_saved();
        assert!(!editor.is_dirty());
        assert!(editor.move_node(ASSESS, (20, 20)));
        assert!(editor.is_dirty());
        assert!(editor.undo());
        assert!(!editor.is_dirty());
        assert!(editor.redo());
        assert!(editor.is_dirty());
        assert!(!editor.redo());
    }

    #[test]
    fn each_level_keeps_its_own_graph() {
        let mut editor = editor();
        assert_eq!(editor.level(), BotLevel::Faible);
        editor.add_test((0, 0)).unwrap();
        editor.set_level(BotLevel::Fort);
        assert_eq!(editor.selected(), None);
        assert_eq!(editor.nodes().len(), 13);
        assert!(editor.problem().unwrap().starts_with("Faible : "));
    }

    #[test]
    fn the_file_text_reads_back_without_loss() {
        let mut editor = editor();
        editor.set_level(BotLevel::Moyen);
        let test = inserted_test(&mut editor, PLAN);
        assert!(editor.set_block(
            test,
            Block::Test {
                fact: Fact::BestScore,
                compare: Compare::AtLeast,
                value: 40
            }
        ));
        assert!(editor.set_tuning("aim_noise", 17));
        assert!(editor.set_character(Personality::Prudent, "cover", 12));
        let brains = editor.brains().unwrap();
        assert_eq!(editor.file_text(), brains.to_json());
        assert_eq!(Brains::parse(&editor.file_text()).unwrap(), *brains);
        assert_eq!(brains.moyen.tuning.aim_noise, 17);
        assert_eq!(brains.personalities.prudent.traits.cover, 12);
    }

    #[test]
    fn adjust_percents_stay_in_bounds() {
        let mut editor = editor();
        let adjust = editor.add_adjust((0, 0)).unwrap();
        assert!(editor.set_block(
            adjust,
            Block::Adjust {
                dial: Dial::Attack,
                percent: 9000
            }
        ));
        assert_eq!(
            editor.node(adjust).unwrap().block,
            Block::Adjust {
                dial: Dial::Attack,
                percent: MAX_PERCENT
            }
        );
        assert!(editor.set_block(
            adjust,
            Block::Test {
                fact: Fact::Danger,
                compare: Compare::Below,
                value: 1
            }
        ));
        assert_eq!(next(&editor, adjust), vec![None, None]);
    }

    fn keys<T: serde::Serialize>(value: &T) -> Vec<String> {
        serde_json::to_value(value)
            .unwrap()
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect()
    }

    fn covers(fields: &[Field], key: &str) -> bool {
        fields.iter().any(|field| {
            field
                .name
                .strip_prefix(key)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
        })
    }

    #[test]
    fn every_tuning_field_is_exposed_and_bounded() {
        let mut editor = editor();
        let fields = editor.tuning_fields();
        for key in keys(&Brains::shipped().faible.tuning) {
            assert!(covers(&fields, &key), "{key}");
        }
        for field in fields {
            assert!(!field.label.is_empty() && field.step > 0, "{}", field.name);
            for (asked, pick_max) in [(i64::MIN, false), (i64::MAX, true)] {
                editor.set_tuning(&field.name, asked);
                let now = editor
                    .tuning_fields()
                    .into_iter()
                    .find(|held| held.name == field.name)
                    .unwrap();
                assert_eq!(
                    now.value,
                    if pick_max { now.max } else { now.min },
                    "{}",
                    field.name
                );
                Brains::parse(&editor.file_text()).unwrap();
            }
        }
        assert!(!editor.set_tuning("nothing", 1));
    }

    #[test]
    fn every_character_field_is_exposed_and_bounded() {
        let mut editor = editor();
        for personality in Personality::ALL {
            let fields = editor.character_fields(personality);
            let persona = Brains::shipped().personalities.of(personality);
            for key in keys(&persona.traits) {
                assert!(covers(&fields, &key), "{key}");
            }
            assert_eq!(
                fields
                    .iter()
                    .filter(|field| field.name.starts_with("tastes."))
                    .count(),
                WeaponKind::COUNT
            );
            for field in fields {
                for asked in [i64::MIN, i64::MAX] {
                    editor.set_character(personality, &field.name, asked);
                    Brains::parse(&editor.file_text()).unwrap();
                }
                let held = editor
                    .character_fields(personality)
                    .into_iter()
                    .find(|held| held.name == field.name)
                    .unwrap();
                assert_eq!(held.value, held.max, "{}", field.name);
            }
        }
        assert!(!editor.set_character(Personality::Fonceur, "nothing", 1));
    }
}
