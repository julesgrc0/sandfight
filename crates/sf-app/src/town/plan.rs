use crate::calendar::{Holiday, Theme};
use sf_core::{IVec2, Rng};
use sf_game::Season;
use sf_sim::{Material, World};

pub const TOWN_WIDTH: i32 = 320;
pub const TOWN_HEIGHT: i32 = 180;
pub const GROUND_Y: i32 = 140;
pub const BEDROCK_Y: i32 = 179;
pub const ROOF_LIMIT_Y: i32 = 96;
pub const BUILDING_MIN_X: i32 = 16;
pub const BUILDING_MAX_X: i32 = 304;
pub const BUILDING_GAP: i32 = 8;
pub const POND_WIDTH: i32 = 20;
pub const POND_DEPTH: i32 = 4;
pub const DOOR_WIDTH: i32 = 3;
pub const DOOR_HEIGHT: i32 = 6;
const PLAN_SALT: u64 = 0x70_77_6E_00;
const WINDOW_MARGIN: i32 = 3;
const WINDOW_STEP: i32 = 7;
const WINDOW_SIZE: i32 = 3;
pub const FIR_HEIGHT: i32 = 16;
pub const FIR_TRUNK: i32 = 5;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Building {
    pub x: i32,
    pub width: i32,
    pub top: i32,
    pub flat_roof: bool,
    pub tower: bool,
    pub roof_line: Vec<i32>,
}

impl Building {
    pub fn right(&self) -> i32 {
        self.x + self.width - 1
    }

    pub fn roof_y(&self, x: i32) -> Option<i32> {
        let index = x - self.x;
        usize::try_from(index)
            .ok()
            .and_then(|index| self.roof_line.get(index))
            .copied()
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TreeKind {
    Round,
    Bare,
    Fir,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Tree {
    pub x: i32,
    pub trunk_height: i32,
    pub radius: i32,
    pub kind: TreeKind,
}

impl Tree {
    pub fn crown_center(&self) -> IVec2 {
        IVec2 {
            x: self.x,
            y: GROUND_Y - self.trunk_height,
        }
    }
}

#[derive(Clone, Debug)]
pub struct TownPlan {
    pub theme: Theme,
    pub cells: Vec<Material>,
    pub buildings: Vec<Building>,
    pub trees: Vec<Tree>,
    pub doors: Vec<IVec2>,
    pub pond: Option<(i32, i32)>,
}

pub fn is_wintry(theme: Theme) -> bool {
    matches!(
        theme,
        Theme::Season(Season::Hiver) | Theme::Holiday(Holiday::Noel | Holiday::NouvelAn)
    )
}

struct Canvas {
    cells: Vec<Material>,
}

impl Canvas {
    fn new() -> Canvas {
        Canvas {
            cells: vec![Material::Empty; (TOWN_WIDTH * TOWN_HEIGHT) as usize],
        }
    }

    fn get(&self, x: i32, y: i32) -> Material {
        if x < 0 || y < 0 || x >= TOWN_WIDTH || y >= TOWN_HEIGHT {
            return Material::Empty;
        }
        self.cells[(y * TOWN_WIDTH + x) as usize]
    }

    fn set(&mut self, x: i32, y: i32, material: Material) {
        if x >= 0 && y >= 0 && x < TOWN_WIDTH && y < TOWN_HEIGHT {
            self.cells[(y * TOWN_WIDTH + x) as usize] = material;
        }
    }

    fn set_if_empty(&mut self, x: i32, y: i32, material: Material) {
        if self.get(x, y) == Material::Empty {
            self.set(x, y, material);
        }
    }

    fn fill(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, material: Material) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.set(x, y, material);
            }
        }
    }
}

struct Layout {
    buildings: Vec<(i32, i32)>,
    pond: Option<(i32, i32)>,
    gaps: Vec<(i32, i32)>,
    pond_gap: Option<usize>,
}

