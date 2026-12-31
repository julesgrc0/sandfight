use crate::brush::Tool;
use crate::camera::Camera;
use crate::hint_bulb::{HintBubble, Hinting, hint_bubble, hint_cap_width};
use crate::hints::Cap;
use crate::hints::Device;
use crate::layout::Rect;
use crate::menu_plan::MenuMetrics;
use crate::mission_framing::TextMetrics;
use crate::mission_layout::{HintChip, MissionPanel, PanelContent, mission_panel};
use crate::safe_layout::SafeScreen;
use sf_game::tutorial::{LESSONS, Lesson, Task, Workshop};
use sf_lang::tr;
use sf_sim::Material;

pub const SCENE: (i32, i32) = (180, 98);
pub const SCENE_CENTER: (f32, f32) = (90.0, 57.0);
pub const UNTITLED_BELOW: i32 = 240;
pub const SAMPLE: i32 = 12;

const MARGIN: i32 = 3;
const PADDING: i32 = 4;
const NAME_PAD: i32 = 5;
const NAME_GAP: i32 = 4;
const COMPACT_BELOW: i32 = 240;
const ERASER_TITLE: &str = "Gomme";
const ERASER_TEXT: &str = "Efface les éléments";
const BLAST_TITLE: &str = "Explosif";
const BLAST_TEXT: &str = "Creuse un cratère";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LessonTools {
    pub elements: usize,
    pub erase: bool,
    pub blast: bool,
}

impl LessonTools {
    pub fn of(workshop: &Workshop) -> LessonTools {
        LessonTools {
            elements: workshop.palette().len(),
            erase: workshop.erases(),
            blast: workshop.blasts(),
        }
    }

    pub fn buttons(&self) -> usize {
        self.elements + usize::from(self.erase) + usize::from(self.blast) + 2
    }
}

pub fn shown_task(workshop: &Workshop, free: bool) -> Option<&'static Task> {
    if free {
        return None;
    }
    let tasks = workshop.lesson().tasks;
    tasks.get(workshop.step().min(tasks.len() - 1))
}

impl From<&Task> for LessonTools {
    fn from(task: &Task) -> LessonTools {
        LessonTools {
            elements: task.palette.len(),
            erase: task.doomed().is_none(),
            blast: task.blast,
        }
    }
}

pub fn shown_tools(workshop: &Workshop, free: bool) -> LessonTools {
    shown_task(workshop, free).map_or_else(|| LessonTools::of(workshop), LessonTools::from)
}

pub fn lesson_hint(tool: Tool, device: Device) -> &'static str {
    match (tool, device) {
        (Tool::Explode, Device::Keyboard) => tr("Cliquer pour exploser"),
        (Tool::Explode, Device::Touch) => tr("Toucher pour exploser"),
        (Tool::Explode, Device::Gamepad) => tr("Appuyer pour exploser"),
        (_, Device::Touch) => tr("Glisser pour dessiner"),
        (_, Device::Keyboard | Device::Gamepad) => tr("Maintenir pour dessiner"),
    }
}

pub fn reserved_buttons(lesson: &Lesson, tools: &LessonTools, free: bool) -> usize {
    if free {
        return tools.buttons();
    }
    lesson
        .tasks
        .iter()
        .map(|task| LessonTools::from(task).buttons())
        .max()
        .unwrap_or(0)
}

pub fn opening_tool(palette: &[Material]) -> Tool {
    palette
        .last()
        .map_or(Tool::Explode, |&element| Tool::Paint(element))
}

pub fn tool_text(tool: Tool) -> (&'static str, &'static str) {
    match tool {
        Tool::Paint(element) => (
            tr(element.props().name_fr),
            Lesson::of(element).map_or("", |lesson| tr(lesson.fact)),
        ),
        Tool::Erase => (tr(ERASER_TITLE), tr(ERASER_TEXT)),
        Tool::Explode => (tr(BLAST_TITLE), tr(BLAST_TEXT)),
    }
}

pub fn free_objective(tool: Tool, titled: bool) -> &'static str {
    let (name, fact) = tool_text(tool);
    if titled { fact } else { name }
}

