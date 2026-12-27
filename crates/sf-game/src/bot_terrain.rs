use crate::bot_planner::OWN_SAFE_MARGIN;
use crate::bot_weapons::SHARD_PLAN_REACH;
use crate::game::Game;
use crate::input::Buttons;
use crate::objects::{Mine, SupplyCrate};
use crate::path::line_walk;
use crate::projectile::{Load, Projectile, ProjectileStep, step_projectile};
use crate::tuning::{
    BOT_DRILL_DEPTH, MAX_STEP_UP, MINE_TRIGGER_RADIUS, SUDDEN_DEATH_RISE, TICKS_PER_SECOND,
};
use crate::unit::{Facing, Motion, Unit, UnitControl, step_unit_within};
use crate::weapon::WeaponKind;
use sf_core::{IRect, IVec2};
use sf_sim::{Material, World};

pub const WALK_LENGTHS: [u32; 5] = [0, 20, 40, 80, 140];
pub const SHORT_WALK_LENGTHS: [u32; 3] = [0, 20, 40];
pub const FLOOD_WALK_LENGTHS: [u32; 7] = [0, 20, 40, 80, 140, 240, 400];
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
pub const FLOOD_GAP_MAX: i32 = 160;
pub const FLOOD_COMFORT_GAP: i32 = 80;
pub const MINE_NEAR_MARGIN: i32 = 4;
pub const MINE_DANGER: i32 = 40;
pub const HEIGHT_CLAMP: i32 = 30;
pub const LINE_OF_SIGHT_BONUS: i32 = 20;
pub const DISTANCE_DIVISOR: i32 = 8;
pub const DAMAGE_PENALTY: i32 = 3;
pub const SAFETY_CLAMP_MIN: i32 = -20;
pub const SAFETY_CLAMP_MAX: i32 = 8;
pub const SAFETY_WEIGHT: i32 = 4;
pub const ENEMY_GAP_CLAMP: i32 = 80;
pub const ENEMY_GAP_DIVISOR: i32 = 2;
pub const RETREAT_DANGER_WEIGHT: i32 = 2;
pub const EDGE_HARD_MARGIN: i32 = 3;
pub const LAVA_HARD_GAP: i32 = 6;
pub const MINE_HARD_MARGIN: i32 = 1;
pub const COVER_BONUS: i32 = 60;
pub const MAX_HOLLOW_ROWS: i32 = 3;
pub const ESCAPE_MARGIN: i32 = 1;
pub const SUBMERGED_DANGER: i32 = 60;
pub const ROOF_REACH: i32 = 40;
pub const POSTURE_SAFE_MARGIN: i32 = 2;
pub const TUNNEL_STOP_GAP: i32 = 24;
pub const TUNNEL_SIGHT: i32 = 8;
pub const TUNNEL_SHELL: i32 = 2;

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Posture {
    pub sight_cover: i32,
    pub roof_cover: i32,
    pub gap_weight: i32,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct TimedBlast {
    pub tick: u32,
    pub threat: Threat,
}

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
    pub safe: bool,
    pub collects: bool,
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
    pub crates: &'a [SupplyCrate],
    pub unit_hp: i32,
    pub lava_level: i32,
    pub flood: i32,
    pub wind: i32,
    pub fall_damage: bool,
    pub bounds: (i32, i32),
    pub player: u8,
    pub retreat_ticks: u32,
    pub posture: Posture,
}

pub fn flood_outlook(game: &Game) -> i32 {
    let level = game.lava_level();
    let (Some(limit), Some(player)) = (game.settings().sudden_death_turn, game.active_player())
    else {
        return level;
    };
    let living = || game.units().iter().filter(|unit| unit.alive);
    let mut players: Vec<u8> = living().map(|unit| unit.player).collect();
    players.sort_unstable();
    players.dedup();
    let own_units = living().filter(|unit| unit.player == player).count();
    let turns = (players.len() * own_units) as u32;
    let played = game.turns_played();
    let rises = (played + turns).saturating_sub(played.max(limit));
    (level + SUDDEN_DEATH_RISE * rises as i32).min(game.world().height())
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
    hard_landing: bool,
    crossed_hazard: bool,
    crossed_mine: bool,
    collected: bool,
    burning_at_start: bool,
}

