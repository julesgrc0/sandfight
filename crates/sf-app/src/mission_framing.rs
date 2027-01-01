use crate::camera::MIN_ZOOM;
use crate::fit::fit_text;
use crate::hint_bulb::{HintBubble, Hinting, hint_bubble, hint_cap, hint_cap_width};
use crate::hints::{Cap, Controls, Hatch, Hint};
use crate::layout::Rect;
use crate::mission_layout::{
    CHIP_GAP, ChipSize, HintChip, MissionPanel, PanelContent, SHORT_STAR, Sentence, WindBox,
    cap_width, clear_rects, hint_chips, hint_rows, hint_zone, mission_panel, sentence,
    sentence_room, wind_box,
};
use crate::pad_clearance::{HeldShift, Staging, Stamp};
use crate::safe_layout::SafeScreen;
use crate::stage_camera::{StageView, chosen_room, core_of, stage_view, stage_view_at};
use crate::touch::{PadControl, PadLayout, PadPart, PadParts};
use crate::tutorial::{limit_text, mission_status, short_limit_text, short_status};
use crate::widget_style::card_shadow;
use sf_core::IRect;
use sf_game::tutorial::{Course, Goal, Level, MAX_STARS, MarkKind, Mission, Par, Subject, Tip};
use sf_game::{Aiming, Unit, VehicleKind, WeaponKind};
use sf_lang::tr;

pub const WIND_LABEL: &str = "Vent";
const LABEL_LINES: usize = 2;
const LESSON_ROWS: usize = 2;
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
    pub zone: LessonZone,
    pub one_row: bool,
    pub clear: Vec<Rect>,
    pub staged: StageView,
    pub view: StageView,
    pub held: Option<HeldShift>,
}

pub fn mission_aims(mission: &Mission) -> bool {
    let weapon_aims = matches!(
        mission.weapon().spec().aiming,
        Aiming::Angle | Aiming::AngleAndPower | Aiming::TargetAndPower
    );
    match mission.subject {
        Subject::Vehicle(kind) => kind == VehicleKind::Tank,
        Subject::Weapon(_) => weapon_aims || mission.swaps_weapons(),
    }
}

pub fn mission_offers_weapons(mission: &Mission) -> bool {
    mission.swaps_weapons() || mission_aims(mission)
}

pub fn keep_weapon_button_for_sights(pad: &mut PadLayout, swaps: bool) {
    if swaps {
        return;
    }
    pad.sights_only = true;
    let weapons = PadPart::Button(PadControl::Triangle);
    if !pad.fine && pad.shown.contains(weapons) {
        pad.idle.insert(weapons);
    }
}

pub fn mission_parts(allowed: PadParts, weapons: bool) -> PadParts {
    let button = PadPart::Button(PadControl::Triangle);
    let allowed = if weapons {
        allowed
    } else {
        allowed.without(button)
    };
    allowed
        .without(PadPart::Button(PadControl::Chat))
        .without(PadPart::Button(PadControl::L1))
        .without(PadPart::Button(PadControl::R1))
        .without(PadPart::Button(PadControl::Options))
}

pub fn mission_layout(pad: &mut PadLayout, weapons: bool) {
    pad.shown = mission_parts(pad.shown, weapons);
    pad.idle = mission_parts(pad.idle, weapons);
    let spot = pad
        .buttons
        .iter()
        .find(|(control, _)| *control == PadControl::R1);
    let Some(spot) = spot.map(|(_, rect)| *rect) else {
        return;
    };
    for (control, rect) in &mut pad.buttons {
        if *control == PadControl::Fuse {
            *rect = spot;
        }
    }
}

pub fn current_step(course: &Course) -> usize {
    course.step().min(course.mission().steps.len() - 1)
}

