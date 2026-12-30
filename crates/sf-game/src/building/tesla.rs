use crate::event::GameEvent;
use crate::game::{Game, Phase};
use crate::tuning::{
    SHOCK_TICKS, TESLA_CHARGE_TICKS, TESLA_DAMAGE, TESLA_INTERVAL_TICKS, TESLA_REST_TICKS,
    TESLA_WATER_CELLS, TESLA_WATER_SPARKS,
};
use crate::unit::Unit;
use sf_core::{IRect, IVec2};
use sf_sim::{Material, World};

use super::BuildingKind;

pub(crate) struct LiveWater {
    width: i32,
    seen: Vec<u64>,
    cells: Vec<IVec2>,
}

impl LiveWater {
    fn over(world: &World) -> LiveWater {
        let size = (world.width() * world.height()) as usize;
        LiveWater {
            width: world.width(),
            seen: vec![0; size.div_ceil(64)],
            cells: Vec::with_capacity(TESLA_WATER_CELLS),
        }
    }

    fn slot(&self, at: IVec2) -> (usize, u64) {
        let index = (at.y * self.width + at.x) as usize;
        (index / 64, 1 << (index % 64))
    }

    fn contains(&self, at: IVec2) -> bool {
        let (word, bit) = self.slot(at);
        self.seen[word] & bit != 0
    }

    fn spread_to(&mut self, world: &World, at: IVec2) {
        if self.cells.len() >= TESLA_WATER_CELLS
            || !world.in_bounds(at.x, at.y)
            || world.material(at.x, at.y) != Material::Water
            || self.contains(at)
        {
            return;
        }
        let (word, bit) = self.slot(at);
        self.seen[word] |= bit;
        self.cells.push(at);
    }

    fn touches(&self, world: &World, rect: IRect) -> bool {
        let near = rect.expand(1).intersect(&world.bounds());
        (near.min_y..=near.max_y)
            .any(|y| (near.min_x..=near.max_x).any(|x| self.contains(IVec2 { x, y })))
    }

    fn surface(&self, world: &World) -> Vec<IVec2> {
        let open: Vec<IVec2> = self
            .cells
            .iter()
            .copied()
            .filter(|cell| world.material(cell.x, cell.y - 1) != Material::Water)
            .collect();
        let stride = open.len().div_ceil(TESLA_WATER_SPARKS).max(1);
        open.into_iter().step_by(stride).collect()
    }
}

pub(crate) fn conducting(world: &World, from: IVec2, radius: i32) -> LiveWater {
    let mut live = LiveWater::over(world);
    for y in from.y - radius..=from.y + radius {
        for x in from.x - radius..=from.x + radius {
            let at = IVec2 { x, y };
            if within(from, at, radius) {
                live.spread_to(world, at);
            }
        }
    }
    let mut next = 0;
    while let Some(&IVec2 { x, y }) = live.cells.get(next) {
        for (dx, dy) in [(0, -1), (-1, 0), (1, 0), (0, 1)] {
            live.spread_to(
                world,
                IVec2 {
                    x: x + dx,
                    y: y + dy,
                },
            );
        }
        next += 1;
    }
    live
}

fn squared_distance(from: IVec2, at: IVec2) -> i64 {
    i64::from(at.x - from.x).pow(2) + i64::from(at.y - from.y).pow(2)
}

fn within(from: IVec2, at: IVec2, radius: i32) -> bool {
    squared_distance(from, at) <= i64::from(radius).pow(2)
}

impl Game {
    pub(super) fn step_teslas(&mut self) {
        let fighting = matches!(self.phase, Phase::Action | Phase::Retreat);
        for index in 0..self.buildings.len() {
            let building = &mut self.buildings[index];
            if building.kind != BuildingKind::Tesla {
                continue;
            }
            building.clock = building.clock.saturating_sub(1);
            if !fighting {
                building.aim = None;
                building.charge = 0;
            } else if building.clock == 0 && building.hp > 0 {
                building.clock = TESLA_INTERVAL_TICKS;
                self.examine(index);
            }
        }
    }

