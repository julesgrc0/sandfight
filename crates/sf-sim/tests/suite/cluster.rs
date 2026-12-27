use proptest::prelude::*;
use sf_core::{IRect, hash32};
use sf_sim::{
    CLUSTER_DESTROY, CLUSTER_FALL, Cell, Cluster, Material, MaterialKind, NodeClass, Quadtree,
    World,
};

fn fill(world: &mut World, rect: IRect, mat: Material) {
    for y in rect.min_y..=rect.max_y {
        for x in rect.min_x..=rect.max_x {
            world.place(x, y, mat);
        }
    }
}

fn solid_count(world: &World, rect: IRect) -> usize {
    let mut count = 0;
    for y in rect.min_y..=rect.max_y {
        for x in rect.min_x..=rect.max_x {
            if world.material(x, y) != Material::Empty {
                count += 1;
            }
        }
    }
    count
}

fn ground(world: &mut World) {
    let width = world.width();
    let height = world.height();
    fill(
        world,
        IRect::new(0, height - 6, width - 1, height - 1),
        Material::Rock,
    );
}

fn scattered_material(x: i32, y: i32, seed: u32) -> Material {
    match hash32((x >> 4) as u32, (y >> 4) as u32, seed ^ 0x5bd1) % 4 {
        0 => Material::Dirt,
        1 => Material::Empty,
        2 if hash32(x as u32, y as u32, seed).is_multiple_of(97) => Material::Empty,
        2 => Material::Sand,
        _ => match hash32(x as u32, y as u32, seed) % 10 {
            0..=3 => Material::Empty,
            4 => Material::Water,
            5 => Material::Sand,
            6 | 7 => Material::Dirt,
            8 => Material::Wood,
            _ if hash32(y as u32, x as u32, seed).is_multiple_of(40) => Material::Bedrock,
            _ => Material::Rock,
        },
    }
}

fn scattered(width: i32, height: i32, seed: u32) -> World {
    let mut world = World::new(width, height, 13);
    for y in 0..height {
        for x in 0..width {
            world.place(x, y, scattered_material(x, y, seed));
        }
    }
    world
}

fn solid(world: &World, x: i32, y: i32) -> bool {
    matches!(
        world.material(x, y).kind(),
        MaterialKind::Static | MaterialKind::Powder
    )
}

fn expected_class(world: &World, rect: IRect) -> NodeClass {
    let cells =
        (rect.min_y..=rect.max_y).flat_map(|y| (rect.min_x..=rect.max_x).map(move |x| (x, y)));
    let count = cells.filter(|&(x, y)| solid(world, x, y)).count();
    if count == 0 {
        NodeClass::Empty
    } else if count as i64 == rect.area() {
        NodeClass::Full
    } else {
        NodeClass::Mixed
    }
}

fn flood_fill(world: &World, region: IRect) -> Vec<Cluster> {
    let region = region.intersect(&world.bounds());
    let mut visited = vec![false; (world.width() * world.height()) as usize];
    let mut clusters = Vec::new();
    for start_y in region.min_y..=region.max_y {
        for start_x in region.min_x..=region.max_x {
            let start = (start_y * world.width() + start_x) as usize;
            if visited[start] || !solid(world, start_x, start_y) {
                continue;
            }
            visited[start] = true;
            let mut cluster = Cluster {
                cells: 0,
                bounds: IRect::EMPTY,
                anchored: false,
            };
            let mut pending = vec![(start_x, start_y)];
            while let Some((x, y)) = pending.pop() {
                let mat = world.material(x, y);
                let on_edge = x == region.min_x
                    || x == region.max_x
                    || y == region.min_y
                    || y == region.max_y;
                cluster.cells += 1;
                cluster.bounds.include(x, y);
                cluster.anchored |= on_edge || mat.props().hardness == 255;
                for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                    if !region.contains(nx, ny) {
                        continue;
                    }
                    let index = (ny * world.width() + nx) as usize;
                    if !visited[index] && solid(world, nx, ny) {
                        visited[index] = true;
                        pending.push((nx, ny));
                    }
                }
            }
            clusters.push(cluster);
        }
    }
    clusters
}

