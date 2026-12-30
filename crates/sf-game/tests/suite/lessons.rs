use sf_core::IRect;
use sf_game::WeaponKind;
use sf_game::tutorial::{
    Effect, LESSON_SIZE, LESSONS, Lesson, Level, Mark, MarkKind, Mission, Subject, Task, Workshop,
};
use sf_sim::Material::{self, Acid, Dirt, Gunpowder, Ice, Lava, Oil, Rock, Sand, Water, Wood};

const PATIENCE: u32 = 1800;
const AGAIN: u32 = 60;
const IDLE: u32 = 3600;
const SEEDS: [u64; 5] = [1, 2, 3, 4, 5];

type Tools = (&'static [Material], bool, bool);

#[derive(Copy, Clone)]
enum Stroke {
    Fill(IRect, Material),
    Blast(IRect),
}

use Stroke::{Blast, Fill};

const fn area(min_x: i32, min_y: i32, max_x: i32, max_y: i32) -> IRect {
    IRect::new(min_x, min_y, max_x, max_y)
}

fn script(element: Material) -> Vec<Vec<Stroke>> {
    match element {
        Rock => vec![vec![Fill(area(58, 86, 121, 86), Rock)]],
        Dirt => vec![
            vec![Fill(area(40, 85, 79, 99), Dirt)],
            vec![Blast(area(118, 58, 132, 82))],
        ],
        Sand => vec![
            vec![Fill(area(28, 44, 51, 52), Sand)],
            vec![Fill(area(112, 60, 147, 80), Sand)],
        ],
        Gunpowder => vec![
            vec![Fill(area(90, 70, 96, 76), Gunpowder)],
            vec![
                Fill(area(92, 70, 97, 76), Gunpowder),
                Fill(area(94, 62, 97, 62), Lava),
            ],
        ],
        Wood => vec![
            vec![Fill(area(62, 83, 117, 83), Wood)],
            vec![Fill(area(68, 72, 111, 72), Lava)],
        ],
        Ice => vec![
            vec![Fill(area(62, 56, 79, 62), Ice)],
            vec![Fill(area(64, 46, 76, 46), Lava)],
        ],
        Water => vec![
            vec![Fill(area(8, 20, 32, 30), Water)],
            vec![Fill(area(134, 60, 165, 66), Water)],
        ],
        Oil => vec![
            vec![Fill(area(64, 76, 115, 80), Oil)],
            vec![Fill(area(66, 68, 113, 70), Lava)],
        ],
        Lava => vec![
            vec![Fill(area(80, 44, 99, 50), Lava)],
            vec![Fill(area(50, 66, 130, 72), Water)],
        ],
        Acid => vec![vec![Fill(area(84, 74, 95, 82), Acid)]],
        _ => panic!("{element:?} has no script"),
    }
}

fn draw(workshop: &mut Workshop, stroke: Stroke, radius: i32) {
    match stroke {
        Fill(rect, material) => {
            let rows = (rect.min_y..rect.max_y)
                .step_by(radius as usize)
                .chain([rect.max_y]);
            for y in rows {
                workshop.paint((rect.min_x, y), (rect.max_x, y), radius, material);
            }
        }
        Blast(rect) => {
            for y in (rect.min_y..=rect.max_y).step_by(6) {
                for x in (rect.min_x..=rect.max_x).step_by(6) {
                    workshop.blast((x, y), radius * 2);
                }
            }
        }
    }
}

fn finish_task(workshop: &mut Workshop, radius: i32) -> u32 {
    let element = workshop.lesson().element;
    let step = workshop.step();
    let strokes = script(element).swap_remove(step);
    for ticks in 0..PATIENCE {
        if ticks % AGAIN == 0 {
            for &stroke in &strokes {
                draw(workshop, stroke, radius);
            }
        }
        workshop.tick();
        if workshop.step() != step {
            return ticks + 1;
        }
    }
    panic!(
        "{element:?} stays at step {step} with radius {radius}, progress {:?}, seed {}",
        workshop.progress(),
        workshop.world().seed()
    );
}

fn finish_lesson(element: Material, seed: u64, radius: i32) -> Vec<u32> {
    let mut workshop = Workshop::seeded(element, seed).unwrap();
    let mut ticks = Vec::new();
    while !workshop.is_finished() {
        ticks.push(finish_task(&mut workshop, radius));
    }
    ticks
}

fn inside_the_world(rect: IRect) -> bool {
    let bounds = IRect::from_pos_size(0, 0, LESSON_SIZE.0, LESSON_SIZE.1);
    !rect.is_empty() && rect.intersect(&bounds) == rect
}

#[test]
fn every_paintable_element_has_its_lesson() {
    let elements: Vec<Material> = LESSONS.iter().map(|lesson| lesson.element).collect();
    assert_eq!(elements, Material::paintable().collect::<Vec<_>>());
    let mut titles: Vec<&str> = LESSONS.iter().map(|lesson| lesson.title).collect();
    titles.extend(
        WeaponKind::ALL
            .iter()
            .map(|&weapon| Mission::of(Subject::Weapon(weapon), Level::Easy).title),
    );
    let count = titles.len();
    titles.sort_unstable();
    titles.dedup();
    assert_eq!(titles.len(), count);
    for lesson in &LESSONS {
        assert_eq!(Lesson::of(lesson.element).unwrap().title, lesson.title);
        assert!(!lesson.title.is_empty() && !lesson.fact.is_empty());
        assert!(!lesson.tasks.is_empty());
        assert!(lesson.tasks[0].palette.contains(&lesson.element));
        for task in lesson.tasks {
            assert!(!task.text.is_empty());
            assert!(!task.palette.is_empty() || task.blast);
            assert!(inside_the_world(task.brush), "{:?}", lesson.element);
            let goal = match task.goal {
                Effect::AtLeast(goal, ..)
                | Effect::AtMost(goal, ..)
                | Effect::Span(goal, _)
                | Effect::Fewer(goal, ..) => goal,
            };
            assert!(inside_the_world(goal), "{:?}", lesson.element);
        }
    }
    assert!(Lesson::of(Material::Fire).is_none());
    assert!(Workshop::new(Material::Empty).is_none());
}

#[test]
fn lessons_start_at_rest() {
    for element in Material::paintable() {
        let first = Workshop::new(element).unwrap();
        let second = Workshop::new(element).unwrap();
        assert!(first.world().is_settled(), "{element:?}");
        assert_eq!(first.world().checksum(), second.world().checksum());
        assert_eq!((first.world().width(), first.world().height()), LESSON_SIZE);
        assert_eq!(first.step(), 0);
    }
}

#[test]
fn nothing_happens_by_itself() {
    for element in Material::paintable() {
        let mut workshop = Workshop::new(element).unwrap();
        for _ in 0..IDLE {
            workshop.tick();
        }
        assert_eq!(workshop.step(), 0, "{element:?}");
        if workshop.lesson().tasks.len() > 1 {
            finish_task(&mut workshop, 4);
            for _ in 0..IDLE {
                workshop.tick();
            }
            assert_eq!(workshop.step(), 1, "{element:?}");
        }
    }
}

#[test]
fn scripted_strokes_finish_every_lesson() {
    for element in Material::paintable() {
        for seed in SEEDS {
            finish_lesson(element, seed, 4);
        }
    }
}

#[test]
fn a_small_or_large_brush_also_works() {
    for element in Material::paintable() {
        for radius in [2, 8] {
            finish_lesson(element, 1, radius);
        }
    }
}

#[test]
fn strokes_stay_in_the_brush_area() {
    for element in Material::paintable() {
        let mut workshop = Workshop::new(element).unwrap();
        let brush = workshop.brush_area();
        assert_eq!(brush, workshop.lesson().tasks[0].brush);
        let outside = (brush.max_x + 5, 100);
        let before = workshop.world().checksum();
        assert_eq!(workshop.paint(outside, outside, 4, Material::Empty), 0);
        assert_eq!(workshop.blast(outside, 6), 0);
        assert_eq!(workshop.world().checksum(), before);
        while !workshop.is_finished() {
            finish_task(&mut workshop, 4);
        }
        assert_eq!(workshop.brush_area(), workshop.world().bounds());
        assert!(workshop.current().is_none());
        assert!(workshop.progress().is_none() && workshop.marks().is_empty());
        assert!(workshop.paint((3, 2), (3, 2), 2, Material::Rock) > 0);
        assert!(workshop.blast((3, 2), 4) > 0);
    }
}

#[test]
fn explosives_only_work_where_the_task_asks_for_them() {
    let mut workshop = Workshop::new(Dirt).unwrap();
    assert_eq!(workshop.blast((60, 90), 6), 0);
    finish_task(&mut workshop, 4);
    assert!(workshop.blast((125, 70), 6) > 0);
}

#[test]
fn progress_grows_to_its_target() {
    for element in Material::paintable() {
        let mut workshop = Workshop::new(element).unwrap();
        while !workshop.is_finished() {
            let step = workshop.step();
            let (done, target) = workshop.progress().unwrap();
            assert!(
                target > 0 && done * 10 <= target,
                "{element:?} {done}/{target}"
            );
            let strokes = script(element).swap_remove(step);
            let mut last = (done, target);
            for ticks in 0..PATIENCE {
                if ticks % AGAIN == 0 {
                    for &stroke in &strokes {
                        draw(&mut workshop, stroke, 4);
                    }
                }
                workshop.tick();
                if workshop.step() != step {
                    break;
                }
                last = workshop.progress().unwrap();
            }
            assert_ne!(workshop.step(), step, "{element:?}");
            assert_eq!(last.0, last.1, "{element:?}");
        }
    }
}

fn reach_task(element: Material, seed: u64, step: usize, radius: i32) -> Workshop {
    let mut workshop = Workshop::seeded(element, seed).unwrap();
    while workshop.step() < step {
        finish_task(&mut workshop, radius);
    }
    workshop
}

fn ticks_to_advance(workshop: &mut Workshop, mut act: impl FnMut(&mut Workshop)) -> Option<u32> {
    let step = workshop.step();
    for ticks in 0..PATIENCE {
        if ticks % AGAIN == 0 {
            act(workshop);
        }
        workshop.tick();
        if workshop.step() != step {
            return Some(ticks + 1);
        }
    }
    None
}

fn doomed_tasks() -> impl Iterator<Item = (Material, usize, Task)> {
    LESSONS.iter().flat_map(|lesson| {
        lesson
            .tasks
            .iter()
            .enumerate()
            .filter(|(_, task)| task.doomed().is_some())
            .map(|(step, &task)| (lesson.element, step, task))
    })
}

#[test]
fn strokes_never_take_what_must_go() {
    for (element, step, task) in doomed_tasks() {
        let mut workshop = reach_task(element, 1, step, 4);
        let doomed = task.doomed().unwrap();
        assert!(!workshop.erases(), "{element:?}");
        let count = |workshop: &Workshop| {
            let bounds = workshop.world().bounds();
            workshop
                .world()
                .count_in_rect(bounds, |found| found == doomed)
        };
        let before = count(&workshop);
        assert!(before > 0, "{element:?}");
        let brush = task.brush;
        for &material in task.palette.iter().chain(&[Material::Empty]) {
            let mut painted = 0;
            for y in (brush.min_y..=brush.max_y).step_by(8) {
                painted += workshop.paint((brush.min_x, y), (brush.max_x, y), 8, material);
            }
            assert_eq!(count(&workshop), before, "{element:?} {material:?}");
            assert_eq!(painted == 0, material == Material::Empty, "{element:?}");
        }
    }
}

#[test]
fn what_must_go_stays_within_reach() {
    for (element, _, task) in doomed_tasks() {
        let (Effect::AtMost(goal, ..) | Effect::Fewer(goal, ..)) = task.goal else {
            panic!("{element:?}");
        };
        assert_eq!(goal.intersect(&task.brush), goal, "{element:?}");
    }
}

#[test]
fn ice_melts_wherever_the_lava_lands() {
    for seed in [1, 2, 3] {
        for radius in [2, 4, 8] {
            for x in [58, 70, 79] {
                for y in [34, 50] {
                    let mut workshop = Workshop::seeded(Ice, seed).unwrap();
                    finish_task(&mut workshop, 4);
                    let ticks = ticks_to_advance(&mut workshop, |workshop| {
                        workshop.paint((x - 4, y), (x + 4, y), radius, Lava);
                    });
                    assert!(
                        ticks.is_some(),
                        "seed {seed} radius {radius} at {x},{y}: {:?}",
                        workshop.progress()
                    );
                }
            }
        }
    }
}

#[test]
fn a_small_block_melts_dab_by_dab() {
    for seed in [1, 2, 3] {
        let mut workshop = Workshop::seeded(Ice, seed).unwrap();
        workshop.paint((62, 60), (77, 60), 4, Ice);
        assert!(ticks_to_advance(&mut workshop, |_| {}).is_some());
        let block = ice(&workshop);
        assert!((200..240).contains(&block), "{block}");
        let mut abscissas = (58..=81).step_by(4).cycle();
        let ticks = ticks_to_advance(&mut workshop, |workshop| {
            let x = abscissas.next().unwrap();
            workshop.paint((x, 50), (x, 50), 2, Lava);
        });
        assert!(
            ticks.is_some(),
            "seed {seed}, block {block}: {:?}",
            workshop.progress()
        );
    }
}

fn ice(workshop: &Workshop) -> u32 {
    workshop
        .world()
        .count_in_rect(area(52, 40, 83, 65), |found| found == Ice)
}

fn wall_face(workshop: &Workshop) -> i32 {
    (100..=111)
        .find(|&x| {
            workshop
                .world()
                .count_in_rect(area(x, 68, x, 83), |found| found == Dirt)
                > 0
        })
        .unwrap_or(111)
}

#[test]
fn a_second_charge_finishes_the_wall() {
    for radius in [2, 4, 8] {
        let mut workshop = Workshop::new(Gunpowder).unwrap();
        let first = ticks_to_advance(&mut workshop, |workshop| {
            if workshop.progress().is_some_and(|(done, _)| done == 0) {
                workshop.paint((93, 78), (97, 78), 4, Gunpowder);
            }
        });
        assert!(first.is_some(), "radius {radius}");
        let ticks = ticks_to_advance(&mut workshop, |workshop| {
            let face = wall_face(workshop);
            draw(
                workshop,
                Fill(area(face - 6, 72, face - 1, 80), Gunpowder),
                radius,
            );
            workshop.paint((face - 4, 60), (face - 2, 60), radius, Lava);
        });
        assert!(
            ticks.is_some(),
            "radius {radius}: {:?}",
            workshop.progress()
        );
    }
}

#[test]
fn the_workshop_offers_only_useful_tools() {
    let offered: [(Material, &[Tools]); 10] = [
        (Rock, &[(&[Rock], true, false)]),
        (Dirt, &[(&[Dirt], true, false), (&[], false, true)]),
        (Sand, &[(&[Sand], true, false), (&[Sand], true, false)]),
        (
            Gunpowder,
            &[
                (&[Gunpowder], true, false),
                (&[Gunpowder, Lava], false, false),
            ],
        ),
        (Wood, &[(&[Wood], true, false), (&[Lava], false, false)]),
        (Ice, &[(&[Ice], true, false), (&[Lava], false, false)]),
        (Water, &[(&[Water], true, false), (&[Water], true, false)]),
        (Oil, &[(&[Oil], true, false), (&[Lava], false, false)]),
        (
            Lava,
            &[(&[Lava], false, false), (&[Lava, Water], true, false)],
        ),
        (Acid, &[(&[Acid], true, false)]),
    ];
    let elements: Vec<Material> = Material::paintable().collect();
    for (element, tasks) in offered {
        let mut workshop = Workshop::new(element).unwrap();
        for &(palette, erases, blasts) in tasks {
            assert_eq!(workshop.palette(), palette, "{element:?}");
            assert_eq!(
                (workshop.erases(), workshop.blasts()),
                (erases, blasts),
                "{element:?}"
            );
            assert!(!palette.is_empty() || blasts);
            finish_task(&mut workshop, 4);
        }
        assert!(workshop.is_finished(), "{element:?}");
        assert_eq!(workshop.palette(), elements);
        assert!(workshop.erases() && workshop.blasts());
    }
}

#[test]
fn a_free_workshop_keeps_the_scene_with_every_task_behind() {
    for element in Material::paintable() {
        let fresh = Workshop::new(element).unwrap();
        let free = Workshop::free(element).unwrap();
        assert!(free.is_finished(), "{element:?}");
        assert_eq!(free.step(), fresh.lesson().tasks.len());
        assert_eq!(free.world().checksum(), fresh.world().checksum());
        assert!(free.marks().is_empty());
        assert!(free.erases() && free.blasts());
    }
    assert!(Workshop::free(Material::Empty).is_none());
}

#[test]
fn the_marks_show_where_to_draw_then_where_it_counts() {
    for element in Material::paintable() {
        let mut workshop = Workshop::new(element).unwrap();
        while let Some(task) = workshop.current() {
            let kind = if task.palette.is_empty() {
                MarkKind::Blast
            } else {
                MarkKind::Brush
            };
            let (Effect::AtLeast(work, ..)
            | Effect::AtMost(work, ..)
            | Effect::Span(work, _)
            | Effect::Fewer(work, ..)) = task.goal;
            assert_eq!(
                workshop.marks(),
                [
                    Mark {
                        area: task.brush,
                        kind
                    },
                    Mark {
                        area: work,
                        kind: MarkKind::Work
                    },
                ],
                "{element:?}"
            );
            finish_task(&mut workshop, 4);
        }
        assert!(workshop.marks().is_empty(), "{element:?}");
    }
}

#[test]
fn a_blast_leaves_no_event_behind() {
    let mut workshop = Workshop::free(Dirt).unwrap();
    assert!(workshop.blast((120, 95), 12) > 0);
    assert!(workshop.world_mut().drain_events().is_empty());
}
