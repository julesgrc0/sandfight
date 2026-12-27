use crate::event::GameEvent;
use crate::game::{Game, Phase};
use crate::mapgen::{WALL_REACH, sea_level};
use crate::tuning::{ARRIVAL_FIRST, ARRIVAL_STEP, DROP_MIN_SPACING, UNIT_HEIGHT, UNIT_WIDTH};
use crate::unit::Motion;
use sf_core::{FxVec2, IRect, IVec2, Rng};
use sf_profile::Name;
use sf_sim::{Material, MaterialKind, World};

const CANDIDATES_PER_UNIT: u32 = 64;
const FALLBACK_X: i32 = 2;
const MARGIN: i32 = 2;
const PERCH_REACH: i32 = 20;
const PERCH_DROP: i32 = 16;

pub fn land_span(world: &World) -> (i32, i32) {
    let last_column = world.width() - 1;
    let first = (0..=last_column).find(|&x| is_land_column(world, x));
    let last = (0..=last_column).rev().find(|&x| is_land_column(world, x));
    if sf_profile::ENABLED {
        let from_left = first.map_or(world.width(), |x| x + 1);
        let from_right = last.map_or(world.width(), |x| last_column - x + 1);
        sf_profile::counter(Name::ReliefColumns, (from_left + from_right) as u32);
    }
    first.zip(last).unwrap_or((0, last_column))
}

fn is_land_column(world: &World, x: i32) -> bool {
    let level = sea_level(world.height());
    let slab = |material: Material| matches!(material, Material::Ice | Material::Snow);
    (0..level)
        .map(|y| world.material(x, y))
        .find(|&material| {
            !slab(material)
                && !matches!(
                    material.kind(),
                    MaterialKind::Empty | MaterialKind::Gas | MaterialKind::Fire
                )
        })
        .is_some_and(|material| !matches!(material, Material::Water | Material::Lava))
}

pub fn is_sea_column(world: &World, x: i32) -> bool {
    (0..sea_level(world.height())).all(|y| {
        matches!(
            world.material(x, y).kind(),
            MaterialKind::Empty | MaterialKind::Gas | MaterialKind::Fire
        )
    })
}

fn is_dry(world: &World, x: i32, width: i32) -> bool {
    (x..x + width).all(|column| !is_sea_column(world, column))
}

fn is_over_water(world: &World, x: i32) -> bool {
    let below = sea_level(world.height()) + 1;
    (x..x + UNIT_WIDTH).any(|column| {
        matches!(
            world.material(column, below),
            Material::Water | Material::Ice
        )
    })
}

fn nearest_dry_column(
    (lowest, highest): (i32, i32),
    from: i32,
    accepts: impl Fn(i32) -> bool,
) -> Option<i32> {
    (lowest..=highest)
        .filter(|&x| accepts(x))
        .min_by_key(|&x| (x - from).abs())
}

pub(crate) fn dry_column(
    world: &World,
    (lowest, highest): (i32, i32),
    width: i32,
    rng: &mut Rng,
) -> i32 {
    let mut x = lowest;
    for _ in 0..CANDIDATES_PER_UNIT {
        x = rng.range_i32(lowest, highest);
        if is_dry(world, x, width) {
            return x;
        }
    }
    nearest_dry_column((lowest, highest), x, |column| is_dry(world, column, width)).unwrap_or(x)
}

pub(crate) fn land_bounds(world: &World, lowest: i32, highest: i32) -> (i32, i32) {
    let (first, last) = land_span(world);
    let from = if first <= lowest {
        lowest
    } else {
        (first + DROP_MIN_SPACING).max(lowest)
    };
    let to = if last >= highest {
        highest
    } else {
        (last - DROP_MIN_SPACING).min(highest)
    };
    if from <= to {
        (from, to)
    } else {
        (lowest, highest)
    }
}

fn resting_top(world: &World, x: i32, (width, height): (i32, i32)) -> Option<i32> {
    let mut open = 0;
    for y in 0..world.height() {
        if !world.rect_blocked(IRect::from_pos_size(x, y, width, 1)) {
            open += 1;
        } else {
            if open >= height {
                return Some(y - height);
            }
            open = 0;
        }
    }
    None
}