fn ordered(mut clusters: Vec<Cluster>) -> Vec<Cluster> {
    clusters.sort_by_key(|cluster| {
        (
            cluster.bounds.min_y,
            cluster.bounds.min_x,
            cluster.bounds.max_y,
            cluster.bounds.max_x,
            cluster.cells,
            cluster.anchored,
        )
    });
    clusters
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn clusters_match_a_flood_fill_on_random_worlds(
        width in 1i32..=70,
        height in 1i32..=50,
        seed in any::<u32>(),
        left in -12i32..60,
        top in -12i32..40,
        region_width in 1i32..90,
        region_height in 1i32..70,
    ) {
        let world = scattered(width, height, seed);
        let region = IRect::from_pos_size(left, top, region_width, region_height);
        prop_assert_eq!(
            ordered(world.clusters(region)),
            ordered(flood_fill(&world, region))
        );
        for (rect, class) in Quadtree::build(&world, region).leaf_classes() {
            prop_assert_eq!(class, expected_class(&world, rect), "{:?}", rect);
        }
    }
}

#[test]
fn quadtree_classifies_empty_full_and_mixed_leaves() {
    let mut world = World::new(32, 16, 1);
    fill(&mut world, IRect::new(0, 0, 7, 7), Material::Dirt);
    world.place(9, 1, Material::Sand);
    world.place(10, 1, Material::Wood);
    fill(&mut world, IRect::new(24, 8, 31, 15), Material::Water);
    let tree = world.quadtree(world.bounds());
    let leaves = tree.leaf_classes();
    assert_eq!(leaves.len(), 8);
    let class_at = |x: i32, y: i32| {
        leaves
            .iter()
            .find(|(rect, _)| rect.contains(x, y))
            .map(|&(_, class)| class)
            .unwrap()
    };
    assert_eq!(class_at(3, 3), NodeClass::Full);
    assert_eq!(class_at(9, 3), NodeClass::Mixed);
    assert_eq!(class_at(20, 3), NodeClass::Empty);
    assert_eq!(class_at(28, 12), NodeClass::Empty);
    assert_eq!(tree.root_class(), NodeClass::Mixed);
    let empty = World::new(40, 24, 2);
    assert_eq!(
        empty.quadtree(empty.bounds()).root_class(),
        NodeClass::Empty
    );
    let mut full = World::new(16, 16, 3);
    let bounds = full.bounds();
    fill(&mut full, bounds, Material::Rock);
    assert_eq!(full.quadtree(bounds).root_class(), NodeClass::Full);
}

#[test]
fn components_touching_the_region_edge_are_anchored() {
    let mut world = World::new(48, 32, 4);
    fill(&mut world, IRect::new(0, 20, 47, 31), Material::Dirt);
    fill(&mut world, IRect::new(10, 4, 14, 8), Material::Dirt);
    fill(&mut world, IRect::new(30, 10, 32, 12), Material::Dirt);
    world.place(31, 13, Material::Dirt);
    let clusters = world.clusters(world.bounds());
    assert_eq!(clusters.len(), 3);
    let anchored: Vec<_> = clusters.iter().filter(|cluster| cluster.anchored).collect();
    assert_eq!(anchored.len(), 1);
    assert_eq!(anchored[0].cells, 48 * 12);
    let floating: Vec<_> = clusters
        .iter()
        .filter(|cluster| !cluster.anchored)
        .collect();
    assert_eq!(floating.len(), 2);
    assert!(floating.iter().any(|cluster| cluster.cells == 25));
    assert!(floating.iter().any(|cluster| cluster.cells == 10));
    let window = world.clusters(IRect::new(12, 2, 20, 10));
    assert!(window.iter().all(|cluster| cluster.anchored));
}

#[test]
fn clusters_connect_across_leaf_borders() {
    let mut world = World::new(64, 64, 5);
    fill(&mut world, IRect::new(4, 20, 40, 22), Material::Dirt);
    fill(&mut world, IRect::new(20, 10, 22, 30), Material::Dirt);
    let clusters = world.clusters(world.bounds());
    assert_eq!(clusters.len(), 1);
    assert_eq!(clusters[0].cells, 37 * 3 + 3 * 21 - 9);
}

#[test]
fn tiny_floating_clusters_are_destroyed_after_an_explosion() {
    let mut world = World::new(96, 64, 6);
    ground(&mut world);
    let specks = [
        IRect::new(40, 20, 40, 20),
        IRect::new(50, 14, 52, 15),
        IRect::new(30, 24, 33, 26),
    ];
    for rect in specks {
        fill(&mut world, rect, Material::Dirt);
    }
    assert!(
        specks
            .iter()
            .all(|rect| solid_count(&world, *rect) <= CLUSTER_DESTROY)
    );
    world.explode(45, 40, 5);
    for rect in specks {
        assert_eq!(solid_count(&world, rect), 0, "{rect:?}");
    }
    assert!(world.particle_count() >= 1);
}

