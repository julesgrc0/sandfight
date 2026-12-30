use crate::event::GameEvent;
use crate::game::Game;
use crate::projectile::{Projectile, kit_ball};
use crate::tuning::{
    FORT_CRENEL_ROWS, FORT_FLOOR_ROWS, FORT_FOOTING, FORT_HEADROOM, FORT_HEIGHT, FORT_LIFT,
    FORT_POST, FORT_WALL, FORT_WIDTH, STAIRS_POST_EVERY, STAIRS_POST_WIDTH, STAIRS_RANGE,
    STAIRS_STEP_DEPTH, STAIRS_STEP_RISE, STAIRS_STEP_WIDTH, STAIRS_STEPS, STAIRS_UNFOLD_TICKS,
};
use crate::unit::{Facing, Motion, Unit};
use sf_core::{FxVec2, IRect, IVec2};
use sf_sim::{Material, MaterialKind, World};

use super::Kit;

pub(crate) struct FortPlan {
    pub(crate) cells: Vec<(IVec2, Material)>,
    pub(crate) arrival: IVec2,
    pub(crate) allowed: bool,
}

fn is_open(world: &World, x: i32, y: i32) -> bool {
    world.in_bounds(x, y)
        && (world.material(x, y) == Material::Body
            || matches!(
                world.material(x, y).kind(),
                MaterialKind::Empty | MaterialKind::Liquid
            ))
}

fn step_top(foot: IVec2, step: i32) -> i32 {
    foot.y + 1 - STAIRS_STEP_RISE * (step + 1)
}

fn stair_columns(foot: IVec2, facing: Facing, steps: i32) -> impl Iterator<Item = (i32, i32, i32)> {
    (0..steps * STAIRS_STEP_WIDTH).map(move |along| {
        (
            foot.x + facing.sign() * along,
            along / STAIRS_STEP_WIDTH,
            along % STAIRS_STEP_WIDTH,
        )
    })
}

fn stair_shape(foot: IVec2, facing: Facing, steps: i32) -> impl Iterator<Item = IVec2> {
    stair_columns(foot, facing, steps).flat_map(move |(x, step, inside)| {
        let top = step_top(foot, step);
        let post = step % STAIRS_POST_EVERY == STAIRS_POST_EVERY - 1
            && inside >= STAIRS_STEP_WIDTH - STAIRS_POST_WIDTH;
        let bottom = if post {
            foot.y
        } else {
            foot.y.min(top + STAIRS_STEP_DEPTH - 1)
        };
        (top..=bottom).map(move |y| IVec2 { x, y })
    })
}

impl Game {
    fn stair_cells(&self, foot: IVec2, facing: Facing, steps: i32) -> Vec<IVec2> {
        let occupied: Vec<IRect> = self.occupants(None).collect();
        stair_shape(foot, facing, steps)
            .filter(|cell| is_open(self.world(), cell.x, cell.y))
            .filter(|cell| !occupied.iter().any(|rect| rect.contains(cell.x, cell.y)))
            .collect()
    }

    pub(crate) fn stairs_of(&self, builder: &Unit, foot: IVec2) -> Option<Vec<IVec2>> {
        let from = builder.center();
        let (dx, dy) = (foot.x - from.x, foot.y - from.y);
        if i64::from(dx).pow(2) + i64::from(dy).pow(2) > i64::from(STAIRS_RANGE).pow(2) {
            return None;
        }
        let occupied: Vec<IRect> = self.occupants(None).collect();
        let encloses = stair_columns(foot, builder.facing, STAIRS_STEPS).any(|(x, step, _)| {
            let under = IRect::new(x, step_top(foot, step), x, foot.y);
            occupied
                .iter()
                .any(|rect| !rect.intersect(&under).is_empty())
        });
        if encloses {
            return None;
        }
        let cells = self.stair_cells(foot, builder.facing, STAIRS_STEPS);
        (!cells.is_empty()).then_some(cells)
    }

    pub(crate) fn stair_outline(&self, builder: &Unit, foot: IVec2) -> Vec<IVec2> {
        stair_shape(foot, builder.facing, STAIRS_STEPS)
            .filter(|cell| self.world().in_bounds(cell.x, cell.y))
            .collect()
    }

    pub(crate) fn throw_stairs(&mut self, index: usize, target: IVec2) {
        let builder = &self.units[index];
        if self.stairs_of(builder, target).is_none() {
            self.events
                .push(GameEvent::BuildRefused { unit: builder.id });
            return;
        }
        let ball: Projectile = kit_ball(
            builder.id,
            builder.center(),
            target,
            self.selected_weapon,
            Kit::Stairs(builder.facing),
        );
        self.projectiles.push(ball);
        self.finish_shot(index, self.selected_weapon);
    }

