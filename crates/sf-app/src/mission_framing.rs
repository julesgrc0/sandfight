use crate::fit::fit_text;
use crate::hint_bulb::{HintBubble, Hinting, hint_bubble, hint_cap, hint_cap_width};
use crate::hints::{Cap, Controls, Hint};
use crate::layout::Rect;
use crate::mission_layout::{
    ChipSize, MissionPanel, PanelContent, cap_width, clear_rects, hint_chips, hint_zone,
    mission_panel,
};
use crate::safe_layout::SafeScreen;
use crate::stage_camera::{StageView, stage_view};
use crate::touch::{PadControl, PadLayout, PadPart, PadParts};
use crate::tutorial::{limit_text, mission_status};
use sf_game::tutorial::{Course, Goal, Level, MAX_STARS, Mission};
use sf_lang::tr;

const HIGHEST_LOWEST_LEVEL: i32 = 3;
const LABEL_LINES: usize = 2;

pub struct TextMetrics<'a> {
    pub scale: i32,
    pub line: i32,
    pub measure: &'a dyn Fn(&str) -> i32,
}

pub struct MissionFraming {
    pub panel: MissionPanel,
    pub bubble: Option<HintBubble>,
    pub safe: SafeScreen,
    pub zone: Rect,
    pub wrap: bool,
    pub clear: Vec<Rect>,
    pub view: StageView,
}

pub fn mission_parts(allowed: PadParts) -> PadParts {
    allowed
        .without(PadPart::Button(PadControl::Triangle))
        .without(PadPart::Button(PadControl::Chat))
}

pub fn current_step(course: &Course) -> usize {
    course.step().min(course.mission().steps.len() - 1)
}

pub fn panel_content(
    mission: &Mission,
    level: Level,
    pausable: bool,
    text: &TextMetrics,
) -> PanelContent {
    let ammo = u8::try_from(mission.ammo).ok();
    PanelContent {
        status_width: [2, MAX_STARS]
            .into_iter()
            .filter_map(|stars| limit_text(mission.par, stars))
            .chain([mission_status(level, ammo, mission.turns)])
            .map(|status| (text.measure)(&status))
            .max()
            .unwrap_or(0),
        widest_objective: mission
            .steps
            .iter()
            .map(|step| (text.measure)(tr(step.text)))
            .max()
            .unwrap_or(0),
        title_width: (text.measure)(tr(mission.title)),
        steps: mission.steps.len(),
        measured: mission
            .steps
            .iter()
            .any(|step| matches!(step.goal, Goal::Destroy | Goal::AtLeast(..))),
        pausable,
        starred: true,
        hint: None,
    }
}

pub fn chip_size(hint: &Hint, room: Option<i32>, text: &TextMetrics) -> ChipSize {
    let square = cap_width(0, text.scale);
    let caps = hint
        .caps
        .iter()
        .map(|cap| match cap {
            Cap::Text(name) => cap_width((text.measure)(name), text.scale),
            Cap::Icon(_) | Cap::Dpad(_) | Cap::Button(_) => square,
        })
        .collect();
    let fitted = fit_text(
        hint.label,
        room.unwrap_or(i32::MAX),
        LABEL_LINES,
        text.measure,
    );
    let width = fitted
        .lines()
        .map(|line| (text.measure)(line))
        .max()
        .unwrap_or(0);
    ChipSize {
        caps,
        label: (width, fitted.line_count() as i32 * text.line),
    }
}

pub fn wrapped_size(hint: &Hint, width: i32, text: &TextMetrics) -> ChipSize {
    let single = chip_size(hint, None, text);
    let room = width - (single.width(text.scale) - single.label.0);
    chip_size(hint, Some(room.max(1)), text)
}

