use crate::app::keep_in_view;
use crate::battle_view::{
    Head, body_center, drawn_origin, hp_label_rect, marker_zone, outlined, place_block, stack_heads,
};
use crate::bindings::Bindings;
use crate::camera::Camera;
use crate::gamepad::PadBindings;
use crate::hint_bulb::Hinting;
use crate::hints::{Controls, Device};
use crate::interp::{Motion, pixel_offset};
use crate::key_names::KeyNames;
use crate::layout::{Insets, Rect, mission_scale, ui_scale};
use crate::mission_framing::{MissionFraming, TextMetrics, mission_framing};
use crate::mission_layout::{mark_spot, shadowed, union};
use crate::safe_layout::SafeScreen;
use crate::setup_layout::TEST_SCREENS;
use crate::target_arrow::{Pointing, Sight, TargetArrow, bobbed};
use crate::touch::PadParts;
use crate::tutorial::subjects;
use sf_assets::Font;
use sf_core::IRect;
use sf_game::tutorial::{Course, Level, MarkKind, PUPIL, Subject};
use sf_game::{Buttons, Command, Phase, TickInput, Unit, WeaponKind};

const SPRITE: (i32, i32) = (8, 10);
const WALK_TICKS: u32 = 3600;
const MINE_SPOT: i32 = 356;

pub(super) struct Shot {
    pub(super) camera: Camera,
    pub(super) screen: (i32, i32),
    pub(super) scale: i32,
    written: i32,
    pub(super) framing: MissionFraming,
}

fn text_width(font: &Font, line: &str, scale: i32) -> i32 {
    line.chars().map(|ch| font.advance(ch) as i32).sum::<i32>() * scale
}

pub(super) fn shot(font: &Font, course: &Course, screen: (i32, i32), coarse: bool) -> Shot {
    let scale = mission_scale(screen, coarse);
    let measure = |line: &str| text_width(font, line, scale);
    let text = TextMetrics {
        scale,
        line: font.height() as i32 * scale,
        measure: &measure,
    };
    let (keys, names, pad) = (
        Bindings::default(),
        KeyNames::default(),
        PadBindings::default(),
    );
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
    let base = SafeScreen::new(screen, Insets::default(), scale)
        .with_world_scale(ui_scale(screen, coarse));
    let framing = mission_framing(
        base,
        course,
        coarse.then_some(PadParts::ALL),
        &controls,
        &text,
        Hinting::default(),
        None,
    );
    let view = framing.view;
    let mut camera = Camera::at(view.level as f32, view.center);
    let reach = view.reach(course.game().settings().grid_size(), camera.zoom);
    keep_in_view(&mut camera, reach, screen, true);
    Shot {
        camera,
        screen,
        scale,
        written: scale,
        framing,
    }
}

pub(super) fn target_areas(course: &Course) -> Vec<IRect> {
    course
        .marks()
        .iter()
        .filter(|mark| mark.kind == MarkKind::Target)
        .map(|mark| mark.area)
        .collect()
}

fn pupil_passes(course: &mut Course) {
    let waiting =
        course.game().phase() == Phase::Action && course.game().active_player() == Some(PUPIL);
    let laying =
        course.mission().subject == Subject::Weapon(WeaponKind::Mine) && course.step() == 0;
    let mut input = TickInput::default();
    if waiting && laying {
        if course.pupil().pos.x.floor() < MINE_SPOT {
            input.buttons = Buttons::RIGHT;
        } else if course.game().tick().is_multiple_of(2) {
            input.buttons = Buttons::FIRE;
        }
    } else if waiting {
        input.commands = vec![Command::SkipTurn];
    }
    course.tick(input);
}

pub(super) struct Drawn {
    pub(super) numbers: Vec<(u8, Rect)>,
    pub(super) markers: Vec<Rect>,
    pub(super) arrows: Vec<(u8, TargetArrow)>,
    things: Vec<(IRect, Rect)>,
    spots: Vec<(IRect, Rect)>,
    placed: Vec<Rect>,
}