    pub(crate) fn unfold_stairs(&mut self, projectile: &Projectile) {
        let crate::projectile::Load::Kit(Kit::Stairs(facing)) = projectile.load else {
            return;
        };
        let (Some(foot), Some(remaining)) = (projectile.homing, projectile.fuse) else {
            return;
        };
        if remaining >= STAIRS_UNFOLD_TICKS {
            return;
        }
        let elapsed = STAIRS_UNFOLD_TICKS - remaining;
        if elapsed == 1 {
            let middle = STAIRS_STEPS * STAIRS_STEP_WIDTH / 2;
            self.events.push(GameEvent::StairsUnfolded {
                x: foot.x + facing.sign() * middle,
                y: foot.y - STAIRS_STEPS * STAIRS_STEP_RISE / 2,
            });
        }
        let steps = (elapsed * STAIRS_STEPS as u32).div_ceil(STAIRS_UNFOLD_TICKS) as i32;
        for cell in self.stair_cells(foot, facing, steps) {
            self.world.place(cell.x, cell.y, Material::Wood);
        }
    }

    pub(crate) fn fort_plan(&self, builder: &Unit) -> FortPlan {
        let body = builder.rect();
        let left = builder.center().x - FORT_WIDTH / 2;
        let base = body.max_y;
        let top = base - FORT_HEIGHT + 1;
        let post = (FORT_WIDTH - FORT_POST) / 2;
        let mut layout = Vec::new();
        for row in 0..FORT_HEIGHT {
            for column in 0..FORT_WIDTH {
                let wall = !(FORT_WALL..FORT_WIDTH - FORT_WALL).contains(&column);
                let floor = (FORT_CRENEL_ROWS..FORT_CRENEL_ROWS + FORT_FLOOR_ROWS).contains(&row);
                let inner = row >= FORT_CRENEL_ROWS + FORT_FLOOR_ROWS
                    && (post..post + FORT_POST).contains(&column);
                let material = if wall {
                    Material::Rock
                } else if floor || inner {
                    Material::Wood
                } else {
                    continue;
                };
                let cell = IVec2 {
                    x: left + column,
                    y: top + row,
                };
                layout.push((cell, material));
            }
        }
        let walls = (0..FORT_WALL).chain(FORT_WIDTH - FORT_WALL..FORT_WIDTH);
        for x in walls.map(|column| left + column) {
            let footing = (base + 1..=base + FORT_FOOTING)
                .take_while(|&y| is_open(self.world(), x, y))
                .map(|y| (IVec2 { x, y }, Material::Rock));
            layout.extend(footing);
        }
        let arrival = IVec2 {
            x: body.min_x,
            y: body.min_y - FORT_LIFT,
        };
        let landing = IRect::new(
            body.min_x,
            arrival.y - FORT_HEADROOM,
            body.max_x,
            body.max_y - FORT_LIFT,
        );
        let footprint = IRect::new(left, top, left + FORT_WIDTH - 1, base);
        let crowded = self.occupants(Some(builder.id)).any(|rect| {
            !rect.intersect(&footprint).is_empty()
                || layout.iter().any(|(cell, _)| rect.contains(cell.x, cell.y))
        });
        let allowed = builder.motion == Motion::Grounded
            && landing.intersect(&self.world().bounds()) == landing
            && !self.world().rect_blocked(landing)
            && !crowded;
        let cells = layout
            .into_iter()
            .filter(|(cell, _)| {
                if allowed {
                    is_open(self.world(), cell.x, cell.y)
                } else {
                    self.world().in_bounds(cell.x, cell.y)
                }
            })
            .collect();
        FortPlan {
            cells,
            arrival,
            allowed,
        }
    }

    pub(crate) fn raise_fort(&mut self, index: usize) {
        let plan = self.fort_plan(&self.units[index]);
        let id = self.units[index].id;
        if !plan.allowed {
            self.events.push(GameEvent::BuildRefused { unit: id });
            return;
        }
        let unit = &mut self.units[index];
        unit.pos = FxVec2::from_ints(plan.arrival.x, plan.arrival.y);
        unit.vel = FxVec2::ZERO;
        unit.motion = Motion::Grounded;
        for (cell, material) in plan.cells {
            self.world.place(cell.x, cell.y, material);
        }
        self.events.push(GameEvent::FortRaised { unit: id });
        self.finish_shot(index, self.selected_weapon);
    }
}