fn layout(rng: &mut Rng, count: usize, with_pond: bool) -> Layout {
    let span = BUILDING_MAX_X - BUILDING_MIN_X;
    let mut widths: Vec<i32> = (0..count).map(|_| rng.range_i32(24, 44)).collect();
    let pond_extra = if with_pond { POND_WIDTH } else { 0 };
    let gaps_total = BUILDING_GAP * (count as i32 - 1);
    while widths.iter().sum::<i32>() + gaps_total + pond_extra > span {
        let widest = (0..count).max_by_key(|&index| widths[index]).unwrap_or(0);
        widths[widest] -= 2;
    }
    let pond_gap = with_pond.then(|| rng.range_i32(1, count as i32 - 2) as usize);
    let mut slack = span - widths.iter().sum::<i32>() - gaps_total - pond_extra;
    let mut gap_widths = Vec::new();
    for index in 0..count - 1 {
        let bonus = rng.range_i32(0, (slack / count as i32).min(12));
        slack -= bonus;
        let pond = if pond_gap == Some(index) {
            POND_WIDTH
        } else {
            0
        };
        gap_widths.push(BUILDING_GAP + bonus + pond);
    }
    let mut cursor = BUILDING_MIN_X + rng.range_i32(0, slack.min(24));
    let mut buildings = Vec::new();
    let mut gaps = Vec::new();
    let mut pond = None;
    for index in 0..count {
        buildings.push((cursor, widths[index]));
        cursor += widths[index];
        if index + 1 < count {
            gaps.push((cursor, gap_widths[index]));
            if pond_gap == Some(index) {
                pond = Some((cursor + (gap_widths[index] - POND_WIDTH) / 2, POND_WIDTH));
            }
            cursor += gap_widths[index];
        }
    }
    Layout {
        buildings,
        pond,
        gaps,
        pond_gap,
    }
}

fn paint_ground(canvas: &mut Canvas) {
    canvas.fill(0, GROUND_Y, TOWN_WIDTH - 1, GROUND_Y, Material::Grass);
    canvas.fill(
        0,
        GROUND_Y + 1,
        TOWN_WIDTH - 1,
        BEDROCK_Y - 1,
        Material::Dirt,
    );
    canvas.fill(0, BEDROCK_Y, TOWN_WIDTH - 1, BEDROCK_Y, Material::Bedrock);
}

fn paint_pond(canvas: &mut Canvas, pond: (i32, i32), wintry: bool) {
    let liquid = if wintry {
        Material::Ice
    } else {
        Material::Water
    };
    canvas.fill(
        pond.0,
        GROUND_Y,
        pond.0 + pond.1 - 1,
        GROUND_Y + POND_DEPTH - 1,
        liquid,
    );
}

fn roof_height(width: i32, height: i32, flat: bool) -> i32 {
    if flat {
        2
    } else {
        (width / 4).clamp(5, 9).min(height / 2)
    }
}

fn paint_building(
    canvas: &mut Canvas,
    rng: &mut Rng,
    x: i32,
    width: i32,
    height: i32,
    tower: bool,
) -> (Building, IVec2) {
    let flat_roof = tower || rng.chance(1, 3);
    let roof = roof_height(width, height, flat_roof);
    let top = GROUND_Y - height;
    let body_top = top + roof;
    let right = x + width - 1;
    canvas.fill(x, body_top, right, GROUND_Y - 1, Material::Rock);
    let door_x = rng.range_i32(x + 3, right - 2 - DOOR_WIDTH);
    let door_top = GROUND_Y - DOOR_HEIGHT;
    let mut window_y = body_top + 1 + WINDOW_MARGIN;
    while window_y + WINDOW_SIZE - 1 <= GROUND_Y - 2 {
        let mut window_x = x + 1 + WINDOW_MARGIN;
        while window_x + WINDOW_SIZE - 1 <= right - 1 - WINDOW_MARGIN {
            let overlaps_door = window_x + WINDOW_SIZE + 1 > door_x
                && window_x - 1 < door_x + DOOR_WIDTH
                && window_y + WINDOW_SIZE + 1 > door_top - 1;
            if !overlaps_door {
                canvas.fill(
                    window_x,
                    window_y,
                    window_x + WINDOW_SIZE - 1,
                    window_y + WINDOW_SIZE - 1,
                    Material::Ice,
                );
                canvas.fill(
                    window_x - 1,
                    window_y,
                    window_x - 1,
                    window_y + 2,
                    Material::Wood,
                );
                canvas.fill(
                    window_x + WINDOW_SIZE,
                    window_y,
                    window_x + WINDOW_SIZE,
                    window_y + 2,
                    Material::Wood,
                );
            }
            window_x += WINDOW_STEP;
        }
        window_y += WINDOW_STEP;
    }
    canvas.fill(
        door_x,
        door_top,
        door_x + DOOR_WIDTH - 1,
        GROUND_Y - 1,
        Material::Obsidian,
    );
    canvas.fill(
        door_x - 1,
        door_top - 1,
        door_x + DOOR_WIDTH,
        door_top - 1,
        Material::Wood,
    );
    let mut roof_line = Vec::new();
    for column in 0..width {
        roof_line.push(roof_top_of_column(width, column, top, roof, flat_roof));
    }
    for (column, roof_y) in roof_line.iter().enumerate() {
        canvas.fill(
            x + column as i32,
            *roof_y,
            x + column as i32,
            body_top - 1,
            Material::Obsidian,
        );
    }
    let building = Building {
        x,
        width,
        top,
        flat_roof,
        tower,
        roof_line,
    };
    (
        building,
        IVec2 {
            x: door_x + DOOR_WIDTH / 2,
            y: GROUND_Y - 1,
        },
    )
}