impl Shot {
    pub(super) fn on_screen(&self, cell: (i32, i32)) -> (i32, i32) {
        self.camera.cell_to_screen(cell, self.screen)
    }

    fn span(&self, area: IRect) -> Rect {
        let from = self.on_screen((area.min_x, area.min_y));
        let to = self.on_screen((area.max_x + 1, area.max_y + 1));
        Rect {
            x: from.0,
            y: from.1,
            w: to.0 - from.0,
            h: to.1 - from.1,
        }
    }

    pub(super) fn sight<'a>(&self, targets: &'a [IRect]) -> Sight<'a> {
        Sight {
            works: &[],
            targets,
            area: self.framing.safe.area,
            taken: vec![self.framing.wind.map(|wind| wind.frame).into_iter().fold(
                shadowed(self.framing.panel.frame, self.scale),
                |covered, rect| union(&covered, &shadowed(rect, self.scale)),
            )]
            .into_iter()
            .chain(self.framing.wind.map(|wind| wind.frame))
            .collect(),
            scale: self.scale,
        }
    }

    pub(super) fn drawn(
        &self,
        font: &Font,
        course: &Course,
        sight: &Sight,
        lead: impl Fn(&Unit) -> (f32, f32),
    ) -> Drawn {
        let game = course.game();
        let zoom = self.camera.zoom;
        let gap = zoom.round() as i32;
        let scale = self.written;
        let size = ((SPRITE.0 as f32 * zoom).round() as i32, SPRITE.1);
        let mut heads = Vec::new();
        let mut markers = Vec::new();
        for unit in game.units().iter().filter(|unit| unit.alive) {
            if !unit.exposed() {
                continue;
            }
            let rect = unit.rect();
            let center = (rect.min_x + rect.max_x + 1) / 2;
            let base = self.on_screen((center - SPRITE.0 / 2, rect.max_y + 1 - SPRITE.1));
            let origin = drawn_origin(base, pixel_offset(lead(unit), zoom), 0, 0, zoom);
            let written = (
                text_width(font, &unit.hp.to_string(), scale),
                font.height() as i32 * scale,
            );
            let number = outlined(hp_label_rect(origin, size.0, None, written, gap), scale);
            let body = body_center(origin, SPRITE, zoom);
            let aim = sight.aims_at(rect).then_some(body);
            let marker = (game.active_unit() == Some(unit.id) && aim.is_none())
                .then(|| marker_zone(origin.0 + size.0 / 2, number.y + scale - gap, zoom));
            markers.extend(marker);
            heads.push(Head {
                unit: unit.id,
                number,
                marker,
                aim,
            });
        }
        let mut placed = Vec::new();
        let stacked = stack_heads(&heads, game.active_unit(), Some(sight), &mut placed);
        let mut numbers = Vec::new();
        let mut arrows = Vec::new();
        for (head, stacked) in heads.iter().zip(&stacked) {
            numbers.push((head.unit, head.number.shifted(0, -stacked.lift)));
            arrows.extend(stacked.arrow.map(|arrow| (head.unit, arrow)));
        }
        let written = |text: &str| (text_width(font, text, scale), font.height() as i32 * scale);
        let others = game
            .buildings()
            .iter()
            .map(|building| (building.rect(), building.hp))
            .chain(
                game.vehicles()
                    .iter()
                    .map(|vehicle| (vehicle.rect(), vehicle.hp)),
            );
        let works: Vec<IRect> = course
            .marks()
            .iter()
            .filter(|mark| mark.kind == MarkKind::Work)
            .map(|mark| mark.area)
            .collect();
        let marking = Sight {
            works: &works,
            targets: sight.targets,
            area: sight.area,
            taken: sight.taken.clone(),
            scale: sight.scale,
        };
        let mut things = Vec::new();
        let mut spots = Vec::new();
        for (area, hp) in others {
            let rect = self.span(area);
            let size = written(&hp.to_string());
            let number = hp_label_rect((rect.x, rect.y), rect.w, None, size, gap);
            let number = outlined(number, scale);
            let zone = marking.owns(area).then(|| marking.mark_zone(&number));
            let block: Vec<Rect> = [Some(number), zone].into_iter().flatten().collect();
            let lift = place_block(&mut placed, &block);
            if let Some(zone) = zone {
                spots.push((
                    area,
                    marking.mark_settle(&mut placed, zone.shifted(0, -lift)),
                ));
            }
            numbers.push((u8::MAX, number.shifted(0, -lift)));
            things.push((area, number.shifted(0, -lift)));
        }
        Drawn {
            things,
            spots,
            numbers,
            markers,
            arrows,
            placed,
        }
    }
}