#[test]
fn medium_floating_clusters_fall_as_grains() {
    let mut world = World::new(96, 64, 7);
    ground(&mut world);
    let slab = IRect::new(40, 20, 49, 29);
    fill(&mut world, slab, Material::Dirt);
    let cells = solid_count(&world, slab);
    assert!(cells > CLUSTER_DESTROY && cells <= CLUSTER_FALL);
    world.explode(45, 44, 5);
    assert_eq!(world.count(Material::Sand), 0);
    assert_eq!(world.count(Material::Dirt), cells);
    assert!(world.get(44, 20).flags & Cell::FLAG_FALLING != 0);
    for _ in 0..400 {
        world.step();
    }
    assert_eq!(world.count(Material::Dirt), cells);
    assert_eq!(world.count(Material::Sand), 0);
    assert_eq!(solid_count(&world, slab), 0);
    assert!(world.is_settled());
    for (x, y) in cells_of(&world, Material::Dirt) {
        if y < world.height() - 6 {
            assert!(loose(&world, x, y), "({x}, {y})");
        }
    }
    assert!(
        world
            .clusters(world.bounds())
            .iter()
            .all(|cluster| cluster.anchored)
    );
}

#[test]
fn large_overhangs_stay() {
    let mut world = World::new(160, 96, 8);
    ground(&mut world);
    let slab = IRect::new(50, 20, 79, 29);
    fill(&mut world, slab, Material::Dirt);
    let cells = solid_count(&world, slab);
    assert!(cells > CLUSTER_FALL);
    world.explode(65, 60, 5);
    assert_eq!(solid_count(&world, slab), cells);
    assert_eq!(world.count(Material::Sand), 0);
}

#[test]
fn unbreakable_cells_anchor_their_cluster_but_bodies_do_not() {
    let mut world = World::new(96, 64, 9);
    ground(&mut world);
    fill(&mut world, IRect::new(40, 20, 44, 22), Material::Dirt);
    world.place(42, 23, Material::Bedrock);
    fill(&mut world, IRect::new(60, 20, 62, 22), Material::Dirt);
    world.place(61, 23, Material::Body);
    world.explode(50, 44, 5);
    assert_eq!(solid_count(&world, IRect::new(40, 20, 44, 23)), 16);
    assert_eq!(solid_count(&world, IRect::new(60, 20, 62, 23)), 1);
    assert_eq!(world.material(61, 23), Material::Body);
}

#[test]
fn grounded_terrain_is_not_touched_by_the_analysis() {
    let mut world = World::new(96, 64, 10);
    ground(&mut world);
    fill(&mut world, IRect::new(30, 40, 60, 57), Material::Dirt);
    let before = world.count(Material::Dirt);
    world.explode(45, 20, 4);
    assert_eq!(world.count(Material::Dirt), before);
}

#[test]
fn cluster_analysis_is_deterministic() {
    let mut first = World::new(120, 80, 11);
    ground(&mut first);
    for index in 0..40 {
        let x = 4 + (index * 37) % 110;
        let y = 6 + (index * 53) % 60;
        fill(
            &mut first,
            IRect::new(x, y, x + index % 5, y + index % 3),
            Material::Dirt,
        );
    }
    let mut second = first.clone();
    assert_eq!(
        first.clusters(first.bounds()),
        second.clusters(second.bounds())
    );
    first.explode(60, 40, 12);
    second.explode(60, 40, 12);
    assert_eq!(first.checksum(), second.checksum());
    for _ in 0..200 {
        first.step();
        second.step();
    }
    assert_eq!(first.checksum(), second.checksum());
}

#[test]
fn pruning_removes_every_small_floating_cluster() {
    let mut world = World::new(96, 64, 12);
    ground(&mut world);
    fill(&mut world, IRect::new(20, 10, 29, 19), Material::Dirt);
    world.place(60, 30, Material::Sand);
    let removed = world.prune_floating_clusters();
    assert_eq!(removed, 101);
    assert!(
        world
            .clusters(world.bounds())
            .iter()
            .all(|cluster| cluster.anchored)
    );
}

fn settle(world: &mut World) {
    for _ in 0..600 {
        world.step();
    }
    assert!(world.is_settled());
}

fn loose(world: &World, x: i32, y: i32) -> bool {
    world.get(x, y).flags & Cell::FLAG_FALLING != 0
}

fn cells_of(world: &World, mat: Material) -> Vec<(i32, i32)> {
    (0..world.height())
        .flat_map(|y| (0..world.width()).map(move |x| (x, y)))
        .filter(|&(x, y)| world.material(x, y) == mat)
        .collect()
}

fn drop_debris(world: &mut World, x: i32, y: i32) {
    world.place(x, y, Material::Dirt);
    world.crumble(x, y - 5, x, y);
}