pub fn panel_content(
    mission: &Mission,
    level: Level,
    tap: bool,
    text: &TextMetrics,
) -> PanelContent {
    let ammo = u8::try_from(mission.ammo).ok();
    let widest = |lines: Vec<String>| {
        lines
            .iter()
            .map(|line| (text.measure)(line))
            .max()
            .unwrap_or(0)
    };
    let limits = |limit: fn(Par, u8) -> Option<String>| {
        [2, MAX_STARS]
            .into_iter()
            .filter_map(move |stars| limit(mission.par, stars))
    };
    let status = widest(
        limits(limit_text)
            .chain([mission_status(level, ammo, mission.turns)])
            .collect(),
    );
    let starred = widest(limits(short_limit_text).collect()) + SHORT_STAR * text.scale;
    let short = widest(vec![short_status(level, ammo, mission.turns)]).max(starred);
    PanelContent {
        status_width: status,
        short_width: short,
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
        tap,
        starred: true,
        untitled: false,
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

pub fn hint_sizes(hints: &[Hint], room: i32, text: &TextMetrics) -> Vec<ChipSize> {
    hints
        .iter()
        .map(|hint| {
            let single = chip_size(hint, None, text);
            if single.width(text.scale) > room {
                wrapped_size(hint, room, text)
            } else {
                single
            }
        })
        .collect()
}

pub fn row_width(sizes: &[ChipSize], scale: i32) -> i32 {
    let gaps = CHIP_GAP * scale * (sizes.len() as i32 - 1).max(0);
    sizes.iter().map(|size| size.width(scale)).sum::<i32>() + gaps
}

pub fn lesson_hints(tips: &[Tip], hints: Vec<Hint>, spoken: Vec<Hint>) -> Vec<Hint> {
    if spoken.is_empty() {
        return hints;
    }
    let others = tips
        .iter()
        .zip(hints)
        .filter(|(tip, _)| !matches!(tip, Tip::Board | Tip::Leave))
        .map(|(_, hint)| hint);
    spoken.into_iter().chain(others).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LessonZone {
    pub rows: Rect,
    pub aside: Option<Rect>,
}

impl From<Rect> for LessonZone {
    fn from(rows: Rect) -> LessonZone {
        LessonZone { rows, aside: None }
    }
}

pub fn lesson_zone(
    told: &[Vec<Hint>],
    safe: &SafeScreen,
    pad: Option<&PadLayout>,
    text: &TextMetrics,
) -> LessonZone {
    let Some(pad) = pad else {
        let widest = told
            .iter()
            .flatten()
            .map(|hint| chip_size(hint, None, text).width(text.scale))
            .max()
            .unwrap_or(0);
        return hint_zone(safe, None, widest).into();
    };
    let fuse = PadPart::Button(PadControl::Fuse);
    let fused = told
        .iter()
        .flatten()
        .any(|hint| hint.caps.contains(&Cap::Button(PadControl::Fuse)));
    let buttons: Vec<Rect> = pad
        .parts()
        .into_iter()
        .filter(|(part, _)| fused || *part != fuse)
        .map(|(_, rect)| rect)
        .collect();
    let between = hint_zone(safe, Some(pad), 0);
    let fits = |zone: &LessonZone| {
        told.iter()
            .all(|hints| lesson_fits(hints, zone, &buttons, text))
    };
    if fits(&between.into()) {
        return between.into();
    }
    let above = hint_zone(safe, Some(pad), i32::MAX);
    let top = safe.area.y + safe.head();
    let rows = Rect {
        y: top,
        h: above.y + above.h - top,
        ..above
    };
    let stacked = LessonZone::from(rows);
    let split = LessonZone {
        rows,
        aside: Some(between),
    };
    let sentences = || {
        told.iter()
            .filter(|hints| hints.first().is_some_and(spoken))
    };
    let crowded = sentences().any(|hints| !lesson_fits(hints, &stacked, &buttons, text));
    if crowded && sentences().all(|hints| lesson_fits(hints, &split, &buttons, text)) {
        split
    } else {
        stacked
    }
}

fn lesson_fits(hints: &[Hint], zone: &LessonZone, buttons: &[Rect], text: &TextMetrics) -> bool {
    let (said, chips) = lesson_chips(hints, zone, true, text);
    let mut tops: Vec<i32> = chips.iter().map(|chip| chip.frame.y).collect();
    tops.dedup();
    let spoken = usize::from(said.is_some());
    tops.len() <= LESSON_ROWS
        && said.is_none_or(|said| said.lines <= LABEL_LINES as i32)
        && chips.iter().all(|chip| {
            chip.frame.x >= zone.rows.x
                && chip.frame.x + chip.frame.w <= zone.rows.x + zone.rows.w
                && chip.frame.y >= zone.rows.y
                && !buttons.iter().any(|button| chip.frame.intersects(button))
        })
        && hints.iter().zip(&chips).skip(spoken).all(|(hint, chip)| {
            !fit_text(hint.label, chip.label.w, LABEL_LINES, text.measure).truncated
        })
}

pub fn lesson_chips(
    hints: &[Hint],
    zone: &LessonZone,
    one_row: bool,
    text: &TextMetrics,
) -> (Option<Sentence>, Vec<HintChip>) {
    let rows = &zone.rows;
    if !one_row {
        let sizes = hint_sizes(hints, rows.w, text);
        return (None, hint_chips(rows, text.scale, &sizes));
    }
    if let Some(aside) = &zone.aside
        && let Some((first, others)) = hints.split_first()
        && spoken(first)
    {
        let ((said, size), _) = squeezed(first, None, aside, text);
        let mut chips = hint_chips(aside, text.scale, &[size]);
        let (sizes, _, _) = shared_row(others, rows, text);
        let sizes: Vec<ChipSize> = sizes.into_iter().map(|(_, size)| size).collect();
        chips.extend(hint_chips(rows, text.scale, &sizes));
        return (said, chips);
    }
    let placed = two_rows(hints, rows, text);
    let said = placed.iter().find_map(|(said, _)| said.clone());
    let sizes: Vec<ChipSize> = placed.into_iter().map(|(_, size)| size).collect();
    (said, stacked_chips(rows, text.scale, &sizes))
}

fn stacked_chips(zone: &Rect, scale: i32, sizes: &[ChipSize]) -> Vec<HintChip> {
    let gap = CHIP_GAP * scale;
    let widths: Vec<i32> = sizes.iter().map(|size| size.width(scale)).collect();
    let mut bottom = zone.y + zone.h;
    let mut placed = Vec::new();
    for members in hint_rows(&widths, zone.w, gap).iter().rev() {
        let row: Vec<ChipSize> = members.iter().map(|index| sizes[*index].clone()).collect();
        let below = Rect {
            h: bottom - zone.y,
            ..*zone
        };
        let chips = hint_chips(&below, scale, &row);
        bottom = chips.first().map_or(bottom, |chip| chip.frame.y - gap);
        placed.push(chips);
    }
    placed.into_iter().rev().flatten().collect()
}

type Placed = (Option<Sentence>, ChipSize);

fn spoken(hint: &Hint) -> bool {
    hint.label.contains("{}")
}

fn squeezed(hint: &Hint, width: Option<i32>, zone: &Rect, text: &TextMetrics) -> (Placed, bool) {
    if spoken(hint) {
        let caps = chip_size(hint, None, text).caps;
        let widest = sentence_room(zone, text.scale);
        let padding = zone.w - widest;
        let room = width.map_or(widest, |width| width - padding);
        let said = sentence(hint.label, &caps, room, text);
        let whole = said.lines <= LABEL_LINES as i32 && said.size.0 <= room;
        let size = said.chip_size();
        return ((Some(said), size), whole);
    }
    let size = match width {
        Some(width) => wrapped_size(hint, width, text),
        None => chip_size(hint, None, text),
    };
    let whole = !fit_text(hint.label, size.label.0, LABEL_LINES, text.measure).truncated;
    ((None, size), whole)
}

fn share(widths: &[i32], room: i32) -> i32 {
    let mut rising = widths.to_vec();
    sf_core::sort_by_rank(&mut rising, |width| [i64::from(*width), 0, 0, 0]);
    let mut left = room;
    for (index, width) in rising.iter().enumerate() {
        let share = left / (rising.len() - index) as i32;
        if *width > share {
            return share;
        }
        left -= width;
    }
    i32::MAX
}

fn shared_row(hints: &[Hint], zone: &Rect, text: &TextMetrics) -> (Vec<Placed>, bool, i32) {
    let widths: Vec<i32> = hints
        .iter()
        .map(|hint| squeezed(hint, None, zone, text).0.1.width(text.scale))
        .collect();
    let gaps = CHIP_GAP * text.scale * (hints.len() as i32 - 1).max(0);
    let share = share(&widths, zone.w - gaps);
    let mut whole = true;
    let placed = hints
        .iter()
        .zip(widths)
        .map(|(hint, width)| {
            let (placed, fits) = squeezed(hint, (width > share).then_some(share), zone, text);
            whole &= fits;
            placed
        })
        .collect();
    (placed, whole, share)
}

fn two_rows(hints: &[Hint], zone: &Rect, text: &TextMetrics) -> Vec<Placed> {
    let natural: Vec<Placed> = hints
        .iter()
        .map(|hint| squeezed(hint, None, zone, text).0)
        .collect();
    let widths: Vec<i32> = natural
        .iter()
        .map(|(_, size)| size.width(text.scale))
        .collect();
    if hint_rows(&widths, zone.w, CHIP_GAP * text.scale).len() <= LESSON_ROWS {
        return natural;
    }
    let mut best: Option<((bool, bool, i32), Vec<Placed>)> = None;
    for split in 1..hints.len() {
        let (mut first, upper, wide) = shared_row(&hints[..split], zone, text);
        let (second, lower, narrow) = shared_row(&hints[split..], zone, text);
        first.extend(second);
        let said = first
            .iter()
            .filter_map(|(said, _)| said.as_ref())
            .all(|said| said.lines <= LABEL_LINES as i32);
        let rank = (said, upper && lower, wide.min(narrow));
        if best.as_ref().is_none_or(|(kept, _)| rank > *kept) {
            best = Some((rank, first));
        }
    }
    best.map_or(natural, |(_, placed)| placed)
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
    let cap = hint_cap(controls);
    let panel = mission_panel(
        &base,
        PanelContent {
            hint: (!hinting.text.is_empty()).then(|| hint_cap_width(cap.as_ref(), text)),
            ..panel_content(course.mission(), course.level(), touch.is_some(), text)
        },
    );
    let wind = (course.mission().wind != 0).then(|| {
        let label = ((text.measure)(tr(WIND_LABEL)), text.line);
        wind_box(&base, &panel.frame, label)
    });
    let lowest = wind.map_or(panel.frame, |wind| wind.frame);
    let head = Rect {
        h: panel.frame.h.max(lowest.y + lowest.h - panel.frame.y),
        ..panel.frame
    };
    let bubble = (hinting.open && !hinting.text.is_empty())
        .then(|| hint_bubble(&base.area, &head, hinting.text, text));
    let covered = bubble.as_ref().map_or(head, |bubble| bubble.frame);
    let bottom = covered.y + covered.h;
    let safe = base.under_panel(bottom);
    let pad: Option<PadLayout> = touch.map(|parts| {
        let mut pad = safe.pad();
        pad.shown = parts;
        mission_layout(&mut pad, mission_offers_weapons(course.mission()));
        pad.sights_only = !course.mission().swaps_weapons();
        pad
    });
    let weapon = course.game().selected_weapon();
    let tips = course.mission().steps[current_step(course)].tips;
    let every: Vec<Hint> = tips.iter().map(|tip| controls.hint(*tip, weapon)).collect();
    let mut spoken = Vec::new();
    if touch.is_some() {
        if tips
            .iter()
            .any(|tip| matches!(tip, Tip::Board | Tip::Leave))
        {
            spoken.extend([Hatch::Board, Hatch::Leave]);
        }
        if course.mission().subject == Subject::Weapon(WeaponKind::Sheep) {
            spoken.push(Hatch::Detonate);
        }
    }
    let mut told: Vec<Vec<Hint>> = spoken
        .into_iter()
        .map(|hatch| lesson_hints(tips, every.clone(), vec![controls.hatch_sentence(hatch)]))
        .collect();
    told.push(every);
    let one_row = pad.is_some();
    let center = course.pupil().center();
    let at = (center.x as f32, center.y as f32);
    let placed = |zone: &LessonZone| -> Vec<Rect> {
        told.iter()
            .flat_map(|hints| lesson_chips(hints, zone, one_row, text).1)
            .map(|chip| chip.frame)
            .collect()
    };
    let staged_under = |zone: LessonZone, (under, floor): (i32, i32)| {
        let chips = placed(&zone);
        let band = chips
            .iter()
            .filter(|_| !one_row)
            .map(|chip| chip.y)
            .min()
            .unwrap_or(floor);
        let clear = clear_rects(&safe, pad.as_ref(), under, band);
        let staged = stage_view(course.stage(), at, safe.screen, &clear, safe.world_scale);
        if clear.is_empty() {
            return Framed {
                zone,
                clear,
                staged,
                view: staged,
                held: None,
                veiled: 0,
            };
        }
        let core = core_of(course.stage(), at);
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
            chips: if one_row { chips } else { Vec::new() },
            pad: pad.as_ref(),
            covered: std::iter::once(covered)
                .chain(wind.map(|wind| wind.frame))
                .collect(),
            safe,
        };
        let views: Vec<StageView> = std::iter::once(staged)
            .chain(
                (safe.world_scale.max(MIN_ZOOM)..staged.level)
                    .rev()
                    .map(|level| stage_view_at(course.stage(), at, safe.screen, &clear, level)),
            )
            .collect();
        let (view, held, veiled) = clear_of_pad(course, scene, text, &views, held);
        Framed {
            zone,
            clear,
            staged,
            view,
            held: Some(held),
            veiled,
        }
    };
    let zone = lesson_zone(&told, &safe, pad.as_ref(), text);
    let floor = zone.rows.y + zone.rows.h;
    let others = || {
        let buttons: Vec<Rect> = pad
            .iter()
            .flat_map(PadLayout::parts)
            .map(|(_, rect)| rect)
            .collect();
        other_zones(zone.rows, bottom, &safe, pad.as_ref(), &placed, text)
            .into_iter()
            .filter_map(|(other, hung)| {
                let chips = placed(&other);
                let covers = chips
                    .iter()
                    .any(|chip| buttons.iter().any(|button| chip.intersects(button)));
                let lowest = chips.iter().map(|chip| chip.y + chip.h).max();
                let room = match lowest.filter(|_| hung) {
                    Some(low) => (low + card_shadow(text.scale), safe.area.y + safe.area.h),
                    None => (bottom, floor),
                };
                (!covers).then_some((other, room))
            })
            .collect::<Vec<_>>()
    };
    let lowest = (zone, (bottom, floor));
    let kept = held
        .filter(|held| !held.chips().is_empty())
        .and_then(|held| {
            std::iter::once(lowest)
                .chain(others())
                .find(|(zone, _)| placed(zone) == held.chips())
        });
    let chosen = if let Some((zone, room)) = kept {
        staged_under(zone, room)
    } else {
        let mut chosen = staged_under(lowest.0, lowest.1);
        if chosen.veiled > 0 {
            for (other, room) in others() {
                let raised = staged_under(other, room);
                if raised.veiled < chosen.veiled {
                    chosen = raised;
                }
            }
        }
        chosen
    };
    let Framed {
        zone,
        clear,
        staged,
        view,
        held,
        ..
    } = chosen;
    MissionFraming {
        panel,
        wind,
        bubble,
        safe,
        zone,
        one_row,
        clear,
        staged,
        view,
        held,
    }
}

fn other_zones(
    rows: Rect,
    bottom: i32,
    safe: &SafeScreen,
    pad: Option<&PadLayout>,
    placed: &impl Fn(&LessonZone) -> Vec<Rect>,
    text: &TextMetrics,
) -> [(LessonZone, bool); 3] {
    let below = |zone: Rect| {
        let tall = placed(&zone.into())
            .iter()
            .map(|chip| zone.y + zone.h - chip.y)
            .max()
            .unwrap_or(0);
        Rect {
            y: bottom + CHIP_GAP * text.scale,
            h: tall,
            ..zone
        }
    };
    let above = hint_zone(safe, pad, i32::MAX);
    [
        (above.into(), false),
        (below(rows).into(), true),
        (below(above).into(), true),
    ]
}

struct Framed {
    zone: LessonZone,
    clear: Vec<Rect>,
    staged: StageView,
    view: StageView,
    held: Option<HeldShift>,
    veiled: usize,
}

fn aimed_targets(course: &Course) -> Vec<&Unit> {
    let marks = course.marks();
    let pupil = course.pupil().id;
    course
        .game()
        .units()
        .iter()
        .filter(|unit| unit.alive && unit.id != pupil)
        .filter(|unit| {
            marks
                .iter()
                .any(|mark| mark.kind == MarkKind::Target && mark.area == unit.rect())
        })
        .collect()
}

fn marked_things(course: &Course) -> Vec<(IRect, i32)> {
    let game = course.game();
    let things = game
        .buildings()
        .iter()
        .map(|building| (building.rect(), building.hp))
        .chain(
            game.vehicles()
                .iter()
                .map(|vehicle| (vehicle.rect(), vehicle.hp)),
        );
    let marks = course.marks();
    things
        .filter(|(area, _)| {
            marks
                .iter()
                .any(|mark| mark.kind == MarkKind::Work && mark.area == *area)
        })
        .collect()
}

struct PadScene<'a> {
    stamp: Stamp,
    core: Option<(IRect, Rect)>,
    pad: Option<&'a PadLayout>,
    chips: Vec<Rect>,
    covered: Vec<Rect>,
    safe: SafeScreen,
}

fn clear_of_pad(
    course: &Course,
    scene: PadScene,
    text: &TextMetrics,
    views: &[StageView],
    held: Option<&HeldShift>,
) -> (StageView, HeldShift, usize) {
    let fused = scene.stamp.weapon.spec().uses_fuse;
    let settings = course.game().settings();
    let obstacles = scene
        .pad
        .into_iter()
        .flat_map(PadLayout::parts)
        .filter(|(part, _)| fused || *part != PadPart::Button(PadControl::Fuse))
        .map(|(_, rect)| rect)
        .chain(scene.covered.iter().copied())
        .collect();
    let numbers = scene.safe.scale;
    let measure = |line: &str| (text.measure)(line) / text.scale * numbers;
    let written = TextMetrics {
        scale: numbers,
        line: text.line / text.scale * numbers,
        measure: &measure,
    };
    let staging = Staging {
        stamp: scene.stamp,
        screen: scene.safe.screen,
        grid: settings.grid_size(),
        bounded: settings.sea_margin() > 0,
        obstacles,
        covered: scene.covered,
        chips: scene.chips,
        pupil: course.pupil(),
        targets: aimed_targets(course),
        marked: marked_things(course),
        scale: scene.safe.scale,
        core: scene.core,
        text: &written,
    };
    let (view, held) = staging.clear(views, held);
    (view, held, staging.veiled(view))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::keep_in_view;
    use crate::battle_view::{hp_label_rect, outlined};
    use crate::bindings::Bindings;
    use crate::camera::Camera;
    use crate::camera::MAX_ZOOM;
    use crate::gamepad::PadBindings;
    use crate::hint_bulb::covered_by;
    use crate::hints::Device;
    use crate::key_names::KeyNames;
    use crate::layout::{Insets, mission_scale, ui_scale};
    use crate::pad_clearance::{ACTOR_SPRITE, Crown, crowned_rects, veiled_parts};
    use crate::pad_needs::{PadMoment, PadNeeds, pad_show};
    use crate::setup_layout::TEST_SCREENS;
    use crate::tutorial::subjects;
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
            let scale = mission_scale(screen, coarse);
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
                    let base = SafeScreen::new(screen, Insets::default(), scale)
                        .with_world_scale(ui_scale(screen, coarse));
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
        mission_layout(&mut pad, mission_offers_weapons(course.mission()));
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
            let scale = mission_scale(screen, true);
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
                    let base = SafeScreen::new(screen, Insets::default(), scale)
                        .with_world_scale(ui_scale(screen, true));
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
        let pupil = [(course.pupil(), Crown::Marker)];
        crowned_rects(camera, screen, &pupil, (text, framing.safe.scale), &[])
            .into_iter()
            .flatten()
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
            let scale = mission_scale(screen, true);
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
                    let base = SafeScreen::new(screen, Insets::default(), scale)
                        .with_world_scale(ui_scale(screen, true));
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
        let pupil = [(course.pupil(), Crown::Marker)];
        crowned_rects(&camera, screen, &pupil, (text, framing.safe.scale), &[])
            .into_iter()
            .flatten()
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
            let scale = mission_scale(screen, coarse);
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
                let base = SafeScreen::new(screen, Insets::default(), scale)
                    .with_world_scale(ui_scale(screen, coarse));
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
                    pad.shown = mission_parts(parts, mission_offers_weapons(course.mission()));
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
            let scale = mission_scale(screen, coarse);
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
                    let base = SafeScreen::new(screen, Insets::default(), scale)
                        .with_world_scale(ui_scale(screen, coarse));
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
                        scale: ui_scale(screen, coarse),
                        touched: touch.is_some(),
                        weapon,
                        course: &course,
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
            let scale = mission_scale(screen, coarse);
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
                    let base = SafeScreen::new(screen, Insets::default(), scale)
                        .with_world_scale(ui_scale(screen, coarse));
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
    fn the_weapon_button_is_kept_only_where_it_swaps_or_aims() {
        let cases = [
            (WeaponKind::Turret, Level::Hard, true),
            (WeaponKind::Fort, Level::Hard, true),
            (WeaponKind::Fan, Level::Easy, true),
            (WeaponKind::Rocket, Level::Easy, true),
            (WeaponKind::Fist, Level::Easy, false),
        ];
        for (weapon, level, offered) in cases {
            let course = Course::new(Subject::Weapon(weapon), level);
            let mut pad = SafeScreen::new((1280, 720), Insets::default(), 1).pad();
            pad.shown = PadParts::ALL;
            mission_layout(&mut pad, mission_offers_weapons(course.mission()));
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
    fn a_mission_keeps_triangle_when_it_swaps_or_aims() {
        let of = |subject| Mission::of(subject, Level::Easy);
        for weapon in [WeaponKind::Fist, WeaponKind::TimePill, WeaponKind::Turret] {
            assert!(!mission_aims(of(Subject::Weapon(weapon))), "{weapon:?}");
        }
        assert!(mission_offers_weapons(of(Subject::Weapon(
            WeaponKind::Rocket
        ))));
        assert!(!mission_offers_weapons(of(Subject::Weapon(
            WeaponKind::Fist
        ))));
        assert!(mission_offers_weapons(of(Subject::Vehicle(
            VehicleKind::Tank
        ))));
        for kind in [
            VehicleKind::Helicopter,
            VehicleKind::Borer,
            VehicleKind::Submarine,
        ] {
            assert!(
                !mission_offers_weapons(of(Subject::Vehicle(kind))),
                "{kind:?}"
            );
        }
    }

    #[test]
    fn a_mission_without_a_swap_rests_triangle_unless_it_can_aim() {
        let weapons = PadPart::Button(PadControl::Triangle);
        let dressed = |swaps, fine| {
            let mut pad = crate::touch::pad_layout((844, 390), 0, 0);
            pad.fine = fine;
            keep_weapon_button_for_sights(&mut pad, swaps);
            (pad.sights_only, pad.idle.contains(weapons))
        };
        assert_eq!(dressed(false, true), (true, false));
        assert_eq!(dressed(false, false), (true, true));
        assert_eq!(dressed(true, false), (false, false));
    }
}