pub(super) fn still(_: &Unit) -> (f32, f32) {
    (0.0, 0.0)
}

fn assert_arrows_clear(drawn: &Drawn, scale: i32, context: &str) {
    for (index, (unit, arrow)) in drawn.arrows.iter().enumerate() {
        let zone = bobbed(&arrow.frame, scale);
        for (owner, number) in &drawn.numbers {
            assert!(
                !zone.intersects(number),
                "{context}: fleche {unit} {zone:?} sur le nombre {owner} {number:?}"
            );
        }
        for marker in &drawn.markers {
            assert!(!zone.intersects(marker), "{context}: {zone:?} {marker:?}");
        }
        for (other, next) in &drawn.arrows[index + 1..] {
            assert!(
                !zone.intersects(&bobbed(&next.frame, scale)),
                "{context}: fleches {unit} et {other}"
            );
        }
    }
}

#[test]
fn the_target_arrow_follows_a_walking_enemy() {
    let font = Font::load();
    let cases = [
        (WeaponKind::Turret, Level::Easy),
        (WeaponKind::Mine, Level::Medium),
    ];
    for (weapon, level) in cases {
        for (screen, coarse) in [
            ((1280, 720), false),
            ((1366, 1024), true),
            ((844, 390), true),
        ] {
            let mut course = Course::new(Subject::Weapon(weapon), level);
            let shot = shot(&font, &course, screen, coarse);
            let mut motion = Motion::new();
            let mut walked = 0;
            let mut followed = 0;
            let mut aside = 0;
            for _ in 0..WALK_TICKS {
                motion.capture(course.game());
                pupil_passes(&mut course);
                let targets = target_areas(&course);
                let walking: Vec<u8> = course
                    .game()
                    .units()
                    .iter()
                    .filter(|unit| targets.contains(&unit.rect()))
                    .filter(|unit| {
                        motion
                            .previous_unit(unit.id)
                            .is_some_and(|(x, _)| x != unit.pos.x.to_f32())
                    })
                    .map(|unit| unit.id)
                    .collect();
                if walking.is_empty() {
                    continue;
                }
                walked += 1;
                for alpha in [0.0, 0.5, 1.0] {
                    let sight = shot.sight(&targets);
                    let lead = |unit: &Unit| motion.unit_lead(unit, alpha);
                    let drawn = shot.drawn(&font, &course, &sight, lead);
                    let context = format!("{weapon:?} {screen:?} {alpha}");
                    assert_arrows_clear(&drawn, shot.scale, &context);
                    for id in &walking {
                        let (_, arrow) = drawn
                            .arrows
                            .iter()
                            .find(|(unit, _)| unit == id)
                            .expect("arrow");
                        let unit = &course.game().units()[usize::from(*id)];
                        let rect = unit.rect();
                        let cells = (rect.min_x + rect.max_x + 1) / 2;
                        let drawn_x = shot.on_screen((cells, rect.max_y)).0
                            + pixel_offset(lead(unit), shot.camera.zoom).0;
                        if arrow.pointing != Pointing::Down {
                            let zone = bobbed(&arrow.frame, shot.scale);
                            let taken = shot.sight(&targets).taken;
                            assert!(!taken.iter().any(|one| one.intersects(&zone)), "{context}");
                            aside += 1;
                            continue;
                        }
                        followed += 1;
                        let off = (arrow.point().0 - drawn_x).abs();
                        assert!(off <= shot.camera.zoom as i32, "{context}: {off}");
                        let (_, number) = drawn
                            .numbers
                            .iter()
                            .find(|(unit, _)| unit == id)
                            .expect("number");
                        assert!(bobbed(&arrow.frame, shot.scale).y < number.y, "{context}");
                        assert!(arrow.point().1 <= number.y, "{context}");
                    }
                }
            }
            assert!(walked > 20, "{weapon:?} {screen:?}: {walked}");
            assert!(followed + aside > 60, "{weapon:?} {screen:?}: {followed}");
            assert!(
                followed > 60 || screen == (844, 390),
                "{weapon:?} {screen:?}: {followed}"
            );
        }
    }
}