impl Traveler {
    fn new(unit: Unit, burning_at_start: bool) -> Traveler {
        Traveler {
            burning_at_start,
            unit,
            buttons: Vec::new(),
            previous: Buttons::empty(),
            damage: 0,
            died: false,
            hard_landing: false,
            crossed_hazard: false,
            crossed_mine: false,
            collected: false,
        }
    }

    fn advance(&mut self, environment: &Environment, pressed: Buttons) {
        let control = control_of(pressed, self.previous);
        let step = step_unit_within(
            &mut self.unit,
            environment.world,
            control,
            environment.wind,
            environment.fall_damage,
            environment.bounds,
        );
        self.damage += step.damage;
        self.died |= step.died;
        self.hard_landing |= step.fall_damage > 0;
        self.crossed_hazard |= !self.burning_at_start && environment.touches_hazard(&self.unit);
        self.crossed_mine |= environment.near_mine(&self.unit);
        self.collected |= environment.touches_crate(&self.unit);
        self.previous = pressed;
        self.buttons.push(pressed);
    }

    fn landed(&self) -> bool {
        self.died || self.unit.motion == Motion::Grounded
    }

    fn into_reach(self, environment: &Environment) -> Reach {
        let safe = !self.died
            && !self.hard_landing
            && !self.crossed_hazard
            && !self.crossed_mine
            && environment.rests_safely(&self.unit);
        Reach {
            unit: self.unit,
            buttons: self.buttons,
            damage: self.damage,
            died: self.died,
            safe,
            collects: self.collected,
        }
    }
}

