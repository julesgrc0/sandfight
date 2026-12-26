use super::{LESSONS, Mark, MarkKind};
use crate::mapgen::arena::Block;
use sf_core::IRect;
use sf_sim::{Material, World};

pub const LESSON_SIZE: (i32, i32) = (180, 110);

const LESSON_SEED: u64 = 11;
const HOLD_TICKS: u32 = 20;
const REST_TICKS: u32 = 600;

const ELEMENTS: [Material; 10] = [
    Material::Rock,
    Material::Dirt,
    Material::Sand,
    Material::Gunpowder,
    Material::Wood,
    Material::Ice,
    Material::Water,
    Material::Oil,
    Material::Lava,
    Material::Acid,
];

const GROUND: [Block; 2] = [
    Block::new(IRect::new(0, 84, 179, 105), Material::Rock),
    Block::new(IRect::new(0, 106, 179, 109), Material::Bedrock),
];

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    AtLeast(IRect, Material, u32),
    AtMost(IRect, Material, u32),
    Span(IRect, Material),
    Fewer(IRect, Material, u32),
}

impl Effect {
    fn area(self) -> IRect {
        match self {
            Effect::AtLeast(area, ..)
            | Effect::AtMost(area, ..)
            | Effect::Span(area, _)
            | Effect::Fewer(area, ..) => area,
        }
    }

    fn count(self, world: &World) -> u32 {
        match self {
            Effect::AtLeast(area, material, _)
            | Effect::AtMost(area, material, _)
            | Effect::Fewer(area, material, _) => {
                world.count_in_rect(area, |found| found == material)
            }
            Effect::Span(area, material) => (area.min_x..=area.max_x)
                .filter(|&x| {
                    let column = IRect::new(x, area.min_y, x, area.max_y);
                    world.count_in_rect(column, |found| found == material) > 0
                })
                .count() as u32,
        }
    }

    fn progress(self, world: &World, start: u32) -> (u32, u32) {
        let count = self.count(world);
        match self {
            Effect::AtLeast(.., wanted) => (count.min(wanted), wanted),
            Effect::Span(area, _) => (count, area.width().unsigned_abs()),
            Effect::AtMost(.., left) => {
                let total = start.saturating_sub(left);
                (start.saturating_sub(count).min(total), total)
            }
            Effect::Fewer(.., gone) => (start.saturating_sub(count).min(gone), gone),
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Task {
    pub text: &'static str,
    pub goal: Effect,
    pub brush: IRect,
    pub palette: &'static [Material],
    pub blast: bool,
}

impl Task {
    pub fn doomed(&self) -> Option<Material> {
        match self.goal {
            Effect::AtMost(_, material, _) | Effect::Fewer(_, material, _) => Some(material),
            Effect::AtLeast(..) | Effect::Span(..) => None,
        }
    }
}

pub struct Lesson {
    pub element: Material,
    pub title: &'static str,
    pub fact: &'static str,
    pub tasks: &'static [Task],
    pub(super) scene: &'static [Block],
}

impl Lesson {
    pub fn of(element: Material) -> Option<&'static Lesson> {
        LESSONS.iter().find(|lesson| lesson.element == element)
    }

    fn build(&self, seed: u64) -> World {
        let mut world = World::new(LESSON_SIZE.0, LESSON_SIZE.1, seed);
        for block in GROUND.iter().chain(self.scene) {
            for y in block.area.min_y..=block.area.max_y {
                for x in block.area.min_x..=block.area.max_x {
                    world.place(x, y, block.material);
                }
            }
        }
        world.wake_all();
        for _ in 0..REST_TICKS {
            if world.is_settled() {
                break;
            }
            world.step();
        }
        world.drain_events();
        world
    }
}

pub struct Workshop {
    lesson: &'static Lesson,
    world: World,
    step: usize,
    held: u32,
    start: u32,
}

impl Workshop {
    pub fn new(element: Material) -> Option<Workshop> {
        Workshop::seeded(element, LESSON_SEED)
    }

    pub fn seeded(element: Material, seed: u64) -> Option<Workshop> {
        let lesson = Lesson::of(element)?;
        let mut workshop = Workshop {
            lesson,
            world: lesson.build(seed),
            step: 0,
            held: 0,
            start: 0,
        };
        workshop.open_task();
        Some(workshop)
    }

    pub fn free(element: Material) -> Option<Workshop> {
        let mut workshop = Workshop::new(element)?;
        workshop.step = workshop.lesson.tasks.len();
        workshop.open_task();
        Some(workshop)
    }

    pub fn marks(&self) -> Vec<Mark> {
        let Some(task) = self.current() else {
            return Vec::new();
        };
        let kind = if task.palette.is_empty() {
            MarkKind::Blast
        } else {
            MarkKind::Brush
        };
        vec![
            Mark {
                area: task.brush,
                kind,
            },
            Mark {
                area: task.goal.area(),
                kind: MarkKind::Work,
            },
        ]
    }

    pub fn lesson(&self) -> &'static Lesson {
        self.lesson
    }

    pub fn world(&self) -> &World {
        &self.world
    }

    pub fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }

    pub fn step(&self) -> usize {
        self.step
    }

    pub fn current(&self) -> Option<&'static Task> {
        self.lesson.tasks.get(self.step)
    }

    pub fn is_finished(&self) -> bool {
        self.current().is_none()
    }

    pub fn progress(&self) -> Option<(u32, u32)> {
        self.current()
            .map(|task| task.goal.progress(&self.world, self.start))
    }

    pub fn goal_area(&self) -> Option<IRect> {
        self.current().map(|task| task.goal.area())
    }

    pub fn brush_area(&self) -> IRect {
        self.current()
            .map_or_else(|| self.world.bounds(), |task| task.brush)
    }

    pub fn palette(&self) -> &'static [Material] {
        self.current().map_or(&ELEMENTS, |task| task.palette)
    }

    pub fn erases(&self) -> bool {
        self.doomed().is_none()
    }

    pub fn blasts(&self) -> bool {
        self.current().is_none_or(|task| task.blast)
    }

    pub fn paint(
        &mut self,
        from: (i32, i32),
        to: (i32, i32),
        radius: i32,
        material: Material,
    ) -> u32 {
        let clip = self.brush_area();
        match self.doomed() {
            Some(_) if material == Material::Empty => 0,
            Some(kept) => self
                .world
                .paint_line_around([from, to], radius, material, clip, kept),
            None => self
                .world
                .paint_line(from.0, from.1, to.0, to.1, radius, material, clip),
        }
    }

    pub fn blast(&mut self, at: (i32, i32), radius: i32) -> u32 {
        if !self.blasts() || !self.brush_area().contains(at.0, at.1) {
            return 0;
        }
        let removed = self.world.explode(at.0, at.1, radius).removed;
        self.world.drain_events();
        removed
    }

    pub fn tick(&mut self) {
        self.world.step();
        let Some((done, target)) = self.progress() else {
            return;
        };
        if done < target {
            self.held = 0;
            return;
        }
        self.held += 1;
        if self.held == HOLD_TICKS {
            self.step += 1;
            self.open_task();
        }
    }

    fn doomed(&self) -> Option<Material> {
        self.current().and_then(Task::doomed)
    }

    fn open_task(&mut self) {
        self.held = 0;
        self.start = self
            .current()
            .map_or(0, |task| task.goal.count(&self.world));
    }
}