pub fn mission_framing(
    base: SafeScreen,
    course: &Course,
    touch: Option<PadParts>,
    controls: &Controls,
    text: &TextMetrics,
    hinting: Hinting,
) -> MissionFraming {
    let scale = base.scale;
    let cap = hint_cap(controls);
    let panel = mission_panel(
        &base,
        PanelContent {
            hint: (!hinting.text.is_empty()).then(|| hint_cap_width(cap.as_ref(), text)),
            ..panel_content(course.mission(), course.level(), touch.is_none(), text)
        },
    );
    let bubble = (hinting.open && !hinting.text.is_empty())
        .then(|| hint_bubble(&base.area, &panel.frame, hinting.text, text));
    let covered = bubble.as_ref().map_or(panel.frame, |bubble| bubble.frame);
    let bottom = covered.y + covered.h;
    let safe = base.under_panel(bottom);
    let pad: Option<PadLayout> = touch.map(|parts| {
        let mut pad = safe.pad();
        pad.shown = mission_parts(parts);
        pad
    });
    let weapon = course.game().selected_weapon();
    let every: Vec<Hint> = course.mission().steps[current_step(course)]
        .tips
        .iter()
        .map(|tip| controls.hint(*tip, weapon))
        .collect();
    let mut sizes: Vec<ChipSize> = every
        .iter()
        .map(|hint| chip_size(hint, None, text))
        .collect();
    let widest = sizes
        .iter()
        .map(|size| size.width(scale))
        .max()
        .unwrap_or(0);
    let zone = hint_zone(&safe, pad.as_ref(), widest);
    let wrap = widest > zone.w;
    if wrap {
        sizes = every
            .iter()
            .map(|hint| wrapped_size(hint, zone.w, text))
            .collect();
    }
    let band = hint_chips(&zone, scale, &sizes)
        .iter()
        .map(|chip| chip.frame.y)
        .min()
        .unwrap_or(zone.y + zone.h);
    let clear = clear_rects(&safe, pad.as_ref(), bottom, band);
    let center = course.pupil().center();
    let view = stage_view(
        course.stage(),
        (center.x as f32, center.y as f32),
        safe.screen,
        &clear,
        scale.min(HIGHEST_LOWEST_LEVEL),
    );
    MissionFraming {
        panel,
        bubble,
        safe,
        zone,
        wrap,
        clear,
        view,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::keep_in_view;
    use crate::battle_view::{hp_label_rect, outlined};
    use crate::bindings::Bindings;
    use crate::camera::Camera;
    use crate::gamepad::PadBindings;
    use crate::hints::Device;
    use crate::key_names::KeyNames;
    use crate::layout::{Insets, ui_scale};
    use crate::mission_layout::{
        BOB, MARK_GAP, MARK_ICON, MARK_MARGIN, mark_rect, mark_slot, shared_frames, target_frame,
    };
    use crate::setup_layout::TEST_SCREENS;
    use crate::stage_camera::{chosen_room, core_of};
    use crate::widget_style::border;
    use sf_assets::{Catalog, Font, SpriteId};
    use sf_game::Unit;
    use sf_game::WeaponKind;
    use sf_game::tutorial::{MarkKind, Subject};

    const LABEL_GAP: i32 = 2;

    #[test]
    fn every_mission_keeps_its_core_in_sight_when_it_fits() {
        let font = Font::load();
        let (keys, names, pad) = (
            Bindings::default(),
            KeyNames::default(),
            PadBindings::default(),
        );
        let mut checked = 0;
        let mut hidden = Vec::new();
        for (screen, coarse) in TEST_SCREENS {
            let scale = ui_scale(screen, coarse);
            let measure =
                |line: &str| line.chars().map(|ch| font.advance(ch) as i32).sum::<i32>() * scale;
            let text = TextMetrics {
                scale,
                line: font.height() as i32 * scale,
                measure: &measure,
            };
            for touch in [None, Some(PadParts::ALL)] {
                let controls = Controls {
                    device: if touch.is_some() {
                        Device::Touch
                    } else {
                        Device::Keyboard
                    },
                    keys: &keys,
                    names: &names,
                    pad: &pad,
                };
                for weapon in WeaponKind::ALL {
                    let course = Course::new(Subject::Weapon(weapon), Level::Easy);
                    let base = SafeScreen::new(screen, Insets::default(), scale);
                    let framing =
                        mission_framing(base, &course, touch, &controls, &text, Hinting::default());
                    let center = course.pupil().center();
                    let core = core_of(course.stage(), (center.x as f32, center.y as f32));
                    let (fitting, room) = chosen_room(core, &framing.clear, screen);
                    let view = framing.view;
                    if fitting < view.level {
                        continue;
                    }
                    checked += 1;
                    let grid = course.game().settings().grid_size();
                    let mut camera = Camera::at(view.level as f32, view.center);
                    let reach = view.reach(grid, camera.zoom);
                    keep_in_view(&mut camera, reach, screen, true);
                    let from = camera.cell_to_screen((core.min_x, core.min_y), screen);
                    let to = camera.cell_to_screen((core.max_x + 1, core.max_y + 1), screen);
                    let slack = view.level;
                    let inside = from.0 >= room.x - slack
                        && from.1 >= room.y - slack
                        && to.0 <= room.x + room.w + slack
                        && to.1 <= room.y + room.h + slack;
                    if !inside {
                        hidden.push((screen, touch.is_some(), weapon, room, from, to));
                    }
                }
            }
        }
        assert!(checked > 300, "{checked}");
        assert!(hidden.is_empty(), "{}: {hidden:#?}", hidden.len());
    }

    const DRAFT_HINT: &str = "Montez le canon à mi-hauteur puis maintenez Tirer : le vent pousse la roquette vers la droite, visez à gauche.";

    #[test]
    fn an_open_hint_leaves_the_core_in_sight_and_the_pad_clear() {
        let font = Font::load();
        let (keys, names, pad) = (
            Bindings::default(),
            KeyNames::default(),
            PadBindings::default(),
        );
        let mut hidden = Vec::new();
        for (screen, coarse) in TEST_SCREENS {
            let scale = ui_scale(screen, coarse);
            let measure =
                |line: &str| line.chars().map(|ch| font.advance(ch) as i32).sum::<i32>() * scale;
            let text = TextMetrics {
                scale,
                line: font.height() as i32 * scale,
                measure: &measure,
            };
            let touch = coarse.then_some(PadParts::ALL);
            let controls = Controls {
                device: if coarse {
                    Device::Touch
                } else {
                    Device::Keyboard
                },
                keys: &keys,
                names: &names,
                pad: &pad,
            };
            for weapon in WeaponKind::ALL {
                let course = Course::new(Subject::Weapon(weapon), Level::Easy);
                let base = SafeScreen::new(screen, Insets::default(), scale);
                let hinting = Hinting {
                    text: DRAFT_HINT,
                    open: true,
                };
                let framing = mission_framing(base, &course, touch, &controls, &text, hinting);
                let bubble = framing.bubble.as_ref().expect("bubble").frame;
                assert!(framing.clear.iter().all(|room| !room.intersects(&bubble)));
                if let Some(parts) = touch {
                    let mut pad = framing.safe.pad();
                    pad.shown = mission_parts(parts);
                    for (part, rect) in pad.parts() {
                        assert!(!rect.intersects(&bubble), "{screen:?} {part:?}");
                    }
                }
                let center = course.pupil().center();
                let core = core_of(course.stage(), (center.x as f32, center.y as f32));
                let (fitting, room) = chosen_room(core, &framing.clear, screen);
                let view = framing.view;
                if fitting < view.level {
                    continue;
                }
                let grid = course.game().settings().grid_size();
                let mut camera = Camera::at(view.level as f32, view.center);
                let reach = view.reach(grid, camera.zoom);
                keep_in_view(&mut camera, reach, screen, true);
                let from = camera.cell_to_screen((core.min_x, core.min_y), screen);
                let to = camera.cell_to_screen((core.max_x + 1, core.max_y + 1), screen);
                let slack = view.level;
                if from.0 < room.x - slack
                    || from.1 < room.y - slack
                    || to.0 > room.x + room.w + slack
                    || to.1 > room.y + room.h + slack
                {
                    hidden.push((screen, weapon, room, from, to));
                }
            }
        }
        assert!(hidden.is_empty(), "{}: {hidden:#?}", hidden.len());
    }

    struct Framed<'a> {
        screen: (i32, i32),
        scale: i32,
        touched: bool,
        weapon: WeaponKind,
        course: &'a Course,
        framing: &'a MissionFraming,
        camera: &'a Camera,
        font: &'a Font,
        catalog: &'a Catalog,
    }

    impl Framed<'_> {
        fn health_label(&self, unit: &Unit, lifted: bool) -> Rect {
            let sprite = self.catalog.sprite(SpriteId::UnitIdle);
            let (width, height) = (sprite.width as i32, sprite.height as i32);
            let canopy = self.catalog.sprite(SpriteId::Parachute).height as i32;
            let zoom = self.camera.zoom;
            let body = unit.rect();
            let center_x = (body.min_x + body.max_x + 1) / 2;
            let origin = self
                .camera
                .cell_to_screen((center_x - width / 2, body.max_y + 1 - height), self.screen);
            let written = unit
                .hp
                .to_string()
                .chars()
                .map(|ch| self.font.advance(ch) as i32)
                .sum::<i32>();
            outlined(
                hp_label_rect(
                    origin,
                    (width as f32 * zoom).round() as i32,
                    lifted.then_some(origin.1 - (canopy as f32 * zoom).round() as i32),
                    (written * self.scale, self.font.height() as i32 * self.scale),
                    zoom.round() as i32,
                ),
                self.scale,
            )
        }
    }

    fn on_every_framed_mission(mut visit: impl FnMut(Framed)) {
        let font = Font::load();
        let catalog = Catalog::load();
        let (keys, names, pad) = (
            Bindings::default(),
            KeyNames::default(),
            PadBindings::default(),
        );
        for (screen, coarse) in TEST_SCREENS {
            let scale = ui_scale(screen, coarse);
            let measure =
                |line: &str| line.chars().map(|ch| font.advance(ch) as i32).sum::<i32>() * scale;
            let text = TextMetrics {
                scale,
                line: font.height() as i32 * scale,
                measure: &measure,
            };
            for touch in [None, Some(PadParts::ALL)] {
                let controls = Controls {
                    device: if touch.is_some() {
                        Device::Touch
                    } else {
                        Device::Keyboard
                    },
                    keys: &keys,
                    names: &names,
                    pad: &pad,
                };
                for weapon in WeaponKind::ALL {
                    let course = Course::new(Subject::Weapon(weapon), Level::Easy);
                    let base = SafeScreen::new(screen, Insets::default(), scale);
                    let framing =
                        mission_framing(base, &course, touch, &controls, &text, Hinting::default());
                    let view = framing.view;
                    let grid = course.game().settings().grid_size();
                    let mut camera = Camera::at(view.level as f32, view.center);
                    let reach = view.reach(grid, camera.zoom);
                    keep_in_view(&mut camera, reach, screen, true);
                    visit(Framed {
                        screen,
                        scale,
                        touched: touch.is_some(),
                        weapon,
                        course: &course,
                        framing: &framing,
                        camera: &camera,
                        font: &font,
                        catalog: &catalog,
                    });
                }
            }
        }
    }

    #[test]
    fn health_labels_of_every_mission_read_apart() {
        let mut checked = 0;
        let mut joined = Vec::new();
        on_every_framed_mission(|framed| {
            let labels: Vec<Rect> = framed
                .course
                .game()
                .units()
                .iter()
                .filter(|unit| unit.alive)
                .map(|unit| framed.health_label(unit, false))
                .collect();
            for (index, label) in labels.iter().enumerate() {
                for other in &labels[index + 1..] {
                    checked += 1;
                    if outlined(*label, LABEL_GAP * framed.scale).intersects(other) {
                        joined.push((
                            framed.screen,
                            framed.touched,
                            framed.weapon,
                            framed.camera.zoom,
                            *label,
                            *other,
                        ));
                    }
                }
            }
        });
        assert!(checked > 300, "{checked}");
        assert!(joined.is_empty(), "{}: {joined:?}", joined.len());
    }

    #[test]
    fn target_marks_leave_the_health_of_every_target_readable() {
        let mut checked = 0;
        let mut crossed = Vec::new();
        on_every_framed_mission(|framed| {
            let (screen, scale, course, camera) =
                (framed.screen, framed.scale, framed.course, framed.camera);
            let framing = framed.framing;
            if !course
                .mission()
                .steps
                .iter()
                .any(|step| matches!(step.goal, Goal::Destroy | Goal::See(_, None)))
            {
                return;
            }
            let taken: Vec<Rect> = [Some(framing.panel.frame), framing.panel.pause]
                .into_iter()
                .flatten()
                .collect();
            let pupil = course.pupil().id;
            let marks = course.marks();
            let aimed: Vec<_> = course
                .game()
                .units()
                .iter()
                .filter(|unit| unit.id != pupil && unit.alive)
                .filter(|unit| {
                    marks.is_empty()
                        || marks
                            .iter()
                            .any(|mark| mark.kind == MarkKind::Target && mark.area == unit.rect())
                })
                .collect();
            for lifted in [false, true] {
                let mut labels = Vec::new();
                let mut frames = Vec::new();
                for unit in &aimed {
                    let label = framed.health_label(unit, lifted);
                    let rect = mark_rect(camera, screen, unit.rect(), MARK_MARGIN);
                    labels.push(label);
                    frames.push(target_frame(&rect, &[label], border(scale)));
                }
                let groups = shared_frames(frames, MARK_ICON * scale);
                for label in &labels {
                    checked += 1;
                    let holding = groups
                        .iter()
                        .filter(|group| {
                            label.x >= group.x + border(scale)
                                && label.y >= group.y + border(scale)
                                && label.x + label.w <= group.x + group.w - border(scale)
                                && label.y + label.h <= group.y + group.h - border(scale)
                        })
                        .count();
                    let reaching = groups
                        .iter()
                        .filter(|group| group.intersects(label))
                        .count();
                    let touched = groups.iter().any(|group| {
                        let slot = mark_slot(
                            group,
                            &taken,
                            &framing.safe.area,
                            MARK_ICON * scale,
                            MARK_GAP * scale,
                        );
                        (-BOB * scale..=BOB * scale)
                            .any(|bob| slot.shifted(0, bob).intersects(label))
                    });
                    if holding != 1 || reaching != 1 || touched {
                        crossed.push((
                            screen,
                            framed.touched,
                            framed.weapon,
                            *label,
                            groups.clone(),
                        ));
                    }
                }
            }
        });
        assert!(checked > 300, "{checked}");
        assert!(crossed.is_empty(), "{}: {crossed:#?}", crossed.len());
    }
}
