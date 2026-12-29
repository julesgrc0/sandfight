use crate::bot::ShotPlan;
use crate::bot_planner::{
    Held, LAST_CALL_GAIN, Planner, TELEPORT_DANGER_THRESHOLD, TELEPORT_HEIGHT_CLAMP,
    TELEPORT_HEIGHT_DIVISOR, TELEPORT_STUCK_SCORE,
};
use crate::bot_terrain::{DAMAGE_PENALTY, LANDING_MAX_TICKS, Reach, Walk, distance};
use crate::rope::{Rope, RopeControl, hook, step_rope};
use crate::unit::{Facing, Motion, Unit};
use crate::weapon::WeaponKind;
use sf_core::IVec2;

pub const GRAPPLE_MIN_GAIN: i32 = 20;
pub const GRAPPLE_SCORE_MAX: i32 = 40;
pub const GRAPPLE_STUCK_DISTANCE: i32 = 12;
pub const GRAPPLE_ADVANCE_CLAMP: i32 = 60;

const GRAPPLE_AIMS: [i32; 5] = [90, 75, 60, 45, 30];
const SWING_DURATIONS: [u32; 3] = [40, 80, 120];
const FACINGS: [Facing; 2] = [Facing::Right, Facing::Left];

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Swing {
    pub side: Option<Facing>,
    pub ticks: u32,
}

#[derive(Copy, Clone)]
struct Trial {
    preference: i32,
    value: i32,
    facing: Facing,
    aim_degrees: i32,
    swing: Swing,
}

#[derive(Default)]
pub(crate) struct Search {
    usual: bool,
    best: Option<Trial>,
    escape: Option<Trial>,
}

impl Planner<'_> {
    pub(crate) fn grapple_search(&self, weapon: WeaponKind) -> Option<Search> {
        if !self.grapple_allowed || self.shooter.motion != Motion::Grounded {
            return None;
        }
        let stay_danger = self.stay_danger - self.env.comfort_danger(&self.shooter);
        let usual = self.tuning().allows(weapon)
            && (self.stuck
                || self.advancing
                || self.trapped()
                || stay_danger >= TELEPORT_DANGER_THRESHOLD);
        let trapped = self.last_call.is_some() && self.escape.is_none();
        (usual || trapped).then(|| Search {
            usual,
            ..Search::default()
        })
    }

    pub(crate) fn plan_grapple(&mut self, weapon: WeaponKind) -> bool {
        let mut search = match self.take_held() {
            Held::Swings(search) => search,
            _ => match self.grapple_search(weapon) {
                Some(search) => search,
                None => return true,
            },
        };
        let trapped = self.last_call.is_some() && self.escape.is_none();
        let swings: Vec<(Facing, i32, Option<Facing>)> = FACINGS
            .into_iter()
            .flat_map(|facing| {
                GRAPPLE_AIMS
                    .into_iter()
                    .flat_map(move |aim| [Some(facing), None].map(|side| (facing, aim, side)))
            })
            .collect();
        while let Some(step) = self.next_step(swings.len()) {
            let (facing, aim_degrees, side) = swings[step];
            let aimed = self.aimed(facing, aim_degrees);
            self.try_swing(&aimed, side, &mut search);
            if self.paused() {
                self.hold(Held::Swings(search));
                return false;
            }
        }
        if trapped && let Some(trial) = search.escape {
            let plan = self.swing_shot(weapon, trial);
            if self.fits(&plan) {
                self.escape = Some(plan);
            }
        }
        if let Some(trial) = search.best {
            let plan = self.swing_shot(weapon, trial);
            self.keep(plan);
        }
        true
    }

    fn swing_shot(&self, weapon: WeaponKind, trial: Trial) -> ShotPlan {
        let mut plan = self.shot(weapon, trial.facing, trial.aim_degrees, trial.value);
        plan.swing = Some(trial.swing);
        plan
    }

    fn try_swing(&mut self, aimed: &Unit, side: Option<Facing>, search: &mut Search) {
        let Some(mut rope) = hook(self.env.world, aimed) else {
            return;
        };
        let mut unit = aimed.clone();
        unit.motion = Motion::Roped;
        let burning = self.env.touches_hazard(&unit);
        if !self.swing_tick(&mut rope, &mut unit, RopeControl::default(), burning) {
            return;
        }
        let control = RopeControl {
            left: side == Some(Facing::Left),
            right: side == Some(Facing::Right),
            up: true,
            down: false,
        };
        let mut swung = 0;
        for ticks in SWING_DURATIONS {
            if !self.can_spend(ticks - swung + LANDING_MAX_TICKS) {
                return;
            }
            while swung < ticks {
                if !self.swing_tick(&mut rope, &mut unit, control, burning) {
                    return;
                }
                swung += 1;
            }
            let mut released = unit.clone();
            released.motion = Motion::Airborne;
            let landing = self.env.simulate(
                &released,
                Walk {
                    facing: released.facing,
                    ticks: 0,
                    jump: false,
                },
            );
            self.simulated_ticks += landing.buttons.len() as u32;
            self.weigh(aimed, Swing { side, ticks }, &landing, search);
        }
    }

    fn swing_tick(
        &mut self,
        rope: &mut Rope,
        unit: &mut Unit,
        control: RopeControl,
        burning: bool,
    ) -> bool {
        self.simulated_ticks += 1;
        step_rope(rope, unit, self.env.world, control)
            && !self.env.near_mine(unit)
            && (burning || !self.env.touches_hazard(unit))
    }

    fn weigh(&self, aimed: &Unit, swing: Swing, landing: &Reach, search: &mut Search) {
        if !landing.safe || landing.unit.motion != Motion::Grounded {
            return;
        }
        let spot = landing.unit.center();
        let start = self.shooter.center();
        let danger = self.env.danger(&landing.unit) - self.env.comfort_danger(&landing.unit);
        let stay_danger = self.stay_danger - self.env.comfort_danger(&self.shooter);
        let rise = start.y - spot.y;
        let mut value = stay_danger - danger - landing.damage * DAMAGE_PENALTY
            + rise.clamp(-TELEPORT_HEIGHT_CLAMP, TELEPORT_HEIGHT_CLAMP) / TELEPORT_HEIGHT_DIVISOR;
        if self.advancing {
            value += (self.enemy_gap(start) - self.enemy_gap(spot))
                .clamp(-GRAPPLE_ADVANCE_CLAMP, GRAPPLE_ADVANCE_CLAMP);
        }
        if self.stuck && distance(spot, start) >= GRAPPLE_STUCK_DISTANCE {
            value += TELEPORT_STUCK_SCORE;
        }
        let trial = |preference: i32| Trial {
            preference,
            value: value.min(GRAPPLE_SCORE_MAX),
            facing: aimed.facing,
            aim_degrees: aimed.aim_degrees,
            swing,
        };
        if search.usual
            && value >= GRAPPLE_MIN_GAIN
            && search.best.is_none_or(|held| value > held.preference)
        {
            search.best = Some(trial(value));
        }
        let saves = self
            .last_call
            .is_some_and(|highest| highest - landing.unit.rect().max_y >= LAST_CALL_GAIN);
        let preference =
            stay_danger - danger - landing.damage * DAMAGE_PENALTY + rise / TELEPORT_HEIGHT_DIVISOR;
        if saves
            && search
                .escape
                .is_none_or(|held| preference > held.preference)
        {
            search.escape = Some(trial(preference));
        }
    }

    fn enemy_gap(&self, from: IVec2) -> i32 {
        self.enemies()
            .map(|enemy| distance(enemy.center(), from))
            .min()
            .unwrap_or(0)
    }
}
