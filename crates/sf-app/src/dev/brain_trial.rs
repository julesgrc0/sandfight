use std::mem::discriminant;
use std::sync::Arc;

use sf_game::{
    Block, BotLevel, Brains, CodeStep, Game, GameEvent, Graph, MapSize, Personality, TickInput,
};

use crate::dev::brain_editor::EditorNode;
use crate::hotseat::{HotSeatBuild, LocalMatch};
use crate::setup::{LocalSetup, Seat};

pub const TRIAL_SEATS: usize = 4;
pub const STEP_BUDGET_SECONDS: f64 = 0.008;
const TICKS_PER_SECOND: f64 = 60.0;
const LONGEST_FRAME_SECONDS: f32 = 0.25;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Speed {
    #[default]
    X1,
    X4,
    X16,
}

impl Speed {
    pub const ALL: [Speed; 3] = [Speed::X1, Speed::X4, Speed::X16];

    pub fn label(self) -> &'static str {
        match self {
            Speed::X1 => "x1",
            Speed::X4 => "x4",
            Speed::X16 => "x16",
        }
    }

    fn factor(self) -> f64 {
        match self {
            Speed::X1 => 1.0,
            Speed::X4 => 4.0,
            Speed::X16 => 16.0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Trace {
    pub current: Option<u16>,
    pub blocks: Vec<u16>,
    pub links: Vec<(u16, usize)>,
    pub values: Vec<(u16, i32)>,
}

pub struct BrainTrial {
    local: LocalMatch,
    level: BotLevel,
    seed: u64,
    brains: Arc<Brains>,
    pub paused: bool,
    pub speed: Speed,
    skipping: bool,
    due: f64,
    turn: u32,
    steps: Vec<CodeStep>,
    events: Vec<GameEvent>,
    fresh: bool,
}

fn opening(level: BotLevel, brains: &Arc<Brains>, seed: u64) -> LocalMatch {
    let mut setup = LocalSetup::new();
    setup.settings.map_size = MapSize::Small;
    setup.seats = vec![Seat::Bot(level); TRIAL_SEATS];
    let mut local = HotSeatBuild::new(&setup, seed).into_match();
    local.set_brains(brains.clone());
    local
}

impl BrainTrial {
    pub fn new(level: BotLevel, brains: Arc<Brains>, seed: u64) -> BrainTrial {
        BrainTrial {
            local: opening(level, &brains, seed),
            level,
            seed,
            brains,
            paused: false,
            speed: Speed::default(),
            skipping: false,
            due: 0.0,
            turn: 0,
            steps: Vec::new(),
            events: Vec::new(),
            fresh: true,
        }
    }

    pub fn take_fresh(&mut self) -> bool {
        std::mem::take(&mut self.fresh)
    }

    pub fn take_events(&mut self) -> Vec<GameEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn restart(&mut self, level: BotLevel) {
        let (paused, speed) = (self.paused, self.speed);
        *self = BrainTrial {
            paused,
            speed,
            ..BrainTrial::new(level, self.brains.clone(), self.seed)
        };
    }

    pub fn level(&self) -> BotLevel {
        self.level
    }

    pub fn turn(&self) -> u32 {
        self.turn
    }

    pub fn game(&self) -> &Game {
        self.local.game()
    }

    pub fn game_mut(&mut self) -> &mut Game {
        self.local.game_mut()
    }

    pub fn is_over(&self) -> bool {
        self.local.game().phase() == sf_game::Phase::MatchOver
    }

    pub fn player(&self) -> Option<(u8, Personality, CodeStep)> {
        let player = self.local.game().active_player()?;
        let bot = self.local.bot(player)?;
        let step = self.steps.last().copied().unwrap_or(CodeStep::Assess);
        Some((player, bot.personality(), step))
    }

    pub fn set_brains(&mut self, brains: Arc<Brains>) {
        if !Arc::ptr_eq(&self.brains, &brains) {
            self.local.set_brains(brains.clone());
            self.brains = brains;
        }
    }

    pub fn next_turn(&mut self) {
        self.skipping = !self.is_over();
    }

    pub fn advance(&mut self, seconds: f32, clock: &mut dyn FnMut() -> f64) -> u32 {
        let wanted = if self.skipping {
            u32::MAX
        } else if self.paused {
            0
        } else {
            let seconds = f64::from(seconds.min(LONGEST_FRAME_SECONDS));
            self.due += seconds * TICKS_PER_SECOND * self.speed.factor();
            let whole = self.due as u32;
            self.due -= f64::from(whole);
            whole
        };
        let started = clock();
        let mut run = 0;
        while run < wanted && !self.is_over() {
            let turn_began = self.step();
            run += 1;
            if self.skipping && turn_began {
                self.skipping = false;
                break;
            }
            if clock() - started >= STEP_BUDGET_SECONDS {
                break;
            }
        }
        self.skipping &= !self.is_over();
        if run < wanted {
            self.due = 0.0;
        }
        run
    }

    fn step(&mut self) -> bool {
        self.local.tick(TickInput::default());
        let events = self.local.game_mut().drain_events();
        let turn_began = events
            .iter()
            .any(|event| matches!(event, GameEvent::TurnStarted { .. }));
        if turn_began {
            self.turn += 1;
            self.steps.clear();
        }
        let game = self.local.game();
        if let Some(bot) = game
            .active_player()
            .and_then(|player| self.local.bot(player))
            .filter(|bot| bot.follows_turn(game))
            && self.steps.last() != Some(&bot.step())
        {
            self.steps.push(bot.step());
        }
        self.events.extend(events);
        turn_began
    }

    pub fn trace(&self, shown: &[EditorNode]) -> Trace {
        let game = self.local.game();
        let Some(bot) = game
            .active_player()
            .and_then(|player| self.local.bot(player))
            .filter(|bot| bot.follows_turn(game))
        else {
            return Trace::default();
        };
        let graph = &bot.brains().level(self.level).graph;
        trace_of(graph, shown, bot.path(), bot.readings(), &self.steps)
    }
}

fn same_block(a: Block, b: Block) -> bool {
    match (a, b) {
        (Block::Code(a), Block::Code(b)) => a == b,
        (Block::Test { fact: a, .. }, Block::Test { fact: b, .. }) => a == b,
        (a, b) => discriminant(&a) == discriminant(&b),
    }
}

pub fn trace_of(
    graph: &Graph,
    shown: &[EditorNode],
    path: &[u16],
    readings: &[(u16, i32)],
    steps: &[CodeStep],
) -> Trace {
    let held = |id: u16| {
        let walked = graph.node(id)?;
        shown
            .iter()
            .find(|node| node.id == id && same_block(node.block, walked.block))
    };
    let code = |step: CodeStep| shown.iter().find(|node| node.block == Block::Code(step));
    let value = |id: u16| {
        readings
            .iter()
            .rev()
            .find(|(read, _)| *read == id)
            .map(|&(_, value)| value)
    };
    let mut trace = Trace {
        current: steps
            .last()
            .and_then(|&step| code(step))
            .map(|node| node.id),
        blocks: path
            .iter()
            .copied()
            .filter(|&id| held(id).is_some())
            .collect(),
        ..Trace::default()
    };
    for pair in path.windows(2) {
        let Some(walked) = graph.node(pair[0]) else {
            continue;
        };
        let outlet = match walked.block {
            Block::Test {
                compare,
                value: threshold,
                ..
            } => value(walked.id).map(|read| usize::from(!compare.holds(read, threshold))),
            _ => walked.next.iter().position(|&to| to == pair[1]),
        };
        if let Some(outlet) = outlet
            && let Some(from) = held(pair[0])
            && held(pair[1]).is_some()
            && from.next.get(outlet) == Some(&Some(pair[1]))
        {
            trace.links.push((pair[0], outlet));
        }
    }
    let mut from = path
        .iter()
        .rev()
        .find_map(|&id| match graph.node(id)?.block {
            Block::Code(step) => Some(step),
            _ => None,
        });
    let walked: Vec<CodeStep> = path
        .iter()
        .filter_map(|&id| match graph.node(id)?.block {
            Block::Code(step) => Some(step),
            _ => None,
        })
        .collect();
    for &step in steps.iter().filter(|step| !walked.contains(step)) {
        if let Some(node) = code(step) {
            trace.blocks.push(node.id);
            if let Some(before) = from.and_then(code)
                && let Some(outlet) = before.next.iter().position(|&to| to == Some(node.id))
            {
                trace.links.push((before.id, outlet));
            }
        }
        from = Some(step);
    }
    for &id in &trace.blocks {
        if let Some(node) = held(id)
            && matches!(node.block, Block::Test { .. })
            && let Some(read) = value(id)
        {
            trace.values.push((id, read));
        }
    }
    trace
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dev::brain_editor::BrainEditor;
    use sf_game::{Compare, Fact, Phase};

    const SEED: u64 = 11;
    const FRAME: f32 = 1.0 / 60.0;

    fn frozen() -> impl FnMut() -> f64 {
        || 0.0
    }

    fn tested_editor() -> (BrainEditor, u16) {
        let mut editor = BrainEditor::new(Brains::shipped().as_ref().clone());
        editor.set_level(BotLevel::Fort);
        let test = editor.add_test((110, 70)).unwrap();
        assert!(editor.set_block(
            test,
            Block::Test {
                fact: Fact::OwnHealthPercent,
                compare: Compare::Below,
                value: 30,
            },
        ));
        assert!(editor.insert_on_link(1, 0, test));
        (editor, test)
    }

    fn trial(editor: &BrainEditor) -> BrainTrial {
        BrainTrial::new(BotLevel::Fort, editor.brains().unwrap(), SEED)
    }

    fn run_until(trial: &mut BrainTrial, done: impl Fn(&BrainTrial) -> bool) {
        for _ in 0..20_000 {
            if done(trial) {
                return;
            }
            trial.advance(FRAME, &mut frozen());
        }
        panic!("the trial never got there");
    }

    #[test]
    fn the_trial_hands_over_the_events_of_the_match() {
        let (editor, _) = tested_editor();
        let mut trial = trial(&editor);
        trial.speed = Speed::X16;
        let mut blasts = 0;
        for _ in 0..20_000 {
            trial.advance(FRAME, &mut frozen());
            blasts += trial
                .take_events()
                .iter()
                .filter(|event| matches!(event, GameEvent::Explosion { .. }))
                .count();
            if blasts > 0 {
                break;
            }
        }
        assert!(blasts > 0);
        assert!(trial.take_events().is_empty());
    }

    #[test]
    fn the_speed_sets_the_ticks_of_a_frame_and_pause_stops_them() {
        let (editor, _) = tested_editor();
        let mut trial = trial(&editor);
        assert_eq!(trial.game().scores().len(), TRIAL_SEATS);
        assert_eq!(trial.advance(FRAME, &mut frozen()), 1);
        trial.speed = Speed::X4;
        assert_eq!(trial.advance(FRAME, &mut frozen()), 4);
        trial.speed = Speed::X16;
        assert_eq!(trial.advance(FRAME, &mut frozen()), 16);
        trial.paused = true;
        assert_eq!(trial.advance(FRAME, &mut frozen()), 0);
    }

    #[test]
    fn a_slow_frame_stops_at_its_budget() {
        let (editor, _) = tested_editor();
        let mut trial = trial(&editor);
        trial.speed = Speed::X16;
        let mut now = 0.0;
        let mut clock = || {
            now += STEP_BUDGET_SECONDS / 2.0;
            now
        };
        assert_eq!(trial.advance(FRAME, &mut clock), 2);
        assert_eq!(trial.advance(FRAME, &mut clock), 2);
    }

    #[test]
    fn next_turn_runs_to_the_start_of_the_following_turn() {
        let (editor, _) = tested_editor();
        let mut trial = trial(&editor);
        trial.paused = true;
        for turn in 1..=3 {
            trial.next_turn();
            run_until(&mut trial, |trial| trial.turn() == turn);
            assert_eq!(trial.game().phase(), Phase::TurnIntro);
            assert_eq!(trial.advance(FRAME, &mut frozen()), 0);
        }
        trial.restart(BotLevel::Fort);
        assert_eq!(trial.turn(), 0);
        assert!(trial.paused);
    }

    #[test]
    fn an_edited_brain_reaches_a_bot_at_its_next_turn() {
        let (mut editor, test) = tested_editor();
        let mut trial = trial(&editor);
        run_until(&mut trial, |trial| {
            trial
                .player()
                .is_some_and(|(_, _, step)| step == CodeStep::Plan)
        });
        let turn = trial.turn();
        assert!(editor.select(test));
        assert!(editor.delete_selected());
        trial.set_brains(editor.brains().unwrap());
        run_until(&mut trial, |trial| {
            trial
                .player()
                .is_some_and(|(_, _, step)| step == CodeStep::Aim)
        });
        assert_eq!(trial.turn(), turn);
        assert!(trial.trace(editor.nodes()).values.is_empty());
        let walked = |trial: &BrainTrial| {
            let player = trial.game().active_player().unwrap();
            trial.local.bot(player).unwrap().path().contains(&test)
        };
        assert!(walked(&trial));
        trial.next_turn();
        run_until(&mut trial, |trial| trial.turn() > turn);
        run_until(&mut trial, |trial| {
            trial
                .player()
                .is_some_and(|(_, _, step)| step == CodeStep::Aim)
        });
        assert!(!walked(&trial));
    }

    #[test]
    fn the_trace_lights_the_way_through_the_shown_diagram() {
        let (mut editor, test) = tested_editor();
        let mut trial = trial(&editor);
        run_until(&mut trial, |trial| {
            trial
                .player()
                .is_some_and(|(_, _, step)| step == CodeStep::Retreat)
        });
        let trace = trial.trace(editor.nodes());
        assert!(trace.blocks.contains(&test));
        assert!(trace.links.contains(&(1, 0)));
        assert!(trace.links.contains(&(test, 1)));
        assert_eq!(trace.values, [(test, 100)]);
        let id = |step| {
            editor
                .nodes()
                .iter()
                .find(|node| node.block == Block::Code(step))
                .unwrap()
                .id
        };
        assert_eq!(trace.current, Some(id(CodeStep::Retreat)));
        assert!(trace.blocks.contains(&id(CodeStep::Fire)));
        assert!(trace.links.contains(&(id(CodeStep::Fire), 3)));
        assert!(editor.select(test));
        assert!(editor.delete_selected());
        let trace = trial.trace(editor.nodes());
        assert!(!trace.blocks.contains(&test));
        assert!(trace.values.is_empty());
        assert!(trace.links.iter().all(|&(from, _)| from != test));
        assert!(!trace.links.contains(&(1, 0)));
        assert!(trace.blocks.contains(&1));
    }
}