fn covered(chips: &[HintChip], marks: &[Rect]) -> i64 {
    let shared = |from: i32, length: i32, other: i32, wide: i32| {
        i64::from(((from + length).min(other + wide) - from.max(other)).max(0))
    };
    chips
        .iter()
        .flat_map(|chip| marks.iter().map(move |mark| (chip.frame, mark)))
        .map(|(frame, mark)| {
            shared(frame.x, frame.w, mark.x, mark.w) * shared(frame.y, frame.h, mark.y, mark.h)
        })
        .sum()
}

pub fn hint_zone(stage: &Rect, drawing: &Rect, inset: i32) -> Rect {
    let top = stage.y.max(drawing.y);
    let bottom = (stage.y + stage.h).min(drawing.y + drawing.h) - inset;
    Rect {
        x: stage.x + inset,
        y: top,
        w: (stage.w - 2 * inset).max(1),
        h: (bottom - top).max(0),
    }
}

pub fn hint_place(chips: Vec<HintChip>, top: i32, marks: &[Rect]) -> Vec<HintChip> {
    let low = covered(&chips, marks);
    let Some(first) = chips.iter().map(|chip| chip.frame.y).min() else {
        return chips;
    };
    if low == 0 {
        return chips;
    }
    let raised: Vec<HintChip> = chips
        .iter()
        .map(|chip| chip.shifted(0, top - first))
        .collect();
    if covered(&raised, marks) < low {
        raised
    } else {
        chips
    }
}

