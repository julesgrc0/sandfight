use crate::bot::{ShotPlan, TurnPlan};
use crate::brain::Tuning;
use crate::game::Game;
use crate::input::{Buttons, TickInput};
use crate::weapon::WeaponKind;

pub const CHOICE_DWELL_TICKS: u32 = 45;
pub const PILL_PATIENCE_TURNS: u32 = 2;
pub const PILL_CHANCE: (u32, u32) = (1, 3);
const LIVING_VALUE: i32 = 50;
const OWN_WEIGHT: i32 = 2;
const MAX_FUTURE_SWITCHES: u8 = 2;

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum PillStep {
    #[default]
    Undecided,
    Selected,
    Fired,
    Done,
}

pub(crate) fn pill_worthy(shot: &ShotPlan, tuning: &Tuning) -> bool {
    shot.weapon != WeaponKind::Bubble
        && (tuning.solid_shot_score..tuning.kill_bonus).contains(&shot.score)
}

fn same_shot(shot: ShotPlan, other: ShotPlan) -> bool {
    ShotPlan { score: 0, ..shot } == ShotPlan { score: 0, ..other }
}

pub(crate) fn avoid_repeat(plans: &mut Vec<TurnPlan>, first: ShotPlan) {
    let other_weapon = plans.iter().any(|plan| {
        plan.shot
            .is_some_and(|shot| shot.weapon != first.weapon && shot.score > 0)
    });
    let repeats = |plan: &TurnPlan| {
        plan.shot.is_some_and(|shot| {
            if other_weapon {
                shot.weapon == first.weapon
            } else {
                same_shot(shot, first)
            }
        })
    };
    if plans.iter().any(|plan| !repeats(plan)) {
        plans.retain(|plan| !repeats(plan));
    } else {
        for plan in plans {
            plan.shot = None;
        }
    }
}

pub(crate) fn future_value(game: &Game, player: u8) -> i32 {
    game.units()
        .iter()
        .filter(|unit| unit.alive)
        .map(|unit| {
            let value = unit.hp + LIVING_VALUE;
            if unit.player == player {
                OWN_WEIGHT * value
            } else {
                -value
            }
        })
        .sum()
}

pub(crate) type Outlook = (bool, bool, i32);

pub(crate) fn outlook(game: &Game, owner: u8, player: u8) -> Outlook {
    let living = || game.units().iter().filter(|unit| unit.alive);
    let won =
        living().any(|unit| unit.player == player) && living().all(|unit| unit.player == player);
    let survives = living().any(|unit| unit.id == owner);
    (won, survives, future_value(game, player))
}

#[derive(Default)]
pub(crate) struct FutureChooser {
    seen: [Option<Outlook>; 2],
    watched: u32,
    switches: u8,
    pressing: bool,
}

impl FutureChooser {
    pub(crate) fn input(&mut self, game: &Game, player: u8) -> TickInput {
        let Some(split) = game.time_split() else {
            return TickInput::default();
        };
        if self.pressing {
            self.pressing = false;
            return TickInput::default();
        }
        let shown = usize::from(split.shown.min(1));
        if self.seen[shown].is_none() {
            if self.watched < CHOICE_DWELL_TICKS {
                self.watched += 1;
                return TickInput::default();
            }
            self.seen[shown] = Some(outlook(game, split.owner, player));
        }
        let other = 1 - shown;
        let wanted = match self.seen[other] {
            None => other,
            Some(value) if Some(value) > self.seen[shown] => other,
            Some(_) => shown,
        };
        let button = if wanted == shown || self.switches >= MAX_FUTURE_SWITCHES {
            Buttons::FIRE
        } else {
            self.switches += 1;
            self.watched = 0;
            if wanted == 0 {
                Buttons::LEFT
            } else {
                Buttons::RIGHT
            }
        };
        self.pressing = true;
        TickInput {
            buttons: button,
            commands: Vec::new(),
        }
    }
}
