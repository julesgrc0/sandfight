use crate::game::Game;
use crate::input::Buttons;
use crate::objects::Mine;
use crate::path::line_walk;
use crate::tuning::{MAX_STEP_UP, MINE_TRIGGER_RADIUS, SUDDEN_DEATH_RISE, TICKS_PER_SECOND};
use crate::unit::{Facing, Motion, Unit, UnitControl, step_unit};
use sf_core::{IRect, IVec2};
use sf_sim::{Material, World};

pub const WALK_LENGTHS: [u32; 5] = [0, 20, 40, 80, 140];
pub const SHORT_WALK_LENGTHS: [u32; 3] = [0, 20, 40];
pub const LANDING_MAX_TICKS: u32 = 120;
pub const MIN_DESTINATION_SPACING: i32 = 4;
pub const STALL_TICKS_BEFORE_JUMP: u32 = 6;
pub const JUMP_LOOKAHEAD_CELLS: i32 = 4;
pub const HAZARD_RADIUS: i32 = 6;
pub const LAVA_CELL_DANGER: i32 = 1;
pub const ACID_CELL_DANGER: i32 = 1;
pub const FIRE_CELL_DANGER: i32 = 1;
pub const WATER_CELL_DIVISOR: i32 = 4;
pub const HAZARD_CONTACT_DANGER: i32 = 80;
pub const VOID_DANGER: i32 = 250;
pub const LETHAL_DANGER: i32 = 1000;
pub const EDGE_MARGIN: i32 = 12;
pub const EDGE_DANGER_PER_CELL: i32 = 2;
pub const LAVA_SAFE_GAP: i32 = 24;
pub const LAVA_RISE_DANGER_PER_CELL: i32 = 3;
pub const MINE_NEAR_MARGIN: i32 = 4;
pub const MINE_DANGER: i32 = 40;
pub const HEIGHT_CLAMP: i32 = 30;
pub const LINE_OF_SIGHT_BONUS: i32 = 20;
pub const DISTANCE_DIVISOR: i32 = 8;
pub const DAMAGE_PENALTY: i32 = 3;
pub const SAFETY_CLAMP_MIN: i32 = -20;
pub const SAFETY_CLAMP_MAX: i32 = 30;
pub const SAFETY_WEIGHT: i32 = 4;
pub const ENEMY_GAP_CLAMP: i32 = 80;
pub const ENEMY_GAP_DIVISOR: i32 = 2;
pub const RETREAT_DANGER_WEIGHT: i32 = 2;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Walk {
    pub facing: Facing,
    pub ticks: u32,
    pub jump: bool,
}

#[derive(Clone, Debug)]
pub struct Reach {
    pub unit: Unit,
    pub buttons: Vec<Buttons>,
    pub damage: i32,
    pub died: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Threat {
    pub at: IVec2,
    pub radius: i32,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Tactics {
    pub height_advantage: i32,
    pub line_of_sight: bool,
    pub nearest_distance: i32,
}

#[derive(Clone, Debug)]
pub struct Retreat {
    pub reach: Reach,
    pub safety: i32,
    pub simulated_ticks: u32,
}

#[derive(Copy, Clone)]
pub struct Environment<'a> {
    pub world: &'a World,
    pub units: &'a [Unit],
    pub mines: &'a [Mine],
    pub lava_level: i32,
    pub wind: i32,
    pub fall_damage: bool,
    pub player: u8,
    pub retreat_ticks: u32,
}

pub fn facing_button(facing: Facing) -> Buttons {
    match facing {
        Facing::Left => Buttons::LEFT,
        Facing::Right => Buttons::RIGHT,
    }
}

pub fn distance(a: IVec2, b: IVec2) -> i32 {
    (a.x - b.x).abs().max((a.y - b.y).abs())
}

fn control_of(buttons: Buttons, previous: Buttons) -> UnitControl {
    UnitControl {
        left: buttons.contains(Buttons::LEFT),
        right: buttons.contains(Buttons::RIGHT),
        jump: buttons.contains(Buttons::JUMP) && !previous.contains(Buttons::JUMP),
        backflip: buttons.contains(Buttons::BACKFLIP) && !previous.contains(Buttons::BACKFLIP),
    }
}

struct Traveler {
    unit: Unit,
    buttons: Vec<Buttons>,
    previous: Buttons,
    damage: i32,
    died: bool,
}

impl Traveler {
    fn new(unit: Unit) -> Traveler {
        Traveler {
            unit,
            buttons: Vec::new(),
            previous: Buttons::empty(),
            damage: 0,
            died: false,
        }
    }