    fn examine(&mut self, tower: usize) {
        let building = &self.buildings[tower];
        let (from, radius) = (building.center(), building.radius());
        let camp = self.camp_of(building.owner);
        let dry = self.unstruck(tower, |unit| {
            unit.player != camp && within(from, unit.center(), radius)
        });
        let world = &self.world;
        let mut wet = self.unstruck(tower, |unit| {
            world.count_in_rect(unit.rect().expand(1), |material| {
                material == Material::Water
            }) > 0
        });
        wet.retain(|target| !dry.contains(target));
        let mut live = None;
        if !wet.is_empty() {
            let water = conducting(&self.world, from, radius);
            wet.retain(|&target| water.touches(&self.world, self.units[target].rect()));
            live = Some(water);
        }
        let nearest = dry
            .iter()
            .chain(&wet)
            .map(|&target| self.units[target].center())
            .min_by_key(|&at| squared_distance(from, at));
        let (width, height) = (self.world.width(), self.world.height());
        let building = &mut self.buildings[tower];
        let Some(at) = nearest else {
            building.aim = None;
            building.charge = 0;
            return;
        };
        if building.charge >= TESLA_CHARGE_TICKS {
            building.aim = None;
            building.charge = 0;
            building.clock = TESLA_REST_TICKS;
            self.discharge(tower, dry, wet, live);
            return;
        }
        let aim = IVec2 {
            x: at.x.clamp(0, width - 1),
            y: at.y.clamp(0, height - 1),
        };
        building.aim = Some(aim);
        building.charge = (building.charge + TESLA_INTERVAL_TICKS).min(TESLA_CHARGE_TICKS);
        if building.charge == TESLA_INTERVAL_TICKS {
            self.events.push(GameEvent::BuildingAimed {
                id: building.id,
                at: aim,
            });
        }
    }

    fn discharge(
        &mut self,
        tower: usize,
        dry: Vec<usize>,
        wet: Vec<usize>,
        live: Option<LiveWater>,
    ) {
        for target in dry {
            self.electrocute(tower, target, false);
        }
        let Some(live) = live.filter(|_| !wet.is_empty()) else {
            return;
        };
        let cells = live.surface(&self.world);
        for target in wet {
            self.electrocute(tower, target, true);
        }
        self.events.push(GameEvent::WaterCharged { cells });
    }

    fn unstruck(&self, tower: usize, wanted: impl Fn(&Unit) -> bool) -> Vec<usize> {
        let struck = &self.buildings[tower].struck;
        self.units
            .iter()
            .enumerate()
            .filter(|(_, unit)| {
                unit.alive && unit.exposed() && !struck.contains(&unit.id) && wanted(unit)
            })
            .map(|(index, _)| index)
            .collect()
    }

    fn electrocute(&mut self, tower: usize, target: usize, through_water: bool) {
        let unit = self.units[target].id;
        let building = &mut self.buildings[tower];
        building.struck.push(unit);
        let (id, owner) = (building.id, building.owner);
        if !self.strike(target, TESLA_DAMAGE, Some(owner)) {
            return;
        }
        self.events.push(GameEvent::Electrified {
            building: id,
            unit,
            through_water,
        });
        if self.units[target].alive {
            self.units[target].shocked_ticks = SHOCK_TICKS;
            self.let_go(unit);
        }
    }