fn roof_top_of_column(width: i32, column: i32, top: i32, roof: i32, flat: bool) -> i32 {
    if flat {
        return top;
    }
    let from_edge = column.min(width - 1 - column);
    let rise = (from_edge * 2 * roof / width).min(roof - 1);
    top + roof - 1 - rise
}

fn paint_round_tree(canvas: &mut Canvas, tree: &Tree) {
    let center = tree.crown_center();
    canvas.fill(tree.x, center.y, tree.x + 1, GROUND_Y - 1, Material::Wood);
    for y in center.y - tree.radius..=center.y + tree.radius {
        for x in tree.x - tree.radius..=tree.x + 1 + tree.radius {
            let doubled_dx = 2 * (x - tree.x) - 1;
            let dy = y - center.y;
            if doubled_dx * doubled_dx + 4 * dy * dy <= 4 * tree.radius * tree.radius {
                canvas.set_if_empty(x, y, Material::Leaves);
            }
        }
    }
}

fn paint_bare_tree(canvas: &mut Canvas, tree: &Tree) {
    let center = tree.crown_center();
    canvas.fill(tree.x, center.y, tree.x + 1, GROUND_Y - 1, Material::Wood);
    let reach = tree.radius - 1;
    for step in 0..reach {
        canvas.set_if_empty(tree.x - 1 - step, center.y - step, Material::Wood);
        canvas.set_if_empty(tree.x + 2 + step, center.y - step, Material::Wood);
    }
    canvas.set_if_empty(tree.x, center.y - 1, Material::Wood);
    canvas.set_if_empty(tree.x + 1, center.y - 1, Material::Wood);
    for step in [0, reach - 1] {
        canvas.set_if_empty(tree.x - 1 - step, center.y - step - 1, Material::Snow);
        canvas.set_if_empty(tree.x + 2 + step, center.y - step - 1, Material::Snow);
    }
    canvas.set_if_empty(tree.x, center.y - 2, Material::Snow);
    canvas.set_if_empty(tree.x + 1, center.y - 2, Material::Snow);
}

fn paint_fir(canvas: &mut Canvas, tree: &Tree) {
    let trunk_top = GROUND_Y - FIR_TRUNK;
    canvas.fill(tree.x, trunk_top, tree.x + 1, GROUND_Y - 1, Material::Wood);
    let apex = trunk_top - FIR_HEIGHT;
    for row in 0..FIR_HEIGHT {
        let half = 1 + row * (tree.radius - 1) / (FIR_HEIGHT - 1);
        for x in tree.x + 1 - half..=tree.x + half {
            canvas.set_if_empty(x, apex + row, Material::Leaves);
        }
    }
}

fn paint_snow(canvas: &mut Canvas, buildings: &[Building], pond: Option<(i32, i32)>) {
    for building in buildings {
        for (column, roof_y) in building.roof_line.iter().enumerate() {
            let x = building.x + column as i32;
            canvas.set_if_empty(x, roof_y - 1, Material::Snow);
            canvas.set_if_empty(x, roof_y - 2, Material::Snow);
        }
    }
    for x in 0..TOWN_WIDTH {
        let over_pond = pond.is_some_and(|(left, width)| x >= left && x < left + width);
        if !over_pond {
            canvas.set_if_empty(x, GROUND_Y - 1, Material::Snow);
        }
    }
}

fn tree_kind(theme: Theme) -> TreeKind {
    if is_wintry(theme) {
        TreeKind::Bare
    } else {
        TreeKind::Round
    }
}

fn pick_trees(rng: &mut Rng, layout: &Layout, kind: TreeKind) -> Vec<Tree> {
    let mut slots: Vec<usize> = (0..layout.gaps.len())
        .filter(|index| layout.pond_gap != Some(*index))
        .collect();
    for index in (1..slots.len()).rev() {
        let other = rng.range_i32(0, index as i32) as usize;
        slots.swap(index, other);
    }
    let wanted = rng.range_i32(4, 7) as usize;
    slots.truncate(wanted);
    slots.sort_unstable();
    slots
        .into_iter()
        .map(|index| {
            let (start, width) = layout.gaps[index];
            Tree {
                x: start + width / 2 - 1,
                trunk_height: rng.range_i32(6, 12),
                radius: rng.range_i32(4, 7),
                kind,
            }
        })
        .collect()
}