    fn advance(&mut self, environment: &Environment, pressed: Buttons) {
        let control = control_of(pressed, self.previous);
        let step = step_unit(
            &mut self.unit,
            environment.world,
            control,
            environment.wind,
            environment.fall_damage,
        );
        self.damage += step.damage;
        self.died |= step.died;
        self.previous = pressed;
        self.buttons.push(pressed);
    }

    fn landed(&self) -> bool {
        self.died || self.unit.motion == Motion::Grounded
    }

    fn into_reach(self) -> Reach {
        Reach {
            unit: self.unit,
            buttons: self.buttons,
            damage: self.damage,
            died: self.died,
        }
    }
}

impl<'a> Environment<'a> {
    pub fn new(game: &'a Game, world: &'a World) -> Environment<'a> {
        Environment {
            world,
            units: game.units(),
            mines: game.mines(),
            lava_level: game.lava_level(),
            wind: game.wind(),
            fall_damage: game.settings().fall_damage,
            player: game.active_player().unwrap_or_default(),
            retreat_ticks: game.settings().retreat_seconds * TICKS_PER_SECOND,
        }
    }

    pub fn simulate(&self, start: &Unit, walk: Walk) -> Reach {
        let mut traveler = Traveler::new(start.clone());
        let mut stalled = 0;
        for _ in 0..walk.ticks {
            let mut pressed = facing_button(walk.facing);
            let grounded = traveler.unit.motion == Motion::Grounded;
            let jumpable =
                stalled >= STALL_TICKS_BEFORE_JUMP || self.wall_ahead(&traveler.unit, walk.facing);
            if walk.jump && grounded && jumpable {
                pressed |= Buttons::JUMP;
                stalled = 0;
            }
            let before = traveler.unit.pos.floor();
            traveler.advance(self, pressed);
            let blocked = grounded && traveler.unit.pos.floor() == before;
            stalled = if blocked { stalled + 1 } else { 0 };
            if traveler.died {
                return traveler.into_reach();
            }
        }
        let mut waited = 0;
        while (walk.ticks > 0 && waited == 0 || !traveler.landed()) && waited < LANDING_MAX_TICKS {
            traveler.advance(self, Buttons::empty());
            waited += 1;
        }
        traveler.into_reach()
    }

    fn wall_ahead(&self, unit: &Unit, facing: Facing) -> bool {
        let rect = unit.rect();
        let shift = facing.sign() * JUMP_LOOKAHEAD_CELLS;
        let ahead = IRect::new(
            rect.min_x + shift,
            rect.min_y - MAX_STEP_UP,
            rect.max_x + shift,
            rect.max_y - MAX_STEP_UP,
        );
        self.world.rect_blocked(ahead)
    }

    pub fn reachable(
        &self,
        start: &Unit,
        max_ticks: u32,
        lengths: &[u32],
        jumps: bool,
    ) -> Vec<Reach> {
        let mut found = vec![self.simulate(
            start,
            Walk {
                facing: start.facing,
                ticks: 0,
                jump: false,
            },
        )];
        for &ticks in lengths
            .iter()
            .filter(|&&ticks| ticks > 0 && ticks <= max_ticks)
        {
            for facing in [Facing::Left, Facing::Right] {
                for jump in [false, true] {
                    if jump && !jumps {
                        continue;
                    }
                    let reach = self.simulate(
                        start,
                        Walk {
                            facing,
                            ticks,
                            jump,
                        },
                    );
                    let spot = reach.unit.center();
                    let distinct = found.iter().all(|other| {
                        distance(other.unit.center(), spot) >= MIN_DESTINATION_SPACING
                    });
                    if !reach.died && distinct {
                        found.push(reach);
                    }
                }
            }
        }
        found
    }

    pub fn danger(&self, unit: &Unit) -> i32 {
        if !unit.alive {
            return LETHAL_DANGER;
        }
        let center = unit.center();
        let area = IRect::new(
            center.x - HAZARD_RADIUS,
            center.y - HAZARD_RADIUS,
            center.x + HAZARD_RADIUS,
            center.y + HAZARD_RADIUS,
        )
        .intersect(&self.world.bounds());
        let mut danger = 0;
        let mut water = 0;
        for y in area.min_y..=area.max_y {
            for x in area.min_x..=area.max_x {
                match self.world.material(x, y) {
                    Material::Lava => danger += LAVA_CELL_DANGER,
                    Material::Acid => danger += ACID_CELL_DANGER,
                    Material::Fire => danger += FIRE_CELL_DANGER,
                    Material::Water => water += 1,
                    _ => {}
                }
            }
        }
        danger += water / WATER_CELL_DIVISOR;
        let contact = unit.rect().expand(1);
        let burning = self.world.count_in_rect(contact, |material| {
            matches!(material, Material::Lava | Material::Acid | Material::Fire)
        });
        if burning > 0 {
            danger += HAZARD_CONTACT_DANGER;
        }
        if unit.motion != Motion::Grounded {
            danger += VOID_DANGER;
        }
        danger + self.edge_danger(center) + self.rising_lava_danger(unit) + self.mine_danger(center)
    }

