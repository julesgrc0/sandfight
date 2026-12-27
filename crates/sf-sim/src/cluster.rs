use crate::material::UNBREAKABLE;
use crate::{Cell, Material, MaterialKind, World};
use sf_core::IRect;

pub const LEAF_SIZE: i32 = 8;
pub const CLUSTER_REACH: i32 = 24;
pub const CLUSTER_DESTROY: usize = 12;
pub const CLUSTER_FALL: usize = 160;
pub const SPECK_SIZE: usize = 3;

const LEAF_BITS: usize = 64;
const LEAF_ROW: u32 = 8;
const NO_PIECE: u8 = u8::MAX;
const NONE: u32 = u32::MAX;
const NOT_FIRST_COLUMN: u64 = 0xfefe_fefe_fefe_fefe;
const NOT_LAST_COLUMN: u64 = 0x7f7f_7f7f_7f7f_7f7f;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum NodeClass {
    Empty,
    Full,
    Mixed,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Cluster {
    pub cells: usize,
    pub bounds: IRect,
    pub anchored: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Fate {
    Destroy,
    Fall,
}

#[derive(Copy, Clone)]
struct Node {
    class: NodeClass,
    children: [u32; 4],
}

#[derive(Copy, Clone)]
struct Leaf {
    rect: IRect,
    class: NodeClass,
    solid: u64,
    piece_base: u32,
    local_base: u32,
}

#[derive(Copy, Clone)]
struct Piece {
    cells: u32,
    anchored: bool,
    bounds: IRect,
}

pub struct Quadtree {
    region: IRect,
    columns: i32,
    rows: i32,
    nodes: Vec<Node>,
    leaves: Vec<Leaf>,
    leaf_grid: Vec<u32>,
    local: Vec<u8>,
    pieces: Vec<Piece>,
}

struct Components {
    clusters: Vec<Cluster>,
    cluster_of_piece: Vec<u32>,
}

fn spread(mask: u64) -> u64 {
    ((mask << 1) & NOT_FIRST_COLUMN) | ((mask >> 1) & NOT_LAST_COLUMN) | (mask << 8) | (mask >> 8)
}

fn halves(start: i32, end: i32) -> ([(i32, i32); 2], usize) {
    if end - start > 1 {
        let middle = start + (end - start + 1) / 2;
        ([(start, middle), (middle, end)], 2)
    } else {
        ([(start, end), (start, start)], 1)
    }
}

fn find(parent: &mut [u32], mut piece: u32) -> u32 {
    while parent[piece as usize] != piece {
        let grandparent = parent[parent[piece as usize] as usize];
        parent[piece as usize] = grandparent;
        piece = grandparent;
    }
    piece
}

fn join(parent: &mut [u32], a: u32, b: u32) {
    let root_a = find(parent, a);
    let root_b = find(parent, b);
    if root_a != root_b {
        parent[root_a.max(root_b) as usize] = root_a.min(root_b);
    }
}

impl Quadtree {
    pub fn build(world: &World, region: IRect) -> Quadtree {
        let region = region.intersect(&world.bounds());
        let columns = (region.width() + LEAF_SIZE - 1) / LEAF_SIZE;
        let rows = (region.height() + LEAF_SIZE - 1) / LEAF_SIZE;
        let mut tree = Quadtree {
            region,
            columns,
            rows,
            nodes: Vec::with_capacity(columns as usize * rows as usize * 2),
            leaves: Vec::with_capacity(columns as usize * rows as usize),
            leaf_grid: vec![NONE; columns as usize * rows as usize],
            local: Vec::new(),
            pieces: Vec::new(),
        };
        if columns > 0 && rows > 0 {
            tree.split(world, (0, columns), (0, rows));
        }
        tree
    }

    pub fn region(&self) -> IRect {
        self.region
    }

    pub fn root_class(&self) -> NodeClass {
        self.nodes
            .first()
            .map_or(NodeClass::Empty, |node| node.class)
    }

    pub fn leaf_classes(&self) -> Vec<(IRect, NodeClass)> {
        self.leaves
            .iter()
            .map(|leaf| (leaf.rect, leaf.class))
            .collect()
    }

    fn split(&mut self, world: &World, xs: (i32, i32), ys: (i32, i32)) -> u32 {
        let index = self.nodes.len() as u32;
        self.nodes.push(Node {
            class: NodeClass::Empty,
            children: [NONE; 4],
        });
        if xs.1 - xs.0 == 1 && ys.1 - ys.0 == 1 {
            let leaf = self.scan_leaf(world, xs.0, ys.0);
            self.nodes[index as usize].class = self.leaves[leaf as usize].class;
            return index;
        }
        let (columns, column_count) = halves(xs.0, xs.1);
        let (rows, row_count) = halves(ys.0, ys.1);
        let mut children = [NONE; 4];
        let mut count = 0;
        for &row in &rows[..row_count] {
            for &column in &columns[..column_count] {
                children[count] = self.split(world, column, row);
                count += 1;
            }
        }
        let classes = merged_class(&children[..count], &self.nodes);
        let node = &mut self.nodes[index as usize];
        node.children = children;
        node.class = classes;
        index
    }

    fn scan_leaf(&mut self, world: &World, column: i32, row: i32) -> u32 {
        let region = self.region;
        let rect = IRect::new(
            region.min_x + column * LEAF_SIZE,
            region.min_y + row * LEAF_SIZE,
            (region.min_x + (column + 1) * LEAF_SIZE - 1).min(region.max_x),
            (region.min_y + (row + 1) * LEAF_SIZE - 1).min(region.max_y),
        );
        let mut solid = 0u64;
        let mut fixed = 0u64;
        let width = rect.width() as usize;
        for (line, y) in (rect.min_y..=rect.max_y).enumerate() {
            let start = world.index(rect.min_x, y);
            let mut row_solid = 0u64;
            let mut row_fixed = 0u64;
            for (offset, cell) in world.cells[start..start + width].iter().enumerate() {
                row_solid |= u64::from(cell.mat.solid_bit()) << offset;
                row_fixed |= u64::from(cell.mat.fixed_bit()) << offset;
            }
            if y == region.min_y || y == region.max_y {
                row_fixed = u64::MAX;
            }
            solid |= row_solid << (line * LEAF_ROW as usize);
            fixed |= (row_fixed & 0xff) << (line * LEAF_ROW as usize);
        }
        if rect.min_x == region.min_x {
            fixed |= !NOT_FIRST_COLUMN;
        }
        if rect.max_x == region.max_x {
            fixed |= !NOT_FIRST_COLUMN << (width - 1);
        }
        fixed &= solid;
        let cell_count = (rect.width() * rect.height()) as u32;
        let class = if solid == 0 {
            NodeClass::Empty
        } else if solid.count_ones() == cell_count {
            NodeClass::Full
        } else {
            NodeClass::Mixed
        };
        let leaf_index = self.leaves.len() as u32;
        let piece_base = self.pieces.len() as u32;
        let local_base = self.local.len() as u32;
        if class == NodeClass::Mixed {
            self.local.resize(self.local.len() + LEAF_BITS, NO_PIECE);
        }
        self.label_leaf(rect, class, solid, fixed, local_base);
        self.leaves.push(Leaf {
            rect,
            class,
            solid,
            piece_base,
            local_base,
        });
        self.leaf_grid[(row * self.columns + column) as usize] = leaf_index;
        leaf_index
    }

    fn label_leaf(&mut self, rect: IRect, class: NodeClass, solid: u64, fixed: u64, base: u32) {
        match class {
            NodeClass::Empty => return,
            NodeClass::Full => {
                self.pieces.push(Piece {
                    cells: solid.count_ones(),
                    anchored: fixed != 0,
                    bounds: rect,
                });
                return;
            }
            NodeClass::Mixed => {}
        }
        let mut remaining = solid;
        let mut local_id = 0u8;
        while remaining != 0 {
            let mut piece = remaining.isolate_lowest_one();
            loop {
                let grown = piece | (spread(piece) & remaining);
                if grown == piece {
                    break;
                }
                piece = grown;
            }
            remaining &= !piece;
            let mut bounds = IRect::EMPTY;
            let mut bits = piece;
            while bits != 0 {
                let bit = bits.trailing_zeros();
                bits &= bits - 1;
                bounds.include(
                    rect.min_x + (bit % LEAF_ROW) as i32,
                    rect.min_y + (bit / LEAF_ROW) as i32,
                );
                self.local[base as usize + bit as usize] = local_id;
            }
            self.pieces.push(Piece {
                cells: piece.count_ones(),
                anchored: piece & fixed != 0,
                bounds,
            });
            local_id += 1;
        }
    }

    fn piece_at(&self, leaf: &Leaf, bit: u32) -> u32 {
        if leaf.class == NodeClass::Full {
            leaf.piece_base
        } else {
            leaf.piece_base + u32::from(self.local[leaf.local_base as usize + bit as usize])
        }
    }

    fn solid_at(leaf: &Leaf, bit: u32) -> bool {
        leaf.solid >> bit & 1 == 1
    }

    fn join_leaves(&self, parent: &mut [u32], a: &Leaf, b: &Leaf, across_columns: bool) {
        if a.class == NodeClass::Full && b.class == NodeClass::Full {
            join(parent, a.piece_base, b.piece_base);
            return;
        }
        let span = if across_columns {
            a.rect.height()
        } else {
            a.rect.width()
        } as u32;
        for offset in 0..span {
            let (bit_a, bit_b) = if across_columns {
                (offset * LEAF_ROW + LEAF_ROW - 1, offset * LEAF_ROW)
            } else {
                ((LEAF_ROW - 1) * LEAF_ROW + offset, offset)
            };
            if Self::solid_at(a, bit_a) && Self::solid_at(b, bit_b) {
                join(parent, self.piece_at(a, bit_a), self.piece_at(b, bit_b));
            }
        }
    }

    fn components(&self) -> Components {
        let mut parent: Vec<u32> = (0..self.pieces.len() as u32).collect();
        for row in 0..self.rows {
            for column in 0..self.columns {
                let a =
                    self.leaves[self.leaf_grid[(row * self.columns + column) as usize] as usize];
                if a.class == NodeClass::Empty {
                    continue;
                }
                if column + 1 < self.columns {
                    let b = self.leaves
                        [self.leaf_grid[(row * self.columns + column + 1) as usize] as usize];
                    if b.class != NodeClass::Empty {
                        self.join_leaves(&mut parent, &a, &b, true);
                    }
                }
                if row + 1 < self.rows {
                    let b = self.leaves
                        [self.leaf_grid[((row + 1) * self.columns + column) as usize] as usize];
                    if b.class != NodeClass::Empty {
                        self.join_leaves(&mut parent, &a, &b, false);
                    }
                }
            }
        }
        let mut clusters: Vec<Cluster> = Vec::new();
        let mut cluster_of_root = vec![NONE; self.pieces.len()];
        let mut cluster_of_piece = vec![NONE; self.pieces.len()];
        for (index, piece) in self.pieces.iter().enumerate() {
            let root = find(&mut parent, index as u32) as usize;
            if cluster_of_root[root] == NONE {
                cluster_of_root[root] = clusters.len() as u32;
                clusters.push(Cluster {
                    cells: 0,
                    bounds: IRect::EMPTY,
                    anchored: false,
                });
            }
            let id = cluster_of_root[root];
            let cluster = &mut clusters[id as usize];
            cluster.cells += piece.cells as usize;
            cluster.anchored |= piece.anchored;
            cluster.bounds = cluster.bounds.union(&piece.bounds);
            cluster_of_piece[index] = id;
        }
        Components {
            clusters,
            cluster_of_piece,
        }
    }

    pub fn clusters(&self) -> Vec<Cluster> {
        self.components().clusters
    }

    pub(crate) fn floating_cells(
        &self,
        world: &World,
        destroy_limit: usize,
        fall_limit: usize,
        include_powder: bool,
    ) -> Vec<(i32, i32, Fate)> {
        let components = self.components();
        let mut plan = Vec::new();
        for leaf in &self.leaves {
            if leaf.class == NodeClass::Full {
                let piece = leaf.piece_base as usize;
                let cluster = components.clusters[components.cluster_of_piece[piece] as usize];
                if cluster.anchored || cluster.cells > fall_limit {
                    continue;
                }
            }
            let mut bits = leaf.solid;
            while bits != 0 {
                let bit = bits.trailing_zeros();
                bits &= bits - 1;
                let piece = self.piece_at(leaf, bit) as usize;
                let cluster = components.clusters[components.cluster_of_piece[piece] as usize];
                if cluster.anchored || cluster.cells > fall_limit {
                    continue;
                }
                let x = leaf.rect.min_x + (bit % LEAF_ROW) as i32;
                let y = leaf.rect.min_y + (bit / LEAF_ROW) as i32;
                if !include_powder && world.material(x, y).kind() == MaterialKind::Powder {
                    continue;
                }
                let fate = if cluster.cells <= destroy_limit {
                    Fate::Destroy
                } else {
                    Fate::Fall
                };
                plan.push((x, y, fate));
            }
        }
        plan
    }
}

fn merged_class(children: &[u32], nodes: &[Node]) -> NodeClass {
    let all = |wanted: NodeClass| {
        children
            .iter()
            .all(|&child| nodes[child as usize].class == wanted)
    };
    if all(NodeClass::Empty) {
        NodeClass::Empty
    } else if all(NodeClass::Full) {
        NodeClass::Full
    } else {
        NodeClass::Mixed
    }
}

impl World {
    pub fn quadtree(&self, region: IRect) -> Quadtree {
        Quadtree::build(self, region)
    }

    pub fn clusters(&self, region: IRect) -> Vec<Cluster> {
        self.quadtree(region).clusters()
    }

    pub fn prune_floating_clusters(&mut self) -> u32 {
        let bounds = self.bounds();
        let plan =
            Quadtree::build(self, bounds).floating_cells(self, CLUSTER_FALL, CLUSTER_FALL, true);
        for &(x, y, _) in &plan {
            self.place(x, y, Material::Empty);
        }
        plan.len() as u32
    }

    pub fn loosen_specks(&mut self, region: IRect) {
        let region = region.intersect(&self.bounds());
        for y in region.min_y..=region.max_y {
            for x in region.min_x..=region.max_x {
                if self.holds_fast(x, y) && !self.holds_fast(x - 1, y) && !self.holds_fast(x, y - 1)
                {
                    self.loosen_speck(x, y);
                }
            }
        }
    }

    fn holds_fast(&self, x: i32, y: i32) -> bool {
        if !self.in_bounds(x, y) {
            return false;
        }
        let cell = self.cells[self.index(x, y)];
        cell.mat.kind() == MaterialKind::Static
            && cell.mat != Material::Body
            && cell.flags & Cell::FLAG_FALLING == 0
    }

    fn loosen_speck(&mut self, x: i32, y: i32) {
        let mut speck = [(x, y); SPECK_SIZE];
        let mut count = 1;
        let mut next = 0;
        while next < count {
            let (cx, cy) = speck[next];
            next += 1;
            if self.material(cx, cy).props().hardness == UNBREAKABLE {
                return;
            }
            for (nx, ny) in [(cx - 1, cy), (cx + 1, cy), (cx, cy - 1), (cx, cy + 1)] {
                if !self.holds_fast(nx, ny) || speck[..count].contains(&(nx, ny)) {
                    continue;
                }
                if count == SPECK_SIZE {
                    return;
                }
                speck[count] = (nx, ny);
                count += 1;
            }
        }
        for &(cx, cy) in &speck[..count] {
            let cell = self.get(cx, cy);
            let flags = cell.flags | Cell::FLAG_FALLING;
            self.replace(cx, cy, Cell { flags, ..cell });
        }
    }
}
