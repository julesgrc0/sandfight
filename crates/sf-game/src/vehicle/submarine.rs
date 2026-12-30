use crate::tuning::{
    SUBMARINE_DRAFT, SUBMARINE_SHORE_CLIMB, SUBMARINE_SHORE_REACH, SUBMARINE_WIDTH, UNIT_HEIGHT,
    UNIT_WIDTH,
};
use sf_core::{IRect, IVec2};
use sf_sim::{Material, MaterialKind, World};

#[derive(Copy, Clone, Default)]
struct Column {
    deep: bool,
    shore: bool,
}

fn survey(world: &World, x: i32) -> Column {
    let surface = (0..world.height()).find(|&y| {
        !matches!(
            world.material(x, y).kind(),
            MaterialKind::Empty | MaterialKind::Gas | MaterialKind::Fire
        )
    });
    let Some(surface) = surface else {
        return Column::default();
    };
    Column {
        deep: surface + SUBMARINE_DRAFT <= world.height()
            && (surface..surface + SUBMARINE_DRAFT)
                .all(|y| world.material(x, y) == Material::Water),
        shore: matches!(
            world.material(x, surface).kind(),
            MaterialKind::Static | MaterialKind::Powder
        ),
    }
}

pub(crate) fn berths(world: &World) -> Vec<i32> {
    let columns: Vec<Column> = (0..world.width()).map(|x| survey(world, x)).collect();
    let open: Vec<i32> = (0..=world.width() - SUBMARINE_WIDTH)
        .filter(|&x| {
            columns[x as usize..(x + SUBMARINE_WIDTH) as usize]
                .iter()
                .all(|column| column.deep)
        })
        .collect();
    let dry = |from: i32, to: i32| {
        (from.max(0)..to.min(world.width())).any(|x| columns[x as usize].shore)
    };
    let near: Vec<i32> = open
        .iter()
        .copied()
        .filter(|&x| {
            let end = x + SUBMARINE_WIDTH;
            dry(x - SUBMARINE_SHORE_REACH, x) || dry(end, end + SUBMARINE_SHORE_REACH)
        })
        .collect();
    if near.is_empty() { open } else { near }
}

pub(crate) fn shore_spot(world: &World, hull: IRect) -> Option<IVec2> {
    let top = hull.min_y - UNIT_HEIGHT - SUBMARINE_SHORE_CLIMB;
    let bottom = hull.max_y - UNIT_HEIGHT + 1;
    (1..=SUBMARINE_SHORE_REACH)
        .flat_map(|gap| [hull.min_x - UNIT_WIDTH - gap, hull.max_x + 1 + gap])
        .find_map(|x| {
            (top..=bottom)
                .map(|y| IRect::from_pos_size(x, y, UNIT_WIDTH, UNIT_HEIGHT))
                .find(|&room| dry_footing(world, room))
                .map(|room| IVec2 {
                    x: room.min_x,
                    y: room.min_y,
                })
        })
}

fn dry_footing(world: &World, room: IRect) -> bool {
    let beneath = IRect::new(room.min_x, room.max_y + 1, room.max_x, room.max_y + 1);
    !world.rect_blocked(room)
        && world.rect_blocked(beneath)
        && world.count_in_rect(room, |material| material.kind() == MaterialKind::Liquid) == 0
}