#[test]
fn debris_on_a_body_falls_when_the_body_leaves() {
    let mut world = World::new(48, 48, 14);
    ground(&mut world);
    world.stamp_body(IRect::new(20, 33, 24, 41));
    drop_debris(&mut world, 22, 24);
    for _ in 0..200 {
        world.step();
    }
    assert_eq!(cells_of(&world, Material::Dirt), [(22, 32)]);
    world.clear_bodies();
    world.stamp_body(IRect::new(30, 33, 34, 41));
    settle(&mut world);
    assert_eq!(cells_of(&world, Material::Dirt), [(22, 41)]);
}

#[test]
fn debris_on_flowing_sand_never_floats() {
    let mut world = World::new(48, 48, 15);
    ground(&mut world);
    let sand = IRect::new(16, 36, 28, 41);
    fill(&mut world, IRect::new(15, 36, 15, 41), Material::Rock);
    fill(&mut world, IRect::new(29, 36, 29, 41), Material::Rock);
    fill(&mut world, sand, Material::Sand);
    drop_debris(&mut world, 22, 24);
    settle(&mut world);
    assert_eq!(cells_of(&world, Material::Dirt), [(22, 35)]);
    fill(&mut world, sand, Material::Empty);
    settle(&mut world);
    assert_eq!(cells_of(&world, Material::Dirt), [(22, 41)]);
}

#[test]
fn a_body_never_anchors_a_cluster() {
    let mut world = World::new(96, 64, 16);
    ground(&mut world);
    world.stamp_body(IRect::new(40, 49, 44, 57));
    fill(&mut world, IRect::new(41, 46, 43, 48), Material::Dirt);
    let clusters = world.clusters(world.bounds());
    assert!(
        clusters
            .iter()
            .any(|cluster| !cluster.anchored && cluster.cells == 9)
    );
    assert_eq!(clusters.len(), 2);
    world.explode(60, 50, 3);
    assert!(cells_of(&world, Material::Dirt).is_empty());
    assert_eq!(world.count(Material::Body), 45);
}

#[test]
fn specks_held_by_sand_are_loosened() {
    let mut world = World::new(64, 32, 17);
    fill(&mut world, IRect::new(0, 12, 63, 31), Material::Sand);
    let specks: [&[(i32, i32)]; 3] = [
        &[(5, 20)],
        &[(12, 20), (13, 20)],
        &[(20, 20), (20, 21), (19, 21)],
    ];
    let four = [(28, 20), (29, 20), (30, 20), (31, 20)];
    let sealed = [(40, 20), (41, 20)];
    for &(x, y) in specks.iter().copied().flatten().chain(&four) {
        world.place(x, y, Material::Rock);
    }
    world.place(sealed[0].0, sealed[0].1, Material::Rock);
    world.place(sealed[1].0, sealed[1].1, Material::Bedrock);
    world.loosen_specks(world.bounds());
    for &(x, y) in specks.iter().copied().flatten() {
        assert!(loose(&world, x, y), "({x}, {y})");
    }
    for &(x, y) in four.iter().chain(&sealed) {
        assert!(!loose(&world, x, y), "({x}, {y})");
    }
}

#[test]
fn loose_ice_still_thaws() {
    let mut world = World::new(32, 32, 18);
    ground(&mut world);
    let flags = Cell::FLAG_FALLING;
    let ice = Cell::spawn(Material::Ice, 10, 25, 18);
    world.set(10, 25, Cell { flags, ..ice });
    for _ in 0..200 {
        if world.material(10, 25) != Material::Ice {
            break;
        }
        world.place(11, 25, Material::Fire);
        world.step();
    }
    assert_ne!(world.material(10, 25), Material::Ice);
}

#[test]
fn loose_cells_let_the_world_settle() {
    let mut world = World::new(32, 32, 19);
    ground(&mut world);
    for (x, mat) in [(8, Material::Rock), (16, Material::Ice)] {
        let flags = Cell::FLAG_FALLING;
        let cell = Cell::spawn(mat, x, 10, 19);
        world.set(x, 10, Cell { flags, ..cell });
    }
    settle(&mut world);
    assert!(loose(&world, 8, 25) && loose(&world, 16, 25));
}

#[test]
fn a_burnt_support_drops_the_speck_it_held() {
    let mut world = World::new(32, 32, 20);
    ground(&mut world);
    fill(&mut world, IRect::new(10, 22, 10, 25), Material::Wood);
    world.place(10, 21, Material::Rock);
    for _ in 0..600 {
        for y in 22..=25 {
            if world.material(10, y) == Material::Wood {
                world.place(11, y, Material::Fire);
            }
        }
        world.step();
    }
    assert_eq!(world.count(Material::Wood), 0);
    assert_eq!(world.material(10, 21), Material::Empty);
}