#[test]
fn an_active_target_wears_one_mark_only() {
    let font = Font::load();
    let mut course = Course::new(Subject::Weapon(WeaponKind::Turret), Level::Easy);
    let shot = shot(&font, &course, (1280, 720), false);
    let pupil = course.pupil().id;
    let mut seen = false;
    for _ in 0..WALK_TICKS {
        pupil_passes(&mut course);
        if course.game().active_unit().is_none_or(|unit| unit == pupil) {
            continue;
        }
        let active = course.game().active_unit().expect("active");
        let targets = target_areas(&course);
        let sight = shot.sight(&targets);
        let drawn = shot.drawn(&font, &course, &sight, still);
        if drawn.arrows.iter().all(|(unit, _)| *unit != active) {
            continue;
        }
        seen = true;
        assert!(drawn.markers.is_empty(), "{:?}", drawn.markers);
        assert_eq!(
            drawn
                .arrows
                .iter()
                .filter(|(unit, _)| *unit == active)
                .count(),
            1
        );
    }
    assert!(seen);
}

#[test]
fn neighbouring_targets_keep_their_arrows_apart() {
    for scale in [1, 2, 3] {
        let sight = Sight {
            works: &[],
            targets: &[],
            area: Rect {
                x: 0,
                y: 0,
                w: 800,
                h: 600,
            },
            taken: Vec::new(),
            scale,
        };
        let head = |unit: u8, x: i32| Head {
            unit,
            number: Rect {
                x,
                y: 400,
                w: 20 * scale,
                h: 10 * scale,
            },
            marker: None,
            aim: Some((x + 10 * scale, 430)),
        };
        let heads = [head(1, 300), head(2, 300 + 4 * scale), head(3, 300)];
        let mut placed = Vec::new();
        let stacked = stack_heads(&heads, None, Some(&sight), &mut placed);
        let arrows: Vec<TargetArrow> = stacked.iter().filter_map(|one| one.arrow).collect();
        let numbers: Vec<Rect> = heads
            .iter()
            .zip(&stacked)
            .map(|(head, one)| head.number.shifted(0, -one.lift))
            .collect();
        assert_eq!(arrows.len(), 3);
        for (index, arrow) in arrows.iter().enumerate() {
            let zone = bobbed(&arrow.frame, scale);
            assert!(numbers.iter().all(|number| !number.intersects(&zone)));
            for next in &arrows[index + 1..] {
                assert!(!zone.intersects(&bobbed(&next.frame, scale)), "{scale}");
            }
        }
    }
}

#[test]
fn a_target_out_of_sight_points_from_the_edge() {
    let area = Rect {
        x: 0,
        y: 0,
        w: 800,
        h: 600,
    };
    let panel = Rect {
        x: 200,
        y: 6,
        w: 400,
        h: 60,
    };
    let sight = Sight {
        works: &[],
        targets: &[],
        area,
        taken: vec![panel],
        scale: 2,
    };
    let cases = [
        ((-90, 300), Pointing::Left),
        ((900, 300), Pointing::Right),
        ((100, -90), Pointing::Up),
        ((400, 900), Pointing::Down),
        ((400, -90), Pointing::Up),
    ];
    for (body, pointing) in cases {
        let number = Rect {
            x: body.0 - 10,
            y: body.1 - 40,
            w: 20,
            h: 20,
        };
        assert_eq!(sight.reserves(body, &number), None);
        let arrow = sight.settle(&mut Vec::new(), body, number, None);
        assert_eq!(arrow.pointing, pointing, "{body:?}");
        let zone = bobbed(&arrow.frame, 2);
        assert!(crate::safe_layout::within(&zone, &area), "{zone:?}");
        assert!(!zone.intersects(&panel), "{zone:?}");
    }
}