fn is_dry_spot(world: &World, spot: IVec2, (width, height): (i32, i32)) -> bool {
    let body = IRect::from_pos_size(spot.x, spot.y, width, height);
    let floor = IRect::from_pos_size(spot.x, spot.y + height, width, 1);
    world.count_in_rect(body, |material| material != Material::Empty) == 0
        && world.count_in_rect(floor, |material| {
            matches!(material, Material::Water | Material::Lava)
        }) == 0
}

fn resting_spots(world: &World, (first, last): (i32, i32), size: (i32, i32)) -> Vec<IVec2> {
    let _placement = sf_profile::span(Name::Placement);
    (first + WALL_REACH..=last - WALL_REACH - size.0 + 1)
        .filter_map(|x| resting_top(world, x, size).map(|y| IVec2 { x, y }))
        .collect()
}

fn is_perched(world: &World, spot: IVec2, size: (i32, i32)) -> bool {
    [-PERCH_REACH, PERCH_REACH].into_iter().all(|shift| {
        let x = (spot.x + shift).clamp(0, world.width() - size.0);
        resting_top(world, x, size).is_some_and(|y| y - spot.y > PERCH_DROP)
    })
}

pub(crate) fn hall_spots(world: &World, bounds: (i32, i32), size: (i32, i32)) -> Vec<IVec2> {
    let mut spots = resting_spots(world, bounds, size);
    spots.retain(|&spot| is_dry_spot(world, spot, size) && !is_perched(world, spot, size));
    spots
}

fn pick_apart(spots: &[IVec2], taken: &[i32], rng: &mut Rng) -> Option<IVec2> {
    let gap = |spot: &IVec2| {
        taken
            .iter()
            .map(|&x| (x - spot.x).abs())
            .min()
            .unwrap_or(i32::MAX)
    };
    let apart: Vec<IVec2> = spots
        .iter()
        .copied()
        .filter(|spot| gap(spot) >= DROP_MIN_SPACING)
        .collect();
    if apart.is_empty() {
        return spots.iter().copied().max_by_key(gap);
    }
    Some(apart[rng.range_i32(0, apart.len() as i32 - 1) as usize])
}

impl Game {
    pub(crate) fn step_arrivals(&mut self) {
        if self.phase != Phase::Drop || !self.settings.is_underground() {
            return;
        }
        for index in 0..self.units.len() {
            if self.phase_elapsed >= ARRIVAL_FIRST + index as u32 * ARRIVAL_STEP {
                self.arrive(index);
            }
        }
    }

    pub(crate) fn land_everyone(&mut self) {
        if !self.settings.is_underground() {
            self.release_aboard_units();
            return;
        }
        for index in 0..self.units.len() {
            self.arrive(index);
        }
    }

    fn arrival_spot(&mut self) -> IVec2 {
        let size = (UNIT_WIDTH, UNIT_HEIGHT);
        let bounds = self.play_bounds();
        let taken: Vec<i32> = self
            .units
            .iter()
            .filter(|unit| unit.alive && unit.motion != Motion::Aboard)
            .map(|unit| unit.rect().min_x)
            .collect();
        let mut spots = hall_spots(&self.world, bounds, size);
        if spots.is_empty() {
            spots = resting_spots(&self.world, bounds, size);
        }
        pick_apart(&spots, &taken, &mut self.rng).unwrap_or(IVec2 {
            x: self.world.width() / 2,
            y: self.world.height() / 2,
        })
    }

    fn arrive(&mut self, index: usize) {
        let unit = &self.units[index];
        if !unit.alive || unit.motion != Motion::Aboard {
            return;
        }
        let spot = self.arrival_spot();
        let unit = &mut self.units[index];
        unit.pos = FxVec2::from_ints(spot.x, spot.y);
        unit.vel = FxVec2::ZERO;
        unit.motion = Motion::Airborne;
        let id = unit.id;
        self.events.push(GameEvent::Arrived { unit: id });
    }
}