impl<'a> Environment<'a> {
    pub fn new(game: &'a Game, world: &'a World) -> Environment<'a> {
        Environment {
            world,
            units: game.units(),
            mines: game.mines(),
            crates: game.crates(),
            unit_hp: game.settings().unit_hp,
            lava_level: game.lava_level(),
            flood: flood_outlook(game),
            wind: game.wind(),
            fall_damage: game.settings().fall_damage,
            bounds: game.play_bounds(),
            player: game.active_player().unwrap_or_default(),
            retreat_ticks: game.settings().retreat_seconds * TICKS_PER_SECOND,
            posture: Posture::default(),
        }
    }

    pub fn simulate(&self, start: &Unit, walk: Walk) -> Reach {
        let mut traveler = Traveler::new(start.clone(), self.touches_hazard(start));
        let mut stalled = 0;
        for _ in 0..walk.ticks {
            self.stride(&mut traveler, walk, &mut stalled);
            if traveler.died {
                return traveler.into_reach(self);
            }
        }
        self.settle(traveler, walk.ticks > 0)
    }

    pub(crate) fn approach(
        &self,
        start: &Unit,
        walk: Walk,
        max_columns: i32,
        arrived: impl Fn(&Unit) -> bool,
    ) -> Option<Reach> {
        let mut traveler = Traveler::new(start.clone(), self.touches_hazard(start));
        let mut stalled = 0;
        for _ in 0..walk.ticks {
            if traveler.unit.motion == Motion::Grounded && arrived(&traveler.unit) {
                break;
            }
            self.stride(&mut traveler, walk, &mut stalled);
            let strayed = (traveler.unit.center().x - start.center().x).abs() > max_columns;
            if traveler.died || strayed {
                return None;
            }
        }
        let reach = self.settle(traveler, true);
        (reach.safe && arrived(&reach.unit)).then_some(reach)
    }

    fn stride(&self, traveler: &mut Traveler, walk: Walk, stalled: &mut u32) {
        let mut pressed = facing_button(walk.facing);
        let grounded = traveler.unit.motion == Motion::Grounded;
        let jumpable =
            *stalled >= STALL_TICKS_BEFORE_JUMP || self.wall_ahead(&traveler.unit, walk.facing);
        if walk.jump && grounded && jumpable {
            pressed |= Buttons::JUMP;
            *stalled = 0;
        }
        let before = traveler.unit.pos.floor();
        traveler.advance(self, pressed);
        let blocked = grounded && traveler.unit.pos.floor() == before;
        *stalled = if blocked { *stalled + 1 } else { 0 };
    }

    fn settle(&self, mut traveler: Traveler, moved: bool) -> Reach {
        let mut waited = 0;
        while (moved && waited == 0 || !traveler.landed()) && waited < LANDING_MAX_TICKS {
            traveler.advance(self, Buttons::empty());
            waited += 1;
        }
        traveler.into_reach(self)
    }

    pub fn touches_hazard(&self, unit: &Unit) -> bool {
        self.world.count_in_rect(unit.rect().expand(1), |material| {
            matches!(material, Material::Lava | Material::Acid | Material::Fire)
        }) > 0
    }

    pub fn head_under_water(&self, unit: &Unit) -> bool {
        let rect = unit.rect();
        let head = IRect::new(rect.min_x, rect.min_y, rect.max_x, rect.min_y);
        self.world
            .count_in_rect(head, |material| material == Material::Water)
            > 0
    }

    pub fn near_mine(&self, unit: &Unit) -> bool {
        let center = unit.center();
        self.mines
            .iter()
            .any(|mine| distance(mine.pos, center) <= MINE_TRIGGER_RADIUS + MINE_HARD_MARGIN)
    }

    pub fn touches_crate(&self, unit: &Unit) -> bool {
        let rect = unit.rect();
        self.crates
            .iter()
            .any(|supply| !rect.intersect(&supply.rect()).is_empty())
    }

    fn lava_gap(&self, unit: &Unit) -> i32 {
        let surface = self.world.height() - self.lava_level - SUDDEN_DEATH_RISE;
        surface - unit.rect().max_y
    }

    pub fn drill_is_safe(&self, unit: &Unit) -> bool {
        let rect = unit.rect();
        let mut hollow_rows = 0;
        for y in rect.max_y + 1..=rect.max_y + BOT_DRILL_DEPTH {
            if y + EDGE_HARD_MARGIN >= self.world.height() {
                return false;
            }
            let row = IRect::new(rect.min_x - 1, y, rect.max_x + 1, y);
            let hazard = self.world.count_in_rect(row, |material| {
                matches!(
                    material,
                    Material::Lava | Material::Acid | Material::Fire | Material::Water
                )
            });
            if hazard > 0 {
                return false;
            }
            let hollow = self
                .world
                .count_in_rect(row, |material| material == Material::Empty)
                == row.width() as u32;
            hollow_rows = if hollow { hollow_rows + 1 } else { 0 };
            if hollow_rows > MAX_HOLLOW_ROWS {
                return false;
            }
        }
        true
    }

    pub fn tunnel_heading(&self, unit: &Unit) -> Option<(i32, i32)> {
        let center = unit.center();
        let enemy = self.nearest_enemy(center)?.center();
        if distance(center, enemy) <= TUNNEL_STOP_GAP {
            return None;
        }
        let (dx, dy) = (enemy.x - center.x, enemy.y - center.y);
        let side = if 2 * dx.abs() > dy.abs() {
            dx.signum()
        } else {
            0
        };
        let slope = if 2 * dy.abs() > dx.abs() {
            dy.signum()
        } else {
            0
        };
        [
            (side, slope),
            (side, 0),
            (side, 1),
            (0, 1),
            (side, -1),
            (0, -1),
        ]
        .into_iter()
        .find(|&heading| heading != (0, 0) && self.tunnel_is_clear(unit, heading))
    }

    fn tunnel_is_clear(&self, unit: &Unit, (dx, dy): (i32, i32)) -> bool {
        let rect = unit.rect();
        (1..=TUNNEL_SIGHT).all(|step| {
            let ahead = IRect::new(
                rect.min_x + dx * step - TUNNEL_SHELL,
                rect.min_y + dy * step - TUNNEL_SHELL,
                rect.max_x + dx * step + TUNNEL_SHELL,
                rect.max_y + dy * step + TUNNEL_SHELL,
            );
            ahead.min_x >= self.bounds.0 + EDGE_MARGIN
                && ahead.max_x <= self.bounds.1 - EDGE_MARGIN
                && ahead.max_y < self.world.height()
                && self.world.count_in_rect(ahead, |material| {
                    matches!(
                        material,
                        Material::Lava | Material::Acid | Material::Fire | Material::Water
                    )
                }) == 0
        })
    }

    pub fn predicted_threats(&self, projectiles: &[Projectile], max_ticks: u32) -> Vec<Threat> {
        projectiles
            .iter()
            .filter_map(|projectile| {
                let mut flying = projectile.clone();
                let mut radius = projectile.weapon.spec().radius;
                if projectile.weapon == WeaponKind::FragGrenade && projectile.load != Load::Shard {
                    radius = radius.max(SHARD_PLAN_REACH);
                }
                for _ in 0..max_ticks {
                    match step_projectile(&mut flying, self.world, self.units, self.wind) {
                        ProjectileStep::Flying => {}
                        ProjectileStep::Impact(at) => return Some(Threat { at, radius }),
                        ProjectileStep::Lost => return None,
                    }
                }
                Some(Threat {
                    at: flying.pos.floor(),
                    radius,
                })
            })
            .collect()
    }

    pub fn rests_safely(&self, unit: &Unit) -> bool {
        if !unit.alive
            || unit.buried_ticks > 0
            || self.touches_hazard(unit)
            || self.head_under_water(unit)
        {
            return false;
        }
        if self.near_mine(unit) {
            return false;
        }
        let center = unit.center();
        let (first, last) = self.bounds;
        let beyond_edge = center.x < first + EDGE_HARD_MARGIN
            || center.x > last - EDGE_HARD_MARGIN
            || unit.rect().max_y + EDGE_HARD_MARGIN >= self.world.height();
        if beyond_edge {
            return false;
        }
        self.lava_level <= 0 || self.lava_gap(unit) >= LAVA_HARD_GAP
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
    ) -> (Vec<Reach>, u32) {
        let mut found = vec![self.simulate(
            start,
            Walk {
                facing: start.facing,
                ticks: 0,
                jump: false,
            },
        )];
        let mut simulated_ticks = found[0].buttons.len() as u32;
        let stay_safe = found[0].safe;
        let stay_danger = self.danger(&found[0].unit);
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
                    simulated_ticks += reach.buttons.len() as u32;
                    let spot = reach.unit.center();
                    let distinct = found.iter().all(|other| {
                        distance(other.unit.center(), spot) >= MIN_DESTINATION_SPACING
                    });
                    let escapes = !stay_safe
                        && !reach.died
                        && self.danger(&reach.unit) + ESCAPE_MARGIN < stay_danger;
                    let inside = (self.bounds.0..=self.bounds.1).contains(&spot.x);
                    if (reach.safe || escapes) && distinct && inside {
                        found.push(reach);
                    }
                }
            }
        }
        (found, simulated_ticks)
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
        if self.head_under_water(unit) {
            danger += SUBMERGED_DANGER;
        }
        if self.touches_hazard(unit) {
            danger += HAZARD_CONTACT_DANGER;
        }
        if unit.motion != Motion::Grounded {
            danger += VOID_DANGER;
        }
        danger + self.edge_danger(center) + self.rising_lava_danger(unit) + self.mine_danger(center)
    }

    fn edge_danger(&self, center: IVec2) -> i32 {
        let margin = (center.x - self.bounds.0).min(self.bounds.1 - center.x);
        (EDGE_MARGIN - margin).max(0) * EDGE_DANGER_PER_CELL
    }

    fn rising_lava_danger(&self, unit: &Unit) -> i32 {
        if self.flood <= 0 {
            return 0;
        }
        let steep = (LAVA_SAFE_GAP - self.flood_gap(unit)).clamp(0, FLOOD_GAP_MAX);
        steep * LAVA_RISE_DANGER_PER_CELL + self.comfort_danger(unit)
    }

    pub fn flood_gap(&self, unit: &Unit) -> i32 {
        self.world.height() - self.flood - unit.rect().max_y
    }

    pub fn comfort_danger(&self, unit: &Unit) -> i32 {
        if self.flood <= 0 {
            return 0;
        }
        (FLOOD_COMFORT_GAP - self.flood_gap(unit)).clamp(0, FLOOD_COMFORT_GAP)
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

    pub(crate) fn sight_clear(&self, from: IVec2, to: IVec2) -> bool {
        line_walk(from, to)
            .filter(|cell| *cell != to)
            .all(|cell| !self.world.is_blocking(cell.x, cell.y))
    }

    pub fn tactics(&self, unit: &Unit) -> Option<Tactics> {
        let center = unit.center();
        let enemy = self.nearest_enemy(center)?;
        let target = enemy.center();
        let clear = self.sight_clear(center, target);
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

    pub fn cover_value(&self, unit: &Unit) -> i32 {
        let Some(tactics) = self.tactics(unit) else {
            return 0;
        };
        let cover = if tactics.line_of_sight {
            0
        } else {
            COVER_BONUS
        };
        cover + tactics.nearest_distance.min(ENEMY_GAP_CLAMP) / ENEMY_GAP_DIVISOR
            - self.danger(unit) * RETREAT_DANGER_WEIGHT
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
        let safety = self.safety(&reach.unit, threats);
        let posture = if safety >= POSTURE_SAFE_MARGIN {
            self.posture_value(&reach.unit, gap)
        } else {
            0
        };
        safety * SAFETY_WEIGHT + gap / ENEMY_GAP_DIVISOR + posture
            - self.danger(&reach.unit) * RETREAT_DANGER_WEIGHT
            - reach.damage * DAMAGE_PENALTY
    }

    fn posture_value(&self, unit: &Unit, gap: i32) -> i32 {
        let Posture {
            sight_cover,
            roof_cover,
            gap_weight,
        } = self.posture;
        let mut value = gap / ENEMY_GAP_DIVISOR * gap_weight;
        if sight_cover != 0
            && self
                .tactics(unit)
                .is_some_and(|tactics| !tactics.line_of_sight)
        {
            value += sight_cover;
        }
        if roof_cover != 0 && self.roofed(unit) {
            value += roof_cover;
        }
        value
    }

    fn roofed(&self, unit: &Unit) -> bool {
        let rect = unit.rect();
        let above = IRect::new(
            rect.min_x,
            rect.min_y - ROOF_REACH,
            rect.max_x,
            rect.min_y - 1,
        )
        .intersect(&self.world.bounds());
        self.world.rect_blocked(above)
    }

    fn position_after(&self, start: &Unit, buttons: &[Buttons], ticks: u32) -> (IVec2, u32) {
        let mut traveler = Traveler::new(start.clone(), self.touches_hazard(start));
        for &pressed in buttons.iter().take(ticks as usize) {
            traveler.advance(self, pressed);
        }
        (traveler.unit.center(), traveler.buttons.len() as u32)
    }

    pub fn retreat_lengths(&self, simple: bool) -> &'static [u32] {
        if self.flood > 0 {
            &FLOOD_WALK_LENGTHS
        } else if simple {
            &SHORT_WALK_LENGTHS
        } else {
            &WALK_LENGTHS
        }
    }

    pub fn best_retreat(
        &self,
        start: &Unit,
        ticks_available: u32,
        threats: &[Threat],
        simple: bool,
    ) -> Retreat {
        self.retreat_between_blasts(start, ticks_available, threats, simple, &[])
    }

    pub fn retreat_between_blasts(
        &self,
        start: &Unit,
        ticks_available: u32,
        threats: &[Threat],
        simple: bool,
        blasts: &[TimedBlast],
    ) -> Retreat {
        let mut lengths = self.retreat_lengths(simple).to_vec();
        lengths.push(ticks_available);
        let jumps = self.flood > 0 || !simple;
        let (options, mut simulated_ticks) =
            self.reachable(start, ticks_available, &lengths, jumps);
        let mut clear = Vec::new();
        let mut caught = Vec::new();
        for reach in options {
            let hit = blasts.iter().any(|blast| {
                let (spot, ticks) = self.position_after(start, &reach.buttons, blast.tick);
                simulated_ticks += ticks;
                distance(spot, blast.threat.at) <= blast.threat.radius + OWN_SAFE_MARGIN
            });
            if hit {
                caught.push(reach);
            } else {
                clear.push(reach);
            }
        }
        let options = if clear.is_empty() { caught } else { clear };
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

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: i32 = 296;
    const BOUNDS: (i32, i32) = (48, 247);
    const HEIGHT: i32 = 120;
    const SEA_TOP: i32 = 60;

    fn sea() -> World {
        let mut world = World::new(WIDTH, HEIGHT, 5);
        for y in SEA_TOP..HEIGHT {
            for x in 0..WIDTH {
                let material = if y >= 110 {
                    Material::Rock
                } else {
                    Material::Water
                };
                world.place(x, y, material);
            }
        }
        world
    }

    fn environment<'a>(world: &'a World, units: &'a [Unit]) -> Environment<'a> {
        Environment {
            world,
            units,
            mines: &[],
            crates: &[],
            unit_hp: 200,
            lava_level: 0,
            flood: 0,
            wind: 0,
            fall_damage: true,
            bounds: BOUNDS,
            player: 0,
            retreat_ticks: 120,
            posture: Posture::default(),
        }
    }

    #[test]
    fn bots_never_plan_in_the_open_sea() {
        let world = sea();
        for start in [BOUNDS.0 + 6, BOUNDS.1 - 10] {
            let mut unit = Unit::new(
                0,
                0,
                IVec2 {
                    x: start,
                    y: SEA_TOP - 4,
                },
                200,
            );
            unit.motion = Motion::Airborne;
            let units = [unit.clone()];
            let env = environment(&world, &units);
            let (options, _) = env.reachable(&unit, 300, &WALK_LENGTHS, true);
            assert!(!options.is_empty());
            for reach in options {
                let x = reach.unit.center().x;
                assert!(
                    (BOUNDS.0..=BOUNDS.1).contains(&x),
                    "planned a destination at {x}"
                );
            }
        }
    }

    #[test]
    fn bots_measure_the_edges_from_the_play_bounds() {
        let mut world = World::new(WIDTH, HEIGHT, 5);
        for y in SEA_TOP..HEIGHT {
            for x in 0..WIDTH {
                world.place(x, y, Material::Rock);
            }
        }
        let env = environment(&world, &[]);
        let standing = |center: i32| {
            let mut unit = Unit::new(
                0,
                0,
                IVec2 {
                    x: center - crate::tuning::UNIT_WIDTH / 2,
                    y: SEA_TOP - crate::tuning::UNIT_HEIGHT,
                },
                200,
            );
            unit.motion = Motion::Grounded;
            unit
        };
        for center in [BOUNDS.0 + EDGE_HARD_MARGIN, BOUNDS.1 - EDGE_HARD_MARGIN] {
            assert!(env.rests_safely(&standing(center)), "{center}");
        }
        for center in [
            BOUNDS.0 - 20,
            BOUNDS.0 + EDGE_HARD_MARGIN - 1,
            BOUNDS.1 - EDGE_HARD_MARGIN + 1,
            BOUNDS.1 + 20,
        ] {
            assert!(!env.rests_safely(&standing(center)), "{center}");
        }
        assert_eq!(
            env.danger(&standing(BOUNDS.0)),
            env.danger(&standing(BOUNDS.1))
        );
        assert!(env.danger(&standing(BOUNDS.0)) > env.danger(&standing(150)));
    }

    #[test]
    fn a_burn_is_not_a_hard_landing() {
        let mut world = World::new(WIDTH, HEIGHT, 5);
        for y in SEA_TOP..HEIGHT {
            for x in 0..WIDTH {
                world.place(x, y, Material::Rock);
            }
        }
        let env = environment(&world, &[]);
        for burning_ticks in 46..=75 {
            let mut unit = Unit::new(
                0,
                0,
                IVec2 {
                    x: 150,
                    y: SEA_TOP - crate::tuning::UNIT_HEIGHT - 2,
                },
                200,
            );
            unit.motion = Motion::Airborne;
            unit.burning_ticks = burning_ticks;
            unit.hazard_clock = burning_ticks % crate::tuning::HAZARD_INTERVAL_TICKS;
            let reach = env.simulate(
                &unit,
                Walk {
                    facing: unit.facing,
                    ticks: 0,
                    jump: false,
                },
            );
            assert!(reach.safe, "burning for {burning_ticks} ticks");
        }
    }
}
