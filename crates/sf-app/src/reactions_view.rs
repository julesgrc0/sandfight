use crate::layout::Rect;
use crate::reactions::{Emote, Mood, Reaction, emote_of};
use sf_game::Unit;

pub const MAX_LINES: usize = 3;
pub const FADE_SECONDS: f32 = 0.3;
pub const BUBBLE_SIZE: i32 = 9;
pub const ICON_INSET: (i32, i32) = (2, 1);
pub const BUBBLE_OFFSET: (i32, i32) = (1, -11);
const BOUNCE_SECONDS: f32 = 0.2;
const HAPPY_JUMP_CELLS: f32 = 2.0;
const HAPPY_JUMP_SECONDS: f32 = 0.5;
const DROWN_SINK_CELLS: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BubbleSpec {
    pub unit: u8,
    pub emote: Emote,
    pub line: Option<&'static str>,
    pub alpha: f32,
}

pub fn pose_offset(mood: Mood, age: f32) -> (f32, f32) {
    match mood {
        Mood::Laugh | Mood::Mock => {
            let raised = age.rem_euclid(BOUNCE_SECONDS) < BOUNCE_SECONDS / 2.0;
            (0.0, if raised { -1.0 } else { 0.0 })
        }
        Mood::Happy => {
            let phase = age.rem_euclid(HAPPY_JUMP_SECONDS) / HAPPY_JUMP_SECONDS;
            (
                0.0,
                -HAPPY_JUMP_CELLS * (phase * std::f32::consts::PI).sin(),
            )
        }
        Mood::Drowning => (0.0, DROWN_SINK_CELLS),
        _ => (0.0, 0.0),
    }
}

pub fn fade(reaction: &Reaction) -> f32 {
    ((reaction.duration - reaction.age) / FADE_SECONDS).clamp(0.0, 1.0)
}

pub fn limit_lines(specs: &mut [BubbleSpec]) {
    let mut shown = 0;
    for spec in specs.iter_mut() {
        if spec.line.is_none() {
            continue;
        }
        if shown == MAX_LINES {
            spec.line = None;
        } else {
            shown += 1;
        }
    }
}

pub fn bubble_specs<'a>(
    units: &[Unit],
    reaction_of: impl Fn(u8) -> Option<&'a Reaction>,
    speaks: impl Fn(&Unit) -> bool,
    chat: &[BubbleSpec],
) -> Vec<BubbleSpec> {
    let mut specs: Vec<BubbleSpec> = chat.to_vec();
    let automatic = units
        .iter()
        .filter(|unit| unit.alive && speaks(unit))
        .filter(|unit| chat.iter().all(|spec| spec.unit != unit.id))
        .filter_map(|unit| reaction_of(unit.id))
        .filter(|reaction| fade(reaction) > 0.0)
        .map(|reaction| BubbleSpec {
            unit: reaction.unit,
            emote: emote_of(reaction.mood),
            line: reaction.line,
            alpha: fade(reaction),
        });
    specs.extend(automatic);
    limit_lines(&mut specs);
    specs
}

fn overlaps(a: &Rect, b: &Rect) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