    fn let_go(&mut self, unit: u8) {
        if self.active_unit == Some(unit) {
            self.charging = false;
            self.power = 0;
        }
        if self.drill.is_some_and(|drill| drill.unit == unit) {
            self.stop_drill();
        }
        if self.rope.as_ref().is_some_and(|rope| rope.unit == unit) {
            self.release_rope();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building::BuildingKind;
    use crate::event::GameEvent;
    use crate::game::Phase;
    use crate::input::{Buttons, TickInput};
    use crate::settings::{CrateRate, GameSettings};
    use crate::tuning::{
        SHOCK_TICKS, TESLA_CHARGE_TICKS, TESLA_DAMAGE, TESLA_INTERVAL_TICKS, TESLA_TURNS,
        TESLA_WATER_CELLS, UNIT_HEIGHT,
    };
    use crate::unit::{Facing, Motion};
    use crate::weapon::WeaponKind;
    use sf_core::FxVec2;
    use sf_sim::Material;

    const TOWER: IVec2 = IVec2 { x: 196, y: 80 };
    const OWNER: usize = 0;
    const FOE: usize = 1;
    const STRIKE_TICKS: u32 = TESLA_CHARGE_TICKS + 1;

    fn wired() -> Game {
        let mut map = World::new(600, 200, 1);
        for y in 100..200 {
            for x in 0..600 {
                map.place(x, y, Material::Rock);
            }
        }
        let settings = GameSettings {
            units_per_player: 1,
            crates: CrateRate::Off,
            wind: false,
            ..GameSettings::default()
        };
        let spawns = [40, 300, 520].map(|x| IVec2 { x, y: 0 });
        let mut game = Game::with_spawns(settings, 3, &map, 1, &spawns);
        for _ in 0..4000 {
            if game.phase() == Phase::Action {
                break;
            }
            game.step(&TickInput::default());
        }
        game.add_building(BuildingKind::Tesla, OWNER as u8, TOWER, Facing::Right)
            .unwrap();
        game.buildings[0].grounded = true;
        game.events.clear();
        game
    }

    fn put(game: &mut Game, unit: usize, x: i32) {
        game.units[unit].pos = FxVec2::from_ints(x, 100 - UNIT_HEIGHT);
        game.units[unit].motion = Motion::Grounded;
    }

    fn pool(game: &mut Game, from: i32, to: i32) {
        for x in from..=to {
            game.world.place(x, 99, Material::Water);
        }
    }

    fn strikes(game: &mut Game, ticks: u32) {
        for _ in 0..ticks {
            game.step_teslas();
        }
    }

    fn lost(game: &Game, unit: usize) -> i32 {
        game.settings.unit_hp - game.units[unit].hp
    }

    fn through_water(game: &Game, wanted: usize) -> Option<bool> {
        game.events.iter().find_map(|event| match *event {
            GameEvent::Electrified {
                unit,
                through_water,
                ..
            } if usize::from(unit) == wanted => Some(through_water),
            _ => None,
        })
    }

    #[test]
    fn the_tower_charges_before_it_strikes() {
        let mut game = wired();
        put(&mut game, FOE, 220);
        strikes(&mut game, 1);
        assert_eq!(
            game.events,
            vec![GameEvent::BuildingAimed {
                id: 0,
                at: game.units[FOE].center()
            }]
        );
        assert_eq!(game.buildings[0].aim, Some(game.units[FOE].center()));
        strikes(&mut game, TESLA_CHARGE_TICKS - 1);
        assert_eq!(lost(&game, FOE), 0);
        assert_eq!(game.buildings[0].charge, TESLA_CHARGE_TICKS);
        strikes(&mut game, TESLA_INTERVAL_TICKS);
        assert_eq!(lost(&game, FOE), TESLA_DAMAGE);
        assert_eq!((game.buildings[0].charge, game.buildings[0].aim), (0, None));
    }

    #[test]
    fn leaving_in_time_avoids_the_strike() {
        let mut game = wired();
        put(&mut game, FOE, 220);
        strikes(&mut game, TESLA_CHARGE_TICKS - TESLA_INTERVAL_TICKS);
        put(&mut game, FOE, 300);
        strikes(&mut game, 100);
        assert_eq!(lost(&game, FOE), 0);
        assert_eq!((game.buildings[0].charge, game.buildings[0].aim), (0, None));
    }

    #[test]
    fn the_end_of_the_turn_drops_the_charge() {
        let mut game = wired();
        put(&mut game, FOE, 220);
        strikes(&mut game, 20);
        assert!(game.buildings[0].charge > 0);
        game.phase = Phase::Resolve;
        strikes(&mut game, 1);
        assert_eq!((game.buildings[0].charge, game.buildings[0].aim), (0, None));
    }

    #[test]
    fn each_foe_in_range_is_struck_once_a_turn() {
        let mut game = wired();
        put(&mut game, FOE, 220);
        strikes(&mut game, 200);
        assert_eq!(lost(&game, FOE), TESLA_DAMAGE);
        assert_eq!(game.units[FOE].shocked_ticks, SHOCK_TICKS);
        assert_eq!(through_water(&game, FOE), Some(false));
        game.age_buildings();
        strikes(&mut game, 100);
        assert_eq!(lost(&game, FOE), 2 * TESLA_DAMAGE);
    }

    #[test]
    fn the_owner_is_spared_on_dry_ground_and_the_bubble_protects() {
        let mut game = wired();
        put(&mut game, OWNER, 180);
        put(&mut game, FOE, 220);
        game.units[FOE].shielded = true;
        strikes(&mut game, 100);
        assert_eq!((lost(&game, OWNER), lost(&game, FOE)), (0, 0));
        assert_eq!(game.units[FOE].shocked_ticks, 0);
    }

    #[test]
    fn nothing_is_struck_while_the_turn_resolves() {
        let mut game = wired();
        put(&mut game, FOE, 220);
        game.phase = Phase::Resolve;
        strikes(&mut game, 100);
        assert_eq!(lost(&game, FOE), 0);
    }

    #[test]
    fn water_carries_the_current_past_the_radius_and_to_the_owner() {
        let mut game = wired();
        put(&mut game, OWNER, 280);
        put(&mut game, FOE, 340);
        pool(&mut game, 215, 345);
        strikes(&mut game, STRIKE_TICKS);
        assert_eq!(lost(&game, OWNER), TESLA_DAMAGE);
        assert_eq!(lost(&game, FOE), TESLA_DAMAGE);
        assert_eq!(through_water(&game, FOE), Some(true));
        assert!(game.events.iter().any(|event| matches!(
            event,
            GameEvent::WaterCharged { cells } if !cells.is_empty() && cells.len() <= 64
        )));
    }

    #[test]
    fn a_separate_sheet_of_water_stays_dead() {
        let mut game = wired();
        put(&mut game, FOE, 340);
        pool(&mut game, 215, 280);
        pool(&mut game, 300, 345);
        strikes(&mut game, 100);
        assert_eq!(lost(&game, FOE), 0);
    }

    #[test]
    fn the_search_stops_at_its_cap_whatever_the_unit_order() {
        let mut game = wired();
        for y in 100..200 {
            for x in 200..600 {
                game.world.place(x, y, Material::Water);
            }
        }
        let live = conducting(&game.world, game.buildings[0].center(), 45);
        assert_eq!(live.cells.len(), TESLA_WATER_CELLS);
        let struck = |near: usize, far: usize| {
            let mut game = game.clone();
            put(&mut game, near, 260);
            put(&mut game, far, 560);
            strikes(&mut game, STRIKE_TICKS);
            (lost(&game, near), lost(&game, far))
        };
        assert_eq!(struck(FOE, 2), (TESLA_DAMAGE, 0));
        assert_eq!(struck(2, FOE), (TESLA_DAMAGE, 0));
    }

    #[test]
    fn the_tower_goes_after_its_turns() {
        let mut game = wired();
        for _ in 1..TESLA_TURNS {
            game.age_buildings();
        }
        assert_eq!(game.buildings.len(), 1);
        game.age_buildings();
        assert!(game.buildings.is_empty());
        assert!(matches!(
            game.events.last(),
            Some(GameEvent::BuildingExpired { .. })
        ));
    }

    #[test]
    fn a_shocked_charge_is_dropped_and_nothing_leaves() {
        let mut game = wired();
        put(&mut game, FOE, 220);
        game.active_player = Some(1);
        game.active_unit = Some(FOE as u8);
        game.selected_weapon = WeaponKind::Rocket;
        game.shots_left = 1;
        let held = TickInput {
            buttons: Buttons::FIRE,
            commands: Vec::new(),
        };
        game.step(&held);
        game.buildings[0].clock = 0;
        game.buildings[0].charge = TESLA_CHARGE_TICKS;
        game.step(&held);
        assert!(game.units[FOE].shocked());
        assert!(!game.charging);
        for _ in 0..30 {
            game.step(&held);
        }
        game.step(&TickInput::default());
        assert!(game.projectiles.is_empty() && !game.charging && !game.shot_fired);
    }

    #[test]
    fn a_shocked_unit_neither_walks_nor_aims_but_still_falls() {
        let mut game = wired();
        put(&mut game, FOE, 300);
        game.active_player = Some(1);
        game.active_unit = Some(FOE as u8);
        game.units[FOE].shocked_ticks = 10;
        let pushed = TickInput {
            buttons: Buttons::RIGHT | Buttons::UP | Buttons::JUMP,
            commands: Vec::new(),
        };
        let before = (game.units[FOE].pos, game.units[FOE].aim_degrees);
        for left in (0..10).rev() {
            game.step(&pushed);
            assert_eq!(game.units[FOE].shocked_ticks, left);
        }
        assert_eq!((game.units[FOE].pos, game.units[FOE].aim_degrees), before);
        game.units[FOE].shocked_ticks = 60;
        game.units[FOE].pos = FxVec2::from_ints(300, 40);
        game.units[FOE].motion = Motion::Airborne;
        for _ in 0..20 {
            game.step(&pushed);
        }
        assert!(game.units[FOE].pos.floor().y > 40);
    }

    #[test]
    fn a_shock_survives_saving_and_is_bounded_on_load() {
        let mut game = wired();
        put(&mut game, FOE, 220);
        strikes(&mut game, STRIKE_TICKS);
        let back = Game::load(&game.save()).unwrap();
        assert_eq!(back.units[FOE].shocked_ticks, SHOCK_TICKS);
        assert_eq!(back.buildings[0].struck, vec![FOE as u8]);
        assert_eq!(back.checksum(), game.checksum());
        let mut calm = back.clone();
        calm.units[FOE].shocked_ticks -= 1;
        assert_ne!(calm.checksum(), game.checksum());
        calm.units[FOE].shocked_ticks = SHOCK_TICKS + 1;
        assert!(Game::load(&calm.save()).is_err());
        let mut lone = back;
        lone.buildings[0].owner = 200;
        strikes(&mut lone, 20);
    }
}