pub fn drop_positions(world: &World, count: usize, rng: &mut Rng) -> Vec<IVec2> {
    drop_positions_where(world, count, rng, |x| is_dry(world, x, UNIT_WIDTH))
}

pub(crate) fn drop_positions_on_drawn(world: &World, count: usize, rng: &mut Rng) -> Vec<IVec2> {
    drop_positions_where(world, count, rng, |_| true)
}

fn drop_positions_where(
    world: &World,
    count: usize,
    rng: &mut Rng,
    accepts: impl Fn(i32) -> bool,
) -> Vec<IVec2> {
    let _placement = sf_profile::span(Name::Placement);
    let mut chosen: Vec<i32> = Vec::with_capacity(count);
    let span = land_bounds(world, MARGIN, world.width() - UNIT_WIDTH - MARGIN);
    for _ in 0..count {
        chosen.push(pick_column(world, span, &chosen, rng, &accepts));
    }
    chosen.into_iter().map(|x| IVec2 { x, y: 0 }).collect()
}

pub(crate) fn drop_positions_by_island(
    world: &World,
    left_sides: impl IntoIterator<Item = bool>,
    rng: &mut Rng,
) -> Vec<IVec2> {
    let _placement = sf_profile::span(Name::Placement);
    let (lowest, highest) = land_bounds(world, MARGIN, world.width() - UNIT_WIDTH - MARGIN);
    let middle = world.width() / 2;
    let accepts = |x: i32| is_dry(world, x, UNIT_WIDTH) && !is_over_water(world, x);
    let mut chosen: Vec<i32> = Vec::new();
    for left in left_sides {
        let span = if left {
            (lowest, highest.min(middle - UNIT_WIDTH))
        } else {
            (lowest.max(middle), highest)
        };
        chosen.push(pick_column(world, span, &chosen, rng, accepts));
    }
    chosen.into_iter().map(|x| IVec2 { x, y: 0 }).collect()
}