pub fn bubble_origin(wanted: (i32, i32), size: i32, labels: &[Rect], gap: i32) -> (i32, i32) {
    let mut bubble = Rect {
        x: wanted.0,
        y: wanted.1,
        w: size,
        h: size,
    };
    while let Some(label) = labels.iter().find(|label| overlaps(&bubble, label)) {
        bubble.y = label.y - size - gap;
    }
    (bubble.x, bubble.y)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label() -> Rect {
        Rect {
            x: 100,
            y: 100,
            w: 20,
            h: 8,
        }
    }

    #[test]
    fn bubble_sits_above_the_hp_label() {
        let moved = bubble_origin((110, 96), 18, &[label()], 2);
        assert_eq!(moved, (110, 100 - 18 - 2));
        let bubble = Rect {
            x: moved.0,
            y: moved.1,
            w: 18,
            h: 18,
        };
        assert!(!overlaps(&bubble, &label()));
        assert_eq!(bubble_origin((130, 90), 18, &[label()], 2), (130, 90));
    }

    #[test]
    fn a_bubble_climbs_over_every_label_in_its_way() {
        let above = Rect { y: 86, ..label() };
        let moved = bubble_origin((110, 96), 18, &[label(), above], 2);
        assert_eq!(moved, (110, 86 - 18 - 2));
    }

    #[test]
    fn bubbles_stay_above_a_larger_hp_label() {
        for height in [8, 16, 24] {
            let tall = Rect {
                x: 100,
                y: 100,
                w: 20 * height / 8,
                h: height,
            };
            let moved = bubble_origin((110, 100 + height - 6), 18, &[tall], 2);
            let bubble = Rect {
                x: moved.0,
                y: moved.1,
                w: 18,
                h: 18,
            };
            assert!(!overlaps(&bubble, &tall));
            assert_eq!(moved.1, tall.y - 18 - 2);
        }
    }

    fn unit_of(id: u8, player: u8) -> Unit {
        let mut unit = Unit::new(id, player, sf_core::IVec2 { x: 10, y: 10 }, 100);
        unit.motion = sf_game::Motion::Grounded;
        unit
    }

    fn reaction_for(unit: u8) -> Reaction {
        Reaction {
            unit,
            mood: Mood::Hurt,
            line: Some("Aïe !"),
            age: 0.0,
            duration: 2.0,
        }
    }

    #[test]
    fn automatic_bubbles_follow_the_speaking_rule() {
        let units = [unit_of(0, 0), unit_of(1, 1)];
        let reactions = [reaction_for(0), reaction_for(1)];
        let specs = bubble_specs(
            &units,
            |unit| reactions.get(usize::from(unit)),
            |unit| unit.player == 1,
            &[],
        );
        assert_eq!(specs.len(), 1);
        assert_eq!(specs[0].unit, 1);
    }

    #[test]
    fn quick_messages_come_first_and_replace_the_automatic_bubble() {
        let units = [unit_of(0, 0), unit_of(1, 1), unit_of(2, 2), unit_of(3, 3)];
        let reactions: Vec<Reaction> = (0..4).map(reaction_for).collect();
        let chat = [BubbleSpec {
            unit: 3,
            emote: Emote::Heart,
            line: Some("Bravo !"),
            alpha: 1.0,
        }];
        let specs = bubble_specs(
            &units,
            |unit| reactions.get(usize::from(unit)),
            |_| true,
            &chat,
        );
        assert_eq!(specs.len(), 4);
        assert_eq!(specs[0].line, Some("Bravo !"));
        assert_eq!(specs.iter().filter(|spec| spec.unit == 3).count(), 1);
        assert_eq!(specs.iter().filter(|spec| spec.line.is_some()).count(), 3);
        assert_eq!(specs[3].line, None);
    }

    #[test]
    fn at_most_three_lines_are_drawn() {
        let mut specs: Vec<BubbleSpec> = (0..5)
            .map(|unit| BubbleSpec {
                unit,
                emote: Emote::Alert,
                line: Some("Aïe !"),
                alpha: 1.0,
            })
            .collect();
        limit_lines(&mut specs);
        assert_eq!(specs.iter().filter(|spec| spec.line.is_some()).count(), 3);
        assert_eq!(specs.len(), 5);
    }

    #[test]
    fn bubbles_fade_over_the_last_third_of_a_second() {
        let mut reaction = Reaction {
            unit: 0,
            mood: Mood::Sad,
            line: None,
            age: 0.0,
            duration: 2.0,
        };
        assert_eq!(fade(&reaction), 1.0);
        reaction.age = 1.85;
        assert!((fade(&reaction) - 0.5).abs() < 1e-4);
        reaction.age = 2.0;
        assert_eq!(fade(&reaction), 0.0);
    }

    #[test]
    fn cold_and_scared_units_do_not_tremble() {
        for step in 0..50 {
            let age = step as f32 * 2.5 / 49.0;
            assert_eq!(pose_offset(Mood::Cold, age), (0.0, 0.0));
            assert_eq!(pose_offset(Mood::Scared, age), (0.0, 0.0));
        }
    }

    #[test]
    fn poses_move_as_specified() {
        assert_eq!(pose_offset(Mood::Laugh, 0.05), (0.0, -1.0));
        assert_eq!(pose_offset(Mood::Mock, 0.15), (0.0, 0.0));
        assert_eq!(pose_offset(Mood::Drowning, 1.0), (0.0, 3.0));
        assert!((pose_offset(Mood::Happy, 0.25).1 + 2.0).abs() < 1e-4);
        assert!(pose_offset(Mood::Happy, 0.0).1.abs() < 1e-4);
        assert_eq!(pose_offset(Mood::Sad, 0.3), (0.0, 0.0));
    }
}
