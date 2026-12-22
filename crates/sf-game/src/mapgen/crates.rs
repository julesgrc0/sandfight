use super::Terrain;
use crate::tuning::CRATE_SIZE;
use sf_core::{IRect, Rng};
use sf_sim::{Material, World};

const MOST: i32 = 3;
const SPACING: i32 = 30;

fn rests(world: &World, terrain: &Terrain, margin: i32, (left, top): (i32, i32)) -> bool {
    (left..left + CRATE_SIZE).all(|x| {
        top > terrain.surface_at(x - margin)
            && (top..top + CRATE_SIZE).all(|y| world.material(x, y) == Material::Empty)
            && world.rect_blocked(IRect::from_pos_size(x, top + CRATE_SIZE, 1, 1))
    })
}

pub(super) fn bury(world: &World, terrain: &Terrain, margin: i32, seed: u32) -> Vec<(i32, i32)> {
    let mut pool: Vec<(i32, i32)> = terrain
        .routes
        .iter()
        .chain(terrain.works.iter().flat_map(|work| &work.galleries))
        .flatten()
        .map(|&(x, feet)| (x + margin - CRATE_SIZE / 2, feet - CRATE_SIZE + 1))
        .filter(|&spot| rests(world, terrain, margin, spot))
        .collect();
    let mut rng = Rng::new(u64::from(seed));
    let wanted = rng.range_i32(1, MOST) as usize;
    let mut spots: Vec<(i32, i32)> = Vec::new();
    while spots.len() < wanted && !pool.is_empty() {
        let pick = rng.range_i32(0, pool.len() as i32 - 1) as usize;
        let spot = pool.swap_remove(pick);
        if spots
            .iter()
            .all(|other| (other.0 - spot.0).abs() >= SPACING)
        {
            spots.push(spot);
        }
    }
    spots
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mapgen::{generate, generate_scene, generate_with_entrances};
    use crate::settings::{GameSettings, MapSize, TerrainMode};
    use crate::{Game, Phase, TickInput};

    const SEEDS: u64 = 40;
    const MIN_PERCENT: u64 = 90;

    fn settings(size: MapSize) -> GameSettings {
        GameSettings {
            map_size: size,
            terrain: TerrainMode::Generated,
            ..GameSettings::default()
        }
    }

    #[test]
    fn crates_are_buried_on_nearly_every_map_apart_and_on_solid_ground() {
        std::thread::scope(|scope| {
            for size in MapSize::ALL {
                scope.spawn(move || {
                    let mut stocked = 0;
                    for seed in 1..=SEEDS {
                        let (world, spots) = generate_scene(&settings(size), 4, seed);
                        stocked += u64::from(!spots.is_empty());
                        assert!(spots.len() <= MOST as usize, "{size:?} {seed}");
                        for (index, &(left, top)) in spots.iter().enumerate() {
                            for x in left..left + CRATE_SIZE {
                                for y in top..top + CRATE_SIZE {
                                    assert_eq!(world.material(x, y), Material::Empty);
                                }
                                assert!(world.rect_blocked(IRect::from_pos_size(
                                    x,
                                    top + CRATE_SIZE,
                                    1,
                                    1
                                )));
                            }
                            for other in &spots[..index] {
                                assert!((other.0 - left).abs() >= SPACING, "{size:?} {seed}");
                            }
                        }
                    }
                    assert!(
                        stocked * 100 >= SEEDS * MIN_PERCENT,
                        "{size:?}: {stocked} of {SEEDS}"
                    );
                });
            }
        });
    }

    #[test]
    fn scenes_are_deterministic_and_match_the_plain_map() {
        let settings = settings(MapSize::Medium);
        let (world, spots) = generate_scene(&settings, 4, 11);
        let (again, others) = generate_scene(&settings, 4, 11);
        assert_eq!(world.checksum(), again.checksum());
        assert_eq!(spots, others);
        assert_eq!(world.checksum(), generate(&settings, 4, 11).checksum());
        assert_eq!(
            spots,
            generate_with_entrances(&settings, 4, 11).1.buried_crates
        );
    }

    #[test]
    fn every_round_starts_with_its_buried_crates() {
        let settings = GameSettings {
            units_per_player: 1,
            rounds_to_win: 3,
            ..settings(MapSize::Small)
        };
        let (world, spots) = generate_scene(&settings, 2, 31);
        assert!(!spots.is_empty());
        let mut game = Game::new(settings, 2, &world, 31).with_buried_crates(spots.clone());
        let placed: Vec<(i32, i32)> = game.crates().iter().map(|c| (c.pos.x, c.pos.y)).collect();
        assert_eq!(placed, spots);
        for _ in 0..5000 {
            if game.phase() == Phase::Action {
                break;
            }
            game.step(&TickInput::default());
        }
        game.forfeit(0);
        for _ in 0..5000 {
            if game.round() == 2 {
                break;
            }
            game.step(&TickInput::default());
        }
        assert_eq!(game.round(), 2);
        assert!(!game.crates().is_empty());
    }
}