fn pick_column(
    world: &World,
    (lowest, highest): (i32, i32),
    chosen: &[i32],
    rng: &mut Rng,
    accepts: impl Fn(i32) -> bool,
) -> i32 {
    let mut best: Option<(i32, i32)> = None;
    for _ in 0..CANDIDATES_PER_UNIT {
        let x = rng.range_i32(lowest, highest);
        if world.rect_blocked(IRect::from_pos_size(x, 0, UNIT_WIDTH, UNIT_HEIGHT)) || !accepts(x) {
            continue;
        }
        let spacing = chosen
            .iter()
            .map(|&other| (other - x).abs())
            .min()
            .unwrap_or(i32::MAX);
        if spacing >= DROP_MIN_SPACING {
            return x;
        }
        if best.is_none_or(|(_, best_spacing)| spacing > best_spacing) {
            best = Some((x, spacing));
        }
    }
    best.map(|(x, _)| x)
        .or_else(|| nearest_dry_column((lowest, highest), (lowest + highest) / 2, accepts))
        .unwrap_or(FALLBACK_X)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::TickInput;
    use crate::map_options::Landform;
    use crate::settings::{GameSettings, TerrainMode};
    use crate::tuning::{DROP_MAX_TICKS, SETTLE_MAX_TICKS};

    const WIDTH: i32 = 300;
    const HEIGHT: i32 = 100;

    fn island_world(first: i32, last: i32) -> World {
        let mut world = World::new(WIDTH, HEIGHT, 1);
        for x in 0..WIDTH {
            if (first..=last).contains(&x) {
                world.place(x, 60, Material::Rock);
            } else {
                world.place(x, 85, Material::Water);
            }
        }
        world
    }

    #[test]
    fn land_span_skips_the_sea() {
        let world = island_world(100, 199);
        assert_eq!(land_span(&world), (100, 199));
    }

    #[test]
    fn land_span_ignores_ice_and_lava() {
        let mut world = island_world(100, 199);
        world.place(100, 60, Material::Ice);
        world.place(199, 60, Material::Lava);
        assert_eq!(land_span(&world), (101, 198));
    }

    #[test]
    fn steam_and_fire_over_the_sea_are_not_land() {
        let mut world = island_world(100, 199);
        world.place(20, 40, Material::Steam);
        world.place(40, 40, Material::Smoke);
        world.place(260, 40, Material::Fire);
        assert_eq!(land_span(&world), (100, 199));
    }

    #[test]
    fn land_under_smoke_stays_land() {
        let mut world = island_world(100, 199);
        world.place(100, 30, Material::Smoke);
        world.place(100, 31, Material::Steam);
        world.place(199, 30, Material::Fire);
        assert_eq!(land_span(&world), (100, 199));
    }

    #[test]
    fn land_span_covers_everything_without_land() {
        let world = World::new(WIDTH, HEIGHT, 1);
        assert_eq!(land_span(&world), (0, WIDTH - 1));
    }

    #[test]
    fn drops_stay_inside_the_reduced_span() {
        let world = island_world(100, 199);
        let mut rng = Rng::new(3);
        for position in drop_positions(&world, 32, &mut rng) {
            assert!(position.x >= 100 + DROP_MIN_SPACING);
            assert!(position.x <= 199 - DROP_MIN_SPACING);
        }
    }

    fn sealed_cavern() -> Game {
        let mut map = World::new(WIDTH, HEIGHT, 1);
        for x in 0..WIDTH {
            for y in 0..HEIGHT {
                map.place(x, y, Material::Rock);
            }
        }
        let mut settings = GameSettings {
            terrain: TerrainMode::Generated,
            ..GameSettings::default()
        };
        settings.map.landform = Landform::Cavern;
        Game::new(settings, 2, &map, 1)
    }

    fn arrived(game: &Game) -> usize {
        game.units
            .iter()
            .filter(|unit| unit.motion != Motion::Aboard)
            .count()
    }

    #[test]
    fn drop_ends_even_without_any_room() {
        let mut game = sealed_cavern();
        for _ in 0..DROP_MAX_TICKS + SETTLE_MAX_TICKS {
            if game.phase == Phase::TurnIntro {
                break;
            }
            game.step(&TickInput::default());
        }
        assert_eq!(game.phase, Phase::TurnIntro);
        assert_eq!(arrived(&game), game.units.len());
    }

    #[test]
    fn whoever_is_late_arrives_when_the_drop_expires() {
        let mut game = sealed_cavern();
        for _ in 0..SETTLE_MAX_TICKS {
            if game.phase == Phase::Drop && !game.units.is_empty() {
                break;
            }
            game.step(&TickInput::default());
        }
        assert_eq!(arrived(&game), 0);
        game.phase_limit = game.phase_elapsed + 1;
        game.step(&TickInput::default());
        assert_eq!(arrived(&game), game.units.len());
        assert_eq!(game.phase, Phase::TurnIntro);
    }

    #[test]
    fn nobody_appears_on_top_of_a_narrow_spire() {
        let mut world = World::new(WIDTH, HEIGHT, 1);
        for x in 0..WIDTH {
            for y in 70..HEIGHT {
                world.place(x, y, Material::Rock);
            }
        }
        for x in 150..162 {
            for y in 30..70 {
                world.place(x, y, Material::Rock);
            }
        }
        let spots = hall_spots(&world, (0, WIDTH - 1), (UNIT_WIDTH, UNIT_HEIGHT));
        assert!(!spots.is_empty());
        for spot in spots {
            assert_eq!(spot.y, 70 - UNIT_HEIGHT, "{spot:?}");
        }
    }

    #[test]
    fn drop_columns_stay_the_same_for_a_fixed_seed() {
        let world = island_world(40, 259);
        let columns = |seed: u64| -> Vec<i32> {
            drop_positions(&world, 8, &mut Rng::new(seed))
                .iter()
                .map(|position| position.x)
                .collect()
        };
        assert_eq!(columns(1), [205, 139, 118, 63, 165, 93, 236, 181]);
        assert_eq!(columns(2), [158, 223, 200, 243, 74, 135, 182, 113]);
    }
}
