use sf_core::IRect;
use sf_sim::{CLUSTER_DESTROY, CLUSTER_FALL, Cell, Material, NodeClass, World};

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
    for y in 0..world.height() {
        for x in 0..world.width() {
            assert_eq!(world.get(x, y).flags & Cell::FLAG_FALLING, 0, "({x}, {y})");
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
fn unbreakable_cells_anchor_their_cluster() {
    let mut world = World::new(96, 64, 9);
    ground(&mut world);
    fill(&mut world, IRect::new(40, 20, 44, 22), Material::Dirt);
    world.place(42, 23, Material::Bedrock);
    fill(&mut world, IRect::new(60, 20, 62, 22), Material::Dirt);
    world.place(61, 23, Material::Body);
    world.explode(50, 44, 5);
    assert_eq!(solid_count(&world, IRect::new(40, 20, 44, 23)), 16);
    assert_eq!(solid_count(&world, IRect::new(60, 20, 62, 23)), 10);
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