#[test]
fn a_target_under_the_panel_is_marked_from_beside_its_number() {
    let panel = Rect {
        x: 200,
        y: 0,
        w: 400,
        h: 80,
    };
    let sight = Sight {
        works: &[],
        targets: &[],
        area: Rect {
            x: 0,
            y: 0,
            w: 800,
            h: 600,
        },
        taken: vec![panel],
        scale: 2,
    };
    let number = Rect {
        x: 380,
        y: 90,
        w: 40,
        h: 24,
    };
    assert_eq!(sight.reserves((400, 140), &number), None);
    let arrow = sight.settle(&mut vec![number], (400, 140), number, None);
    assert_eq!(arrow.pointing, Pointing::Left);
    assert!(arrow.frame.x >= number.x + number.w);
    assert!(!bobbed(&arrow.frame, 2).intersects(&panel));
}

#[test]
fn no_mark_covers_a_health_number() {
    let font = Font::load();
    let mut covered = Vec::new();
    let mut checked = 0;
    for subject in subjects() {
        for level in Level::ALL {
            let course = Course::new(subject, level);
            let targets = target_areas(&course);
            for (screen, coarse) in TEST_SCREENS {
                let shot = shot(&font, &course, screen, coarse);
                let sight = shot.sight(&targets);
                let drawn = shot.drawn(&font, &course, &sight, still);
                let scale = shot.scale;
                let mut marks: Vec<Rect> = drawn
                    .arrows
                    .iter()
                    .map(|(_, arrow)| bobbed(&arrow.frame, scale))
                    .collect();
                let numbers: Vec<Rect> = drawn.numbers.iter().map(|(_, rect)| *rect).collect();
                let mut placed = drawn.placed.clone();
                placed.extend(&numbers);
                for mark in course.marks() {
                    if mark.kind != MarkKind::Target {
                        let rect = shot.span(mark.area);
                        marks.push(mark_spot(&rect, &placed, &sight.taken, &sight.area, scale));
                    }
                }
                for mark in &marks {
                    checked += 1;
                    for number in numbers.iter().filter(|number| number.intersects(mark)) {
                        covered.push((screen, subject, level, *mark, *number));
                    }
                }
            }
        }
    }
    assert!(checked > 500, "{checked}");
    assert!(
        covered.is_empty(),
        "{}: {:?}",
        covered.len(),
        &covered[..covered.len().min(10)]
    );
}

#[test]
fn work_marks_sit_above_the_numbers() {
    let font = Font::load();
    let mut low = Vec::new();
    let mut checked = 0;
    for subject in crate::tutorial::subjects() {
        for level in Level::ALL {
            let course = Course::new(subject, level);
            for (screen, coarse) in TEST_SCREENS {
                let shot = shot(&font, &course, screen, coarse);
                let targets = target_areas(&course);
                let drawn = shot.drawn(&font, &course, &shot.sight(&targets), still);
                for &(area, spot) in &drawn.spots {
                    let Some(&(_, number)) = drawn.things.iter().find(|(thing, _)| *thing == area)
                    else {
                        continue;
                    };
                    checked += 1;
                    let body = shot.span(area);
                    let side = 16 * shot.scale;
                    let above = Rect {
                        x: number.x + number.w / 2 - side / 2,
                        y: number.y - side - 1,
                        w: side,
                        h: side,
                    };
                    let room = !shot
                        .sight(&targets)
                        .taken
                        .iter()
                        .any(|one| one.intersects(&above));
                    if spot.intersects(&body)
                        || spot.intersects(&number)
                        || (room && spot.y >= number.y)
                    {
                        low.push((screen, subject, level, spot, number));
                    }
                }
            }
        }
    }
    assert!(checked > 100, "{checked}");
    assert!(
        low.is_empty(),
        "{}: {:?}",
        low.len(),
        &low[..low.len().min(5)]
    );
}
