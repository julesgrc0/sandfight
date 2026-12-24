use std::cell::Cell;

use sf_core::IRect;
use sf_profile::{Config, Name, Slice, Timeline, Track};
use sf_sim::{Material, World};

thread_local! {
    static NOW: Cell<u64> = const { Cell::new(0) };
}

fn clock() -> u64 {
    NOW.set(NOW.get() + 1_000);
    NOW.get()
}

fn recorded(play: impl FnOnce()) -> Timeline {
    sf_profile::start(Config {
        capacity: 1 << 14,
        clock,
        tracks: Track::ALL,
    });
    play();
    Timeline::of(&sf_profile::stop().expect("recording"))
}

fn fill(world: &mut World, rect: IRect, mat: Material) {
    for y in rect.min_y..=rect.max_y {
        for x in rect.min_x..=rect.max_x {
            world.place(x, y, mat);
        }
    }
}

fn named(timeline: &Timeline, name: Name) -> Vec<(usize, Slice)> {
    timeline
        .slices
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, slice)| slice.name == name.index())
        .collect()
}

fn counted(timeline: &Timeline, name: Name) -> Vec<(Option<usize>, u32)> {
    timeline
        .samples
        .iter()
        .filter(|sample| sample.name == name.index())
        .map(|sample| (sample.slice, sample.value))
        .collect()
}

#[test]
fn a_step_reports_its_work_under_the_world_span() {
    if !sf_profile::ENABLED {
        return;
    }
    let mut world = World::new(64, 64, 5);
    fill(&mut world, IRect::new(20, 4, 40, 12), Material::Sand);
    let timeline = recorded(|| {
        for _ in 0..3 {
            world.step();
        }
    });
    let steps = named(&timeline, Name::World);
    assert_eq!(steps.len(), 3);
    for name in [Name::ActiveChunks, Name::VisitedCells, Name::MovedCells] {
        let samples = counted(&timeline, name);
        let parents: Vec<Option<usize>> = samples.iter().map(|&(slice, _)| slice).collect();
        let expected: Vec<Option<usize>> = steps.iter().map(|&(index, _)| Some(index)).collect();
        assert_eq!(parents, expected, "{name:?}");
    }
    assert!(
        counted(&timeline, Name::VisitedCells)
            .iter()
            .all(|&(_, value)| value > 0)
    );
}

#[test]
fn an_explosion_nests_its_cluster_analysis() {
    if !sf_profile::ENABLED {
        return;
    }
    let mut world = World::new(64, 64, 5);
    let bounds = world.bounds();
    fill(&mut world, bounds, Material::Dirt);
    let timeline = recorded(|| {
        world.explode(32, 32, 8);
    });
    let explosions = named(&timeline, Name::Explosions);
    let analyses = named(&timeline, Name::Quadtree);
    assert_eq!(explosions.len(), 1);
    assert_eq!(analyses.len(), 1);
    assert_eq!(analyses[0].1.parent, Some(explosions[0].0));
}

#[test]
fn a_checksum_counts_every_cell() {
    if !sf_profile::ENABLED {
        return;
    }
    let world = World::new(48, 32, 5);
    let timeline = recorded(|| {
        world.checksum();
    });
    let checksums = named(&timeline, Name::Checksum);
    assert_eq!(checksums.len(), 1);
    assert_eq!(
        counted(&timeline, Name::HashedCells),
        [(Some(checksums[0].0), 48 * 32)]
    );
}