    fn edge_danger(&self, center: IVec2) -> i32 {
        let margin = center.x.min(self.world.width() - 1 - center.x);
        (EDGE_MARGIN - margin).max(0) * EDGE_DANGER_PER_CELL
    }

    fn rising_lava_danger(&self, unit: &Unit) -> i32 {
        if self.lava_level <= 0 {
            return 0;
        }
        let surface = self.world.height() - self.lava_level - SUDDEN_DEATH_RISE;
        let gap = surface - unit.rect().max_y;
        (LAVA_SAFE_GAP - gap).clamp(0, 2 * LAVA_SAFE_GAP) * LAVA_RISE_DANGER_PER_CELL
    }

    fn mine_danger(&self, center: IVec2) -> i32 {
        let near = MINE_TRIGGER_RADIUS + MINE_NEAR_MARGIN;
        self.mines
            .iter()
            .filter(|mine| distance(mine.pos, center) <= near)
            .map(|_| MINE_DANGER)
            .sum()
    }

    pub fn nearest_enemy(&self, from: IVec2) -> Option<&'a Unit> {
        self.units
            .iter()
            .filter(|other| other.alive && other.player != self.player)
            .min_by_key(|other| distance(other.center(), from))
    }

    pub fn tactics(&self, unit: &Unit) -> Option<Tactics> {
        let center = unit.center();
        let enemy = self.nearest_enemy(center)?;
        let target = enemy.center();
        let clear = line_walk(center, target)
            .filter(|cell| *cell != target)
            .all(|cell| !self.world.is_blocking(cell.x, cell.y));
        Some(Tactics {
            height_advantage: (target.y - center.y).clamp(-HEIGHT_CLAMP, HEIGHT_CLAMP),
            line_of_sight: clear,
            nearest_distance: distance(center, target),
        })
    }

    pub fn tactical_value(&self, unit: &Unit) -> i32 {
        let Some(tactics) = self.tactics(unit) else {
            return 0;
        };
        let sight = if tactics.line_of_sight {
            LINE_OF_SIGHT_BONUS
        } else {
            0
        };
        tactics.height_advantage + sight - tactics.nearest_distance / DISTANCE_DIVISOR
    }

    pub fn rank(&self, reach: &Reach) -> i32 {
        self.tactical_value(&reach.unit) - self.danger(&reach.unit) - reach.damage * DAMAGE_PENALTY
    }

    pub fn safety(&self, unit: &Unit, threats: &[Threat]) -> i32 {
        let center = unit.center();
        threats
            .iter()
            .map(|threat| distance(center, threat.at) - threat.radius)
            .min()
            .unwrap_or(SAFETY_CLAMP_MAX)
            .clamp(SAFETY_CLAMP_MIN, SAFETY_CLAMP_MAX)
    }

    fn retreat_value(&self, reach: &Reach, threats: &[Threat]) -> i32 {
        let gap = self
            .nearest_enemy(reach.unit.center())
            .map_or(ENEMY_GAP_CLAMP, |enemy| {
                distance(enemy.center(), reach.unit.center()).min(ENEMY_GAP_CLAMP)
            });
        self.safety(&reach.unit, threats) * SAFETY_WEIGHT + gap / ENEMY_GAP_DIVISOR
            - self.danger(&reach.unit) * RETREAT_DANGER_WEIGHT
            - reach.damage * DAMAGE_PENALTY
    }

    pub fn best_retreat(
        &self,
        start: &Unit,
        ticks_available: u32,
        threats: &[Threat],
        simple: bool,
    ) -> Retreat {
        let mut lengths = if simple {
            SHORT_WALK_LENGTHS.to_vec()
        } else {
            WALK_LENGTHS.to_vec()
        };
        lengths.push(ticks_available);
        let options = self.reachable(start, ticks_available, &lengths, !simple);
        let simulated_ticks = options.iter().map(|reach| reach.buttons.len() as u32).sum();
        let mut best: Option<(i32, Reach)> = None;
        for reach in options {
            let value = self.retreat_value(&reach, threats);
            if best.as_ref().is_none_or(|(top, _)| value > *top) {
                best = Some((value, reach));
            }
        }
        let (_, reach) = best.expect("the standing position is always an option");
        Retreat {
            safety: self.safety(&reach.unit, threats),
            reach,
            simulated_ticks,
        }
    }
}
