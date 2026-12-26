use crate::fit::fit_text;
use crate::hints::{Cap, Controls, Hint};
use crate::layout::Rect;
use crate::mission_layout::{
    ChipSize, MissionPanel, PanelContent, cap_width, clear_rects, hint_chips, hint_zone,
    mission_panel,
};
use crate::safe_layout::SafeScreen;
use crate::stage_camera::{StageView, stage_view};
use crate::touch::{PadControl, PadLayout, PadPart, PadParts};
use sf_game::tutorial::{Course, Goal, Mission};

const HIGHEST_LOWEST_LEVEL: i32 = 3;
const LABEL_LINES: usize = 2;

pub struct TextMetrics<'a> {
    pub scale: i32,
    pub line: i32,
    pub measure: &'a dyn Fn(&str) -> i32,
}

pub struct MissionFraming {
    pub panel: MissionPanel,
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

pub fn panel_content(mission: &Mission, pausable: bool, text: &TextMetrics) -> PanelContent {
    PanelContent {
        widest_objective: mission
            .steps
            .iter()
            .map(|step| (text.measure)(step.text))
            .max()
            .unwrap_or(0),
        title_width: (text.measure)(mission.title),
        steps: mission.steps.len(),
        measured: mission
            .steps
            .iter()
            .any(|step| matches!(step.goal, Goal::Destroy | Goal::AtLeast(..))),
        pausable,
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
) -> MissionFraming {
    let scale = base.scale;
    let panel = mission_panel(
        &base,
        panel_content(course.mission(), touch.is_none(), text),
    );
    let bottom = panel.frame.y + panel.frame.h;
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
    use crate::bindings::Bindings;
    use crate::camera::Camera;
    use crate::gamepad::PadBindings;
    use crate::hints::Device;
    use crate::key_names::KeyNames;
    use crate::layout::{Insets, ui_scale};
    use crate::setup_layout::TEST_SCREENS;
    use crate::stage_camera::{chosen_room, core_of};
    use sf_assets::Font;
    use sf_game::WeaponKind;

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
                    let course = Course::new(weapon);
                    let base = SafeScreen::new(screen, Insets::default(), scale);
                    let framing = mission_framing(base, &course, touch, &controls, &text);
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
}
