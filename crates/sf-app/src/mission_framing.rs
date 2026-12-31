use crate::fit::fit_text;
use crate::hint_bulb::{HintBubble, Hinting, hint_bubble, hint_cap, hint_cap_width};
use crate::hints::{Cap, Controls, Hint};
use crate::layout::Rect;
use crate::mission_layout::{
    ChipSize, MissionPanel, PanelContent, WindBox, cap_width, clear_rects, hint_chips, hint_zone,
    mission_panel, union, wind_box,
};
use crate::pad_clearance::{HeldShift, Staging, Stamp};
use crate::safe_layout::SafeScreen;
use crate::stage_camera::{StageView, chosen_room, core_of, stage_view};
use crate::touch::{PadControl, PadLayout, PadPart, PadParts};
use crate::tutorial::{limit_text, mission_status};
use sf_core::IRect;
use sf_game::Unit;
use sf_game::tutorial::{Course, Goal, Level, MAX_STARS, MarkKind, Mission};
use sf_lang::tr;

pub const WIND_LABEL: &str = "Vent";
const HIGHEST_LOWEST_LEVEL: i32 = 3;
const LABEL_LINES: usize = 2;

pub struct TextMetrics<'a> {
    pub scale: i32,
    pub line: i32,
    pub measure: &'a dyn Fn(&str) -> i32,
}

pub struct MissionFraming {
    pub panel: MissionPanel,
    pub wind: Option<WindBox>,
    pub bubble: Option<HintBubble>,
    pub safe: SafeScreen,
    pub zone: Rect,
    pub wrap: bool,
    pub clear: Vec<Rect>,
    pub staged: StageView,
    pub view: StageView,
    pub held: Option<HeldShift>,
}

pub fn mission_parts(allowed: PadParts, swaps: bool) -> PadParts {
    let weapons = PadPart::Button(PadControl::Triangle);
    let allowed = if swaps {
        allowed
    } else {
        allowed.without(weapons)
    };
    allowed
        .without(PadPart::Button(PadControl::Chat))
        .without(PadPart::Button(PadControl::L1))
        .without(PadPart::Button(PadControl::R1))
}