pub fn town_plan(seed: u32, theme: Theme) -> TownPlan {
    let mut rng = Rng::new(u64::from(seed) ^ PLAN_SALT);
    let count = rng.range_i32(6, 8) as usize;
    let with_pond = rng.chance(1, 2);
    let layout = layout(&mut rng, count, with_pond);
    let wintry = is_wintry(theme);
    let mut canvas = Canvas::new();
    paint_ground(&mut canvas);
    if let Some(pond) = layout.pond {
        paint_pond(&mut canvas, pond, wintry);
    }
    let tower_index = (0..count)
        .min_by_key(|&index| {
            let (x, width) = layout.buildings[index];
            (x + width / 2 - TOWN_WIDTH / 2).abs()
        })
        .unwrap_or(0);
    let mut buildings = Vec::new();
    let mut doors = Vec::new();
    for (index, &(x, width)) in layout.buildings.iter().enumerate() {
        let tower = index == tower_index;
        let height = if tower {
            rng.range_i32(34, 40)
        } else {
            rng.range_i32(18, 40)
        };
        let (building, door) = paint_building(&mut canvas, &mut rng, x, width, height, tower);
        buildings.push(building);
        doors.push(door);
    }
    let mut trees = pick_trees(&mut rng, &layout, tree_kind(theme));
    if theme == Theme::Holiday(Holiday::Noel) {
        let center = (0..trees.len())
            .min_by_key(|&index| (trees[index].x - TOWN_WIDTH / 2).abs())
            .unwrap_or(0);
        if let Some(tree) = trees.get_mut(center) {
            tree.kind = TreeKind::Fir;
            tree.radius = 7;
            tree.trunk_height = FIR_TRUNK;
        }
    }
    for tree in &trees {
        match tree.kind {
            TreeKind::Round => paint_round_tree(&mut canvas, tree),
            TreeKind::Bare => paint_bare_tree(&mut canvas, tree),
            TreeKind::Fir => paint_fir(&mut canvas, tree),
        }
    }
    if wintry {
        paint_snow(&mut canvas, &buildings, layout.pond);
    }
    TownPlan {
        theme,
        cells: canvas.cells,
        buildings,
        trees,
        doors,
        pond: layout.pond,
    }
}

impl TownPlan {
    pub fn material(&self, x: i32, y: i32) -> Material {
        if x < 0 || y < 0 || x >= TOWN_WIDTH || y >= TOWN_HEIGHT {
            return Material::Empty;
        }
        self.cells[(y * TOWN_WIDTH + x) as usize]
    }

    pub fn apply(&self, world: &mut World) {
        for y in 0..TOWN_HEIGHT {
            for x in 0..TOWN_WIDTH {
                world.place(x, y, self.material(x, y));
            }
        }
    }

    pub fn street_y(&self, _x: i32) -> i32 {
        GROUND_Y
    }