pub fn lesson_content(lesson: &Lesson, free: bool, text: &TextMetrics) -> PanelContent {
    let widest = |lines: &mut dyn Iterator<Item = &'static str>| {
        lines.map(|line| (text.measure)(line)).max().unwrap_or(0)
    };
    if free {
        let tools = || {
            LESSONS
                .iter()
                .map(|lesson| Tool::Paint(lesson.element))
                .chain([Tool::Erase, Tool::Explode])
                .map(tool_text)
        };
        return PanelContent {
            widest_objective: widest(&mut tools().map(|(_, fact)| fact)),
            title_width: widest(&mut tools().map(|(title, _)| title)),
            steps: 0,
            measured: false,
            status_width: 0,
            short_width: 0,
            tap: false,
            starred: false,
            untitled: false,
            hint: None,
        };
    }
    PanelContent {
        widest_objective: widest(&mut lesson.tasks.iter().map(|task| tr(task.text))),
        title_width: (text.measure)(tr(lesson.title)),
        steps: lesson.tasks.len(),
        measured: true,
        status_width: 0,
        short_width: 0,
        tap: false,
        starred: false,
        untitled: false,
        hint: None,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LessonBar {
    pub frame: Rect,
    pub buttons: Vec<Rect>,
    pub stage: Rect,
    pub named: bool,
}

pub fn lesson_bar(
    safe: &SafeScreen,
    metrics: &MenuMetrics,
    head: &Rect,
    tools: &LessonTools,
    reserved: usize,
    name_width: i32,
) -> LessonBar {
    let scale = safe.scale;
    let inward = |from: i32, length: i32| {
        let start = (from + scale - 1) / scale;
        (start, (from + length) / scale - start)
    };
    let ((x, w), (y, h)) = (
        inward(safe.area.x, safe.area.w),
        inward(safe.area.y, safe.area.h),
    );
    let area = Rect { x, y, w, h };
    let (button, gap) = (metrics.button(), metrics.gap());
    let top = (head.y + head.h + scale - 1) / scale + MARGIN;
    let count = tools.buttons() as i32;
    let reserved = (reserved as i32).max(count);
    let fitting = |room: i32| ((room - 2 * PADDING + gap) / (button + gap)).max(1);
    let lines = |total: i32, per: i32| (total + per - 1) / per;
    let span = |cells: i32| cells * button + (cells - 1) * gap;
    let columns = area.h < COMPACT_BELOW && area.w > area.h;
    let (frame, buttons, stage, named) = if columns {
        let space = area.y + area.h - MARGIN - top;
        let per = fitting(space);
        let place = span(lines(reserved, per)) + 2 * PADDING;
        let place_x = area.x + area.w - MARGIN - place;
        let w = span(lines(count, per)) + 2 * PADDING;
        let h = span(count.min(per)) + 2 * PADDING;
        let frame = Rect {
            x: place_x + (place - w) / 2,
            y: top + (space - h) / 2,
            w,
            h,
        };
        let buttons = (0..count)
            .map(|index| Rect {
                x: frame.x + PADDING + index / per * (button + gap),
                y: frame.y + PADDING + index % per * (button + gap),
                w: button,
                h: button,
            })
            .collect::<Vec<_>>();
        let stage = Rect {
            x: area.x,
            y: top,
            w: place_x - MARGIN - area.x,
            h: area.y + area.h - top,
        };
        (frame, buttons, stage, false)
    } else {
        let room = area.w - 2 * MARGIN;
        let per = fitting(room);
        let place = span(lines(reserved, per)) + 2 * PADDING;
        let place_y = area.y + area.h - MARGIN - place;
        let wide = 2 * NAME_PAD + SAMPLE + NAME_GAP + (name_width + scale - 1) / scale;
        let widths = |named: bool| {
            (0..count).map(move |index| {
                if named && (index as usize) < tools.elements {
                    wide
                } else {
                    button
                }
            })
        };
        let across = |row: &[i32]| row.iter().sum::<i32>() + (row.len() as i32 - 1) * gap;
        let all: Vec<i32> = widths(true).collect();
        let named = across(&all) <= room - 2 * PADDING;
        let rows: Vec<Vec<i32>> = if named {
            vec![all]
        } else {
            widths(false)
                .collect::<Vec<_>>()
                .chunks(per as usize)
                .map(<[i32]>::to_vec)
                .collect()
        };
        let w = rows.iter().map(|row| across(row)).max().unwrap_or(0) + 2 * PADDING;
        let h = span(rows.len() as i32) + 2 * PADDING;
        let frame = Rect {
            x: area.x + (area.w - w) / 2,
            y: place_y + (place - h) / 2,
            w,
            h,
        };
        let mut buttons = Vec::new();
        for (line, row) in rows.iter().enumerate() {
            let mut x = area.x + (area.w - across(row)) / 2;
            for &w in row {
                buttons.push(Rect {
                    x,
                    y: frame.y + PADDING + line as i32 * (button + gap),
                    w,
                    h: button,
                });
                x += w + gap;
            }
        }
        let stage = Rect {
            x: area.x,
            y: top,
            w: area.w,
            h: place_y - MARGIN - top,
        };
        (frame, buttons, stage, named)
    };
    LessonBar {
        frame: frame.scaled(scale),
        buttons: buttons.into_iter().map(|rect| rect.scaled(scale)).collect(),
        stage: stage.scaled(scale),
        named,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LessonScreen {
    pub panel: MissionPanel,
    pub bubble: Option<HintBubble>,
    pub bar: LessonBar,
}

pub fn lesson_screen(
    safe: &SafeScreen,
    metrics: &MenuMetrics,
    lesson: &Lesson,
    tools: &LessonTools,
    free: bool,
    text: &TextMetrics,
    (hinting, cap): (Hinting, Option<&Cap>),
) -> LessonScreen {
    let hinted = !hinting.text.is_empty();
    let panel = mission_panel(
        safe,
        PanelContent {
            hint: hinted.then(|| hint_cap_width(cap, text)),
            tap: metrics.coarse,
            untitled: safe.area.h / safe.scale < UNTITLED_BELOW,
            ..lesson_content(lesson, free, text)
        },
    );
    let bubble =
        (hinted && hinting.open).then(|| hint_bubble(&safe.area, &panel.frame, hinting.text, text));
    let head = bubble.as_ref().map_or(panel.frame, |bubble| bubble.frame);
    let name_width = LESSONS
        .iter()
        .map(|lesson| (text.measure)(tr(lesson.element.props().name_fr)))
        .max()
        .unwrap_or(0);
    let reserved = reserved_buttons(lesson, tools, free);
    let bar = lesson_bar(safe, metrics, &head, tools, reserved, name_width);
    LessonScreen { panel, bubble, bar }
}

pub fn stage_level(stage: &Rect) -> i32 {
    Camera::fit_level(SCENE, (stage.w, stage.h))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{Insets, Rect, ui_scale};
    use crate::safe_layout::{SafeScreen, layout_cases as cases, within};
    use sf_assets::Font;
    use sf_game::tutorial::{LESSONS, Lesson, Workshop};

    fn screens_of(
        screen: (i32, i32),
        insets: Insets,
        coarse: bool,
        element: sf_sim::Material,
        free: bool,
    ) -> Vec<(SafeScreen, LessonScreen)> {
        let font = Font::load();
        let scale = ui_scale(screen, coarse);
        let measure =
            |line: &str| line.chars().map(|ch| font.advance(ch) as i32).sum::<i32>() * scale;
        let text = TextMetrics {
            scale,
            line: font.height() as i32 * scale,
            measure: &measure,
        };
        let metrics = MenuMetrics { scale, coarse };
        let safe = SafeScreen::new(screen, insets, scale);
        let lesson = Lesson::of(element).unwrap();
        let tools: Vec<LessonTools> = if free {
            vec![LessonTools::of(&Workshop::free(element).unwrap())]
        } else {
            lesson.tasks.iter().map(LessonTools::from).collect()
        };
        tools
            .iter()
            .map(|tools| {
                let found = lesson_screen(
                    &safe,
                    &metrics,
                    lesson,
                    tools,
                    free,
                    &text,
                    (Hinting::default(), None),
                );
                (safe, found)
            })
            .collect()
    }

    fn level_of(screen: (i32, i32), insets: Insets, coarse: bool, free: bool) -> Vec<i32> {
        LESSONS
            .iter()
            .flat_map(|lesson| screens_of(screen, insets, coarse, lesson.element, free))
            .map(|(_, lesson)| stage_level(&lesson.bar.stage))
            .collect()
    }

    #[test]
    fn nothing_overlaps_nor_leaves_the_safe_area() {
        for (screen, insets, coarse) in cases() {
            for lesson in &LESSONS {
                for free in [false, true] {
                    for (safe, found) in screens_of(screen, insets, coarse, lesson.element, free) {
                        let what = format!("{screen:?} {insets:?} {:?} {free}", lesson.element);
                        let LessonScreen { panel, bar, .. } = found;
                        for part in [panel.frame, bar.frame, bar.stage] {
                            assert!(within(&part, &safe.area), "{what} {part:?}");
                        }
                        assert!(bar.stage.w > 0 && bar.stage.h > 0, "{what}");
                        assert!(!panel.frame.intersects(&bar.frame), "{what}");
                        assert!(!panel.frame.intersects(&bar.stage), "{what}");
                        assert!(!bar.frame.intersects(&bar.stage), "{what}");
                        for (index, button) in bar.buttons.iter().enumerate() {
                            assert!(within(button, &bar.frame), "{what} {button:?}");
                            for other in &bar.buttons[index + 1..] {
                                assert!(!button.intersects(other), "{what}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn an_open_hint_stays_clear_of_the_stage_and_the_bar() {
        let font = Font::load();
        for (screen, insets, coarse) in cases() {
            let scale = ui_scale(screen, coarse);
            let measure =
                |line: &str| line.chars().map(|ch| font.advance(ch) as i32).sum::<i32>() * scale;
            let text = TextMetrics {
                scale,
                line: font.height() as i32 * scale,
                measure: &measure,
            };
            let metrics = MenuMetrics { scale, coarse };
            let safe = SafeScreen::new(screen, insets, scale);
            let lesson = Lesson::of(Material::Rock).unwrap();
            let task = &lesson.tasks[0];
            let tools = LessonTools::from(task);
            let hinting = Hinting {
                text: task.hint,
                open: true,
            };
            let found = lesson_screen(
                &safe,
                &metrics,
                lesson,
                &tools,
                false,
                &text,
                (hinting, None),
            );
            let bubble = found.bubble.expect("bubble").frame;
            assert!(within(&bubble, &safe.area), "{screen:?} {insets:?}");
            for part in [found.panel.frame, found.bar.frame, found.bar.stage] {
                assert!(!bubble.intersects(&part), "{screen:?} {insets:?} {part:?}");
            }
            assert!(found.bar.stage.w > 0 && found.bar.stage.h > 0, "{screen:?}");
        }
    }

    #[test]
    fn the_stage_does_not_move_from_one_task_to_the_next() {
        for (screen, insets, coarse) in cases() {
            for lesson in &LESSONS {
                let found = screens_of(screen, insets, coarse, lesson.element, false);
                for (_, task) in &found {
                    assert_eq!(
                        task.bar.stage, found[0].1.bar.stage,
                        "{screen:?} {insets:?}"
                    );
                    assert_eq!(task.panel.frame, found[0].1.panel.frame);
                }
            }
        }
    }

    #[test]
    fn the_scene_is_as_large_as_promised() {
        let mut short = Vec::new();
        for (screen, insets, coarse) in cases() {
            let sides = insets.left > 0 || insets.right > 0;
            for free in [false, true] {
                let small = screen == (320, 568) || (free && screen == (667, 375) && sides);
                let wide = screen == (844, 390) || screen == (932, 430);
                let large = !free && (screen == (1280, 720) || screen == (1024, 768));
                let least = if small {
                    1
                } else if large {
                    5
                } else if !free && wide {
                    3
                } else {
                    2
                };
                let found = level_of(screen, insets, coarse, free)
                    .into_iter()
                    .min()
                    .unwrap();
                if found < least {
                    short.push((screen, insets, coarse, free, found, least));
                }
            }
        }
        assert!(short.is_empty(), "{short:#?}");
    }

    #[test]
    fn every_task_opens_with_its_last_element_or_the_explosive() {
        let held: Vec<Vec<Tool>> = LESSONS
            .iter()
            .map(|lesson| {
                lesson
                    .tasks
                    .iter()
                    .map(|task| opening_tool(task.palette))
                    .collect()
            })
            .collect();
        use Material::*;
        use Tool::{Explode, Paint};
        assert_eq!(
            held,
            [
                vec![Paint(Rock)],
                vec![Paint(Dirt), Explode],
                vec![Paint(Sand), Paint(Sand)],
                vec![Paint(Gunpowder), Paint(Lava)],
                vec![Paint(Wood), Paint(Lava)],
                vec![Paint(Ice), Paint(Lava)],
                vec![Paint(Water), Paint(Water)],
                vec![Paint(Oil), Paint(Lava)],
                vec![Paint(Lava), Paint(Water)],
                vec![Paint(Acid)],
            ]
        );
    }

    fn chip_at(y: i32) -> HintChip {
        let frame = Rect {
            x: 100,
            y,
            w: 80,
            h: 20,
        };
        HintChip {
            frame,
            caps: vec![frame.shifted(2, 2)],
            label: frame.shifted(30, 0),
        }
    }

    fn goal(y: i32, h: i32) -> Rect {
        Rect {
            x: 120,
            y,
            w: 20,
            h,
        }
    }

    #[test]
    fn a_hint_stays_inside_the_drawing_with_a_margin() {
        let stage = Rect {
            x: 0,
            y: 80,
            w: 640,
            h: 572,
        };
        for drawing in [
            Rect {
                x: 190,
                y: 87,
                w: 900,
                h: 550,
            },
            Rect {
                x: -40,
                y: 40,
                w: 900,
                h: 700,
            },
        ] {
            let zone = hint_zone(&stage, &drawing, 10);
            let bottom = zone.y + zone.h;
            assert_eq!(bottom, (drawing.y + drawing.h).min(stage.y + stage.h) - 10);
            assert!(zone.y >= drawing.y && zone.y >= stage.y);
            assert_eq!((zone.x, zone.w), (10, 620));
        }
    }

    #[test]
    fn a_hint_stays_at_the_bottom_when_no_mark_is_under_it() {
        let placed = hint_place(vec![chip_at(300)], 10, &[goal(100, 50)]);
        assert_eq!(placed, [chip_at(300)]);
    }

    #[test]
    fn a_hint_over_the_goal_moves_to_a_free_top() {
        let placed = hint_place(vec![chip_at(300)], 10, &[goal(290, 30)]);
        assert_eq!(placed, [chip_at(10)]);
    }

    #[test]
    fn a_hint_covering_as_much_at_both_ends_stays_at_the_bottom() {
        let placed = hint_place(vec![chip_at(300)], 10, &[goal(10, 20), goal(300, 20)]);
        assert_eq!(placed, [chip_at(300)]);
    }

    #[test]
    fn an_untitled_free_panel_names_the_tool_in_hand() {
        let sand = Tool::Paint(Material::Sand);
        assert_eq!(free_objective(sand, false), "Sable");
        assert_eq!(free_objective(Tool::Erase, false), "Gomme");
        assert_eq!(free_objective(Tool::Explode, false), "Explosif");
        assert_eq!(free_objective(Tool::Erase, true), tool_text(Tool::Erase).1);
    }
}