pub fn mission_layout(pad: &mut PadLayout, swaps: bool) {
    pad.shown = mission_parts(pad.shown, swaps);
    pad.idle = mission_parts(pad.idle, swaps);
    for (freed, raised) in [
        (PadControl::L1, PadControl::L2),
        (PadControl::R1, PadControl::Fuse),
    ] {
        let spot = pad.buttons.iter().find(|(control, _)| *control == freed);
        let Some(spot) = spot.map(|(_, rect)| *rect) else {
            continue;
        };
        for (control, rect) in &mut pad.buttons {
            if *control == raised {
                *rect = spot;
            }
        }
    }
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
    held: Option<&HeldShift>,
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
    let wind = (course.mission().wind != 0).then(|| {
        let label = ((text.measure)(tr(WIND_LABEL)), text.line);
        wind_box(&base, &panel.frame, label)
    });
    let head = wind.map_or(panel.frame, |wind| Rect {
        h: panel
            .frame
            .h
            .max(wind.frame.y + wind.frame.h - panel.frame.y),
        ..panel.frame
    });
    let bubble = (hinting.open && !hinting.text.is_empty())
        .then(|| hint_bubble(&base.area, &head, hinting.text, text));
    let covered = bubble.as_ref().map_or(head, |bubble| bubble.frame);
    let bottom = covered.y + covered.h;
    let safe = base.under_panel(bottom);
    let pad: Option<PadLayout> = touch.map(|parts| {
        let mut pad = safe.pad();
        pad.shown = parts;
        mission_layout(&mut pad, course.mission().swaps_weapons());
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
    let staged = stage_view(
        course.stage(),
        (center.x as f32, center.y as f32),
        safe.screen,
        &clear,
        scale.min(HIGHEST_LOWEST_LEVEL),
    );
    let (view, held) = match pad.as_ref().filter(|_| !clear.is_empty()) {
        Some(pad) => {
            let core = core_of(course.stage(), (center.x as f32, center.y as f32));
            let (fitting, room) = chosen_room(core, &clear, safe.screen);
            let kept = (fitting >= staged.level).then_some((core, room));
            let stamp = Stamp {
                step: current_step(course),
                weapon,
                bubble: bubble.is_some(),
            };
            let scene = PadScene {
                stamp,
                core: kept,
                pad,
                covered: wind.map_or(covered, |wind| union(&covered, &wind.frame)),
                screen: safe.screen,
            };
            let (view, held) = clear_of_pad(course, scene, text, staged, held);
            (view, Some(held))
        }
        None => (staged, None),
    };
    MissionFraming {
        panel,
        wind,
        bubble,
        safe,
        zone,
        wrap,
        clear,
        staged,
        view,
        held,
    }
}

fn nearest_target(course: &Course) -> Option<&Unit> {
    let marks = course.marks();
    let pupil = course.pupil();
    let from = pupil.center();
    course
        .game()
        .units()
        .iter()
        .filter(|unit| unit.alive && unit.id != pupil.id)
        .filter(|unit| {
            marks
                .iter()
                .any(|mark| mark.kind == MarkKind::Target && mark.area == unit.rect())
        })
        .min_by_key(|unit| {
            let at = unit.center();
            (at.x - from.x).pow(2) + (at.y - from.y).pow(2)
        })
}

struct PadScene<'a> {
    stamp: Stamp,
    core: Option<(IRect, Rect)>,
    pad: &'a PadLayout,
    covered: Rect,
    screen: (i32, i32),
}

fn clear_of_pad(
    course: &Course,
    scene: PadScene,
    text: &TextMetrics,
    view: StageView,
    held: Option<&HeldShift>,
) -> (StageView, HeldShift) {
    let fused = scene.stamp.weapon.spec().uses_fuse;
    let settings = course.game().settings();
    let obstacles = scene
        .pad
        .parts()
        .into_iter()
        .filter(|(part, _)| fused || *part != PadPart::Button(PadControl::Fuse))
        .map(|(_, rect)| rect)
        .chain(std::iter::once(scene.covered))
        .collect();
    Staging {
        stamp: scene.stamp,
        screen: scene.screen,
        grid: settings.grid_size(),
        bounded: settings.sea_margin() > 0,
        obstacles,
        pupil: course.pupil(),
        target: nearest_target(course),
        core: scene.core,
        text,
    }
    .clear(view, held)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::keep_in_view;
    use crate::battle_view::{hp_label_rect, outlined};
    use crate::bindings::Bindings;
    use crate::camera::Camera;
    use crate::camera::{MAX_ZOOM, MIN_ZOOM};
    use crate::gamepad::PadBindings;
    use crate::hint_bulb::covered_by;
    use crate::hints::Device;
    use crate::key_names::KeyNames;
    use crate::layout::{Insets, ui_scale};
    use crate::mission_layout::{
        BOB, MARK_GAP, MARK_ICON, MARK_MARGIN, mark_rect, mark_slot, shared_frames, target_frame,
    };
    use crate::pad_clearance::{ACTOR_SPRITE, actor_rects, veiled_parts};
    use crate::pad_needs::{PadMoment, PadNeeds, pad_show};
    use crate::setup_layout::TEST_SCREENS;
    use crate::tutorial::subjects;
    use crate::widget_style::border;
    use sf_assets::{Catalog, Font, SpriteId};
    use sf_game::tutorial::Subject;
    use sf_game::{Buttons, TickInput, WeaponKind};
    use std::collections::BTreeMap;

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
                    let framing = mission_framing(
                        base,
                        &course,
                        touch,
                        &controls,
                        &text,
                        Hinting::default(),
                        None,
                    );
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
                    let traded = touch.is_some()
                        && pupil_keeps_the_core_out(
                            &framing, &course, &camera, screen, &text, room,
                        );
                    if !inside && !traded {
                        hidden.push((screen, touch.is_some(), weapon, room, from, to));
                    }
                }
            }
        }
        assert!(checked > 300, "{checked}");
        assert!(hidden.is_empty(), "{}: {hidden:#?}", hidden.len());
    }

    fn played_pad(framing: &MissionFraming, course: &Course) -> PadLayout {
        let moment = PadMoment {
            local_turn: true,
            menu_open: false,
            chat_available: false,
            zoom: framing.view.level,
            zoom_range: (MIN_ZOOM, MAX_ZOOM),
            choosing: false,
        };
        let show = pad_show(&PadNeeds::of(course.game(), moment));
        let mut pad = framing.safe.pad();
        pad.shown = show.shown;
        pad.idle = show.idle;
        mission_layout(&mut pad, course.mission().swaps_weapons());
        pad
    }

    #[test]
    fn no_mission_hides_its_actors_under_the_pad() {
        let font = Font::load();
        let catalog = Catalog::load();
        let (keys, names, pads) = (
            Bindings::default(),
            KeyNames::default(),
            PadBindings::default(),
        );
        let mut checked = 0;
        let mut hidden = BTreeMap::new();
        for (screen, _) in TEST_SCREENS.into_iter().filter(|(_, coarse)| *coarse) {
            let scale = ui_scale(screen, true);
            let measure =
                |line: &str| line.chars().map(|ch| font.advance(ch) as i32).sum::<i32>() * scale;
            let text = TextMetrics {
                scale,
                line: font.height() as i32 * scale,
                measure: &measure,
            };
            let controls = Controls {
                device: Device::Touch,
                keys: &keys,
                names: &names,
                pad: &pads,
            };
            for subject in subjects() {
                for level in Level::ALL {
                    let course = Course::new(subject, level);
                    let base = SafeScreen::new(screen, Insets::default(), scale);
                    let framing = mission_framing(
                        base,
                        &course,
                        Some(PadParts::ALL),
                        &controls,
                        &text,
                        Hinting::default(),
                        None,
                    );
                    let view = framing.view;
                    let grid = course.game().settings().grid_size();
                    let mut camera = Camera::at(view.level as f32, view.center);
                    let reach = view.reach(grid, camera.zoom);
                    keep_in_view(&mut camera, reach, screen, true);
                    let framed = Framed {
                        screen,
                        scale,
                        touched: true,
                        weapon: course.game().selected_weapon(),
                        course: &course,
                        framing: &framing,
                        camera: &camera,
                        font: &font,
                        catalog: &catalog,
                    };
                    let pad = played_pad(&framing, &course);
                    let veiled = veiled_parts(&pad, &camera, screen, course.game().units(), &text);
                    let marks = course.marks();
                    let pupil = course.pupil().id;
                    for unit in course.game().units().iter().filter(|unit| unit.alive) {
                        let targeted = marks
                            .iter()
                            .any(|mark| mark.kind == MarkKind::Target && mark.area == unit.rect());
                        if unit.id != pupil && !targeted {
                            continue;
                        }
                        checked += 1;
                        let shape = [framed.body(unit), framed.health_label(unit, false)];
                        for (part, rect) in pad.parts() {
                            if shape.iter().any(|piece| piece.intersects(&rect)) {
                                if unit.id != pupil && veiled.contains(part) {
                                    continue;
                                }
                                let who = if unit.id == pupil { "pupil" } else { "target" };
                                *hidden
                                    .entry((screen, who, format!("{part:?}")))
                                    .or_insert(0) += 1;
                            }
                        }
                    }
                }
            }
        }
        assert!(checked > 700, "{checked}");
        assert!(
            hidden.is_empty(),
            "{}: {hidden:#?}",
            hidden.values().sum::<i32>()
        );
    }

    #[test]
    fn the_actor_footprint_matches_the_soldier_sprite() {
        let catalog = Catalog::load();
        let sprite = catalog.sprite(SpriteId::UnitIdle);
        assert_eq!(ACTOR_SPRITE, (sprite.width as i32, sprite.height as i32));
    }

    fn pupil_keeps_the_core_out(
        framing: &MissionFraming,
        course: &Course,
        camera: &Camera,
        screen: (i32, i32),
        text: &TextMetrics,
        room: Rect,
    ) -> bool {
        let center = course.pupil().center();
        let core = core_of(course.stage(), (center.x as f32, center.y as f32));
        let from = camera.cell_to_screen((core.min_x, core.min_y), screen);
        let to = camera.cell_to_screen((core.max_x + 1, core.max_y + 1), screen);
        let slack = framing.view.level;
        let back = |from: i32, to: i32, start: i32, length: i32| {
            (start - slack - from).max(0) + (start + length + slack - to).min(0)
        };
        let shift = (
            back(from.0, to.0, room.x, room.w),
            back(from.1, to.1, room.y, room.h),
        );
        let pad = played_pad(framing, course);
        let covered = covered_by(framing.panel.frame, framing.bubble.as_ref());
        actor_rects(camera, screen, course.pupil(), text)
            .into_iter()
            .map(|piece| piece.shifted(shift.0, shift.1))
            .any(|piece| {
                piece.x < 0
                    || piece.y < 0
                    || piece.x + piece.w > screen.0
                    || piece.y + piece.h > screen.1
                    || piece.intersects(&covered)
                    || pad.parts().iter().any(|(_, rect)| piece.intersects(rect))
            })
    }

    #[test]
    fn a_walk_never_makes_the_view_jump() {
        let font = Font::load();
        let (keys, names, pads) = (
            Bindings::default(),
            KeyNames::default(),
            PadBindings::default(),
        );
        let mut jumps = Vec::new();
        for screen in [(844, 390), (667, 375)] {
            let scale = ui_scale(screen, true);
            let measure =
                |line: &str| line.chars().map(|ch| font.advance(ch) as i32).sum::<i32>() * scale;
            let text = TextMetrics {
                scale,
                line: font.height() as i32 * scale,
                measure: &measure,
            };
            let controls = Controls {
                device: Device::Touch,
                keys: &keys,
                names: &names,
                pad: &pads,
            };
            for subject in subjects() {
                for level in Level::ALL {
                    let mut course = Course::new(subject, level);
                    let base = SafeScreen::new(screen, Insets::default(), scale);
                    let mut before: Option<(StageView, StageView, (usize, WeaponKind))> = None;
                    let mut held = None;
                    for tick in 0..600 {
                        let buttons = if tick < 300 {
                            Buttons::RIGHT
                        } else {
                            Buttons::LEFT
                        };
                        course.tick(TickInput {
                            buttons,
                            ..TickInput::default()
                        });
                        let framing = mission_framing(
                            base,
                            &course,
                            Some(PadParts::ALL),
                            &controls,
                            &text,
                            Hinting::default(),
                            held.as_ref(),
                        );
                        held = framing.held.clone();
                        let view = framing.view;
                        let armed = (current_step(&course), course.game().selected_weapon());
                        let now = (view, framing.staged, armed);
                        if let Some((last, staged, held_with)) = before.replace(now) {
                            let moved = apart(view, last);
                            let reframed = held_with != armed
                                || staged.level != framing.staged.level
                                || apart(staged, framing.staged) > 6.0;
                            if moved > 6.0
                                && !reframed
                                && !just_covered(&framing, &course, last, screen, &text)
                            {
                                jumps.push((screen, subject, level, tick, moved));
                            }
                        }
                    }
                }
            }
        }
        assert!(
            jumps.is_empty(),
            "JUMPS {}: {:?}",
            jumps.len(),
            jumps.iter().take(12).collect::<Vec<_>>()
        );
    }

    fn apart(one: StageView, other: StageView) -> f32 {
        (one.center.0 - other.center.0).hypot(one.center.1 - other.center.1)
    }

    fn just_covered(
        framing: &MissionFraming,
        course: &Course,
        last: StageView,
        screen: (i32, i32),
        text: &TextMetrics,
    ) -> bool {
        let settings = course.game().settings();
        let mut camera = Camera::at(last.level as f32, last.center);
        let reach = last.reach(settings.grid_size(), camera.zoom);
        keep_in_view(&mut camera, reach, screen, settings.sea_margin() > 0);
        let pad = played_pad(framing, course);
        actor_rects(&camera, screen, course.pupil(), text)
            .into_iter()
            .any(|piece| {
                piece.x < 0
                    || piece.y < 0
                    || piece.x + piece.w > screen.0
                    || piece.y + piece.h > screen.1
                    || piece.intersects(&framing.panel.frame)
                    || pad.parts().iter().any(|(_, rect)| piece.intersects(rect))
            })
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
                let framing =
                    mission_framing(base, &course, touch, &controls, &text, hinting, None);
                let bubble = framing.bubble.as_ref().expect("bubble").frame;
                assert!(framing.clear.iter().all(|room| !room.intersects(&bubble)));
                if let Some(parts) = touch {
                    let mut pad = framing.safe.pad();
                    pad.shown = mission_parts(parts, course.mission().swaps_weapons());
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
                let outside = from.0 < room.x - slack
                    || from.1 < room.y - slack
                    || to.0 > room.x + room.w + slack
                    || to.1 > room.y + room.h + slack;
                let traded = coarse
                    && pupil_keeps_the_core_out(&framing, &course, &camera, screen, &text, room);
                if outside && !traded {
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
        fn body(&self, unit: &Unit) -> Rect {
            let sprite = self.catalog.sprite(SpriteId::UnitIdle);
            let (width, height) = (sprite.width as i32, sprite.height as i32);
            let body = unit.rect();
            let left = (body.min_x + body.max_x + 1) / 2 - width / 2;
            let bottom = body.max_y + 1;
            let from = self
                .camera
                .cell_to_screen((left, bottom - height), self.screen);
            let to = self
                .camera
                .cell_to_screen((left + width, bottom), self.screen);
            Rect {
                x: from.0,
                y: from.1,
                w: to.0 - from.0,
                h: to.1 - from.1,
            }
        }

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
                    let framing = mission_framing(
                        base,
                        &course,
                        touch,
                        &controls,
                        &text,
                        Hinting::default(),
                        None,
                    );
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
    fn a_windy_mission_shows_its_wind() {
        let font = Font::load();
        let catalog = Catalog::load();
        let (keys, names, pads) = (
            Bindings::default(),
            KeyNames::default(),
            PadBindings::default(),
        );
        let windy: Vec<(Subject, Level)> = subjects()
            .flat_map(|subject| Level::ALL.map(|level| (subject, level)))
            .filter(|&(subject, level)| Course::new(subject, level).mission().wind != 0)
            .collect();
        assert_eq!(windy.len(), 8, "{windy:?}");
        let mut wrong = Vec::new();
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
                pad: &pads,
            };
            for &(subject, level) in &windy {
                for open in [false, true] {
                    let course = Course::new(subject, level);
                    let base = SafeScreen::new(screen, Insets::default(), scale);
                    let hinting = Hinting {
                        text: course.mission().hint,
                        open,
                    };
                    let framing =
                        mission_framing(base, &course, touch, &controls, &text, hinting, None);
                    let shown = framing.wind.expect("wind");
                    let wind = shown.frame;
                    assert_eq!(shown.label.w, measure(tr("Vent")));
                    assert!(shown.label.x >= wind.x && shown.label.y >= wind.y);
                    assert!(shown.label.x + shown.label.w < shown.gauge.x);
                    assert!(shown.gauge.x + shown.gauge.w <= wind.x + wind.w);
                    let mut camera = Camera::at(framing.view.level as f32, framing.view.center);
                    let grid = course.game().settings().grid_size();
                    let reach = framing.view.reach(grid, camera.zoom);
                    keep_in_view(&mut camera, reach, screen, true);
                    let framed = Framed {
                        screen,
                        scale,
                        touched: coarse,
                        weapon: course.game().selected_weapon(),
                        course: &course,
                        framing: &framing,
                        camera: &camera,
                        font: &font,
                        catalog: &catalog,
                    };
                    let pupil = course.pupil();
                    let mut others = vec![
                        ("panel", framing.panel.frame),
                        ("body", framed.body(pupil)),
                        ("health", framed.health_label(pupil, false)),
                    ];
                    if let Some(bubble) = &framing.bubble {
                        others.push(("bubble", bubble.frame));
                    }
                    if coarse {
                        let pad = played_pad(&framing, &course);
                        others.extend(pad.parts().into_iter().map(|(_, rect)| ("pad", rect)));
                    }
                    let area = Rect {
                        x: 0,
                        y: 0,
                        w: screen.0,
                        h: screen.1,
                    };
                    let inside = wind.x >= area.x
                        && wind.y >= area.y
                        && wind.x + wind.w <= area.w
                        && wind.y + wind.h <= area.h;
                    if !inside {
                        wrong.push((screen, subject, level, open, "screen", wind));
                    }
                    for (name, rect) in others {
                        if rect.intersects(&wind) {
                            wrong.push((screen, subject, level, open, name, wind));
                        }
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
    }

    #[test]
    fn the_weapon_button_is_kept_only_where_two_weapons_are_swapped() {
        let cases = [
            (WeaponKind::Turret, Level::Hard, true),
            (WeaponKind::Fort, Level::Hard, true),
            (WeaponKind::Fan, Level::Easy, true),
            (WeaponKind::Rocket, Level::Easy, false),
        ];
        for (weapon, level, offered) in cases {
            let course = Course::new(Subject::Weapon(weapon), level);
            let mut pad = SafeScreen::new((1280, 720), Insets::default(), 1).pad();
            pad.shown = PadParts::ALL;
            mission_layout(&mut pad, course.mission().swaps_weapons());
            let button = PadPart::Button(PadControl::Triangle);
            assert_eq!(pad.shown.contains(button), offered, "{weapon:?}");
        }
    }

    #[test]
    fn a_calm_mission_shows_no_wind() {
        let font = Font::load();
        let measure = |line: &str| line.chars().map(|ch| font.advance(ch) as i32).sum::<i32>();
        let text = TextMetrics {
            scale: 1,
            line: font.height() as i32,
            measure: &measure,
        };
        let (keys, names, pad) = (
            Bindings::default(),
            KeyNames::default(),
            PadBindings::default(),
        );
        let controls = Controls {
            device: Device::Keyboard,
            keys: &keys,
            names: &names,
            pad: &pad,
        };
        let course = Course::new(Subject::Weapon(WeaponKind::Rifle), Level::Easy);
        let base = SafeScreen::new((1280, 720), Insets::default(), 1);
        let framing = mission_framing(
            base,
            &course,
            None,
            &controls,
            &text,
            Hinting::default(),
            None,
        );
        assert_eq!(framing.wind, None);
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