    pub fn doors(&self) -> &[IVec2] {
        &self.doors
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SUMMER: Theme = Theme::Season(Season::Ete);
    const WINTER: Theme = Theme::Season(Season::Hiver);

    fn count(plan: &TownPlan, material: Material) -> usize {
        plan.cells.iter().filter(|cell| **cell == material).count()
    }

    #[test]
    fn plan_is_deterministic() {
        let first = town_plan(7, SUMMER);
        let second = town_plan(7, SUMMER);
        assert_eq!(first.cells, second.cells);
        assert_ne!(first.cells, town_plan(8, SUMMER).cells);
    }

    #[test]
    fn buildings_fit_the_visible_band() {
        for seed in 0..60 {
            let plan = town_plan(seed, SUMMER);
            assert!((6..=8).contains(&plan.buildings.len()), "seed {seed}");
            for building in &plan.buildings {
                assert!(building.top >= ROOF_LIMIT_Y, "seed {seed}");
                assert!((24..=44).contains(&building.width), "seed {seed}");
                assert!(
                    (18..=40).contains(&(GROUND_Y - building.top)),
                    "seed {seed}"
                );
                assert!(building.x >= BUILDING_MIN_X, "seed {seed}");
                assert!(building.right() < BUILDING_MAX_X, "seed {seed}");
                assert_ne!(
                    plan.material(building.x + building.width / 2, GROUND_Y - 1),
                    Material::Empty
                );
            }
            for pair in plan.buildings.windows(2) {
                assert!(pair[1].x - pair[0].right() > BUILDING_GAP, "seed {seed}");
            }
            let tower = plan
                .buildings
                .iter()
                .find(|building| building.tower)
                .unwrap();
            let center = tower.x + tower.width / 2;
            assert!((120..=200).contains(&center), "seed {seed}");
            assert!((34..=40).contains(&(GROUND_Y - tower.top)), "seed {seed}");
        }
    }

    #[test]
    fn ground_spans_the_whole_width() {
        for seed in 0..20 {
            let plan = town_plan(seed, SUMMER);
            for x in 0..TOWN_WIDTH {
                assert_ne!(plan.material(x, GROUND_Y), Material::Empty, "{seed} {x}");
                assert_eq!(plan.material(x, BEDROCK_Y), Material::Bedrock);
                assert_eq!(plan.street_y(x), GROUND_Y);
            }
        }
    }

    #[test]
    fn trees_never_block_doors() {
        for seed in 0..60 {
            let plan = town_plan(seed, Theme::Holiday(Holiday::Noel));
            assert!((4..=7).contains(&plan.trees.len()), "seed {seed}");
            for door in plan.doors() {
                for y in GROUND_Y - DOOR_HEIGHT..GROUND_Y {
                    for x in door.x - 1..=door.x + 1 {
                        assert_eq!(plan.material(x, y), Material::Obsidian, "seed {seed}");
                    }
                }
                for tree in &plan.trees {
                    assert!((tree.x - door.x).abs() > 3, "seed {seed}");
                }
            }
        }
    }

    #[test]
    fn winter_plans_have_snow_and_bare_trees() {
        for seed in 0..20 {
            let plan = town_plan(seed, WINTER);
            assert!(count(&plan, Material::Snow) > 200, "seed {seed}");
            assert_eq!(count(&plan, Material::Leaves), 0, "seed {seed}");
            assert_eq!(count(&plan, Material::Water), 0, "seed {seed}");
        }
        let noel = town_plan(3, Theme::Holiday(Holiday::Noel));
        assert!(noel.trees.iter().any(|tree| tree.kind == TreeKind::Fir));
        assert!(count(&noel, Material::Leaves) > 0);
    }

    #[test]
    fn summer_plans_have_leaves() {
        for seed in 0..20 {
            let plan = town_plan(seed, SUMMER);
            assert!(count(&plan, Material::Leaves) > 100, "seed {seed}");
            assert_eq!(count(&plan, Material::Snow), 0, "seed {seed}");
        }
        let ponds = (0..40)
            .filter(|seed| town_plan(*seed, SUMMER).pond.is_some())
            .count();
        assert!(ponds > 5 && ponds < 35);
    }

    #[test]
    fn plan_uses_only_town_materials() {
        const ALLOWED: [Material; 11] = [
            Material::Empty,
            Material::Bedrock,
            Material::Rock,
            Material::Dirt,
            Material::Grass,
            Material::Wood,
            Material::Leaves,
            Material::Ice,
            Material::Obsidian,
            Material::Water,
            Material::Snow,
        ];
        for theme in [SUMMER, WINTER, Theme::Holiday(Holiday::Noel)] {
            for seed in 0..20 {
                let plan = town_plan(seed, theme);
                assert!(plan.cells.iter().all(|cell| ALLOWED.contains(cell)));
            }
        }
    }

    #[test]
    fn applied_plan_matches_the_world() {
        let plan = town_plan(5, SUMMER);
        let mut world = World::new(TOWN_WIDTH, TOWN_HEIGHT, 1);
        plan.apply(&mut world);
        for y in 0..TOWN_HEIGHT {
            for x in 0..TOWN_WIDTH {
                assert_eq!(world.material(x, y), plan.material(x, y));
            }
        }
    }

    #[test]
    fn settled_winter_town_only_shifts_snow() {
        let plan = town_plan(5, Theme::Holiday(Holiday::Noel));
        let mut world = World::new(TOWN_WIDTH, TOWN_HEIGHT, 1);
        plan.apply(&mut world);
        for _ in 0..300 {
            world.step();
        }
        let mut snow_moves = 0;
        for y in 0..TOWN_HEIGHT {
            for x in 0..TOWN_WIDTH {
                let (planned, found) = (plan.material(x, y), world.material(x, y));
                if planned == found {
                    continue;
                }
                assert!(
                    matches!(
                        (planned, found),
                        (Material::Snow, Material::Empty) | (Material::Empty, Material::Snow)
                    ),
                    "{x} {y} {planned:?} {found:?}"
                );
                snow_moves += 1;
            }
        }
        assert!(snow_moves < 200, "{snow_moves}");
    }
}
